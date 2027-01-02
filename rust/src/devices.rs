//! Bluetooth audio battery queries.
use serde_json::{Value as V, json};
use std::{mem::size_of, time::Duration};
use windows::{
    Devices::{Enumeration::DeviceInformation, Power::Battery},
    Foundation::IPropertyValue,
    System::Power::BatteryStatus,
    core::{GUID, HSTRING, Interface},
};
type H = isize;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(s.split(|&c| c == 0).next().unwrap_or_default())
}
#[repr(C)]
struct Key(GUID, u32);
#[repr(C)]
struct Search {
    size: i32,
    auth: i32,
    remembered: i32,
    unknown: i32,
    connected: i32,
    inquiry: i32,
    timeout: u8,
    radio: H,
}
#[repr(C)]
struct Device {
    size: u32,
    address: u64,
    class: u32,
    connected: i32,
    remembered: i32,
    auth: i32,
    times: [u64; 4],
    name: [u16; 248],
}
#[link(name = "Bthprops")]
unsafe extern "system" {
    fn BluetoothFindFirstDevice(s: &Search, d: &mut Device) -> H;
    fn BluetoothFindNextDevice(h: H, d: &mut Device) -> i32;
    fn BluetoothFindDeviceClose(h: H) -> i32;
}
#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_ID_List_SizeW(n: &mut u32, b: *const u16, f: u32) -> u32;
    fn CM_Get_Device_ID_ListW(b: *const u16, data: *mut u16, n: u32, f: u32) -> u32;
    fn CM_Locate_DevNodeW(n: &mut u32, id: *const u16, f: u32) -> u32;
    fn CM_Get_DevNode_PropertyW(
        n: u32,
        k: &Key,
        t: &mut u32,
        d: *mut u8,
        len: &mut u32,
        f: u32,
    ) -> u32;
}
fn list(bus: &str) -> Vec<String> {
    unsafe {
        let name = wide(bus);
        for _ in 0..3 {
            let mut n = 0;
            let e = CM_Get_Device_ID_List_SizeW(&mut n, name.as_ptr(), 257);
            if e != 0 || !(2..=16000000).contains(&n) {
                break;
            }
            let mut b = vec![0; n as usize];
            let e = CM_Get_Device_ID_ListW(name.as_ptr(), b.as_mut_ptr(), n, 257);
            if e == 0 {
                return b
                    .split(|&c| c == 0)
                    .filter(|s| !s.is_empty())
                    .map(|s| string(s).to_ascii_uppercase())
                    .collect();
            }
        }
        vec![]
    }
}
fn prop(id: &str, g: u128, index: u32, kind: u32) -> Option<Vec<u8>> {
    unsafe {
        let (mut n, mut t, mut l) = (0, 0, 1024);
        let mut d = vec![0; 1024];
        if CM_Locate_DevNodeW(&mut n, wide(id).as_ptr(), 0) != 0
            || CM_Get_DevNode_PropertyW(
                n,
                &Key(GUID::from_u128(g), index),
                &mut t,
                d.as_mut_ptr(),
                &mut l,
                0,
            ) != 0
            || t != kind
        {
            return None;
        }
        d.truncate(l as usize);
        Some(d)
    }
}
fn charging(id: &str) -> Option<bool> {
    let c = prop(id, 0x8c7ed2063f8a4827b3abae9e1faefc6c, 2, 13)?;
    if c.len() != 16 || c[..8] == [0; 8] {
        return None;
    }
    let key = HSTRING::from("System.Devices.ContainerId");
    let props: windows_collections::IIterable<HSTRING> = vec![key.clone()].into();
    let q = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(
        &Battery::GetDeviceSelector().ok()?,
        &props,
    )
    .ok()?;
    for _ in 0..45 {
        if q.Status().ok()?.0 != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20))
    }
    for d in q.GetResults().ok()? {
        let Ok(v) = d.Properties().ok()?.Lookup(&key) else {
            continue;
        };
        let Ok(g) = v.cast::<IPropertyValue>().and_then(|v| v.GetGuid()) else {
            continue;
        };
        if unsafe { std::mem::transmute::<GUID, [u8; 16]>(g) } != c.as_slice() {
            continue;
        }
        let op = Battery::FromIdAsync(&d.Id().ok()?).ok()?;
        for _ in 0..30 {
            if op.Status().ok()?.0 != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20))
        }
        if op.GetResults().ok()?.GetReport().ok()?.Status().ok()? == BatteryStatus::Charging {
            return Some(true);
        }
    }
    Some(false)
}
fn init() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
}
pub fn audio() -> V {
    init();
    unsafe {
        let mut s: Search = std::mem::zeroed();
        s.size = size_of::<Search>() as _;
        s.connected = 1;
        let mut d: Device = std::mem::zeroed();
        d.size = size_of::<Device>() as _;
        let mut found = vec![];
        let h = BluetoothFindFirstDevice(&s, &mut d);
        if h != 0 {
            let ids = list("BTHENUM");
            loop {
                let addr = format!("&{:012X}_", d.address);
                let mut services: Vec<_> = ids.iter().filter(|id| id.contains(&addr)).collect();
                if d.connected != 0
                    && services.iter().any(|id| {
                        ["111E", "110B", "1108"]
                            .iter()
                            .any(|p| id.starts_with(&format!(r"BTHENUM\{{0000{p}-")))
                    })
                {
                    let first = services[0].clone();
                    services.sort_by_key(|id| !id.starts_with(r"BTHENUM\{0000111E-"));
                    let pct = services.iter().find_map(|id| {
                        prop(id, 0x104ea3196ee24701bd478ddbf425bbe5, 2, 3)
                            .and_then(|b| b.first().copied())
                            .filter(|&x| x <= 100)
                    });
                    found.push((pct.is_none(), string(&d.name), pct, first));
                }
                if BluetoothFindNextDevice(h, &mut d) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(h);
        }
        found.sort();
        let items: Vec<_> = found
            .iter()
            .map(|(_, name, pct, id)| {
                let status = if charging(id) == Some(true) {
                    "充电中"
                } else {
                    match pct {
                        None => "未上报电量",
                        Some(0..=20) => "电量低",
                        _ => "已连接",
                    }
                };
                json!({"name":name,"pct":pct,"status":status,"online":true})
            })
            .collect();
        if let Some(first) = items.first() {
            let mut audio = first.clone();
            audio["items"] = V::Array(items);
            audio
        } else {
            json!({"status":"未连接"})
        }
    }
}
