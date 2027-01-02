//! Construction and drawing of a single window.
use super::*;
impl Panel {
    pub(super) fn new(i: usize, target: &EventLoopWindowTarget<Msg>, p: &V) -> Self {
        let settings = i == SETTINGS;
        let a = desktop::screen(&desktop::screens(), p).work;
        let mut b = WindowBuilder::new()
            .with_title(if i >= DETAIL {
                format!(
                    "DeskGlimpse · {}",
                    grid::name(components::CATALOG[i - DETAIL].id)
                )
            } else {
                [
                    "DeskGlimpse",
                    "DeskGlimpse 设置",
                    "气象预警",
                    "月历",
                    "快捷菜单",
                    "DeskGlimpse · 桌面整理",
                ][i]
                    .to_owned()
            })
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_focused(false)
            .with_visible(false)
            .with_resizable(settings)
            .with_skip_taskbar(!settings && i != BOARD)
            .with_focusable(i != DESK)
            .with_inner_size(if settings {
                LogicalSize::new(792., 646.)
            } else if i == MENU {
                LogicalSize::new(152., 94.)
            } else {
                LogicalSize::new(414., 164.)
            });
        if settings {
            b = b.with_min_inner_size(LogicalSize::new(440., 348.))
        }
        use tao::platform::windows::IconExtWindows;
        let window = b
            .with_window_icon(tao::window::Icon::from_resource(1, None).ok())
            .build(target)
            .expect("Window");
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
        if i == BOARD {
            window.set_outer_position(PhysicalPosition::new(a.left, a.top));
            window.set_inner_size(tao::dpi::PhysicalSize::new(
                (a.right - a.left) as u32,
                (a.bottom - a.top) as u32,
            ));
        }
        paint::layered(&window);
        if settings || i == DESK {
            paint::watch_window(&window);
        }
        Self {
            window,
            board: Default::default(),
            c: Canvas::new().expect("Direct2D"),
            form: if settings {
                Form::new(p)
            } else {
                Form::default()
            },
            calendar_press: None,
            pressed: String::new(),
            click: None,
            pinned: false,
            shown: false,
            opened: Instant::now(),
            entering: true,
            last_size: (0., 0.),
        }
    }
    pub(super) fn show(&self) {
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.set_focus();
        paint::layered(&self.window)
    }
    pub(super) fn draw(
        &mut self,
        i: usize,
        data: &V,
        frame: usize,
        parent: Option<(&Window, &[desktop::Rect])>,
        monitor: &desktop::Screen,
        tools: &components::tools::Tools,
    ) -> windows::core::Result<(f64, f64)> {
        let win = &self.window;
        let c = &mut self.c;
        let area = monitor.work;
        let dpi = win.scale_factor();
        let aw = (area.right - area.left) as f32 / dpi as f32 - 14.;
        let ah = (area.bottom - area.top) as f32 / dpi as f32 - 12.;
        if !self.shown && (matches!(i, ALERT | CAL) || i >= DETAIL) {
            let (w, h) = if i == CAL {
                calendar::panel_size(aw, ah)
            } else {
                (396f32.min(aw), 380f32.min(ah))
            };
            desktop::position(win, w as _, h as _, parent, monitor, &data["o"])
        }
        let f = &mut self.form;
        let t = if i == DESK && data["o"]["Motion"] == true {
            (self.opened.elapsed().as_secs_f32()
                * data["o"]["Speed"].as_f64().unwrap_or(100.) as f32
                / 18.)
                .min(1.)
        } else {
            1.
        };
        self.entering = t < 1.;
        c.opacity = (255. - 180. * (1. - t).powi(3)) as u8;
        for _ in 0..5 {
            c.begin(win)?;
            c.font = paint::selected_font(&data["o"]);
            let mut size = (c.w, c.h);
            match i {
                DESK => {
                    let (w, h, scale) = ui::dimensions(data);
                    let z = scale
                        .min((aw - 18.) / w)
                        .min((ah - 14.) / (h + ui::weather_reserve(data)));

                    c.tr = [9., 7., z];
                    c.fill([0., 0., w, h], 0., 0x01000000);
                    let height = ui::widget(c, data, frame, false);
                    // Keep a stable HWND while rows slide up. Resize once after the transition.
                    let height = if self.shown
                        && c.transitioning
                        && (self.last_size.0 - w as f64 * z as f64 - 18.).abs() < 0.05
                    {
                        let stable = height.max((self.last_size.1 as f32 - 14.) / z);
                        if c.page_slide.is_some() {
                            stable.max(h + ui::weather_reserve(data))
                        } else {
                            stable
                        }
                    } else {
                        height
                    };
                    size = (w * z + 18., height * z + 14.);
                    c.tr = [0., 0., 1.];
                    c.font = paint::selected_font(&data["o"]);
                    c.shadow = 0;
                }
                SETTINGS => f.draw(c, data, frame),
                DETAIL.. => size = tools.panel(c, data, self.pinned),
                MENU => ui::menu(c),
                BOARD => {
                    grid::overview(c, &f.draft, &mut self.board);
                }
                CAL => {
                    let opts = &data["o"];
                    f.calendar.countdown = grid::countdowns(opts);
                    size = calendar::panel_size(aw, ah);
                    calendar::draw(
                        c,
                        &mut f.calendar,
                        data["o"]["Motion"] == true,
                        data["o"]["Speed"].as_f64().unwrap_or(100.) as f32 / 100.,
                        &data["o"],
                        self.pinned,
                    );
                }
                _ => {
                    let total = ui::alert(c, data, f.pos);
                    size = (396f32.min(aw), total.clamp(150., 560.).min(ah));
                    f.max = (total - size.1).max(0.)
                }
            }
            if i == DESK {
                c.desktop_button_feedback(&self.pressed);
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
            if !matches!(i, SETTINGS | MENU | BOARD)
                && ((w * dpi).ceil() as u32 != actual.width
                    || (h * dpi).ceil() as u32 != actual.height
                    || i == DESK && !self.shown)
            {
                if self.shown && i != DESK {
                    desktop::resize_panel(win, w, h);
                } else {
                    desktop::position(win, w, h, parent, monitor, &data["o"]);
                }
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
                    win.set_focus();
                    if matches!(i, MENU | BOARD) {
                        desktop::activate(win);
                    }
                }
                paint::layered(win);
                continue;
            }
            self.last_size = (w, h);
            return Ok((w, h));
        }
        Ok((c.w as _, c.h as _))
    }
}
