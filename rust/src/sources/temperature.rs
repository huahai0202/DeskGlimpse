use super::{V, text};
use nvml_wrapper::{Nvml, enum_wrappers::device::TemperatureSensor};
use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Sensor {
    identifier: String,
    value: Option<f32>,
}

fn peaks(rows: &[Sensor]) -> [Option<f32>; 2] {
    let mut high = [None, None];
    for row in rows {
        let Some(value) = row.value.filter(|v| v.is_finite()) else {
            continue;
        };
        let id = row.identifier.to_ascii_lowercase();
        for (i, key) in ["cpu", "gpu"].iter().enumerate() {
            if id.contains(key) {
                high[i] = Some(high[i].map_or(value, |prev| f32::max(prev, value)));
            }
        }
    }
    high
}

fn nvidia() -> Vec<u32> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    // Only load the driver library from Windows' system directory.
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Vec::new();
    }
    let path = PathBuf::from(OsString::from_wide(&buf[..n])).join("nvml.dll");
    let Ok(nvml) = Nvml::builder().lib_path(path.as_os_str()).init() else {
        return Vec::new();
    };
    (0..nvml.device_count().unwrap_or(0))
        .filter_map(|i| {
            nvml.device_by_index(i)
                .ok()?
                .temperature(TemperatureSensor::Gpu)
                .ok()
        })
        .collect()
}

pub(super) fn temperature() -> V {
    let sensors = WMIConnection::with_namespace_path(r"ROOT\LibreHardwareMonitor")
        .and_then(|con| {
            con.raw_query::<Sensor>(
                "SELECT Identifier, Value FROM Sensor WHERE SensorType = 'Temperature'",
            )
        })
        .unwrap_or_default();
    let [cpu, gpu] = peaks(&sensors);
    let mut labels = Vec::new();
    if let Some(v) = cpu {
        labels.push(format!("CPU {v:.0}°C"));
    }
    if let Some(v) = gpu {
        labels.push(format!("GPU {v:.0}°C"));
    } else {
        labels.extend(nvidia().iter().map(|v| format!("GPU {v}°C")));
    }
    if labels.is_empty() {
        text("未检测到传感器")
    } else {
        let mut result = text(labels.join("   "));
        if labels.len() == 1 {
            result["sub"] = if gpu.is_none() && cpu.is_none() {
                "NVIDIA"
            } else {
                "LibreHardwareMonitor"
            }
            .into();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sensor_peaks() {
        let rows = [
            ("/CPU/0", Some(41.)),
            ("/cpu/1", Some(51.)),
            ("/gpu/0", Some(48.)),
            ("/gpu/1", None),
            ("/cpu/2", Some(f32::NAN)),
            ("/disk/0", Some(90.)),
        ]
        .map(|(id, value)| Sensor {
            identifier: id.into(),
            value,
        });
        assert_eq!(peaks(&rows), [Some(51.), Some(48.)]);
        assert_eq!(peaks(&[]), [None, None]);
    }
    #[test]
    #[ignore = "read-only local temperature probe"]
    fn local_temperature() {
        println!("{}", temperature());
    }
}
