//! Read the signed-in Codex account through app-server stdio. No credential files.
use crate::{V, json, paint::*, ui::s};
use chrono::{DateTime, Local};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;

fn executable() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).filter(|p|p.is_absolute()).map(|p|p.join("codex.exe"))
        .chain(std::env::var_os("APPDATA").map(|root|PathBuf::from(root).join(r"npm\node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe")))
        .find(|p|p.is_file())
}

fn parse(result: &V, now: i64) -> Result<V> {
    let limits = &result["rateLimitsByLimitId"]["codex"];
    let limits = if limits.is_object() {
        limits
    } else {
        &result["rateLimits"]
    };
    let mut data = json!({"plan":s(&limits["planType"]).to_uppercase(),"time":Local::now().format("%H:%M").to_string()});
    for win in [&limits["primary"], &limits["secondary"]] {
        let key = match win["windowDurationMins"].as_i64() {
            Some(300) => "hour",
            Some(10080) => "week",
            _ => continue,
        };
        if let Some(used) = win["usedPercent"]
            .as_f64()
            .filter(|n| (0.0..=100.).contains(n))
        {
            let reset = win["resetsAt"].as_i64();
            if reset.is_some_and(|t| t > 0 && t <= now) {
                continue;
            }
            data[key] = json!({"left":(100.-used).round() as i64,"reset":reset.filter(|t|*t>0)});
        }
    }
    if data["hour"].is_null() && data["week"].is_null() {
        return Err("暂无有效额度，请检查 Codex 登录");
    }
    Ok(data)
}

struct Session {
    child: std::process::Child,
    replies: mpsc::Receiver<V>,
    id: u64,
}

impl Drop for Session {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..20 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Session {
    fn start() -> Result<Self> {
        let exe = executable().ok_or("未找到 Codex CLI")?;
        let mut child = Command::new(exe)
            .arg("app-server")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "无法启动 Codex CLI")?;
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (tx, replies) = mpsc::sync_channel(8);
        thread::spawn(move || {
            loop {
                let mut line = String::new();
                if output
                    .by_ref()
                    .take(2 * 1024 * 1024)
                    .read_line(&mut line)
                    .is_err()
                    || !line.ends_with('\n')
                {
                    break;
                }
                // Drain notifications even when no request is pending.
                if let Ok(v) = serde_json::from_str::<V>(&line)
                    && v["id"].is_u64()
                    && v["method"].is_null()
                    && tx.send(v).is_err()
                {
                    break;
                }
            }
        });
        let mut session = Self {
            child,
            replies,
            id: 0,
        };
        session.call(
            "initialize",
            json!({"clientInfo":{"name":"deskglimpse","version":env!("CARGO_PKG_VERSION")}}),
        )?;
        session.send(json!({"method":"initialized"}))?;
        Ok(session)
    }
    fn send(&mut self, msg: V) -> Result<()> {
        let input = self.child.stdin.as_mut().unwrap();
        writeln!(input, "{msg}")
            .and_then(|_| input.flush())
            .map_err(|_| "无法连接 Codex")
    }
    fn call(&mut self, method: &str, params: V) -> Result<V> {
        self.id += 1;
        self.send(json!({"id":self.id,"method":method,"params":params}))?;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let mut reply = self
                .replies
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map_err(|e| match e {
                    mpsc::RecvTimeoutError::Timeout => "Codex 请求超时",
                    _ => "Codex 未响应",
                })?;
            if reply["id"] != self.id {
                continue;
            }
            if !reply["error"].is_null() {
                return Err("请检查 Codex 登录状态和网络");
            }
            return Ok(reply["result"].take());
        }
    }
}

#[derive(Default)]
struct Client {
    session: Option<Session>,
    cache: Option<(Instant, V)>,
    failures: u32,
}
impl Client {
    fn read(&mut self) -> Result<V> {
        if self.session.is_none() {
            self.session = Some(Session::start()?);
        }
        let data = self
            .session
            .as_mut()
            .unwrap()
            .call("account/rateLimits/read", json!({}))?;
        parse(&data, Local::now().timestamp())
    }
    fn request(&mut self, manual: bool) -> V {
        if !manual
            && let Some((at, data)) = &self.cache
            && at.elapsed() < Duration::from_secs(60)
            && self.failures == 0
        {
            return data.clone();
        }
        let reuse = self.session.is_some();
        let mut result = self.read();
        if reuse && matches!(result, Err("Codex 未响应" | "无法连接 Codex")) {
            self.session = None;
            result = self.read();
        }
        self.finish(result)
    }
    fn finish(&mut self, result: Result<V>) -> V {
        match result {
            Ok(v) => {
                self.failures = 0;
                self.cache = Some((Instant::now(), v.clone()));
                v
            }
            Err(e) => {
                self.session = None;
                self.failures = (self.failures + 1).min(4);
                if self
                    .cache
                    .as_ref()
                    .is_some_and(|(t, _)| t.elapsed() >= Duration::from_secs(600))
                {
                    self.cache = None;
                }
                let mut v = self
                    .cache
                    .as_ref()
                    .map(|(_, v)| v.clone())
                    .unwrap_or(json!({}));
                v["error"] = json!(e);
                v
            }
        }
    }
}

// A single owner serializes requests and releases only our child after inactivity.
pub(crate) fn worker(results: mpsc::Sender<(u64, &'static str, V)>) -> mpsc::Sender<(u64, bool)> {
    let (tx, rx) = mpsc::channel::<(u64, bool)>();
    thread::spawn(move || {
        let mut client = Client::default();
        loop {
            let (epoch, manual) = match rx.recv_timeout(Duration::from_secs(90)) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    client.session = None;
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let mut data = client.request(manual);
            let mut delay = (60u64 << client.failures.saturating_sub(1)).min(300);
            if let Some((at, _)) = &client.cache {
                let lifetime = if client.failures == 0 { 60u64 } else { 600 };
                delay = delay.min(lifetime.saturating_sub(at.elapsed().as_secs()).max(1));
            }
            data["interval"] = json!(delay);
            if results.send((epoch, "codex", data)).is_err() {
                break;
            }
        }
    });
    tx
}

pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        data,
        id,
        w,
        fg,
        accent,
        preview,
        ..
    }: super::View,
) {
    let v = &data["samples"][id];
    let muted = (fg & 0xffffff) | 0xc9000000;
    let wide = crate::grid::single_row(&data["o"], w);
    c.hit(
        [0., 0., if wide { w } else { w - 65. }, 24.],
        "expand:codex",
    );
    crate::grid::badge(c, id, 0., 0., 22., accent);
    let plan = s(&v["plan"]);
    let title = if plan.is_empty() {
        "Codex 额度".into()
    } else {
        format!("Codex · {plan}")
    };
    let title = if v["error"].is_string() && v["time"].is_string() {
        "Codex · 缓存".to_string()
    } else {
        title
    };
    c.text([29., 0., w - 96., 22.], &title, 13., accent, true, -1);
    let b = [w - 58., if wide { 42. } else { 0. }, 58., 24.];
    c.boxed(
        b,
        7.,
        (accent & 0xffffff) | 0x24000000,
        (accent & 0xffffff) | 0x48000000,
    );
    c.text(
        b,
        if v["busy"] == true {
            "读取中"
        } else {
            "刷新"
        },
        12.,
        accent,
        true,
        0,
    );
    if !preview && v["busy"] != true {
        c.hit(b, "component:codex:refresh");
    }
    let w = if wide { w - 70. } else { w };
    if v["time"].is_null() {
        c.text(
            [0., 33., w, 35.],
            v["error"].as_str().unwrap_or("正在读取 Codex 额度…"),
            13.,
            fg,
            true,
            -1,
        );
        c.text(
            [0., 62., w, 23.],
            "使用已登录的本机 Codex CLI",
            11.,
            muted,
            false,
            -1,
        );
        return;
    }
    let half = (w - 14.) * 0.5;
    let now = Local::now().timestamp();
    for (x, label, key) in [(0., "5 小时", "hour"), (half + 14., "每周", "week")] {
        let row = &v[key];
        let reset = row["reset"].as_i64();
        let left = row["left"]
            .as_i64()
            .filter(|_| reset.is_none_or(|t| t > now));
        c.text([x, 30., half - 45., 22.], label, 12., fg, false, -1);
        c.text(
            [x + half - 45., 30., 45., 22.],
            &left.map_or("—".into(), |n| format!("{n}%")),
            14.,
            fg,
            true,
            1,
        );
        c.fill([x, 56., half, 5.], 2.5, (fg & 0xffffff) | 0x37000000);
        if let Some(n) = left.filter(|n| *n > 0) {
            c.fill([x, 56., half * n as f32 / 100., 5.], 2.5, accent);
        }
        if let Some(t) = reset.and_then(|t| DateTime::from_timestamp(t, 0)) {
            let text = if left.is_none() {
                "等待更新".into()
            } else {
                t.with_timezone(&Local)
                    .format(if half < 117. {
                        "%m/%d %H:%M"
                    } else {
                        "%m/%d %H:%M 重置"
                    })
                    .to_string()
            };
            c.text([x, 64., half, 21.], &text, 11., muted, false, -1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_are_identified_by_duration() {
        let v=parse(&json!({"rateLimitsByLimitId":{"codex":{"primary":{"windowDurationMins":10080,"usedPercent":16},"secondary":{"windowDurationMins":300,"usedPercent":100}}}}),1).unwrap();
        assert_eq!(v["hour"]["left"], 0);
        assert_eq!(v["week"]["left"], 84);
    }
    #[test]
    fn reject_invalid_or_expired() {
        assert!(parse(&json!({"rateLimits":{"primary":{"windowDurationMins":300,"usedPercent":12,"resetsAt":5},"secondary":{"windowDurationMins":10080,"usedPercent":110}}}),6).is_err());
    }
    #[test]
    #[ignore = "requires signed-in Codex CLI"]
    fn local_quota() {
        let mut client = Client::default();
        assert!(client.request(false)["time"].is_string());
        let pid = client.session.as_ref().unwrap().child.id();
        assert!(client.request(true)["time"].is_string());
        assert_eq!(client.session.as_ref().unwrap().child.id(), pid);
    }
    #[test]
    fn cache_and_fallback() {
        let mut c = Client::default();
        let data = json!({"time":"12:00","hour":{"left":25}});
        c.finish(Ok(data.clone()));
        assert_eq!(c.request(false), data);
        assert_eq!(c.finish(Err("offline"))["hour"]["left"], 25);
        c.cache.as_mut().unwrap().0 -= Duration::from_secs(601);
        assert!(c.finish(Err("offline"))["time"].is_null());
    }
}
