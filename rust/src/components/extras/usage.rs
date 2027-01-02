use crate::{V, config, json};
use chrono::{Local, Timelike};
use std::{collections::BTreeMap, time::Instant};
use windows::{
    Win32::{
        Foundation::*,
        Globalization::*,
        System::{SystemInformation::GetTickCount64, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::PWSTR,
};

pub(crate) fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(path)
    }
}
fn process_name(pid: u32) -> Option<String> {
    let path = process_path(pid)?;
    Some(
        std::path::Path::new(&path)
            .file_stem()?
            .to_string_lossy()
            .into_owned(),
    )
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Day {
    date: String,
    hours: [u32; 24],
    apps: BTreeMap<String, u32>,
}
#[derive(Default)]
pub(crate) struct Usage {
    day: Day,
    last: Option<Instant>,
    dirty: u32,
    foreground: Option<(u32, String)>,
}
const KEY: &str = "ActiveUsageV1";
impl Usage {
    fn save(&mut self) {
        if cfg!(test) {
            return;
        }
        if self.dirty > 0
            && let Ok(bytes) = serde_json::to_vec(&self.day)
            && config::binary(KEY, bytes).is_ok()
        {
            self.dirty = 0;
        }
    }
    fn record(&mut self, hour: usize, pid: u32, seconds: u32) {
        if seconds == 0 || seconds > 5 {
            return;
        }
        self.day.hours[hour] += seconds;
        self.dirty += seconds;
        if self.foreground.as_ref().map(|f| f.0) != Some(pid) {
            self.foreground = Some((pid, process_name(pid).unwrap_or_else(|| "其他应用".into())));
        }
        if let Some((_, name)) = &self.foreground {
            let key = if self.day.apps.len() < 256 || self.day.apps.contains_key(name) {
                name.as_str()
            } else {
                "其他应用"
            };
            *self.day.apps.entry(key.into()).or_default() += seconds;
        }
        if self.dirty >= 30 {
            self.save()
        }
    }
    pub(crate) fn sample(&mut self) -> V {
        let now = Instant::now();
        let local = Local::now();
        let date = local.date_naive().to_string();
        if self.day.date != date {
            self.day = config::key()
                .ok()
                .and_then(|k| k.get_raw_value(KEY).ok())
                .and_then(|v| serde_json::from_slice::<Day>(&v.bytes).ok())
                .filter(|d| d.date == date)
                .unwrap_or(Day {
                    date,
                    ..Default::default()
                });
            self.last = None;
            self.dirty = 0;
        }
        let mut pid = 0;
        let mut li = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            ..Default::default()
        };
        let active = unsafe {
            let window = GetForegroundWindow();
            !window.is_invalid()
                && GetWindowThreadProcessId(window, Some(&mut pid)) != 0
                && GetLastInputInfo(&mut li).as_bool()
                && (GetTickCount64() as u32).wrapping_sub(li.dwTime) < 180_000
        };
        if active {
            let last = self.last.get_or_insert(now);
            let seconds = now.duration_since(*last).as_secs();
            if seconds > 5 {
                *last = now;
            } else {
                *last += std::time::Duration::from_secs(seconds);
                self.record(local.hour() as usize, pid, seconds as u32);
            }
        } else {
            self.last = None;
            self.save();
        }
        let mut rows: Vec<_> = self.day.apps.iter().collect();
        rows.sort_by_key(|(_, seconds)| std::cmp::Reverse(**seconds));
        let rows: Vec<_> = rows
            .into_iter()
            .map(|(name, seconds)| json!({"name":name,"seconds":seconds}))
            .collect();
        json!({"hours":self.day.hours,"seconds":self.day.hours.iter().sum::<u32>(),"rows":rows,"active":active})
    }
}
impl Drop for Usage {
    fn drop(&mut self) {
        self.save()
    }
}
use windows::Win32::{System::Com::*, UI::TextServices::*};
use windows::core::Interface;
fn profile_id(p: &TF_INPUTPROCESSORPROFILE) -> String {
    if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
        format!("k{:x}", p.hkl.0 as usize)
    } else {
        format!("t{:04x}{:?}{:?}", p.langid, p.clsid, p.guidProfile)
    }
}
fn profiles(action: &str) -> windows::core::Result<Option<V>> {
    unsafe {
        let api: ITfInputProcessorProfiles =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let mgr: ITfInputProcessorProfileMgr = api.cast()?;
        let list = mgr.EnumProfiles(0)?;
        let mut active = TF_INPUTPROCESSORPROFILE::default();
        let _ = mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active);
        let mut rows = vec![];
        let mut entries = vec![];
        let mut sel = None;
        let mut one = [TF_INPUTPROCESSORPROFILE::default()];
        loop {
            let mut got = 0;
            list.Next(&mut one, &mut got)?;
            if got == 0 {
                break;
            }
            let p = one[0];
            if p.dwFlags & TF_IPP_FLAG_ENABLED == 0
                || p.dwFlags & TF_IPP_FLAG_SUBSTITUTEDBYINPUTPROCESSOR != 0
                || (p.dwProfileType != TF_PROFILETYPE_KEYBOARDLAYOUT
                    && p.catid != GUID_TFCAT_TIP_KEYBOARD)
            {
                continue;
            }
            let id = profile_id(&p);
            if rows.iter().any(|v: &V| v["id"] == id) {
                continue;
            }
            if profile_id(&active) == id || (sel.is_none() && p.dwFlags & TF_IPP_FLAG_ACTIVE != 0) {
                sel = Some(rows.len())
            }
            let mut name = [0; 100];
            let len = GetLocaleInfoW(
                p.langid as u32,
                LOCALE_SLOCALIZEDDISPLAYNAME,
                Some(&mut name),
            );
            let locale = String::from_utf16_lossy(&name[..len.saturating_sub(1).max(0) as usize]);
            let title = if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                api.GetLanguageProfileDescription(&p.clsid, p.langid, &p.guidProfile)
                    .map(|b| b.to_string())
                    .unwrap_or_default()
            } else if p.hkl.0 as usize as u32 == 0x04090409 {
                "美式键盘".into()
            } else {
                format!("{}键盘", locale)
            };
            rows.push(
                json!({"name":if title.is_empty(){&locale}else{&title},"sub":locale,"id":id}),
            );
            entries.push(p);
        }
        let n = rows.len();
        if n == 0 {
            return Ok(None);
        }
        let hwnd = GetForegroundWindow();
        let hkl = GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None));
        let i = sel
            .or_else(|| {
                entries
                    .iter()
                    .position(|p| p.hkl == hkl || p.hklSubstitute == hkl)
            })
            .unwrap_or(0);
        let target = match action {
            "next" => Some((i + 1) % n),
            "prev" => Some((i + n - 1) % n),
            _ => action
                .strip_prefix("select:")
                .and_then(|k| rows.iter().position(|r| r["id"] == k)),
        };
        let mut index = i;
        let mut error = false;
        if let Some(j) = target {
            let p = &entries[j];
            if mgr
                .ActivateProfile(
                    p.dwProfileType,
                    p.langid,
                    &p.clsid,
                    &p.guidProfile,
                    p.hkl,
                    TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
                )
                .is_ok()
            {
                index = j
            } else {
                error = true
            }
        }
        Ok(Some(
            json!({"text":rows[index]["name"],"sub":rows[index]["sub"],"count":n,"index":index,"rows":rows,"error":error}),
        ))
    }
}
pub(crate) fn language(action: &str) -> V {
    if let Ok(Some(v)) = profiles(action) {
        return v;
    }
    layouts(action)
}
fn layouts(action: &str) -> V {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return json!({"text":"等待前台窗口"});
        }
        let current = GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None));
        let mut layouts = [HKL::default(); 64];
        let n = GetKeyboardLayoutList(Some(&mut layouts)).max(0) as usize;
        let n = n.min(layouts.len());
        let layouts = &layouts[..n];
        let i = layouts.iter().position(|x| *x == current).unwrap_or(0);
        let mut layout = current;
        if n > 1 && matches!(action, "prev" | "next") {
            let next = layouts[if action == "prev" {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }];
            if PostMessageW(
                Some(hwnd),
                WM_INPUTLANGCHANGEREQUEST,
                WPARAM(0),
                LPARAM(next.0 as isize),
            )
            .is_ok()
            {
                layout = next;
            }
        }
        let mut name = [0; 100];
        let lang = layout.0 as usize as u32 & 0xffff;
        let len = GetLocaleInfoW(lang, LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut name));
        let label = if len > 1 {
            String::from_utf16_lossy(&name[..len as usize - 1])
        } else {
            format!("键盘 {lang:04X}")
        };
        let index = layouts.iter().position(|l| *l == layout).unwrap_or(0);
        json!({"text":label,"sub":if n>1{format!("{} / {n}   ·   点击切换",index+1)}else{"点击添加输入语言".to_owned()},"count":n})
    }
}
#[test]
fn suspended_time_is_excluded() {
    let mut u = Usage::default();
    u.record(9, std::process::id(), 3);
    u.record(10, std::process::id(), 120);
    assert_eq!(u.day.hours[9], 3);
    assert_eq!(u.day.hours[10], 0);
    assert_eq!(u.day.apps.values().sum::<u32>(), 3);
}
