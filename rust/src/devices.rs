//! One-shot battery queries. Never acquire the controller for ordinary game input.
use serde_json::{Value as V, json};
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    Devices::{Enumeration::DeviceInformation, Power::Battery},
    Foundation::IPropertyValue,
    Gaming::Input::RawGameController,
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
    fn CM_Get_Device_Interface_List_SizeW(n: &mut u32, cls: &GUID, id: usize, f: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(cls: &GUID, id: usize, data: *mut u16, n: u32, f: u32) -> u32;
}
fn list(bus: &str) -> Vec<String> {
    unsafe {
        let name = wide(bus);
        let mut cls = GUID::zeroed();
        let hid = bus == "HID";
        if hid {
            HidD_GetHidGuid(&mut cls)
        }
        for _ in 0..3 {
            let mut n = 0;
            let e = if hid {
                CM_Get_Device_Interface_List_SizeW(&mut n, &cls, 0, 0)
            } else {
                CM_Get_Device_ID_List_SizeW(&mut n, name.as_ptr(), 257)
            };
            if e != 0 || !(2..=16000000).contains(&n) {
                break;
            }
            let mut b = vec![0; n as usize];
            let e = if hid {
                CM_Get_Device_Interface_ListW(&cls, 0, b.as_mut_ptr(), n, 0)
            } else {
                CM_Get_Device_ID_ListW(name.as_ptr(), b.as_mut_ptr(), n, 257)
            };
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
#[repr(C)]
#[derive(Default)]
struct Ov {
    internal: usize,
    high: usize,
    offset: u64,
    event: H,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(p: *const u16, a: u32, s: u32, attr: usize, d: u32, f: u32, t: H) -> H;
    fn ReadFile(h: H, d: *mut u8, n: u32, c: usize, o: &mut Ov) -> i32;
    fn WriteFile(h: H, d: *const u8, n: u32, c: usize, o: &mut Ov) -> i32;
    fn DeviceIoControl(
        h: H,
        code: u32,
        d: *const u8,
        n: u32,
        out: *mut u8,
        m: u32,
        c: &mut u32,
        o: usize,
    ) -> i32;
    fn GetOverlappedResult(h: H, o: &mut Ov, n: &mut u32, w: i32) -> i32;
    fn CancelIoEx(h: H, o: &mut Ov) -> i32;
    fn CreateEventW(a: usize, m: i32, i: i32, name: usize) -> H;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn CloseHandle(h: H) -> i32;
    fn LoadLibraryW(p: *const u16) -> H;
    fn GetProcAddress(h: H, n: usize) -> usize;
    fn FreeLibrary(h: H) -> i32;
}
#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_GetHidGuid(g: &mut GUID);
    fn HidD_GetProductString(h: H, b: *mut u16, n: u32) -> u8;
    fn HidD_GetPreparsedData(h: H, d: &mut H) -> u8;
    fn HidD_FreePreparsedData(d: H) -> u8;
    fn HidP_GetCaps(d: H, c: *mut u16) -> i32;
}
#[link(name = "fltlib")]
unsafe extern "system" {
    fn FilterConnectCommunicationPort(
        p: *const u16,
        a: u32,
        c: usize,
        l: u16,
        s: usize,
        h: &mut H,
    ) -> i32;
    fn FilterGetMessage(h: H, b: *mut u8, n: u32, o: &mut Ov) -> i32;
}
#[link(name = "xinput")]
unsafe extern "system" {
    fn XInputGetBatteryInformation(slot: u32, t: u8, b: &mut [u8; 2]) -> u32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn vader(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.contains("FLYDIGI") && n.replace(' ', "").contains("VADER4")
}
fn bars(m: u8, l: u8) -> i32 {
    let full = if m == 91 { 4 } else { 5 };
    i32::from(l.min(full)) * 100 / i32::from(full)
}
fn online(pct: Option<i32>, level: Option<u8>, power: bool, charging: bool) -> V {
    let status = if charging && pct != Some(100) {
        "充电中"
    } else if power || charging {
        "已接电"
    } else {
        "已连接"
    };
    json!({"online":true,"pct":pct,"level":level,"status":status})
}
fn decode_hid(b: &[u8]) -> Option<V> {
    if b.len() != 32 || b[0] != 4 || b[15] != 0xec || b[11] > 6 {
        return None;
    }
    let cable = (b[3] == 91 && b[13] <= 1).then_some(b[13] == 1);
    let mut v = online(
        (b[11] != 6).then(|| bars(b[3], b[11])),
        None,
        cable == Some(true),
        b[11] == 6,
    );
    v["cable"] = json!(cable);
    Some(v)
}
fn decode_x(b: &[u8]) -> Option<(i32, Option<bool>)> {
    if b.len() != 64 || b[46..48] != [0xa5, 0x10] || !matches!(b[48], 85 | 91 | 105) {
        return None;
    }
    let raw = b[55];
    if b[48] == 91 && (1..=5).contains(&raw) {
        return Some((bars(91, raw), (b[57] <= 1).then_some(b[57] == 1)));
    }
    (98..=114)
        .contains(&raw)
        .then_some((raw as i32 - 98) * 100 / 16)
        .map(|v| (v, None))
}
// Drain cancelled I/O before releasing the stack buffers or event.
fn transfer(
    h: H,
    end: Instant,
    start: impl FnOnce(&mut Ov) -> bool,
    send: impl FnOnce() -> bool,
) -> Option<usize> {
    unsafe {
        let event = Handle(CreateEventW(0, 1, 0, 0));
        if event.0 == 0 {
            return None;
        }
        let mut o = Ov {
            event: event.0,
            ..Default::default()
        };
        let mut n = 0;
        if !start(&mut o) {
            return None;
        }
        if !send()
            || WaitForSingleObject(
                event.0,
                end.saturating_duration_since(Instant::now()).as_millis() as u32,
            ) != 0
        {
            CancelIoEx(h, &mut o);
            GetOverlappedResult(h, &mut o, &mut n, 1);
            return None;
        }
        (GetOverlappedResult(h, &mut o, &mut n, 1) != 0).then_some(n as usize)
    }
}
fn hid(path: &str) -> Option<V> {
    unsafe {
        let file = Handle(CreateFileW(
            wide(path).as_ptr(),
            0xc0000000,
            3,
            0,
            3,
            0x40000000,
            0,
        ));
        let h = file.0;
        let mut name = [0; 128];
        let mut meta = 0;
        let mut caps = [0; 64];
        if h == -1
            || HidD_GetProductString(h, name.as_mut_ptr(), 256) == 0
            || !vader(&string(&name))
            || HidD_GetPreparsedData(h, &mut meta) == 0
        {
            return None;
        }
        let ok = HidP_GetCaps(meta, caps.as_mut_ptr()) >= 0;
        HidD_FreePreparsedData(meta);
        if !ok || caps[..4] != [1, 0xffa0, 32, 32] {
            return None;
        }
        let end = Instant::now() + Duration::from_millis(400);
        let mut cmd = [0u8; 32];
        cmd[..2].copy_from_slice(&[5, 0xec]);
        let pending = || std::io::Error::last_os_error().raw_os_error() == Some(997);
        transfer(
            h,
            end,
            |o| WriteFile(h, cmd.as_ptr(), 32, 0, o) != 0 || pending(),
            || true,
        )?;
        while Instant::now() < end {
            let mut b = [0; 32];
            let n = transfer(
                h,
                end,
                |o| ReadFile(h, b.as_mut_ptr(), 32, 0, o) != 0 || pending(),
                || true,
            )?;
            if let Some(v) = decode_hid(b.get(..n)?) {
                return Some(v);
            }
        }
        None
    }
}
fn vendor() -> Option<(i32, Option<bool>)> {
    unsafe {
        let f = Handle(CreateFileW(
            wide(r"\\.\XboxFilter").as_ptr(),
            0xc0000000,
            0,
            0,
            3,
            128,
            0,
        ));
        if f.0 == -1 {
            return None;
        }
        let mut port = 0;
        if FilterConnectCommunicationPort(wide(r"\XboxFilterPort").as_ptr(), 0, 0, 0, 0, &mut port)
            != 0
        {
            return None;
        }
        let h = Handle(port);
        let mut count = 0;
        let mut ready = [0; 4];
        if DeviceIoControl(
            f.0,
            0xc07fe008,
            std::ptr::null(),
            0,
            ready.as_mut_ptr(),
            4,
            &mut count,
            0,
        ) == 0
            || ready == [0; 4]
        {
            return None;
        }
        let mut cmd = [0; 15];
        cmd[0] = 0xa5;
        cmd[1] = 16;
        cmd[14] = 0xb5;
        let end = Instant::now() + Duration::from_millis(450);
        let mut sent = false;
        while Instant::now() < end {
            let mut b = [0; 64];
            let n = transfer(
                h.0,
                end,
                |o| {
                    matches!(
                        FilterGetMessage(h.0, b.as_mut_ptr(), 64, o) as u32,
                        0 | 0x800703e5
                    )
                },
                || {
                    if sent {
                        return true;
                    }
                    sent = true;
                    DeviceIoControl(
                        f.0,
                        0xc07fe004,
                        cmd.as_ptr(),
                        15,
                        std::ptr::null_mut(),
                        0,
                        &mut count,
                        0,
                    ) != 0
                },
            )?;
            if let Some(v) = decode_x(b.get(..n)?) {
                return Some(v);
            }
        }
        None
    }
}
fn system_power() -> Option<(Option<i32>, bool)> {
    let mut all = RawGameController::RawGameControllers().ok()?;
    if all.Size().ok()? == 0 {
        std::thread::sleep(Duration::from_millis(400));
        all = RawGameController::RawGameControllers().ok()?
    }
    let mut matching = all
        .into_iter()
        .filter(|d| d.HardwareVendorId() == Ok(0x045e) && d.HardwareProductId() == Ok(0x028e));
    let d = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    let b = d.TryGetBatteryReport().ok()?;
    let s = b.Status().ok()?;
    if s == BatteryStatus::NotPresent {
        return None;
    }
    let pct = (|| {
        let r = b.RemainingCapacityInMilliwattHours().ok()?.Value().ok()?;
        let f = b.FullChargeCapacityInMilliwattHours().ok()?.Value().ok()?;
        (f > 0 && r >= 0 && r <= f).then(|| (r as f64 * 100. / f as f64).round() as i32)
    })();
    Some((pct, s == BatteryStatus::Charging))
}
fn xbox() -> Option<V> {
    unsafe {
        let lib = LoadLibraryW(wide("xinput1_4.dll").as_ptr());
        if lib == 0 {
            return None;
        }
        let addr = GetProcAddress(lib, 108);
        let mut slots = vec![];
        if addr != 0 {
            let caps: unsafe extern "system" fn(u32, u32, u32, *mut u16) -> u32 =
                std::mem::transmute(addr);
            for i in 0..4 {
                let mut c = [0; 32];
                if caps(1, i, 0, c.as_mut_ptr()) == 0 && c[10..12] == [0x045e, 0x028e] {
                    slots.push(i)
                }
            }
        }
        FreeLibrary(lib);
        if slots.len() != 1 {
            return None;
        }
        let reading = crate::battery_cache::read().or_else(vendor);
        let (pct, charge) = system_power().unwrap_or_default();
        if let Some((v, power)) = reading {
            let mut r = online(Some(v), None, power == Some(true), charge);
            r["cable"] = json!(power);
            return Some(r);
        }
        let mut b = [0; 2];
        let ok = XInputGetBatteryInformation(slots[0], 0, &mut b) == 0;
        let pct = pct.filter(|&p| p < 100);
        Some(online(
            pct,
            (pct.is_none() && ok && matches!(b[0], 2 | 3) && b[1] <= 3).then_some(b[1]),
            false,
            charge,
        ))
    }
}
// Confirm a dropped sample off the UI thread before replacing a valid bar.
fn suspect_drop(previous: &V, next: &V) -> bool {
    let positive = |v: &V| {
        v["pct"]
            .as_u64()
            .or_else(|| v["level"].as_u64())
            .unwrap_or(0)
            > 0
    };
    positive(previous)
        && (next["mode"].is_null() || previous["mode"] == next["mode"])
        && (!positive(next) || previous["pct"].is_number() && !next["pct"].is_number())
}
// Retry on the next service cycle. Never carry a percentage across modes.
#[derive(Default)]
pub struct PadFilter {
    missing: Option<Instant>,
}
impl PadFilter {
    pub fn hold(&mut self, previous: &V, next: &V, now: Instant) -> bool {
        if !suspect_drop(previous, next) {
            self.missing = None;
            return false;
        }
        let absent = next["status"] == "未连接";
        let since = self.missing.get_or_insert(now);
        let limit = if absent || next["pct"] == 0 { 3 } else { 15 };
        if now.duration_since(*since) < Duration::from_secs(limit) {
            true
        } else {
            self.missing = None;
            false
        }
    }
}
pub fn pad() -> V {
    init();
    let (matched, count) = controllers();
    let mut value = match matched {
        [false, false] => return json!({"status":"未连接"}),
        [true, false] if count[0] == 1 => {
            let paths: Vec<_> = list("HID")
                .into_iter()
                .filter(|p| p.contains("HID#VID_04B4&PID_2412&MI_02#"))
                .collect();
            if paths.len() == 1 {
                hid(&paths[0]).or_else(|| hid(&paths[0]))
            } else {
                None
            }
        }
        [false, true] if count[1] == 1 => xbox(),
        _ => None,
    }
    .unwrap_or_else(|| json!({"status":"已识别"}));
    value["mode"] = json!(match matched {
        [true, false] => "DInput",
        [false, true] => "XInput",
        _ => "",
    });
    value["link"] = json!(match value["cable"].as_bool() {
        Some(true) => "有线",
        Some(false) => "2.4G",
        None => "",
    });
    value
}
fn controllers() -> ([bool; 2], [usize; 2]) {
    let ids = list("USB");
    let mut count = [0; 2];
    let mut matched = [false; 2];
    for (i, prefix) in [r"USB\VID_04B4&PID_2412\", r"USB\VID_045E&PID_028E\"]
        .into_iter()
        .enumerate()
    {
        for id in ids.iter().filter(|s| s.starts_with(prefix)) {
            count[i] += 1;
            if let Some(b) = prop(id, 0x540b947e8b4045bca8a26a0b894cbda2, 4, 18) {
                matched[i] |= vader(&string(
                    &b.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|v| u16::from_le_bytes([v[0], v[1]]))
                        .collect::<Vec<_>>(),
                ))
            }
        }
    }
    (matched, count)
}
pub fn query_receiver() -> Option<(i32, Option<bool>)> {
    let (matched, count) = controllers();
    if matched == [false, true] && count[1] == 1 {
        vendor()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pad_timeout_recovery_and_disconnect() {
        let mut filter = PadFilter::default();
        let prev = json!({"mode":"XInput","pct":100});
        let lost = json!({"mode":"XInput","level":0});
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        assert!(filter.hold(&prev, &lost, at(0)));
        assert!(filter.hold(&prev, &lost, at(6)));
        assert!(!filter.hold(&prev, &prev, at(8)));
        assert!(filter.hold(&prev, &lost, at(15)));
        assert!(!filter.hold(&prev, &lost, at(30)));
        let off = json!({"status":"未连接"});
        assert!(filter.hold(&prev, &off, at(31)));
        assert!(!filter.hold(&prev, &off, at(34)));
        let empty = json!({"mode":"XInput","pct":0});
        assert!(filter.hold(&prev, &empty, at(35)));
        assert!(!filter.hold(&prev, &empty, at(38)));
        assert!(filter.hold(&prev, &lost, at(40)));
        assert!(!filter.hold(&prev, &json!({"mode":"DInput","pct":25}), at(41)));
    }
    #[test]
    fn confirm_only_transient_drops() {
        let prev = json!({"mode":"XInput","pct":100});
        for sample in [
            json!({"status":"未连接"}),
            json!({"mode":"XInput","pct":0}),
            json!({"mode":"XInput","level":0}),
            json!({"mode":"XInput","level":3}),
        ] {
            assert!(suspect_drop(&prev, &sample));
        }
        assert!(!suspect_drop(&prev, &json!({"mode":"XInput","pct":75})));
        assert!(!suspect_drop(&prev, &json!({"mode":"DInput","pct":0})));
    }
    #[test]
    fn xbox_models() {
        let mut v = [0; 64];
        v[46] = 165;
        v[47] = 16;
        for model in [85, 91, 105] {
            v[48] = model;
            for raw in 98..=114 {
                v[55] = raw;
                assert_eq!(decode_x(&v), Some(((raw as i32 - 98) * 100 / 16, None)))
            }
        }
        v[48] = 92;
        assert_eq!(decode_x(&v), None);
        assert_eq!(online(Some(100), None, true, true)["status"], "已接电");
        assert_eq!(online(Some(75), None, true, false)["status"], "已接电")
    }
    #[test]
    fn hid_cable_is_not_charge_completion() {
        let mut b = [0; 32];
        b[0] = 4;
        b[15] = 236;
        b[3] = 91;
        b[11] = 4;
        b[13] = 1;
        let wired = decode_hid(&b).unwrap();
        assert_eq!(wired["status"], "已接电");
        assert_eq!(wired["cable"], true);
        b[13] = 0;
        let radio = decode_hid(&b).unwrap();
        assert_eq!(radio["cable"], false);
        assert_eq!(radio["status"], "已连接");
        b[3] = 85;
        assert!(decode_hid(&b).unwrap()["cable"].is_null());
    }
    #[test]
    fn hid_levels() {
        let mut v = [0; 32];
        v[0] = 4;
        v[15] = 236;
        v[3] = 91;
        for (i, expected) in [0, 25, 50, 75, 100, 100].iter().enumerate() {
            v[11] = i as u8;
            assert_eq!(decode_hid(&v).unwrap()["pct"], *expected)
        }
        assert!(decode_hid(&v[..31]).is_none());
        v[0] = 3;
        assert!(decode_hid(&v).is_none())
    }
    #[test]
    fn reports() {
        let mut b = [0; 64];
        b[46..49].copy_from_slice(&[165, 16, 91]);
        b[55] = 4;
        b[57] = 1;
        assert_eq!(decode_x(&b), Some((100, Some(true))));
        b[55] = 0;
        assert!(decode_x(&b).is_none());
        assert!(decode_x(&b[..63]).is_none());
        b[0] = 4;
        b[15] = 236;
        b[11] = 6;
        assert_eq!(decode_hid(&b[..32]).unwrap()["status"], "充电中");
        b[11] = 7;
        assert!(decode_hid(&b[..32]).is_none());
        assert_eq!(bars(91, 3), 75);
        assert_eq!(bars(85, 3), 60)
    }
}
