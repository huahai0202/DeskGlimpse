//! Scheduling policy for event-loop sources. Blocking fetches stay on workers.
use crate::{
    components::{self, Source},
    weather::KINDS,
    *,
};
fn plan(
    p: &V,
    saved: &V,
    visible: bool,
    preview: bool,
    audio: &V,
    pad: &V,
) -> Vec<(&'static str, i64)> {
    let mut jobs = Vec::new();
    if visible && p["Tone"] == "自动" {
        jobs.push(("tone", 60));
    }
    for component in components::enabled(p) {
        match component.source {
            Source::Audio if visible => jobs.push((
                "audio",
                p["HeadSeconds"]
                    .as_i64()
                    .unwrap_or(15)
                    .max(if audio["status"] == "未连接" {
                        30
                    } else {
                        0
                    }),
            )),
            Source::Pad if visible => jobs.push((
                "pad",
                p["PadSeconds"]
                    .as_i64()
                    .unwrap_or(5)
                    .max(if pad["status"] == "未连接" { 15 } else { 0 }),
            )),
            Source::Media if visible => jobs.push(("media", 3)),
            Source::Weather if !saved["ProtectedKey"].is_null() => {
                if preview {
                    jobs.push(("preview", 300));
                }
                if !visible
                    && !["Alerts", "Cooling", "Warnings"]
                        .iter()
                        .any(|k| saved[*k] == true)
                {
                    continue;
                }
                jobs.push((
                    "current",
                    saved["WeatherMinutes"].as_i64().unwrap_or(15) * 60,
                ));
                if saved["Warnings"] == true {
                    jobs.push(("warning", 300));
                }
                if saved["Daily"] == true || saved["Cooling"] == true {
                    jobs.push(("daily", 3600));
                }
                if saved["Alerts"] == true {
                    jobs.push(("hourly", 3600));
                }
                if saved["Alerts"] == true || saved["RainChart"] == true {
                    jobs.push(("minutely", 300));
                }
            }
            _ => {}
        }
    }
    jobs
}
impl App {
    pub(super) fn refresh(&mut self, force: bool) {
        let t = now();
        let p = &self.saved;
        if force {
            self.lyric_track = V::Null;
            self.lyric_cache.clear();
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
        let schedule = scheduler::plan(&self.p, p, visible, self.changed(), &self.audio, &self.pad);
        for (k, seconds) in schedule {
            if self.busy.contains(k) || self.due.get(k).is_some_and(|due| *due > t) {
                continue;
            }
            if k == "media" {
                if self
                    .player
                    .get_or_insert_with(|| media::start(self.proxy.clone()))
                    .send((self.generation, None))
                    .is_ok()
                {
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
    pub(super) fn result(&mut self, k: &'static str, g: u64, r: Res<V>) {
        if k == "preview" {
            if g == self.edit {
                self.busy.remove(k);
                if grid::has(&self.p, "Weather") {
                    self.preview.receive("current", &self.p, r, false)
                } else {
                    self.due.remove(k);
                }
            }
            return;
        }
        if g != self.generation {
            return;
        }
        self.busy.remove(k);
        let owner = match k {
            "audio" => "Audio",
            "pad" => "Pad",
            "tone" => "",
            _ => "Weather",
        };
        if !owner.is_empty() && !grid::has(&self.p, owner) {
            self.due.remove(k);
            return;
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_jobs_follow_membership_and_visibility() {
        let mut p = config::defaults();
        p["ProtectedKey"] = json!("dummy");
        let jobs = |p: &V, visible| plan(p, p, visible, false, &V::Null, &V::Null);
        for c in components::CATALOG {
            p["Grid"]["sets"][0] = json!([c.id]);
            let task = jobs(&p, true);
            match c.source {
                Source::Audio => assert_eq!(task, [("audio", 15)]),
                Source::Pad => assert_eq!(task, [("pad", 5)]),
                Source::Media => assert_eq!(task, [("media", 3)]),
                Source::Weather => assert!(task.contains(&("current", 900))),
                _ => assert!(task.is_empty(), "{}", c.id),
            }
            if c.source != Source::Weather {
                assert!(jobs(&p, false).is_empty());
            }
        }
    }
}
