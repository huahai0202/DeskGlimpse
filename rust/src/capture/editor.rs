use super::output;
use crate::{Msg, V, desktop, paint::*, ui::button};
use image::RgbaImage;
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::EventLoopWindowTarget,
    platform::windows::WindowBuilderExtWindows,
    window::{CursorIcon, Window, WindowBuilder},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Direct2D::ID2D1Bitmap,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

type Pt = [f32; 2];
const COLORS: [u32; 4] = [0xffff5353, 0xffffcf48, 0xff40abff, 0xffffffff];
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Pen,
    Rect,
    Arrow,
    Text,
}
struct Mark {
    tool: Tool,
    color: u32,
    width: f32,
    points: Vec<Pt>,
    text: Option<crate::clip_history::Thumbnail>,
}
impl Mark {
    fn extend(&mut self, p: Pt) {
        if self.tool != Tool::Pen {
            self.points.truncate(1);
        }
        if self.points.last() != Some(&p) {
            self.points.push(p)
        }
    }
    fn segments(&self, mut line: impl FnMut(Pt, Pt)) {
        let a = self.points[0];
        let b = *self.points.last().unwrap();
        if self.points.len() == 1 {
            line(a, a);
            return;
        }
        match self.tool {
            Tool::Text => {}
            Tool::Pen => {
                for pair in self.points.windows(2) {
                    line(pair[0], pair[1]);
                }
            }
            Tool::Rect => {
                let p = [a[0], b[1]];
                let q = [b[0], a[1]];
                line(a, p);
                line(p, b);
                line(b, q);
                line(q, a);
            }
            Tool::Arrow => {
                line(a, b);
                let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
                let length = dx.hypot(dy).max(1.);
                let scale = (self.width * 5.).min(length * 0.6) / length;
                for s in [-0.52, 0.52] {
                    line(
                        b,
                        [b[0] + (dx - s * dy) * scale, b[1] + (dy + s * dx) * scale],
                    );
                }
            }
        }
    }
    fn raster(&self, img: &mut RgbaImage) {
        if let Some(t) = &self.text {
            let [x, y] = self.points[0].map(|p| p.round() as u32);
            for (j, row) in t.pixels.chunks_exact(4 * t.w as usize).enumerate() {
                for (i, src) in row.as_chunks::<4>().0.iter().enumerate() {
                    if let Some(dst) = img.get_pixel_mut_checked(x + i as u32, y + j as u32) {
                        for k in 0..3 {
                            dst[k] = src[k] + ((255 - src[3]) as u16 * dst[k] as u16 / 255) as u8;
                        }
                    }
                }
            }
            return;
        }
        let [_, r, g, b] = self.color.to_be_bytes();
        let radius = (self.width * 0.5).max(0.65);
        // Cover each pixel by its distance to the segment instead of stamping integer dots.
        self.segments(|a, end| {
            let dx = end[0] - a[0];
            let dy = end[1] - a[1];
            let len2 = dx * dx + dy * dy;
            let pad = radius + 0.5;
            let y0 = (a[1].min(end[1]) - pad).floor().max(0.) as u32;
            let y1 = ((a[1].max(end[1]) + pad).ceil() as u32).min(img.height());
            for y in y0..y1 {
                let py = y as f32 + 0.5;
                let projection = |yy: f32| a[0] + dx * ((yy - a[1]) / dy).clamp(0., 1.);
                let (left, right) = if dy.abs() < 0.0001 {
                    (a[0], end[0])
                } else {
                    (projection(py - pad), projection(py + pad))
                };
                let x0 = (left.min(right) - pad).floor().max(0.) as u32;
                let x1 = ((left.max(right) + pad).ceil() as u32).min(img.width());
                for x in x0..x1 {
                    let px = x as f32 + 0.5;
                    let t =
                        (((px - a[0]) * dx + (py - a[1]) * dy) / len2.max(0.0001)).clamp(0., 1.);
                    let dist = (px - a[0] - t * dx).hypot(py - a[1] - t * dy);
                    let coverage = (pad - dist).clamp(0., 1.);
                    if coverage > 0. {
                        let p = img.get_pixel_mut(x, y);
                        for (k, value) in [b, g, r].into_iter().enumerate() {
                            p[k] = (p[k] as f32 * (1. - coverage) + value as f32 * coverage).round()
                                as u8;
                        }
                    }
                }
            }
        });
    }
}
fn bounds(a: Pt, b: Pt) -> Box4 {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        (a[0] - b[0]).abs(),
        (a[1] - b[1]).abs(),
    ]
}
fn fit([x, y, w, h]: Box4, img: &RgbaImage) -> Box4 {
    let z = (w / img.width() as f32).min(h / img.height() as f32);
    let (iw, ih) = (img.width() as f32 * z, img.height() as f32 * z);
    [x + (w - iw) / 2., y + (h - ih) / 2., iw, ih]
}
fn pixel([x, y, w, h]: Box4, (px, py): (f32, f32), img: &RgbaImage) -> Pt {
    [
        ((px - x) * img.width() as f32 / w).clamp(0., img.width() as f32 - 1.),
        ((py - y) * img.height() as f32 / h).clamp(0., img.height() as f32 - 1.),
    ]
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmFlush() -> i32;
    fn DwmGetWindowAttribute(window: HWND, attr: u32, ptr: *mut std::ffi::c_void, len: u32) -> i32;
}
// Enumerate before creating the full-screen picker. Preserve front-to-back order.
fn window_frames(origin: [i32; 2], size: [i32; 2]) -> Vec<Box4> {
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> windows::core::BOOL {
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || hwnd == GetShellWindow()
                || style & WS_EX_TRANSPARENT.0 != 0
            {
                return true.into();
            }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(hwnd, 14, (&raw mut cloaked).cast(), 4);
            if cloaked != 0 {
                return true.into();
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(hwnd, 9, (&raw mut r).cast(), size_of::<RECT>() as u32) < 0
                && GetWindowRect(hwnd, &mut r).is_err()
            {
                return true.into();
            }
            let frames = &mut *(param.0 as *mut Vec<RECT>);
            frames.push(r);
            true.into()
        }
    }
    let mut frames = Vec::<RECT>::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM((&raw mut frames) as isize));
    }
    frames
        .into_iter()
        .filter_map(|r| {
            let x = (r.left - origin[0]).max(0);
            let y = (r.top - origin[1]).max(0);
            let w = (r.right - origin[0]).min(size[0]) - x;
            let h = (r.bottom - origin[1]).min(size[1]) - y;
            (w >= 32 && h >= 24).then_some([x as f32, y as f32, w as f32, h as f32])
        })
        .collect()
}
fn selection(frames: &[Box4], start: Option<Pt>, mouse: Pt, dpi: f32) -> Option<Box4> {
    let a = start.unwrap_or(mouse);
    if (mouse[0] - a[0]).hypot(mouse[1] - a[1]) >= 4. {
        return Some(bounds(a, mouse).map(|v| v * dpi));
    }
    frames
        .iter()
        .copied()
        .find(|b| inside(*b, (a[0] * dpi, a[1] * dpi)))
}
pub struct Shot {
    typing: Option<(crate::form::Edit, Pt)>,
    offset: i32,
    pub window: Window,
    font: String,
    c: Canvas,
    image: RgbaImage,
    bitmap: ID2D1Bitmap,
    reduced: Option<(u32, u32, ID2D1Bitmap)>,
    large: bool,
    frames: Vec<Box4>,
    selecting: bool,
    editing: bool,
    tool: Tool,
    color: usize,
    area: Box4,
    pressed: String,
    start: Option<Pt>,
    marks: Vec<Mark>,
    redo: Vec<Mark>,
    current: Option<Mark>,
    note: &'static str,
}
#[derive(Default)]
pub struct Shots(Vec<Shot>);
impl Shots {
    pub fn begin(&mut self, target: &EventLoopWindowTarget<Msg>, opts: &V) {
        if self.0.iter().any(|s| s.selecting) {
            return;
        }
        for shot in &mut self.0 {
            shot.finish_text(true);
            shot.window.set_visible(false);
        }
        unsafe {
            let _ = DwmFlush();
        }
        if let Some(mut shot) = Shot::start(target, opts) {
            shot.offset = (self.0.len() % 8) as i32 * 32;
            self.0.push(shot);
        } else {
            self.show_previews();
            super::start(false)
        }
    }
    fn show_previews(&self) {
        for s in &self.0 {
            if !s.window.is_visible() {
                s.window.set_visible(true);
                layered(&s.window);
                s.window.request_redraw();
            }
        }
        if let Some(s) = self.0.last() {
            s.focus();
        }
    }
    pub fn contains(&self, id: tao::window::WindowId) -> bool {
        self.0.iter().any(|s| s.window.id() == id)
    }
    pub fn key(&mut self, k: usize) -> bool {
        let Some(s) = self.0.iter().find(|s| {
            s.typing.as_ref().is_some_and(|(edit, _)| edit.focused()) || s.window.is_focused()
        }) else {
            return false;
        };
        self.dispatch(s.window.id(), |s| s.key(k));
        true
    }
    pub fn dispatch(&mut self, id: tao::window::WindowId, run: impl FnOnce(&mut Shot) -> bool) {
        let Some(i) = self.0.iter().position(|s| s.window.id() == id) else {
            return;
        };
        let selecting = self.0[i].selecting;
        let close = run(&mut self.0[i]);
        let done = selecting && (close || !self.0[i].selecting);
        if close {
            self.0.remove(i);
        }
        if done && !cfg!(test) {
            self.show_previews()
        }
    }
}
impl Shot {
    fn start(target: &EventLoopWindowTarget<Msg>, opts: &V) -> Option<Self> {
        let [x, y, w, h] = unsafe {
            [
                SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN,
                SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN,
            ]
            .map(|i| GetSystemMetrics(i))
        };
        if w < 2 || h < 2 || w > 16384 || h > 16384 || w as i64 * h as i64 > 36_000_000 {
            return None;
        }
        let frames = window_frames([x, y], [w, h]);
        let img = screen_pixels(x, y, w, h).ok()?;
        let mut s = Self::create(target, opts, img)?;
        s.frames = frames;
        s.window.set_outer_position(PhysicalPosition::new(x, y));
        s.window
            .set_inner_size(PhysicalSize::new(w as u32, h as u32));
        s.window.set_cursor_icon(CursorIcon::Crosshair);
        if let Some((mx, my)) = desktop::pointer() {
            let dpi = s.window.scale_factor() as f32;
            s.c.mouse = ((mx - x) as f32 / dpi, (my - y) as f32 / dpi);
        }
        s.draw().ok()?;
        s.focus();
        Some(s)
    }
    fn create(target: &EventLoopWindowTarget<Msg>, opts: &V, img: RgbaImage) -> Option<Self> {
        let window = WindowBuilder::new()
            .with_title("DeskGlimpse · 截图")
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_always_on_top(true)
            .build(target)
            .ok()?;
        layered(&window);
        let mut c = Canvas::new().ok()?;
        let font = selected_font(opts);
        c.set_theme(opts);
        let bitmap = c.snapshot(&img).ok()?;
        Some(Self {
            typing: None,
            offset: 0,
            window,
            font,
            c,
            image: img,
            bitmap,
            reduced: None,
            large: false,
            frames: vec![],
            selecting: true,
            editing: false,
            tool: Tool::Arrow,
            color: 0,
            area: [0.; 4],
            pressed: String::new(),
            start: None,
            marks: vec![],
            redo: vec![],
            current: None,
            note: "",
        })
    }
    fn focus(&self) {
        self.window.set_visible(true);
        self.window.set_focus();
        layered(&self.window);
    }
    fn resize(&mut self) {
        let screens = desktop::screens();
        let r = desktop::rect(&self.window);
        let (x, y) = desktop::pointer().unwrap_or((r.left, r.top));
        let Some(screen) = screens
            .iter()
            .find(|s| {
                let b = s.bounds;
                x >= b.left && x < b.right && y >= b.top && y < b.bottom
            })
            .or_else(|| screens.first())
        else {
            return;
        };
        let b = screen.work;
        let dpi = self.window.scale_factor() as f32;
        let aw = (b.right - b.left - 24) as f32 / dpi;
        let ah = (b.bottom - b.top - 24) as f32 / dpi;
        let ratio = self.image.width() as f32 / self.image.height() as f32;
        let (w, h) = if self.editing {
            let width = (self.image.width() as f32 / dpi + 28.)
                .clamp(570., 1120.)
                .min(aw);
            (width, ((width - 28.) / ratio).clamp(116., 720.) + 157.)
        } else {
            let max_h = (ah - 49.)
                .min(if self.large { ah * 0.88 } else { 405. })
                .max(1.);
            let max_w = if self.large {
                (aw * 0.9).min((self.image.width() as f32 / dpi).max(740.))
            } else {
                430.
            };
            let width = (ratio * max_h).min(max_w).max(206.).min(aw - 8.);
            (width + 8., (width / ratio).min(max_h).max(60.) + 49.)
        };
        let (w, h) = ((w * dpi).round() as i32, (h.min(ah) * dpi).round() as i32);
        let (x, y) = if self.editing || self.large {
            ((b.left + b.right - w) / 2, (b.top + b.bottom - h) / 2)
        } else {
            (
                (b.right - w - 14 - self.offset).max(b.left),
                (b.bottom - h - 14 - self.offset).max(b.top),
            )
        };
        self.window.set_outer_position(PhysicalPosition::new(x, y));
        self.window
            .set_inner_size(PhysicalSize::new(w.max(1) as u32, h.max(1) as u32));
        self.window.set_cursor_icon(CursorIcon::Default);
    }
    fn crop(&mut self, a: Pt, b: Pt) -> bool {
        let [x, y, w, h] = bounds(a, b).map(|v| v.round() as u32);
        let w = w.min(self.image.width().saturating_sub(x));
        let h = h.min(self.image.height().saturating_sub(y));
        if w < 3 || h < 3 {
            return false;
        }
        let img = image::imageops::crop_imm(&self.image, x, y, w, h).to_image();
        let Ok(bitmap) = self.c.snapshot(&img) else {
            return true;
        };
        self.bitmap = bitmap;
        self.reduced = None;
        self.image = img;
        self.selecting = false;
        self.resize();
        self.note = if !cfg!(test) && output::copy(hwnd(&self.window), &self.image) {
            "已复制 · 拖动图片发送"
        } else {
            "复制失败，请重试"
        };
        false
    }
    fn result(&self) -> RgbaImage {
        let mut img = self.image.clone();
        for m in &self.marks {
            m.raster(&mut img);
        }
        img
    }
    pub fn draw(&mut self) -> windows::core::Result<()> {
        let c = &mut self.c;
        c.begin(&self.window)?;
        c.font.clone_from(&self.font);
        let (w, h) = (c.w, c.h);
        if self.selecting {
            c.draw_snapshot([0., 0., w, h], &self.bitmap);
            let selected = selection(&self.frames, self.start, [c.mouse.0, c.mouse.1], c.dpi);
            let [x, y, ww, hh] = selected.unwrap_or([0.; 4]).map(|v| v / c.dpi);
            for r in [
                [0., 0., w, y],
                [0., y + hh, w, h - y - hh],
                [0., y, x, hh],
                [x + ww, y, w - x - ww, hh],
            ] {
                if r[2] > 0. && r[3] > 0. {
                    c.fill(r, 0., 0x72040c15);
                }
            }
            if selected.is_some() {
                c.boxed([x, y, ww, hh], 0., 0, ACC);
            }
            let text = if self.start.is_some() {
                format!(
                    "{} × {} px",
                    (ww * c.dpi).round() as u32,
                    (hh * c.dpi).round() as u32
                )
            } else {
                if selected.is_some() {
                    "单击截窗口   ·   拖动框选   ·   Esc 取消"
                } else {
                    "拖动框选截图   ·   右键或 Esc 取消"
                }
                .to_owned()
            };
            let width = if self.start.is_some() { 152. } else { 302. };
            let x = (c.mouse.0 + 16.).clamp(0., (w - width).max(0.));
            let y = if c.mouse.1 + 60. > h {
                c.mouse.1 - 48.
            } else {
                c.mouse.1 + 18.
            };
            let b = [x, y, width, 32.];
            c.fill(b, 9., 0xf0142030);
            c.text(b, &text, 12., WHITE, true, 0);
        } else {
            let area = if self.editing {
                c.boxed([1., 1., w - 2., h - 2.], 14., 0xfd142131, 0x44ffffff);
                c.hit([0., 0., w, 43.], "move");
                c.icon([15., 13., 17., 17.], '\u{e722}', ACC);
                c.text([40., 4., 95., 35.], "截图标注", 14., WHITE, true, -1);
                c.text(
                    [125., 4., w - 175., 35.],
                    &format!("{} × {}", self.image.width(), self.image.height()),
                    12.,
                    MUTED,
                    false,
                    1,
                );
                let close = [w - 40., 6., 30., 30.];
                if inside(close, c.mouse) {
                    c.fill(close, 8., 0x30ffffff);
                }
                c.icon([w - 32., 14., 14., 14.], '\u{e711}', WHITE);
                c.hit(close, "close");
                [14., 44., w - 28., (h - 157.).max(1.)]
            } else {
                c.boxed([0.5, 0.5, w - 1., h - 1.], 10., 0xfd152231, 0x50ffffff);
                c.hit([0., 0., w, 45.], "move");
                let wide = w >= 376.;
                let compact = w < 290.;
                let mut right = w - 7.;
                let mut desc = None;
                for (cmd, glyph, label, show) in [
                    ("close", '\u{e711}', "关闭", false),
                    ("copy", '\u{e8c8}', "复制", !compact),
                    ("save", '\u{e74e}', "另存", wide),
                    ("edit", '\u{e70f}', "标注", wide),
                    (
                        "zoom",
                        if self.large { '\u{e73f}' } else { '\u{e740}' },
                        if self.large { "缩小" } else { "放大" },
                        false,
                    ),
                ] {
                    let width = if show { 64. } else { 30. };
                    right -= width;
                    let b = [right, 7., width, 31.];
                    let hot = inside(b, c.mouse);
                    if hot && !show {
                        desc = Some(label);
                    }
                    let primary = cmd == "copy";
                    if primary || hot {
                        c.fill(
                            b,
                            8.,
                            if primary {
                                if hot { 0xffc8e8ff } else { ACC }
                            } else if cmd == "close" {
                                0x55e65058
                            } else {
                                0x20ffffff
                            },
                        );
                    }
                    let ink = if primary {
                        INK
                    } else if cmd == "close" {
                        MUTED
                    } else {
                        WHITE
                    };
                    c.icon(
                        [right + if show { 9. } else { 7.5 }, 15., 15., 15.],
                        glyph,
                        ink,
                    );
                    if show {
                        c.text([right + 27., 7., 33., 31.], label, 12., ink, true, 0);
                    }
                    c.hit(b, cmd);
                    right -= if cmd == "close" { 8. } else { 3. };
                }
                let left = if wide { 39. } else { 9. };
                if wide {
                    c.fill([10., 10., 25., 25.], 7., 0x20a8d9ff);
                    c.icon([15., 15., 15., 15.], '\u{eb9f}', ACC);
                }
                let dimensions = format!("{} × {}", self.image.width(), self.image.height());
                let status = if self.note.contains("失败") {
                    "操作失败"
                } else if self.note.contains("已保存") {
                    "已保存"
                } else if self.note.contains("已复制") {
                    "已复制"
                } else {
                    ""
                };
                if wide {
                    c.text(
                        [left + 2., 3., right - left - 2., 21.],
                        desc.unwrap_or(if status.is_empty() {
                            "截图预览"
                        } else {
                            status
                        }),
                        12.,
                        if status.is_empty() { WHITE } else { ACC },
                        true,
                        -1,
                    );
                    c.text(
                        [left + 2., 23., right - left - 2., 18.],
                        &dimensions,
                        10.,
                        MUTED,
                        false,
                        -1,
                    );
                } else {
                    c.text(
                        [left, 0., right - left, 45.],
                        desc.unwrap_or(if status.is_empty() {
                            &dimensions
                        } else {
                            status
                        }),
                        11.,
                        MUTED,
                        false,
                        -1,
                    );
                }
                [4., 45., w - 8., (h - 49.).max(1.)]
            };
            self.area = fit(area, &self.image);
            // Filter the original once per physical preview size, never the exported screenshot.
            let pw = (self.area[2] * c.dpi).round().max(1.) as u32;
            let ph = (self.area[3] * c.dpi).round().max(1.) as u32;
            if pw * 4 < self.image.width() * 3 && !self.editing {
                if self
                    .reduced
                    .as_ref()
                    .is_none_or(|(x, y, _)| (*x, *y) != (pw, ph))
                {
                    let resized = image::imageops::resize(
                        &self.image,
                        pw,
                        ph,
                        image::imageops::FilterType::CatmullRom,
                    );
                    self.reduced = c.snapshot(&resized).ok().map(|bitmap| (pw, ph, bitmap));
                }
                c.draw_snapshot(
                    self.area,
                    self.reduced.as_ref().map_or(&self.bitmap, |v| &v.2),
                );
            } else {
                c.draw_snapshot(self.area, &self.bitmap);
            }
            c.hit(self.area, "image");
            let [x, y, iw, _] = self.area;
            let z = iw / self.image.width() as f32;
            c.clip(self.area);
            for m in self.marks.iter().chain(self.current.iter()) {
                let point = |p: Pt| [x + p[0] * z, y + p[1] * z];
                if let Some(t) = &m.text {
                    let [x, y] = point(m.points[0]);
                    c.thumbnail([x, y, t.w as f32 * z, t.h as f32 * z], t);
                    continue;
                }
                m.segments(|a, b| c.stroke(point(a), point(b), m.color, (m.width * z).max(1.)));
            }
            c.pop();
            if self.editing {
                let y = h - 101.;
                for (i, (tool, cmd, name)) in [
                    (Tool::Arrow, "arrow", "箭头"),
                    (Tool::Rect, "rect", "矩形"),
                    (Tool::Pen, "pen", "画笔"),
                    (Tool::Text, "text", "文字"),
                ]
                .into_iter()
                .enumerate()
                {
                    button(
                        c,
                        [14. + i as f32 * 63., y, 57., 32.],
                        cmd,
                        name,
                        self.tool == tool,
                    );
                }
                for (i, color) in COLORS.iter().enumerate() {
                    let x = 276. + i as f32 * 30.;
                    let b = [x, y + 5., 22., 22.];
                    if self.color == i {
                        c.boxed([x - 3., y + 2., 28., 28.], 14., 0, WHITE);
                    }
                    c.swatch(b, 11., *color, 0);
                    c.hit(b, format!("color{i}"));
                }
                button(c, [w - 137., y, 58., 32.], "undo", "撤销", false);
                button(c, [w - 73., y, 58., 32.], "redo", "重做", false);
            }
            if !self.editing {
                return c.end(&self.window);
            }
            let y = h - 48.;
            c.song_text(
                [15., y, (w - 274.).max(1.), 35.],
                if self.note.is_empty() {
                    if self.typing.is_some() {
                        "回车确认文字，Esc 取消"
                    } else if self.editing && self.tool == Tool::Text {
                        "点击图片添加文字"
                    } else if self.editing {
                        "拖动绘制标注"
                    } else {
                        "拖动图片到聊天窗口"
                    }
                } else {
                    self.note
                },
                11.,
                MUTED,
                false,
            );
            button(
                c,
                [w - 254., y, 94., 35.],
                "edit",
                if self.editing {
                    "复制并返回"
                } else {
                    "标注"
                },
                false,
            );
            button(c, [w - 153., y, 72., 35.], "save", "另存为", false);
            button(c, [w - 74., y, 60., 35.], "copy", "复制", true);
        }
        c.end(&self.window)
    }

    fn command(&mut self, cmd: &str) {
        self.note = "";
        match cmd {
            "zoom" if !self.editing => {
                self.large = !self.large;
                self.resize();
            }
            "edit" => {
                if self.editing {
                    self.note = if output::copy(hwnd(&self.window), &self.result()) {
                        "已复制 · 拖动图片发送"
                    } else {
                        "复制失败，请重试"
                    };
                }
                self.editing = !self.editing;
                self.resize();
            }
            "copy" => {
                self.note = if output::copy(hwnd(&self.window), &self.result()) {
                    "已复制到剪贴板"
                } else {
                    "复制失败，请重试"
                };
            }
            "save" => {
                if let Ok(path) = output::choose(hwnd(&self.window)) {
                    self.note = if output::save(path, self.result()) {
                        "已保存 PNG"
                    } else {
                        "保存失败，请重试"
                    };
                }
            }
            "undo" => {
                if let Some(m) = self.marks.pop() {
                    self.redo.push(m);
                }
            }
            "redo" => {
                if let Some(m) = self.redo.pop() {
                    self.marks.push(m);
                }
            }
            "arrow" => self.tool = Tool::Arrow,
            "rect" => self.tool = Tool::Rect,
            "pen" => self.tool = Tool::Pen,
            "text" => self.tool = Tool::Text,
            _ => {
                if let Some(i) = cmd
                    .strip_prefix("color")
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|i| *i < COLORS.len())
                {
                    self.color = i
                }
            }
        }
    }
    fn finish_text(&mut self, commit: bool) {
        if let Some((edit, at)) = self.typing.take() {
            let value = edit.content();
            drop(edit);
            if commit {
                self.add_text(at, &value);
            }
        }
    }
    fn add_text(&mut self, at: Pt, value: &str) {
        if value.trim().is_empty() {
            return;
        }
        let size = (19. * self.image.width() as f32 / self.area[2])
            .round()
            .clamp(10., 160.) as i32;
        let color = COLORS[self.color];
        if let Some(t) = annotation(value, &self.font, size, color, self.image.dimensions()) {
            let at = [
                at[0].min((self.image.width() - t.w) as f32),
                at[1].min((self.image.height() - t.h) as f32),
            ];
            self.marks.push(Mark {
                tool: Tool::Text,
                points: vec![at],
                text: Some(t),
                color,
                width: 0.,
            });
            self.redo.clear();
        } else {
            self.note = "文字过长，请分段输入";
        }
    }
    pub fn key(&mut self, k: usize) -> bool {
        if self.typing.is_some() {
            if !matches!(k, 13 | 27 | 83) {
                return false;
            }
            self.finish_text(k != 27);
            self.window.set_focus();
            if k == 83 {
                self.command("save");
            }
            return self.draw().is_err();
        }
        if k == 27 {
            if self.current.take().is_some() {
                self.start = None;
            } else if self.editing {
                self.editing = false;
                self.note = "";
                self.resize();
            } else {
                return true;
            }
        } else if !self.selecting {
            match k {
                83 => self.command("save"),
                13 if self.editing => self.command("edit"),
                13 => self.command("copy"),
                _ => return false,
            }
        }
        self.draw().is_err()
    }
    pub fn input(&mut self, event: WindowEvent<'_>) -> bool {
        match event {
            WindowEvent::CloseRequested => return true,
            WindowEvent::Focused(false) if self.selecting => return true,
            WindowEvent::Focused(false) => {
                self.pressed.clear();
                self.start = None;
                self.current = None;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Pressed,
                ..
            } => return self.key(27),
            WindowEvent::CursorMoved { position, .. } => {
                let last = self.c.mouse;
                self.c.mouse = (
                    position.x as f32 / self.c.dpi,
                    position.y as f32 / self.c.dpi,
                );
                let mouse = self.c.mouse;
                if !self.selecting {
                    let over = inside(self.area, mouse);
                    self.window.set_cursor_icon(if over && self.editing {
                        CursorIcon::Crosshair
                    } else if over {
                        CursorIcon::Grab
                    } else if self.c.hovered().is_some_and(|h| h.cmd != "move") {
                        CursorIcon::Hand
                    } else {
                        CursorIcon::Default
                    });
                    if let Some(m) = &mut self.current {
                        m.extend(pixel(self.area, mouse, &self.image));
                    } else if let Some([x, y]) = self.start
                        && !self.editing
                        && (mouse.0 - x).hypot(mouse.1 - y) > 5.
                        && desktop::held()
                    {
                        self.start = None;
                        self.pressed.clear();
                        self.note = if output::drag(self.result()) {
                            ""
                        } else {
                            "拖出失败，可使用复制"
                        };
                    } else if self
                        .c
                        .hits
                        .iter()
                        .all(|h| inside(h.b, mouse) == inside(h.b, last))
                    {
                        return false;
                    }
                }
                // Coalesce high-frequency pointer messages before painting the desktop.
                self.window.request_redraw();
                return false;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                let (x, y) = self.c.mouse;
                let cmd = self.c.hovered().map(|v| v.cmd.clone()).unwrap_or_default();
                if state == ElementState::Pressed {
                    self.finish_text(true);
                    if cmd == "image" && self.editing && self.tool == Tool::Text {
                        let b = [
                            x.min(self.c.w - 250.).max(8.),
                            y.min(self.c.h - 42.),
                            238.,
                            34.,
                        ];
                        self.typing =
                            crate::form::Edit::open(&self.window, b, "annotation", "", &self.font)
                                .map(|edit| (edit, pixel(self.area, (x, y), &self.image)));
                        self.pressed.clear();
                        self.start = None;
                        self.note = "";
                        return self.draw().is_err();
                    }
                    self.pressed = cmd.clone();
                    if self.selecting || cmd == "image" {
                        self.start = Some([x, y]);
                        if self.editing {
                            self.note = "";
                            self.current = Some(Mark {
                                text: None,
                                tool: self.tool,
                                color: COLORS[self.color],
                                width: (2.25 * self.image.width() as f32 / self.area[2])
                                    .clamp(2., 32.),
                                points: vec![pixel(self.area, (x, y), &self.image)],
                            });
                        }
                    } else if cmd == "move" {
                        let _ = self.window.drag_window();
                    }
                } else {
                    let pressed = std::mem::take(&mut self.pressed);
                    let start = self.start.take();
                    if self.selecting {
                        if start.is_some()
                            && let Some([left, top, w, h]) =
                                selection(&self.frames, start, [x, y], self.c.dpi)
                            && self.crop([left, top], [left + w, top + h])
                        {
                            return true;
                        }
                    } else if let Some(mut m) = self.current.take() {
                        m.extend(pixel(self.area, (x, y), &self.image));
                        if m.points.len() > 1 || m.tool == Tool::Pen {
                            self.marks.push(m);
                            self.redo.clear();
                        }
                    } else if cmd == pressed && !cmd.is_empty() {
                        if cmd == "close" {
                            return true;
                        }
                        self.command(&cmd);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !self.selecting
                    && unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 } =>
            {
                use tao::keyboard::KeyCode;
                match event.physical_key {
                    KeyCode::KeyC => self.command("copy"),
                    KeyCode::KeyZ if self.editing => self.command("undo"),
                    KeyCode::KeyY if self.editing => self.command("redo"),
                    _ => return false,
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            _ => return false,
        }
        self.draw().is_err()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_selection_uses_topmost_visible_frame_and_physical_pixels() {
        let frames = [[100., 60., 400., 240.], [0., 0., 1280., 720.]];
        assert_eq!(selection(&frames, None, [80., 60.], 1.5), Some(frames[0]));
        assert_eq!(
            selection(&frames, Some([80., 60.]), [81., 60.], 1.5),
            Some(frames[0])
        );
        assert_eq!(selection(&frames, None, [1., 1.], 1.5), Some(frames[1]));
        assert_eq!(
            selection(&frames, Some([80., 60.]), [10., 10.], 1.5),
            Some([15., 15., 105., 75.])
        );
        assert_eq!(selection(&[], None, [0., 0.], 1.), None);
    }
    #[test]
    fn diagonal_edges_are_antialiased() {
        let mut img = RgbaImage::from_pixel(100, 50, image::Rgba([0, 0, 0, 255]));
        Mark {
            tool: Tool::Arrow,
            points: vec![[1., 2.], [96., 33.]],
            width: 3.,
            color: 0xffffffff,
            text: None,
        }
        .raster(&mut img);
        assert!(img.pixels().any(|p| p[0] > 0 && p[0] < 255));
        assert!(img.pixels().any(|p| p[0] == 255));
    }
    #[test]
    fn scaled_marks_are_clipped_and_non_destructive() {
        let source = RgbaImage::from_pixel(360, 180, image::Rgba([16, 16, 16, 255]));
        let area = fit([10., 10., 180., 180.], &source);
        assert_eq!(area, [10., 55., 180., 90.]);
        assert_eq!(pixel(area, (100., 100.), &source), [180., 90.]);
        assert_eq!(pixel(area, (500., 500.), &source), [359., 179.]);
        assert_eq!(bounds([80., 90.], [10., 4.]), [10., 4., 70., 86.]);
        for tool in [Tool::Arrow, Tool::Rect, Tool::Pen] {
            let mut img = source.clone();
            let mut m = Mark {
                text: None,
                tool,
                color: COLORS[0],
                width: 3.,
                points: vec![[0., 0.]],
            };
            m.extend([10., 30.]);
            m.extend([359., 179.]);
            m.raster(&mut img);
            assert_eq!(img.get_pixel(359, 179).0, [83, 83, 255, 255]);
            assert_eq!(source.get_pixel(359, 179).0, [16, 16, 16, 255]);
            assert_eq!(m.points.len(), if tool == Tool::Pen { 3 } else { 2 });
        }
    }
    #[test]
    #[ignore = "uses hidden layered windows with synthetic pixels"]
    fn screenshot_editor_render() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
            .with_any_thread(true)
            .build();
        let sample = RgbaImage::from_fn(720, 330, |x, y| {
            let data = [62, 104, 81, 120, 150, 106, 188, 145, 224, 133, 120, 160];
            let col = if x > 40
                && x < 680
                && y < 286
                && y > 286 - data[((x - 40) / 54) as usize]
                && (x - 40) % 54 < 36
            {
                [202, 133, 42, 255]
            } else if (y % 55 == 11 && x > 24 && x < 696) || y == 286 {
                [227, 218, 213, 255]
            } else {
                [250, 248, 245, 255]
            };
            image::Rgba(col)
        });
        let mut shot = Shot::create(&events, &crate::config::defaults(), sample).unwrap();
        shot.window
            .set_inner_size(tao::dpi::LogicalSize::new(720., 330.));
        shot.start = Some([100., 224.]);
        shot.c.mouse = (500., 20.);
        shot.draw().unwrap();
        shot.start = None;
        // Run the selection path on synthetic pixels only; leave the user's clipboard untouched.
        let original = shot.image.clone();
        let mut selection =
            Shot::create(&events, &crate::config::defaults(), shot.image.clone()).unwrap();
        assert!(!selection.crop([5., 5.], [6., 6.]));
        assert!(selection.selecting);
        assert!(!selection.crop([610., 283.], [10., 30.]));
        assert_eq!(selection.image.dimensions(), (600, 253));
        assert_eq!(
            selection.image.get_pixel(0, 0),
            shot.image.get_pixel(10, 30)
        );
        assert!(!selection.selecting);
        let previous = selection.window.id();
        let id = shot.window.id();
        let mut shots = Shots(vec![selection, shot]);
        shots.dispatch(id, |s| s.key(27));
        assert!(shots.contains(previous) && !shots.contains(id));
        let next = Shot::create(&events, &crate::config::defaults(), original.clone()).unwrap();
        let next_id = next.window.id();
        shots.0.push(next);
        shots.dispatch(next_id, |s| s.crop([15., 30.], [150., 80.]));
        assert_eq!(shots.0.len(), 2);
        shots.dispatch(previous, |s| s.key(27));
        assert!(shots.contains(next_id) && !shots.contains(previous));
        let mut shot = Shot::create(&events, &crate::config::defaults(), original).unwrap();
        shot.selecting = false;
        shot.marks.push(Mark {
            text: None,
            tool: Tool::Rect,
            color: COLORS[0],
            width: 4.,
            points: vec![[462., 49.], [519., 298.]],
        });
        shot.marks.push(Mark {
            text: None,
            tool: Tool::Arrow,
            color: COLORS[0],
            width: 4.,
            points: vec![[349., 44.], [446., 72.]],
        });
        shot.area = [0., 0., 720., 330.];
        let before_text = shot.result();
        shot.add_text([182., 28.], "周五达到峰值");
        assert!(before_text != shot.result());
        let rendered = shot.result();
        shot.command("undo");
        assert!(rendered != shot.result());
        shot.command("redo");
        assert!(rendered == shot.result());
        for editing in [false, true] {
            shot.editing = editing;
            let (width, height) = if editing { (748., 487.) } else { (438., 246.) };
            shot.window
                .set_inner_size(tao::dpi::LogicalSize::new(width, height));
            shot.draw().unwrap();
            assert_eq!(shot.c.hits.iter().any(|h| h.cmd == "zoom"), !editing);
            for cmd in ["image", "edit", "save", "copy", "close"] {
                assert!(shot.c.hits.iter().any(|h| h.cmd == cmd));
            }
            assert_eq!(editing, shot.c.hits.iter().any(|h| h.cmd == "pen"));
            if let Ok(dir) = std::env::var("DG_CAPTURE_PREVIEW") {
                shot.c
                    .export_test_frame(&std::path::Path::new(&dir).join(if editing {
                        "editor.png"
                    } else {
                        "preview.png"
                    }));
            }
        }
    }
}
