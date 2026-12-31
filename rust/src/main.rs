#![windows_subsystem = "windows"]
mod atlas;
mod battery_cache;
mod battery_service;
mod config;
mod desktop;
mod devices;
mod media;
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
use weather::{KINDS, Weather, now};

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
    Key(usize),
    MediaChanged,
    CoverReady(u64, V, media::Cover),
    Music(u64, V, Option<media::Cover>),
    Data(&'static str, u64, Res<V>),
    Reply(u64, V),
}
type Proxy = EventLoopProxy<Msg>;
const DESK: usize = 0;
const SETTINGS: usize = 1;
const ALERT: usize = 2;

struct Panel {
    form: Form,
    window: Window,
    c: Canvas,
    pressed: String,
    click: Option<Instant>,
    shown: bool,
    opened: Instant,
    entering: bool,
}
impl Panel {
    fn new(i: usize, target: &EventLoopWindowTarget<Msg>, p: &V) -> Self {
        let settings = i == SETTINGS;
        let a = desktop::screen(&desktop::screens(), p).work;
        let mut b = WindowBuilder::new()
            .with_title(["DeskGlimpse", "DeskGlimpse 设置", "气象预警"][i])
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_focused(false)
            .with_visible(false)
            .with_resizable(settings)
            .with_skip_taskbar(!settings)
            .with_focusable(i != DESK)
            .with_inner_size(if settings {
                LogicalSize::new(792., 646.)
            } else {
                LogicalSize::new(414., 164.)
            });
        if settings {
            b = b.with_min_inner_size(LogicalSize::new(440., 348.))
        }
        let window = b.build(target).expect("Window");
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
        paint::layered(&window);
        if settings {
            paint::stable_settings(&window);
        }
        Self {
            window,
            c: Canvas::new().expect("Direct2D"),
            form: if settings {
                Form::new(p)
            } else {
                Form::default()
            },
            pressed: String::new(),
            click: None,
            shown: false,
            opened: Instant::now(),
            entering: true,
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
        parent: Option<&Window>,
        monitor: &desktop::Screen,
    ) -> windows::core::Result<(f64, f64)> {
        let win = &self.window;
        let c = &mut self.c;
        let area = monitor.work;
        let dpi = win.scale_factor();
        let aw = (area.right - area.left) as f32 / dpi as f32 - 14.;
        let ah = (area.bottom - area.top) as f32 / dpi as f32 - 12.;
        if !self.shown && i == ALERT {
            desktop::position(
                win,
                396f32.min(aw) as _,
                380f32.min(ah) as _,
                parent,
                monitor,
                &data["o"],
            )
        }
        let f = &mut self.form;
        let t = if i != SETTINGS && data["o"]["Motion"] == true {
            (self.opened.elapsed().as_secs_f32() / 0.18).min(1.)
        } else {
            1.
        };
        self.entering = t < 1.;
        c.opacity = (255. - 180. * (1. - t).powi(3)) as u8;
        for _ in 0..5 {
            c.begin(win)?;
            let mut size = (c.w, c.h);
            match i {
                DESK => {
                    let (w, h, scale) = ui::dimensions(data);
                    let z = scale.min((aw - 18.) / w).min(
                        (ah - 14.)
                            / (h + if data["o"]["Weather"] == true {
                                285.
                            } else {
                                0.
                            }),
                    );
                    c.tr = [9., 7., z];
                    c.fill([0., 0., w, h], 0., 0x01000000);
                    let height = ui::widget(c, data, frame, false);
                    size = (w * z + 18., height * z + 14.);
                    c.tr = [0., 0., 1.];
                    c.font = UI.into();
                    c.shadow = 0;
                }
                SETTINGS => f.draw(c, data, frame),
                _ => {
                    let total = ui::alert(c, data, f.pos);
                    size = (396f32.min(aw), total.clamp(150., 560.).min(ah));
                    f.max = (total - size.1).max(0.)
                }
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
            if i != SETTINGS
                && ((w * dpi).ceil() as u32 != actual.width
                    || (h * dpi).ceil() as u32 != actual.height
                    || i == DESK && !self.shown)
            {
                desktop::position(win, w, h, parent, monitor, &data["o"]);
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
                    win.set_focus()
                }
                paint::layered(win);
                continue;
            }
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
    screens: Vec<desktop::Screen>,
    drag: Option<Drag>,
    battery: bool,
    hidden_since: Option<Instant>,

    proxy: Proxy,
    state: V,
    frame: usize,
    views: [Option<Panel>; 3],
    saved: V,
    p: V,
    audio: V,
    pad: V,
    pad_filter: devices::PadFilter,
    media: V,
    cover: Option<media::Cover>,
    player: std::sync::mpsc::Sender<media::Request>,
    w: Weather,
    preview: Weather,
    generation: u64,
    edit: u64,
    due: HashMap<&'static str, i64>,
    busy: HashSet<&'static str>,
    visible: bool,
    light: bool,
    selected: Option<String>,
    size: (f64, f64),
    manual: i64,
    failures: usize,
}
impl App {
    fn panel(&mut self, i: usize, target: &EventLoopWindowTarget<Msg>) {
        if self.views[i].is_none() {
            self.views[i] = Some(Panel::new(i, target, &self.saved))
        } else if i == SETTINGS {
            self.views[i].as_ref().unwrap().show()
        } else if i == ALERT {
            self.views[i].as_mut().unwrap().form.pos = 0.
        }
    }
    fn render(&mut self, i: usize) {
        let (desk, rest) = self.views.split_at_mut(1);
        let (view, parent) = if i == DESK {
            (&mut desk[0], None)
        } else {
            (&mut rest[i - 1], desk[0].as_ref().map(|v| &v.window))
        };
        let Some(v) = view else { return };
        if v.window.is_minimized() {
            return;
        }
        let frame = if self.p["Motion"] == true {
            self.frame
        } else {
            0
        };
        if i != ALERT {
            v.c.set_cover(self.cover.as_ref());
        }
        match v.draw(
            i,
            &self.state,
            frame,
            parent,
            desktop::screen(&self.screens, &self.p),
        ) {
            Ok(size) if i == DESK => {
                if size != self.size && self.p["Tone"] == "自动" {
                    self.due.remove("tone");
                }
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
        if i == SETTINGS {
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
        let t = now();
        // Wait for the minute product before committing a less precise hourly notice.
        let mut w = self.w.view(&self.saved, t, !self.busy.contains("minutely"));
        if self.changed() {
            w = self.preview.view(&self.p, t, false)
        } else if self.saved != self.p {
            w = self.w.view(&self.p, t, false)
        }
        if self.p["Weather"] != true
            || self.p["Warnings"] != true
            || w["alerts"].as_array().is_none_or(Vec::is_empty)
        {
            self.close(ALERT)
        }
        let label = |v: &V| {
            v["pct"]
                .as_i64()
                .map(|n| format!("{n}%"))
                .unwrap_or_else(|| v["status"].as_str().unwrap_or("—").to_owned())
        };
        self.desk().set_title(&format!(
            "DeskGlimpse · 耳机电量 · {} {} · {} {}",
            ui::device_name(&self.p, &self.audio, false),
            label(&self.audio),
            ui::device_name(&self.p, &self.pad, true),
            label(&self.pad)
        ));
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
        if self.p["Media"] != true {
            self.media = V::Null;
            self.cover = None;
            self.due.remove("media");
        }
        let data = json!({"type":"state","o":opts,"weather":w,"audio":self.audio,"pad":self.pad,"media":self.media,"dark":dark,"selected":self.selected,"active":self.visible||self.views[SETTINGS].is_some()});

        let changed = self.state != data;
        if data["o"]["Weather"] != true && self.state["o"]["Weather"] == true {
            for panel in self.views.iter_mut().flatten() {
                panel.c.trim(false)
            }
        }
        let position_changed = ["Screen", "Anchor", "OffsetX", "OffsetY"]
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
        if let Some(v) = self.views[SETTINGS].as_mut() {
            if v.form.tab >= 2 {
                v.c.trim(false)
            }
        }
        self.render(SETTINGS);
        if let Some(panel) = self.views[ALERT].as_mut() {
            if position_changed {
                panel.shown = false
            }
            if changed || !panel.shown {
                self.render(ALERT)
            }
        }
    }
    fn refresh(&mut self, force: bool) {
        let t = now();
        let p = &self.saved;
        if force {
            self.due.remove("audio");
            self.due.remove("media");
            self.due.remove("pad");
            if t - self.manual
                >= if self.w.data.contains_key("current") {
                    30
                } else {
                    3
                }
            {
                for k in KINDS {
                    self.due.remove(k);
                }
                self.manual = t;
            }
        }
        let visible = self.visible || self.views[SETTINGS].is_some();
        let background = ["Alerts", "Cooling", "Warnings"]
            .iter()
            .any(|&k| p[k] == true);
        for k in ["audio", "pad", "media", "tone", "preview"]
            .into_iter()
            .chain(KINDS)
        {
            if self.busy.contains(k) || self.due.get(k).copied().unwrap_or(0) > t {
                continue;
            }
            let minutes = p["WeatherMinutes"].as_i64().unwrap_or(15);
            let seconds = match k {
                "audio" if visible && self.p["Audio"] == true => {
                    self.p["HeadSeconds"].as_i64().unwrap_or(15)
                }
                "pad" if visible && self.p["Pad"] == true => {
                    self.p["PadSeconds"].as_i64().unwrap_or(5)
                }
                "media" if visible && self.p["Media"] == true => 3,
                "tone" if visible && self.p["Tone"] == "自动" => 60,
                "preview"
                    if self.changed()
                        && self.p["Weather"] == true
                        && !p["ProtectedKey"].is_null() =>
                {
                    300
                }
                _ if !visible && !background
                    || p["Weather"] != true
                    || p["ProtectedKey"].is_null() =>
                {
                    continue;
                }
                "current" => minutes * 60,
                "warning" if p["Warnings"] == true => 300,
                "daily" if p["Daily"] == true || p["Cooling"] == true => 3600,
                "hourly" if p["Alerts"] == true => 3600,
                "minutely" if p["Alerts"] == true || p["RainChart"] == true => 300,
                _ => continue,
            };
            if k == "media" {
                if self.player.send((self.generation, None)).is_ok() {
                    self.busy.insert(k);
                }
                self.due.insert(k, t + seconds);
                continue;
            }
            self.busy.insert(k);
            self.due.insert(k, t + seconds);
            if k == "current" {
                self.manual = t;
            }
            let proxy = self.proxy.clone();
            let options = if k == "preview" {
                self.p.clone()
            } else {
                p.clone()
            };
            let generation = if k == "preview" {
                self.edit
            } else {
                self.generation
            };
            let bounds = desktop::screen(&self.screens, &self.p).bounds;
            let location = desktop::rect(self.desk());
            thread::spawn(move || {
                let r = std::panic::catch_unwind(|| match k {
                    "audio" => Ok(devices::audio()),
                    "pad" => Ok(devices::pad()),
                    "tone" => Ok(json!(desktop::light(bounds, location))),
                    "preview" => weather::fetch(&options, "current"),
                    _ => weather::fetch(&options, k),
                })
                .unwrap_or(Err("读取失败"));
                let _ = proxy.send_event(Msg::Data(k, generation, r));
            });
        }
    }
    fn result(&mut self, k: &'static str, g: u64, r: Res<V>) {
        if k == "preview" {
            if g == self.edit {
                self.busy.remove(k);
                self.preview.receive("current", &self.p, r, false)
            }
            return;
        }
        if g != self.generation {
            return;
        }
        self.busy.remove(k);
        match k {
            "audio" => self.audio = r.unwrap_or(json!({"status":"读取失败"})),
            "pad" => {
                let next = r.unwrap_or(json!({"status":"状态未知"}));
                if self.pad_filter.hold(&self.pad, &next, Instant::now()) {
                    self.due.insert("pad", now() + 3);
                } else {
                    self.pad = next;
                }
            }
            "tone" => self.light = r == Ok(json!(true)),
            _ => {
                if k == "current" {
                    if r.is_ok() {
                        self.failures = 0
                    } else {
                        let delay = [3, 10, 30, 60, 120][self.failures.min(4)];
                        self.failures += 1;
                        self.due.insert(
                            k,
                            now()
                                + if matches!(
                                    r,
                                    Err("天气连接失败"
                                        | "认证失败，请检查 Host、密钥和权限"
                                        | "请求受限，请检查额度")
                                ) {
                                    300
                                } else {
                                    delay
                                },
                        );
                    }
                }
                self.w.receive(k, &self.saved, r, true)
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
        let opt = config::draft(&self.saved, m, cmd != "preview" && !custom)?;
        match cmd {
            "save" => {
                config::save(&opt)?;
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
                    || [
                        "Weather",
                        "WeatherMinutes",
                        "Alerts",
                        "Daily",
                        "RainChart",
                        "Cooling",
                        "Warnings",
                    ]
                    .iter()
                    .any(|&k| opt[k] != self.saved[k]);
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

    fn action(&mut self, i: usize, cmd: &str, target: &EventLoopWindowTarget<Msg>) -> bool {
        let Some(view) = self.views[i].as_mut() else {
            return false;
        };
        match cmd {
            "drag" => {
                let _ = view.window.drag_window();
            }
            "min" => view.window.set_minimized(true),
            "max" => view.window.set_maximized(!view.window.is_maximized()),
            "menu" if i == DESK => match desktop::menu(&view.window) {
                1 => self.panel(SETTINGS, target),
                2 => return true,
                _ => (),
            },
            _ if i == DESK && cmd.starts_with("media:") => {
                let key = &cmd[6..];
                let mut track = self.media.clone();
                if let Some(map) = track.as_object_mut() {
                    map.remove("timeline");
                }
                if (self.media[key] == true
                    || key.starts_with("seek:") && self.media["timeline"]["seek"] == true)
                    && self
                        .player
                        .send((self.generation, Some((key.into(), track))))
                        .is_ok()
                {
                    self.busy.insert("media");
                    self.due.insert("media", now() + 1);
                }
            }
            "refresh" if i == DESK => self.refresh(true),
            "rain" | "drop" if i == DESK => self.w.dismiss(&self.saved, cmd),
            "close" if i == ALERT => self.close(i),
            _ if i == DESK && cmd.starts_with("alert:") => {
                let id = &cmd[6..];
                if self.selected.as_deref() == Some(id) {
                    self.close(ALERT)
                } else {
                    self.selected = Some(id.into());
                    self.panel(ALERT, target)
                }
            }
            _ if i == SETTINGS => {
                let op = view.form.action(cmd);
                if !op.is_empty() {
                    let msg = view.form.msg();
                    if let Err(e) = self.settings(&msg, op) {
                        if let Some(v) = self.views[i].as_mut() {
                            v.form.note = e.into()
                        }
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
            } else if config::save(&self.p).is_ok() {
                self.saved = self.p.clone()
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
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let mut cmd = String::new();
        match event {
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
                if v.pressed == "media:seek" {
                    if let Some(hit) = c.hits.iter().find(|hit| hit.cmd == "media:seek") {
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
                            !a.cmd.is_empty() && !matches!(a.cmd.as_str(), "drag" | "disabled")
                        }) {
                            tao::window::CursorIcon::Hand
                        } else {
                            tao::window::CursorIcon::Default
                        },
                    );
                    if old.as_ref().map(|a| a.b) == hot.map(|a| a.b)
                        && !hot.is_some_and(|h| h.cmd == "media:seek")
                    {
                        return false;
                    }
                }
                self.render(i);
                return false;
            }
            WindowEvent::MouseWheel { delta, .. } if i != DESK => {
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
                    if name == "media:seek"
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
                        f.input(&v.window, k, hit.as_ref().unwrap().b)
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
                        if double {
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
                } else if v.pressed == "media:seek" {
                    v.pressed.clear();
                    if let Some(f) = c.scrub.take() {
                        cmd = format!("media:seek:{f}");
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
            return false;
        }
        let exit = self.action(i, &cmd, target);
        self.update();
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
    let w = Weather::load(&p);
    let mut app = App {
        screens: desktop::screens(),
        drag: None,
        battery: desktop::on_battery(),
        hidden_since: None,
        proxy: proxy.clone(),
        state: V::Null,
        frame: 0,
        views: [None, None, None],
        saved: p.clone(),
        p,
        w,
        preview: Weather::default(),
        generation: 0,
        edit: 0,
        audio: json!({"status":"正在读取"}),
        pad: json!({"status":"检测中"}),
        pad_filter: Default::default(),
        media: V::Null,
        cover: None,
        player: media::start(proxy.clone()),
        due: HashMap::new(),
        busy: HashSet::new(),
        visible: true,
        light: false,
        selected: None,
        size: (414., 164.),
        manual: 0,
        failures: 0,
    };
    app.panel(DESK, &events);
    if std::env::args().any(|s| s == "--settings") {
        app.panel(SETTINGS, &events)
    }

    app.update();
    app.refresh(false);
    let animation_start = Instant::now();
    let mut maintenance = animation_start;
    let mut next_frame = animation_start;
    let mut minute = now() / 60;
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
                    let topology = desktop::screens();
                    let changed = app.screens != topology;
                    if changed {
                        app.screens = topology;
                        if let Some(v) = app.views[SETTINGS].as_mut() {
                            v.form.screens = app.screens.clone()
                        }
                        if let Some(v) = app.views[ALERT].as_mut() {
                            v.shown = false
                        }
                        app.due.remove("tone");
                    }
                    app.battery = desktop::on_battery();
                    app.place();
                    let exposed = desktop::sync(app.desk());
                    if app.visible != exposed {
                        app.visible = exposed;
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
                    if let Some(v) = app.views[SETTINGS].as_mut() {
                        if v.window.is_minimized() {
                            v.c.trim(true)
                        }
                    }
                    app.refresh(false);
                    if app.visible
                        && app.media["playing"] == true
                        && app.media["timeline"].is_object()
                        && (app.p["Motion"] != true || app.p["Weather"] != true)
                    {
                        app.render(DESK);
                    }
                    if minute != now() / 60 || changed || !app.views[0].as_ref().unwrap().shown {
                        minute = now() / 60;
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
                let animated = motion
                    && (app.p["Weather"] == true
                        || app.p["Pad"] == true && app.pad["status"] == "充电中"
                        || app.p["Audio"] == true && app.audio["status"] == "充电中");
                let mut wake = maintenance;
                let mut interval = Duration::from_secs(1);
                let mut dirty = [false; 3];
                for (i, view) in app.views.iter().enumerate() {
                    let Some(v) = view else { continue };
                    if (i == DESK && !app.visible) || v.window.is_minimized() {
                        continue;
                    }
                    let transition = v.entering || v.form.animating() || v.c.transitioning;
                    let looping = animated && (i == DESK || i == SETTINGS && v.form.tab < 2);
                    if transition || looping {
                        let period = if app.p["Eco"] == true {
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
                        let next = (animation_start.elapsed().as_millis() * FPS as u128 / 1000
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
                    Msg::Key(k) => {
                        let i = if app.views[ALERT]
                            .as_ref()
                            .is_some_and(|v| v.window.is_focused())
                        {
                            ALERT
                        } else {
                            SETTINGS
                        };
                        if let Some(v) = app.views[i].as_mut() {
                            let f = &mut v.form;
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
                            || app.p["Media"] != true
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
                    Msg::MediaChanged => {
                        if app.p["Media"] == true {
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
                        if app.p["Media"] != true {
                            return;
                        }
                        if !app.due.contains_key("media") {
                            app.refresh(false);
                        }
                        let changed = app.cover != cover;
                        if !changed && value == app.media {
                            return;
                        }
                        if ["title", "artist", "source", "album"]
                            .iter()
                            .any(|&k| value[k] != app.media[k])
                            && let Some(view) = app.views[DESK].as_mut()
                            && view.pressed == "media:seek"
                        {
                            view.pressed.clear();
                            view.c.scrub = None;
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
                {
                    if app.input(i, event, target) {
                        *control = ControlFlow::Exit
                    }
                }
            }
            _ => (),
        }
    })
}
