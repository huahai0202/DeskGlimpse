use crate::{V, paint::*, ui::s};
const LYRIC_ROW: f32 = 19.;
const COVER_SIZE: f32 = 44.;
const PLAYER_CENTER: f32 = 10. + COVER_SIZE / 2.;
fn karaoke(
    c: &mut Canvas,
    [w, y]: [f32; 2],
    [ms, end]: [i64; 2],
    double: bool,
    col: u32,
    accent: u32,
    playing: bool,
) {
    let lines = c.lyrics.clone();
    let count = if double { 2 } else { 1 };
    let row = LYRIC_ROW;
    let top = y - 4. - row * count as f32;
    let clip = c.clip_y;
    c.clip([4., top, w - 8., row * count as f32]);
    let current = crate::lyrics::current(&lines, ms);
    if let Some(i) = current.filter(|&i| !lines[i].text.is_empty()) {
        let active = &lines[i];
        let until = lines.get(i + 1).map_or(end, |l| l.start);
        let span = (260. / c.speed).min(((until - active.start) as f32 * 0.55).max(1.));
        // A one-row slide would briefly pair a translation with the wrong lyric.
        let paired = active.translation.is_some() || (i > 0 && lines[i - 1].translation.is_some());
        let t = if !paired && c.motion && playing && c.scrub.is_none() && i > 0 {
            ((ms - active.start) as f32 / span).clamp(0., 1.)
        } else {
            1.
        };
        let slide = (1. - t).powi(3);
        c.transitioning |= slide > 0.;
        let rect = |delta: f32| [4., top + (delta + slide) * row, w - 8., row];
        if slide > 0. {
            c.lyric_line(rect(-1.), &lines[i - 1], accent, accent, slide, None);
        }
        let progress = active.highlight(ms, until);
        let color = if progress.is_some() { col } else { accent };
        c.lyric_line(
            rect(0.),
            active,
            color,
            accent,
            1. - slide * if double { 0.42 } else { 1. },
            progress,
        );
        if double && let Some(translation) = active.translation.as_deref() {
            c.lyric_line(rect(1.), translation, col, accent, 0.82, None);
        } else if double
            && let Some(next) = lines[i + 1..].iter().find(|line| !line.text.is_empty())
        {
            c.lyric_line(rect(1.), next, col, accent, 0.58 * (1. - slide), None);
        }
    } else {
        // A blank timestamp is a rest. Preview the upcoming real cue
        // without highlighting it early or treating it as a translation.
        let start = current.map_or(0, |i| i + 1);
        if let Some(next) = lines[start..].iter().find(|line| !line.text.is_empty()) {
            c.lyric_line([4., top, w - 8., row], next, col, accent, 0.62, None);
            if double && let Some(translation) = next.translation.as_deref() {
                c.lyric_line(
                    [4., top + row, w - 8., row],
                    translation,
                    col,
                    accent,
                    0.48,
                    None,
                );
            }
        } else {
            c.text([4., top, w - 8., row], "尾奏", 11.5, accent, false, 0);
        }
    }
    c.pop();
    c.clip_y = clip;
}
// Reserve the scrubber and the configured lyric rows before asynchronous
// metadata arrives. A pending clock must not move the widget or its hit targets.
fn progress_slot(data: &V) -> bool {
    data["o"]["Lyrics"] == true || data["media"]["timeline"].is_object()
}
pub fn media_height(data: &V) -> f32 {
    if !s(&data["media"]["title"]).is_empty() {
        let base = 14. + COVER_SIZE;
        let rows = if data["o"]["Lyrics"] != true {
            0.
        } else if data["o"]["TwoLines"] == true {
            2.
        } else {
            1.
        };
        base + rows * LYRIC_ROW + if progress_slot(data) { 8. } else { 0. }
    } else {
        0.
    }
}
pub(super) fn height(data: &V) -> f32 {
    let h = media_height(data);
    if h > 0. {
        h - 10.
    } else if crate::grid::ids(&data["o"]).len() == 1 || data["organize"] == true {
        44.
    } else {
        0.
    }
}
pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        data,
        w,
        preview,
        fg: col,
        ..
    }: super::View,
) {
    let o = &data["o"];
    let dark = col == INK;
    let smooth = o["Motion"] == true && !preview;
    let media_h = media_height(data);
    if media_h == 0. {
        // Keep an accessible settings entry even with no Windows media session.
        c.icon(
            [4., 12., 23., 19.],
            '\u{e8d6}',
            if dark { 0xff005a80 } else { ACC },
        );
        c.text([37., 4., w - 82., 35.], "等待音乐播放", 14., col, true, -1);
        let b = [w - 36., 4., 36., 36.];
        if !preview {
            c.hit(b, "settings");
        }
        c.icon([w - 29., 13., 22., 18.], '\u{e713}', col);
    }
    if media_h > 0. {
        let h = -10.;
        let total = h + media_h;
        let media = &data["media"];
        let artist = s(&media["artist"]);
        let accent = if dark { 0xff005a80 } else { 0xff8ee1ff };
        let center = h + PLAYER_CENTER;
        let art = [1., h + 10., COVER_SIZE, COVER_SIZE];
        if !preview {
            c.hit(art, "expand:Media");
        }
        let text_x = if c.draw_cover(art) {
            c.boxed(art, 8., 0, 0x38ffffff);
            11. + COVER_SIZE
        } else {
            c.icon([0., center - 8., 24., 16.], '\u{e8d6}', accent);
            31.
        };
        let narrow = w < 200.;
        let buttons_x = if narrow { (w - 108.) / 2. } else { w - 108. };
        let text_width = (if narrow { w - 2. } else { buttons_x - 5. }) - text_x;
        let cy = if narrow { h + 74. } else { center };
        let playing = media["playing"] == true;
        for (index, (key, glyph)) in [
            ("prev", '\u{e892}'),
            ("toggle", if playing { '\u{e769}' } else { '\u{e768}' }),
            ("next", '\u{e893}'),
        ]
        .into_iter()
        .enumerate()
        {
            let b = [buttons_x + index as f32 * 36., cy - 17., 34., 34.];
            let enabled = media[key] == true;
            let hot = enabled
                && !preview
                && inside(
                    [
                        c.tr[0] + b[0] * c.tr[2],
                        c.tr[1] + b[1] * c.tr[2],
                        b[2] * c.tr[2],
                        b[3] * c.tr[2],
                    ],
                    c.mouse,
                );
            let primary = index == 1;
            let tint = if dark { 0x000f2436 } else { 0x00ffffff };
            let alpha = if hot {
                0x50
            } else if primary && enabled {
                0x27
            } else {
                1
            };
            c.boxed(
                b,
                17.,
                (alpha << 24) | tint,
                if primary && enabled { 0x49ffffff } else { 0 },
            );
            c.icon(
                [b[0] + 6., cy - 8., 22., 16.],
                glyph,
                if !enabled {
                    0x66ffffff & (col | 0xff000000)
                } else if primary {
                    accent
                } else {
                    col
                },
            );
            if !preview {
                if enabled {
                    c.hit(b, format!("component:Media:{key}"))
                } else {
                    c.hit(b, "disabled")
                }
            }
        }
        c.font = UI.into();
        let mut times = None;
        if let Some((fraction, duration)) =
            crate::media::progress(media, chrono::Utc::now().timestamp_millis())
        {
            let y = total - 4.;
            let line = [2., y - 5., w - 4., 10.];
            let seek = media["timeline"]["seek"] == true;
            let [ox, oy, z] = c.tr;
            let hit = [ox + line[0] * z, oy + line[1] * z, line[2] * z, line[3] * z];
            let hover = !preview && inside(hit, c.mouse);
            let active = hover || c.scrub.is_some();
            let point = if seek && hover {
                ((c.mouse.0 - hit[0]) / hit[2]).clamp(0., 1.)
            } else {
                fraction
            };
            let position = c.scrub.unwrap_or(fraction);
            let len = line[2] * position;
            let expanded = c.meter(4, if active && seek { 1. } else { 0. }, smooth);
            let height = 2. + expanded * 1.8;
            let tint = if dark { 0xff08698b } else { 0xff86dafa };
            if o["Lyrics"] == true && !c.lyrics.is_empty() {
                let ms = (position as f64 * duration * 1000.).round() as i64;
                karaoke(
                    c,
                    [w, y],
                    [ms, (duration * 1000.) as i64],
                    o["TwoLines"] == true,
                    col,
                    accent,
                    playing,
                );
            } else if o["Lyrics"] == true {
                let retry = data["lyricMiss"] == true;
                let message = if retry {
                    "未匹配同步歌词 · 点击重试"
                } else {
                    "正在匹配歌词…"
                };
                let rect = [
                    4.,
                    y - 4. - LYRIC_ROW * if o["TwoLines"] == true { 2. } else { 1. },
                    w - 8.,
                    LYRIC_ROW,
                ];
                c.text(rect, message, 11.5, accent, false, 0);
                if !preview && retry {
                    c.hit(rect, "lyric_retry");
                }
            }
            c.fill(
                [line[0], y - height / 2., line[2], height],
                height / 2.,
                if dark { 0x440b2233 } else { 0x52ffffff },
            );
            c.fill([line[0], y - height / 2., len, height], height / 2., tint);
            let radius = 2.2 + expanded * 1.7;
            let dot = (line[0] + len).clamp(radius, w - radius);
            c.boxed(
                [dot - radius, y - radius, 2. * radius, 2. * radius],
                radius,
                if dark { INK } else { WHITE },
                0x30000000,
            );
            if active {
                let seconds = |v: f64| {
                    let t = v as u64;
                    if t >= 3600 {
                        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
                    } else {
                        format!("{}:{:02}", t / 60, t % 60)
                    }
                };
                times = Some(format!(
                    "{}  /  {}",
                    seconds(duration * c.scrub.unwrap_or(point) as f64),
                    seconds(duration)
                ));
                if seek && c.scrub.is_none() {
                    let x = line[0] + point * line[2];
                    c.fill([x - 1.5, y - 2.5, 3., 5.], 1.5, col);
                }
            }
            if !preview {
                c.fill(line, 0., crate::ui::HIT_ALPHA);
                c.hit(
                    line,
                    if seek {
                        "component:Media:seek"
                    } else {
                        "disabled"
                    },
                );
            }
        } else if progress_slot(data) {
            c.fill(
                [2., total - 5., w - 4., 2.],
                1.,
                if dark { 0x440b2233 } else { 0x52ffffff },
            );
            if !preview {
                c.hit([2., total - 9., w - 4., 10.], "disabled");
            }
        }
        c.rolling(
            4,
            [text_x, center - 20., text_width, 22.],
            s(&media["title"]),
            14.,
            col,
            -1,
        );
        let subtitle = if artist.is_empty() {
            if playing { "正在播放" } else { "已暂停" }
        } else {
            artist
        };
        c.song_text(
            [text_x, center + 1., text_width, 18.],
            times.as_deref().unwrap_or(subtitle),
            11.5,
            accent,
            false,
        );
        c.font = s(&o["Font"]).into();
    }
}
