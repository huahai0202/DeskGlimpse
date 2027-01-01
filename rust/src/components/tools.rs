use super::View;
use crate::{
    Msg, Proxy, V, grid, json,
    paint::*,
    ui::{button, s},
};
use std::time::{Duration, Instant};

struct Timer {
    watch: bool,
    laps: Vec<Duration>,
    lap_index: usize,
    duration: u64,
    elapsed: Duration,
    start: Option<Instant>,
}
impl Default for Timer {
    fn default() -> Self {
        Self {
            watch: false,
            laps: Vec::new(),
            lap_index: 0,
            duration: 300,
            elapsed: Duration::ZERO,
            start: None,
        }
    }
}
impl Timer {
    fn elapsed(&self, t: Instant) -> Duration {
        self.elapsed
            + self
                .start
                .map_or(Duration::ZERO, |a| t.saturating_duration_since(a))
    }
    fn done(&self) -> bool {
        !self.watch && self.elapsed.as_secs() >= self.duration
    }
    fn tick(&mut self, t: Instant) -> bool {
        if self.start.is_none() {
            return false;
        }
        if !self.watch && self.elapsed(t).as_secs() >= self.duration {
            self.elapsed = Duration::from_secs(self.duration);
            self.start = None;
            crate::sources::notify();
        }
        true
    }
    fn reset(&mut self) {
        self.laps.clear();
        self.lap_index = 0;
        self.elapsed = Duration::ZERO;
        self.start = None
    }
    fn action(&mut self, cmd: &str, t: Instant) {
        match cmd {
            "toggle" => {
                if self.start.is_some() {
                    self.elapsed = self.elapsed(t);
                    self.start = None
                } else {
                    if self.done() {
                        self.reset()
                    }
                    self.start = Some(t)
                }
            }
            "reset" => self.reset(),
            "extend" if !self.watch && self.start.is_some() => {
                if self.duration <= 86339 {
                    self.duration += 60;
                }
            }
            "lap" if self.watch && self.start.is_some() => {
                self.lap_index = self.laps.len();
                self.laps.push(self.elapsed(t));
            }
            "older" => self.lap_index = self.lap_index.saturating_sub(1),
            "newer" if self.lap_index + 1 < self.laps.len() => self.lap_index += 1,
            "watch" | "count" if self.start.is_none() && self.watch != (cmd == "watch") => {
                self.watch = cmd == "watch";
                self.reset()
            }
            _ if !self.watch && self.start.is_none() => {
                if let Some(delta) = cmd
                    .strip_prefix("delta:")
                    .and_then(|n| n.parse::<i64>().ok())
                {
                    self.duration = self.duration.saturating_add_signed(delta).clamp(1, 86399);
                    self.reset();
                }
            }
            _ => {}
        }
    }
    fn label(&self) -> String {
        Self::format(self.seconds(Instant::now()))
    }
    fn seconds(&self, now: Instant) -> u64 {
        let n = self.elapsed(now).as_secs();
        if self.watch {
            n
        } else {
            self.duration.saturating_sub(n)
        }
    }
    fn format(v: u64) -> String {
        format!("{:02}:{:02}:{:02}", v / 3600, v / 60 % 60, v % 60)
    }
    fn status(&self) -> &'static str {
        if self.done() {
            "时间到"
        } else if self.start.is_some() {
            if self.watch {
                "秒表计时中"
            } else {
                "倒计时中"
            }
        } else if !self.elapsed.is_zero() {
            "已暂停"
        } else if self.watch {
            "秒表"
        } else {
            "倒计时"
        }
    }
}
#[derive(Default)]
pub struct Tools {
    pub active: String,
    clip_limit: usize,
    clip_type: u64,
    light_step: i32,
    default_duration: u64,
    timer: Timer,
    sound: V,
    audio_worker: Option<std::sync::mpsc::Sender<String>>,
    lights: V,
    clips: V,
    images: crate::clip_history::Images,
    clip_sequence: u32,
    generation: u64,
    light_job: bool,
    last_light: Option<Instant>,
    clip_job: bool,
    page: usize,
    wheel_delta: f32,
    pub drag: Option<(usize, u32)>,
}
pub fn has_panel(id: &str) -> bool {
    matches!(
        id,
        "focus"
            | "timer"
            | "clipboard"
            | "brightness"
            | "Audio"
            | "Pad"
            | "volume"
            | "mic"
            | "capture"
    )
}
impl Tools {
    pub fn invalidate_screens(&mut self) {
        self.lights = V::Null;
        self.last_light = None;
    }
    pub fn can_pin(&self) -> bool {
        self.audio()
            || matches!(
                self.active.as_str(),
                "focus" | "timer" | "clipboard" | "Pad"
            )
    }
    pub fn audio(&self) -> bool {
        matches!(self.active.as_str(), "Audio" | "volume" | "mic")
    }
    pub fn audio_reply(&mut self, g: u64, v: V) -> bool {
        if self.generation != g || self.sound == v {
            return false;
        }
        self.sound = v;
        true
    }
    fn listen(&mut self, proxy: &Proxy) {
        let (sender, rx) = std::sync::mpsc::channel::<String>();
        self.audio_worker = Some(sender);
        let tx = proxy.clone();
        let g = self.generation;
        let slot = crate::detail(&self.active);
        std::thread::spawn(move || {
            let mut command = String::new();
            let mut last = None;
            loop {
                let v = crate::sound::panel_state(&command);
                if last.as_ref() != Some(&v) || !command.is_empty() {
                    last = Some(v.clone());
                    if tx.send_event(Msg::AudioPanel(slot, g, v)).is_err() {
                        break;
                    }
                }
                command = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(op) => op,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => String::new(),
                    Err(_) => break,
                };
            }
        });
    }
    fn sound_action(&self, op: String) {
        if let Some(tx) = &self.audio_worker {
            let _ = tx.send(op);
        }
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        self.timer.tick(now)
    }
    pub fn close(&mut self) {
        self.audio_worker = None;
        self.sound = V::Null;

        self.active.clear();
        self.clips = V::Null;
        self.images.clear();
        self.clip_job = false;
        self.generation += 1;
        self.page = 0;
        self.wheel_delta = 0.;
        self.drag = None;
    }
    pub fn poll_light(&mut self, now: Instant, proxy: &Proxy) {
        let interval = if self.active == "brightness" { 4 } else { 30 };
        if self.drag.is_none()
            && !self.light_job
            && self
                .last_light
                .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(interval))
        {
            self.query("brightness", None, proxy);
        }
    }
    pub fn timer_default(&mut self, p: &V) {
        let duration = p["TimerMinutes"].as_u64().unwrap_or(5).clamp(1, 99) * 60;
        if self.default_duration != duration
            && self.timer.start.is_none()
            && self.timer.elapsed.is_zero()
        {
            self.default_duration = duration;
            self.timer.duration = duration;
        }
    }
    pub fn clip_rows(&mut self, p: &V, proxy: &Proxy) {
        let filter = p["ClipType"].as_u64().unwrap_or(0);
        if self.clip_type != filter {
            self.clip_type = filter;
            self.page = 0;
            if self.active == "clipboard" {
                self.generation += 1;
                self.clip_job = false;
                self.clips = V::Null;
                self.images.clear();
                self.query("clipboard", None, proxy);
            }
        }
        self.clip_limit = p["ClipRows"].as_u64().unwrap_or(6).clamp(1, 8) as usize;
        self.page = self.page.min(self.pages() - 1);
    }
    pub fn sync(&mut self, p: &V, proxy: &Proxy) {
        self.light_step = p["LightStep"].as_i64().unwrap_or(5).clamp(1, 20) as i32;
        if grid::has(p, "brightness") && self.lights.is_null() {
            self.query("brightness", None, proxy)
        }
    }
    pub fn open(&mut self, id: &str, proxy: &Proxy) {
        self.close();
        self.active = id.to_owned();
        if self.audio() {
            self.listen(proxy)
        }
        if matches!(id, "brightness" | "clipboard") {
            self.query(id, None, proxy)
        }
    }
    pub fn refresh_history(&mut self, proxy: &Proxy) {
        if self.active == "clipboard"
            && !self.clip_job
            && self.clip_sequence != crate::clip_history::sequence()
        {
            self.query("clipboard", None, proxy);
        }
    }
    fn query(&mut self, id: &str, request: Option<(String, u32)>, proxy: &Proxy) {
        let clip = id == "clipboard";
        let filter = self.clip_type;
        let flag = if clip {
            &mut self.clip_job
        } else {
            &mut self.light_job
        };
        if *flag {
            return;
        }
        *flag = true;
        if !clip {
            self.last_light = Some(Instant::now());
        }
        if clip {
            self.clip_sequence = crate::clip_history::sequence();
        }
        let serial = self.generation;
        let tx = proxy.clone();
        std::thread::spawn(move || {
            let job = request.as_ref().map(|(key, n)| (key.as_str(), *n));
            let (data, images) = if clip {
                crate::clip_history::read(job.map(|(key, _)| key), filter)
            } else {
                (crate::brightness::scan(job), Default::default())
            };
            let _ = tx.send_event(Msg::Tool(clip, serial, data, images));
        });
    }
    pub fn receive(
        &mut self,
        clip: bool,
        serial: u64,
        data: V,
        images: crate::clip_history::Images,
    ) {
        if clip {
            if serial != self.generation || self.active != "clipboard" {
                return;
            }
            self.clips = data;
            self.images = images;
            self.clip_job = false
        } else {
            self.light_job = false;
            self.lights = data
        }
        self.page = self.page.min(self.pages() - 1);
    }
    fn rows(&self) -> &[V] {
        let v = if self.active == "clipboard" {
            &self.clips
        } else {
            &self.lights
        };
        v["rows"].as_array().map_or(&[], |v| v.as_slice())
    }
    fn limit(&self) -> usize {
        match (self.active.as_str(), self.clip_limit) {
            ("clipboard", 0) => 6,
            ("clipboard", n) => n,
            _ => 4,
        }
    }
    fn pages(&self) -> usize {
        self.rows().len().div_ceil(self.limit()).max(1)
    }
    pub fn wheel(&mut self, amount: f32) -> &'static str {
        if self.drag.is_some()
            || !matches!(self.active.as_str(), "clipboard" | "brightness")
            || self.pages() < 2
        {
            return "";
        }
        match grid::wheel(&mut self.wheel_delta, amount) {
            "page:prev" if self.page > 0 => "prev",
            "page:next" if self.page + 1 < self.pages() => "next",
            _ => "",
        }
    }
    fn step_level(&self, cmd: &str) -> Option<(usize, u32)> {
        if self.active != "brightness" || self.light_job || self.drag.is_some() {
            return None;
        }
        let (key, index) = cmd.split_once(':')?;
        let step = if self.light_step > 0 {
            self.light_step
        } else {
            5
        };
        let delta = match key {
            "dim" => -step,
            "brighten" => step,
            _ => return None,
        };
        let index = index.parse::<usize>().ok()?;
        let value = self.rows().get(index)?["level"].as_u64()?.min(100) as i32;
        let next = (value + delta).clamp(0, 100);
        (next != value).then_some((index, next as u32))
    }
    pub fn action(&mut self, cmd: &str, proxy: &Proxy) {
        let id = self.active.clone();
        if self.audio() || id == "Pad" {
            match cmd {
                "out:mute" | "in:mic" if self.audio() => self.sound_action(cmd.into()),
                "bluetooth" => {
                    crate::sources::open_settings(windows::core::w!("ms-settings:bluetooth"))
                }
                "sound" => crate::sources::open_settings(windows::core::w!("ms-settings:sound")),
                _ => {}
            }
            return;
        }
        if id == "timer" {
            self.timer.action(cmd, Instant::now());
            return;
        }
        if !matches!(id.as_str(), "clipboard" | "brightness") {
            return;
        }
        if let Some(step) = self.step_level(cmd) {
            self.drag = Some(step);
            self.release(proxy);
            return;
        }
        match cmd {
            "prev" => self.page = self.page.saturating_sub(1),
            "next" => self.page = (self.page + 1).min(self.pages() - 1),
            _ => {
                if let Some(n) = cmd
                    .strip_prefix("copy:")
                    .and_then(|s| s.parse::<usize>().ok())
                    && id == "clipboard"
                    && let Some(row) = self.rows().get(n)
                {
                    self.query(&id, Some((s(&row["id"]).into(), 0)), proxy);
                }
            }
        }
    }
    pub fn slide(&mut self, k: &str, pos: f32) {
        if let Some(i) = k
            .strip_prefix("level:")
            .and_then(|n| n.parse::<usize>().ok())
        {
            self.drag = Some((i, (pos.clamp(0., 1.) * 100.).round() as u32));
        }
    }
    pub fn release(&mut self, proxy: &Proxy) {
        if self.audio() {
            if let Some((i, pct)) = self.drag.take() {
                let key = if i == 0 { "out" } else { "in" };
                self.sound_action(format!("{key}:level:{pct}"))
            }
            return;
        }
        if let Some((i, pct)) = self.drag.take()
            && self.active == "brightness"
            && let Some(row) = self.rows().get(i)
        {
            let key = s(&row["id"]).to_owned();
            self.lights["rows"][i]["level"] = json!(pct);
            self.query("brightness", Some((key, pct)), proxy);
        }
    }
    pub fn timer_sample(&self) -> V {
        json!({"text":self.timer.label(),"sub":self.timer.status()})
    }
    pub fn samples(&self, p: &V, v: &mut V) {
        if self.audio() {
            for (i, id) in ["volume", "mic"].into_iter().enumerate() {
                if grid::has(p, id) && self.sound[i].is_object() {
                    v[id] = self.sound[i].clone();
                    if let Some((_, n)) = self.drag.filter(|(key, _)| *key == i) {
                        v[id]["text"] = json!(format!("{n}%"));
                        v[id]["progress"] = json!(n as f32 / 100.);
                    }
                }
            }
        }
        if !self.audio() && grid::has(p, "brightness") {
            let rows = self.lights["rows"]
                .as_array()
                .map_or(&[][..], |a| a.as_slice());
            let label = rows
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, r)| {
                    let n = self
                        .drag
                        .filter(|(idx, _)| self.active == "brightness" && *idx == i)
                        .map_or(r["level"].as_u64().unwrap_or_default(), |(_, val)| {
                            val as u64
                        });
                    format!("{n}%")
                })
                .collect::<Vec<_>>()
                .join("  ·  ");
            v["brightness"] = json!({"text":if rows.is_empty(){if self.light_job{"读取中…"}else{"点击检测"}}else{&label},"sub":format!("{} 块可控屏幕",rows.len())})
        }
    }
    pub fn panel(&self, c: &mut Canvas, state: &V, pinned: bool) -> (f32, f32) {
        let p = &state["o"];
        let w = 374.;
        let timer = self.active == "timer";
        let clip = self.active == "clipboard";
        let line = if clip { 45. } else { 76. };
        let count = self
            .rows()
            .len()
            .saturating_sub(self.page * self.limit())
            .min(self.limit());
        let h = if self.active == "focus" {
            420.
        } else if self.active == "capture" {
            192.
        } else if self.audio() {
            if self.active == "Audio" {
                330. + 66.
                    * state["audio"]["items"]
                        .as_array()
                        .map_or(0, |a| a.len().saturating_sub(1)) as f32
            } else {
                264.
            }
        } else if self.active == "Pad" {
            195.
        } else if timer {
            290.
        } else {
            if count == 0 {
                153.
            } else {
                96. + line * count as f32 + if self.pages() > 1 { 36. } else { 0. }
            }
        };
        c.font = UI.into();
        crate::ui::panel_background(c, w, h, p);
        c.hit([1., 1., w - 2., 51.], "drag");
        if self.can_pin() {
            crate::ui::pin(c, w - 119., pinned);
        }
        grid::badge(c, &self.active, 16., 13., 27., ACC);
        c.text(
            [52., 10., 180., 32.],
            grid::name(&self.active),
            15.,
            WHITE,
            true,
            -1,
        );
        let icon = |c: &mut Canvas, x: f32, cmd: &str, g: char| {
            let b = [x, 11., 31., 31.];
            if inside(b, c.mouse) {
                c.fill(b, 10., 0x24ffffff);
            }
            c.icon([x + 7., 18., 17., 17.], g, MUTED);
            c.hit(b, cmd);
        };
        icon(c, w - 45., "close", '\u{e711}');
        icon(c, w - 82., "options", '\u{e713}');
        if self.active == "capture" {
            for (i, (key, label, g, shortcut)) in [
                ("snip", "截图", '\u{e722}', "Win + Shift + S"),
                ("record", "录屏", '\u{e714}', "Win + Shift + R"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 16. + i as f32 * 175.;
                let b = [x, 67., 166., 82.];
                c.boxed(
                    b,
                    12.,
                    if inside(b, c.mouse) {
                        0x35368ccb
                    } else {
                        0x161788d6
                    },
                    0x30ffffff,
                );
                c.icon([x + 30., 84., 21., 21.], g, ACC);
                c.text([x + 62., 77., 76., 34.], label, 16., WHITE, true, -1);
                c.text([x, 111., 166., 26.], shortcut, 11., MUTED, false, 0);
                c.hit(b, key);
            }
            c.text(
                [16., 152., w - 32., 32.],
                "使用 Windows 截图工具选择区域",
                12.,
                MUTED,
                false,
                0,
            );
            return (w, h);
        }
        if self.audio() || self.active == "Pad" {
            self.device_panel(c, state, w, h);
            return (w, h);
        }
        if self.active == "focus" {
            Self::draw_focus(c, &state["samples"]["focus"]);
            return (w, h);
        }
        if timer {
            self.draw_timer(c, w);
            return (w, h);
        }
        let (data, busy) = if clip {
            (&self.clips, self.clip_job)
        } else {
            (&self.lights, self.light_job)
        };
        c.song_text(
            [18., 58., w - 36., 24.],
            if busy && (clip || count == 0) {
                "正在同步…"
            } else {
                s(&data["note"])
            },
            12.,
            MUTED,
            false,
        );
        if count == 0 && !busy {
            button(
                c,
                [16., 94., w - 32., 38.],
                if clip {
                    "clipSettings"
                } else {
                    "displaySettings"
                },
                if clip {
                    "打开系统剪贴板设置"
                } else {
                    "打开系统显示设置"
                },
                false,
            );
        }
        for j in 0..count {
            let i = self.page * self.limit() + j;
            let r = &self.rows()[i];
            let y = 86. + line * j as f32;
            let b = [15., y, w - 30., line - 6.];
            c.fill(
                b,
                9.,
                if inside(b, c.mouse) {
                    0x2516a6fc
                } else {
                    0x0fffffff
                },
            );
            if clip {
                if let Some(image) = self.images.get(s(&r["id"])) {
                    c.thumbnail([21., y + 3., 117., line - 12.], image);
                    c.song_text(
                        [149., y, w - 228., line - 5.],
                        s(&r["name"]),
                        12.,
                        MUTED,
                        false,
                    );
                } else {
                    c.icon([26., y + 11., 15., 15.], '\u{e8c8}', ACC);
                    c.song_text(
                        [51., y, w - 130., line - 5.],
                        s(&r["name"]),
                        13.,
                        WHITE,
                        false,
                    );
                }
                c.text([w - 76., y, 48., line - 5.], "复制", 12., ACC, true, 1);
                if !busy {
                    c.hit(b, format!("copy:{i}"))
                }
            } else {
                c.icon(
                    [27., y + 11., 16., 16.],
                    if r["kind"] == "WMI" {
                        '\u{e7f8}'
                    } else {
                        '\u{e7f4}'
                    },
                    ACC,
                );
                let current = r["level"].as_u64().unwrap_or_default().min(100) as u32;
                let n = self
                    .drag
                    .filter(|(index, _)| *index == i)
                    .map_or(current, |(_, n)| n);
                c.song_text(
                    [52., y + 4., w - 201., 28.],
                    &format!("{}   ·   {}", s(&r["name"]), s(&r["kind"])),
                    13.,
                    WHITE,
                    true,
                );
                c.text(
                    [w - 109., y + 4., 54., 28.],
                    &format!("{n}%"),
                    13.,
                    ACC,
                    true,
                    0,
                );
                for (x, key, text) in [(w - 132., "dim", "−"), (w - 47., "brighten", "+")] {
                    let b = [x, y + 5., 24., 24.];
                    let cmd = format!("{key}:{i}");
                    if self.step_level(&cmd).is_some() {
                        button(c, b, &cmd, text, false)
                    } else {
                        c.text(b, text, 13., MUTED, false, 0);
                    }
                }
                c.fill([31., y + 43., w - 62., 5.], 2.5, 0x45ffffff);
                let len = (w - 62.) * n as f32 / 100.;
                c.fill([31., y + 43., len, 5.], 2.5, ACC);
                c.fill([25. + len, y + 39.5, 12., 12.], 6., WHITE);
                if !busy {
                    c.hit([31., y + 31., w - 62., 29.], format!("level:{i}"))
                }
            }
        }
        if self.pages() > 1 {
            button(c, [16., h - 39., 70., 28.], "prev", "上一页", false);
            button(c, [w - 86., h - 39., 70., 28.], "next", "下一页", false);

            c.text(
                [91., h - 39., w - 182., 28.],
                &format!("{} / {}", self.page + 1, self.pages()),
                12.,
                MUTED,
                false,
                0,
            );
        }
        (w, h)
    }
    fn device_panel(&self, c: &mut Canvas, state: &V, w: f32, h: f32) {
        let pad = self.active == "Pad";
        let mut y = 65.;
        if pad || self.active == "Audio" {
            let key = if pad { "pad" } else { "audio" };
            let items = state[key]["items"].as_array().filter(|a| a.len() > 1);
            for v in items.map_or(std::slice::from_ref(&state[key]), |a| a.as_slice()) {
                c.image([18., y, 53., 45.], key, None, 1.);
                c.song_text(
                    [84., y, w - 173., 23.],
                    if items.is_some() {
                        s(&v["name"])
                    } else {
                        super::device_name(&state["o"], v, pad)
                    },
                    15.,
                    WHITE,
                    true,
                );
                let info = ["status", "mode", "link"]
                    .iter()
                    .map(|k| s(&v[*k]))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                c.song_text([84., y + 23., w - 112., 21.], &info, 12., MUTED, false);
                let level = v["pct"]
                    .as_u64()
                    .map(|n| format!("{n}%"))
                    .unwrap_or_else(|| {
                        v["level"]
                            .as_u64()
                            .and_then(|i| ["空", "低", "中", "满"].get(i as usize))
                            .unwrap_or(&"—")
                            .to_string()
                    });
                c.text([w - 91., y, 72., 25.], &level, 18., ACC, true, 1);
                y += 66.;
            }
        }
        if self.audio() {
            for (i, (title, key)) in [("系统默认输出", "out:mute"), ("系统默认麦克风", "in:mic")]
                .iter()
                .enumerate()
            {
                let v = &self.sound[i];
                let muted = v["muted"] == true;
                c.boxed([15., y, w - 30., 67.], 12., 0x11ffffff, 0x12ffffff);
                c.icon(
                    [27., y + 10., 14., 14.],
                    if i == 0 { '\u{e767}' } else { '\u{e720}' },
                    ACC,
                );
                c.text([49., y + 3., 130., 30.], title, 13., WHITE, true, -1);
                if let Some(value) = v["level"].as_u64() {
                    let n = self
                        .drag
                        .filter(|(k, _)| *k == i)
                        .map_or(value as u32, |(_, pct)| pct);
                    c.text(
                        [w - 177., y + 3., 63., 30.],
                        &format!("{n}%"),
                        13.,
                        ACC,
                        true,
                        1,
                    );
                    button(
                        c,
                        [w - 101., y + 5., 76., 25.],
                        key,
                        if muted { "取消静音" } else { "静音" },
                        muted,
                    );
                    let len = (w - 62.) * n as f32 / 100.;
                    c.fill([31., y + 45., w - 62., 5.], 2.5, LINE);
                    c.fill(
                        [31., y + 45., len, 5.],
                        2.5,
                        if muted { MUTED } else { ACC },
                    );
                    c.fill([25. + len, y + 41.5, 12., 12.], 6., WHITE);
                    c.hit([31., y + 33., w - 62., 30.], format!("level:{i}"));
                } else {
                    c.text(
                        [28., y + 31., 220., 27.],
                        if self.sound.is_null() {
                            "读取中…"
                        } else {
                            "设备不可用"
                        },
                        12.,
                        MUTED,
                        false,
                        -1,
                    );
                }
                y += 74.;
            }
        }
        button(c, [18., h - 43., 164., 30.], "bluetooth", "蓝牙设备", false);
        button(
            c,
            [w - 182., h - 43., 164., 30.],
            "sound",
            "系统声音",
            false,
        );
    }
    fn draw_focus(c: &mut Canvas, v: &V) {
        if !v["text"].is_string() {
            c.text(
                [16., 160., 342., 40.],
                "正在准备专注计时…",
                15.,
                MUTED,
                false,
                0,
            );
            return;
        }
        let color = if v["rest"] == true {
            0xff79e5bc
        } else {
            0xffffaf83
        };
        let progress = v["progress"].as_f64().unwrap_or(0.).clamp(0., 1.) as f32;
        let round = v["round"].as_u64().unwrap_or(1);
        let center = [187., 148.];
        c.fill([95., 56., 184., 184.], 92., color & 0xffffff | 0x0d000000);
        for i in 0..120 {
            let (sin, cos) = (std::f32::consts::TAU * i as f32 / 120.).sin_cos();
            let at = |r: f32| [center[0] + sin * r, center[1] - cos * r];
            let active = (i as f32) < progress * 120.;
            c.segment(
                at(if i % 5 == 0 { 79. } else { 84. }),
                at(89.),
                if active { color } else { 0x50ffffff },
            );
        }
        let (sin, cos) = (std::f32::consts::TAU * progress).sin_cos();
        c.fill([183. + sin * 86., 144. - cos * 86., 8., 8.], 4., color);
        c.text([121., 94., 132., 25.], s(&v["title"]), 14., color, true, 0);
        c.text([115., 116., 144., 56.], s(&v["text"]), 40., WHITE, true, 0);
        c.text(
            [126., 171., 122., 22.],
            s(&v["status"]),
            12.,
            MUTED,
            false,
            0,
        );
        for i in 0..4 {
            c.fill(
                [160. + 14. * i as f32, 200., 11., 4.],
                2.,
                if i < round { color } else { 0x40ffffff },
            );
        }
        c.text(
            [16., 244., 342., 25.],
            &format!(
                "{}   ·   {}",
                s(&v["next"]),
                if v["auto"] == true {
                    "自动开始"
                } else {
                    "手动开始"
                }
            ),
            13.,
            MUTED,
            false,
            0,
        );
        for (i, (label, value)) in [
            ("当前轮次", format!("{round} / 4")),
            ("本次完成", format!("{} 轮", v["completed"])),
            ("已完成专注", format!("{} 分钟", v["minutes"])),
        ]
        .iter()
        .enumerate()
        {
            let x = 16. + i as f32 * 116.;
            c.boxed([x, 278., 110., 58.], 11., 0x0dffffff, 0x18ffffff);
            c.text([x, 282., 110., 20.], label, 11., MUTED, false, 0);
            c.text([x, 302., 110., 28.], value, 16., WHITE, true, 0);
        }
        button(c, [16., 353., 65., 42.], "focus:reset", "重置", false);
        if v["canExtend"] == true {
            button(c, [88., 353., 76., 42.], "focus:extend", "+5 分钟", false);
        }
        button(c, [171., 353., 64., 42.], "focus:skip", "跳过", false);
        button(
            c,
            [242., 353., 116., 42.],
            "focus:focus",
            s(&v["sub"]),
            true,
        );
    }

    fn dial(c: &Canvas, seconds: u64, progress: f32) {
        let point = |step: f32, r: f32| {
            let (sin, cos) = (step * std::f32::consts::TAU / 60.).sin_cos();
            [63. + sin * r, 143. - cos * r]
        };
        c.boxed([24., 104., 78., 78.], 39., 0x0cffffff, LINE);
        for i in 0..60 {
            let major = i % 5 == 0;
            let a = i as f32;
            c.segment(
                point(a, if major { 28. } else { 32. }),
                point(a, 34.),
                if major { MUTED } else { 0x50ffffff },
            );
            if a < progress * 60. {
                c.segment(point(a, 39.), point((a + 1.).min(progress * 60.), 39.), ACC);
            }
        }
        let min = (seconds % 3600) as f32 / 60.;
        let sec = (seconds % 60) as f32;
        c.segment(point(min, 0.), point(min, 18.), WHITE);
        c.segment(point(sec, -5.), point(sec, 26.), ACC);
        c.fill([60., 140., 6., 6.], 3., ACC);
    }
    fn draw_timer(&self, c: &mut Canvas, w: f32) {
        let t = &self.timer;
        let running = t.start.is_some();
        for (i, (key, title)) in [("count", "倒计时"), ("watch", "秒表")]
            .into_iter()
            .enumerate()
        {
            let b = [18. + i as f32 * 172., 65., 166., 30.];
            if !running {
                button(c, b, key, title, t.watch == (i == 1))
            } else {
                c.text(
                    b,
                    title,
                    13.,
                    if t.watch == (i == 1) { ACC } else { MUTED },
                    true,
                    0,
                )
            }
        }
        let now = Instant::now();
        let seconds = t.seconds(now);
        let progress = if t.watch {
            (seconds % 60) as f32 / 60.
        } else {
            seconds as f32 / t.duration as f32
        };
        Self::dial(c, seconds, progress);
        c.text(
            [109., 104., w - 123., 48.],
            &Timer::format(seconds),
            34.,
            WHITE,
            true,
            0,
        );
        let status = if t.watch || t.done() {
            t.status().to_owned()
        } else {
            format!("{}   ·   总计 {}", t.status(), Timer::format(t.duration))
        };
        c.text([109., 152., w - 123., 22.], &status, 12., ACC, false, 0);
        if !t.watch && !running {
            for (j, (n, label)) in [
                (-3600, "−时"),
                (-60, "−分"),
                (-1, "−秒"),
                (1, "+秒"),
                (60, "+分"),
                (3600, "+时"),
            ]
            .iter()
            .enumerate()
            {
                button(
                    c,
                    [18. + j as f32 * 57., 188., 53., 29.],
                    &format!("delta:{n}"),
                    label,
                    false,
                )
            }
        } else if !t.watch {
            let f = 1. - progress;
            c.fill([20., 199., 246., 4.], 2., LINE);
            c.fill([20., 199., 246. * f, 4.], 2., ACC);
            if t.duration <= 86339 {
                button(c, [279., 187., 76., 28.], "extend", "+1 分钟", false);
            }
        } else {
            if running {
                button(c, [279., 187., 76., 28.], "lap", "记圈", false);
            }
            let i = t.lap_index;
            if let Some(&end) = t.laps.get(i) {
                let lap = if i == 0 { end } else { end - t.laps[i - 1] };
                if i > 0 {
                    button(c, [18., 187., 28., 28.], "older", "‹", false);
                }
                if i + 1 < t.laps.len() {
                    button(c, [237., 187., 28., 28.], "newer", "›", false);
                }
                c.text(
                    [46., 187., 191., 28.],
                    &format!(
                        "第 {} 圈   {}.{:02}",
                        i + 1,
                        Timer::format(lap.as_secs()),
                        lap.subsec_millis() / 10
                    ),
                    13.,
                    WHITE,
                    true,
                    0,
                );
            } else {
                c.text(
                    [18., 187., 246., 28.],
                    "开始后可记录每圈用时",
                    12.,
                    MUTED,
                    false,
                    0,
                );
            }
        }
        button(
            c,
            [18., 233., 218., 36.],
            "toggle",
            if running {
                "暂停"
            } else if t.done() {
                "重新开始"
            } else if !t.elapsed.is_zero() {
                "继续"
            } else {
                "开始"
            },
            true,
        );
        button(c, [244., 233., 111., 36.], "reset", "重置", false);
    }
}
pub fn draw(c: &mut Canvas, v: View) {
    let View {
        id,
        data,
        w,
        h,
        fg,
        accent,
        ..
    } = v;
    let sample = &data["samples"][id];
    grid::badge(c, id, 0., 0., 22., accent);
    c.song_text([29., 0., w - 56., 22.], grid::name(id), 13., accent, true);
    c.icon([w - 20., 4., 16., 15.], '\u{e76c}', accent);
    if id == "capture" {
        c.hit([0., 0., w, 24.], "expand:capture");
        let mut entries = [("snip", "截图", '\u{e722}'), ("record", "录屏", '\u{e714}')];
        if data["o"]["RecordFirst"] == true {
            entries.reverse();
        }
        for (i, (key, title, g)) in entries.into_iter().enumerate() {
            let width = (w - 7.) * 0.5;
            let x = i as f32 * (width + 7.);
            c.boxed(
                [x, 29., width, 34.],
                10.,
                (accent & 0xffffff) | 0x22000000,
                (accent & 0xffffff) | 0x45000000,
            );
            c.icon([x + width * 0.5 - 26., 39., 15., 15.], g, accent);
            c.text(
                [x + width * 0.5 - 3., 29., 42., 34.],
                title,
                13.,
                fg,
                true,
                -1,
            );
            c.hit([x, 29., width, 34.], key);
        }
        return;
    }
    let (title, sub) = if id == "clipboard" {
        ("查看历史", "点击选择并复制")
    } else {
        (s(&sample["text"]), s(&sample["sub"]))
    };
    c.song_text(
        [1., 23., w - 1., 25.],
        if title.is_empty() {
            "点击展开"
        } else {
            title
        },
        16.,
        fg,
        true,
    );
    c.song_text(
        [1., 48., w - 1., 19.],
        sub,
        11.5,
        (fg & 0xffffff) | 0xcc000000,
        false,
    );
    c.hit([0., 0., w, h], format!("expand:{id}"));
}
#[test]
fn timer_pause_resume_and_reset() {
    let mut t = Timer::default();
    let start = Instant::now();
    t.action("toggle", start);
    t.action("toggle", start + Duration::from_secs(10));
    assert_eq!(t.elapsed.as_secs(), 10);
    t.action("toggle", start + Duration::from_secs(100));
    assert_eq!(t.elapsed(start + Duration::from_secs(101)).as_secs(), 11);
    t.action("reset", start);
    t.action("delta:-3600", start);
    assert_eq!(t.duration, 1);
    t.action("watch", start);
    assert!(t.watch && t.elapsed.is_zero());
}
#[test]
fn closing_panel_discards_history_and_late_replies() {
    let mut tools = Tools {
        active: "clipboard".into(),
        ..Default::default()
    };
    tools.receive(
        true,
        0,
        json!({"rows":[{"name":"demo","id":"test"}]}),
        Default::default(),
    );
    assert_eq!(tools.rows().len(), 1);
    tools.close();
    tools.active = "clipboard".into();
    tools.receive(
        true,
        0,
        json!({"rows":[{"name":"old"}]}),
        Default::default(),
    );
    assert!(tools.rows().is_empty());
}
#[test]
fn independent_slider_preview() {
    let mut tools = Tools {
        active: "brightness".into(),
        ..Default::default()
    };
    tools.slide("level:1", 0.53);
    assert_eq!(tools.drag, Some((1, 53)));
    tools.slide("level:0", 1.2);
    assert_eq!(tools.drag, Some((0, 100)));
    tools.close();
    assert!(tools.drag.is_none());
}

#[test]
fn shared_audio_during_drag_and_external_changes() {
    let mut t = Tools::default();
    t.active = "Audio".into();
    let mut p = crate::config::defaults();
    p["Grid"]["sets"][0] = json!(["Audio", "mic", "volume"]);
    let mut s = json!({});
    assert!(t.audio_reply(0, json!([{"text":"41%"},{"text":"18%"}])));
    t.samples(&p, &mut s);
    assert_eq!(s["volume"]["text"], "41%");
    t.slide("level:0", 0.68);
    t.samples(&p, &mut s);
    assert_eq!(s["volume"]["text"], "68%");
    assert_eq!(s["mic"]["text"], "18%");
    t.close();
    assert!(!t.audio_reply(0, json!([])));
}

#[test]
fn extend_countdown_keeps_elapsed_time() {
    let mut t = Timer::default();
    let a = Instant::now();
    t.action("toggle", a);
    let b = a + Duration::from_secs(103);
    assert_eq!(t.seconds(b), 197);
    t.action("extend", b);
    assert_eq!(t.seconds(b), 257);
    t.action("toggle", b);
    assert_eq!(t.seconds(b + Duration::from_secs(5)), 257);
}
#[test]
fn lap_navigation_excludes_pause() {
    let mut t = Timer::default();
    let a = Instant::now();
    t.action("watch", a);
    for (cmd, ms) in [
        ("toggle", 0),
        ("lap", 1200),
        ("toggle", 1500),
        ("toggle", 3000),
        ("lap", 4000),
    ] {
        t.action(cmd, a + Duration::from_millis(ms));
    }
    assert_eq!(t.laps[1] - t.laps[0], Duration::from_millis(1300));
    t.action("older", a);
    assert_eq!(t.lap_index, 0);
    t.action("newer", a);
    assert_eq!(t.lap_index, 1);
    t.action("reset", a);
    assert!(t.laps.is_empty());
}
#[test]
fn level_step_bounds_and_busy() {
    let mut p = Tools {
        active: "brightness".into(),
        lights: json!({"rows":[{"level":98},{"level":2}]}),
        ..Default::default()
    };
    assert_eq!(p.step_level("brighten:0"), Some((0, 100)));
    assert_eq!(p.step_level("dim:1"), Some((1, 0)));
    assert_eq!(p.step_level("dim:2"), None);
    p.light_job = true;
    assert_eq!(p.step_level("dim:1"), None);
}
#[test]
fn clipboard_wheel_stops_at_ends() {
    let mut p = Tools {
        active: "clipboard".into(),
        clips: json!({"rows":[1,2,3,4,5,6,7]}),
        ..Default::default()
    };
    assert_eq!(p.wheel(1.), "");
    assert_eq!(p.wheel(-0.5), "");
    assert_eq!(p.wheel(-0.5), "next");
    p.page = 1;
    assert_eq!(p.wheel(-1.), "");
    assert_eq!(p.wheel(1.), "prev");
}

#[test]
fn pin_only_long_lived_tools() {
    let mut tools = Tools::default();
    for id in [
        "focus",
        "timer",
        "clipboard",
        "Pad",
        "volume",
        "mic",
        "Audio",
    ] {
        tools.active = id.into();
        assert!(tools.can_pin());
    }
    for id in ["brightness", "capture", "Weather", "Media"] {
        tools.active = id.into();
        assert!(!tools.can_pin());
    }
}
#[test]
fn closing_timer_does_not_stop_it() {
    let mut tools = Tools::default();
    let start = Instant::now();
    tools.timer.action("toggle", start);
    tools.close();
    assert_eq!(
        tools
            .timer
            .elapsed(start + Duration::from_secs(7))
            .as_secs(),
        7
    );
}
