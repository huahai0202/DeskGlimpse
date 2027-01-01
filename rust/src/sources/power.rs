use super::{Duration, Instant, V, json};
use windows::core::GUID;

const GROUP: GUID = GUID::from_u128(0xde830923_a562_41af_a086_e3a2c6bad2da);
const THRESHOLD: GUID = GUID::from_u128(0xe69653ca_cf7f_4f05_aa73_cb833fa90ad4);
#[link(name = "PowrProf")]
unsafe extern "system" {
    fn PowerGetActiveScheme(root: usize, scheme: *mut *mut GUID) -> u32;
    fn PowerReadDCValueIndex(
        root: usize,
        scheme: *const GUID,
        group: *const GUID,
        key: *const GUID,
        value: *mut u32,
    ) -> u32;
    fn PowerWriteDCValueIndex(
        root: usize,
        scheme: *const GUID,
        group: *const GUID,
        key: *const GUID,
        value: u32,
    ) -> u32;
    fn PowerSetActiveScheme(root: usize, scheme: *const GUID) -> u32;
}
fn threshold(request: Option<u32>) -> Option<u32> {
    unsafe {
        let mut ptr = std::ptr::null_mut();
        if PowerGetActiveScheme(0, &mut ptr) != 0 || ptr.is_null() {
            return None;
        }
        let scheme = *ptr;
        windows_sys::Win32::Foundation::LocalFree(ptr.cast());
        let read = || {
            let mut value = 0;
            (PowerReadDCValueIndex(0, &scheme, &GROUP, &THRESHOLD, &mut value) == 0)
                .then_some(value)
        };
        let old = read()?;
        if let Some(n @ (0 | 20 | 30 | 50 | 100)) = request
            && n != old
        {
            if PowerWriteDCValueIndex(0, &scheme, &GROUP, &THRESHOLD, n) != 0 {
                return None;
            }
            if PowerSetActiveScheme(0, &scheme) != 0 || read() != Some(n) {
                PowerWriteDCValueIndex(0, &scheme, &GROUP, &THRESHOLD, old);
                return None;
            }
            return Some(n);
        }
        Some(old)
    }
}

#[test]
fn sample_without_changing_power_plan() {
    let mut power = Power::default();
    let state = power.sample("");
    assert!(!state["text"].as_str().unwrap().is_empty());
    if let Some(p) = state["progress"].as_f64() {
        assert!((0.0..=1.0).contains(&p));
    }
    println!("{state}");
}

#[derive(Default)]
pub(super) struct Power {
    checked: Option<Instant>,
    limit: Option<u32>,
    failed: bool,
}
impl Power {
    pub(super) fn sample(&mut self, cmd: &str) -> V {
        let Some(data) = crate::desktop::power_status() else {
            return json!({"text":"电源状态不可用"});
        };
        let [ac, flags, pct, saver] = data[0].to_le_bytes();
        if flags != 255 && flags & 128 != 0 {
            return json!({"text":"交流供电 · 无电池","sub":"电源设置"});
        }
        let requested = cmd.strip_prefix("limit:").and_then(|n| n.parse().ok());
        if requested.is_some()
            || self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(15))
        {
            self.checked = Some(Instant::now());
            self.limit = threshold(requested);
            self.failed = requested.is_some() && self.limit != requested;
        }
        let state = if saver == 1 {
            "节能中"
        } else if flags != 255 && flags & 8 != 0 {
            "充电中"
        } else if ac == 1 {
            "已接电源"
        } else if ac == 0 {
            "电池供电"
        } else {
            "电源未知"
        };
        let label = if pct <= 100 {
            format!("{pct}% · {state}")
        } else {
            state.into()
        };
        let sub = if self.failed {
            "设置失败 · 点此打开系统设置".into()
        } else {
            match self.limit {
                Some(0) => "自动节能已关闭".into(),
                Some(100) => "电池供电时始终节能".into(),
                Some(n) => format!("低于 {n}% 自动节能"),
                None => "打开系统电源设置".into(),
            }
        };
        json!({"text":label,"sub":sub,"limit":self.limit,"progress":(pct<=100).then_some(pct as f32/100.)})
    }
}
