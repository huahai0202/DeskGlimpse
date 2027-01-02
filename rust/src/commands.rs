//! Translate UI commands into state changes. Window source guards are part of command dispatch.
use super::*;
impl App {
    pub(super) fn action(
        &mut self,
        i: usize,
        cmd: &str,
        target: &EventLoopWindowTarget<Msg>,
    ) -> bool {
        let Some(view) = self.views[i].as_mut() else {
            return false;
        };
        match cmd {
            _ if cmd.starts_with("extra:") => {
                self.extra_command(i, &cmd[6..]);
            }
            "board:open" if i == SETTINGS => {
                self.open_board(target);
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
                self.change_page(cmd);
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
                self.hide_alert(&cmd[5..]);
            }
            "rain" | "drop" if i == DESK => self.w.dismiss(&self.saved, cmd),
            "pick_countdown" | "open_countdown" | "open_rest" if matches!(i, DESK | SETTINGS) => {
                self.open_date(cmd, target);
            }
            "event_save" | "event_clear" if i == CAL => {
                self.save_calendar_event(cmd == "event_clear")
            }
            "use_countdown" if i == CAL && view.form.calendar.picking => {
                self.use_countdown();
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
                if let Some((_, id)) = cmd.split_once(':') {
                    self.toggle_component(id, target);
                }
            }
            "snip" | "record" | "system_snip"
                if (i == DESK || i == detail("capture")) && grid::has(&self.p, "capture") =>
            {
                self.close(detail("capture"));
                if cmd == "snip" {
                    self.shots.begin(target, &self.p);
                } else {
                    capture::start(cmd == "record");
                }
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
                self.toggle_clock(i, cmd);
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
                self.memo_command(cmd, target)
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
            _ if i == SETTINGS => self.settings_command(cmd),
            _ => (),
        }
        false
    }
    fn extra_command(&mut self, i: usize, cmd: &str) {
        let Some((id, op)) = cmd.split_once(':') else {
            return;
        };
        let inspector_add = i == SETTINGS && matches!(cmd, "launcher:add" | "launcher:folder");
        if !components::panel_kind(id).is_list()
            || !grid::has(&self.p, id)
            || (i != DESK && i != detail(id) && !inspector_add)
        {
            return;
        }
        if id == "language" {
            if matches!(op, "prev" | "next") {
                self.tools[detail(id)].extra.action(
                    id,
                    op,
                    &self.state["samples"][id],
                    &self.proxy,
                );
            } else if op == "settings"
                || (op.starts_with("cycle-") && self.state["samples"][id]["count"] == 1)
            {
                sources::open_settings(windows::core::w!("ms-settings:regionlanguage"));
            } else {
                self.samples.dispatch(
                    &self.p,
                    &format!("language:{}", op.strip_prefix("cycle-").unwrap_or(op)),
                );
            }
        } else if let Some(command) =
            self.tools[detail(id)]
                .extra
                .action(id, op, &self.state["samples"][id], &self.proxy)
        {
            self.samples.dispatch(&self.p, &command);
        }
    }
    fn change_page(&mut self, cmd: &str) {
        let view = self.views[DESK].as_mut().unwrap();
        let count = self.state["pages"].as_u64().unwrap_or(1).max(1) as usize;
        let next = match cmd {
            "page:prev" => self.page.saturating_sub(1),
            "page:next" => self.page.saturating_add(1),
            _ => {
                let Some(n) = cmd.strip_prefix("page:go:").and_then(|s| s.parse().ok()) else {
                    return;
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
    fn memo_command(&mut self, cmd: &str, target: &EventLoopWindowTarget<Msg>) {
        let mut args = cmd.split(':');
        let check = args.next() == Some("memo_check");
        let (Some(day), Some(index)) = (
            args.next().and_then(|d| d.parse().ok()),
            args.next().and_then(|n| n.parse().ok()),
        ) else {
            return;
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
    fn settings_command(&mut self, cmd: &str) {
        let i = SETTINGS;
        let view = self.views[i].as_mut().unwrap();
        if matches!(cmd, "next_countdown" | "clear_countdown" | "add_countdown") {
            self.day_offset = 0;
        }
        let op = view.form.action(cmd);
        if view.form.tab == 4
            && (cmd == "restore_layout"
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
    fn hide_alert(&mut self, id: &str) {
        let Some(alerts) = self.state["weather"]["alerts"].as_array() else {
            return;
        };
        let Some(index) = alerts
            .iter()
            .position(|alert| weather::alert_key(alert) == id)
        else {
            return;
        };
        if index < 3
            && alerts.len() <= 4
            && let Some(desk) = &mut self.views[DESK]
        {
            desk.c.removed = Some((index, Instant::now()));
        }
        self.hidden.hide(&self.p, id);
        self.hidden.save();
        if let Some(panel) = &mut self.views[ALERT] {
            panel.form.pos = 0.;
        }
    }

    fn open_board(&mut self, target: &EventLoopWindowTarget<Msg>) {
        let mut snapshot = self.state.clone();
        snapshot["o"] = self.views[SETTINGS].as_ref().unwrap().form.draft.clone();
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

    fn open_date(&mut self, cmd: &str, target: &EventLoopWindowTarget<Msg>) {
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

    fn use_countdown(&mut self) {
        if let Some((date, note)) = self.views[CAL]
            .as_ref()
            .and_then(|v| v.form.calendar.chosen())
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

    fn toggle_clock(&mut self, i: usize, cmd: &str) {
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

    fn toggle_component(&mut self, id: &str, target: &EventLoopWindowTarget<Msg>) {
        if !components::tools::has_panel(id) {
            self.component_settings(id, target);
            return;
        }
        if grid::has(&self.p, id) && components::get(id).is_some() {
            let slot = detail(id);
            if self.views[slot].is_some() {
                self.close(slot)
            } else {
                self.tools[slot].open(id, &self.proxy);
                if id == "usb" {
                    self.samples.dispatch(&self.p, "usb:refresh");
                }
                self.panel(slot, target);
            }
        }
    }
}
