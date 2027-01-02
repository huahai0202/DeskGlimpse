//! Direct2D draws premultiplied BGRA into a top-down DIB. The compositor
//! receives the alpha channel through UpdateLayeredWindow, including on
//! machines with Windows transparency effects switched off.
use crate::{asset, devices::wide};
use std::collections::HashMap;
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, Result, w},
};
use windows_numerics::Vector2;

pub const FPS: usize = 20;
const COLUMNS: usize = 12;
const ROWS: usize = 10;
pub const FRAMES: usize = COLUMNS * ROWS;
pub type Box4 = [f32; 4];
pub const WHITE: u32 = 0xfff7faff;
pub const MUTED: u32 = 0xffd0d9e4;
pub const ACC: u32 = 0xffa8d9ff;
// Light foreground and high-contrast ink for pale wallpapers.
pub const THEMES: [(&str, u32, u32); 6] = [
    ("晴蓝", ACC, 0xff005a80),
    ("薰衣草", 0xffcbb6ff, 0xff593491),
    ("玫瑰", 0xffffabc9, 0xff982455),
    ("蜜桃", 0xffffb794, 0xff983a16),
    ("琥珀", 0xffffd475, 0xff804e00),
    ("薄荷", 0xff8ee4cc, 0xff096451),
];
fn themed(index: usize, v: u32) -> u32 {
    if index == 0 {
        return v;
    }
    let (_, light, dark) = THEMES[index];
    let rgb = match v & 0xffffff {
        0xa8d9ff | 0x8ee1ff | 0x86dafa | 0x73d7ff | 0x84d7ff | 0xa1dfff | 0xb9e3ff | 0xc3e5ff
        | 0xc8e8ff | 0x87cdff | 0x4894cd | 0x4691ce | 0x4eaaf9 | 0x5bb7ff | 0x5bc6ff | 0x45adff
        | 0x417faa => light,
        0x005a80 | 0x075989 | 0x08698b | 0x005683 => dark,
        _ => return v,
    };
    (v & 0xff000000) | (rgb & 0xffffff)
}
#[test]
fn theme_preserves_semantics() {
    for (i, theme) in THEMES.iter().enumerate() {
        assert_eq!(themed(i, ACC), theme.1);
        assert_eq!(themed(i, 0x42a8d9ff) >> 24, 0x42);
        for color in [WHITE, 0xffff7676, 0xffffcc72, 0xff88dfff, 0xff87d9ff] {
            assert_eq!(themed(i, color), color);
        }
    }
}
pub const INK: u32 = 0xff14283b;
pub const LINE: u32 = 0x32ffffff;
pub const UI: &str = "Microsoft YaHei UI";
pub fn selected_font(p: &crate::V) -> String {
    p["Font"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(UI)
        .to_owned()
}
pub fn hwnd(w: &Window) -> HWND {
    HWND(w.hwnd() as _)
}
// Tao rewrites the extended styles when showing or maximizing a window.
// Keep the already painted layered surface attached throughout that change.
type StyleProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: HWND, proc: StyleProc, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(hwnd: HWND, proc: StyleProc, id: usize) -> i32;
    fn DefSubclassProc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}
static DEVICES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn devices_changed() -> bool {
    DEVICES.swap(false, std::sync::atomic::Ordering::Relaxed)
}
unsafe extern "system" fn keep_layer(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_DEVICECHANGE && matches!(w.0, 7 | 0x8000 | 0x8004) {
            DEVICES.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(h, keep_layer, id);
        }
        let result = DefSubclassProc(h, msg, w, l);
        if msg == WM_STYLECHANGING && w.0 as i32 == GWL_EXSTYLE.0 && l.0 != 0 {
            (*(l.0 as *mut STYLESTRUCT)).styleNew |= WS_EX_LAYERED.0;
        }
        result
    }
}
pub fn watch_window(w: &Window) {
    unsafe {
        let _ = SetWindowSubclass(hwnd(w), keep_layer, 1, 0);
    }
}
pub fn layered(w: &Window) {
    unsafe {
        let h = hwnd(w);
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if style & WS_EX_LAYERED.0 as isize == 0 {
            SetWindowLongPtrW(h, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        }
    }
}
fn color(v: u32) -> D2D1_COLOR_F {
    let [a, r, g, b] = v.to_be_bytes();
    D2D1_COLOR_F {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a: a as f32 / 255.,
    }
}
pub fn inside(b: Box4, (x, y): (f32, f32)) -> bool {
    x >= b[0] && y >= b[1] && x < b[0] + b[2] && y < b[1] + b[3]
}
mod bitmap;
mod images;
mod text;
use bitmap::Dib;
pub(crate) use bitmap::{annotation, screen_pixels};
#[derive(Clone, Debug)]
pub struct Hit {
    pub b: Box4,
    pub cmd: String,
    pub hint: String,
}
#[derive(Clone, Copy)]
struct Meter {
    from: f32,
    to: f32,
    start: std::time::Instant,
}
impl Meter {
    fn value(&self, speed: f32) -> f32 {
        let t = (self.start.elapsed().as_secs_f32() * speed / 0.32).min(1.);
        self.to + (self.from - self.to) * (1. - t).powi(3)
    }
}

struct Label {
    old: String,
    current: String,
    since: std::time::Instant,
}
pub struct Canvas {
    pub removed: Option<(usize, std::time::Instant)>,
    pub speed: f32,
    pub motion: bool,
    pub lyrics: crate::lyrics::Lines,
    labels: HashMap<usize, Label>,
    old_cover: Option<ID2D1Bitmap>,
    fade: std::time::Instant,

    meters: [Option<Meter>; 10],
    pub transitioning: bool,
    pub page_slide: Option<crate::grid::PageSlide>,

    dc_target: ID2D1DCRenderTarget,
    target: ID2D1RenderTarget,
    pages: std::collections::VecDeque<(chrono::NaiveDate, ID2D1Bitmap)>,
    page_font: String,
    cards: HashMap<String, ID2D1Bitmap>,
    brush: ID2D1SolidColorBrush,
    write: IDWriteFactory,
    layouts: HashMap<(String, String, i32, i32, bool, bool), IDWriteTextLayout>,
    bitmaps: HashMap<String, ([u32; 2], ID2D1Bitmap)>,
    atlas: Option<(String, crate::atlas::Atlas, usize)>,
    tint: Option<u32>,
    theme: usize,
    strength: f32,
    pub opacity: u8,
    dib: Option<Dib>,
    client: RECT,
    cover: Option<(crate::media::Cover, ID2D1Bitmap)>,
    pub w: f32,
    pub h: f32,
    pub dpi: f32,
    pub tr: [f32; 3],
    pub hits: Vec<Hit>,
    pub mouse: (f32, f32),
    pub scrub: Option<f32>,
    pub shadow: u32,
    pub font: String,
    pub clip_y: (f32, f32),
}
const FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};
impl Canvas {
    pub fn new() -> Result<Self> {
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let target = f.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: FORMAT,
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&color(WHITE), None)?;
            Ok(Self {
                target: (*target).clone(),
                dc_target: target,
                pages: Default::default(),
                page_font: String::new(),
                cards: HashMap::new(),
                write,
                brush,
                layouts: HashMap::new(),
                bitmaps: HashMap::new(),
                meters: [None; 10],
                removed: None,
                transitioning: false,
                page_slide: None,
                atlas: None,
                tint: None,
                theme: 0,
                strength: 1.,
                opacity: 255,
                dib: None,
                client: RECT::default(),
                cover: None,
                speed: 1.,
                motion: true,
                lyrics: Default::default(),
                labels: HashMap::new(),
                old_cover: None,
                fade: std::time::Instant::now(),
                w: 0.,
                h: 0.,
                dpi: 1.,
                tr: [0., 0., 1.],
                hits: vec![],
                mouse: (-1., -1.),
                scrub: None,
                shadow: 0,
                font: UI.into(),
                clip_y: (0., 9999.),
            })
        }
    }
    pub fn reset_meter(&mut self, i: usize) {
        self.meters[i] = None;
    }
    pub fn meter(&mut self, i: usize, target: f32, motion: bool) -> f32 {
        let entry = self.meters[i].get_or_insert(Meter {
            from: target,
            to: target,
            start: std::time::Instant::now(),
        });
        if !motion || entry.to != target {
            *entry = Meter {
                from: if motion {
                    entry.value(self.speed)
                } else {
                    target
                },
                to: target,
                start: std::time::Instant::now(),
            };
        }
        let value = entry.value(self.speed);
        self.transitioning |= (value - target).abs() > 0.0002;
        value
    }
    pub fn begin(&mut self, w: &Window) -> Result<()> {
        self.transitioning = false;
        unsafe {
            layered(w);
            let sz = w.inner_size();
            let (x, y) = (sz.width.max(1) as i32, sz.height.max(1) as i32);
            // A maximized borderless window still has invisible resize borders.
            // The layered surface covers the outer rectangle, but layout and
            // input are relative to the client area inside those borders.
            let outer = w.outer_size();
            let (width, height) = (outer.width.max(1) as i32, outer.height.max(1) as i32);
            let mut origin = POINT::default();
            if width != x || height != y {
                let mut bounds = RECT::default();
                GetWindowRect(hwnd(w), &mut bounds)?;
                ClientToScreen(hwnd(w), &mut origin).ok()?;
                origin.x -= bounds.left;
                origin.y -= bounds.top;
            }
            let client = RECT {
                left: origin.x,
                top: origin.y,
                right: origin.x + x,
                bottom: origin.y + y,
            };
            if self.dpi != w.scale_factor() as f32 {
                self.pages.clear();
                self.cards.clear();
            }
            self.dpi = w.scale_factor() as f32;
            self.w = x as f32 / self.dpi;
            self.h = y as f32 / self.dpi;
            {
                self.tr = [0., 0., 1.];
                self.hits.clear();
            }
            self.shadow = 0;
            self.font = UI.into();
            self.clip_y = (0., self.h);
            if self.layouts.len() > 240 {
                self.layouts.clear()
            }
            if self.client != client
                || !self
                    .dib
                    .as_ref()
                    .is_some_and(|d| d.size.cx == width && d.size.cy == height)
            {
                let d = Dib::new(width, height)?;
                self.pages.clear();
                self.cards.clear();
                self.dc_target.BindDC(d.dc, &client)?;
                self.client = client;
                self.dib = Some(d);
            }
            self.target.SetDpi(96. * self.dpi, 96. * self.dpi);
            self.target.BeginDraw();
            {
                self.target.Clear(Some(&color(0)));
            }
            Ok(())
        }
    }
    pub fn end(&self, w: &Window) -> Result<()> {
        unsafe {
            self.target.EndDraw(None, None)?;
            let d = self.dib.as_ref().unwrap();
            // Discard a stale frame instead of resizing the HWND during a repaint.
            let outer = w.outer_size();
            if outer.width != d.size.cx as u32 || outer.height != d.size.cy as u32 {
                return Ok(());
            }
            UpdateLayeredWindow(
                hwnd(w),
                None,
                None,
                Some(&d.size),
                Some(d.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: self.opacity,
                    AlphaFormat: 1,
                }),
                ULW_ALPHA,
            )
        }
    }
    fn rect(&self, [x, y, w, h]: Box4) -> D2D_RECT_F {
        let [a, b, z] = self.tr;
        D2D_RECT_F {
            left: a + x * z,
            top: b + y * z,
            right: a + (x + w) * z,
            bottom: b + (y + h) * z,
        }
    }
    pub fn segment(&self, from: [f32; 2], to: [f32; 2], col: u32) {
        self.stroke(from, to, col, 1.7);
    }
    pub(crate) fn stroke(&self, from: [f32; 2], to: [f32; 2], col: u32, width: f32) {
        let [x, y, z] = self.tr;
        let point = |[a, b]: [f32; 2]| Vector2 {
            X: x + a * z,
            Y: y + b * z,
        };
        unsafe {
            self.brush.SetColor(&color(themed(self.theme, col)));
            self.target
                .DrawLine(point(from), point(to), &self.brush, width * z, None);
        }
    }
    pub fn clear_pages(&mut self) {
        self.pages.clear();
    }
    // The two moving grids share the main render target's DPI and resources.
    // Never keep a bitmap across a canvas replacement or a completed slide.
    pub fn slide_page(
        &mut self,
        day: chrono::NaiveDate,
        dy: f32,
        draw: impl FnOnce(&mut Self),
    ) -> Result<()> {
        if self.page_font != self.font {
            self.clear_pages();
            self.page_font.clone_from(&self.font);
        }
        unsafe {
            let bitmap = if let Some((_, b)) = self.pages.iter().find(|(date, _)| *date == day) {
                b.clone()
            } else {
                let layer = self.target.CreateCompatibleRenderTarget(
                    None,
                    None,
                    None,
                    D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
                )?;
                layer.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                layer.BeginDraw();
                layer.Clear(Some(&color(0)));
                let original = std::mem::replace(&mut self.target, (*layer).clone());
                draw(self);
                self.target = original;
                layer.EndDraw(None, None)?;
                let b = layer.GetBitmap()?;
                if self.pages.len() == 2 {
                    self.pages.pop_front();
                }
                self.pages.push_back((day, b.clone()));
                b
            };
            let y = (dy * self.dpi).round() / self.dpi;
            self.target.DrawBitmap(
                &bitmap,
                Some(&self.rect([0., y, self.w, self.h])),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
            );
        }
        Ok(())
    }
    // The board owns a frozen snapshot. Cache only card content so the frame and
    // drop indicator can still respond to the pointer on every redraw.
    pub fn board_bitmap(&mut self, id: &str, b: Box4, draw: impl FnOnce(&mut Self)) -> Result<()> {
        unsafe {
            if !self.cards.contains_key(id) {
                let size = D2D_SIZE_F {
                    width: b[2],
                    height: b[3],
                };
                let layer = self.target.CreateCompatibleRenderTarget(
                    Some(&size),
                    None,
                    None,
                    D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
                )?;
                layer.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                layer.BeginDraw();
                layer.Clear(Some(&color(0)));
                let original = std::mem::replace(&mut self.target, (*layer).clone());
                draw(self);
                self.target = original;
                layer.EndDraw(None, None)?;
                self.cards.insert(id.into(), layer.GetBitmap()?);
            }
            self.target.DrawBitmap(
                &self.cards[id],
                Some(&self.rect(b)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        Ok(())
    }
    pub fn clip(&mut self, b: Box4) {
        let r = self.rect(b);
        self.clip_y = (r.top, r.bottom);
        unsafe {
            self.target
                .PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED)
        }
    }
    pub fn pop(&mut self) {
        unsafe { self.target.PopAxisAlignedClip() }
        self.clip_y = (0., self.h)
    }
    pub fn fill(&self, b: Box4, r: f32, v: u32) {
        self.boxed(b, r, v, 0)
    }
    pub fn input_surface(&self, b: Box4) {
        let hot = inside(b, self.mouse);
        self.boxed(
            b,
            8.,
            if hot { 0x9223364b } else { 0x630d1928 },
            if hot { 0xb3a8d9ff } else { 0x40b7d6ef },
        );
    }
    pub fn boxed(&self, b: Box4, r: f32, v: u32, edge: u32) {
        self.swatch(b, r, themed(self.theme, v), themed(self.theme, edge))
    }
    pub fn swatch(&self, b: Box4, r: f32, v: u32, edge: u32) {
        if b[2] <= 0. || b[3] <= 0. {
            return;
        }
        let rad = r.min(b[2] * 0.5).min(b[3] * 0.5) * self.tr[2];
        let rr = D2D1_ROUNDED_RECT {
            rect: self.rect(b),
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            if v != 0 {
                self.brush.SetColor(&color(v));
                self.target.FillRoundedRectangle(&rr, &self.brush)
            }
            if edge != 0 {
                self.brush.SetColor(&color(edge));
                self.target
                    .DrawRoundedRectangle(&rr, &self.brush, 0.9, None)
            }
        }
    }
    pub fn hit(&mut self, b: Box4, cmd: impl Into<String>) {
        self.tip(b, cmd, "")
    }
    pub fn tip(&mut self, b: Box4, cmd: impl Into<String>, tip: impl Into<String>) {
        let r = self.rect(b);
        let top = r.top.max(self.clip_y.0);
        let bottom = r.bottom.min(self.clip_y.1);
        if bottom > top {
            self.hits.push(Hit {
                b: [r.left, top, r.right - r.left, bottom - top],
                cmd: cmd.into(),
                hint: tip.into(),
            })
        }
    }
    // Only tint explicit desktop buttons. Other controls draw their own states.
    pub fn desktop_button_feedback(&self, pressed: &str) {
        let Some(hit) = self.hovered() else { return };
        let Some(radius) = button_radius(&hit.cmd, hit.b[3]) else {
            return;
        };
        let color = if hit.cmd == pressed {
            0x22000000
        } else {
            0x18ffffff
        };
        self.fill(hit.b, radius, color);
    }
    pub fn hovered(&self) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| inside(h.b, self.mouse))
    }
    pub fn forget_track(&mut self) {
        self.old_cover = None;
        self.cover = None;
        self.labels.remove(&4);
    }
    pub fn set_theme(&mut self, options: &crate::V) {
        let next = options["Theme"]
            .as_u64()
            .filter(|v| *v < THEMES.len() as u64)
            .unwrap_or(0) as usize;
        if next != self.theme {
            self.theme = next;
            self.pages.clear();
            self.cards.clear();
        }
    }
    pub fn style(&mut self, col: u32, alpha: f32) {
        self.strength = alpha;
        self.tint = (col != 0).then_some(col);
        unsafe {
            self.brush.SetOpacity(alpha);
        }
    }
    fn text_color(&self, col: u32) -> D2D1_COLOR_F {
        color(self.tint.map_or_else(
            || themed(self.theme, col),
            |t| (col & 0xff000000) | (t & 0xffffff),
        ))
    }
}

#[cfg(test)]
impl Canvas {
    pub fn export_test_frame(&self, path: &std::path::Path) {
        let d = self.dib.as_ref().unwrap();
        // Tests call this after EndDraw. Read the frame once instead of making
        // one GetPixel call per pixel; sample at the same logical DPI positions.
        let pixels = unsafe { d.pixels().unwrap() };
        let image = image::RgbImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            let x = (x as f32 * self.dpi) as usize;
            let y = (y as f32 * self.dpi) as usize;
            if x >= d.size.cx as usize || y >= d.size.cy as usize {
                return image::Rgb([255; 3]);
            }
            let offset = (y * d.size.cx as usize + x) * 4;
            image::Rgb([pixels[offset + 2], pixels[offset + 1], pixels[offset]])
        });
        image.save(path).unwrap();
    }
}

fn button_radius(command: &str, height: f32) -> Option<f32> {
    let fraction = match command {
        "timer_toggle" => 9. / 32.,
        "snip" | "record" | "clipboard_history" => 10. / 34.,
        "component:codex:refresh" => 7. / 24.,
        _ => return None,
    };
    Some(height * fraction)
}

#[test]
fn desktop_feedback_only_for_explicit_buttons() {
    for cmd in [
        "component:sit:sit",
        "expand:timer",
        "expand:clipboard",
        "expand:perf",
        "level:0",
        "component:Media:seek",
        "disabled",
        "drag",
        "component:focus:focus",
    ] {
        assert_eq!(button_radius(cmd, 32.), None, "{cmd}");
    }
    for cmd in [
        "timer_toggle",
        "clipboard_history",
        "snip",
        "record",
        "component:codex:refresh",
    ] {
        assert!(button_radius(cmd, 32.).is_some(), "{cmd}");
    }
}
