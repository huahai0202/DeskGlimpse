//! DDC/CI for external panels and Windows WMI for internal displays.
//! Only run on a worker. A write must match the screen the user dragged.
use crate::{V, desktop, json, ui::s};
use std::{os::windows::process::CommandExt, process::Command};
use windows::{
    Win32::{Devices::Display::*, Foundation::POINT, Graphics::Gdi::*},
    core::PCWSTR,
};

fn target(lo: u32, hi: u32, pct: u32) -> u32 {
    lo + (((hi - lo) as u64 * pct.min(100) as u64 + 50) / 100) as u32
}
fn internal(write: Option<(&str, u32)>) -> V {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return V::Null;
    };
    // Instance identifiers are data, never interpolated into PowerShell.
    let mut cmd = Command::new(
        std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    let (id, level) = write.unwrap_or(("", 0));
    let script = r#"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference='SilentlyContinue'
$names=@{}
Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorID -OperationTimeoutSec 3 | ForEach-Object {
    $names[$_.InstanceName.Split('\')[1]]=-join ($_.UserFriendlyName | Where-Object {$_} | ForEach-Object {[char]$_})
}
$ok=$false
if($env:DG_PANEL){
 $m=Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods -OperationTimeoutSec 3 | Where-Object { $_.InstanceName -eq $env:DG_PANEL -and $_.Active }
 if($m){$result=Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{Timeout=[uint32]0;Brightness=[byte]$env:DG_VALUE} -OperationTimeoutSec 3
 $ok=($null -ne $result -and $result.ReturnValue -eq 0);Start-Sleep -Milliseconds 200}
}
$rows=@(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness -OperationTimeoutSec 3 | Where-Object Active | ForEach-Object {
 @{id=$_.InstanceName;level=[int]$_.CurrentBrightness}
})
@{names=$names;rows=$rows;ok=$ok}|ConvertTo-Json -Depth 4 -Compress
"#;
    cmd.creation_flags(0x08000000)
        .env("DG_PANEL", id)
        .env("DG_VALUE", level.min(100).to_string())
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()
        .and_then(|out| serde_json::from_slice(&out.stdout).ok())
        .unwrap_or_default()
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
        let v = super::scan(None);
        let rows = v["rows"].as_array().unwrap();
        for row in rows {
            println!("{} {} {}", row["kind"], row["name"], row["level"]);
        }
        assert!(
            rows.iter()
                .all(|r| r["level"].as_u64().is_some_and(|n| n <= 100))
        );
    }
}
