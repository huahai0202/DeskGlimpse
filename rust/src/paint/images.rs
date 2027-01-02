use super::*;
impl Canvas {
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
    pub(crate) fn snapshot(&self, img: &image::RgbaImage) -> Result<ID2D1Bitmap> {
        unsafe {
            self.target.CreateBitmap(
                D2D_SIZE_U {
                    width: img.width(),
                    height: img.height(),
                },
                Some(img.as_ptr().cast()),
                img.width() * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: FORMAT,
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
        }
    }
    pub(crate) fn draw_snapshot(&self, b: Box4, bmp: &ID2D1Bitmap) {
        unsafe {
            self.target.DrawBitmap(
                bmp,
                Some(&self.rect(b)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        }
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
            .retain(|name, _| !all && matches!(name.as_str(), "audio"));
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
                    self.bitmaps.retain(|k, _| matches!(k.as_str(), "audio"))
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
