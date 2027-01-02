pub(crate) mod guide;
use crate::{V, desktop, devices::wide, json, paint::*, ui::*};
use tao::window::Window;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
// The desktop and settings are layered windows. Host a real EDIT in an owned
// popup so IME, selection, password masking and the native caret still work.
const INPUT_CLASS: PCWSTR = w!("DeskGlimpse.Input");
const INPUT_BG: COLORREF = COLORREF(0x0036271a);
const INPUT_TEXT: COLORREF = COLORREF(0x00fffaf7);
const INPUT_EDGE: COLORREF = COLORREF(0x00f7c488);

unsafe extern "system" fn input_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let dc = HDC(wp.0 as _);
                SetTextColor(dc, INPUT_TEXT);
                SetBkColor(dc, INPUT_BG);
                SetDCBrushColor(dc, INPUT_BG);
                LRESULT(GetStockObject(DC_BRUSH).0 as _)
            }
            WM_PAINT | WM_PRINTCLIENT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = if msg == WM_PAINT {
                    BeginPaint(h, &mut ps)
                } else {
                    HDC(wp.0 as _)
                };
                let mut rect = RECT::default();
                let _ = GetClientRect(h, &mut rect);
                let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
                SetDCBrushColor(dc, INPUT_BG);
                FillRect(dc, &rect, brush);
                let region = CreateRectRgn(0, 0, 0, 0);
                if !region.0.is_null() {
                    if GetWindowRgn(h, region) != RGN_ERROR {
                        SetDCBrushColor(dc, INPUT_EDGE);
                        let border = GetWindowLongPtrW(h, GWLP_USERDATA).max(1) as i32;
                        let _ = FrameRgn(dc, region, brush, border, border);
                    }
                    let _ = DeleteObject(region.into());
                }
                if msg == WM_PAINT {
                    let _ = EndPaint(h, &ps);
                }
                LRESULT(0)
            }
            WM_SETFOCUS | WM_LBUTTONDOWN => {
                if let Ok(child) = GetWindow(h, GW_CHILD) {
                    let _ = SetFocus(Some(child));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                // Route Alt+F4 through the same cancellation path as Escape.
                if let Ok(child) = GetWindow(h, GW_CHILD) {
                    let _ = PostMessageW(Some(child), WM_KEYDOWN, WPARAM(27), LPARAM(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
pub struct Edit {
    host: HWND,
    control: HWND,
    key: String,
    font: HFONT,
}
impl Drop for Edit {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.host);
            let _ = DeleteObject(self.font.into());
        }
    }
}
impl Edit {
    pub fn focused(&self) -> bool {
        unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() == self.control }
    }
    pub fn numeric(&self) -> Option<&str> {
        (bounds(&self.key).1 != 0).then_some(&self.key)
    }
    fn open(win: &Window, b: Box4, k: &str, v: &str, family: &str) -> Option<Self> {
        unsafe {
            let owner = hwnd(win);
            let instance = HINSTANCE(GetWindowLongPtrW(owner, GWLP_HINSTANCE) as _);
            static REGISTER: std::sync::Once = std::sync::Once::new();
            REGISTER.call_once(|| {
                RegisterClassW(&WNDCLASSW {
                    hInstance: instance,
                    lpfnWndProc: Some(input_proc),
                    lpszClassName: INPUT_CLASS,
                    hCursor: LoadCursorW(None, IDC_IBEAM).unwrap_or_default(),
                    ..Default::default()
                });
            });
            let z = win.scale_factor() as f32;
            let px = |n: f32| (n * z).round() as i32;
            let mut p = POINT {
                x: px(b[0]),
                y: px(b[1]),
            };
            let (width, height) = (px(b[0] + b[2]) - p.x, (px(b[1] + b[3]) - p.y).max(px(28.)));
            let _ = ClientToScreen(owner, &mut p);
            let host = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                INPUT_CLASS,
                None,
                WS_POPUP | WS_CLIPCHILDREN,
                p.x,
                p.y,
                width,
                height,
                Some(owner),
                None,
                Some(instance),
                None,
            )
            .ok()?;
            let mut edit = Self {
                host,
                control: HWND::default(),
                key: k.into(),
                font: HFONT::default(),
            };
            SetWindowLongPtrW(host, GWLP_USERDATA, px(1.).max(1) as isize);
            let diameter = px(16.).min(height);
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
            if !region.0.is_null() && SetWindowRgn(host, Some(region), false) == 0 {
                let _ = DeleteObject(region.into());
            }
            let numeric =
                bounds(k).1 != 0 || k.starts_with("part:focus:") || k.starts_with("part:sit:");
            let flags = if numeric {
                ES_NUMBER | ES_CENTER
            } else if k == "key" {
                ES_PASSWORD
            } else {
                0
            };
            let pad = px(if numeric { 4. } else { 10. });
            edit.font = CreateFontW(
                -px(13.5),
                0,
                0,
                0,
                if numeric { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                PCWSTR(wide(family).as_ptr()),
            );
            let dc = GetDC(Some(host));
            let old = SelectObject(dc, edit.font.into());
            let mut metrics = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut metrics);
            SelectObject(dc, old);
            ReleaseDC(Some(host), dc);
            let line = (metrics.tmHeight + 2).max(px(17.)).min(height - 4);
            let h = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                PCWSTR(wide(v).as_ptr()),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_AUTOHSCROLL | flags) as u32),
                pad,
                (height - line) / 2,
                (width - pad * 2).max(1),
                line,
                Some(host),
                None,
                Some(instance),
                None,
            )
            .ok()?;
            edit.control = h;
            let _ = SendMessageW(h, WM_SETFONT, Some(WPARAM(edit.font.0 as _)), None);
            let _ = SendMessageW(h, 0xd3, Some(WPARAM(3)), Some(LPARAM(0))); // EM_SETMARGINS
            let _ = SendMessageW(
                h,
                0xc5,
                Some(WPARAM(match k {
                    "part:days:0" => 120,
                    "part:days:1" => 12,
                    k if k.starts_with("part:work:") => 8,
                    k if k.starts_with("extra:") => 262,
                    "key" => 256,
                    "host" | "MusicDir" => 262,
                    "query" => 72,
                    "memo" | "new_memo" | "event_name" => 80,
                    "AudioName" | "PadName" => 20,
                    _ => 4,
                })),
                None,
            );
            let _ = ShowWindow(host, SW_SHOW);
            let _ = SetFocus(Some(h));
            let _ = SendMessageW(h, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
            Some(edit)
        }
    }
}
fn bounds(k: &str) -> (i64, i64, &'static str) {
    match k {
        "LightStep" => (1, 20, "%"),
        "ClipRows" => (1, 8, "条"),
        "VolumeStep" => (1, 20, "%"),
        "TimerMinutes" => (1, 99, "分"),
        "PingSeconds" => (5, 120, "秒"),
        "MemoRows" => (1, crate::calendar::MAX_ROWS, "条"),
        "Scale" => (70, 160, "%"),
        "Speed" => (50, 200, "%"),
        "Transparency" | "CalendarTransparency" => (0, 75, "%"),
        "Radius" => (0, 30, "px"),
        "Gap" => (12, 80, "px"),
        "RowGap" => (8, 40, "px"),
        "HeadSeconds" => (5, 300, "秒"),
        "PadSeconds" => (3, 120, "秒"),
        "WeatherMinutes" => (5, 30, "分钟"),
        "Threshold" => (10, 100, "%"),
        "CoolingDegrees" => (1, 20, "°C"),
        _ => (0, 0, ""),
    }
}
fn general_actions(c: &mut Canvas, x: f32, y: f32, restore: bool) {
    button(c, [x, y, 100., 32.], "calendar", "切换月历", false);
    if restore {
        button(
            c,
            [x + 110., y, 155., 32.],
            "restore_alerts",
            "恢复已移除的预警",
            false,
        );
    }
}
#[derive(Default)]
pub struct Form {
    pub section: usize,
    pub tile: String,
    pub calendar: crate::calendar::Calendar,
    pub stats: String,
    pub tab: usize,
    pub pos: f32,
    pub max: f32,
    pub note: String,
    pub edit: Option<Edit>,
    pub draft: V,
    pub screens: Vec<desktop::Screen>,
    transition: Option<(std::time::Instant, String, usize)>,
    host: String,
    key: String,
    query: String,
    has: bool,
    forget: bool,
    serial: u64,
    fonts: Vec<String>,
    places: Vec<String>,
    results: V,
    pub popup: String,
    offset: usize,
    anchor: Box4,
    pinned: bool,
    pub locate_tile: bool,
}
impl Form {
    pub fn new(p: &V) -> Self {
        let mut draft = p.clone();
        draft["ApiHost"] = V::Null;
        draft["ProtectedKey"] = V::Null;
        Self {
            draft,
            screens: desktop::screens(),
            host: s(&p["ApiHost"]).into(),
            has: !p["ProtectedKey"].is_null(),
            fonts: desktop::fonts().into_iter().collect(),
            ..Default::default()
        }
    }
    pub fn input(&mut self, win: &Window, k: &str, b: Box4, family: &str) {
        let val = match k {
            k if k.starts_with("part:") => crate::grid::part(&self.draft, &k[5..]).into(),
            k if k.starts_with("extra:") => crate::grid::arg(&self.draft, &k[6..]).into(),
            "event_name" => self.calendar.event_name.clone().unwrap_or_default(),
            "memo" | "new_memo" => self.calendar.begin_memo(k == "new_memo"),
            "host" => self.host.clone(),
            "key" => self.key.clone(),
            "query" => self.query.clone(),
            "AudioName" | "PadName" | "MusicDir" => s(&self.draft[k]).to_owned(),
            _ => self.draft[k].to_string(),
        };
        self.edit = Edit::open(win, b, k, &val, family)
    }
    pub fn commit(&mut self) -> Option<String> {
        let e = self.edit.take()?;
        let mut buf = [0u16; 265];
        let len = unsafe { GetWindowTextW(e.control, &mut buf) };
        let v = String::from_utf16_lossy(&buf[..len as usize]);
        match e.key.as_str() {
            k if k.starts_with("part:") => crate::grid::set_part(&mut self.draft, &k[5..], &v),
            k if k.starts_with("extra:") => {
                self.draft["Grid"]["args"][&k[6..]] = json!(v.trim().trim_matches('"'))
            }
            "event_name" => self.calendar.event_name = Some(v.trim().into()),
            "memo" | "new_memo" => self.calendar.save_memo(v.trim()),
            "host" => self.host = v,
            "MusicDir" => self.draft["MusicDir"] = json!(v.trim().trim_matches('"')),
            k @ ("AudioName" | "PadName") => self.draft[k] = json!(v.trim()),
            "key" => self.key = v,
            "query" => {
                if v != self.query {
                    self.places.clear()
                }
                self.query = v
            }
            k => {
                let (lo, hi, u) = bounds(k);
                if let Ok(a) = v.parse::<i64>() {
                    self.draft[k] = json!(a.clamp(lo, hi));
                    if !(lo..=hi).contains(&a) {
                        self.note = format!("已限制在 {lo}–{hi} {u}")
                    }
                }
            }
        }
        self.serial += 1;
        Some(e.key.clone())
    }
    pub fn msg(&self) -> V {
        json!({"options":self.draft,"host":self.host,"key":self.key,"query":self.query,"forget":self.forget,"serial":self.serial})
    }
    fn location(&mut self, i: usize) {
        let a = &self.results[i];
        if a.is_null() {
            return;
        }
        self.draft["City"] = a["name"].clone();
        for (dest, src) in [("Lat", "lat"), ("Lon", "lon")] {
            self.draft[dest] = a[src]
                .as_str()
                .and_then(|v| v.parse::<f64>().ok())
                .map(|x| json!(x))
                .unwrap_or(a[src].clone())
        }
        self.query = s(&a["name"]).into();
        self.note = "已选择地点，保存后生效".into()
    }
    pub fn reply(&mut self, v: V) -> bool {
        if v["serial"] != self.serial {
            return false;
        }
        if let Some(err) = v["error"].as_str() {
            self.note = err.into();
            return false;
        }
        let a = &v["value"];
        if v["type"] == "test" {
            self.note = format!(
                "连接成功   {} {}°C   {}  {}",
                s(&a["text"]),
                a["degrees"],
                s(&a["time"]),
                a["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(s)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            return false;
        }
        self.results = a.clone();
        self.places = a
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                ["name", "adm1", "adm2"]
                    .iter()
                    .map(|k| s(&p[k]))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .collect();
        if self.places.is_empty() {
            self.note = "未找到匹配地点".into()
        } else if self.places.len() == 1 {
            self.location(0);
            return true;
        } else {
            self.note = "请选择预报地点".into();
            self.popup = "places".into();
            self.offset = 0
        }
        false
    }
    pub fn wheel(&mut self, dy: f32) {
        if self.popup.starts_with("guide:") {
            return;
        }
        if self.popup.is_empty() {
            self.pos = (self.pos + dy).clamp(0., self.max)
        } else {
            let len = if self.popup == "fonts" {
                self.fonts.len()
            } else {
                self.places.len()
            };
            self.offset =
                ((self.offset as f32 + dy / 24.).round() as usize).min(len.saturating_sub(6))
        }
    }
    fn progress(&self) -> f32 {
        if self.draft["Motion"] != true {
            return 1.;
        }
        let Some((t, _, _)) = self.transition.as_ref() else {
            return 1.;
        };
        if self
            .transition
            .as_ref()
            .is_some_and(|(_, cmd, _)| cmd.starts_with("page_effect:"))
        {
            return (t.elapsed().as_secs_f32()
                * self.draft["Speed"].as_f64().unwrap_or(100.) as f32
                / 42.)
                .min(1.);
        }
        1. - (1.
            - (t.elapsed().as_secs_f32() * self.draft["Speed"].as_f64().unwrap_or(100.) as f32
                / 18.)
                .min(1.))
        .powi(3)
    }
    pub fn animating(&self) -> bool {
        self.transition.is_some()
    }
    pub fn action<'a>(&mut self, cmd: &'a str) -> &'a str {
        let (op, k) = cmd.split_once(':').unwrap_or((cmd, ""));
        let i = k.parse::<usize>().unwrap_or_default();
        match op {
            "guide" if guide::available(k) => {
                self.popup = cmd.into();
                return "";
            }
            "guide_body" => return "",
            "guide_close" => {
                self.popup.clear();
                return "";
            }
            "guide_weather" => {
                self.popup.clear();
                return self.action("details:Weather");
            }
            _ => {}
        }
        if !matches!(op, "preview" | "") {
            self.note.clear();
        }
        if matches!(op, "tab" | "toggle") {
            self.transition = Some((std::time::Instant::now(), cmd.into(), self.tab))
        }
        match op {
            "page_effect" if i < crate::grid::PAGE_EFFECTS.len() => {
                self.draft["PageEffect"] = json!(i);
                self.transition = Some((std::time::Instant::now(), cmd.into(), self.tab));
            }
            "section" => {
                self.section = i.min(2);
                if !self.pinned {
                    self.pos = 0.;
                }
                return "";
            }
            "cliptype" if i <= 2 => self.draft["ClipType"] = json!(i),
            "preset" => {
                if let Some((id, n)) = k.split_once(':')
                    && let Ok(ix) = n.parse::<usize>()
                    && let Some(&(_, spec)) = crate::components::quick::presets(id).get(ix)
                {
                    self.draft["Grid"]["args"][id] = json!(spec);
                }
            }
            "adapter" if k.len() <= 262 => self.draft["Grid"]["args"]["net"] = json!(k),
            "drive" if k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase() => {
                let mut drives: Vec<_> = crate::grid::arg(&self.draft, "disk")
                    .to_ascii_uppercase()
                    .chars()
                    .filter(char::is_ascii_uppercase)
                    .collect();
                let drive = k.as_bytes()[0] as char;
                if drives.contains(&drive) {
                    drives.retain(|d| *d != drive);
                } else {
                    drives.push(drive);
                }
                drives.sort_unstable();
                drives.dedup();
                if drives.is_empty() {
                    self.note = "至少选择一个盘符".into();
                    return "";
                }
                self.draft["Grid"]["args"]["disk"] = json!(
                    drives
                        .iter()
                        .map(char::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                );
            }
            "step" => {
                let Some((key, direction)) = k.rsplit_once(':') else {
                    return "";
                };
                let value = crate::grid::part(&self.draft, key);
                let delta = if direction == "up" { 1 } else { -1 };
                let new = if key.starts_with("work:") {
                    let time =
                        chrono::NaiveTime::parse_from_str(value, "%H:%M").unwrap_or_default();
                    (time + chrono::Duration::minutes(15 * delta))
                        .format("%H:%M")
                        .to_string()
                } else {
                    (value.parse::<i64>().unwrap_or(1) + delta)
                        .clamp(1, 480)
                        .to_string()
                };
                crate::grid::set_part(&mut self.draft, key, &new);
            }
            "details"
                if crate::grid::has(&self.draft, k)
                    && crate::components::get(k)
                        .and_then(|c| c.details())
                        .is_some() =>
            {
                self.tile = k.into();
                self.transition = None;
                self.tab = if k == "Weather" { 2 } else { 4 };
                self.section = 2;
                self.pos = 0.;
                return "";
            }
            "grid" => {
                crate::grid::change(&mut self.draft, k, &mut self.tile);
                if k.starts_with("add:") || k.starts_with("remove:") {
                    self.section = 0;
                    self.locate_tile = true;
                }
                if !self.pinned && k.starts_with("add") {
                    self.pos = 0.
                }
            }
            "tile" => {
                self.section = 0;
                self.tile = s(&crate::grid::ids(&self.draft)[i]).into();
                if !self.pinned {
                    self.pos = 0.;
                }
                return "";
            }
            "monitor" => {
                let len = self.screens.len();
                if len < 2 {
                    return "";
                }
                let current = self
                    .screens
                    .iter()
                    .position(|m| self.draft["Screen"] == m.id.as_str())
                    .unwrap_or(0);
                let index = (current + if k == "next" { 1 } else { len - 1 }) % len;
                self.draft["Screen"] = json!(self.screens[index].id);
                if self.draft["Anchor"] == "自由" {
                    self.draft["Anchor"] = json!("右上")
                }
            }
            "anchor" => {
                self.draft["Anchor"] = json!(k);
            }
            "home" => {
                self.draft["Screen"] = json!("");
                self.draft["Anchor"] = json!("右上");
                self.draft["OffsetX"] = json!(0);
                self.draft["OffsetY"] = json!(0);
            }
            "tab" => {
                self.locate_tile = i == 4 && !self.tile.is_empty();
                self.tab = i;
                self.pos = 0.;
                return "";
            }
            "add_countdown" | "next_countdown" => {
                let current = crate::grid::arg(&self.draft, "days").to_string();
                if !current.is_empty()
                    && (crate::grid::part(&self.draft, "days:0").is_empty()
                        || crate::grid::part(&self.draft, "days:1")
                            .parse::<chrono::NaiveDate>()
                            .is_err())
                {
                    self.note = "请先填写事件名称并选择日期".into();
                    return "";
                }
                if op == "add_countdown" {
                    if !current.is_empty() {
                        if let Some(list) = self.draft["ExtraDays"].as_array_mut() {
                            list.insert(0, json!(current));
                            self.draft["Grid"]["args"]["days"] = json!("");
                        }
                    }
                    self.note = "输入新事件名称，点击日期框选择日期".into();
                } else {
                    crate::grid::cycle_day(&mut self.draft, false);
                }
            }
            "clear_countdown" => crate::grid::cycle_day(&mut self.draft, true),
            "solo" => {
                let selected = self.selected().to_owned();
                crate::grid::solo(&mut self.draft, &selected);
                self.tile = selected;
                self.locate_tile = true;
                self.pos = 0.;
            }
            "toggle" => {
                if k.starts_with("Perf")
                    && self.draft[k] == true
                    && ["PerfCpu", "PerfMemory", "PerfGpu"]
                        .iter()
                        .filter(|&&key| self.draft[key] == true)
                        .count()
                        == 1
                {
                    self.note = "至少显示一项性能指标".into();
                    return "";
                }
                self.draft[k] = json!(self.draft[k] != true);
            }
            "theme" if i < THEMES.len() => self.draft["Theme"] = json!(i),
            "tone" => self.draft["Tone"] = json!(k),
            "dec" | "inc" => {
                let (lo, hi, _) = bounds(k);
                self.draft[k] = json!(
                    (self.draft[k].as_i64().unwrap_or(lo) + if op == "inc" { 1 } else { -1 })
                        .clamp(lo, hi)
                )
            }
            "fonts" | "places" => {
                self.popup = op.into();
                self.offset = if op == "fonts" {
                    self.fonts
                        .iter()
                        .position(|x| self.draft["Font"] == x.as_str())
                        .unwrap_or_default()
                        .saturating_sub(2)
                        .min(self.fonts.len().saturating_sub(6))
                } else {
                    0
                };
                return "";
            }
            "pick" => {
                if self.popup == "fonts" {
                    self.draft["Font"] = json!(self.fonts[i])
                } else {
                    self.location(i)
                }
                self.popup.clear()
            }
            "clear" => {
                self.forget = true;
                self.serial += 1;
                self.key.clear();
                self.host.clear();
                self.note = "保存后清除本机凭据，取消可保留".into();
                return "";
            }
            "test" | "search" => {
                self.serial += 1;
                self.note = "正在查询…".into();
                return cmd;
            }
            _ => return cmd,
        }
        "preview"
    }
    fn field(&mut self, c: &mut Canvas, b: Box4, key: &str, value: &str) {
        c.input_surface(b);
        c.text(
            [b[0] + 9., b[1], b[2] - 18., b[3]],
            value,
            13.,
            WHITE,
            false,
            -1,
        );
        c.hit(b, format!("edit:{key}"))
    }
    fn card(
        &mut self,
        c: &mut Canvas,
        [x, y, w]: [f32; 3],
        title: &str,
        icon: char,
        items: &[(&str, &str)],
        height: f32,
    ) {
        c.boxed([x, y, w, height], 14., 0x0dffffff, 0x20ffffff);
        c.icon([x + 14., 15. + y, 22., 16.], icon, ACC);
        c.text([x + 44., y + 2., w - 58., 42.], title, 14., ACC, true, -1);
        let end = x + w - 17.;
        for (i, &(key, label)) in items.iter().enumerate() {
            let pitch = if self.tab == 0 && items.len() == 3 {
                62.
            } else {
                47.
            };
            let yy = y + 46. + i as f32 * pitch;
            let off = match key {
                "PriorityPulse" => self.draft["Warnings"] != true,
                "Threshold" => self.draft["Alerts"] != true,
                "CoolingDegrees" => self.draft["Cooling"] != true,
                _ => false,
            } || self.tab == 2 && !crate::grid::has(&self.draft, "Weather");
            let is_bool = self.draft[key].is_boolean();
            c.text(
                [
                    x + 17.,
                    yy,
                    w - if is_bool {
                        95.
                    } else if matches!(key, "Font" | "Tone" | "Theme") {
                        212.
                    } else {
                        168.
                    },
                    34.,
                ],
                label,
                13.,
                if off { 0x80ffffff } else { WHITE },
                false,
                -1,
            );
            let mark = c.hits.len();
            match key {
                "Theme" => {
                    let index = self.draft["Theme"].as_u64().unwrap_or(0) as usize;
                    for (j, &(name, color, _)) in THEMES.iter().enumerate() {
                        let cx = end - 165. + 30. * j as f32;
                        let b = [cx - 14., yy + 2., 28., 30.];
                        if index == j || inside(b, c.mouse) {
                            c.swatch(
                                [cx - 13., yy + 4., 26., 26.],
                                13.,
                                0,
                                if index == j { WHITE } else { 0x70ffffff },
                            );
                        }
                        c.swatch([cx - 10., yy + 7., 20., 20.], 10., color, 0);
                        if index == j {
                            c.icon([cx - 7., yy + 11., 14., 12.], '\u{e73e}', INK);
                        }
                        c.tip(b, format!("theme:{j}"), name);
                    }
                }
                "Tone" => {
                    for (j, t) in ["自动", "浅色", "深色"].into_iter().enumerate() {
                        button(
                            c,
                            [end - 168. + j as f32 * 57., yy + 1., 54., 32.],
                            &format!("tone:{t}"),
                            t,
                            self.draft[key] == t,
                        )
                    }
                }
                "AudioName" | "PadName" => {
                    let name = s(&self.draft[key]).to_owned();
                    let field_w = (w - 132.).min(242.);
                    self.field(
                        c,
                        [end - field_w, yy, field_w, 34.],
                        key,
                        if name.is_empty() {
                            "默认名称"
                        } else {
                            &name
                        },
                    );
                }
                "Font" => {
                    let b = [end - 183., yy, 183., 34.];
                    self.anchor = b;
                    c.boxed(b, 8., 0x18ffffff, LINE);
                    c.text(
                        [b[0] + 10., yy, 146., 34.],
                        s(&self.draft[key]),
                        13.,
                        WHITE,
                        false,
                        -1,
                    );
                    c.icon([end - 23., yy + 11., 15., 11.], '\u{e70d}', MUTED);
                    c.hit(b, "fonts")
                }
                _ if is_bool => {
                    let on = self.draft[key] == true;
                    let amount = if self
                        .transition
                        .as_ref()
                        .is_some_and(|(_, id, _)| id.strip_prefix("toggle:") == Some(key))
                    {
                        self.progress()
                    } else {
                        1.
                    };
                    let b = [end - 38., yy + 6., 38., 22.];
                    c.boxed(b, 11., if on { ACC } else { 0x29000000 }, LINE);
                    c.fill(
                        [
                            b[0] + 3. + 16. * if on { amount } else { 1. - amount },
                            yy + 9.,
                            16.,
                            16.,
                        ],
                        8.,
                        if on { INK } else { MUTED },
                    );
                    c.hit([x + 10., yy, w - 20., 34.], format!("toggle:{key}"))
                }
                _ => {
                    let (_, _, u) = bounds(key);
                    let b = [end - 132., yy, 66., 34.];
                    c.input_surface(b);
                    c.text(b, &format!("{} {u}", self.draft[key]), 13., WHITE, true, 0);
                    c.hit(b, format!("edit:{key}"));
                    button(
                        c,
                        [end - 63., yy, 30., 34.],
                        &format!("dec:{key}"),
                        "−",
                        false,
                    );
                    button(
                        c,
                        [end - 30., yy, 30., 34.],
                        &format!("inc:{key}"),
                        "＋",
                        false,
                    )
                }
            }
            if off {
                c.hits.truncate(mark);
                c.fill([end - 140., yy, 144., 34.], 6., 0x77233040)
            }
        }
    }
    fn selected(&self) -> &str {
        if crate::grid::has(&self.draft, &self.tile) {
            &self.tile
        } else {
            crate::grid::ids(&self.draft)
                .first()
                .map(s)
                .unwrap_or_default()
        }
    }
    pub fn draw(&mut self, c: &mut Canvas, d: &V, frame: usize) {
        let w = c.w;
        let h = c.h;
        let width = (w - 44.).min(960.);
        let x = (w - width) / 2.;
        c.boxed(
            [1., 1., w - 2., h - 2.],
            self.draft["Radius"].as_f64().unwrap_or(19.) as f32,
            (crate::config::alpha(&self.draft["Transparency"]) << 24) | 0x17202d,
            0x52ffffff,
        );
        header(c, "DeskGlimpse    /    设置", true, false);
        if self.progress() >= 1. {
            self.transition = None
        }
        // Detail pages belong to the component editor, including during transitions.
        let slot = |tab| match tab {
            0 => 0.,
            5 => 2.,
            3 => 3.,
            _ => 1.,
        };
        let mut pos = slot(self.tab);
        if let Some((_, key, old)) = &self.transition
            && key.starts_with("tab:")
        {
            pos = slot(*old) + (pos - slot(*old)) * self.progress();
        }
        let step = ((width - 119.) / 4.).clamp(65., 100.);
        c.boxed([x, 54., step * 4. + 6., 41.], 12., 0x37101b2b, 0x21ffffff);
        c.fill([x + 3. + step * pos, 57., step, 35.], 9., 0x434894cd);
        for (i, (tab, label, icon)) in [
            (0, "外观", '\u{e790}'),
            (4, "组件", '\u{e8a9}'),
            (5, "布局", '\u{e7f4}'),
            (3, "通用", '\u{e713}'),
        ]
        .into_iter()
        .enumerate()
        {
            let a = x + 3. + i as f32 * step;
            let selected = i as f32 == slot(self.tab);
            let b = [a, 57., step, 35.];
            let col = if selected { ACC } else { MUTED };
            if !selected && inside(b, c.mouse) {
                c.fill(b, 9., 0x14ffffff)
            }
            if step >= 77. {
                c.icon([a + step / 2. - 29., 67., 20., 15.], icon, col);
            }
            c.text(
                [
                    a + step / 2. - if step >= 77. { 3. } else { 14. },
                    57.,
                    36.,
                    35.,
                ],
                label,
                14.,
                col,
                selected,
                -1,
            );
            c.hit(b, format!("tab:{tab}"))
        }
        if self.tab == 2 {
            button(
                c,
                [x + width - 106., 58., 106., 33.],
                "tab:4",
                "‹ 返回组件",
                false,
            );
        } else if self.tab == 4 {
            let count = crate::grid::ids(&self.draft).len();
            if count > 1 || self.draft["Grid"]["previous"].is_array() {
                button(
                    c,
                    [x + width - 106., 58., 106., 33.],
                    "solo",
                    if count == 1 {
                        "恢复布局"
                    } else {
                        "仅显示此项"
                    },
                    false,
                );
            }
        }
        let restore = d["weather"]["hiddenAlerts"] == true;
        let actions_width = if restore { 265. } else { 100. };
        let inline_actions = self.tab == 3 && width >= step * 4. + 18. + actions_width;
        if inline_actions {
            general_actions(c, x + width - actions_width, 58., restore);
        }
        let top = 105.;
        let view = h - top - 68.;
        c.clip([0., top, w, view]);
        let mut y = top - self.pos;
        if self.tab == 4 {
            self.pinned = crate::grid::pin_inspector(width, view);
            if std::mem::take(&mut self.locate_tile) && self.pinned {
                self.pos = crate::grid::scroll_to(&self.draft, &self.tile, view);
                y = top - self.pos;
            }
            y = crate::grid::editor(
                c,
                &self.draft,
                &self.tile,
                [x, y, width],
                [top, view],
                (d, frame, self.section),
            );
        } else if self.tab == 0 {
            let (a, b) = crate::grid::draw(None, d, frame, true);
            let scale = self.draft["Scale"].as_f64().unwrap_or(100.) as f32 / 100.;
            let split = width >= 662.;
            let preview_w = width;
            let preview_h: f32 = if split { 137. } else { 168. };
            let zoom = scale.min((preview_w - 32.) / a).min((preview_h - 26.) / b);
            c.boxed(
                [x, y, preview_w, preview_h],
                15.,
                if d["dark"] == true {
                    0xc5e1eaf3
                } else {
                    0x49101b2b
                },
                LINE,
            );
            c.tr = [
                x + (preview_w - a * zoom) / 2.,
                y + preview_h / 2. - b * zoom / 2.,
                zoom,
            ];
            let mark = c.hits.len();
            widget(c, d, frame, true);
            c.tr = [0., 0., 1.];
            c.font = selected_font(&self.draft);
            c.shadow = 0;
            // Keep the clock shortcuts but suppress unrelated preview actions.
            let shortcuts: Vec<_> = c
                .hits
                .drain(mark..)
                .filter_map(|mut hit| {
                    if hit.cmd == "expand:Clock" {
                        hit.cmd = "tool:Clock".into();
                    }
                    matches!(hit.cmd.as_str(), "calendar" | "tool:Clock").then_some(hit)
                })
                .collect();
            c.hits.extend(shortcuts);
            c.text(
                [x + width - 78., y + 7., 62., 16.],
                &format!("{}%", self.draft["Scale"]),
                11.,
                if d["dark"] == true { INK } else { MUTED },
                false,
                1,
            );
            y += preview_h + 12.;
            y += crate::grid::global_background(c, &self.draft, x, y, width) + 12.;
            let cw = if split { (width - 14.) / 2. } else { width };
            let card_h = 245.;
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + card_h + 14.)
            };
            self.card(
                c,
                [x, y, cw],
                "显示",
                '\u{e7f4}',
                &[
                    ("Theme", "主题色"),
                    ("Tone", "文字颜色"),
                    ("Font", "字体"),
                    ("Scale", "整体缩放"),
                ],
                card_h,
            );
            self.card(
                c,
                [a, b, cw],
                "窗口",
                '\u{e8a9}',
                &[
                    ("Radius", "窗口圆角"),
                    ("Transparency", "设置透明度"),
                    ("CalendarTransparency", "月历透明度"),
                ],
                card_h,
            );
            y = b + card_h;
        } else if self.tab == 5 {
            let l = x + 17.;
            let r = w - l;
            let ww = r - l;
            c.boxed([x, y, width, 78.], 14., 0x224c9fdb, 0x618ecbff);
            c.icon([l, y + 15., 18., 18.], '\u{e80a}', ACC);
            c.text(
                [l + 26., y + 8., ww - 151., 30.],
                "桌面整理",
                15.,
                WHITE,
                true,
                -1,
            );
            c.text(
                [l, y + 38., ww - 130., 28.],
                "跨页拖动、排序或移除组件",
                12.,
                MUTED,
                false,
                -1,
            );
            button(
                c,
                [r - 116., y + 18., 116., 42.],
                "board:open",
                "展开整理",
                true,
            );
            button(
                c,
                [l + 98., y + 10., 54., 26.],
                "guide:layout",
                "教程",
                false,
            );
            y += 92.;
            self.card(c, [x, y, width], "显示器与位置", '\u{e7f4}', &[], 173.);
            button(c, [r - 88., y + 10., 88., 27.], "home", "恢复默认", false);
            let monitor = desktop::screen(&self.screens, &self.draft);
            let number = self
                .screens
                .iter()
                .position(|m| m.id == monitor.id)
                .unwrap_or(0)
                + 1;
            let label = format!(
                "{} {}   ·   {} × {}",
                if monitor.primary {
                    "主显示器"
                } else {
                    "显示器"
                },
                number,
                monitor.bounds.right - monitor.bounds.left,
                monitor.bounds.bottom - monitor.bounds.top
            );
            let has = self.screens.len() > 1;
            c.text([l, y + 49., ww - 90., 34.], &label, 14., WHITE, true, -1);
            if has {
                button(c, [r - 77., y + 49., 34., 32.], "monitor:prev", "‹", false);
                button(c, [r - 36., y + 49., 34., 32.], "monitor:next", "›", false);
            } else {
                c.text([r - 90., y + 49., 90., 34.], "单屏", 12., MUTED, false, 1)
            }
            let bw = (ww - 24.) / 4.;
            for (idx, anchor) in ["左上", "右上", "左下", "右下"].into_iter().enumerate() {
                button(
                    c,
                    [l + idx as f32 * (bw + 8.), y + 94., bw, 34.],
                    &format!("anchor:{anchor}"),
                    anchor,
                    self.draft["Anchor"] == anchor,
                )
            }
            let note = if self.draft["Screen"] != "" && self.draft["Screen"] != monitor.id.as_str()
            {
                "目标屏幕已断开，暂时使用主显示器".into()
            } else if self.draft["LockPosition"] == true {
                "位置已锁定，关闭锁定即可拖动".into()
            } else if self.draft["Anchor"] == "自由" {
                format!(
                    "自由位置   X {}   Y {}    ·    可拖动组件微调",
                    self.draft["OffsetX"], self.draft["OffsetY"]
                )
            } else {
                "拖动桌面组件可自由定位，也可拖到另一台显示器".into()
            };
            c.text([l, y + 132., ww, 31.], &note, 12., MUTED, false, -1);
            y += 187.;
            let split = width >= 662.;
            let cw = if split { (width - 14.) / 2. } else { width };
            self.card(
                c,
                [x, y, cw],
                "位置行为",
                '\u{e718}',
                &[("LockPosition", "锁定桌面位置"), ("Snap", "靠近边缘时吸附")],
                154.,
            );
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + 168.)
            };
            self.card(
                c,
                [a, b, cw],
                "组件间距",
                '\u{e8a9}',
                &[("Gap", "左右间距"), ("RowGap", "上下间距")],
                154.,
            );
            y = b + 154.;
        } else if self.tab == 3 {
            let l = x + 17.;
            let ww = width - 34.;
            if !inline_actions {
                general_actions(c, x, y, restore);
                y += 44.;
            }
            let split = width >= 662.;
            let cw = if split { (width - 14.) / 2. } else { width };
            self.card(
                c,
                [x, y, cw],
                "启动与节能",
                '\u{e7e8}',
                &[("Startup", "登录后自动启动"), ("Eco", "节能模式 · 5 FPS")],
                154.,
            );
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + 168.)
            };
            self.card(
                c,
                [a, b, cw],
                "动画",
                '\u{e768}',
                &[("Motion", "启用动画"), ("Speed", "动画速度")],
                154.,
            );
            y = b + 168.;
            self.card(c, [x, y, width], "翻页动画", '\u{e8ab}', &[], 126.);
            let effect = self.draft["PageEffect"].as_u64().unwrap_or(0);
            let enabled = self.draft["Motion"] == true;
            let t = if enabled
                && effect != 4
                && self
                    .transition
                    .as_ref()
                    .is_some_and(|(_, cmd, _)| cmd.starts_with("page_effect:"))
            {
                self.progress()
            } else {
                1.
            };
            crate::grid::page_preview(
                c,
                x + width - 87.,
                y + 12.,
                effect,
                t * t * (6. - 8. * t + 3. * t * t),
            );
            c.text(
                [l, y + 35., ww - 82., 23.],
                if !enabled {
                    "请先打开上方的「启用动画」"
                } else if effect == 4 {
                    "仅关闭桌面翻页动画"
                } else {
                    "点击样式预览，滚轮或点击页码切换"
                },
                12.,
                MUTED,
                false,
                -1,
            );
            let pitch = (ww + 6.) / crate::grid::PAGE_EFFECTS.len() as f32;
            for (n, label) in crate::grid::PAGE_EFFECTS.iter().enumerate() {
                button(
                    c,
                    [l + n as f32 * pitch, y + 71., pitch - 6., 36.],
                    &format!("page_effect:{n}"),
                    label,
                    effect == n as u64,
                );
            }
            y += 140.;
            self.card(c, [x, y, width], "运行状态", '\u{e9d9}', &[], 100.);
            y += 50.;
            c.text(
                [l, y, ww, 30.],
                if self.stats.is_empty() {
                    "正在采集主程序性能…"
                } else {
                    &self.stats
                },
                13.,
                WHITE,
                true,
                -1,
            );
            y += 50.;
        } else {
            let columns = width >= 842.;
            let width = if columns { (width - 14.) / 2. } else { width };
            let l = x + 17.;
            let r = x + width - 17.;
            let ww = r - l;
            if !crate::grid::has(&self.draft, "Weather") {
                c.text(
                    [l, y, ww, 30.],
                    "天气组件已关闭，请在「组件」中添加",
                    13.,
                    ACC,
                    false,
                    -1,
                );
                y += 35.
            }
            let first_row = y;
            self.card(c, [x, y, width], "和风天气", '\u{e753}', &[], 244.);
            button(
                c,
                [r - 92., y + 8., 92., 28.],
                "guide:Weather",
                "配置教程",
                false,
            );
            for (k, label, dy, val) in [
                ("host", "API Host", 44., self.host.clone()),
                (
                    "key",
                    "API Key",
                    87.,
                    if self.key.is_empty() && self.has && !self.forget {
                        "已加密保存，留空沿用".into()
                    } else {
                        "•".repeat(self.key.chars().count().min(24))
                    },
                ),
            ] {
                c.text([l, y + dy, 76., 34.], label, 13., WHITE, false, -1);
                self.field(c, [l + 78., y + dy, ww - 78., 34.], k, &val)
            }
            for (j, msg) in [
                "从和风控制台复制 Host 和密钥，更换 Host 时需重新输入密钥。",
                "请启用天气预报、分钟降水、天气预警和 GeoAPI。",
            ]
            .iter()
            .enumerate()
            {
                c.text(
                    [l, y + 130. + j as f32 * 21., ww, 20.],
                    msg,
                    12.,
                    MUTED,
                    false,
                    -1,
                )
            }
            let t = &d["weather"];
            let status = if t["configured"] != true {
                "尚未配置".into()
            } else if !s(&t["status"]).is_empty() {
                s(&t["status"]).into()
            } else {
                t["updated"]
                    .as_i64()
                    .and_then(|x| chrono::DateTime::from_timestamp(x, 0))
                    .map(|v| {
                        v.with_timezone(&chrono::Local)
                            .format("更新于 %H:%M")
                            .to_string()
                    })
                    .unwrap_or("等待更新".into())
            };
            c.text([l, y + 188., ww - 202., 35.], &status, 12., ACC, false, -1);
            button(c, [r - 193., y + 188., 92., 35.], "test", "测试连接", false);
            button(c, [r - 92., y + 188., 92., 35.], "clear", "清除凭据", false);
            y += 258.;
            self.card(c, [x, y, width], "预报地点", '\u{e707}', &[], 164.);
            self.field(
                c,
                [l, y + 45., ww - 135., 34.],
                "query",
                &self.query.clone(),
            );
            button(c, [r - 125., y + 45., 74., 34.], "search", "搜索", false);
            self.anchor = [l, y + 45., ww - 52., 34.];
            if !self.places.is_empty() {
                button(c, [r - 44., y + 45., 44., 34.], "places", "⌄", false)
            }
            c.text(
                [l, y + 87., ww, 26.],
                &format!(
                    "{}     {}",
                    s(&self.draft["City"]),
                    crate::coords(&self.draft)
                ),
                13.,
                ACC,
                true,
                -1,
            );
            c.text(
                [l, y + 118., ww, 25.],
                "输入城市名、拼音或「名称,纬度,经度」",
                12.,
                MUTED,
                false,
                -1,
            );
            let x = if columns {
                y = first_row;
                x + width + 14.
            } else {
                y += 178.;
                x
            };
            let l = x + 17.;
            self.card(
                c,
                [x, y, width],
                "实况与预警",
                '\u{e753}',
                &[
                    ("WeatherMinutes", "实况刷新间隔"),
                    ("PriorityPulse", "橙色、红色预警图标呼吸闪烁"),
                ],
                151.,
            );
            y += 165.;
            self.card(
                c,
                [x, y, width],
                "提醒阈值",
                '\u{e7ed}',
                &[
                    ("CoolingDegrees", "明日降温幅度"),
                    ("Threshold", "未来 3 小时降雨概率"),
                ],
                257.,
            );
            c.fill([l, y + 145., ww, 1.], 0., LINE);
            for (i, note) in [
                "降雨检查使用北京时间，每 5 分钟检查一次。",
                "每两小时最多提醒一次。",
                "如需启用灰色选项，请在「功能」中打开对应开关。",
            ]
            .iter()
            .enumerate()
            {
                c.text(
                    [l, y + 157. + i as f32 * 28., ww, 26.],
                    note,
                    12.,
                    MUTED,
                    false,
                    -1,
                );
            }
            y += 257.;
        }
        c.pop();
        self.max = (y + self.pos - top - view + 6.).max(0.);
        self.pos = self.pos.min(self.max);
        scroll(c, top, view, self.pos, self.max);
        let footer = h;
        c.fill([x, footer - 62., width, 1.], 0., LINE);
        c.text(
            [x, footer - 58., width - 196., 51.],
            &self.note,
            12.,
            ACC,
            false,
            -1,
        );
        button(
            c,
            [x + width - 186., footer - 49., 88., 36.],
            "close",
            "取消",
            false,
        );
        button(
            c,
            [x + width - 88., footer - 49., 88., 36.],
            "save",
            "保存",
            true,
        );
        if let Some(id) = self.popup.strip_prefix("guide:") {
            guide::draw(c, id, self.tab == 2);
            return;
        }
        if !self.popup.is_empty() {
            let items = if self.popup == "fonts" {
                &self.fonts
            } else {
                &self.places
            };
            let [left, ay, ww, _] = self.anchor;
            let hh = items.len().min(6) as f32 * 33. + 10.;
            let py = (if ay + hh + 38. > h {
                ay - hh - 3.
            } else {
                ay + 38.
            })
            .clamp(5., (h - hh - 6.).max(5.));
            c.boxed([left, py, ww, hh], 10., 0xff263548, LINE);
            c.hits.clear();
            for (j, item) in items.iter().enumerate().skip(self.offset).take(6) {
                let b = [
                    left + 4.,
                    py + 5. + (j - self.offset) as f32 * 33.,
                    ww - 8.,
                    33.,
                ];
                if inside(b, c.mouse) || self.draft["Font"] == item.as_str() {
                    c.fill(b, 7., LINE)
                }
                c.text(
                    [left + 12., b[1], ww - 24., 33.],
                    item,
                    13.,
                    WHITE,
                    false,
                    -1,
                );
                c.hit(b, format!("pick:{j}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;
    #[test]
    fn countdown_settings_preserve_previous_entries() {
        let mut p = config::defaults();
        crate::grid::set_countdown(&mut p, "2030-01-01".parse().unwrap(), Some("元旦"));
        let mut f = Form::new(&p);
        f.action("add_countdown");
        crate::grid::set_part(&mut f.draft, "days:0", "旅行");
        crate::grid::set_part(&mut f.draft, "days:1", "20300601");
        let saved = config::draft(&p, &f.msg(), false).unwrap();
        assert_eq!(crate::grid::countdowns(&saved).len(), 2);
        f.action("next_countdown");
        assert_eq!(crate::grid::part(&f.draft, "days:0"), "元旦");
        f.action("clear_countdown");
        assert_eq!(crate::grid::part(&f.draft, "days:0"), "旅行");
        assert_eq!(crate::grid::countdowns(&p).len(), 1);
    }
    #[test]
    fn theme_roundtrip() {
        let p = config::defaults();
        let mut f = Form::new(&p);
        for i in 0..THEMES.len() {
            f.action(&format!("theme:{i}"));
            let draft = config::draft(&p, &f.msg(), false).unwrap();
            assert_eq!(draft["Theme"], i);
            assert_eq!(draft["Grid"], p["Grid"]);
        }
        assert_eq!(p["Theme"], 0);
    }
    #[test]
    fn component_controls_roundtrip() {
        let base = config::defaults();
        for component in crate::components::CATALOG {
            let mut f = Form::new(&base);
            let id = component.id;
            for &(key, _) in crate::components::quick::switches(id) {
                assert!(base[key].is_boolean(), "{key}");
                f.action(&format!("toggle:{key}"));
                let next = config::draft(&base, &f.msg(), false).unwrap();
                assert_ne!(next[key], base[key], "{key}");
                f.action(&format!("toggle:{key}"));
            }
            if let Some((key, _, _)) = crate::components::quick::number(id) {
                f.action(&format!("inc:{key}"));
                let next = config::draft(&base, &f.msg(), false).unwrap();
                assert_eq!(next[key], base[key].as_i64().unwrap() + 1);
            }
        }
        let mut f = Form::new(&base);
        f.action("step:focus:0:up");
        assert_eq!(crate::grid::arg(&f.draft, "focus"), "26/5");
        f.action("step:work:1:down");
        assert_eq!(crate::grid::arg(&f.draft, "work"), "09:00-17:45");
        f.action("drive:D");
        assert_eq!(crate::grid::arg(&f.draft, "disk"), "C,E");
    }
    #[test]
    fn memo_row_limits() {
        let p = config::defaults();
        let mut f = Form::new(&p);
        assert_eq!(f.draft["MemoRows"], 5);
        for (cmd, expected) in [("dec:MemoRows", 1), ("inc:MemoRows", 10)] {
            for _ in 0..12 {
                f.action(cmd);
            }
            let draft = config::draft(&p, &f.msg(), false).unwrap();
            assert_eq!(draft["MemoRows"], expected);
        }
        f.draft["MemoRows"] = json!(11);
        assert!(config::valid(&f.draft).is_err());
    }
    #[test]
    fn independent_transparency() {
        let mut f = Form::new(&config::defaults());
        f.action("inc:CalendarTransparency");
        assert_eq!(f.draft["Transparency"], 18);
        assert!(f.draft["CalendarTransparency"].as_u64().unwrap() > 18);
        assert_eq!(config::alpha(&f.draft["Transparency"]), 209);
        f.draft["CalendarTransparency"] = json!(76);
        assert!(config::valid(&f.draft).is_err());
    }
    #[test]
    fn every_component_can_be_shown_alone_and_restored() {
        let mut f = Form::new(&config::defaults());
        crate::grid::unify(&mut f.draft);
        f.action("tab:4");
        for id in crate::components::CATALOG.iter().map(|c| c.id) {
            f.action(&format!("grid:add:{id}"));
        }
        let before = crate::grid::ids(&f.draft).to_vec();
        for (i, id) in before.iter().enumerate() {
            f.action(&format!("tile:{i}"));
            f.action("solo");
            assert_eq!(crate::grid::ids(&f.draft), std::slice::from_ref(id));
            f.action("solo");
            assert_eq!(crate::grid::ids(&f.draft), before);
        }
        for id in ["Weather", "Audio", "Pad", "Media"] {
            f.action(&format!("details:{id}"));
            assert_eq!(f.tile, id);
            f.action("tab:4");
            assert!(f.locate_tile);
            assert_eq!(f.selected(), id);
        }
    }
    #[test]
    fn local_draft() {
        let mut f = Form {
            draft: config::defaults(),
            ..Default::default()
        };
        for _ in 0..100 {
            f.action("inc:Scale");
        }
        assert_eq!(f.draft["Scale"], 160);
        crate::grid::unify(&mut f.draft);
        f.action("grid:remove:Pad");
        assert!(!crate::grid::has(&f.draft, "Pad"));
        f.action("tone:深色");
        assert_eq!(f.draft["Tone"], "深色");
    }
    #[test]
    fn stale_search_and_city_selection() {
        let mut f = Form {
            draft: config::defaults(),
            ..Default::default()
        };
        f.action("search");
        let mut res =
            json!({"serial":0,"type":"search","value":[{"name":"杭州","lat":"30","lon":"120"}]});
        assert!(!f.reply(res.clone()));
        res["serial"] = json!(1);
        assert!(f.reply(res));
        assert_eq!(config::coords(&f.draft), "30.00000,120.00000");
    }
}
