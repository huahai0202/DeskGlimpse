//! Coordinate periodic work, animation deadlines and replies from background workers.
use super::*;
pub(super) struct Runtime {
    animation_start: Instant,
    next_frame: Instant,
    maintenance: Instant,
    sync_due: Instant,
    minute: i64,
    clock_tick: i64,
    stats: stats::Monitor,
    // Windows can briefly report no session between tracks.
    gap_check: Option<Instant>,
    gap_start: Option<Instant>,
}
impl Runtime {
    pub(super) fn new() -> Self {
        let start = Instant::now();
        Self {
            animation_start: start,
            next_frame: start,
            maintenance: start,
            sync_due: start,
            minute: now() / 60,
            clock_tick: 0,
            stats: stats::Monitor::default(),
            gap_check: None,
            gap_start: None,
        }
    }
    pub(super) fn wake(&mut self, app: &mut App) -> Instant {
        let time = Instant::now();
        if time >= self.maintenance {
            self.maintain(app, time);
        }
        if app.drag.is_some() && !desktop::held() {
            app.move_desktop(true)
        }
        let motion = app.p["Motion"] == true;
        let animated = motion && app.components_animated();
        let mut wake = self.maintenance;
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
            if time >= self.sync_due {
                components::clock::sync();
                self.sync_due = time + Duration::from_secs(1800);
            }
            let ms = components::clock::millis();
            let period = if app.p["ClockSeconds"] == true {
                1000
            } else {
                60000
            };
            let tick = ms / period;
            if tick != self.clock_tick {
                self.clock_tick = tick;
                app.render(DESK);
            }
            wake = wake.min(Instant::now() + Duration::from_millis((period - ms % period) as u64));
        }
        if let Some(check) = self.gap_check {
            if time >= check {
                self.gap_check = None;
                app.due.remove("media");
                app.refresh(false);
            } else {
                wake = wake.min(check);
            }
        }
        self.animate(app, time, animated, wake)
    }
    fn maintain(&mut self, app: &mut App, time: Instant) {
        self.maintenance = time + Duration::from_secs(1);
        capture::expire();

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
        }
        if let Some(v) = app.views[SETTINGS].as_mut()
            && v.form.tab == 3
            && !v.window.is_minimized()
        {
            v.form.stats = self.stats.sample(app.frames);
            app.render(SETTINGS);
        } else {
            self.stats = Default::default();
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
        if app.visible && app.lyric_retry.is_some_and(|t| time >= t) && app.media["playing"] == true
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
        if self.minute != now() / 60 || changed || !app.views[0].as_ref().unwrap().shown {
            self.minute = now() / 60;
            if changed && let Some(v) = app.views[CAL].as_mut() {
                v.shown = false;
            }
            app.update();
            if app.visible {
                app.render(DESK)
            }
        }
    }
    fn animate(
        &mut self,
        app: &mut App,
        time: Instant,
        animated: bool,
        mut wake: Instant,
    ) -> Instant {
        let mut interval = Duration::from_secs(1);
        let mut dirty = [false; PANEL_COUNT];
        for (i, view) in app.views.iter().enumerate() {
            let Some(v) = view else { continue };
            if (i == DESK && !app.visible) || v.window.is_minimized() {
                continue;
            }
            let transition = v.entering || v.form.animating() || v.c.transitioning;
            let looping = animated && (i == DESK || i == SETTINGS && matches!(v.form.tab, 0 | 4));
            if transition || looping {
                let period = if (matches!(i, CAL | BOARD) || v.c.page_slide.is_some()) && transition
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
            if self.next_frame > time + interval {
                self.next_frame = time + interval
            }
            if time >= self.next_frame {
                let next = (self.animation_start.elapsed().as_millis()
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
                self.next_frame = time + interval;
            }
            wake = wake.min(self.next_frame)
        } else {
            self.next_frame = time
        }
        wake
    }
    pub(super) fn receive(
        &mut self,
        app: &mut App,
        msg: Msg,
        target: &EventLoopWindowTarget<Msg>,
        control: &mut ControlFlow,
    ) {
        match msg {
            Msg::FileIcon(path, icon) => {
                if components::extras::icons::receive(path, icon) {
                    for i in [DESK, detail("stash"), detail("launcher")] {
                        if app.views[i].is_some() {
                            app.render(i);
                        }
                    }
                }
                return;
            }
            Msg::Picked(value) => app.tools[detail("picker")].extra.picked(value),
            Msg::AudioPanel(i, serial, v) => {
                if !app.tools[i].audio_reply(serial, v) {
                    return;
                }
                app.sync_sound(i);
                app.render(i);
                return;
            }
            Msg::ClipDrag(serial, data) => {
                let i = detail("clipboard");
                app.tools[i].finish_clip_drag(serial, data);
                app.render(i);
                return;
            }
            Msg::Clipboard(serial, data, images) => {
                if !app.tools[detail("clipboard")].receive_clipboard(serial, data, images) {
                    return;
                }
            }
            Msg::Brightness(serial, data) => {
                app.tools[detail("brightness")].receive_brightness(serial, data);
            }
            Msg::Samples(g, data) => {
                if g != app.samples.generation {
                    return;
                }
                let focus_changed = app.samples.values["focus"] != data["focus"];
                app.samples.values = data;
                app.state["samples"] = app.component_samples();
                for id in ["screenTime", "usb", "language"] {
                    if app.views[detail(id)].is_some() {
                        app.render(detail(id));
                    }
                }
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
            Msg::Key(k) => return Self::key(app, k, target, control),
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
                    let deadline = *self.gap_start.get_or_insert(time) + Duration::from_millis(260);
                    if time < deadline {
                        self.gap_check = Some(deadline.min(time + Duration::from_millis(85)));
                        return;
                    }
                }
                self.gap_check = None;
                self.gap_start = None;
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
    fn key(
        app: &mut App,
        k: usize,
        target: &EventLoopWindowTarget<Msg>,
        control: &mut ControlFlow,
    ) {
        if app.shots.key(k) {
            return;
        }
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
            v.window.is_focused() || v.form.edit.as_ref().is_some_and(|e| e.focused())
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
            if i == CAL && f.calendar.event_name.is_some() && matches!(k, 27 | 13 | 83) {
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
                    let cmd = format!("{}:{field}", if k == 38 { "inc" } else { "dec" });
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
        app.update();
    }
}
