use super::*;
impl Canvas {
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
    pub(crate) fn contrast_label(&mut self, b: Box4, text: &str, background: u32) {
        let [_, r, g, blue] = themed(self.theme, background).to_be_bytes();
        let light = 299 * r as u32 + 587 * g as u32 + 114 * blue as u32 >= 145000;
        let tint = self.tint.take();
        let shadow = std::mem::take(&mut self.shadow);
        self.text(b, text, 12., if light { INK } else { WHITE }, true, 0);
        self.shadow = shadow;
        self.tint = tint;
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
}
