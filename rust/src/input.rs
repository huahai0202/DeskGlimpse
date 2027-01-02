//! Route native pointer and focus events. A consumed gesture must not also fire a click.
use super::*;
impl App {
    pub(super) fn input(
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

        let cmd: String = match event {
            WindowEvent::DroppedFile(path) => {
                let mut dest = None;
                if i == DESK {
                    if let Some((x, y)) = desktop::pointer() {
                        let rect = desktop::rect(&v.window);
                        let point = (
                            (x - rect.left) as f32 / c.dpi,
                            (y - rect.top) as f32 / c.dpi,
                        );
                        dest = ["stash", "launcher"].into_iter().find(|id| {
                            c.hits.iter().any(|h| {
                                h.cmd == format!("expand:{id}") && paint::inside(h.b, point)
                            })
                        });
                    }
                } else if i == detail("stash") {
                    dest = Some("stash")
                } else if i == detail("launcher") {
                    dest = Some("launcher")
                }
                if let Some(id) = dest
                    && grid::has(&self.p, id)
                {
                    self.tools[detail(id)].extra.add(id, vec![path]);
                    self.update();
                }
                return false;
            }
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
                if i == detail("launcher") {
                    self.tools[i].extra.sorting = None;
                    self.tools[i].extra.press = None;
                    self.render(i);
                }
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
                self.cursor_moved(i, position, target);
                return false;
            }
            WindowEvent::MouseWheel { delta, .. } if i >= DETAIL || i == CAL || i == DESK => {
                let Some(op) = self.scroll_component(i, delta) else {
                    return false;
                };
                op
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
                "preview".into()
            }
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Released,
                ..
            } if i == DESK => "menu".into(),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                let Some(op) = self.left_button(i, state) else {
                    return false;
                };
                op
            }
            _ => return false,
        };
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
    fn cursor_moved(
        &mut self,
        i: usize,
        position: PhysicalPosition<f64>,
        target: &EventLoopWindowTarget<Msg>,
    ) {
        let slider = if i == DESK { detail("brightness") } else { i };
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let old = c.hovered().cloned();
        c.mouse = (position.x as f32 / c.dpi, position.y as f32 / c.dpi);
        if i == detail("clipboard")
            && v.pressed.starts_with("clipdrag:")
            && let Some((x, y)) = self.tools[i].extra.press
            && (x - c.mouse.0).hypot(y - c.mouse.1) > 5.
            && desktop::held()
        {
            self.tools[i].extra.press = None;
            self.tools[i].drag_clip(&std::mem::take(&mut v.pressed), &self.proxy);
            self.render(i);
            return;
        }
        if i == detail("launcher")
            && let Some((x, y)) = self.tools[i].extra.press
            && let Some(index) = v
                .pressed
                .strip_prefix("extra:launcher:open:")
                .and_then(|s| s.parse().ok())
            && (self.tools[i].extra.sorting.is_some() || (x - c.mouse.0).hypot(y - c.mouse.1) > 5.)
            && desktop::held()
        {
            self.tools[i].extra.sorting = Some(index);
            v.window.set_cursor_icon(tao::window::CursorIcon::Grabbing);
            self.render(i);
            return;
        }
        if (i == DESK || i == detail("stash"))
            && let Some((x, y)) = self.tools[detail("stash")].extra.press
            && let Some(index) = v
                .pressed
                .strip_prefix("extra:stash:open:")
                .and_then(|s| s.parse().ok())
            && (x - c.mouse.0).hypot(y - c.mouse.1) > 5.
            && desktop::held()
        {
            v.pressed.clear();
            self.tools[detail("stash")].extra.press = None;
            self.tools[detail("stash")].extra.drag(index);
            self.render(i);
            return;
        }
        if i == CAL
            && let Some((x, y)) = v.calendar_press
        {
            if !desktop::held() {
                v.calendar_press = None;
            } else if (x - c.mouse.0).hypot(y - c.mouse.1) >= 5. {
                v.calendar_press = None;
                v.pressed.clear();
                let _ = v.window.drag_window();
                return;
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
            return;
        }
        if let Some(prefix) = ["grid:opacity:", "grid:bgOpacity:"]
            .into_iter()
            .find(|prefix| v.pressed.starts_with(*prefix))
        {
            if !desktop::held() {
                v.pressed.clear();
                return;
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
            return;
        } else if v.pressed.starts_with("tile:") {
            if !desktop::held() {
                v.pressed.clear();
                return;
            }
            if old.as_ref().map(|h| h.b) != c.hovered().map(|h| h.b) {
                self.render(i)
            }
            return;
        } else if (i == DESK || i >= DETAIL) && v.pressed.starts_with("level:") {
            if !desktop::held() {
                self.tools[slider].drag = None;
                v.pressed.clear();
                self.sync_sound(slider);
                return;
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
                    a.cmd == "drag" || a.cmd.starts_with("tile:") || a.cmd.starts_with("arrange:")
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
                return;
            }
        }
        self.render(i);
    }
    fn scroll_component(&mut self, i: usize, delta: MouseScrollDelta) -> Option<String> {
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let mut cmd = String::new();
        let amount = match delta {
            MouseScrollDelta::LineDelta(_, y) => calendar::detents(y, desktop::wheel_lines()),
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
            return None;
        } else if i >= DETAIL && components::panel_kind(&self.tools[i].active).is_list() {
            let action = grid::wheel(&mut self.tools[i].extra.wheel, amount);
            if let Some(op) = action.strip_prefix("page:") {
                cmd = format!("extra:{}:{op}", self.tools[i].active);
            }
        } else if i >= DETAIL {
            cmd = self.tools[i].wheel(amount).into();
        } else if i == DESK {
            if c.hovered().is_some_and(|h| h.cmd == "open_countdown") {
                let count = grid::countdowns(&self.p).len();
                if count > 1 {
                    match grid::wheel(&mut self.day_delta, amount) {
                        "page:prev" => self.day_offset = (self.day_offset + count - 1) % count,
                        "page:next" => self.day_offset = (self.day_offset + 1) % count,
                        _ => return None,
                    }
                    self.update();
                    return None;
                }
            }
            if self.audio_pages.multiple() && c.hovered().is_some_and(|h| h.cmd == "expand:Audio") {
                self.state["audioPage"] = json!(self.audio_pages.wheel(amount));
                self.render(DESK);
                return None;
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
                return None;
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
            return None;
        }
        Some(cmd)
    }
    fn left_button(&mut self, i: usize, state: ElementState) -> Option<String> {
        let v = self.views[i].as_mut()?;
        let c = &mut v.c;
        // Recheck the pointer on press. A stationary cursor may re-enter a layered window
        // without a CursorMoved event when a menu or another window closes.
        if c.mouse.0 < 0. {
            unsafe {
                use windows::Win32::{
                    Foundation::POINT, Graphics::Gdi::ScreenToClient,
                    UI::WindowsAndMessaging::GetCursorPos,
                };
                let mut p = POINT::default();
                if GetCursorPos(&mut p).is_ok() && ScreenToClient(hwnd(&v.window), &mut p).as_bool()
                {
                    c.mouse = (p.x as f32 / c.dpi, p.y as f32 / c.dpi)
                }
            }
        }
        let hit = c.hovered().cloned();
        let name = hit.as_ref().map(|a| a.cmd.as_str()).unwrap_or("");
        if i == CAL {
            v.calendar_press = (state == ElementState::Pressed
                && (c.mouse.1 < 53. || name.starts_with("day:") || name.starts_with("month:"))
                && name != "drag"
                && !name.starts_with("edit:"))
            .then_some(c.mouse);
        }
        if i == DESK && name == "disabled" && state == ElementState::Pressed {
            v.pressed.clear();
            return None;
        }
        match state {
            ElementState::Pressed => self.press(i, hit.as_ref()),
            _ => self.release(i, name),
        }
    }
    fn press(&mut self, i: usize, hit: Option<&Hit>) -> Option<String> {
        let name = hit.map_or("", |h| h.cmd.as_str());
        let slider = if i == DESK { detail("brightness") } else { i };
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let mut cmd = String::new();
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
                return None;
            }
        }
        v.pressed = name.into();
        if i == detail("clipboard") {
            self.tools[i].clip_press(name, c.mouse);
        }
        if i == detail("launcher") {
            self.tools[i].extra.press = name.starts_with("extra:launcher:open:").then_some(c.mouse);
            self.tools[i].extra.sorting = None;
        }
        if (i == DESK || i == detail("stash")) && name.starts_with("extra:stash:open:") {
            self.tools[detail("stash")].extra.press = Some(c.mouse);
        }
        if i == BOARD
            && let Some(id) = name.strip_prefix("arrange:")
            && let Some(h) = hit
        {
            v.board.start(&f.draft["o"], id, h.b, c.mouse);
            self.render(i);
            return None;
        }
        if (i == DESK || i >= DETAIL)
            && name.starts_with("level:")
            && let Some(h) = hit
        {
            self.tools[slider].slide(name, (c.mouse.0 - h.b[0]) / h.b[2]);
            self.sync_sound(slider);
            self.render(i);
            return None;
        }
        if name == "component:Media:seek"
            && let Some(b) = hit.map(|h| h.b)
        {
            c.scrub = Some(((c.mouse.0 - b[0]) / b[2]).clamp(0., 1.));
            self.render(i);
            return None;
        }
        if !f.popup.is_empty() && name.is_empty() {
            f.popup.clear();
            self.render(i);
            return None;
        }
        let edited = f.commit().is_some();
        if let Some(k) = name.strip_prefix("edit:") {
            f.input(
                &v.window,
                k,
                if k == "new_memo" || k == "memo" {
                    [20., c.h - 46., c.w - 119., 32.]
                } else {
                    hit?.b
                },
                &c.font,
            )
        }
        if edited && i == CAL {
            self.update();
            self.render(CAL);
            return None;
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
        Some(cmd)
    }
    fn release(&mut self, i: usize, name: &str) -> Option<String> {
        let slider = if i == DESK { detail("brightness") } else { i };
        let v = self.views[i].as_mut().unwrap();
        let f = &mut v.form;
        let c = &mut v.c;
        let mut cmd = String::new();
        if i == detail("launcher") && self.tools[i].extra.sorting.is_some() {
            v.pressed.clear();
            self.tools[i].extra.press = None;
            self.tools[i].extra.drop_launcher(c.mouse);
            v.window.set_cursor_icon(tao::window::CursorIcon::Default);
            self.update();
            return None;
        } else if (i == DESK || i >= DETAIL) && v.pressed.starts_with("level:") {
            v.pressed.clear();
            self.tools[slider].release(&self.proxy);
            self.sync_sound(slider);
            self.render(i);
            return None;
        } else if i == BOARD && v.pressed.starts_with("arrange:") {
            v.pressed.clear();
            v.board.track(&mut f.draft["o"], c);
            if let Some(id) = v.board.drop_at(&mut f.draft["o"], c) {
                f.tile = id;
            }
            v.window.set_cursor_icon(tao::window::CursorIcon::Grab);
            self.render(i);
            return None;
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
                    // A layout refresh can invalidate a drag before the button is released.
                    let ids = grid::ids(&f.draft);
                    let source = ids.get(from)?.as_str()?;
                    let dest = ids.get(to)?.as_str()?.to_owned();
                    f.tile = source.into();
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
        Some(cmd)
    }
}
