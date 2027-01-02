use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value as V, json};
use winreg::{RegKey, RegValue, enums::*};
pub type Res<T> = Result<T, &'static str>;
pub fn key() -> std::io::Result<RegKey> {
    Ok(RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\DeskGlimpse")?
        .0)
}
pub fn binary(name: &str, b: Vec<u8>) -> std::io::Result<()> {
    let value = RegValue {
        bytes: b,
        vtype: REG_BINARY,
    };
    key()?.set_raw_value(name, &value)?;
    if SNAPSHOTS.contains(&name) {
        let _ = mirror(name, &value.bytes);
    }
    Ok(())
}

const SNAPSHOTS: [&str; 3] = ["OptionsV4", "CalendarMemosV1", "CalendarRestOverridesV1"];
fn backup_dir() -> std::io::Result<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or(std::io::ErrorKind::NotFound)?;
    Ok(std::path::PathBuf::from(base).join(r"DeskGlimpse\Backups"))
}
fn usable(name: &str, b: &[u8]) -> bool {
    let Ok(mut data) = serde_json::from_slice::<V>(b) else {
        return false;
    };
    if name == "OptionsV4" {
        if let Some(grid) = data.get_mut("Grid") {
            crate::grid::merge_sound(grid);
            // Validate known legacy backups without accepting arbitrary unknown IDs.
            let legacy = grid["sets"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(std::iter::once(&grid["previous"]))
                .filter(|items| !items.is_null())
                .all(|items| {
                    items.as_array().is_some_and(|rows| {
                        !rows.is_empty()
                            && rows.iter().all(|id| {
                                id == "Pad" || !crate::grid::name(crate::ui::s(id)).is_empty()
                            })
                    })
                });
            if legacy {
                crate::grid::migrate(grid);
            }
        }
        if b.len() > 65536 || !crate::grid::valid(&data["Grid"]) || !crate::grid::active(&data) {
            return false;
        }
        let mut p = defaults();
        for (k, v) in p.as_object_mut().unwrap() {
            if !data[k].is_null() {
                *v = data[k].clone();
            }
        }
        return valid(&p).is_ok();
    }
    data.as_object().is_some_and(|map| {
        map.iter().all(|(date, v)| {
            date.parse::<chrono::NaiveDate>().is_ok()
                && match name {
                    "CalendarMemosV1" => crate::calendar::valid_day(v),
                    "CalendarRestOverridesV1" => v.is_boolean(),
                    _ => false,
                }
        })
    })
}
fn mirror(name: &str, bytes: &[u8]) -> std::io::Result<()> {
    use std::fs;
    use std::io::Write;
    let dir = backup_dir()?;
    fs::create_dir_all(&dir)?;
    let current = dir.join(format!("{name}.json"));
    let temp = dir.join(format!("{name}.tmp"));
    if let Ok(old) = fs::read(&current) {
        if old == bytes {
            return Ok(());
        }
        if usable(name, &old) {
            fs::copy(&current, dir.join(format!("{name}.previous.json")))?;
        }
    }
    let mut file = fs::File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, current)
}
fn recover_missing(k: &RegKey, dir: &std::path::Path) {
    for name in SNAPSHOTS {
        let original = match k.get_raw_value(name) {
            Ok(v) => Some(v),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => continue,
        };
        if let Some(v) = &original {
            if usable(name, &v.bytes) {
                continue;
            }
            // Never replace an unfamiliar layout or a partially readable calendar.
            if name != "OptionsV4"
                || !serde_json::from_slice::<V>(&v.bytes)
                    .is_ok_and(|v| v.is_object() && v.get("Grid").is_none())
            {
                continue;
            }
        }
        for suffix in ["json", "previous.json"] {
            let Ok(bytes) = std::fs::read(dir.join(format!("{name}.{suffix}"))) else {
                continue;
            };
            if !usable(name, &bytes) {
                continue;
            }
            if let Some(old) = &original
                && k.set_raw_value("OptionsBeforeRecovery", old).is_err()
            {
                break;
            }
            let _ = k.set_raw_value(
                name,
                &RegValue {
                    bytes,
                    vtype: REG_BINARY,
                },
            );
            break;
        }
    }
}
pub fn defaults() -> V {
    json!({"Grid":crate::grid::defaults(),"City":"宣州","Font":"Segoe UI","Tone":"浅色","Theme":0,"Lat":30.94658,"Lon":118.7495,"Motion":true,"PageEffect":0,"Speed":100,"Transparency":18,"CalendarTransparency":18,"Radius":19,"Startup":false,"Lyrics":false,"TwoLines":false,"MusicDir":"","OnlineLyrics":false,"AudioName":"","Alerts":true,"Daily":true,"MicTap":true,"WeekdaysOnly":false,"FocusAuto":false,"FocusLong":true,"FocusSound":true,"SitSound":true,"AnnualEvent":false,"ExtraDays":[],"ClipType":0,"LightStep":5,"Clock12":false,"ClockSeconds":false,"ClockNumeric":false,"MemoDone":true,"MemoPast":true,"MemoOldest":false,"NetGraph":true,"NetBits":false,"NetWifi":true,"PerfCpu":true,"PerfGpu":true,"PerfMemory":true,"SpectrumMirror":false,"SpectrumTitle":false,"UptimeCompact":false,"TempF":false,"YearDetail":true,"YearBar":true,"CodexPrivate":false,"RecordFirst":false,"HotspotShortcut":true,"ShowEventDate":true,"ShowRestDate":true,"ClipRows":6,"LauncherColumns":0,"VolumeStep":5,"TimerMinutes":5,"PingSeconds":10,"MemoRows":5,"Scale":100,"Gap":36,"RowGap":16,"HeadSeconds":15,"WeatherMinutes":15,"Threshold":60,"Warnings":true,"PriorityPulse":true,"Cooling":true,"RainChart":true,"CoolingDegrees":5,"ApiHost":null,"ProtectedKey":null,"Screen":"","Anchor":"右上","OffsetX":0,"OffsetY":0,"LockPosition":false,"Snap":true,"Eco":false})
}
pub fn coords(p: &V) -> String {
    format!(
        "{:.5},{:.5}",
        p["Lat"].as_f64().unwrap_or_default(),
        p["Lon"].as_f64().unwrap_or_default()
    )
}
pub fn valid(p: &V) -> Res<()> {
    if !crate::grid::valid(&p["Grid"]) {
        return Err("布局数据无效");
    }
    if !crate::grid::active(p) {
        return Err("请至少显示一个组件");
    }
    for (k, lo, hi) in [
        ("Theme", 0, crate::paint::THEMES.len() as i64 - 1),
        ("LightStep", 1, 20),
        ("ClipType", 0, 3),
        ("ClipRows", 1, 8),
        ("LauncherColumns", 0, 6),
        ("VolumeStep", 1, 20),
        ("TimerMinutes", 1, 99),
        ("PingSeconds", 5, 120),
        ("MemoRows", 1, crate::calendar::MAX_ROWS),
        ("Scale", 70, 160),
        ("Speed", 50, 200),
        ("PageEffect", 0, crate::grid::PAGE_EFFECTS.len() as i64 - 1),
        ("Radius", 0, 30),
        ("Transparency", 0, 75),
        ("CalendarTransparency", 0, 75),
        ("Gap", 12, 80),
        ("RowGap", 8, 40),
        ("HeadSeconds", 5, 300),
        ("WeatherMinutes", 5, 30),
        ("Threshold", 10, 100),
        ("CoolingDegrees", 1, 20),
    ] {
        if !p[k].as_i64().is_some_and(|v| (lo..=hi).contains(&v)) {
            return Err("设置超出范围，请检查数值");
        }
    }
    if !matches!(
        p["Anchor"].as_str(),
        Some("右上" | "左上" | "右下" | "左下" | "自由")
    ) || !p["Screen"].is_string()
        || ["OffsetX", "OffsetY"]
            .iter()
            .any(|k| !p[*k].as_i64().is_some_and(|n| (0..=200000).contains(&n)))
    {
        return Err("请检查屏幕位置");
    }
    let font = p["Font"].as_str().unwrap_or("");
    if font.trim().is_empty() || font.chars().count() > 100 || font.contains(['/', '\\', ':', '#'])
    {
        return Err("请使用本机字体");
    }
    if !p["Lat"].as_f64().is_some_and(|x| x.abs() <= 90.)
        || !p["Lon"].as_f64().is_some_and(|x| x.abs() <= 180.)
        || !p["City"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 30)
    {
        return Err("请选择有效城市");
    }
    Ok(())
}
pub fn host_ok(s: &str) -> bool {
    s.len() <= 253
        && s.strip_suffix(".qweatherapi.com").is_some_and(|sub| {
            sub.split('.').all(|l| {
                !l.is_empty()
                    && l.len() <= 63
                    && !l.starts_with('-')
                    && !l.ends_with('-')
                    && l.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        })
}
#[repr(C)]
struct Blob {
    size: u32,
    data: *mut u8,
}
#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptProtectData(
        a: &Blob,
        d: usize,
        e: *const Blob,
        r: usize,
        p: usize,
        flags: u32,
        out: &mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        a: &Blob,
        d: usize,
        e: *const Blob,
        r: usize,
        p: usize,
        flags: u32,
        out: &mut Blob,
    ) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(p: *mut u8) -> usize;
}
fn crypt(value: &str, entropy: &str, protect: bool) -> Res<String> {
    let err = "无法处理当前用户的凭据，请重新输入";
    let bytes = if protect {
        value.as_bytes().to_vec()
    } else {
        B64.decode(value).map_err(|_| err)?
    };
    let blob = |b: &[u8]| Blob {
        size: b.len() as u32,
        data: b.as_ptr().cast_mut(),
    };
    let e = blob(entropy.as_bytes());
    let mut out = blob(&[]);
    unsafe {
        let f = if protect {
            CryptProtectData
        } else {
            CryptUnprotectData
        };
        if f(
            &blob(&bytes),
            0,
            if entropy.is_empty() {
                std::ptr::null()
            } else {
                &e
            },
            0,
            0,
            1,
            &mut out,
        ) == 0
        {
            return Err(err);
        }
        let data = std::slice::from_raw_parts(out.data, out.size as usize).to_vec();
        LocalFree(out.data);
        if protect {
            Ok(B64.encode(data))
        } else {
            String::from_utf8(data).map_err(|_| err)
        }
    }
}
pub fn secret(p: &V) -> Res<String> {
    let host = p["ApiHost"]
        .as_str()
        .filter(|h| host_ok(h))
        .ok_or("请先配置和风天气")?;
    crypt(p["ProtectedKey"].as_str().ok_or("请填写密钥")?, host, false)
}
pub fn draft(old: &V, msg: &V, credentials: bool) -> Res<V> {
    let mut p = old.clone();
    for (k, v) in defaults().as_object().unwrap() {
        let n = &msg["options"][k];
        if !v.is_null() && !n.is_null() && std::mem::discriminant(n) == std::mem::discriminant(v) {
            p[k] = n.clone()
        }
    }
    valid(&p)?;
    if credentials {
        let host = msg["host"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let h = host.trim_start_matches("https://").trim_end_matches('/');
        let s = msg["key"].as_str().unwrap_or("").trim();
        if h.is_empty() && s.is_empty() && (msg["forget"] == true || old["ProtectedKey"].is_null())
        {
            p["ApiHost"] = V::Null;
            p["ProtectedKey"] = V::Null
        } else if !host_ok(h) {
            return Err("请检查 API Host");
        } else if !s.is_empty() {
            if !(8..=256).contains(&s.len())
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
            {
                return Err("请检查 API Key");
            }
            p["ApiHost"] = json!(h);
            p["ProtectedKey"] = json!(crypt(s, h, true)?)
        } else if old["ApiHost"] != h || msg["forget"] == true || old["ProtectedKey"].is_null() {
            return Err("请填写对应的 API Key");
        }
    }
    Ok(p)
}
pub fn save(p: &V) -> Res<()> {
    valid(p)?;
    let mut stored = p.clone();
    if let Some(h) = p["ApiHost"].as_str() {
        stored["ApiHost"] = json!(format!("dpapi:{}", crypt(h, "", true)?));
    }
    let bytes = serde_json::to_vec(&stored).unwrap();
    if bytes.len() > 65536 {
        return Err("设置已超过容量，请减少倒数日或缩短事件名");
    }
    binary("OptionsV4", bytes).map_err(|_| "无法保存设置")
}
// Apply the showcase layout only on first launch. Older profiles inherit
// the original missing-field defaults and keep their own page boundaries.
fn first_run() -> V {
    let mut p = defaults();
    // Keep each page on its own line so the break offsets are easy to review.
    #[rustfmt::skip]
    let order = json!([
        "Clock", "Weather", "net", "days", "RecentMemos", "holiday", "Media", "spectrum",
        "Audio", "hotspot", "perf", "sit", "timer", "clipboard", "year", "uptime", "temp", "codex",
        "capture", "disk", "volume", "focus", "ping", "work", "power", "brightness"
    ]);
    p["Grid"]["sets"][0] = order;
    p["Grid"]["single"][0] = json!(true);
    p["Grid"]["breaks"] = json!([8, 18]);
    p["Grid"]["style"][0] = json!({
        "Audio":{"bgColor":4,"bgOpacity":0,"color":4},
        "Clock":{"bgColor":0,"bgOpacity":0,"color":4,"size":2},
        "Media":{"bgColor":4,"bgOpacity":5,"color":3},
        "RecentMemos":{"bgColor":3,"bgOpacity":5,"color":4,"span":0},
        "Weather":{"bgColor":4,"bgOpacity":0,"color":4,"size":2,"span":0},
        "brightness":{"bgColor":0,"bgOpacity":0},
        "days":{"bgColor":3,"bgOpacity":5,"color":4},
        "focus":{"span":0},
        "holiday":{"bgColor":3,"bgOpacity":5,"color":4},
        "net":{"color":4},
        "spectrum":{"bgColor":0,"bgOpacity":0,"color":3},
        "volume":{"size":1}
    });
    p["Scale"] = json!(105);
    p["Radius"] = json!(18);
    p["ClockSeconds"] = json!(true);
    p["MemoRows"] = json!(6);
    p["SpectrumMirror"] = json!(true);
    p
}

#[test]
fn first_run_layout_preserves_existing_pages() {
    let mut p = first_run();
    crate::grid::unify(&mut p);
    assert!(valid(&p).is_ok());
    assert!(crate::grid::valid(&p["Grid"]));
    assert!(crate::grid::single_row(&p, 344.));
    assert_eq!(crate::grid::breaks(&p), Some(vec![8, 18]));
    let ids = crate::grid::ids(&p);
    assert_eq!(ids.len(), 26);
    assert!(
        ids.iter()
            .all(|id| crate::components::get(id.as_str().unwrap()).is_some())
    );
    assert_eq!(p["Grid"]["args"], json!({}));
}

pub fn load() -> V {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    if hk.open_subkey(r"Software\DeskGlimpse").is_err()
        && let (Ok(src), Ok(dst)) = (hk.open_subkey(r"Software\HeadsetMeter"), key())
    {
        for n in [
            "OptionsV4",
            "OptionsV3",
            "QWeatherCurrent",
            "QWeatherRainNotice",
            "DismissedDrop",
        ] {
            if let Ok(v) = src.get_raw_value(n) {
                let _ = dst.set_raw_value(n, &v);
            }
        }
    }
    if let (Ok(k), Ok(dir)) = (key(), backup_dir()) {
        recover_missing(&k, &dir);
    }
    let mut p = defaults();
    if let Some(v) = key()
        .ok()
        .and_then(|k| {
            k.get_raw_value("OptionsV4")
                .or_else(|_| k.get_raw_value("OptionsV3"))
                .ok()
        })
        .filter(|v| v.bytes.len() <= 65536)
        .and_then(|v| serde_json::from_slice::<V>(&v.bytes).ok())
    {
        for (k, val) in p.as_object_mut().unwrap() {
            if !v[k].is_null() {
                *val = v[k].clone()
            }
        }
        crate::grid::load_layout(&mut p, &v);
        if v["CalendarTransparency"].is_null() {
            p["CalendarTransparency"] = p["Transparency"].clone();
        }
        if let Some(h) = p["ApiHost"].as_str().and_then(|s| s.strip_prefix("dpapi:")) {
            p["ApiHost"] = json!(crypt(h, "", false).ok())
        }
        if p["CoolingDegrees"] == 0 {
            for n in [
                "CoolingDegrees",
                "Warnings",
                "PriorityPulse",
                "Cooling",
                "RainChart",
            ] {
                p[n] = defaults()[n].clone()
            }
        }
    } else {
        p = first_run();
    }
    crate::grid::unify(&mut p);
    if valid(&p).is_err() {
        p = first_run()
    }
    p["Startup"] = json!(startup());
    p
}
pub fn alpha(transparency: &V) -> u32 {
    ((100 - transparency.as_u64().unwrap_or(18).min(75)) * 255 / 100) as u32
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn startup() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>("DeskGlimpse"))
        .is_ok_and(|v| !v.is_empty())
}
fn toggle_start(on: bool) -> std::io::Result<()> {
    let k = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?.0;
    if on {
        let path = std::env::current_exe()?;
        k.set_value("DeskGlimpse", &format!("\"{}\"", path.display()))
    } else {
        match k.delete_value("DeskGlimpse") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}
pub fn commit(old: &V, new: &V) -> Res<()> {
    let change = old["Startup"] != new["Startup"];
    if change {
        toggle_start(new["Startup"] == true).map_err(|_| "无法修改登录启动项")?;
    }
    let r = save(new);
    if change && r.is_err() {
        let _ = toggle_start(old["Startup"] == true);
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_accepts_retired_controller_but_not_unknown_widgets() {
        let mut p = defaults();
        p["Grid"]["sets"][0] = json!(["Clock", "Pad"]);
        assert!(usable("OptionsV4", &serde_json::to_vec(&p).unwrap()));
        p["Grid"]["sets"][0] = json!(["Clock", "unknown"]);
        assert!(!usable("OptionsV4", &serde_json::to_vec(&p).unwrap()));
    }
    #[test]
    fn recovery_uses_valid_backups_without_replacing_newer_edits() {
        let tag = format!("DeskGlimpseRecoveryTest{}", std::process::id());
        let dir = std::env::temp_dir().join(&tag);
        std::fs::create_dir(&dir).unwrap();
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\{tag}");
        let (k, _) = root.create_subkey(&path).unwrap();
        let backup = serde_json::to_vec(&defaults()).unwrap();
        let put = |name: &str, bytes: &[u8]| {
            k.set_raw_value(
                name,
                &RegValue {
                    bytes: bytes.to_vec(),
                    vtype: REG_BINARY,
                },
            )
            .unwrap()
        };
        put("OptionsV4", br#"{"Clock":true}"#);
        std::fs::write(dir.join("OptionsV4.json"), b"{").unwrap();
        std::fs::write(dir.join("OptionsV4.previous.json"), &backup).unwrap();
        std::fs::write(
            dir.join("CalendarMemosV1.json"),
            br#"{"2027-01-01":"note"}"#,
        )
        .unwrap();
        recover_missing(&k, &dir);
        assert_eq!(k.get_raw_value("OptionsV4").unwrap().bytes, backup);
        assert!(k.get_raw_value("CalendarMemosV1").is_ok());
        put("CalendarMemosV1", b"{}");
        let mut newer = defaults();
        newer["Theme"] = json!(2);
        let newer = serde_json::to_vec(&newer).unwrap();
        put("OptionsV4", &newer);
        recover_missing(&k, &dir);
        assert_eq!(k.get_raw_value("OptionsV4").unwrap().bytes, newer);
        assert_eq!(k.get_raw_value("CalendarMemosV1").unwrap().bytes, b"{}");
        drop(k);
        root.delete_subkey(&path).unwrap();
        for name in [
            "OptionsV4.json",
            "OptionsV4.previous.json",
            "CalendarMemosV1.json",
        ] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn protection() {
        let h = "demo.qweatherapi.com";
        let m = crypt("abcdefgh", h, true).unwrap();
        assert_eq!(crypt(&m, h, false).unwrap(), "abcdefgh");
        assert!(crypt(&m, "bad", false).is_err());
        assert!(host_ok(h));
        assert!(!host_ok("example.com/a.qweatherapi.com"))
    }
    #[test]
    fn device_labels() {
        let p = defaults();
        let renamed = draft(&p, &json!({"options":{"AudioName":"TWS"}}), false).unwrap();
        assert_eq!(renamed["AudioName"], "TWS");
        let reset = draft(&renamed, &json!({"options":{"AudioName":""}}), false).unwrap();
        assert_eq!(reset["AudioName"], "");
        assert_eq!(renamed["AudioName"], "TWS");
    }
    #[test]
    fn draft_isolation() {
        let p = defaults();
        let v = draft(
            &p,
            &json!({"options":{"Scale":135,"ProtectedKey":"bad","Font":"Segoe UI"}}),
            false,
        )
        .unwrap();
        assert_eq!(v["Scale"], 135);
        assert_eq!(p["Scale"], 100);
        assert!(v["ProtectedKey"].is_null());
    }
    #[test]
    fn hosts() {
        for h in [
            "qweatherapi.com",
            "a.qweatherapi.com.other",
            "a.qweatherapi.com:444",
            "invalid@demo.qweatherapi.com",
            "xyz/abc.qweatherapi.com",
        ] {
            assert!(!host_ok(h))
        }
    }
    #[test]
    fn bounds() {
        let mut p = defaults();
        assert!(valid(&p).is_ok());
        p["Scale"] = json!(161);
        assert!(valid(&p).is_err())
    }
}
