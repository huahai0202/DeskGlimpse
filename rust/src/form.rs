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
pub struct Edit(HWND, String, HFONT);
impl Drop for Edit {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
            let _ = DeleteObject(self.2.into());
        }
    }
}
impl Edit {
    pub fn numeric(&self) -> Option<&str> {
        (bounds(&self.1).1 != 0).then_some(&self.1)
    }
    fn open(win: &Window, b: Box4, k: &str, v: &str) -> Option<Self> {
        unsafe {
            let z = win.scale_factor() as f32;
            let mut p = POINT {
                x: (b[0] * z) as _,
                y: (b[1] * z) as _,
            };
            let _ = ClientToScreen(hwnd(win), &mut p);
            let style = WS_POPUP
                | WS_BORDER
                | WINDOW_STYLE(
                    (ES_AUTOHSCROLL
                        | match k {
                            "key" => ES_PASSWORD,
                            "host" | "query" | "AudioName" | "PadName" => 0,
                            _ => ES_NUMBER,
                        }) as u32,
                );
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("EDIT"),
                PCWSTR(wide(v).as_ptr()),
                style,
                p.x,
                p.y,
                (b[2] * z) as _,
                (b[3] * z) as _,
                Some(hwnd(win)),
                None,
                None,
                None,
            )
            .ok()?;
            let font = CreateFontW(
                (-17. * z) as _,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Microsoft YaHei UI"),
            );
            let _ = SendMessageW(h, WM_SETFONT, Some(WPARAM(font.0 as _)), Some(LPARAM(1)));
            let _ = SendMessageW(
                h,
                0xc5,
                Some(WPARAM(match k {
                    "key" => 256,
                    "host" => 262,
                    "query" => 72,
                    "AudioName" | "PadName" => 20,
                    _ => 4,
                })),
                None,
            );
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetFocus(Some(h));
            let _ = SendMessageW(h, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
            Some(Self(h, k.into(), font))
        }
    }
}
fn bounds(k: &str) -> (i64, i64, &'static str) {
    match k {
        "Scale" => (70, 160, "%"),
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
#[derive(Default)]
pub struct Form {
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
    pub fn input(&mut self, win: &Window, k: &str, b: Box4) {
        let val = match k {
            "host" => self.host.clone(),
            "key" => self.key.clone(),
            "query" => self.query.clone(),
            "AudioName" | "PadName" => s(&self.draft[k]).to_owned(),
            _ => self.draft[k].to_string(),
        };
        self.edit = Edit::open(win, b, k, &val)
    }
    pub fn commit(&mut self) -> Option<String> {
        let e = self.edit.take()?;
        let mut buf = [0u16; 265];
        let len = unsafe { GetWindowTextW(e.0, &mut buf) };
        let v = String::from_utf16_lossy(&buf[..len as usize]);
        match e.1.as_str() {
            "host" => self.host = v,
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
        Some(e.1.clone())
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
        1. - (1. - (t.elapsed().as_secs_f32() / 0.18).min(1.)).powi(3)
    }
    pub fn animating(&self) -> bool {
        self.transition.is_some()
    }
    pub fn action<'a>(&mut self, cmd: &'a str) -> &'a str {
        let (op, k) = cmd.split_once(':').unwrap_or((cmd, ""));
        let i = k.parse::<usize>().unwrap_or_default();
        if !matches!(op, "preview" | "") {
            self.note.clear();
        }
        if matches!(op, "tab" | "toggle") {
            self.transition = Some((std::time::Instant::now(), cmd.into(), self.tab))
        }
        match op {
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
                self.tab = i;
                self.pos = 0.;
                return "";
            }
            "toggle" => self.draft[k] = json!(self.draft[k] != true),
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
        c.boxed(
            b,
            7.,
            0x35122031,
            if inside(b, c.mouse) { ACC } else { LINE },
        );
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
        x: f32,
        y: f32,
        w: f32,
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
            let yy = y + 46. + i as f32 * 47.;
            let off = match key {
                "PriorityPulse" => self.draft["Warnings"] != true,
                "Threshold" => self.draft["Alerts"] != true,
                "CoolingDegrees" => self.draft["Cooling"] != true,
                _ => false,
            } || self.tab == 2 && self.draft["Weather"] != true;
            let is_bool = self.draft[key].is_boolean();
            c.text(
                [
                    x + 17.,
                    yy,
                    w - if is_bool {
                        95.
                    } else if key == "Font" || key == "Tone" {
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
                    let (lo, hi, u) = bounds(key);
                    let b = [end - 132., yy, 66., 34.];
                    c.boxed(b, 7., 0x22000000, LINE);
                    c.text(b, &format!("{} {u}", self.draft[key]), 13., WHITE, true, 0);
                    c.tip(b, format!("edit:{key}"), format!("{lo} – {hi} {u}"));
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
    pub fn draw(&mut self, c: &mut Canvas, d: &V, frame: usize) {
        let w = c.w;
        let h = c.h;
        let width = (w - 44.).min(960.);
        let x = (w - width) / 2.;
        c.boxed([1., 1., w - 2., h - 2.], 19., 0xd117202d, 0x52ffffff);
        header(c, "DeskGlimpse    /    设置", true, false);
        if self.progress() >= 1. {
            self.transition = None
        }
        let mut pos = self.tab as f32;
        if let Some((_, key, old)) = &self.transition {
            if key.starts_with("tab:") {
                pos = *old as f32 + (pos - *old as f32) * self.progress();
            }
        }
        c.fill([x + 97. * pos, 57., 90., 35.], 10., 0x26a8d9ff);
        for (i, label) in ["外观", "模块", "天气", "通用"].iter().enumerate() {
            let a = x + i as f32 * 97.;
            let selected = i == self.tab;
            let b = [a, 57., 90., 35.];
            let col = if selected { ACC } else { MUTED };
            if !selected && inside(b, c.mouse) {
                c.fill(b, 10., if selected { 0x26a8d9ff } else { 0x14ffffff })
            }
            c.icon(
                [a + 12., 67., 20., 15.],
                ['\u{e790}', '\u{eca5}', '\u{e753}', '\u{e713}'][i],
                col,
            );
            c.text([a + 40., 57., 47., 35.], label, 14., col, true, -1);
            c.hit(b, format!("tab:{i}"))
        }
        let top = 105.;
        let view = h - top - 68.;
        c.clip([0., top, w, view]);
        let mut y = top - self.pos;
        if self.tab < 2 {
            let (a, b, scale) = dimensions(d);
            let preview_h = if self.tab == 1 { 146. } else { 180. };
            let zoom = scale.min((width - 55.) / a).min((preview_h - 22.) / b);
            c.boxed(
                [x, y, width, preview_h],
                15.,
                if d["dark"] == true {
                    0xc5e1eaf3
                } else {
                    0x49101b2b
                },
                LINE,
            );
            c.tr = [
                (w - a * zoom) / 2.,
                y + preview_h / 2. - b * zoom / 2.,
                zoom,
            ];
            let mark = c.hits.len();
            widget(c, d, frame, true);
            c.tr = [0., 0., 1.];
            c.font = UI.into();
            c.shadow = 0;
            c.hits.truncate(mark);
            c.text(
                [x + width - 78., y + 7., 62., 16.],
                &format!("{}%", self.draft["Scale"]),
                11.,
                if d["dark"] == true { INK } else { MUTED },
                false,
                1,
            );
            y += preview_h + 14.;
            if self.tab == 1 {
                let stack = width < 540.;
                let cell = if stack { width } else { (width - 14.) / 2. };
                for (idx, (key, label)) in [("AudioName", "耳机名称"), ("PadName", "手柄名称")]
                    .into_iter()
                    .enumerate()
                {
                    let xx = if stack {
                        x
                    } else {
                        x + idx as f32 * (cell + 14.)
                    };
                    let yy = if stack { y + idx as f32 * 44. } else { y };
                    c.text([xx + 4., yy, 73., 34.], label, 13., WHITE, false, -1);
                    let value = s(&self.draft[key]).to_owned();
                    self.field(
                        c,
                        [xx + 79., yy, cell - 79., 34.],
                        key,
                        if value.is_empty() {
                            "默认名称（留空恢复）"
                        } else {
                            &value
                        },
                    );
                }
                y += if stack { 92. } else { 48. };
            }
            let split = w >= 735.;
            let cw = if split { (width - 14.) / 2. } else { width };
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + 260.)
            };
            if self.tab == 0 {
                self.card(
                    c,
                    x,
                    y,
                    cw,
                    "显示",
                    '\u{e7f4}',
                    &[
                        ("Tone", "文字颜色"),
                        ("Font", "字体"),
                        ("Scale", "整体缩放"),
                        ("Motion", "启用动画"),
                    ],
                    245.,
                );
                self.card(
                    c,
                    a,
                    b,
                    cw,
                    "布局",
                    '\u{e8a9}',
                    &[
                        ("Reverse", "设备放在左侧"),
                        ("SwapDevices", "手柄显示在耳机上方"),
                        ("Gap", "左右间距"),
                        ("RowGap", "上下间距"),
                    ],
                    245.,
                );
            } else {
                self.card(
                    c,
                    x,
                    y,
                    cw,
                    "桌面内容",
                    '\u{e80a}',
                    &[
                        ("Clock", "时间与日期"),
                        ("Weather", "天气与气温"),
                        ("Audio", "蓝牙耳机"),
                        ("Pad", "飞智黑武士 4"),
                    ],
                    245.,
                );
                self.card(
                    c,
                    a,
                    b,
                    cw,
                    "设备与媒体",
                    '\u{e72c}',
                    &[
                        ("HeadSeconds", "蓝牙耳机刷新间隔"),
                        ("PadSeconds", "手柄刷新间隔"),
                        ("Media", "显示正在播放的音乐"),
                    ],
                    if split { 245. } else { 196. },
                )
            }
            y = b + if self.tab == 1 && !split { 196. } else { 245. };
        } else if self.tab == 3 {
            let l = x + 17.;
            let r = w - l;
            let ww = r - l;
            self.card(c, x, y, width, "显示器与位置", '\u{e7f4}', &[], 173.);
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
            y += 185.;
            self.card(
                c,
                x,
                y,
                width,
                "交互与性能",
                '\u{e9d9}',
                &[
                    ("LockPosition", "锁定桌面位置"),
                    ("Snap", "靠近屏幕边缘时吸附"),
                    ("Eco", "节能模式 · 动画限制为 5 FPS"),
                    ("ShowMode", "显示手柄模式与连接方式"),
                ],
                239.,
            );
            y += 244.;
            let pad = &d["pad"];
            let info = [s(&pad["mode"]), s(&pad["link"]), s(&pad["status"])]
                .into_iter()
                .filter(|a| !a.is_empty())
                .collect::<Vec<_>>()
                .join("  ·  ");
            c.icon([l, y + 6., 18., 16.], '\u{e7fc}', ACC);
            c.text(
                [l + 28., y, ww - 28., 28.],
                &format!("{}     {info}", device_name(&self.draft, pad, true)),
                12.,
                ACC,
                false,
                -1,
            );
            y += 28.;
        } else {
            let columns = width >= 842.;
            let width = if columns { (width - 14.) / 2. } else { width };
            let l = x + 17.;
            let r = x + width - 17.;
            let ww = r - l;
            if self.draft["Weather"] != true {
                c.text(
                    [l, y, ww, 30.],
                    "天气模块已关闭，可在「模块」中开启",
                    13.,
                    ACC,
                    false,
                    -1,
                );
                y += 35.
            }
            let first_row = y;
            self.card(c, x, y, width, "和风天气", '\u{e753}', &[], 244.);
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
            self.card(c, x, y, width, "预报地点", '\u{e707}', &[], 164.);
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
                x,
                y,
                width,
                "天气显示",
                '\u{e753}',
                &[
                    ("Daily", "显示今日高低温"),
                    ("WeatherMinutes", "实况刷新间隔"),
                    ("RainChart", "未来两小时雨强 · 每柱 5 分钟"),
                ],
                196.,
            );
            y += 210.;
            self.card(
                c,
                x,
                y,
                width,
                "气象预警与降温",
                '\u{e7ba}',
                &[
                    ("Warnings", "显示气象预警"),
                    ("PriorityPulse", "橙色、红色预警图标呼吸闪烁"),
                    ("Cooling", "明日降温提醒"),
                    ("CoolingDegrees", "降温达到"),
                ],
                244.,
            );
            y += 258.;
            self.card(
                c,
                x,
                y,
                width,
                "降雨提醒",
                '\u{e7ed}',
                &[
                    ("Alerts", "未来 3 小时有雨时提醒"),
                    ("Threshold", "降雨概率阈值"),
                ],
                175.,
            );
            c.text(
                [l, y + 133., ww, 27.],
                "北京时间 · 每 5 分钟检查，每两小时最多提醒一次",
                12.,
                MUTED,
                false,
                -1,
            );
            y += 175.
        }
        c.pop();
        self.max = (y + self.pos - top - view + 6.).max(0.);
        scroll(c, top, view, self.pos, self.max);
        let footer = h.min(y + 92.);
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
    fn local_draft() {
        let mut f = Form {
            draft: config::defaults(),
            ..Default::default()
        };
        for _ in 0..100 {
            f.action("inc:Scale");
        }
        assert_eq!(f.draft["Scale"], 160);
        f.action("toggle:Pad");
        assert_eq!(f.draft["Pad"], false);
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
