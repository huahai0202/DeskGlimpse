//! DDC/CI for external panels and Windows WMI for internal displays.
//! Only run on a worker. A write must match the screen the user dragged.
use crate::{V, desktop, json, ui::s};
use serde::Deserialize;
use windows::{
    Win32::{Devices::Display::*, Foundation::POINT, Graphics::Gdi::*},
    core::PCWSTR,
};
use wmi::WMIConnection;

fn target(lo: u32, hi: u32, pct: u32) -> u32 {
    lo + (((hi - lo) as u64 * pct.min(100) as u64 + 50) / 100) as u32
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Monitor {
    instance_name: String,
    user_friendly_name: Option<Vec<u16>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Panel {
    instance_name: String,
    current_brightness: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PanelMethods {
    instance_name: String,
    #[serde(rename = "__Path")]
    path: String,
}

const SET_BRIGHTNESS: &str = "WmiSetBrightness";

fn brightness_args(con: &WMIConnection, level: u32) -> Option<wmi::IWbemClassWrapper> {
    let class = con.get_object("WmiMonitorBrightnessMethods").ok()?;
    let args = class
        .get_method(SET_BRIGHTNESS)
        .ok()??
        .spawn_instance()
        .ok()?;
    args.put_property("Timeout", 0u32).ok()?;
    args.put_property("Brightness", level.min(100) as u8).ok()?;
    Some(args)
}

fn active_methods(con: &WMIConnection) -> wmi::WMIResult<Vec<PanelMethods>> {
    con.raw_query("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE")
}

fn set_panel(con: &WMIConnection, id: &str, level: u32) -> bool {
    let Ok(methods) = active_methods(con) else {
        return false;
    };
    let Some(panel) = methods.iter().find(|m| m.instance_name == id) else {
        return false;
    };
    // Use the provider's object path, never concatenate a device ID into WQL.
    let Some(args) = brightness_args(con, level) else {
        return false;
    };
    let result = con
        .exec_method(&panel.path, SET_BRIGHTNESS, Some(&args))
        .ok()
        .flatten()
        .and_then(|out| out.get_property("ReturnValue").ok());
    matches!(result, Some(wmi::Variant::UI4(0) | wmi::Variant::I4(0)))
}

fn internal(write: Option<(&str, u32)>) -> V {
    let Ok(con) = WMIConnection::with_namespace_path(r"ROOT\WMI") else {
        return V::Null;
    };
    let mut names = json!({});
    if let Ok(monitors) =
        con.raw_query::<Monitor>("SELECT InstanceName, UserFriendlyName FROM WmiMonitorID")
    {
        for m in monitors {
            if let (Some(model), Some(raw)) =
                (m.instance_name.split('\\').nth(1), m.user_friendly_name)
            {
                let name = String::from_utf16_lossy(&raw);
                let name = name.trim_end_matches('\0').trim();
                if !name.is_empty() {
                    names[model] = json!(name);
                }
            }
        }
    }
    let ok = write.is_some_and(|(id, level)| set_panel(&con, id, level));
    if ok {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let rows: Vec<_> = con
        .raw_query::<Panel>(
            "SELECT InstanceName, CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE",
        )
        .unwrap_or_default()
        .into_iter()
        .map(|p| json!({"id":p.instance_name,"level":p.current_brightness}))
        .collect();
    json!({"names":names,"rows":rows,"ok":ok})
}
struct Handles(Vec<PHYSICAL_MONITOR>);
impl Drop for Handles {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyPhysicalMonitors(&self.0);
        }
    }
}
pub fn scan(write: Option<(&str, u32)>) -> V {
    let wmi = internal(write.filter(|(key, _)| key.starts_with("DISPLAY\\")));
    let mut ok = false;
    let mut rows = Vec::new();
    for screen in desktop::screens() {
        let pt = POINT {
            x: screen.bounds.left,
            y: screen.bounds.top,
        };
        unsafe {
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONULL);
            let mut count = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(mon, &mut count).is_err()
                || !(1..=32).contains(&count)
            {
                continue;
            }
            let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(mon, &mut list).is_err() {
                continue;
            }
            let handles = Handles(list);
            for (i, item) in handles.0.iter().enumerate() {
                let handle = item.hPhysicalMonitor;
                let (mut lo, mut val, mut hi) = (0, 0, 0);
                if GetMonitorBrightness(handle, &mut lo, &mut val, &mut hi) == 0 || hi <= lo {
                    continue;
                }
                let mut dev = DISPLAY_DEVICEW {
                    cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                    ..Default::default()
                };
                let device = crate::devices::wide(&screen.id);
                let _ = EnumDisplayDevicesW(PCWSTR(device.as_ptr()), i as u32, &mut dev, 1);
                let key = String::from_utf16_lossy(
                    dev.DeviceID.split(|n| *n == 0).next().unwrap_or_default(),
                );
                let model = key.split('#').nth(1).unwrap_or("");
                let id = format!("ddc:{}:{i}:{key}", screen.id);
                let mut name = s(&wmi["names"][model]).to_string();
                if name.is_empty() {
                    name = format!("外接显示器 {}", rows.len() + 1)
                }
                if let Some((wanted, pct)) = write
                    && wanted == id
                {
                    // Some panels acknowledge writes late or report an error despite applying them.
                    let expected = target(lo, hi, pct);
                    let _ = SetMonitorBrightness(handle, expected);
                    for delay in [130, 220, 350, 500] {
                        std::thread::sleep(std::time::Duration::from_millis(delay));
                        let (mut l, mut v, mut h) = (0, 0, 0);
                        if GetMonitorBrightness(handle, &mut l, &mut v, &mut h) != 0 && h > l {
                            (lo, val, hi) = (l, v, h);
                            if val == expected {
                                ok = true;
                                break;
                            }
                        }
                    }
                }
                if hi <= lo {
                    continue;
                }
                let level = (100. * val.saturating_sub(lo) as f64 / (hi - lo) as f64)
                    .round()
                    .min(100.) as u32;
                rows.push(json!({"name":name,"id":id,"level":level,"kind":"DDC/CI"}));
            }
        }
    }
    for mut row in wmi["rows"].as_array().cloned().unwrap_or_default() {
        if let Some((id, pct)) = write
            && row["id"] == id
        {
            ok = row["level"] == pct
                || wmi["ok"] == true
                    && row["level"]
                        .as_u64()
                        .is_some_and(|n| n.abs_diff(pct as u64) <= 1);
        }
        row["name"] = json!("内置显示器");
        row["kind"] = json!("WMI");
        rows.push(row);
    }
    let note = if write.is_some() && !ok {
        "未能调节，稍后自动更新"
    } else if rows.is_empty() {
        "未找到可控屏幕，请检查 DDC/CI"
    } else {
        "拖动滑块，松开后应用"
    };
    json!({"rows":rows,"note":note})
}
#[cfg(test)]
mod tests {
    #[test]
    fn brightness_range() {
        assert_eq!(super::target(10, 90, 50), 50);
        assert_eq!(super::target(10, 90, 120), 90);
        assert_eq!(super::target(10, 90, 0), 10);
    }
    #[test]
    #[ignore = "read-only local display probe"]
    fn local_display() {
        let con = wmi::WMIConnection::with_namespace_path(r"ROOT\WMI").unwrap();
        let methods = super::active_methods(&con).unwrap();
        // Prepare a local input object only. Never invoke the setter in this test.
        let args = super::brightness_args(&con, 120).unwrap();
        assert!(matches!(
            args.get_property("Brightness"),
            Ok(wmi::Variant::UI1(100))
        ));
        assert!(matches!(
            args.get_property("Timeout"),
            Ok(wmi::Variant::UI4(0))
        ));
        let v = super::scan(None);
        let rows = v["rows"].as_array().unwrap();
        for row in rows {
            if row["kind"] == "WMI" {
                assert!(
                    methods
                        .iter()
                        .any(|m| row["id"] == m.instance_name && !m.path.is_empty())
                );
            }
            println!("{} {} {}", row["kind"], row["name"], row["level"]);
        }
        assert!(
            rows.iter()
                .all(|r| r["level"].as_u64().is_some_and(|n| n <= 100))
        );
    }
}
