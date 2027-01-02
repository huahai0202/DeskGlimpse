//! Window lifetime, positioning and redraw coordination across panels.
use super::*;
impl App {
    pub(super) fn panel(&mut self, i: usize, target: &EventLoopWindowTarget<Msg>) {
        if i == SETTINGS
            && let Some(board) = &self.views[BOARD]
        {
            board.show();
            return;
        }
        if self.views[i].is_none() {
            let mut panel = Panel::new(i, target, if i == BOARD { &self.p } else { &self.saved });
            if i == SETTINGS && !self.state.is_null() {
                grid::init_pages(&mut panel.form.draft, &self.state);
            }
            if i == CAL {
                panel.form.calendar.load_local();
            }
            self.views[i] = Some(panel)
        } else if i == SETTINGS {
            self.views[i].as_ref().unwrap().show()
        } else if i == ALERT {
            self.views[i].as_mut().unwrap().form.pos = 0.
        }
    }
    pub(super) fn render(&mut self, i: usize) {
        if i == SETTINGS && self.views[BOARD].is_some() {
            return;
        }
        // Place new panels beside existing windows when there is space.
        let avoid = if (i >= DETAIL || matches!(i, CAL | ALERT))
            && self.views[i].as_ref().is_some_and(|v| !v.shown)
        {
            [CAL, ALERT]
                .into_iter()
                .chain(DETAIL..PANEL_COUNT)
                .filter(|&j| j != i)
                .filter_map(|j| {
                    self.views[j]
                        .as_ref()
                        .filter(|v| v.shown)
                        .map(|v| desktop::rect(&v.window))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let (desk, rest) = self.views.split_at_mut(1);
        let (view, parent) = if i == DESK {
            (&mut desk[0], None)
        } else {
            (&mut rest[i - 1], desk[0].as_ref().map(|v| &v.window))
        };
        let Some(v) = view else { return };
        if v.window.is_minimized() || i == DESK && !self.visible && v.shown {
            return;
        }
        let frame = if self.p["Motion"] == true {
            self.frame
        } else {
            0
        };
        if i == DESK || i == SETTINGS && matches!(v.form.tab, 0 | 4) {
            if self.media["title"].is_null() {
                v.c.forget_track();
            }
            v.c.lyrics = self.lyrics.clone();
            v.c.speed = self.p["Speed"].as_f64().unwrap_or(100.) as f32 / 100.;
            v.c.motion = self.p["Motion"] == true;
            v.c.set_cover(self.cover.as_ref());
        }
        v.c.set_theme(&self.p);
        match v.draw(
            i,
            &self.state,
            frame,
            parent.map(|w| (w, avoid.as_slice())),
            desktop::screen(&self.screens, &self.p),
            &self.tools[i],
        ) {
            Ok(size) if i == DESK => {
                if size != self.size && self.p["Tone"] == "自动" {
                    self.due.remove("tone");
                }
                self.frames = self.frames.wrapping_add(1);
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
    pub(super) fn desk(&self) -> &Window {
        &self.views[0].as_ref().unwrap().window
    }
    pub(super) fn close(&mut self, i: usize) {
        if i >= DETAIL {
            self.tools[i].close();
        }
        if i == SETTINGS {
            self.views[BOARD] = None;
            if self.views[CAL]
                .as_ref()
                .is_some_and(|v| v.form.calendar.picking)
            {
                self.views[CAL] = None;
            }
            self.edit += 1;
            self.busy.remove("preview");
            self.p = self.saved.clone();
            self.preview = Weather::default();
            self.due.remove("tone");
            self.due.remove("audio");
            self.due.remove("media");
        }
        if i == ALERT {
            self.selected = None
        }
        self.views[i] = None;
    }
    pub(super) fn place(&self) {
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
    pub(super) fn move_desktop(&mut self, finish: bool) {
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
            } else {
                // Only move the desktop.
                let mut moved = self.saved.clone();
                for key in ["Screen", "Anchor", "OffsetX", "OffsetY"] {
                    moved[key] = self.p[key].clone()
                }
                if config::save(&moved).is_ok() {
                    self.saved = moved
                }
            }
            self.update();
            self.place()
        }
    }
}
