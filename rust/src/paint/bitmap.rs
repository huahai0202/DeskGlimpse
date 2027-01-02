use super::*;
pub(super) struct Dib {
    pixels: *mut u8,
    pub(super) dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub(super) size: SIZE,
}
impl Dib {
    pub(super) fn new(width: i32, height: i32) -> Result<Self> {
        // 32-bit rows have no padding. Reject dimensions that overflow a slice
        // or the Windows bitmap byte count before calling GDI.
        if width <= 0
            || height <= 0
            || i64::from(width) * i64::from(height) > i64::from(u32::MAX) / 4
        {
            return Err(E_INVALIDARG.into());
        }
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
            if dc.is_invalid() || ptr.is_null() {
                let error = windows::core::Error::from_win32();
                if !dc.is_invalid() {
                    let _ = DeleteDC(dc);
                }
                let _ = DeleteObject(bmp.into());
                return Err(error);
            }
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            if old.is_invalid() {
                let error = windows::core::Error::from_win32();
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bmp.into());
                return Err(error);
            }
            Ok(Self {
                dc,
                bmp,
                pixels: ptr.cast(),
                old,
                size: SIZE {
                    cx: width,
                    cy: height,
                },
            })
        }
    }
    /// Call only after drawing has ended. Do not draw into the DC while borrowed.
    pub(super) unsafe fn pixels(&self) -> Result<&[u8]> {
        unsafe {
            GdiFlush().ok()?;
        }
        let len = self.size.cx as usize * self.size.cy as usize * 4;
        // SAFETY: the constructor owns this top-down BGRA allocation until Drop.
        Ok(unsafe { std::slice::from_raw_parts(self.pixels, len) })
    }
}
// Use a grayscale glyph mask so the editor and the exported PNG share identical pixels.
pub(crate) fn annotation(
    value: &str,
    family: &str,
    size: i32,
    color: u32,
    limit: (u32, u32),
) -> Option<crate::clip_history::Thumbnail> {
    let mut text: Vec<_> = value.encode_utf16().collect();
    if text.is_empty() {
        return None;
    }
    unsafe {
        let scale = if size <= 64 { 3 } else { 2 };
        let font = CreateFontW(
            -size * scale,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            PCWSTR(wide(family).as_ptr()),
        );
        if font.is_invalid() {
            return None;
        }
        let result = (|| {
            let probe = Dib::new(1, 1).ok()?;
            let flags = DT_NOPREFIX | DT_WORDBREAK | DT_EDITCONTROL;
            let mut bounds = RECT {
                right: limit.0 as i32 * scale,
                ..Default::default()
            };
            SelectObject(probe.dc, font.into());
            if DrawTextW(probe.dc, &mut text, &mut bounds, flags | DT_CALCRECT) == 0 {
                return None;
            }
            let (w, h) = (
                (bounds.right + scale - 1) / scale,
                (bounds.bottom + scale - 1) / scale,
            );
            if w <= 0
                || h <= 0
                || w > limit.0 as i32
                || h > limit.1 as i32
                || w as i64 * h as i64 * (scale * scale) as i64 > 12_000_000
            {
                return None;
            }
            let dib = Dib::new(w * scale, h * scale).ok()?;
            SelectObject(dib.dc, font.into());
            SetBkColor(dib.dc, COLORREF(0));
            SetTextColor(dib.dc, COLORREF(0xffffff));
            if DrawTextW(dib.dc, &mut text, &mut bounds, flags) == 0 {
                return None;
            }
            let src = dib.pixels().ok()?;
            let mut pixels = Vec::with_capacity((w * h * 4) as usize);
            let [b, g, r, _] = color.to_le_bytes();
            for y in 0..h {
                for x in 0..w {
                    let mut sum = 0;
                    for j in 0..scale {
                        for i in 0..scale {
                            sum += src[(((y * scale + j) * w * scale + x * scale + i) * 4) as usize]
                                as i32;
                        }
                    }
                    let alpha = (sum / (scale * scale)) as u8;
                    let channel = |c: u8| (c as u16 * alpha as u16 / 255) as u8;
                    pixels.extend_from_slice(&[channel(b), channel(g), channel(r), alpha]);
                }
            }
            Some(crate::clip_history::Thumbnail {
                w: w as u32,
                h: h as u32,
                pixels,
            })
        })();
        let _ = DeleteObject(font.into());
        result
    }
}
// Capture one frozen frame. Pixels are top-down, opaque BGRA throughout the editor.
pub(crate) fn screen_pixels(x: i32, y: i32, w: i32, h: i32) -> Result<image::RgbaImage> {
    unsafe {
        let dib = Dib::new(w, h)?;
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        let copied = BitBlt(dib.dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
        copied?;
        let mut pixels = dib.pixels()?.to_vec();
        for alpha in pixels.iter_mut().skip(3).step_by(4) {
            *alpha = 255;
        }
        Ok(image::RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap())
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

#[test]
fn invalid_bitmap_dimensions_fail_before_allocation() {
    for (width, height) in [(0, 10), (12, -1), (1, i32::MIN), (i32::MAX, 4)] {
        assert!(Dib::new(width, height).is_err());
    }
}
