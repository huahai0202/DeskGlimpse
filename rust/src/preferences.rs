//! Settings drafts, calendar changes and layout transactions.
use super::*;
impl App {
    pub(super) fn settings(&mut self, m: &V, cmd: &str) -> Res<()> {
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

    pub(super) fn save_calendar_event(&mut self, clear: bool) {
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
    pub(super) fn toggle_calendar(&mut self, target: &EventLoopWindowTarget<Msg>) {
        if self.views[CAL].is_some() {
            self.close(CAL)
        } else {
            self.close(ALERT);
            self.panel(CAL, target)
        }
    }
    pub(super) fn finish_board(&mut self, apply: bool) {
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
    pub(super) fn component_settings(&mut self, id: &str, target: &EventLoopWindowTarget<Msg>) {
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
}
