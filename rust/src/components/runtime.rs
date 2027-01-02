//! Connect registered sources to window state. Settings previews never commit worker configuration.
use crate::{App, Msg, SETTINGS, V, components, grid, json, lyrics, media, now, sources, ui};
use chrono::Datelike;
use std::thread;
impl App {
    pub(crate) fn component_samples(&self) -> V {
        let mut samples = self.samples.values.clone();
        for id in local_lists() {
            if grid::has(&self.p, id) {
                samples[id] = self.tools[crate::detail(id)].extra.sample();
            }
        }
        // The date picker previews changes before the saved worker configuration changes.
        let now = chrono::Local::now();
        if grid::has(&self.p, "days") {
            let list = grid::countdowns(&self.p);
            if list.is_empty()
                || self.views[SETTINGS].is_some() && grid::arg(&self.p, "days").is_empty()
            {
                samples["days"] = sources::countdown_day("", now.date_naive());
            } else {
                let i = if self.views[SETTINGS].is_some() {
                    0
                } else {
                    self.day_offset % list.len()
                };
                let (date, title) = &list[i];
                let mut event =
                    sources::countdown_day(&format!("{title} {date}"), now.date_naive());
                if list.len() > 1 {
                    event["title"] = json!(format!("{}/{}  {title}", i + 1, list.len()));
                }
                samples["days"] = event;
            }
        }
        if grid::has(&self.p, "work") {
            if self.p["WeekdaysOnly"] == true && now.weekday().number_from_monday() > 5 {
                samples["work"] = json!({"text":"周末休息"});
            } else if self.views[SETTINGS].is_some() {
                samples["work"] = sources::schedule(grid::arg(&self.p, "work"), now.time());
            }
        }
        if self.views[SETTINGS].is_some()
            && grid::has(&self.p, "focus")
            && (samples["focus"].is_null()
                || grid::arg(&self.p, "focus") != grid::arg(&self.saved, "focus"))
        {
            samples["focus"] = sources::preview_focus(grid::arg(&self.p, "focus"));
        }
        self.tools[crate::detail("brightness")].samples(&self.p, &mut samples);
        if let Some(tool) = self
            .tools
            .iter()
            .filter(|t| t.audio() && !t.sound.is_null())
            .max_by_key(|t| t.drag.is_some())
        {
            tool.samples(&self.p, &mut samples);
        }

        if grid::has(&self.p, "timer") || grid::has(&self.p, "Clock") {
            samples["timer"] = self.tools[crate::detail("timer")].timer_sample();
        }
        samples
    }
    pub(crate) fn components_animated(&self) -> bool {
        components::enabled(&self.p).any(|c| match c.source {
            components::Source::Weather => true,
            components::Source::Audio => self.audio["status"] == "充电中",
            components::Source::Media => self.media["playing"] == true,
            _ => false,
        })
    }
    pub(crate) fn dispatch_component(&mut self, command: &str) {
        let Some((id, key)) = command.split_once(':') else {
            return;
        };
        let Some(component) = components::enabled(&self.p).find(|c| c.id == id) else {
            return;
        };
        if component.source.worker() {
            self.samples.dispatch(&self.p, command);
            return;
        }
        if component.source == components::Source::Media {
            let mut track = self.media.clone();
            if let Some(map) = track.as_object_mut() {
                map.remove("timeline");
            }
            if (self.media[key] == true
                || key.starts_with("seek:") && self.media["timeline"]["seek"] == true)
                && self.player.as_ref().is_some_and(|player| {
                    player
                        .send((self.generation, Some((key.into(), track))))
                        .is_ok()
                })
            {
                self.busy.insert("media");
                self.due.insert("media", now() + 1);
            }
        }
    }
    pub(crate) fn update_components(&mut self) {
        for id in local_lists() {
            if grid::has(&self.p, id) {
                self.tools[crate::detail(id)].extra.load(id);
            }
        }
        super::extras::icons::sync(
            ["stash", "launcher"]
                .into_iter()
                .filter(|id| grid::has(&self.p, id))
                .flat_map(|id| self.tools[crate::detail(id)].extra.items.iter()),
            &self.proxy,
        );
        if !grid::has(&self.saved, "Clock") {
            self.focus_from_clock = false;
        }
        if self.focus_from_clock && !grid::has(&self.saved, "focus") {
            // The clock can host a session without adding a tile to the saved layout.
            let mut runtime = self.saved.clone();
            grid::change(&mut runtime, "add:focus", &mut String::new());
            self.samples.sync(&runtime, &self.proxy);
        } else if self.views[SETTINGS].is_none() {
            self.samples.sync(&self.p, &self.proxy)
        }
        self.samples.visibility(
            self.visible
                || self.views[SETTINGS]
                    .as_ref()
                    .is_some_and(|v| v.form.tab == 0),
        );

        // A draft can temporarily hide a tile. Release its state only after
        // neither the draft nor the last saved layout references it.
        for c in components::CATALOG {
            if grid::has(&self.p, c.id) || grid::has(&self.saved, c.id) {
                continue;
            }
            match c.source {
                components::Source::Audio => {
                    self.audio = V::Null;
                    self.due.remove("audio");
                }
                components::Source::Weather if grid::has(&self.state["o"], c.id) => {
                    self.w = Default::default();
                    self.preview = Default::default();
                }
                components::Source::Media => {
                    self.player = None;
                    self.busy.remove("media");
                    self.media = V::Null;
                    self.cover = None;
                    self.due.remove("media");
                }
                _ => {}
            }
        }
        let online = self.saved["OnlineLyrics"] == true
            && self.p["OnlineLyrics"] == true
            && self.saved["Lyrics"] == true;
        let duration =
            media::progress(&self.media, chrono::Utc::now().timestamp_millis()).map(|(_, d)| d);
        let request =
            if self.p["Lyrics"] == true && duration.is_some() && self.media["title"].is_string() {
                json!([
                    self.media["title"],
                    self.media["artist"],
                    online,
                    self.p["MusicDir"],
                    duration.map(f64::round)
                ])
            } else {
                V::Null
            };
        let changed = request != self.lyric_track;
        if changed {
            self.lyric_misses = 0;
        }
        if changed
            || (self
                .lyric_retry
                .is_some_and(|t| std::time::Instant::now() >= t)
                && self.media["playing"] == true
                && self.visible)
        {
            self.lyric_retry = None;
            self.lyric_serial += 1;
            self.lyric_track = request;
            self.lyrics = Default::default();
            self.lyric_source = "";
            if let Some((_, lines, source)) = self
                .lyric_cache
                .iter()
                .find(|(key, _, _)| key == &self.lyric_track)
            {
                self.lyrics = lines.clone();
                self.lyric_source = source;
            } else if !self.lyric_track.is_null() {
                let serial = self.lyric_serial;
                let proxy = self.proxy.clone();
                let title = ui::s(&self.media["title"]).to_owned();
                let artist = ui::s(&self.media["artist"]).to_owned();
                let folder = ui::s(&self.p["MusicDir"]).to_owned();
                thread::spawn(move || {
                    let (lines, source) =
                        lyrics::lookup(&title, &artist, duration.unwrap_or(0.), online, &folder);
                    let _ = proxy.send_event(Msg::Lyrics(serial, lines, source));
                });
            }
        }
        let label = |v: &V| {
            v["pct"]
                .as_i64()
                .map(|n| format!("{n}%"))
                .unwrap_or_else(|| v["status"].as_str().unwrap_or("—").to_owned())
        };
        let window_title = if grid::ids(&self.p).len() == 1 && grid::has(&self.p, "Media") {
            let title = ui::s(&self.media["title"]);
            format!(
                "DeskGlimpse · {}",
                if title.is_empty() {
                    "等待音乐播放"
                } else {
                    title
                }
            )
        } else {
            let mut title = String::from("DeskGlimpse");
            for component in components::enabled(&self.p) {
                let text = match component.source {
                    components::Source::Audio => format!(
                        "{} {}",
                        components::device_name(&self.p, &self.audio),
                        label(&self.audio)
                    ),
                    _ => continue,
                };
                title.push_str(" · ");
                title.push_str(&text);
            }
            title
        };
        if self.window_title != window_title {
            self.desk().set_title(&window_title);
            self.window_title = window_title;
        }
    }
}

fn local_lists() -> impl Iterator<Item = &'static str> {
    super::CATALOG
        .iter()
        .filter(|entry| entry.panel == super::PanelKind::LocalList)
        .map(|entry| entry.id)
}
