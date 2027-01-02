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
    for i in 0..THEMES.len() {
        assert_eq!(themed(i, ACC), THEMES[i].1);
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
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    size: SIZE,
}
impl Dib {
    fn new(width: i32, height: i32) -> Result<Self> {
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as _,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut ptr, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            Ok(Self {
                dc,
                bmp,
                old,
                size: SIZE {
                    cx: width,
                    cy: height,
                },
            })
        }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.dc);
        }
    }
}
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
        let [x, y, z] = self.tr;
        let point = |[a, b]: [f32; 2]| Vector2 {
            X: x + a * z,
            Y: y + b * z,
        };
        unsafe {
            self.brush.SetColor(&color(themed(self.theme, col)));
            self.target
                .DrawLine(point(from), point(to), &self.brush, 1.7 * z, None);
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
    fn layout(
        &mut self,
        s: &str,
        size: f32,
        width: f32,
        bold: bool,
        wrap: bool,
    ) -> (IDWriteTextLayout, DWRITE_TEXT_METRICS) {
        unsafe {
            let k = (
                s.to_owned(),
                self.font.clone(),
                (size * 100.) as i32,
                (width * 10.) as i32,
                bold,
                wrap,
            );
            let layout = self.layouts.entry(k).or_insert_with(|| {
                let fmt = self
                    .write
                    .CreateTextFormat(
                        PCWSTR(wide(&self.font).as_ptr()),
                        None,
                        if bold {
                            DWRITE_FONT_WEIGHT_SEMI_BOLD
                        } else {
                            DWRITE_FONT_WEIGHT_NORMAL
                        },
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size.max(1.),
                        w!("zh-CN"),
                    )
                    .unwrap();
                if !wrap {
                    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                }
                let text: Vec<_> = s.encode_utf16().collect();
                let l = self
                    .write
                    .CreateTextLayout(&text, &fmt, width.max(1.), 100000.)
                    .unwrap();
                if wrap {
                    let _ = l.SetLineSpacing(
                        DWRITE_LINE_SPACING_METHOD_UNIFORM,
                        size * 1.64,
                        size * 1.22,
                    );
                }
                l
            });
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            (layout.clone(), m)
        }
    }
    pub fn rolling(&mut self, id: usize, b: Box4, text: &str, size: f32, col: u32, align: i32) {
        let now = std::time::Instant::now();
        let label = self.labels.entry(id).or_insert_with(|| Label {
            current: text.into(),
            old: String::new(),
            since: now,
        });
        if label.current != text {
            label.old = std::mem::replace(&mut label.current, text.into());
            label.since = now;
        }
        let age = label.since.elapsed().as_secs_f32();
        let t = if self.motion && !label.old.is_empty() {
            (age * self.speed / 0.26).min(1.)
        } else {
            1.
        };
        let old = if t < 1. {
            Some(label.old.clone())
        } else {
            label.old.clear();
            None
        };
        let z = self.tr[2];
        let width = if id == 4 {
            self.layout(text, size * z, 4096., true, false).1.width / z + 1.
        } else {
            0.
        };
        let overflow = width - b[2];
        if t >= 1. && (overflow <= 1. || !self.motion) {
            if id == 4 {
                self.song_text(b, text, size, col, true)
            } else {
                self.text(b, text, size, col, true, align)
            }
            return;
        }
        let clip = self.clip_y;
        self.clip(b);
        let shadow = self.shadow;
        let alpha = |v: u32, k: f32| (v & 0xffffff) | ((((v >> 24) as f32 * k) as u32) << 24);
        let mut r = b;
        if let Some(old) = old {
            self.transitioning = true;
            r[1] -= t * 9.;
            self.shadow = alpha(shadow, 1. - t);
            self.text(r, &old, size, alpha(col, 1. - t), true, align);
            r[1] = b[1] + (1. - t) * 9.;
        }
        if overflow > 1. {
            let span = overflow / (20. * self.speed);
            let phase = age % (2. * span + 4.);
            let f = if phase < span + 2. {
                (phase - 2.) / span
            } else {
                (2. * span + 4. - phase) / span
            };
            r[0] -= overflow * f.clamp(0., 1.);
            r[2] = width;
        }
        self.shadow = alpha(shadow, t);
        self.text(r, text, size, alpha(col, t), true, align);
        self.shadow = shadow;
        self.pop();
        self.clip_y = clip;
    }
    // Measure the actual glyph boundaries rather than assuming uniform character widths.
    pub fn lyric_line(
        &mut self,
        b: Box4,
        line: &crate::lyrics::Line,
        col: u32,
        accent: u32,
        opacity: f32,
        highlight: Option<(u32, u32, f32)>,
    ) {
        if line.text.is_empty() || opacity <= 0. {
            return;
        }
        let z = self.tr[2];
        let size = 13.5;
        let (_, metrics) = self.layout(&line.text, size * z, 4096., true, false);
        let size = if metrics.width > b[2] * z {
            (size * b[2] * z / metrics.width).max(10.)
        } else {
            size
        };
        let (layout, m) = self.layout(&line.text, size * z, 4096., true, false);
        let width = m.width / z;
        let edge = |p: u32| {
            if p == 0 {
                return 0.;
            }
            if p as usize >= line.text.encode_utf16().count() {
                return width;
            }
            let (mut x, mut y, mut hit) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
            unsafe {
                let _ = layout.HitTestTextPosition(p, false, &mut x, &mut y, &mut hit);
            }
            (x / z).clamp(0., width)
        };
        let cut = highlight
            .map(|(a, b, t)| edge(a) * (1. - t) + edge(b) * t)
            .unwrap_or(0.);
        let x = b[0] + (b[2] - width).max(0.) / 2.
            - (cut - b[2] * 0.63).clamp(0., (width - b[2]).max(0.));
        let rect = [x, b[1], width + 1., b[3]];
        let shadow = self.shadow;
        let fade = |c: u32| (c & 0xffffff) | ((((c >> 24) as f32 * opacity) as u32) << 24);
        self.shadow = fade(shadow);
        self.text(rect, &line.text, size, fade(col), true, -1);
        if cut > 0. {
            self.shadow = 0;
            self.clip([x, b[1], cut, b[3]]);
            self.text(rect, &line.text, size, fade(accent), true, -1);
            self.pop();
        }
        self.shadow = shadow;
    }
    pub fn song_text(&mut self, b: Box4, text: &str, size: f32, col: u32, bold: bool) {
        let z = self.tr[2];
        let fits = |c: &mut Self, s: &str| {
            c.layout(s, size * z, b[2] * z, bold, false).1.width <= b[2] * z
        };
        if fits(self, text) {
            self.text(b, text, size, col, bold, -1);
            return;
        }
        let mut lo = 0;
        let mut hi = text.chars().count();
        let mut best = String::from("…");
        while lo < hi {
            let mid = (lo + hi) / 2;
            let mut candidate: String = text.chars().take(mid).collect();
            candidate.push('…');
            if fits(self, &candidate) {
                best = candidate;
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        self.text(b, &best, size, col, bold, -1);
    }
    fn fitted_line(
        &mut self,
        s: &str,
        size: f32,
        width: f32,
        bold: bool,
    ) -> (IDWriteTextLayout, DWRITE_TEXT_METRICS) {
        let z = self.tr[2];
        let (mut l, mut m) = self.layout(s, size * z, width * z, bold, false);
        if m.width > width * z {
            let n = (size * width * z / m.width).max(size * 0.72);
            (l, m) = self.layout(s, n * z, width * z, bold, false)
        }
        (l, m)
    }
    pub fn label_width(&mut self, text: &str, size: f32) -> f32 {
        let z = self.tr[2];
        self.layout(text, size * z, 4096., true, false).1.width / z + 1.
    }
    // DirectWrite advance widths include side bearings. Align the visible glyph edges.
    pub fn clock_line(&mut self, mut b: Box4, text: &str, size: f32, col: u32, align: i32) {
        let z = self.tr[2];
        let (layout, m) = self.fitted_line(text, size, b[2], true);
        let width = m.width / z;
        if let Ok(ink) = unsafe { layout.GetOverhangMetrics() } {
            let first = -ink.left / z;
            let last = b[2] + ink.right / z;
            if last > first && last - first <= b[2] + 2. {
                let t = (align + 1) as f32 * 0.5;
                b[0] += t * (width - last) - (1. - t) * first;
            }
        }
        self.text(b, text, size, col, true, align);
    }
    pub fn text(&mut self, b: Box4, s: &str, size: f32, col: u32, bold: bool, align: i32) {
        if s.is_empty() || b[2] <= 1. {
            return;
        }
        let r = self.rect(b);
        let z = self.tr[2];
        let (l, m) = self.fitted_line(s, size, b[2], bold);
        let dx = (r.right - r.left - m.width).max(0.) * (align + 1) as f32 * 0.5;
        let y = r.top + (b[3] * z - m.height) / 2.;
        unsafe {
            let crop = m.width > b[2] * z + 0.25;
            if crop {
                self.target
                    .PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED)
            }
            if self.shadow != 0 {
                self.brush.SetColor(&color(self.shadow));
                for (x1, y1) in [(0., 1.25), (-0.9, 0.35), (0.9, 0.35), (0., -0.7)] {
                    self.target.DrawTextLayout(
                        Vector2 {
                            X: r.left + dx + x1,
                            Y: y + y1,
                        },
                        &l,
                        &self.brush,
                        D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                    )
                }
            }
            self.brush.SetColor(&self.text_color(col));
            self.target.DrawTextLayout(
                Vector2 {
                    X: r.left + dx,
                    Y: y,
                },
                &l,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
            );
            if crop {
                self.target.PopAxisAlignedClip()
            }
        }
    }
    pub fn wrap(
        &mut self,
        [x, y, width]: [f32; 3],
        s: &str,
        size: f32,
        col: u32,
        bold: bool,
    ) -> f32 {
        if s.is_empty() {
            return 0.;
        }
        let (l, m) = self.layout(s, size, width, bold, true);
        unsafe {
            if self.shadow != 0 {
                self.brush.SetColor(&color(self.shadow));
                for (dx, dy) in [(-0.8, 0.2), (0.8, 0.2), (0., 1.2), (0., -0.65)] {
                    self.target.DrawTextLayout(
                        Vector2 {
                            X: x + dx,
                            Y: y + dy,
                        },
                        &l,
                        &self.brush,
                        D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                    )
                }
            }
            self.brush.SetColor(&self.text_color(col));
            self.target.DrawTextLayout(
                Vector2 { X: x, Y: y },
                &l,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
            )
        }
        m.height
    }
    pub fn icon(&mut self, b: Box4, glyph: char, col: u32) {
        let f = std::mem::replace(&mut self.font, "Segoe MDL2 Assets".into());
        self.text(b, &glyph.to_string(), b[3].min(16.), col, false, 0);
        self.font = f;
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
    pub fn set_cover(&mut self, pixels: Option<&crate::media::Cover>) {
        let Some(pixels) = pixels else {
            if let Some((_, bitmap)) = self.cover.take() {
                self.old_cover = Some(bitmap);
                self.fade = std::time::Instant::now();
            }
            return;
        };
        if self
            .cover
            .as_ref()
            .is_some_and(|(old, _)| std::sync::Arc::ptr_eq(old, pixels))
        {
            return;
        }
        use crate::media::SIDE;
        if let Some((_, bitmap)) = self.cover.take() {
            self.old_cover = Some(bitmap);
        }
        if pixels.len() != (SIDE * SIDE * 4) as usize {
            return;
        }
        let size = D2D_SIZE_U {
            width: SIDE,
            height: SIDE,
        };
        if let Ok(bitmap) = unsafe {
            self.target.CreateBitmap(
                size,
                Some(pixels.as_ptr().cast()),
                SIDE * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: FORMAT,
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
        } {
            self.fade = std::time::Instant::now();
            self.cover = Some((pixels.clone(), bitmap));
        }
    }
    #[cfg(test)]
    pub fn lyric_pixels(&self) -> usize {
        let d = self.dib.as_ref().unwrap();
        let mut count = 0;
        for y in ((7. + 48. * 1.05) * self.dpi) as i32..((7. + 85. * 1.05) * self.dpi) as i32 {
            for x in 10..d.size.cx - 10 {
                let pixel = unsafe { GetPixel(d.dc, x, y) }.0;
                if pixel != u32::MAX && pixel & 255 > 65 {
                    count += 1;
                }
            }
        }
        count
    }
    pub fn thumbnail(&self, b: Box4, t: &crate::clip_history::Thumbnail) {
        let (w, h) = (t.w, t.h);
        if w == 0 || h == 0 || w as u64 * h as u64 != (t.pixels.len() / 4) as u64 {
            return;
        }
        let z = (b[2] / w as f32).min(b[3] / h as f32);
        let (dw, dh) = (w as f32 * z, h as f32 * z);
        let r = self.rect([b[0] + (b[2] - dw) * 0.5, b[1] + (b[3] - dh) * 0.5, dw, dh]);
        unsafe {
            if let Ok(bitmap) = self.target.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(t.pixels.as_ptr().cast()),
                w * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: FORMAT,
                    dpiX: 96.,
                    dpiY: 96.,
                },
            ) {
                self.target.DrawBitmap(
                    &bitmap,
                    Some(&r),
                    self.strength,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
    }
    pub fn draw_cover(&mut self, b: Box4) -> bool {
        let t = if self.motion {
            (self.fade.elapsed().as_secs_f32() * self.speed / 0.32).min(1.)
        } else {
            1.
        };
        if t >= 1. {
            self.old_cover = None;
        }
        if let Some(old) = &self.old_cover {
            self.transitioning = true;
            unsafe {
                self.target.DrawBitmap(
                    old,
                    Some(&self.rect(b)),
                    self.strength * (1. - t),
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
        let Some((_, bitmap)) = &self.cover else {
            return self.old_cover.is_some();
        };
        self.transitioning |= t < 1.;
        unsafe {
            self.target.DrawBitmap(
                bitmap,
                Some(&self.rect(b)),
                self.strength * t,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        true
    }
    pub fn trim(&mut self, all: bool) {
        if all {
            self.lyrics = Default::default();
            self.cover = None;
            self.old_cover = None;
            self.labels.clear();
        }
        self.atlas = None;
        self.bitmaps
            .retain(|name, _| !all && matches!(name.as_str(), "audio" | "pad"));
        if all {
            self.layouts.clear();
            self.layouts.shrink_to_fit()
        }
    }
    pub fn image(&mut self, b: Box4, name: &str, frame: Option<usize>, opacity: f32) {
        unsafe {
            let bounds = self.rect(b);
            let px = if frame.is_some() {
                [0, 0]
            } else {
                [
                    (b[2] * self.tr[2] * self.dpi).round().max(1.) as u32,
                    (b[3] * self.tr[2] * self.dpi).round().max(1.) as u32,
                ]
            };
            if self.bitmaps.get(name).is_none_or(|(old, _)| *old != px) {
                let Some(bytes) = asset(&format!("/{name}.png")) else {
                    return;
                };
                let mut img = if let Some(idx) = frame {
                    let Some(mut atlas) = crate::atlas::Atlas::load(bytes) else {
                        return;
                    };
                    let Some(raw) = atlas.frame(idx) else { return };
                    let Some(img) = image::RgbaImage::from_raw(96, 96, raw.to_vec()) else {
                        return;
                    };
                    self.atlas = Some((name.to_owned(), atlas, idx));
                    img
                } else {
                    let Ok(img) = image::load_from_memory(bytes) else {
                        return;
                    };
                    let mut img = img.into_rgba8();
                    for p in img.pixels_mut() {
                        p.0.swap(0, 2);
                        for i in 0..3 {
                            p[i] = (p[i] as u16 * p[3] as u16 / 255) as u8
                        }
                    }
                    img
                };
                // Filter devices just once per output size, in premultiplied BGRA.
                if frame.is_none() {
                    let scale =
                        (px[0] as f32 / img.width() as f32).min(px[1] as f32 / img.height() as f32);
                    img = image::imageops::resize(
                        &img,
                        (scale * img.width() as f32).round().max(1.) as u32,
                        (scale * img.height() as f32).round().max(1.) as u32,
                        image::imageops::FilterType::Lanczos3,
                    );
                    for pixel in img.pixels_mut() {
                        let alpha = pixel[3];
                        for ch in &mut pixel.0[..3] {
                            *ch = (*ch).min(alpha)
                        }
                    }
                }
                let size = D2D_SIZE_U {
                    width: img.width(),
                    height: img.height(),
                };
                let Ok(bmp) = self.target.CreateBitmap(
                    size,
                    Some(img.as_ptr().cast()),
                    size.width * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: FORMAT,
                        dpiX: 96.,
                        dpiY: 96.,
                    },
                ) else {
                    return;
                };
                if frame.is_some() {
                    self.bitmaps
                        .retain(|k, _| matches!(k.as_str(), "audio" | "pad"))
                }
                self.bitmaps.insert(name.into(), (px, bmp));
            }
            let bmp = &self.bitmaps[name].1;
            let size = bmp.GetSize();
            if let (Some(idx), Some((key, atlas, prev))) = (frame, self.atlas.as_mut())
                && key == name
                && *prev != idx
            {
                let Some(raw) = atlas.frame(idx) else { return };
                if bmp
                    .CopyFromMemory(None, raw.as_ptr().cast(), 96 * 4)
                    .is_err()
                {
                    return;
                }
                *prev = idx;
            }
            let (sw, sh, left, top) = (size.width, size.height, 0., 0.);
            let scale = if frame.is_some() {
                (b[2] / sw).min(b[3] / sh) * self.tr[2] * self.dpi
            } else {
                1.
            };
            let width = (sw * scale).round();
            let height = (sh * scale).round();
            let x = (((bounds.left + bounds.right) * self.dpi - width) * 0.5).round();
            let y = (((bounds.top + bounds.bottom) * self.dpi - height) * 0.5).round();
            let dst = D2D_RECT_F {
                left: x / self.dpi,
                top: y / self.dpi,
                right: (x + width) / self.dpi,
                bottom: (y + height) / self.dpi,
            };
            self.target.DrawBitmap(
                bmp,
                Some(&dst),
                self.strength * opacity,
                if frame.is_some() {
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR
                } else {
                    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR
                },
                Some(&D2D_RECT_F {
                    left,
                    top,
                    right: left + sw,
                    bottom: top + sh,
                }),
            );
        }
    }
}

#[cfg(test)]
impl Canvas {
    pub fn export_test_frame(&self, path: &std::path::Path) {
        let d = self.dib.as_ref().unwrap();
        let image = image::RgbImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            let pixel = unsafe {
                GetPixel(
                    d.dc,
                    (x as f32 * self.dpi) as i32,
                    (y as f32 * self.dpi) as i32,
                )
            }
            .0;
            image::Rgb([pixel as u8, (pixel >> 8) as u8, (pixel >> 16) as u8])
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
