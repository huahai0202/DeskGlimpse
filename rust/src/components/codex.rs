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
    time::Duration,
};

type Result<T> = std::result::Result<T, &'static str>;

fn executable() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).filter(|p|p.is_absolute()).map(|p|p.join("codex.exe"))
        .chain(std::env::var_os("APPDATA").map(|root|PathBuf::from(root).join(r"npm\node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe")))
        .find(|p|p.is_file())
}

fn exchange(mut input: impl Write, output: impl Read) -> Result<V> {
    let mut lines = BufReader::new(output.take(2 * 1024 * 1024)).lines();
    for msg in [
        json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"deskglimpse","version":env!("CARGO_PKG_VERSION")}}}),
        json!({"method":"initialized"}),
        json!({"id":2,"method":"account/rateLimits/read","params":{}}),
    ] {
        writeln!(input, "{msg}")
            .and_then(|_| input.flush())
            .map_err(|_| "无法连接 Codex")?;
        if msg["id"].is_null() {
            continue;
        }
        let reply = lines
            .by_ref()
            .filter_map(|line| serde_json::from_str::<V>(&line.ok()?).ok())
            .find(|v| v["id"] == msg["id"] && v["method"].is_null())
            .ok_or("Codex 未响应")?;
        if !reply["error"].is_null() {
            return Err("请检查 Codex 登录状态和网络");
        }
        if msg["id"] == 2 {
            return parse(&reply["result"], Local::now().timestamp());
        }
    }
    Err("未收到额度数据")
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

fn load() -> Result<V> {
    let exe = executable().ok_or("未找到 Codex CLI")?;
    let mut child = Command::new(exe)
        .arg("app-server")
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Codex CLI")?;
    let stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(exchange(stdin, stdout));
    });
    let answer = rx
        .recv_timeout(Duration::from_secs(20))
        .unwrap_or(Err("Codex 请求超时"));
    // Closing stdin normally ends app-server. Bound cleanup to this child only.
    for _ in 0..20 {
        if let Ok(Some(_)) = child.try_wait() {
            return answer;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    answer
}
pub(crate) fn request() -> V {
    load().unwrap_or_else(|msg| json!({"error":msg}))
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
    c.hit([0., 0., w - 65., 24.], "expand:codex");
    crate::grid::badge(c, id, 0., 0., 22., accent);
    let plan = s(&v["plan"]);
    let title = if plan.is_empty() {
        "Codex 额度".into()
    } else {
        format!("Codex · {plan}")
    };
    c.text([29., 0., w - 96., 22.], &title, 13., accent, true, -1);
    let b = [w - 58., 0., 58., 24.];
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
                    .format("%m/%d %H:%M 重置")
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
        assert!(load().unwrap()["time"].is_string());
    }
}
