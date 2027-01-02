//! Application state, Windows startup and event routing.
#![recursion_limit = "256"]
#![windows_subsystem = "windows"]
mod atlas;
mod brightness;
mod calendar;
mod capture;
mod clip_history;
mod commands;
mod components;
mod config;
mod desktop;
mod devices;
mod grid;
mod hotspot;
mod http;
mod input;
mod lyrics;
mod media;
mod panel;
mod preferences;
mod runtime;
mod scheduler;
mod sound;
mod sources;
mod stats;
#[cfg(test)]
mod ui_tests;
mod weather;
mod windows_ui;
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
    Picked(Option<String>),
    FileIcon(String, Option<clip_history::Thumbnail>),
    AudioPanel(usize, u64, V),
    Clipboard(u64, V, clip_history::Images),
    Brightness(u64, V),
    ClipDrag(u64, Option<clip_history::DragContent>),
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
struct Drag {
    grip: (i32, i32),
    start: (i32, i32),
    moved: bool,
}
struct App {
    shots: capture::Shots,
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
            shots: Default::default(),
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
        let mut data = json!({"editing":self.views[SETTINGS].is_some(),"samples":self.component_samples(),"memos":memos,"memoTotal":total,"memoOffset":self.memo_offset,"lyricSource":self.lyric_source,"lyricMiss":self.lyric_misses>0 && self.lyrics.is_empty(),"lyrics":!self.lyrics.is_empty(),"type":"state","o":opts,"weather":w,"audio":self.audio,"media":self.media,"dark":dark,"selected":self.selected,"active":self.visible||self.views[SETTINGS].is_some()});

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
            self.samples
                .codex_visible(self.visible && data["codexVisible"] == true);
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
}
fn main() {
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
    let mut app = App::new(proxy, p, w, weather::HiddenAlerts::load());
    app.panel(DESK, &events);
    app.update();
    if std::env::args().any(|s| s == "--components")
        && let Some(first) = grid::ids(&app.p).first()
    {
        let id = ui::s(first).to_owned();
        app.component_settings(&id, &events);
    } else if std::env::args().any(|s| s == "--settings") {
        app.panel(SETTINGS, &events)
    }

    app.refresh(false);
    let mut runtime = runtime::Runtime::new();
    events.run(move |event, target, control| {
        if matches!(*control, ControlFlow::Exit) {
            return;
        }
        let k = key.replace(0);
        if k != 0 {
            let _ = app.proxy.send_event(Msg::Key(k));
        }
        match event {
            Event::MainEventsCleared => *control = ControlFlow::WaitUntil(runtime.wake(&mut app)),
            Event::UserEvent(msg) => runtime.receive(&mut app, msg, target, control),
            Event::RedrawRequested(id) => {
                app.shots.dispatch(id, |shot| shot.draw().is_err());
            }
            Event::LoopDestroyed => capture::cleanup(),
            Event::WindowEvent {
                event, window_id, ..
            } => {
                if app.shots.contains(window_id) {
                    app.shots.dispatch(window_id, |shot| shot.input(event));
                    return;
                }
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
