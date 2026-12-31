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
pub const INK: u32 = 0xff14283b;
pub const LINE: u32 = 0x32ffffff;
pub const UI: &str = "Microsoft YaHei UI";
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
unsafe extern "system" fn keep_layer(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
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
pub fn stable_settings(w: &Window) {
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
    #[cfg(debug_assertions)]
    ptr: *mut u8,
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
                #[cfg(debug_assertions)]
                ptr: ptr.cast(),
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
    fn value(&self) -> f32 {
        let t = (self.start.elapsed().as_secs_f32() / 0.32).min(1.);
        self.to + (self.from - self.to) * (1. - t).powi(3)
    }
}
pub struct Canvas {
    meters: [Option<Meter>; 4],
    pub transitioning: bool,

    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    write: IDWriteFactory,
    layouts: HashMap<(String, String, i32, i32, bool, bool), IDWriteTextLayout>,
    bitmaps: HashMap<String, ([u32; 2], ID2D1Bitmap)>,
    atlas: Option<(String, crate::atlas::Atlas, usize)>,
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
                target,
                write,
                brush,
                layouts: HashMap::new(),
                bitmaps: HashMap::new(),
                meters: [None, None, None, None],
                transitioning: false,
                atlas: None,
                opacity: 255,
                dib: None,
                client: RECT::default(),
                cover: None,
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
                from: if motion { entry.value() } else { target },
                to: target,
                start: std::time::Instant::now(),
            };
        }
        let value = entry.value();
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
            self.dpi = w.scale_factor() as f32;
            self.w = x as f32 / self.dpi;
            self.h = y as f32 / self.dpi;
            self.tr = [0., 0., 1.];
            self.shadow = 0;
            self.hits.clear();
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
                self.target.BindDC(d.dc, &client)?;
                self.client = client;
                self.dib = Some(d);
            }
            self.target.SetDpi(96. * self.dpi, 96. * self.dpi);
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0)));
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
    #[cfg(debug_assertions)]
    pub fn snapshot(&self, path: &str) {
        let d = self.dib.as_ref().unwrap();
        let mut px =
            unsafe { std::slice::from_raw_parts(d.ptr, (d.size.cx * d.size.cy * 4) as usize) }
                .to_vec();
        for b in px.chunks_exact_mut(4) {
            b.swap(0, 2);
            let a = b[3] as u32;
            if a > 0 {
                for v in &mut b[..3] {
                    *v = ((*v as u32 * 255 / a).min(255)) as u8
                }
            }
        }
        image::save_buffer(
            path,
            &px,
            d.size.cx as _,
            d.size.cy as _,
            image::ColorType::Rgba8,
        )
        .unwrap();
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
    pub fn boxed(&self, b: Box4, r: f32, v: u32, edge: u32) {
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
    pub fn text(&mut self, b: Box4, s: &str, size: f32, col: u32, bold: bool, align: i32) {
        if s.is_empty() || b[2] <= 1. {
            return;
        }
        let r = self.rect(b);
        let z = self.tr[2];
        let (mut l, mut m) = self.layout(s, size * z, b[2] * z, bold, false);
        if m.width > b[2] * z {
            let n = (size * b[2] * z / m.width).max(size * 0.72);
            (l, m) = self.layout(s, n * z, b[2] * z, bold, false)
        }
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
            self.brush.SetColor(&color(col));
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
        x: f32,
        y: f32,
        width: f32,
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
            self.brush.SetColor(&color(col));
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
    pub fn set_cover(&mut self, pixels: Option<&crate::media::Cover>) {
        let Some(pixels) = pixels else {
            self.cover = None;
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
        self.cover = None;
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
            self.cover = Some((pixels.clone(), bitmap));
        }
    }
    pub fn draw_cover(&self, b: Box4) -> bool {
        let Some((_, bitmap)) = &self.cover else {
            return false;
        };
        unsafe {
            self.target.DrawBitmap(
                bitmap,
                Some(&self.rect(b)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        true
    }
    pub fn trim(&mut self, all: bool) {
        if all {
            self.cover = None;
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
                let mut img = if frame.is_some() {
                    let Some(mut atlas) = crate::atlas::Atlas::load(bytes) else {
                        return;
                    };
                    let idx = frame.unwrap();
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
            if let (Some(idx), Some((key, atlas, prev))) = (frame, self.atlas.as_mut()) {
                if key == name && *prev != idx {
                    let Some(raw) = atlas.frame(idx) else { return };
                    if bmp
                        .CopyFromMemory(None, raw.as_ptr().cast(), 96 * 4)
                        .is_err()
                    {
                        return;
                    }
                    *prev = idx;
                }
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
                opacity,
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
