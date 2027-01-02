#![recursion_limit = "256"]
#![windows_subsystem = "windows"]
mod atlas;
mod battery_cache;
mod battery_service;
mod brightness;
mod calendar;
mod capture;
mod clip_history;
mod components;
mod config;
mod desktop;
mod devices;
mod grid;
mod hotspot;
mod http;
mod lyrics;
mod media;
mod scheduler;
mod sound;
mod sources;
mod stats;
mod weather;
use config::{Res, coords};
use serde_json::{Value as V, json};
use std::{
    collections::{HashMap, HashSet},
    thread,
    time::Duration,
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopProxy, EventLoopWindowTarget},
    platform::windows::WindowBuilderExtWindows,
    window::{Window, WindowBuilder},
};
use weather::{Weather, now};

mod flac;
mod form;
mod paint;
mod ui;
use form::Form;
use paint::*;
use std::time::Instant;
use tao::{
    event::{ElementState, MouseButton, MouseScrollDelta},
    platform::windows::EventLoopBuilderExtWindows,
};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL},
    WindowsAndMessaging::{MSG, WM_KEYDOWN},
};
include!(concat!(env!("OUT_DIR"), "/assets.rs"));
#[derive(Debug)]
enum Msg {
    AudioPanel(usize, u64, V),
    Tool(bool, u64, V, clip_history::Images),
    Key(usize),
    MediaChanged,
    Samples(u64, V),
    Lyrics(u64, lyrics::Lines, &'static str),
    CoverReady(u64, V, media::Cover),
    Music(u64, V, Option<media::Cover>),
    Data(&'static str, u64, Res<V>),
    Reply(u64, V),
}
type Proxy = EventLoopProxy<Msg>;
const DESK: usize = 0;
const SETTINGS: usize = 1;
const ALERT: usize = 2;
const CAL: usize = 3;
const MENU: usize = 4;
const BOARD: usize = 5;
const DETAIL: usize = BOARD + 1;
const PANEL_COUNT: usize = DETAIL + components::CATALOG.len();
fn detail(id: &str) -> usize {
    DETAIL
        + components::CATALOG
            .iter()
            .position(|c| c.id == id)
            .expect("registered component")
}

struct Panel {
    board: grid::BoardMotion,
    form: Form,
    window: Window,
    c: Canvas,
    calendar_press: Option<(f32, f32)>,
    pressed: String,
    click: Option<Instant>,
    pinned: bool,
    shown: bool,
    opened: Instant,
    entering: bool,
    last_size: (f64, f64),
}
impl Panel {
    fn new(i: usize, target: &EventLoopWindowTarget<Msg>, p: &V) -> Self {
        let settings = i == SETTINGS;
        let a = desktop::screen(&desktop::screens(), p).work;
        let mut b = WindowBuilder::new()
            .with_title(if i >= DETAIL {
                format!(
                    "DeskGlimpse · {}",
                    grid::name(components::CATALOG[i - DETAIL].id)
                )
            } else {
                [
                    "DeskGlimpse",
                    "DeskGlimpse 设置",
                    "气象预警",
                    "月历",
                    "快捷菜单",
                    "DeskGlimpse · 桌面整理",
                ][i]
                    .to_owned()
            })
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_focused(false)
            .with_visible(false)
            .with_resizable(settings)
            .with_skip_taskbar(!settings && i != BOARD)
            .with_focusable(i != DESK)
            .with_inner_size(if settings {
                LogicalSize::new(792., 646.)
            } else if i == MENU {
                LogicalSize::new(152., 94.)
            } else {
                LogicalSize::new(414., 164.)
            });
        if settings {
            b = b.with_min_inner_size(LogicalSize::new(440., 348.))
        }
        use tao::platform::windows::IconExtWindows;
        let window = b
            .with_window_icon(tao::window::Icon::from_resource(1, None).ok())
            .build(target)
            .expect("Window");
        if settings {
            let d = window.scale_factor();
            let width = (792. * d).min((a.right - a.left - 24) as f64);
            let height = (646. * d).min((a.bottom - a.top - 30) as f64);
            window.set_inner_size(LogicalSize::new(width / d, height / d));
            let x = (((a.right + a.left) as f64 - width) * 0.5)
                .min(a.right as f64 - 445. * d - width)
                .max((a.left + 8) as f64);
            window.set_outer_position(PhysicalPosition::new(
                x as i32,
                ((a.top + a.bottom - height as i32) / 2).max(a.top),
            ));
        }
        if i == BOARD {
            window.set_outer_position(PhysicalPosition::new(a.left, a.top));
            window.set_inner_size(tao::dpi::PhysicalSize::new(
                (a.right - a.left) as u32,
                (a.bottom - a.top) as u32,
            ));
        }
        paint::layered(&window);
        if settings || i == DESK {
            paint::watch_window(&window);
        }
        Self {
            window,
            board: Default::default(),
            c: Canvas::new().expect("Direct2D"),
            form: if settings {
                Form::new(p)
            } else {
                Form::default()
            },
            calendar_press: None,
            pressed: String::new(),
            click: None,
            pinned: false,
            shown: false,
            opened: Instant::now(),
            entering: true,
            last_size: (0., 0.),
        }
    }
    fn show(&self) {
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.set_focus();
        paint::layered(&self.window)
    }
    fn draw(
        &mut self,
        i: usize,
        data: &V,
        frame: usize,
        parent: Option<(&Window, &[desktop::Rect])>,
        monitor: &desktop::Screen,
        tools: &components::tools::Tools,
    ) -> windows::core::Result<(f64, f64)> {
        let win = &self.window;
        let c = &mut self.c;
        let area = monitor.work;
        let dpi = win.scale_factor();
        let aw = (area.right - area.left) as f32 / dpi as f32 - 14.;
        let ah = (area.bottom - area.top) as f32 / dpi as f32 - 12.;
        if !self.shown && (matches!(i, ALERT | CAL) || i >= DETAIL) {
            let (w, h) = if i == CAL {
                calendar::panel_size(aw, ah)
            } else {
                (396f32.min(aw), 380f32.min(ah))
            };
            desktop::position(win, w as _, h as _, parent, monitor, &data["o"])
        }
        let f = &mut self.form;
        let t = if i == DESK && data["o"]["Motion"] == true {
            (self.opened.elapsed().as_secs_f32()
                * data["o"]["Speed"].as_f64().unwrap_or(100.) as f32
                / 18.)
                .min(1.)
        } else {
            1.
        };
        self.entering = t < 1.;
        c.opacity = (255. - 180. * (1. - t).powi(3)) as u8;
        for _ in 0..5 {
            c.begin(win)?;
            c.font = paint::selected_font(&data["o"]);
            let mut size = (c.w, c.h);
            match i {
                DESK => {
                    let (w, h, scale) = ui::dimensions(data);
                    let z = scale
                        .min((aw - 18.) / w)
                        .min((ah - 14.) / (h + ui::weather_reserve(data)));

                    c.tr = [9., 7., z];
                    c.fill([0., 0., w, h], 0., 0x01000000);
                    let height = ui::widget(c, data, frame, false);
                    // Keep a stable HWND while rows slide up. Resize once after the transition.
                    let height = if self.shown
                        && c.transitioning
                        && (self.last_size.0 - w as f64 * z as f64 - 18.).abs() < 0.05
                    {
                        let stable = height.max((self.last_size.1 as f32 - 14.) / z);
                        if c.page_slide.is_some() {
                            stable.max(h + ui::weather_reserve(data))
                        } else {
                            stable
                        }
                    } else {
                        height
                    };
                    size = (w * z + 18., height * z + 14.);
                    c.tr = [0., 0., 1.];
                    c.font = paint::selected_font(&data["o"]);
                    c.shadow = 0;
                }
                SETTINGS => f.draw(c, data, frame),
                DETAIL.. => size = tools.panel(c, data, self.pinned),
                MENU => ui::menu(c),
                BOARD => {
                    grid::overview(c, &f.draft, &mut self.board);
                }
                CAL => {
                    let opts = &data["o"];
                    f.calendar.countdown = grid::countdowns(opts);
                    size = calendar::panel_size(aw, ah);
                    calendar::draw(
                        c,
                        &mut f.calendar,
                        data["o"]["Motion"] == true,
                        data["o"]["Speed"].as_f64().unwrap_or(100.) as f32 / 100.,
                        &data["o"],
                        self.pinned,
                    );
                }
                _ => {
                    let total = ui::alert(c, data, f.pos);
                    size = (396f32.min(aw), total.clamp(150., 560.).min(ah));
                    f.max = (total - size.1).max(0.)
                }
            }
            if i == DESK {
                c.desktop_button_feedback(&self.pressed);
            }
            if let Some(hit) = c.hovered().cloned().filter(|a| !a.hint.is_empty()) {
                let w = (hit.hint.chars().count() as f32 * 12. + 20.).min(c.w - 10.);
                let x = (c.mouse.0 - w * 0.5).clamp(4., (c.w - w - 4.).max(4.));
                let y = if c.mouse.1 > 38. {
                    c.mouse.1 - 35.
                } else {
                    c.mouse.1 + 17.
                };
                c.boxed([x, y, w, 27.], 7., 0xf1223041, LINE);
                c.text([x + 6., y, w - 12., 27.], &hit.hint, 12., WHITE, false, 0)
            }
            c.end(win)?;
            if f.pos > f.max {
                f.pos = f.max;
                continue;
            }
            let (w, h) = (size.0 as f64, size.1 as f64);
            let actual = win.inner_size();
            if !matches!(i, SETTINGS | MENU | BOARD)
                && ((w * dpi).ceil() as u32 != actual.width
                    || (h * dpi).ceil() as u32 != actual.height
                    || i == DESK && !self.shown)
            {
                if self.shown && i != DESK {
                    desktop::resize_panel(win, w, h);
                } else {
                    desktop::position(win, w, h, parent, monitor, &data["o"]);
                }
                if (w * dpi).ceil() as u32 != actual.width
                    || (h * dpi).ceil() as u32 != actual.height
                {
                    continue;
                }
            }
            if !self.shown {
                self.shown = true;
                if i == DESK {
                    win.set_visible(true);
                } else {
                    win.set_visible(true);
                    win.set_focus();
                    if matches!(i, MENU | BOARD) {
                        desktop::activate(win);
                    }
                }
                paint::layered(win);
                continue;
            }
            self.last_size = (w, h);
            return Ok((w, h));
        }
        Ok((c.w as _, c.h as _))
    }
}
struct Drag {
    grip: (i32, i32),
    start: (i32, i32),
    moved: bool,
}
struct App {
    tools: Vec<components::tools::Tools>,
    samples: sources::Hub,
    screens: Vec<desktop::Screen>,
    drag: Option<Drag>,
    battery: bool,
    hidden_since: Option<Instant>,

    proxy: Proxy,
    state: V,
    window_title: String,
    frame: usize,
    views: Vec<Option<Panel>>,
    saved: V,
    p: V,
    audio: V,
    pad: V,
    pad_filter: devices::PadFilter,
    media: V,
    cover: Option<media::Cover>,
    lyrics: lyrics::Lines,
    lyric_source: &'static str,
    lyric_track: V,
    lyric_cache: std::collections::VecDeque<(V, lyrics::Lines, &'static str)>,
    lyric_serial: u64,
    lyric_retry: Option<Instant>,
    lyric_misses: usize,
    player: Option<std::sync::mpsc::Sender<media::Request>>,
    w: Weather,
    hidden: weather::HiddenAlerts,
    preview: Weather,
    generation: u64,
    edit: u64,
    due: HashMap<&'static str, i64>,
    busy: HashSet<&'static str>,
    visible: bool,
    light: bool,
    selected: Option<String>,
    size: (f64, f64),
    page: usize,
    page_delta: f32,
    audio_pages: components::AudioPages,
    day_offset: usize,
    day_delta: f32,
    focus_from_clock: bool,
    memo_delta: f32,
    memo_offset: usize,
    reveal: String,
    manual: i64,
    failures: usize,
    frames: u32,
}
impl App {
    fn new(proxy: Proxy, p: V, w: Weather, hidden: weather::HiddenAlerts) -> Self {
        Self {
            tools: (0..PANEL_COUNT).map(|_| Default::default()).collect(),
            samples: Default::default(),
            screens: desktop::screens(),
            drag: None,
            battery: desktop::on_battery(),
            hidden_since: None,
            proxy,
            state: V::Null,
            window_title: String::new(),
            frame: 0,
            views: (0..PANEL_COUNT).map(|_| None).collect(),
            saved: p.clone(),
            p,
            w,
            hidden,
            preview: Weather::default(),
            generation: 0,
            edit: 0,
            audio: json!({"status":"正在读取"}),
            pad: json!({"status":"检测中"}),
            pad_filter: Default::default(),
            media: V::Null,
            cover: None,
            lyrics: Default::default(),
            lyric_source: "",
            lyric_track: V::Null,
            lyric_cache: Default::default(),
            lyric_serial: 0,
            lyric_retry: None,
            lyric_misses: 0,
            player: None,
            due: HashMap::new(),
            busy: HashSet::new(),
            visible: true,
            light: false,
            selected: None,
            size: (414., 164.),
            page: 0,
            page_delta: 0.,
            audio_pages: Default::default(),
            day_offset: 0,
            day_delta: 0.,
            focus_from_clock: false,
            memo_delta: 0.,
            memo_offset: 0,
            reveal: String::new(),
            manual: 0,
            failures: 0,
            frames: 0,
        }
    }

    fn panel(&mut self, i: usize, target: &EventLoopWindowTarget<Msg>) {
        if i == SETTINGS
            && let Some(board) = &self.views[BOARD]
        {
            board.show();
            return;
        }
        if self.views[i].is_none() {
            let mut panel = Panel::new(i, target, if i == BOARD { &self.p } else { &self.saved });
            if i == SETTINGS && !self.state.is_null() {
                grid::init_pages(&mut panel.form.draft, &self.state);
            }
            if i == CAL {
                panel.form.calendar.load_local();
            }
            self.views[i] = Some(panel)
        } else if i == SETTINGS {
            self.views[i].as_ref().unwrap().show()
        } else if i == ALERT {
            self.views[i].as_mut().unwrap().form.pos = 0.
        }
    }
    fn render(&mut self, i: usize) {
        if i == SETTINGS && self.views[BOARD].is_some() {
            return;
        }
        // Place new panels beside existing windows when there is space.
        let avoid = if (i >= DETAIL || matches!(i, CAL | ALERT))
            && self.views[i].as_ref().is_some_and(|v| !v.shown)
        {
            [CAL, ALERT]
                .into_iter()
                .chain(DETAIL..PANEL_COUNT)
                .filter(|&j| j != i)
                .filter_map(|j| {
                    self.views[j]
                        .as_ref()
                        .filter(|v| v.shown)
                        .map(|v| desktop::rect(&v.window))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let (desk, rest) = self.views.split_at_mut(1);
        let (view, parent) = if i == DESK {
            (&mut desk[0], None)
        } else {
            (&mut rest[i - 1], desk[0].as_ref().map(|v| &v.window))
        };
        let Some(v) = view else { return };
        if v.window.is_minimized() || i == DESK && !self.visible && v.shown {
            return;
        }
        let frame = if self.p["Motion"] == true {
            self.frame
        } else {
            0
        };
        if i == DESK || i == SETTINGS && matches!(v.form.tab, 0 | 4) {
            if self.media["title"].is_null() {
                v.c.forget_track();
            }
            v.c.lyrics = self.lyrics.clone();
            v.c.speed = self.p["Speed"].as_f64().unwrap_or(100.) as f32 / 100.;
            v.c.motion = self.p["Motion"] == true;
            v.c.set_cover(self.cover.as_ref());
        }
        v.c.set_theme(&self.p);
        match v.draw(
            i,
            &self.state,
            frame,
            parent.map(|w| (w, avoid.as_slice())),
            desktop::screen(&self.screens, &self.p),
            &self.tools[i],
        ) {
            Ok(size) if i == DESK => {
                if size != self.size && self.p["Tone"] == "自动" {
                    self.due.remove("tone");
                }
                self.frames = self.frames.wrapping_add(1);
                self.size = size
            }
            Err(_) => {
                if let Ok(c) = Canvas::new() {
                    v.c = c;
                }
            }
            _ => (),
        }
    }
    fn desk(&self) -> &Window {
        &self.views[0].as_ref().unwrap().window
    }
    fn close(&mut self, i: usize) {
        if i >= DETAIL {
            self.tools[i].close();
        }
        if i == SETTINGS {
            self.views[BOARD] = None;
            if self.views[CAL]
                .as_ref()
                .is_some_and(|v| v.form.calendar.picking)
            {
                self.views[CAL] = None;
            }
            self.edit += 1;
            self.busy.remove("preview");
            self.p = self.saved.clone();
            self.preview = Weather::default();
            self.due.remove("tone");
            self.due.remove("audio");
            self.due.remove("media");
            self.due.remove("pad");
        }
        if i == ALERT {
            self.selected = None
        }
        self.views[i] = None;
    }
    fn changed(&self) -> bool {
        coords(&self.saved) != coords(&self.p)
    }
    fn update(&mut self) {
        let timer = detail("timer");
        self.tools[timer].timer_default(&self.saved);
        self.tools[detail("clipboard")].clip_rows(&self.p, &self.proxy);
        self.tools[detail("brightness")].sync(&self.saved, &self.proxy);
        for i in DETAIL..PANEL_COUNT {
            let id = &self.tools[i].active;
            if self.views[i].is_some()
                && !grid::has(&self.p, id)
                && !(grid::has(&self.p, "Clock") && matches!(id.as_str(), "timer" | "focus"))
            {
                self.close(i)
            }
        }
        if !grid::has(&self.saved, "Clock")
            && !grid::has(&self.saved, "timer")
            && self.tools[timer].active.is_empty()
        {
            self.tools[timer] = Default::default();
        }
        self.update_components();
        let t = now();
        // Wait for the minute product before committing a less precise hourly notice.
        let mut w = if !grid::has(&self.p, "Weather") {
            V::Null
        } else if self.changed() {
            self.preview.view(&self.p, t, false)
        } else {
            self.w.view(
                &self.p,
                t,
                self.views[SETTINGS].is_none() && !self.busy.contains("minutely"),
            )
        };
        if !w.is_null() {
            self.hidden.filter(&self.p, &mut w);
        }
        if !grid::has(&self.p, "Weather")
            || self.p["Warnings"] != true
            || w["alerts"].as_array().is_none_or(Vec::is_empty)
        {
            self.close(ALERT)
        }
        if self.selected.as_deref().is_some_and(|id| {
            !id.is_empty()
                && !w["alerts"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v["id"] == id))
        }) {
            self.close(ALERT)
        }
        let mut opts = self.p.clone();
        opts.as_object_mut().unwrap().remove("ProtectedKey");
        opts.as_object_mut().unwrap().remove("ApiHost");
        let dark = self.p["Tone"] == "深色" || (self.p["Tone"] == "自动" && self.light);
        let (memos, total) = if grid::has(&self.p, "RecentMemos") {
            calendar::recent(&mut self.memo_offset, &self.p)
        } else {
            (V::Null, 0)
        };
        let mut data = json!({"editing":self.views[SETTINGS].is_some(),"samples":self.component_samples(),"memos":memos,"memoTotal":total,"memoOffset":self.memo_offset,"lyricSource":self.lyric_source,"lyricMiss":self.lyric_misses>0 && self.lyrics.is_empty(),"lyrics":!self.lyrics.is_empty(),"type":"state","o":opts,"weather":w,"audio":self.audio,"pad":self.pad,"media":self.media,"dark":dark,"selected":self.selected,"active":self.visible||self.views[SETTINGS].is_some()});

        data["audioPage"] = json!(self.audio_pages.set_devices(&self.audio));
        if grid::slot(&self.state["o"]) != grid::slot(&data["o"]) {
            self.page = 0;
            self.page_delta = 0.;
        }
        {
            let area = desktop::screen(&self.screens, &self.p).work;
            let logical = (area.bottom - area.top) as f32 / self.desk().scale_factor() as f32;
            let scale = data["o"]["Scale"].as_f64().unwrap_or(100.) as f32 / 100.;
            let reserve = ui::weather_reserve(&data);
            data["reveal"] = json!(std::mem::take(&mut self.reveal));
            self.page = grid::paginate(&mut data, (logical - 26.) / scale - reserve, self.page);
            data.as_object_mut().unwrap().remove("reveal");
            if data["pages"] == 1 {
                self.page_delta = 0.;
            }
        }
        let changed = self.state != data;
        if !grid::has(&data["o"], "Weather") && grid::has(&self.state["o"], "Weather") {
            for panel in self.views.iter_mut().flatten() {
                panel.c.trim(false)
            }
        }
        let position_changed = ["Screen", "Anchor", "OffsetX", "OffsetY"]
            .iter()
            .any(|k| self.state["o"][*k] != data["o"][*k]);
        let calendar_changed = self.views[CAL].is_some()
            && [
                "Font",
                "CalendarTransparency",
                "ExtraDays",
                "AnnualEvent",
                "Theme",
                "Radius",
                "Motion",
                "Speed",
                "Grid",
            ]
            .iter()
            .any(|k| self.state["o"][*k] != data["o"][*k]);
        self.state = data;
        if position_changed {
            self.due.remove("tone");
            self.place();
        }
        if self.visible && (changed || self.views[DESK].as_ref().is_some_and(|v| !v.shown)) {
            self.render(DESK)
        }
        if let Some(v) = self.views[SETTINGS].as_mut()
            && !matches!(v.form.tab, 0 | 4)
        {
            v.c.trim(true)
        }
        self.render(SETTINGS);
        for i in DETAIL..PANEL_COUNT {
            if self.views[i].is_some() {
                self.render(i);
            }
        }
        if let Some(v) = self.views[CAL].as_mut() {
            if position_changed {
                v.shown = false
            }
            if !v.shown
                || calendar_changed
                || v.form.calendar.drawn_on != Some(chrono::Local::now().date_naive())
            {
                self.render(CAL);
            }
        }
        if let Some(panel) = self.views[ALERT].as_mut() {
            if position_changed {
                panel.shown = false
            }
            if changed || !panel.shown {
                self.render(ALERT)
            }
        }
    }
    fn settings(&mut self, m: &V, cmd: &str) -> Res<()> {
        if cmd == "close" {
            self.close(SETTINGS);
            return Ok(());
        }
        let text = m["query"].as_str().unwrap_or("").to_owned();
        let custom = cmd == "search" && text.contains([',', '，']);
        let mut opt = config::draft(&self.saved, m, cmd != "preview" && !custom)?;
        match cmd {
            "save" => {
                grid::clear_blank_countdown(&mut opt, &self.saved);
                if grid::arg(&opt, "days").is_empty() {
                    grid::cycle_day(&mut opt, true);
                }
                grid::validate_fields(&opt, &self.saved)?;
                config::commit(&self.saved, &opt)?;
                let source = coords(&self.saved) != coords(&opt)
                    || self.saved["ApiHost"] != opt["ApiHost"]
                    || self.saved["ProtectedKey"] != opt["ProtectedKey"];
                if source {
                    self.w = Weather::default();
                    if let Ok(k) = config::key() {
                        let _ = k.delete_value("QWeatherRainNotice");
                        let _ = k.delete_value("QWeatherCurrent");
                    }
                }
                let changed = source
                    || grid::has(&opt, "Weather") != grid::has(&self.saved, "Weather")
                    || [
                        "WeatherMinutes",
                        "Alerts",
                        "Daily",
                        "RainChart",
                        "Cooling",
                        "Warnings",
                    ]
                    .iter()
                    .any(|&k| opt[k] != self.saved[k]);
                if !grid::has(&opt, "Weather") {
                    self.w = Default::default();
                }
                self.saved = opt;
                if changed {
                    self.generation += 1;
                    self.busy.clear();
                    self.due.clear();
                }
                self.close(SETTINGS);
            }
            "preview" => {
                if coords(&opt) != coords(&self.p) {
                    self.preview = Weather::default();
                    self.edit += 1;
                    self.busy.remove("preview");
                    self.due.remove("preview");
                }
                if opt["Tone"] != self.p["Tone"] {
                    self.due.remove("tone");
                }
                self.p = opt;
            }
            "test" | "search" => {
                let proxy = self.proxy.clone();
                let action = cmd.to_string();
                let id = self.edit;
                let serial = m["serial"].clone();
                thread::spawn(move || {
                    let result = if action == "test" {
                        weather::fetch(&opt,"current").map(|v|json!({"text":v["condition"]["text"],"degrees":v["temperature"]["value"],"time":v["validTime"],"sources":v["metadata"]["attributions"]}))
                    } else {
                        weather::places(&opt, &text)
                    };
                    let response = match result {
                        Ok(v) => json!({"type":action,"value":v,"serial":serial}),
                        Err(e) => json!({"type":action,"error":e,"serial":serial}),
                    };
                    let _ = proxy.send_event(Msg::Reply(id, response));
                });
            }
            _ => (),
        }
        Ok(())
    }

    fn save_calendar_event(&mut self, clear: bool) {
        let Some(cal) = self.views[CAL].as_mut() else {
            return;
        };
        cal.form.commit();
        let state = &mut cal.form.calendar;
        let Some((date, _)) = state.chosen() else {
            return;
        };
        let Some(title) = state.event_name.clone() else {
            return;
        };
        let title = title.trim();
        let removing = clear || title.is_empty();
        if removing && !state.countdown.iter().any(|(day, _)| *day == date) {
            state.event_name = None;
            self.render(CAL);
            return;
        }
        let title = (!removing).then_some(title);
        // Calendar actions persist independently of unsaved settings, just like rest days.
        let mut saved = self.saved.clone();
        grid::set_countdown(&mut saved, date, title);
        if config::save(&saved).is_err() {
            state.event_error = true;
            self.render(CAL);
            return;
        }
        self.day_offset = 0;
        self.saved = saved;
        grid::set_countdown(&mut self.p, date, title);
        if let Some(v) = self.views[SETTINGS].as_mut() {
            grid::set_countdown(&mut v.form.draft, date, title);
        }
        self.views[CAL].as_mut().unwrap().form.calendar.event_name = None;
        if !removing {
            self.reveal = "days".into();
        }
        self.update();
        self.render(CAL);
    }
    fn toggle_calendar(&mut self, target: &EventLoopWindowTarget<Msg>) {
        if self.views[CAL].is_some() {
            self.close(CAL)
        } else {
            self.close(ALERT);
            self.panel(CAL, target)
        }
    }
    fn finish_board(&mut self, apply: bool) {
        let Some(board) = self.views[BOARD].take() else {
            return;
        };
        if let Some(settings) = self.views[SETTINGS].as_mut() {
            if apply {
                let f = &mut settings.form;
                f.draft["Grid"]["breaks"] = board.form.draft["o"]["Grid"]["breaks"].clone();
                f.draft["Grid"].as_object_mut().unwrap().remove("split");
                let ix = grid::index(&f.draft);
                f.draft["Grid"]["sets"][ix] = board.form.draft["o"]["Grid"]["sets"][ix].clone();
                if !board.form.tile.is_empty() {
                    f.tile = board.form.tile.clone();
                    self.reveal = f.tile.clone();
                    f.locate_tile = true;
                }
            }
            drop(board);
            settings.show();
            if apply {
                let msg = settings.form.msg();
                let _ = self.settings(&msg, "preview");
            }
        }
    }
    fn component_settings(&mut self, id: &str, target: &EventLoopWindowTarget<Msg>) {
        if !grid::has(&self.p, id) {
            return;
        }
        self.close(MENU);
        self.panel(SETTINGS, target);
        if let Some(panel) = self.views[SETTINGS].as_mut() {
            let form = &mut panel.form;
            form.commit();
            form.popup.clear();
            form.tile = id.into();
            form.tab = 4;
            form.section = 0;
            form.pos = 0.;
            form.locate_tile = true;
            self.reveal = id.into();
        }
    }
    fn accept_lyrics(&mut self, id: u64, lines: lyrics::Lines, source: &'static str) {
        if id != self.lyric_serial {
            return;
        }
        if lines.is_empty() && self.lyric_misses < 2 {
            self.lyric_retry =
                Some(Instant::now() + Duration::from_secs([2, 6][self.lyric_misses]));
            self.lyric_misses += 1;
        }
        if !lines.is_empty() {
            self.lyric_cache
                .push_front((self.lyric_track.clone(), lines.clone(), source));
            self.lyric_cache.truncate(6);
        }
        self.lyrics = lines;
        self.lyric_source = source;
        self.state["lyricMiss"] = json!(self.lyrics.is_empty());
        self.state["lyrics"] = json!(!self.lyrics.is_empty());
        self.state["lyricSource"] = json!(source);
        self.render(DESK);
        self.render(SETTINGS);
        return;
    }
    fn sync_sound(&mut self, i: usize) {
        if self.tools[i].audio() || i == detail("brightness") {
            let v = self.component_samples();
            if v != self.state["samples"] {
                self.state["samples"] = v;
                if self.visible {
                    self.render(DESK)
                }
            }
        }
    }
    fn action(&mut self, i: usize, cmd: &str, target: &EventLoopWindowTarget<Msg>) -> bool {
        let Some(view) = self.views[i].as_mut() else {
            return false;
        };
        match cmd {
            "board:open" if i == SETTINGS => {
                let mut snapshot = self.state.clone();
                snapshot["o"] = view.form.draft.clone();
                grid::init_pages(&mut snapshot["o"], &self.state);
                snapshot["organize"] = json!(true);
                self.panel(BOARD, target);
                let board = self.views[BOARD].as_mut().unwrap();
                board.form.draft = snapshot;
                board.c.motion = false;
                board.c.set_cover(self.cover.as_ref());
                board.c.lyrics = self.lyrics.clone();
                self.render(BOARD);
                if self.views[BOARD].as_ref().unwrap().shown {
                    self.views[SETTINGS]
                        .as_ref()
                        .unwrap()
                        .window
                        .set_visible(false);
                } else {
                    self.views[BOARD] = None;
                }
            }
            _ if i == BOARD && (cmd == "board:add" || cmd.starts_with("board:delete:")) => {
                grid::edit_pages(&mut view.form.draft["o"], cmd);
                self.render(i);
            }
            "board:done" | "board:cancel" if i == BOARD => self.finish_board(cmd == "board:done"),
            "pin" if i == CAL || i >= DETAIL && self.tools[i].can_pin() => {
                view.pinned = !view.pinned;
                view.window.set_always_on_top(view.pinned);
                self.render(i);
            }
            "drag" => {
                let _ = view.window.drag_window();
            }
            "min" => view.window.set_minimized(true),
            "max" => view.window.set_maximized(!view.window.is_maximized()),
            _ if i == DESK && cmd.starts_with("page:") => {
                let count = self.state["pages"].as_u64().unwrap_or(1).max(1) as usize;
                let next = match cmd {
                    "page:prev" => self.page.saturating_sub(1),
                    "page:next" => self.page.saturating_add(1),
                    _ => {
                        let Some(n) = cmd.strip_prefix("page:go:").and_then(|s| s.parse().ok())
                        else {
                            return false;
                        };
                        self.page_delta = 0.;
                        n
                    }
                }
                .min(count - 1);
                view.c.page_slide = if self.p["Motion"] == true && self.p["PageEffect"] != 4 {
                    grid::PageSlide::start(
                        view.c.page_slide,
                        self.page,
                        next,
                        view.c.speed,
                        Instant::now(),
                    )
                } else {
                    None
                };
                self.page = next;
            }
            "menu" if i == DESK => {
                self.close(MENU);
                self.panel(MENU, target);
                desktop::position_menu(&self.views[MENU].as_ref().unwrap().window, &self.screens);
                self.render(MENU);
            }
            "exit" if i == MENU => return true,
            "restore_alerts" if i == SETTINGS => {
                self.hidden.restore(&self.p);
                self.hidden.save();
            }
            "lyric_retry" if i == DESK && self.lyrics.is_empty() && self.lyric_misses > 0 => {
                self.lyric_track = V::Null;
                self.lyric_retry = None;
                self.due.remove("media");
                self.refresh(false);
            }
            "refresh" if i == DESK => self.refresh(true),
            _ if matches!(i, DESK | ALERT) && cmd.starts_with("hide:") => {
                let id = &cmd[5..];
                if self.state["weather"]["alerts"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| weather::alert_key(v) == id))
                {
                    if let Some(idx) = self.state["weather"]["alerts"]
                        .as_array()
                        .and_then(|items| items.iter().position(|v| weather::alert_key(v) == id))
                        && idx < 3
                        && self.state["weather"]["alerts"]
                            .as_array()
                            .is_some_and(|list| list.len() <= 4)
                    {
                        self.views[DESK].as_mut().unwrap().c.removed = Some((idx, Instant::now()));
                    }
                    self.hidden.hide(&self.p, id);
                    self.hidden.save();
                    if let Some(v) = self.views[ALERT].as_mut() {
                        v.form.pos = 0.;
                    }
                }
            }
            "rain" | "drop" if i == DESK => self.w.dismiss(&self.saved, cmd),
            "pick_countdown" | "open_countdown" | "open_rest" if matches!(i, DESK | SETTINGS) => {
                let today = chrono::Local::now().date_naive();
                let date = if cmd == "open_rest" {
                    calendar::next_rest(today).map(|(d, _)| d)
                } else if cmd == "open_countdown" {
                    self.state["samples"]["days"]["sub"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                } else {
                    grid::part(&self.p, "days:1").parse().ok()
                };
                self.close(ALERT);
                self.panel(CAL, target);
                let panel = self.views[CAL].as_mut().unwrap();
                panel.form.commit();
                panel
                    .form
                    .calendar
                    .jump(date.unwrap_or(today), cmd == "pick_countdown");
                self.render(CAL);
                self.views[CAL].as_ref().unwrap().show();
            }
            "event_save" | "event_clear" if i == CAL => {
                self.save_calendar_event(cmd == "event_clear")
            }
            "use_countdown" if i == CAL && view.form.calendar.picking => {
                if let Some((date, note)) = view.form.calendar.chosen()
                    && let Some(settings) = &mut self.views[SETTINGS]
                {
                    let f = &mut settings.form;
                    f.commit();
                    if grid::part(&f.draft, "days:0").is_empty() {
                        grid::set_part(
                            &mut f.draft,
                            "days:0",
                            if note.is_empty() { "倒数日" } else { &note },
                        );
                    }
                    grid::set_part(&mut f.draft, "days:1", &date.to_string());
                    let msg = f.msg();
                    settings.show();
                    self.close(CAL);
                    self.reveal = "days".into();
                    let _ = self.settings(&msg, "preview");
                    self.update();
                }
            }
            "clipboard_history" if i == DESK => {
                return self.action(DESK, "expand:clipboard", target);
            }
            "close" if matches!(i, ALERT | CAL) || i >= DETAIL => self.close(i),
            "guide_project" | "guide_host"
                if i == SETTINGS && view.form.popup == "guide:Weather" =>
            {
                use windows::core::w;
                sources::open_settings(if cmd == "guide_project" {
                    w!("https://console.qweather.com/project")
                } else {
                    w!("https://console.qweather.com/setting")
                });
            }
            _ if i == SETTINGS && cmd.starts_with("system:") => {
                use windows::core::w;
                let uri = match &cmd[7..] {
                    "wifi" => w!("ms-availablenetworks:"),
                    "hotspot" => w!("ms-settings:network-mobilehotspot"),
                    "sound" => w!("ms-settings:sound"),
                    "clipboard" => w!("ms-settings:clipboard"),
                    "display" => w!("ms-settings:display"),
                    "bluetooth" => w!("ms-settings:bluetooth"),
                    _ => return false,
                };
                sources::open_settings(uri);
            }
            _ if i == DESK && cmd.starts_with("expand:")
                || i == SETTINGS && cmd.starts_with("tool:") =>
            {
                let id = cmd.split_once(':').unwrap().1;
                if !components::tools::has_panel(id) {
                    self.component_settings(id, target);
                    return false;
                }
                if grid::has(&self.p, id) && components::get(id).is_some() {
                    let slot = detail(id);
                    if self.views[slot].is_some() {
                        self.close(slot)
                    } else {
                        self.tools[slot].open(id, &self.proxy);
                        self.panel(slot, target);
                    }
                }
            }
            "snip" | "record"
                if (i == DESK || i == detail("capture")) && grid::has(&self.p, "capture") =>
            {
                self.close(detail("capture"));
                capture::start(cmd == "record");
            }
            "launch:timer" | "launch:focus" if i == detail("Clock") => {
                let id = &cmd[7..];
                let slot = detail(id);
                if id == "focus" {
                    self.focus_from_clock = true;
                }
                self.close(i);
                if let Some(panel) = &self.views[slot] {
                    panel.show();
                } else {
                    self.tools[slot].open(id, &self.proxy);
                    self.panel(slot, target);
                }
            }
            "system_time" if i == detail("Clock") => {
                sources::open_settings(windows::core::w!("ms-settings:dateandtime"));
            }
            "Clock12" | "ClockSeconds" | "ClockNumeric" if i == detail("Clock") => {
                let value = json!(self.p[cmd] != true);
                if let Some(settings) = self.views[SETTINGS].as_mut() {
                    settings.form.draft[cmd] = value.clone();
                    self.p[cmd] = value;
                } else {
                    let mut saved = self.saved.clone();
                    saved[cmd] = value.clone();
                    if config::save(&saved).is_ok() {
                        self.saved = saved;
                        self.p[cmd] = value;
                        self.tools[i].clock_error = false;
                    } else {
                        self.tools[i].clock_error = true;
                    }
                }
            }
            "options" if i >= DETAIL => {
                let id = self.tools[i].active.clone();
                self.close(i);
                self.component_settings(
                    if grid::has(&self.p, &id) {
                        &id
                    } else {
                        "Clock"
                    },
                    target,
                );
            }
            "clipSettings" if i >= DETAIL => {
                sources::open_settings(windows::core::w!("ms-settings:clipboard"))
            }
            "displaySettings" if i >= DETAIL => {
                sources::open_settings(windows::core::w!("ms-settings:display"))
            }
            _ if i == detail("focus") && cmd.starts_with("focus:") => {
                if self.focus_from_clock && !grid::has(&self.saved, "focus") {
                    self.samples.command(cmd);
                } else {
                    self.dispatch_component(cmd);
                }
            }
            _ if i >= DETAIL => self.tools[i].action(cmd, &self.proxy),
            _ if i == DESK && (cmd.starts_with("memo_check:") || cmd.starts_with("memo_open:")) => {
                let mut args = cmd.split(':');
                let check = args.next() == Some("memo_check");
                let (Some(day), Some(index)) = (
                    args.next().and_then(|d| d.parse().ok()),
                    args.next().and_then(|n| n.parse().ok()),
                ) else {
                    return false;
                };
                if check && self.views[CAL].is_none() {
                    let mut cal = calendar::Calendar::default();
                    cal.load_local();
                    cal.toggle(day, index);
                } else {
                    self.close(ALERT);
                    self.panel(CAL, target);
                    let f = &mut self.views[CAL].as_mut().unwrap().form;
                    if check {
                        f.calendar.toggle(day, index);
                    } else {
                        f.commit();
                        f.calendar.open_note(day, index);
                    }
                    self.render(CAL);
                }
            }
            _ if i == DESK && cmd.starts_with("day:") => {
                self.close(ALERT);
                self.panel(CAL, target);
                let f = &mut self.views[CAL].as_mut().unwrap().form;
                f.commit();
                f.calendar.picking = false;
                f.calendar.action(cmd);
                self.render(CAL);
            }
            "timer_toggle" if i == DESK => self.tools[detail("timer")].toggle_timer(),
            "power_settings" if matches!(i, DESK | SETTINGS) => {
                sources::open_settings(windows::core::w!("ms-settings:powersleep"))
            }
            "component:net:wifi" if i == DESK && grid::has(&self.p, "net") => {
                sources::open_settings(windows::core::w!("ms-availablenetworks:"))
            }
            _ if i == DESK && cmd.starts_with("component:") => {
                self.dispatch_component(&cmd[10..]);
            }
            "memo_history" if i == SETTINGS => {
                self.panel(CAL, target);
                let calendar = self.views[CAL].as_mut().unwrap();
                calendar.form.commit();
                calendar.form.calendar.action("memo_history");
                calendar.show();
                self.render(CAL);
            }
            "calendar" if matches!(i, DESK | SETTINGS) => self.toggle_calendar(target),
            "settings" if matches!(i, DESK | MENU) => {
                self.close(MENU);
                self.panel(SETTINGS, target)
            }
            _ if i == CAL => {
                view.form.calendar.action(cmd);
                if cmd == "toggle_rest" {
                    self.samples.command("refresh_rest");
                }
                self.render(CAL);
            }
            _ if i == DESK && cmd.starts_with("alert:") => {
                let id = &cmd[6..];
                if self.selected.as_deref() == Some(id) {
                    self.close(ALERT)
                } else {
                    self.close(CAL);
                    self.selected = Some(id.into());
                    self.panel(ALERT, target)
                }
            }
            _ if i == SETTINGS => {
                if matches!(cmd, "next_countdown" | "clear_countdown" | "add_countdown") {
                    self.day_offset = 0;
                }
                let op = view.form.action(cmd);
                if view.form.tab == 4
                    && (cmd == "solo"
                        || cmd.starts_with("tile:")
                        || cmd.starts_with("grid:")
                        || cmd == "preview")
                {
                    self.reveal = view.form.tile.clone();
                }
                if !op.is_empty() {
                    let msg = view.form.msg();
                    if let Err(e) = self.settings(&msg, op)
                        && let Some(v) = self.views[i].as_mut()
                    {
                        v.form.note = e.into()
                    }
                }
            }
            _ => (),
        }
        false
    }
    fn place(&self) {
        if self.drag.is_none() {
            desktop::position(
                self.desk(),
                self.size.0,
                self.size.1,
                None,
                desktop::screen(&self.screens, &self.p),
                &self.p,
            )
        }
    }
    fn move_desktop(&mut self, finish: bool) {
        let Some(d) = self.drag.as_mut() else { return };
        if let Some(pt) = desktop::pointer() {
            d.moved |= pt.0.abs_diff(d.start.0) > 4 || pt.1.abs_diff(d.start.1) > 4;
            if d.moved {
                desktop::drag(
                    &self.views[0].as_ref().unwrap().window,
                    pt,
                    d.grip,
                    &self.screens,
                    &mut self.p,
                );
            }
        }
        if finish {
            let Some(d) = self.drag.take() else { return };
            if !d.moved {
                return;
            }
            self.views[0].as_mut().unwrap().click = None;
            if let Some(panel) = self.views[SETTINGS].as_mut() {
                for key in ["Screen", "Anchor", "OffsetX", "OffsetY"] {
                    panel.form.draft[key] = self.p[key].clone()
                }
            } else {
                // Only move the desktop.
                let mut moved = self.saved.clone();
                for key in ["Screen", "Anchor", "OffsetX", "OffsetY"] {
                    moved[key] = self.p[key].clone()
                }
                if config::save(&moved).is_ok() {
                    self.saved = moved
                }
            }
            self.update();
            self.place()
        }
    }
    fn input(
        &mut self,
        i: usize,
        event: WindowEvent<'_>,
        target: &EventLoopWindowTarget<Msg>,
    ) -> bool {
        if i == DESK && self.drag.is_some() {
            if matches!(&event, WindowEvent::CursorMoved { .. }) {
                self.move_desktop(false);
                return false;
            }
            if matches!(
                &event,
                WindowEvent::MouseInput {
                    button: MouseButton::Left,
                    state: ElementState::Released,
                    ..
                }
            ) {
                self.move_desktop(true);
                return false;
            }
        }
        let slider = if i == DESK { detail("brightness") } else { i };
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let mut cmd = String::new();
        match event {
            WindowEvent::KeyboardInput { event, .. }
                if i == detail("timer") && event.state == ElementState::Pressed =>
            {
                if let Some(n) = event
                    .text
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|n| *n < 10)
                {
                    self.tools[i].input_digit(n);
                    self.update();
                }
                return false;
            }
            WindowEvent::Focused(false) if i == BOARD => {
                v.board.release(&mut f.draft["o"], false);
                v.pressed.clear();
                self.render(i);
                return false;
            }
            WindowEvent::CloseRequested if i == BOARD => {
                self.finish_board(false);
                self.update();
                return false;
            }
            WindowEvent::Focused(false)
                if i >= DETAIL || (i == DESK && v.pressed.starts_with("level:")) =>
            {
                v.pressed.clear();
                self.tools[slider].drag = None;
                self.sync_sound(slider);
                return false;
            }
            WindowEvent::Focused(false) if i == MENU => {
                self.close(MENU);
                return false;
            }
            WindowEvent::CloseRequested => {
                if i == DESK {
                    return true;
                }
                self.close(i);
                self.update();
                return false;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                f.commit();
                f.popup.clear();
                self.render(i);
                return false;
            }
            WindowEvent::CursorLeft { .. } => {
                c.mouse = (-1., -1.);
                self.render(i);
                return false;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let old = c.hovered().cloned();
                c.mouse = (position.x as f32 / c.dpi, position.y as f32 / c.dpi);
                if i == CAL
                    && let Some((x, y)) = v.calendar_press
                {
                    if !desktop::held() {
                        v.calendar_press = None;
                    } else if (x - c.mouse.0).hypot(y - c.mouse.1) >= 5. {
                        v.calendar_press = None;
                        v.pressed.clear();
                        let _ = v.window.drag_window();
                        return false;
                    }
                }
                if i == BOARD && v.pressed.starts_with("arrange:") {
                    if !desktop::held() {
                        v.pressed.clear();
                        v.board.release(&mut f.draft["o"], false);
                    } else {
                        v.board.track(&mut f.draft["o"], c);
                    }
                    v.window.set_cursor_icon(tao::window::CursorIcon::Grabbing);
                    // Coalesce high-frequency pointer events into one board redraw per frame.
                    c.transitioning = true;
                    return false;
                }
                if let Some(prefix) = ["grid:opacity:", "grid:bgOpacity:"]
                    .into_iter()
                    .find(|prefix| v.pressed.starts_with(*prefix))
                {
                    if !desktop::held() {
                        v.pressed.clear();
                        return false;
                    }
                    if let Some(hit) = c
                        .hits
                        .iter()
                        .filter(|hit| hit.cmd.starts_with(prefix))
                        .min_by(|a, b| {
                            let distance = |h: &Hit| (h.b[0] + h.b[2] / 2. - c.mouse.0).abs();
                            distance(a).total_cmp(&distance(b))
                        })
                        && hit.cmd != v.pressed
                    {
                        v.pressed = hit.cmd.clone();
                        let command = v.pressed.clone();
                        self.action(i, &command, target);
                        self.update();
                    }
                    return false;
                } else if v.pressed.starts_with("tile:") {
                    if !desktop::held() {
                        v.pressed.clear();
                        return false;
                    }
                    if old.as_ref().map(|h| h.b) != c.hovered().map(|h| h.b) {
                        self.render(i)
                    }
                    return false;
                } else if (i == DESK || i >= DETAIL) && v.pressed.starts_with("level:") {
                    if !desktop::held() {
                        self.tools[slider].drag = None;
                        v.pressed.clear();
                        self.sync_sound(slider);
                        return false;
                    } else if let Some(hit) = c.hits.iter().find(|h| h.cmd == v.pressed) {
                        self.tools[slider].slide(&v.pressed, (c.mouse.0 - hit.b[0]) / hit.b[2]);
                        self.sync_sound(slider);
                    }
                } else if v.pressed == "component:Media:seek" {
                    if let Some(hit) = c.hits.iter().find(|hit| hit.cmd == "component:Media:seek") {
                        c.scrub = Some(((c.mouse.0 - hit.b[0]) / hit.b[2]).clamp(0., 1.));
                    }
                } else if v.pressed == "scroll" {
                    let (top, h) = if i == SETTINGS {
                        (105., c.h - 173.)
                    } else {
                        (55., c.h - 70.)
                    };
                    let thumb = (h * h / (h + f.max)).max(26.);
                    f.pos = ((c.mouse.1 - top - thumb / 2.) / (h - thumb)).clamp(0., 1.) * f.max;
                } else {
                    let hot = c.hovered();
                    v.window.set_cursor_icon(
                        if hot.is_some_and(|a| {
                            a.cmd == "drag"
                                || a.cmd.starts_with("tile:")
                                || a.cmd.starts_with("arrange:")
                        }) {
                            tao::window::CursorIcon::Grab
                        } else if hot.is_some_and(|a| {
                            !a.cmd.is_empty()
                                && !matches!(a.cmd.as_str(), "drag" | "disabled" | "guide_body")
                        }) {
                            tao::window::CursorIcon::Hand
                        } else {
                            tao::window::CursorIcon::Default
                        },
                    );
                    if old.as_ref().map(|a| a.b) == hot.map(|a| a.b)
                        && !hot.is_some_and(|h| h.cmd == "component:Media:seek")
                    {
                        return false;
                    }
                }
                self.render(i);
                return false;
            }
            WindowEvent::MouseWheel { delta, .. } if i >= DETAIL || i == CAL || i == DESK => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => {
                        calendar::detents(y, desktop::wheel_lines())
                    }
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / c.dpi / 60.,
                    _ => 0.,
                };
                if i == detail("focus")
                    && c.hovered()
                        .is_some_and(|h| h.cmd == "focus:more" || h.cmd == "focus:less")
                {
                    cmd = self.tools[i].focus_wheel(amount).into();
                } else if i == detail("timer") {
                    if let Some(h) = c.hovered() {
                        self.tools[i].adjust_time(&h.cmd, amount);
                        self.update();
                    }
                    return false;
                } else if i >= DETAIL {
                    cmd = self.tools[i].wheel(amount).into();
                } else if i == DESK {
                    if c.hovered().is_some_and(|h| h.cmd == "open_countdown") {
                        let count = grid::countdowns(&self.p).len();
                        if count > 1 {
                            match grid::wheel(&mut self.day_delta, amount) {
                                "page:prev" => {
                                    self.day_offset = (self.day_offset + count - 1) % count
                                }
                                "page:next" => self.day_offset = (self.day_offset + 1) % count,
                                _ => return false,
                            }
                            self.update();
                            return false;
                        }
                    }
                    if self.audio_pages.multiple()
                        && c.hovered().is_some_and(|h| h.cmd == "expand:Audio")
                    {
                        self.state["audioPage"] = json!(self.audio_pages.wheel(amount));
                        self.render(DESK);
                        return false;
                    }
                    let limit = (self.state["memoTotal"].as_u64().unwrap_or(0) as usize)
                        .saturating_sub(calendar::memo_rows(&self.p));
                    if limit > 0 && c.hovered().is_some_and(|h| h.cmd.starts_with("memo_")) {
                        let old = self.memo_offset;
                        match grid::wheel(&mut self.memo_delta, amount) {
                            "page:prev" => self.memo_offset = old.saturating_sub(1),
                            "page:next" => self.memo_offset = (old + 1).min(limit),
                            _ => {}
                        }
                        if old != self.memo_offset {
                            self.update();
                        }
                        return false;
                    }
                    if self.state["pages"].as_u64().unwrap_or(0) > 1 {
                        cmd = grid::wheel(&mut self.page_delta, amount).into();
                    }
                } else {
                    let edited = f.commit().is_some();
                    if f.calendar.wheel(amount) || edited {
                        if edited {
                            self.update();
                        }
                        self.render(CAL)
                    }
                    return false;
                }
            }
            WindowEvent::MouseWheel { delta, .. } if matches!(i, SETTINGS | ALERT) => {
                let edited = f.commit().is_some();
                f.wheel(match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 52.,
                    MouseScrollDelta::PixelDelta(p) => -p.y as f32 / c.dpi,
                    _ => 0.,
                });
                if !edited || i != SETTINGS {
                    self.render(i);
                    return false;
                }
                cmd = "preview".into()
            }
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Released,
                ..
            } if i == DESK => cmd = "menu".into(),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                // Recheck the pointer on press. A stationary cursor may re-enter a layered window
                // without a CursorMoved event when a menu or another window closes.
                if c.mouse.0 < 0. {
                    unsafe {
                        use windows::Win32::{
                            Foundation::POINT, Graphics::Gdi::ScreenToClient,
                            UI::WindowsAndMessaging::GetCursorPos,
                        };
                        let mut p = POINT::default();
                        if GetCursorPos(&mut p).is_ok()
                            && ScreenToClient(hwnd(&v.window), &mut p).as_bool()
                        {
                            c.mouse = (p.x as f32 / c.dpi, p.y as f32 / c.dpi)
                        }
                    }
                }
                let hit = c.hovered().cloned();
                let name = hit.as_ref().map(|a| a.cmd.as_str()).unwrap_or("");
                if i == CAL {
                    v.calendar_press = (state == ElementState::Pressed
                        && (c.mouse.1 < 53.
                            || name.starts_with("day:")
                            || name.starts_with("month:"))
                        && name != "drag"
                        && !name.starts_with("edit:"))
                    .then_some(c.mouse);
                }
                if i == DESK && name == "disabled" && state == ElementState::Pressed {
                    v.pressed.clear();
                    return false;
                }
                if state == ElementState::Pressed {
                    if i == SETTINGS && !v.window.is_maximized() {
                        use tao::window::ResizeDirection::*;
                        let (x, y) = c.mouse;
                        let side = match (x < 6., x > c.w - 6., y < 6., y > c.h - 6.) {
                            (true, _, true, _) => Some(NorthWest),
                            (_, true, true, _) => Some(NorthEast),
                            (true, _, _, true) => Some(SouthWest),
                            (_, true, _, true) => Some(SouthEast),
                            (true, _, _, _) => Some(West),
                            (_, true, _, _) => Some(East),
                            (_, _, true, _) => Some(North),
                            (_, _, _, true) => Some(South),
                            _ => None,
                        };
                        if let Some(edge) = side {
                            f.commit();
                            let _ = v.window.drag_resize_window(edge);
                            return false;
                        }
                    }
                    v.pressed = name.into();
                    if i == BOARD
                        && let Some(id) = name.strip_prefix("arrange:")
                        && let Some(h) = &hit
                    {
                        v.board.start(&f.draft["o"], id, h.b, c.mouse);
                        self.render(i);
                        return false;
                    }
                    if (i == DESK || i >= DETAIL)
                        && name.starts_with("level:")
                        && let Some(h) = &hit
                    {
                        self.tools[slider].slide(name, (c.mouse.0 - h.b[0]) / h.b[2]);
                        self.sync_sound(slider);
                        self.render(i);
                        return false;
                    }
                    if name == "component:Media:seek"
                        && let Some(b) = hit.as_ref().map(|h| h.b)
                    {
                        c.scrub = Some(((c.mouse.0 - b[0]) / b[2]).clamp(0., 1.));
                        self.render(i);
                        return false;
                    }
                    if !f.popup.is_empty() && name.is_empty() {
                        f.popup.clear();
                        self.render(i);
                        return false;
                    }
                    let edited = f.commit().is_some();
                    if let Some(k) = name.strip_prefix("edit:") {
                        f.input(
                            &v.window,
                            k,
                            if k == "new_memo" || k == "memo" {
                                [20., c.h - 46., c.w - 119., 32.]
                            } else {
                                hit.as_ref().unwrap().b
                            },
                            &c.font,
                        )
                    }
                    if edited && i == CAL {
                        self.update();
                        self.render(CAL);
                        return false;
                    }
                    if edited && i == SETTINGS {
                        cmd = "preview".into()
                    }
                    if name == "drag" || i == DESK && name.is_empty() {
                        let now = Instant::now();
                        let double = v
                            .click
                            .is_some_and(|t| now.duration_since(t).as_millis() < 450);
                        v.click = if double { None } else { Some(now) };
                        if double && matches!(i, DESK | SETTINGS) {
                            cmd = if i == DESK {
                                "refresh"
                            } else if i == SETTINGS {
                                "max"
                            } else {
                                ""
                            }
                            .into()
                        } else if name == "drag" {
                            cmd = "drag".into()
                        } else if self.p["LockPosition"] != true
                            && let Some(pt) = desktop::pointer()
                        {
                            let r = desktop::rect(&v.window);
                            self.drag = Some(Drag {
                                grip: (pt.0 - r.left, pt.1 - r.top),
                                start: pt,
                                moved: false,
                            })
                        }
                    }
                } else if (i == DESK || i >= DETAIL) && v.pressed.starts_with("level:") {
                    v.pressed.clear();
                    self.tools[slider].release(&self.proxy);
                    self.sync_sound(slider);
                    self.render(i);
                    return false;
                } else if i == BOARD && v.pressed.starts_with("arrange:") {
                    v.pressed.clear();
                    v.board.track(&mut f.draft["o"], c);
                    if let Some(id) = v.board.drop_at(&mut f.draft["o"], c) {
                        f.tile = id;
                    }
                    v.window.set_cursor_icon(tao::window::CursorIcon::Grab);
                    self.render(i);
                    return false;
                } else if let Some(from) = v
                    .pressed
                    .strip_prefix("tile:")
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    v.pressed.clear();
                    if let Some(to) = name
                        .strip_prefix("tile:")
                        .and_then(|s| s.parse::<usize>().ok())
                    {
                        if from == to {
                            cmd = name.into()
                        } else {
                            f.tile = ui::s(&grid::ids(&f.draft)[from]).into();
                            let dest = ui::s(&grid::ids(&f.draft)[to]).to_owned();
                            grid::insert_at(&mut f.draft, &f.tile, &dest, from < to);
                            cmd = "preview".into()
                        }
                    }
                } else if v.pressed == "component:Media:seek" {
                    v.pressed.clear();
                    if let Some(f) = c.scrub.take() {
                        cmd = format!("component:Media:seek:{f}");
                    }
                    self.render(i);
                } else if std::mem::take(&mut v.pressed) == name
                    && !name.starts_with("edit:")
                    && !matches!(name, "scroll" | "drag")
                {
                    cmd = name.into()
                }
            }
            _ => return false,
        }
        if cmd.is_empty() {
            let v = self.views[i].as_ref().unwrap();
            if !v.pressed.is_empty()
                && !matches!(v.pressed.as_str(), "drag" | "disabled" | "guide_body")
            {
                self.render(i);
            }
            return false;
        }
        let exit = self.action(i, &cmd, target);
        if i != CAL || cmd.starts_with("agenda_check:") {
            self.update();
        }
        exit
    }
}
fn main() {
    // Dispatch before the desktop mutex, settings, windowing and network initialization.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--battery-service")
    {
        return battery_service::dispatch();
    }
    if !desktop::single() {
        return;
    }

    let key = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let hot = key.clone();
    let mut builder = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event();
    builder.with_msg_hook(move |p| unsafe {
        let m = &*(p as *const MSG);
        if m.message == WM_KEYDOWN {
            let k = m.wParam.0;
            if k == 27
                || k == 13
                || k == 38
                || k == 40
                || k == 83 && GetKeyState(VK_CONTROL.0 as i32) < 0
            {
                hot.set(k);
                return true;
            }
            if k == 65 && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
                let _ = SendMessageW(m.hwnd, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
                return true;
            }
        }
        false
    });
    let events = builder.build();
    let proxy = events.create_proxy();
    let p = config::load();
    let w = if grid::has(&p, "Weather") {
        Weather::load(&p)
    } else {
        Weather::default()
    };
    let mut app = App::new(proxy.clone(), p, w, weather::HiddenAlerts::load());
    app.panel(DESK, &events);
    app.update();
    if std::env::args().any(|s| s == "--components") {
        let id = ui::s(&grid::ids(&app.p)[0]).to_owned();
        app.component_settings(&id, &events);
    } else if std::env::args().any(|s| s == "--settings") {
        app.panel(SETTINGS, &events)
    }

    app.refresh(false);
    let animation_start = Instant::now();
    let mut stats = stats::Monitor::default();
    let mut maintenance = animation_start;
    let mut next_frame = animation_start;
    let mut minute = now() / 60;
    let mut sync_due = animation_start;
    let mut clock_tick = 0;
    // Windows can briefly report no session between tracks.
    let mut gap_check: Option<Instant> = None;
    let mut gap_start: Option<Instant> = None;
    events.run(move |event, target, control| {
        if matches!(*control, ControlFlow::Exit) {
            return;
        }
        let k = key.replace(0);
        if k != 0 {
            let _ = app.proxy.send_event(Msg::Key(k));
        }
        match event {
            Event::MainEventsCleared => {
                let time = Instant::now();
                if time >= maintenance {
                    maintenance = time + Duration::from_secs(1);

                    app.tools[detail("clipboard")].refresh_history(&app.proxy);
                    let light = detail("brightness");
                    if grid::has(&app.p, "brightness")
                        && (app.visible || app.views[light].is_some())
                        && app.views[light]
                            .as_ref()
                            .is_none_or(|v| v.pressed.is_empty())
                    {
                        app.tools[light].poll_light(time, &app.proxy);
                    }
                    if app.tools[detail("timer")].tick(time) {
                        app.state["samples"] = app.component_samples();
                        if app.visible {
                            app.render(DESK)
                        }
                        app.render(detail("timer"))
                    }
                    let topology = desktop::screens();
                    let changed = app.screens != topology;
                    if changed {
                        app.tools[light].invalidate_screens();
                        app.screens = topology;
                        if let Some(board) = app.views[BOARD].as_ref() {
                            let a = desktop::screen(&app.screens, &app.p).work;
                            board
                                .window
                                .set_outer_position(PhysicalPosition::new(a.left, a.top));
                            board.window.set_inner_size(tao::dpi::PhysicalSize::new(
                                (a.right - a.left) as u32,
                                (a.bottom - a.top) as u32,
                            ));
                        }
                        if let Some(v) = app.views[SETTINGS].as_mut() {
                            v.form.screens = app.screens.clone()
                        }
                        if let Some(v) = app.views[ALERT].as_mut() {
                            v.shown = false
                        }
                        app.due.remove("tone");
                    }
                    if paint::devices_changed() {
                        app.due.remove("audio");
                        app.due.remove("pad");
                    }
                    if let Some(v) = app.views[SETTINGS].as_mut()
                        && v.form.tab == 3
                        && !v.window.is_minimized()
                    {
                        v.form.stats = stats.sample(app.frames);
                        app.render(SETTINGS);
                    } else {
                        stats = Default::default();
                    }
                    app.battery = desktop::on_battery();
                    app.place();
                    let exposed = desktop::sync(app.desk());
                    if app.visible != exposed {
                        app.visible = exposed;
                        if exposed {
                            app.due.remove("media");
                        }
                        app.hidden_since = if exposed { None } else { Some(time) };
                        app.due.remove("audio");
                        app.due.remove("pad");
                        app.update();
                        if exposed {
                            app.render(DESK)
                        }
                    }
                    if app
                        .hidden_since
                        .is_some_and(|t| time.duration_since(t) >= Duration::from_secs(5))
                    {
                        app.views[0].as_mut().unwrap().c.trim(true);
                        app.hidden_since = None;
                    }
                    if let Some(v) = app.views[SETTINGS].as_mut()
                        && v.window.is_minimized()
                    {
                        v.c.trim(true)
                    }
                    app.refresh(false);
                    if app.visible
                        && app.lyric_retry.is_some_and(|t| time >= t)
                        && app.media["playing"] == true
                    {
                        app.update();
                    }
                    if app.visible
                        && grid::has(&app.p, "Media")
                        && app.media["playing"] == true
                        && app.media["timeline"].is_object()
                        && (app.p["Motion"] != true || !grid::has(&app.p, "Weather"))
                    {
                        app.render(DESK);
                    }
                    if minute != now() / 60 || changed || !app.views[0].as_ref().unwrap().shown {
                        minute = now() / 60;
                        if changed && let Some(v) = app.views[CAL].as_mut() {
                            v.shown = false;
                        }
                        app.update();
                        if app.visible {
                            app.render(DESK)
                        }
                    }
                }
                if app.drag.is_some() && !desktop::held() {
                    app.move_desktop(true)
                }
                let motion = app.p["Motion"] == true;
                let animated = motion && app.components_animated();
                let mut wake = maintenance;
                if app.audio_pages.multiple() {
                    let active = app.visible
                        && app.views[DESK].as_ref().is_some_and(|v| {
                            v.c.hits.iter().any(|h| h.cmd == "expand:Audio")
                                && !v.c.hovered().is_some_and(|h| h.cmd == "expand:Audio")
                        });
                    if let Some(page) = app.audio_pages.advance(time, active) {
                        app.state["audioPage"] = json!(page);
                        app.render(DESK);
                    }
                }
                if app.visible && grid::has(&app.p, "Clock") {
                    if time >= sync_due {
                        components::clock::sync();
                        sync_due = time + Duration::from_secs(1800);
                    }
                    let ms = components::clock::millis();
                    let period = if app.p["ClockSeconds"] == true {
                        1000
                    } else {
                        60000
                    };
                    let tick = ms / period;
                    if tick != clock_tick {
                        clock_tick = tick;
                        app.render(DESK);
                    }
                    wake = wake
                        .min(Instant::now() + Duration::from_millis((period - ms % period) as u64));
                }
                if let Some(check) = gap_check {
                    if time >= check {
                        gap_check = None;
                        app.due.remove("media");
                        app.refresh(false);
                    } else {
                        wake = wake.min(check);
                    }
                }
                let mut interval = Duration::from_secs(1);
                let mut dirty = [false; PANEL_COUNT];
                for (i, view) in app.views.iter().enumerate() {
                    let Some(v) = view else { continue };
                    if (i == DESK && !app.visible) || v.window.is_minimized() {
                        continue;
                    }
                    let transition = v.entering || v.form.animating() || v.c.transitioning;
                    let looping =
                        animated && (i == DESK || i == SETTINGS && matches!(v.form.tab, 0 | 4));
                    if transition || looping {
                        let period = if (matches!(i, CAL | BOARD) || v.c.page_slide.is_some())
                            && transition
                        {
                            if app.p["Eco"] == true { 33 } else { 16 }
                        } else if app.p["Eco"] == true {
                            200
                        } else if transition {
                            16
                        } else if app.battery || i == SETTINGS {
                            100
                        } else {
                            50
                        };
                        interval = interval.min(Duration::from_millis(period));
                        dirty[i] = true;
                    }
                }
                if dirty.iter().any(|b| *b) {
                    if next_frame > time + interval {
                        next_frame = time + interval
                    }
                    if time >= next_frame {
                        let next = (animation_start.elapsed().as_millis()
                            * FPS as u128
                            * app.p["Speed"].as_u64().unwrap_or(100) as u128
                            / 100000
                            % FRAMES as u128) as usize;
                        let prev = app.frame;
                        app.frame = next;
                        for (i, draw) in dirty.iter().enumerate() {
                            if !draw {
                                continue;
                            }
                            let v = app.views[i].as_ref().unwrap();
                            if v.entering
                                || v.form.animating()
                                || v.c.transitioning
                                || if i == SETTINGS {
                                    prev / 2 != next / 2
                                } else {
                                    prev != next
                                }
                            {
                                app.render(i)
                            }
                        }
                        next_frame = time + interval;
                    }
                    wake = wake.min(next_frame)
                } else {
                    next_frame = time
                }
                *control = ControlFlow::WaitUntil(wake);
            }
            Event::UserEvent(msg) => {
                match msg {
                    Msg::AudioPanel(i, serial, v) => {
                        if !app.tools[i].audio_reply(serial, v) {
                            return;
                        }
                        app.sync_sound(i);
                        app.render(i);
                        return;
                    }
                    Msg::Tool(clip, serial, v, images) => {
                        app.tools[detail(if clip { "clipboard" } else { "brightness" })]
                            .receive(clip, serial, v, images);
                    }
                    Msg::Samples(g, data) => {
                        if g != app.samples.generation {
                            return;
                        }
                        let focus_changed = app.samples.values["focus"] != data["focus"];
                        app.samples.values = data;
                        app.state["samples"] = app.component_samples();
                        if focus_changed && app.views[detail("focus")].is_some() {
                            app.render(detail("focus"));
                        }
                        if app.visible {
                            app.render(DESK)
                        }
                        if app.views[SETTINGS]
                            .as_ref()
                            .is_some_and(|v| v.form.tab == 0)
                        {
                            app.render(SETTINGS)
                        }
                        return;
                    }
                    Msg::Key(k) => {
                        if k == 13
                            && app.views[detail("timer")]
                                .as_ref()
                                .is_some_and(|v| v.window.is_focused())
                        {
                            app.tools[detail("timer")].toggle_timer();
                            app.update();
                            return;
                        }
                        if k == 27
                            && let Some(index) = (DETAIL..PANEL_COUNT).find(|&idx| {
                                app.views[idx]
                                    .as_ref()
                                    .is_some_and(|v| v.window.is_focused())
                            })
                        {
                            app.close(index);
                            return;
                        }
                        if app.views[BOARD].is_some() {
                            if matches!(k, 27 | 13) {
                                app.finish_board(k == 13);
                                app.update();
                            }
                            return;
                        }
                        if let Some(menu) = app.views[MENU].as_mut() {
                            match k {
                                27 => app.close(MENU),
                                38 | 40 => {
                                    let bottom = match menu.c.hovered() {
                                        Some(h) => h.cmd == "settings",
                                        None => k == 38,
                                    };
                                    menu.c.mouse = (50., if bottom { 68. } else { 26. });
                                    app.render(MENU);
                                }
                                13 => {
                                    if let Some(hit) = menu.c.hovered().cloned() {
                                        if app.action(MENU, &hit.cmd, target) {
                                            *control = ControlFlow::Exit;
                                        } else {
                                            app.update();
                                        }
                                    }
                                }
                                _ => (),
                            }
                            return;
                        }
                        let i = if app.views[CAL].as_ref().is_some_and(|v| {
                            v.window.is_focused()
                                || v.form.edit.as_ref().is_some_and(|e| e.focused())
                        }) {
                            CAL
                        } else if app.views[ALERT]
                            .as_ref()
                            .is_some_and(|v| v.window.is_focused())
                        {
                            ALERT
                        } else {
                            SETTINGS
                        };
                        if let Some(v) = app.views[i].as_mut() {
                            let f = &mut v.form;
                            if i == CAL && f.calendar.in_history() {
                                match k {
                                    27 => f.calendar.action("history_back"),
                                    38 => f.calendar.action("back"),
                                    40 => f.calendar.action("forward"),
                                    _ => return,
                                }
                                app.render(CAL);
                                return;
                            }
                            if i == CAL
                                && f.calendar.event_name.is_some()
                                && matches!(k, 27 | 13 | 83)
                            {
                                if k == 27 {
                                    f.edit.take();
                                    f.calendar.action("event_cancel");
                                    app.render(CAL);
                                } else {
                                    app.save_calendar_event(false);
                                }
                                return;
                            }
                            if i == CAL && k == 13 && f.calendar.picking {
                                app.action(CAL, "use_countdown", target);
                                return;
                            }
                            if i == CAL && k != 27 {
                                if f.edit.is_some() {
                                    if matches!(k, 13 | 83) {
                                        f.commit();
                                        v.window.set_focus();
                                        app.update();
                                        app.render(CAL);
                                    }
                                } else if matches!(k, 38 | 40) {
                                    f.calendar.action(if k == 38 { "back" } else { "forward" });
                                    app.render(CAL);
                                }
                                return;
                            }
                            if k == 38 || k == 40 {
                                if let Some(field) = f.edit.as_ref().and_then(|e| e.numeric()) {
                                    let field = field.to_owned();
                                    f.commit();
                                    let cmd =
                                        format!("{}:{field}", if k == 38 { "inc" } else { "dec" });
                                    app.action(i, &cmd, target);
                                    app.update();
                                } else {
                                    f.wheel(if k == 38 { -36. } else { 36. });
                                    app.render(i)
                                }
                                return;
                            }
                            if i == SETTINGS && f.popup.starts_with("guide:") && k != 27 {
                                if k == 13 {
                                    f.popup.clear();
                                    app.render(i);
                                }
                                return;
                            }
                            let cmd = if k == 27 {
                                if f.edit.take().is_some() || !f.popup.is_empty() {
                                    f.popup.clear();
                                    ""
                                } else {
                                    "close"
                                }
                            } else if i == SETTINGS {
                                let field = f.commit();
                                if k == 83 {
                                    "save"
                                } else if field.as_deref() == Some("query") {
                                    "search"
                                } else {
                                    "preview"
                                }
                            } else {
                                ""
                            };
                            app.action(i, cmd, target);
                        }
                    }
                    Msg::CoverReady(g, track, cover) => {
                        if g != app.generation
                            || !grid::has(&app.p, "Media")
                            || !media::same_track(&track, &app.media)
                        {
                            return;
                        }
                        app.cover = Some(cover);
                        if app.visible {
                            app.render(DESK)
                        }
                        app.render(SETTINGS);
                        return;
                    }
                    Msg::Lyrics(id, lines, source) => {
                        app.accept_lyrics(id, lines, source);
                        return;
                    }
                    Msg::MediaChanged => {
                        if grid::has(&app.p, "Media") {
                            app.due.remove("media");
                            app.refresh(false);
                        }
                        return;
                    }
                    Msg::Music(g, value, cover) => {
                        if g != app.generation {
                            return;
                        }
                        app.busy.remove("media");
                        if !grid::has(&app.p, "Media") {
                            return;
                        }
                        if !app.due.contains_key("media") {
                            app.refresh(false);
                        }
                        if value.is_null() && !app.media.is_null() {
                            let time = Instant::now();
                            let deadline =
                                *gap_start.get_or_insert(time) + Duration::from_millis(260);
                            if time < deadline {
                                gap_check = Some(deadline.min(time + Duration::from_millis(85)));
                                return;
                            }
                        }
                        gap_check = None;
                        gap_start = None;
                        let changed = app.cover != cover;
                        if !changed && value == app.media {
                            return;
                        }
                        if ["title", "artist", "source", "album"]
                            .iter()
                            .any(|&k| value[k] != app.media[k])
                            && let Some(view) = app.views[DESK].as_mut()
                            && view.pressed == "component:Media:seek"
                        {
                            view.pressed.clear();
                            view.c.scrub = None;
                        }
                        if value["playing"] == true
                            && app.media["playing"] != true
                            && app.lyrics.is_empty()
                            && app.lyric_misses > 0
                        {
                            app.lyric_track = V::Null;
                        }
                        app.media = value;
                        app.cover = cover;
                        if changed {
                            app.state["media"] = V::Null;
                        }
                    }
                    Msg::Data(k, g, r) => {
                        let same = match (k, &r) {
                            ("audio", Ok(v)) => v == &app.audio,
                            ("pad", Ok(v)) => v == &app.pad,
                            _ => false,
                        };
                        app.result(k, g, r);
                        if same {
                            return;
                        }
                    }
                    Msg::Reply(id, v) => {
                        if id == app.edit
                            && app.views[SETTINGS]
                                .as_mut()
                                .is_some_and(|panel| panel.form.reply(v))
                        {
                            app.action(SETTINGS, "preview", target);
                        }
                    }
                }
                app.update()
            }
            Event::WindowEvent {
                event, window_id, ..
            } => {
                if let Some(i) = app
                    .views
                    .iter()
                    .position(|v| v.as_ref().is_some_and(|p| p.window.id() == window_id))
                    && app.input(i, event, target)
                {
                    *control = ControlFlow::Exit
                }
            }
            _ => (),
        }
    })
}

#[cfg(test)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn timer_window_smoke() {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_TOPMOST};
    let events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(["timer", "Pad"]);
    let mut app = App::new(
        events.create_proxy(),
        p,
        Weather::default(),
        Default::default(),
    );
    app.state = json!({"o":app.p});
    app.panel(DESK, &events);
    app.action(DESK, "expand:timer", &events);
    app.render(detail("timer"));
    let panel = app.views[detail("timer")].as_mut().unwrap();
    assert!(panel.shown);
    for (x, cmd) in [
        (90., "drag"),
        (270., "pin"),
        (305., "options"),
        (345., "close"),
    ] {
        panel.c.mouse = (x, 24.);
        assert_eq!(panel.c.hovered().unwrap().cmd, cmd);
    }
    let h = hwnd(&panel.window);
    let top = || unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0 };
    assert!(!top());
    app.action(detail("timer"), "pin", &events);
    assert!(top());
    app.action(detail("timer"), "toggle", &events);
    app.input(detail("timer"), WindowEvent::Focused(false), &events);
    app.action(DESK, "expand:Pad", &events);
    app.render(detail("Pad"));
    assert!(app.views[detail("Pad")].is_some() && top());
    let panel = app.views[detail("timer")].as_ref().unwrap();
    let a = desktop::screen(&app.screens, &app.p).work;
    panel
        .window
        .set_outer_position(PhysicalPosition::new(a.left + 40, a.top + 40));
    let before = desktop::rect(&panel.window);
    app.action(detail("timer"), "options", &events);
    app.render(detail("timer"));
    let after = desktop::rect(&app.views[detail("timer")].as_ref().unwrap().window);
    assert_eq!((before.left, before.top), (after.left, after.top));
    assert!(app.tools[detail("timer")].tick(Instant::now() + Duration::from_secs(1)));
    app.action(detail("timer"), "pin", &events);
    assert!(!top());
    app.input(detail("timer"), WindowEvent::Focused(false), &events);

    assert!(app.views[detail("timer")].is_some());
    for id in ["clipboard", "brightness"] {
        let i = detail(id);
        app.tools[i].active = id.into();
        app.panel(i, &events);
        app.render(i);
        let v = app.views[i].as_ref().unwrap();
        assert_eq!(
            v.c.hits.iter().filter(|h| h.cmd == "pin").count(),
            usize::from(id == "clipboard")
        );
        assert!(!v.c.hits.iter().any(|h| h.cmd == "refresh"));
        app.input(i, WindowEvent::Focused(false), &events);
    }
    assert_eq!(app.views[DETAIL..].iter().flatten().count(), 4);
    app.close(detail("brightness"));
    assert_eq!(app.views[DETAIL..].iter().flatten().count(), 3);
}

#[test]
#[ignore = "uses a user-selected local file and desktop"]
fn local_lyric_render() {
    use tao::platform::run_return::EventLoopExtRunReturn;
    let mut events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    let title = std::env::var("DG_TEST_TITLE").unwrap();
    let artist = std::env::var("DG_TEST_ARTIST").unwrap();
    let dir = std::env::var("DESKGLIMPSE_TEST_MUSIC").unwrap();
    let seconds: f64 = std::env::var("DG_TEST_SECONDS").unwrap().parse().unwrap();
    p["Grid"]["sets"][0] = json!(["Media"]);
    p["Lyrics"] = json!(true);
    p["TwoLines"] = json!(true);
    p["Motion"] = json!(false);
    p["Scale"] = json!(105);
    p["MusicDir"] = json!(dir);
    let mut app = App::new(
        events.create_proxy(),
        p,
        Weather::default(),
        Default::default(),
    );
    app.panel(DESK, &events);
    // Render into the test window without displaying playback metadata.
    app.views[DESK].as_mut().unwrap().shown = true;
    let song = json!({"title":title,"artist":artist,"playing":false,"source":"Salt Player for Windows.exe","timeline":{"position":100000000,"updated":0,"duration":(seconds*1e7) as i64}});
    app.media = song.clone();
    app.update();
    let deadline = Instant::now() + Duration::from_secs(5);
    events.run_return(|event, _, control| {
        if let Event::UserEvent(Msg::Lyrics(id, lines, source)) = event {
            app.accept_lyrics(id, lines, source);
        }
        *control = if !app.lyrics.is_empty() || Instant::now() >= deadline {
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(deadline)
        };
    });
    assert!(!app.lyrics.is_empty(), "async lookup failed");
    println!("source={}, rows={}", app.lyric_source, app.lyrics.len());
    assert!(app.views[DESK].as_ref().unwrap().c.lyric_pixels() > 15);
    let mut positions = vec![10000, 60000, 137000, 170000, 225000];
    if let Ok(value) = std::env::var("DG_TEST_POSITION") {
        positions = vec![value.parse::<i64>().unwrap()];
    }
    if std::env::var_os("DG_TEST_BILINGUAL").is_some() {
        let rows = &app.lyrics;
        let pairs = rows.iter().filter(|row| row.translation.is_some()).count();
        println!("paired={pairs}");
        for ms in [59497, 60000, 61163, 61164] {
            let row = &rows[lyrics::current(rows, ms).unwrap()];
            assert_eq!(row.start, if ms < 61164 { 59497 } else { 61164 });
            assert!(!row.cues.is_empty() && row.text.chars().any(|c| c.is_ascii_alphabetic()));
            assert!(
                row.translation
                    .as_ref()
                    .unwrap()
                    .text
                    .chars()
                    .any(|c| ('一'..='龥').contains(&c))
            );
        }
        positions = vec![59497, 60000, 61163, 61164, 137000, 225000];
    }
    for ms in positions {
        let stale = app.lyric_serial;
        app.media = json!({"source":"com.bilibili.bilibiliPC","title":"test","artist":"","playing":true,"timeline":null});
        app.update();
        assert!(app.lyrics.is_empty());
        app.media = song.clone();
        app.media["timeline"]["position"] = json!(ms as i64 * 10000);
        app.update();
        app.accept_lyrics(stale, Default::default(), "");
        assert!(!app.lyrics.is_empty());
        let panel = app.views[DESK].as_ref().unwrap();
        let count = panel.c.lyric_pixels();
        app.lyrics = lyrics::parse("[00:00]");
        app.render(DESK);
        let blank = app.views[DESK].as_ref().unwrap().c.lyric_pixels();
        assert!(count > blank + 15, "same as blank at {ms}");
        assert!(count > 15, "no visible lyrics at {ms}: {count}");
        println!("ms={ms}, pixels={count}");
    }
}

#[test]
#[ignore = "requires Windows Direct2D"]
fn component_inspector_render() {
    let events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(components::CATALOG.iter().map(|c| c.id).collect::<Vec<_>>());
    p["Font"] = json!("Microsoft YaHei");
    let mut focus = Panel::new(detail("focus"), &events, &p);
    focus.window.set_inner_size(LogicalSize::new(374., 330.));
    let mut tools = components::tools::Tools::default();
    tools.open("focus", &events.create_proxy());
    let data = json!({"o":p,"samples":{"focus":sources::preview_focus("25/5")}});
    focus.c.begin(&focus.window).unwrap();
    tools.panel(&mut focus.c, &data, false);
    assert_eq!(focus.c.font, "Microsoft YaHei");
    focus.c.end(&focus.window).unwrap();
    for cmd in [
        "focus:focus",
        "focus:quick:15",
        "focus:reset",
        "focus:quick:25",
        "pin",
    ] {
        assert!(focus.c.hits.iter().any(|h| h.cmd == cmd));
    }
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("FocusPanel.png"));
    }
    for (id, height, hit) in [
        ("timer", 330., "quick:5"),
        ("Clock", 276., "launch:timer"),
        ("volume", 266., "level:0"),
        ("Audio", 332., "bluetooth"),
    ] {
        let mut panel = Panel::new(detail(id), &events, &p);
        panel.window.set_inner_size(LogicalSize::new(374., height));
        let mut t = components::tools::Tools::default();
        t.active = id.into();
        t.audio_reply(0, json!([{"level":40},{"level":61}]));
        let d =
            json!({"o":p,"audio":{"name":"vivo TWS 4","pct":40,"online":true,"status":"已连接"}});
        panel.c.begin(&panel.window).unwrap();
        let (_, h) = t.panel(&mut panel.c, &d, false);
        assert_eq!(panel.c.font, "Microsoft YaHei");
        if id == "Clock" {
            for cmd in [
                "launch:focus",
                "Clock12",
                "ClockSeconds",
                "ClockNumeric",
                "system_time",
            ] {
                assert!(panel.c.hits.iter().any(|a| a.cmd == cmd));
            }
        }
        if t.audio() {
            for cmd in ["in:mic", "out:mute", "level:0", "level:1", "sound"] {
                assert!(panel.c.hits.iter().any(|hit| hit.cmd == cmd));
            }
        }
        assert_eq!(h, height);
        panel.c.end(&panel.window).unwrap();
        assert!(panel.c.hits.iter().any(|a| a.cmd == hit), "{id}");
        assert_eq!(
            panel
                .c
                .hits
                .iter()
                .filter(|h| h.cmd.starts_with("level:"))
                .count(),
            2 * usize::from(t.audio())
        );
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("Panel-{id}.png")));
        }
    }
    focus.c.begin(&focus.window).unwrap();
    let clock = components::get("Clock").unwrap();
    (clock.render)(
        &mut focus.c,
        components::View {
            data: &data,
            id: "Clock",
            w: 144.,
            h: 60.,
            frame: 0,
            preview: false,
            fg: paint::WHITE,
            accent: paint::ACC,
        },
    );
    for (y, cmd) in [(19., "expand:Clock"), (50., "calendar")] {
        focus.c.mouse = (72., y);
        assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
    }
    focus.c.end(&focus.window).unwrap();
    let mut single = p.clone();
    single["Grid"]["sets"][0] = json!(["Clock", "Audio", "Weather", "Pad"]);
    single["Grid"]["single"][0] = json!(true);
    single["ClockSeconds"] = json!(true);
    single["Motion"] = json!(false);
    let snap = json!({"o":single,"audio":{"name":"vivo TWS 4","pct":60,"online":true,"status":"已连接"},"weather":{"degrees":6,"condition":{"code":"100","text":"晴"},"range":[0,8]},"pad":{"pct":92,"online":true,"status":"已连接","mode":"XInput"}});
    focus.window.set_inner_size(LogicalSize::new(344., 380.));
    focus.c.begin(&focus.window).unwrap();
    focus.c.mouse = (-1., -1.);
    grid::draw(Some(&mut focus.c), &snap, 0, false);
    for cmd in ["expand:Audio", "expand:Weather", "expand:Pad"] {
        let hit = focus.c.hits.iter().find(|h| h.cmd == cmd).unwrap();
        assert!((hit.b[2] - 344.).abs() < 0.1);
    }
    for (x, y, cmd) in [
        (172., 21., "expand:Clock"),
        (102., 60., "calendar"),
        (172., 60., "calendar"),
        (242., 60., "calendar"),
    ] {
        focus.c.mouse = (x, y);
        assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
    }
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("Single.png"));
    }
    let mut column = snap.clone();
    column["o"]["Grid"]["sets"][0] = json!(["Clock", "Weather", "net", "days"]);
    column["o"]["Grid"]["style"][0]["days"] = json!({"bgOpacity":5});
    column["samples"] = json!({"net":{"text":"↓ 12 KB/s   ↑ 0 KB/s","bars":[0.1,0.2,0.12,0.4,0.2,0.1]},"days":{"title":"初期答辩","text":"还有 1 天","sub":"2027-01-03"}});
    focus.c.begin(&focus.window).unwrap();
    focus.c.mouse = (-1., -1.);
    grid::draw(Some(&mut focus.c), &column, 0, false);
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("Column.png"));
    }
    let mut clock_only = snap.clone();
    clock_only["o"]["Grid"]["sets"][0] = json!(["Clock"]);
    for (twelve, seconds) in [(false, true), (true, true), (true, false), (false, false)] {
        clock_only["o"]["Clock12"] = json!(twelve);
        clock_only["o"]["ClockSeconds"] = json!(seconds);
        clock_only["o"]["ClockNumeric"] = json!(twelve);
        let (width, height) = grid::draw(None, &clock_only, 0, false);
        focus
            .window
            .set_inner_size(LogicalSize::new(width as f64, height.ceil() as f64));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &clock_only, 0, false);
        focus.c.end(&focus.window).unwrap();
        let hit = focus.c.hits.iter().find(|h| h.cmd == "calendar").unwrap();
        let time = focus
            .c
            .hits
            .iter()
            .find(|h| h.cmd == "expand:Clock")
            .unwrap();
        assert_eq!(hit.b[2], width);
        assert_eq!(time.b[2], width);
        assert!((time.b[1] + time.b[3] - hit.b[1]).abs() < 0.01);
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            focus.c.export_test_frame(
                &std::path::Path::new(&dir).join(format!("Clock-{twelve}-{seconds}.png")),
            );
        }
    }
    let mut metrics = snap.clone();
    metrics["samples"] = json!({
        "hotspot":{"on":false,"text":"已关闭"},
        "perf":{"text":"CPU 18%   GPU 43%","sub":"内存  81%  ·  3.0 GB 可用","progress":0.81},
        "sit":{"text":"已使用 1 分钟","sub":"点击重置 · 空闲 3 分钟重置","progress":0.1},
        "timer":{"text":"00:05:00","sub":"倒计时"},
        "year":{"text":"今年 0.4%","sub":"今日 49%   本月 4%","progress":0.004},
        "uptime":{"text":"0 小时 37 分"},"temp":{"text":"GPU 86°C"},
        "volume":{"text":"44%","progress":0.44,"input":{"text":"60%","progress":0.6}},
        "disk":{"title":"E 盘 · 可用空间","text":"558.0 / 954 GB","sub":"已用 41%","progress":0.41},
        "focus":sources::preview_focus("25/5"),
        "ping":{"text":"694.34 ms","sub":"ChatGPT · HTTPS"},
        "work":{"text":"06:08:32","sub":"09:00–18:00","progress":0.26},
        "brightness":{"levels":[70,29],"text":"70% · 29%","sub":"2 块可控屏幕"},
        "codex":{"plan":"PLUS","time":"11:32","hour":{"left":56,"reset":chrono::Local::now().timestamp()+3600},"week":{"left":84,"reset":chrono::Local::now().timestamp()+86400}},
        "power":{"text":"99% · 已接电源","sub":"电池供电时始终节能","progress":0.99,"limit":100}
    });
    for (name, ids, actions) in [
        (
            "System",
            json!([
                "hotspot",
                "perf",
                "sit",
                "timer",
                "clipboard",
                "year",
                "uptime",
                "temp"
            ]),
            vec![
                "timer_toggle",
                "expand:clipboard",
                "clipboard_history",
                "component:sit:sit",
                "component:hotspot:hotspot_on",
            ],
        ),
        (
            "Controls",
            json!([
                "capture",
                "volume",
                "disk",
                "focus",
                "ping",
                "work",
                "codex",
                "brightness",
                "power"
            ]),
            vec![
                "snip",
                "record",
                "component:volume:mic",
                "component:volume:mute",
                "component:focus:focus",
                "expand:brightness",
                "level:0",
                "level:1",
                "component:power:limit:100",
            ],
        ),
    ] {
        metrics["o"]["Grid"]["sets"][0] = ids;
        let (width, height) = grid::draw(None, &metrics, 0, false);
        focus
            .window
            .set_inner_size(LogicalSize::new(width as f64, height.ceil() as f64));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &metrics, 0, false);
        for cmd in actions {
            let b = focus
                .c
                .hits
                .iter()
                .find(|hit| hit.cmd == cmd)
                .unwrap_or_else(|| panic!("{cmd}"))
                .b;
            focus.c.mouse = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
            assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
            if cmd == "component:sit:sit" {
                focus.c.desktop_button_feedback("");
                focus.c.desktop_button_feedback(cmd);
            }
        }
        focus.c.end(&focus.window).unwrap();
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            focus
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("{name}.png")));
        }
    }
    let mut flip = metrics.clone();
    flip["o"]["Grid"]["sets"][0] = json!(["timer", "clipboard", "perf"]);
    flip["o"]["Grid"]["breaks"] = json!([2]);
    flip["page"] = json!(1);
    for style in 0..4 {
        flip["o"]["PageEffect"] = json!(style);
        focus.c.motion = true;
        focus.c.page_slide =
            grid::PageSlide::start(None, 0, 1, 0.5, Instant::now() - Duration::from_millis(70));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &flip, 0, false);
        assert!(focus.c.transitioning);
        assert!(focus.c.hits.iter().any(|h| h.cmd == "disabled"));
        assert!(
            !focus
                .c
                .hits
                .iter()
                .any(|h| h.cmd == "timer_toggle" || h.cmd == "expand:perf")
        );
        focus.c.end(&focus.window).unwrap();
        focus.c.motion = false;
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &flip, 0, false);
        assert!(focus.c.page_slide.is_none());
        assert!(focus.c.hits.iter().any(|h| h.cmd == "expand:perf"));
        focus.c.end(&focus.window).unwrap();
    }
    let mut board = Panel::new(BOARD, &events, &p);
    board.window.set_inner_size(LogicalSize::new(960., 660.));
    let mut draft = p.clone();
    draft["Grid"]["sets"][0] = json!(["Clock", "days", "timer"]);
    draft["Grid"]["args"]["days"] = json!("测试 2030-01-01");
    let snapshot = json!({"o":draft,"organize":true});
    board.c.begin(&board.window).unwrap();
    grid::overview(&mut board.c, &snapshot, &mut board.board);
    board.c.end(&board.window).unwrap();
    let tile = board
        .c
        .hits
        .iter()
        .find(|h| h.cmd == "arrange:days")
        .unwrap()
        .b;
    board.board.start(&draft, "days", tile, (tile[0], tile[1]));
    board.c.mouse = (80., 35.);
    board.board.drop_at(&mut draft, &board.c);
    assert!(!grid::has(&draft, "days"));
    assert_eq!(grid::arg(&draft, "days"), "测试 2030-01-01");
    assert_eq!(grid::ids(&draft), &[json!("Clock"), json!("timer")]);
    let mut cal = Panel::new(CAL, &events, &p);
    cal.window.set_inner_size(LogicalSize::new(476., 566.));
    let example = format!("agenda_note:{}:1", chrono::Local::now().date_naive());
    for name in ["Calendar", "Agenda", "PlanDetail", "Pending"] {
        if name == "Agenda" {
            cal.form.calendar.test_history();
        }
        if name == "Pending" {
            cal.form.calendar.action("history_back");
            cal.form.calendar.action("agenda_filter:1");
        }
        if name == "PlanDetail" {
            cal.form.calendar.action(&example);
        }
        cal.c.begin(&cal.window).unwrap();
        calendar::draw(&mut cal.c, &mut cal.form.calendar, false, 1., &p, false);
        cal.c.end(&cal.window).unwrap();
        let cmd = match name {
            "Calendar" => "memo_history",
            "Agenda" | "Pending" => &example,
            _ => "agenda_edit",
        };
        assert!(cal.c.hits.iter().any(|h| h.cmd == cmd));
        if name == "Calendar" {
            for (point, action) in [
                ((80., 24.), "picker"),
                ((220., 25.), "memo_history"),
                ((80., 62.), "drag"),
                ((238., 5.), "drag"),
            ] {
                cal.c.mouse = point;
                assert_eq!(cal.c.hovered().unwrap().cmd, action);
            }
        }
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            cal.c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("{name}.png")));
        }
    }
    let mut menu = Panel::new(MENU, &events, &p);
    menu.c.begin(&menu.window).unwrap();
    ui::menu(&mut menu.c);
    menu.c.end(&menu.window).unwrap();
    assert_eq!(
        menu.c
            .hits
            .iter()
            .map(|h| h.cmd.as_str())
            .collect::<Vec<_>>(),
        ["settings", "exit"]
    );
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        menu.c
            .export_test_frame(&std::path::Path::new(&dir).join("Menu.png"));
    }
    let mut panel = Panel::new(SETTINGS, &events, &p);
    let d = json!({"o":p,"samples":{"work":sources::schedule("09:00-18:00",chrono::Local::now().time())},"memos":[{"label":"今天","text":"提交报告"},{"label":"1/3","text":"初期答辩"}]});
    for (width, height) in [(440., 348.), (792., 646.)] {
        panel.window.set_inner_size(LogicalSize::new(width, height));
        panel.form.action("tab:3");
        for n in 0..grid::PAGE_EFFECTS.len() {
            panel.form.action(&format!("page_effect:{n}"));
            assert_eq!(panel.form.draft["PageEffect"], n);
            panel.c.begin(&panel.window).unwrap();
            panel.form.draw(&mut panel.c, &d, 0);
            panel.c.end(&panel.window).unwrap();
            if width > 500. {
                assert!(
                    panel
                        .c
                        .hits
                        .iter()
                        .any(|hit| hit.cmd == format!("page_effect:{n}"))
                );
            }
        }
        panel.form.action("tab:5");
        panel.c.begin(&panel.window).unwrap();
        panel.form.draw(&mut panel.c, &d, 0);
        panel.c.end(&panel.window).unwrap();
        assert!(
            panel
                .c
                .hits
                .iter()
                .any(|hit| hit.cmd == "board:open" && hit.b[1] < 160.)
        );
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("Layout-{width}.png")));
        }
        panel.form.action("tab:4");
        for id in components::CATALOG.iter().map(|item| item.id) {
            panel.form.tile = id.into();
            panel.form.action(&format!("guide:{id}"));
            panel.c.begin(&panel.window).unwrap();
            panel.form.draw(&mut panel.c, &d, 0);
            panel.c.end(&panel.window).unwrap();
            assert!(panel.c.hits.iter().any(|hit| hit.cmd == "guide_close"));
            if id == "Weather" {
                for cmd in ["guide_project", "guide_host", "guide_weather"] {
                    let b = panel.c.hits.iter().find(|hit| hit.cmd == cmd).unwrap().b;
                    panel.c.mouse = (b[0] + b[2] / 2., b[1] + b[3] / 2.);
                    assert_eq!(panel.c.hovered().unwrap().cmd, cmd);
                }
                panel.c.mouse = (-1., -1.);
            }
            assert!(panel.c.hits.iter().all(|hit| hit.cmd.starts_with("guide_")));
            if matches!(id, "Weather" | "RecentMemos" | "days")
                && let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW")
            {
                panel.c.export_test_frame(
                    &std::path::Path::new(&dir).join(format!("Guide-{id}-{width}.png")),
                );
            }
            panel.form.action("guide_close");
        }
    }
    panel.form.action("guide:Weather");
    panel.form.action("guide_weather");
    assert_eq!(panel.form.tab, 2);
    assert!(panel.form.popup.is_empty());
    panel.window.set_inner_size(LogicalSize::new(964., 646.));
    for enabled in [false, true] {
        for key in ["Warnings", "Alerts", "Cooling"] {
            panel.form.draft[key] = json!(enabled);
        }
        panel.c.begin(&panel.window).unwrap();
        panel.form.draw(&mut panel.c, &d, 0);
        panel.c.end(&panel.window).unwrap();
        let has = |cmd: &str| panel.c.hits.iter().any(|h| h.cmd == cmd);
        for (key, _) in components::quick::switches("Weather") {
            assert!(!has(&format!("toggle:{key}")));
        }
        assert!(has("edit:WeatherMinutes"));
        for cmd in [
            "toggle:PriorityPulse",
            "edit:CoolingDegrees",
            "edit:Threshold",
        ] {
            assert_eq!(has(cmd), enabled, "{cmd}");
        }
        if enabled && let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join("WeatherDetail.png"));
        }
    }
    let mut d = d;
    d["samples"]["focus"] = sources::preview_focus("25/5");
    d["samples"]["days"] = json!({"title":"1/2  旅行","sub":"2030-06-01","text":"还有 20 天"});
    panel.form.draft["Grid"]["args"]["days"] = json!("旅行 2030-06-01");
    panel.form.draft["ExtraDays"] = json!(["生日 2030-08-08"]);
    d["samples"]["power"] =
        json!({"text":"67% · 电池供电","sub":"低于 20% 自动节能","limit":20,"progress":0.67});
    panel.form.tab = 4;
    for width in [792., 440.] {
        panel.window.set_inner_size(LogicalSize::new(width, 646.));
        for component in components::CATALOG {
            let id = component.id;
            panel.form.tile = id.into();
            for section in 0..3 {
                panel.form.section = section;
                panel.c.begin(&panel.window).unwrap();
                panel.form.draw(&mut panel.c, &d, 0);
                panel.c.end(&panel.window).unwrap();
                let hits = &panel.c.hits;
                assert!(
                    !hits
                        .iter()
                        .any(|h| h.cmd.starts_with("component:") || h.cmd.starts_with("expand:"))
                );
                if width == 440. {
                    let nav = hits.iter().find(|h| h.cmd == "tab:3").unwrap();
                    let solo = hits.iter().find(|h| h.cmd == "solo").unwrap();
                    assert!(nav.b[0] + nav.b[2] < solo.b[0]);
                }
                assert!(!hits.iter().any(|h| h.cmd == "board:open"));
                if form::guide::available(id) {
                    assert!(hits.iter().any(|h| h.cmd == format!("guide:{id}")));
                }
                assert!(hits.iter().any(|h| h.cmd == "section:0"), "{id}");
                assert!(hits.iter().any(|h| h.cmd == "section:1"), "{id}");
                if section == 1 {
                    assert!(
                        hits.iter().any(|h| h.cmd == format!("grid:reset:{id}")),
                        "{id}"
                    );
                }
                if section == 0 {
                    for (key, _) in components::quick::switches(id) {
                        assert!(
                            hits.iter().any(|h| h.cmd == format!("toggle:{key}")),
                            "{id} {key}"
                        );
                    }
                }
                if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW")
                    && matches!(
                        (id, section, width as i32),
                        ("RecentMemos", 0, 792)
                            | ("Clock", 1, 792)
                            | ("focus", 0, 792)
                            | ("power", 0, 792)
                            | ("days", 0, 792)
                            | ("work", 0, 440)
                            | ("Weather", 0, 792)
                    )
                {
                    panel
                        .c
                        .export_test_frame(&std::path::Path::new(&dir).join(format!("{id}.png")));
                }
            }
        }
    }
}
