//! Only use Cockpit's public CLI. Never open account files, auth.json or credentials.
use crate::{V, json, paint::*, ui::s};
use chrono::{DateTime, Local};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;
fn cli(args: &[&str]) -> Result<V> {
    let exe = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("未找到 Cockpit Tools")?)
        .join(r"Cockpit Tools\bin\cockpit-cli.exe");
    let mut proc = Command::new(exe)
        .args(args)
        .arg("--json")
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "未安装 Cockpit CLI")?;
    let out = proc.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        out.take(2 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let deadline =
        Instant::now() + Duration::from_secs(if args.contains(&"--refresh") { 30 } else { 10 });
    loop {
        match proc.try_wait() {
            Ok(Some(exit)) if exit.success() => break,
            Ok(Some(_)) => return Err("请检查 Cockpit 连接"),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = proc.kill();
                let _ = proc.wait();
                return Err("Cockpit 请求超时");
            }
        }
    }
    let bytes = reader.join().ok().and_then(|r| r.ok()).ok_or("读取失败")?;
    if bytes.is_empty() {
        return Ok(V::Null);
    }
    serde_json::from_slice(&bytes).map_err(|_| "CLI 数据格式不兼容")
}
fn masked(email: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else {
        return "本地账号".into();
    };
    let prefix: String = local
        .chars()
        .take(3.min(local.chars().count().saturating_sub(1)))
        .collect();
    format!("{prefix}***@{domain}")
}
fn remaining(row: &V, minutes: i64, now: i64) -> V {
    let Some(win) = row["windows"]
        .as_array()
        .and_then(|a| a.iter().find(|w| w["windowMinutes"] == minutes))
    else {
        return V::Null;
    };
    if win["resetAt"].as_i64().is_some_and(|t| t > 0 && t <= now) {
        return V::Null;
    }
    win["usedPercent"]
        .as_f64()
        .filter(|p| (0.0..=100.).contains(p))
        .map_or(V::Null, |p| json!((100. - p).round() as i64))
}
fn merge(list: &V, quota: &V, bound: &str, now: i64) -> Result<V> {
    let mut rows = Vec::new();
    for entry in list.as_array().ok_or("账号列表不可用")? {
        let id = s(&entry["id"]);
        if id.is_empty() || id.starts_with('-') || id.contains(':') {
            continue;
        }
        let q = quota
            .as_array()
            .and_then(|a| a.iter().find(|x| x["accountId"] == id))
            .unwrap_or(&V::Null);
        let time = q["updatedAt"]
            .as_i64()
            .and_then(|t| DateTime::from_timestamp(t, 0))
            .map(|t| t.with_timezone(&Local).format("%m/%d %H:%M").to_string());
        rows.push(json!({"id":id,"label":masked(s(&entry["email"])),"plan":s(&entry["plan"]).to_uppercase(),"time":time,
            "hour":remaining(q,300,now),"week":remaining(q,10080,now)}));
    }
    if rows.is_empty() {
        return Err("请在 Cockpit 添加账号");
    }
    Ok(json!({"rows":rows,"current":bound}))
}
fn load(op: &str, target: &str) -> Result<V> {
    let list = cli(&["list", "codex"])?;
    let mut message = "";
    if matches!(op, "confirm" | "refresh") {
        if target.is_empty()
            || target.starts_with('-')
            || !list
                .as_array()
                .is_some_and(|a| a.iter().any(|r| r["id"] == target))
        {
            return Err("账号列表已变化");
        }
        if op == "confirm" {
            cli(&["account", "switch", "codex", target])
                .map_err(|_| "切换未确认，请检查 Cockpit")?;
        } else if cli(&["account", "quota", "codex", target, "--refresh"]).is_err() {
            message = "刷新失败，显示缓存";
        }
    }
    let status = cli(&["account", "codex-status"]).unwrap_or_default();
    let current = s(&status["boundAccountId"]);
    if op == "confirm" {
        message = if current == target {
            "已切换默认账号"
        } else {
            "切换未确认"
        };
    }
    let quota = cli(&["quota", "codex"]).unwrap_or_default();
    let mut data = merge(&list, &quota, current, Local::now().timestamp())?;
    data["message"] = json!(message);
    Ok(data)
}
pub(crate) fn request(op: &str, target: &str) -> V {
    load(op, target).unwrap_or_else(|msg| json!({"error":msg}))
}
fn rows(v: &V) -> &[V] {
    v["rows"].as_array().map_or(&[], Vec::as_slice)
}
pub(crate) fn scheduled(v: &V) -> Option<(String, String)> {
    if v["armed"].is_string() {
        return None;
    }
    let id = rows(v).get(selected(v)).map(|r| s(&r["id"])).unwrap_or("");
    Some(if id.is_empty() {
        ("read".into(), String::new())
    } else {
        ("refresh".into(), id.to_owned())
    })
}
fn selected(v: &V) -> usize {
    let a = rows(v);
    a.iter()
        .position(|r| r["id"] == v["selected"])
        .or_else(|| a.iter().position(|r| r["id"] == v["current"]))
        .unwrap_or(0)
}
pub(crate) fn receive(v: &mut V, mut reply: V) {
    if reply["error"].is_string() && !rows(v).is_empty() {
        v["message"] = reply["error"].take();
        v["busy"] = V::Null;
        return;
    }
    if v["selected"].is_string() {
        reply["selected"] = v["selected"].clone();
    }
    *v = reply;
}
// Return an I/O request only after validating the exact account that was drawn.
pub(crate) fn action(v: &mut V, cmd: &str) -> Option<(String, String)> {
    let (op, id) = cmd.split_once(':').unwrap_or((cmd, ""));
    if v["busy"].is_string() {
        return None;
    }
    let n = rows(v).len();
    if n == 0 {
        return (op == "reload").then(|| ("read".into(), String::new()));
    }
    let ix = selected(v);
    if id.is_empty() || rows(v)[ix]["id"] != id {
        return None;
    }
    v["message"] = V::Null;
    let armed = v["armed"] == id;
    v["armed"] = V::Null;
    match op {
        "next" | "prev" => {
            let next = if op == "next" {
                (ix + 1) % n
            } else {
                (ix + n - 1) % n
            };
            v["selected"] = rows(v)[next]["id"].clone();
        }
        "arm" if v["current"] != id => v["armed"] = json!(id),
        "refresh" | "confirm" if op == "refresh" || (armed && v["current"] != id) => {
            v["busy"] = json!(if op == "refresh" {
                "刷新中…"
            } else {
                "切换中…"
            });
            return Some((op.into(), id.into()));
        }
        _ => {}
    }
    None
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
    c.hit([0., 0., w - 74., 22.], "expand:codex");
    crate::grid::badge(c, id, 0., 0., 22., accent);
    let a = rows(v);
    let ix = selected(v);
    let row = a.get(ix).unwrap_or(&V::Null);
    let key = s(&row["id"]);
    let busy = v["busy"].is_string();
    let button = |c: &mut Canvas, b: Box4, op: &str, label: &str, primary: bool| {
        let [ox, oy, z] = c.tr;
        let hot = !preview
            && !busy
            && inside([ox + b[0] * z, oy + b[1] * z, b[2] * z, b[3] * z], c.mouse);
        let fill = if primary {
            accent
        } else {
            (accent & 0xffffff) | if hot { 0x48000000 } else { 0x1c000000 }
        };
        c.boxed(b, 7., fill, (accent & 0xffffff) | 0x50000000);
        c.text(
            b,
            label,
            12.,
            if primary {
                if fg == INK { WHITE } else { INK }
            } else {
                accent
            },
            true,
            0,
        );
        if !preview && !busy {
            c.hit(b, format!("component:codex:{op}:{key}"));
        }
    };
    if a.is_empty() {
        c.text([29., 0., w - 30., 22.], "Codex 额度", 13., accent, true, -1);
        c.song_text(
            [0., 31., w, 25.],
            v["error"].as_str().unwrap_or("等待读取 Cockpit"),
            13.,
            fg,
            false,
        );
        if v["error"].is_string() {
            button(c, [0., 75., 86., 29.], "reload", "重新读取", false);
        }
        return;
    }
    let current = v["current"] == key;
    let armed = v["armed"] == key;
    c.song_text(
        [29., 0., w - 104., 22.],
        &format!("Codex · {}", s(&row["plan"])),
        13.,
        accent,
        true,
    );
    if a.len() > 1 {
        button(c, [w - 72., 0., 22., 22.], "prev", "‹", false);
        c.text(
            [w - 50., 0., 28., 22.],
            &format!("{}/{}", ix + 1, a.len()),
            10.,
            fg,
            true,
            0,
        );
        button(c, [w - 22., 0., 22., 22.], "next", "›", false);
    }
    let status = if current {
        "当前"
    } else if s(&v["current"]).is_empty() {
        "未确认"
    } else {
        "预览"
    };
    c.song_text(
        [0., 24., w - 48., 20.],
        if data["o"]["CodexPrivate"] == true {
            "已隐藏账号"
        } else {
            s(&row["label"])
        },
        12.,
        fg,
        true,
    );
    let tag = [w - 46., 24., 46., 20.];
    c.fill(
        tag,
        10.,
        (accent & 0xffffff) | if current { 0x36000000 } else { 0x18000000 },
    );
    c.text(tag, status, 11., accent, true, 0);
    let half = (w - 16.) / 2.;
    for (x, label, k) in [(0., "5 小时", "hour"), (half + 16., "每周", "week")] {
        let pct = row[k].as_i64();
        c.text([x, 45., half - 41., 20.], label, 11., fg, false, -1);
        c.text(
            [x + half - 41., 45., 41., 20.],
            &pct.map_or("—".into(), |p| format!("{p}%")),
            12.,
            fg,
            true,
            1,
        );
        c.fill([x, 68., half, 4.], 2., (fg & 0xffffff) | 0x37000000);
        if let Some(p) = pct {
            c.fill(
                [x, 68., half * p.clamp(0, 100) as f32 / 100., 4.],
                2.,
                accent,
            );
        }
    }
    let message = if busy {
        s(&v["busy"])
    } else if armed {
        "切换至此账号？"
    } else if !s(&v["message"]).is_empty() {
        s(&v["message"])
    } else {
        s(&row["time"])
    };
    let controls = if armed {
        116.
    } else if current {
        0.
    } else {
        56.
    };
    c.song_text([0., 81., w - controls - 4., 29.], message, 11., fg, false);
    if armed {
        button(c, [w - 116., 81., 54., 29.], "cancel", "取消", false);
        button(c, [w - 56., 81., 56., 29.], "confirm", "确认", true);
    } else {
        if !current {
            button(c, [w - 56., 81., 56., 29.], "arm", "切换", false);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn mock() -> V {
        merge(&json!([{"id":"a","email":"alpha@example.com"},{"id":"b","email":"beta@example.com"}]),
            &json!([{"accountId":"b","windows":[{"windowMinutes":10080,"usedPercent":100},{"windowMinutes":300,"usedPercent":42}]},
                {"accountId":"a","windows":[{"windowMinutes":300,"usedPercent":0,"resetAt":9}]}]),"a",10).unwrap()
    }
    #[test]
    fn quota_matches_by_id_and_handles_expiry() {
        let d = mock();
        assert!(!d.to_string().contains("alpha@"));
        assert!(d["rows"][0]["hour"].is_null());
        assert_eq!(d["rows"][1]["hour"], 58);
        assert_eq!(d["rows"][1]["week"], 0);
    }
    #[test]
    fn switch_needs_matching_confirmation() {
        let mut d = mock();
        assert!(action(&mut d, "confirm:a").is_none());
        assert!(action(&mut d, "next:a").is_none());
        assert!(action(&mut d, "confirm:b").is_none());
        action(&mut d, "arm:b");
        action(&mut d, "cancel:b");
        assert!(action(&mut d, "confirm:b").is_none());
        action(&mut d, "arm:b");
        assert!(action(&mut d, "confirm:a").is_none());
        assert_eq!(
            action(&mut d, "confirm:b"),
            Some(("confirm".into(), "b".into()))
        );
        assert!(action(&mut d, "confirm:b").is_none());
    }
    #[test]
    #[ignore = "read-only local Cockpit integration"]
    fn cockpit_local() {
        if !PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join(r"Cockpit Tools\bin\cockpit-cli.exe")
            .is_file()
        {
            return;
        }
        let d = request("read", "");
        assert!(!rows(&d).is_empty());
        assert_eq!(rows(&d)[selected(&d)]["id"], d["current"]);
        println!(
            "{} accounts, current plan {}, remaining {}/{}",
            rows(&d).len(),
            rows(&d)[selected(&d)]["plan"],
            rows(&d)[selected(&d)]["hour"],
            rows(&d)[selected(&d)]["week"]
        );
    }
}
