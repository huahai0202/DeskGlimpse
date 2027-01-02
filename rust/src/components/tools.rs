mod mixer;
mod queries;
mod time_panel;
use super::View;
use crate::{
    Msg, Proxy, V, grid, json,
    paint::*,
    ui::{button, s},
};
use std::time::{Duration, Instant};

mod timer;
use timer::Timer;
#[derive(Default)]
pub struct Tools {
    pub(crate) extra: super::extras::Extra,
    pub active: String,
    pub clock_error: bool,
    clip_limit: usize,
    clip_type: u64,
    light_step: i32,
    default_duration: u64,
    timer: Timer,
    timer_field: Option<usize>,
    first_digit: Option<u64>,
    pub(super) sound: V,
    mixer: bool,
    mixer_target: Option<String>,
    audio_worker: Option<std::sync::mpsc::Sender<String>>,
    lights: V,
    clips: V,
    images: crate::clip_history::Images,
    clip_sequence: u32,
    drag_serial: u64,
    generation: u64,
    light_job: bool,
    display_generation: u64,
    last_light: Option<Instant>,
    clip_job: bool,
    page: usize,
    wheel_delta: f32,
    pub drag: Option<(usize, u32)>,
}
#[cfg(test)]
mod tests;
pub fn has_panel(id: &str) -> bool {
    super::panel_kind(id) != super::PanelKind::None
}
impl Tools {
    pub fn invalidate_screens(&mut self) {
        // An in-flight DDC query may complete after a display was replaced.
        // Keep the worker busy until it finishes to avoid overlapping monitor I/O.
        self.display_generation = self.display_generation.wrapping_add(1);
        self.lights = V::Null;
        self.last_light = None;
    }
    pub fn can_pin(&self) -> bool {
        super::panel_kind(&self.active).can_pin()
    }
    pub fn audio(&self) -> bool {
        matches!(
            super::panel_kind(&self.active),
            super::PanelKind::Headphones | super::PanelKind::Volume
        )
    }
    pub fn audio_reply(&mut self, g: u64, v: V) -> bool {
        if self.generation != g || self.sound == v {
            return false;
        }
        if self.mixer && self.drag.is_some() {
            return false;
        }
        self.sound = v;
        if self.mixer {
            self.page = self.page.min(self.mix_rows().len().saturating_sub(1) / 5);
        }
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
            let mut apps = false;
            loop {
                match command.as_str() {
                    "apps:on" => apps = true,
                    "apps:off" => apps = false,
                    _ => (),
                }
                let v = crate::sound::panel_state(&command, apps);
                if last.as_ref() != Some(&v) || !command.is_empty() {
                    last = Some(v.clone());
                    if tx.send_event(Msg::AudioPanel(slot, g, v)).is_err() {
                        break;
                    }
                }
                command = match rx.recv_timeout(Duration::from_millis(if apps { 900 } else { 200 }))
                {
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
        self.mixer = false;
        self.mixer_target = None;
        self.audio_worker = None;
        self.sound = V::Null;

        self.extra.reset();
        self.active.clear();
        self.clock_error = false;
        self.timer_field = None;
        self.first_digit = None;
        self.drag_serial += 1;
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
            self.query_brightness(None, proxy);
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
                self.query_clipboard(None, proxy);
            }
        }
        self.clip_limit = p["ClipRows"].as_u64().unwrap_or(6).clamp(1, 8) as usize;
        self.page = self.page.min(self.pages() - 1);
    }
    pub fn sync(&mut self, p: &V, proxy: &Proxy) {
        self.light_step = p["LightStep"].as_i64().unwrap_or(5).clamp(1, 20) as i32;
        if grid::has(p, "brightness") && self.lights.is_null() {
            self.query_brightness(None, proxy)
        }
    }
    pub fn open(&mut self, id: &str, proxy: &Proxy) {
        self.close();
        self.active = id.to_owned();
        if self.audio() {
            self.listen(proxy)
        }
        match id {
            "brightness" => self.query_brightness(None, proxy),
            "clipboard" => self.query_clipboard(None, proxy),
            _ => {}
        }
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
    pub fn adjust_time(&mut self, key: &str, amount: f32) {
        self.first_digit = None;
        let delta = match key {
            "hour" => 3600,
            "minute" => 60,
            "second" => 1,
            _ => return,
        };
        let sign = match grid::wheel(&mut self.wheel_delta, amount) {
            "page:prev" => 1,
            "page:next" => -1,
            _ => return,
        };
        self.timer
            .action(&format!("delta:{}", sign * delta), Instant::now());
    }
    pub fn wheel(&mut self, amount: f32) -> &'static str {
        if self.mixer && self.drag.is_none() {
            return match grid::wheel(&mut self.wheel_delta, amount) {
                "page:prev" => "mixprev",
                "page:next" => "mixnext",
                _ => "",
            };
        }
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
        if self.audio() {
            match cmd {
                "out:mute" | "in:mic" if self.audio() => self.sound_action(cmd.into()),
                "bluetooth" => {
                    crate::sources::open_settings(windows::core::w!("ms-settings:bluetooth"))
                }
                "privacy" => crate::sources::open_settings(windows::core::w!(
                    "ms-settings:privacy-microphone"
                )),
                "apps" if id == "volume" => {
                    self.mixer = !self.mixer;
                    self.page = 0;
                    self.sound_action(if self.mixer { "apps:on" } else { "apps:off" }.into());
                }
                "mixprev" if self.mixer => self.page = self.page.saturating_sub(1),
                "mixnext" if self.mixer => {
                    self.page = (self.page + 1).min(self.mix_rows().len().saturating_sub(1) / 5)
                }
                key if self.mixer && key.starts_with("appmute:") => {
                    self.sound_action(key.to_owned());
                }
                "mixer" => {
                    crate::sources::open_settings(windows::core::w!("ms-settings:apps-volume"))
                }
                "sound" => crate::sources::open_settings(windows::core::w!("ms-settings:sound")),
                _ => {}
            }
            return;
        }
        if id == "timer" {
            self.timer_field = ["hour", "minute", "second"].iter().position(|k| *k == cmd);
            self.first_digit = None;
            if self.timer_field.is_none() {
                self.timer.action(cmd, Instant::now());
            }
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
                if let Some(path) = self.clip_path(cmd) {
                    self.clips["note"] = if super::extras::copy_file(path).is_ok() {
                        json!("文件已复制")
                    } else {
                        json!("复制失败，请检查原文件")
                    };
                } else if let Some(row) = self.clip_row(cmd) {
                    self.query_clipboard(Some(s(&row["id"]).into()), proxy);
                } else if let Some(n) = cmd
                    .strip_prefix("copy:")
                    .and_then(|s| s.parse::<usize>().ok())
                    && id == "clipboard"
                    && let Some(row) = self.rows().get(n)
                {
                    self.query_clipboard(Some(s(&row["id"]).into()), proxy);
                }
            }
        }
    }
    pub fn slide(&mut self, k: &str, pos: f32) {
        if let Some(i) = k
            .strip_prefix("level:")
            .and_then(|n| n.parse::<usize>().ok())
        {
            if self.mixer && i >= 2 && self.drag.is_none() {
                self.mixer_target = self
                    .mix_rows()
                    .get(i - 2)
                    .map(|row| s(&row["id"]).to_owned());
            }
            self.drag = Some((i, (pos.clamp(0., 1.) * 100.).round() as u32));
        }
    }
    pub fn release(&mut self, proxy: &Proxy) {
        if self.audio() {
            if let Some((i, pct)) = self.drag.take() {
                if i >= 2 {
                    if self.mixer
                        && let Some(target) = self.mixer_target.take()
                    {
                        self.sound_action(format!("appset:{pct}:{target}"));
                    }
                    return;
                }
                let key = if i == 0 { "out" } else { "in" };
                self.sound_action(format!("{key}:level:{pct}"))
            }
            return;
        }
        if let Some((i, pct)) = self.drag.take()
            && !self.light_job
            && (self.active.is_empty() || self.active == "brightness")
            && let Some(row) = self.rows().get(i)
        {
            let key = s(&row["id"]).to_owned();
            self.lights["rows"][i]["level"] = json!(pct);
            self.query_brightness(Some((key, pct)), proxy);
        }
    }
    pub fn toggle_timer(&mut self) {
        self.timer_field = None;
        self.first_digit = None;
        self.timer.action("toggle", Instant::now());
    }
    pub fn timer_sample(&self) -> V {
        json!({"text":self.timer.label(),"sub":self.timer.status(),"running":self.timer.start.is_some()})
    }
    pub fn samples(&self, p: &V, v: &mut V) {
        if self.audio() && grid::has(p, "volume") {
            for i in 0..2 {
                if !self.sound[i].is_object() {
                    continue;
                }
                let mut row = self.sound[i].clone();
                if let Some((_, n)) = self.drag.filter(|(key, _)| *key == i) {
                    row["text"] = json!(format!("{n}%"));
                    row["progress"] = json!(n as f32 / 100.);
                }
                if i == 0 {
                    row["input"] = v["volume"]["input"].clone();
                    v["volume"] = row;
                } else {
                    v["volume"]["input"] = row;
                }
            }
        }
        if !self.audio() && grid::has(p, "brightness") {
            let rows = self.lights["rows"]
                .as_array()
                .map_or(&[][..], |a| a.as_slice());
            let levels: Vec<_> = rows
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, r)| {
                    self.drag.filter(|(idx, _)| *idx == i).map_or(
                        r["level"].as_u64().unwrap_or_default().min(100) as u32,
                        |(_, val)| val,
                    )
                })
                .collect();
            let label = levels
                .iter()
                .map(|n| format!("{n}%"))
                .collect::<Vec<_>>()
                .join("  ·  ");
            v["brightness"] = json!({"levels":levels,"busy":self.light_job,"text":if rows.is_empty(){if self.light_job{"读取中…"}else{"点击检测"}}else{&label},"sub":format!("{} 块可控屏幕",rows.len())});
        }
    }
}
mod desktop;
mod panels;
pub use desktop::draw;
