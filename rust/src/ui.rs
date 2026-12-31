use crate::{V, paint::*};
use chrono::{Datelike, Local};
pub fn menu(c: &mut Canvas) {
    c.boxed([0.5, 0.5, c.w - 1., c.h - 1.], 14., 0x40071324, 0x65ffffff);
    c.fill([15., c.h * 0.5 - 0.5, c.w - 30., 1.], 0., LINE);
    c.shadow = 0xe0000000;
    for (y, cmd, label, glyph, tint, hover) in [
        (5., "settings", "设置", '\u{e713}', 0xffa1dfff, 0x64417faa),
        (
            c.h - 43.,
            "exit",
            "退出",
            '\u{e7e8}',
            0xffffbdb9,
            0x64b04152,
        ),
    ] {
        let b = [5., y, c.w - 10., 38.];
        c.hit(b, cmd);
        if inside(b, c.mouse) {
            c.fill(b, 10., hover);
        }
        c.icon([15., y, 24., 38.], glyph, tint);
        c.text([49., y, c.w - 60., 38.], label, 14., WHITE, true, -1);
    }
    c.shadow = 0;
}
pub fn s(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn n(v: &V) -> f32 {
    v.as_f64().unwrap_or_default() as f32
}
fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn joined(v: &V) -> String {
    list(v).iter().map(s).collect::<Vec<_>>().join(" · ")
}
fn sky(code: &V) -> &'static str {
    match s(code).parse::<i32>().unwrap_or(n(code) as i32) {
        100 => "Sun",
        150 => "Moon",
        101..=103 => "PartlySunny",
        151..=153 => "PartlyCloudy",
        104 => "Cloud",
        300 | 350 => "Shower",
        301 | 351 => "Downpour",
        302 | 303 => "Storm",
        304 => "Hail",
        305 | 314 => "LightRain",
        306 | 315 | 399 => "Rain",
        309 => "Drizzle",
        313 => "Freezing",
        307..=308 | 310..=312 | 316..=318 => "HeavyRain",
        400 => "LightSnow",
        407 | 457 => "SnowShower",
        402 | 403 | 409 | 410 => "HeavySnow",
        401 | 404..=406 | 408 | 411..=456 | 458..=499 => "Snow",
        500..=515 => "Fog",
        _ => "Unknown",
    }
}
// Alpha zero passes mouse events through a Win32 layered window.
const HIT_ALPHA: u32 = 0x01000000;
fn tone(v: &V, dark: bool) -> u32 {
    if dark {
        return match v["rank"].as_u64() {
            Some(4) => 0xffad172c,
            Some(3) => 0xff8a4100,
            Some(2) => 0xff805400,
            _ => 0xff005683,
        };
    }
    match v["rank"].as_u64() {
        Some(4) => 0xffff8583,
        Some(3) => 0xffffab65,
        Some(2) => 0xffffdb78,
        _ => 0xff88dfff,
    }
}
fn pulse(frame: usize) -> f32 {
    ((frame as f32 * std::f32::consts::PI / FPS as f32).cos() + 1.) / 2.
}
pub fn device_name<'a>(o: &'a V, v: &'a V, pad: bool) -> &'a str {
    let custom = s(&o[if pad { "PadName" } else { "AudioName" }]).trim();
    if !custom.is_empty() {
        custom
    } else if pad {
        "黑武士4"
    } else {
        v["name"]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or("蓝牙耳机")
    }
}
fn battery(c: &mut Canvas, v: &V, k: &str, [x, y]: [f32; 2], col: u32, frame: usize, o: &V) {
    let pad = k == "pad";
    let pct = v["pct"].as_i64();
    let lvl = v["level"].as_u64();
    let status = s(&v["status"]);
    let mode = if o["ShowMode"] == true {
        s(&v["mode"])
    } else {
        ""
    };
    let link = s(&v["link"]);
    let subtitle = if pad && !mode.is_empty() && v["online"] == true {
        let detail = match status {
            "已连接" => link,
            _ => status,
        };
        if detail.is_empty() {
            mode.to_owned()
        } else {
            format!("{mode} · {detail}")
        }
    } else {
        status.to_owned()
    };
    let online = v["online"] == true;
    let name = device_name(o, v, pad);
    let accent = if !online {
        if status == "已识别" {
            0xffffd181
        } else {
            0xffacb9c5
        }
    } else {
        match (pct, lvl) {
            (Some(..=10), _) | (_, Some(0)) => 0xffff7676,
            (Some(..=20), _) | (_, Some(1)) => 0xffffcc72,
            _ => 0xff73d7ff,
        }
    };
    let opacity = c.meter(
        2 + pad as usize,
        if online { 1. } else { 0.45 },
        o["Motion"] == true,
    );
    c.image([x, y, 49., 41.], k, None, opacity);
    c.text([x + 58., y, 99., 20.], name, 15., col, true, -1);
    if status == "充电中" {
        c.icon([x + 55., y + 23., 13., 13.], '\u{e945}', accent);
        c.fill(
            [x + 56., y + 22., 12., 15.],
            6.,
            ((pulse(frame) * 70.) as u32) << 24 | accent & 0xffffff,
        )
    } else {
        c.fill([x + 58., y + 27., 6., 6.], 3., accent)
    }
    let old_font = (pad && !mode.is_empty()).then(|| std::mem::replace(&mut c.font, UI.into()));
    c.text(
        [x + 71., y + 20., 90., 20.],
        &subtitle,
        if pad && !mode.is_empty() { 11. } else { 12. },
        if pct.is_some_and(|i| i <= 20) {
            accent
        } else {
            col
        },
        true,
        -1,
    );
    if let Some(font) = old_font {
        c.font = font;
    }
    let val = pct.map(|p| format!("{p}%")).unwrap_or_else(|| {
        lvl.and_then(|i| ["空", "低", "中", "满"].get(i as usize))
            .unwrap_or(&"—")
            .to_string()
    });
    c.rolling(
        pad as usize,
        [x + 163., y + 2., 53., 36.],
        &val,
        22.,
        col,
        1,
    );
    let bar = [x + 3., y + 54., 213., 5.];
    c.fill([bar[0] - 1., bar[1] - 1., 215., 7.], 3.5, 0x6506111f);
    c.fill(bar, 2.5, if online { 0x889daebb } else { 0xd5c8d3dd });
    let f = pct
        .map(|p| p as f32 / 100.)
        .unwrap_or(lvl.unwrap_or(0) as f32 / 3.)
        .clamp(0., 1.);
    let unknown = pct.is_none() && lvl.is_none();
    let width = if unknown {
        c.reset_meter(pad as usize);
        bar[2]
    } else {
        let width = bar[2] * c.meter(pad as usize, f, o["Motion"] == true);
        c.fill([bar[0], bar[1], width, 5.], 2.5, accent);
        width
    };
    if status == "充电中" && o["Motion"] == true && width > 4. {
        // Two slow passes per six-second loop, constrained to the filled segment.
        let phase = (frame % (FRAMES / 2)) as f32 / (FRAMES / 2) as f32;
        let radius = (width * 0.32).min(32.);
        let center = phase * (width + 2. * radius) - radius;
        for i in 0..12 {
            let r = radius * (1. - i as f32 / 12.);
            let left = (center - r).max(0.);
            let right = (center + r).min(width);
            if right > left {
                c.fill(
                    [bar[0] + left, bar[1] + 0.4, right - left, 4.2],
                    2.1,
                    0x19ffffff,
                );
            }
        }
    }
}
struct Layout {
    w: f32,
    h: f32,
    tx: f32,
    ty: f32,
    dx: f32,
    dy: f32,
    my: f32,
    total: f32,
}
fn layout(data: &V) -> Layout {
    let o = &data["o"];
    let l = o["Clock"] == true || o["Weather"] == true;
    let r = o["Audio"] == true || o["Pad"] == true;
    if crate::config::player_only(o) {
        // The player takes the full normal two-column width without a phantom clock row.
        let idle = s(&data["media"]["title"]).is_empty();
        return Layout {
            w: 396.,
            h: 0.,
            tx: 0.,
            ty: 0.,
            dx: 0.,
            dy: 0.,
            my: -10.,
            total: if idle { 44. } else { media_height(data) - 10. },
        };
    }
    let w = match (l, r) {
        (true, true) => 360. + n(&o["Gap"]),
        (false, true) => 216.,
        _ => 144.,
    };
    let h = if o["Clock"] == true && o["Weather"] == true || o["Audio"] == true && o["Pad"] == true
    {
        120. + n(&o["RowGap"])
    } else {
        68.
    };
    let order = s(&o["Order"]);
    let media = media_height(data);
    let rev = o["Reverse"] == true;
    let stacked = media > 0. && order.as_bytes().get(1) == Some(&b'M') && l && r;
    let top =
        (order.starts_with('M') || (!l && order == "TMD") || (!r && order == "DMT")) && media > 0.;
    let first = if top { media + 10. } else { 0. };
    let second = if stacked { h + media + 12. } else { first };
    Layout {
        w,
        h,
        tx: if stacked {
            (w - 144.) / 2.
        } else if rev {
            w - 144.
        } else {
            0.
        },
        dx: if stacked {
            (w - 216.) / 2.
        } else if rev {
            0.
        } else {
            w - 216.
        },
        ty: if rev { second } else { first },
        dy: if rev { first } else { second },
        my: if top { 0. } else { h },
        total: second + h + if !stacked && !top { media } else { 0. },
    }
}
pub fn dimensions(data: &V) -> (f32, f32, f32) {
    let a = layout(data);
    (a.w, a.total, n(&data["o"]["Scale"]) / 100.)
}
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
    let row = 22.;
    let top = y - 6. - row * count as f32;
    let clip = c.clip_y;
    c.clip([4., top, w - 8., row * count as f32]);
    if let Some(i) = crate::lyrics::current(&lines, ms) {
        let active = &lines[i];
        let until = lines.get(i + 1).map_or(end, |l| l.start);
        let span = (260. / c.speed).min(((until - active.start) as f32 * 0.55).max(1.));
        let t = if c.motion && playing && c.scrub.is_none() && i > 0 {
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
        if double && let Some(next) = lines.get(i + 1) {
            c.lyric_line(rect(1.), next, col, accent, 0.58 * (1. - slide), None);
        }
    } else if double && let Some(next) = lines.first() {
        c.lyric_line([4., top + row, w - 8., row], next, col, accent, 0.58, None);
    }
    c.pop();
    c.clip_y = clip;
}
// Reserve the scrubber and the configured lyric rows before asynchronous
// metadata arrives. A pending clock must not move the widget or its hit targets.
fn progress_slot(data: &V) -> bool {
    data["o"]["Lyrics"] == true || data["media"]["timeline"].is_object()
}
fn media_height(data: &V) -> f32 {
    if data["o"]["Media"] == true && !s(&data["media"]["title"]).is_empty() {
        let base = if !crate::config::player_only(&data["o"])
            && data["o"]["Pad"] != true
            && data["o"]["Audio"] != true
        {
            101.
        } else {
            66.
        };
        base + if data["o"]["Lyrics"] == true {
            if data["o"]["TwoLines"] == true {
                46.
            } else {
                24.
            }
        } else {
            0.
        } + if progress_slot(data) { 10. } else { 0. }
    } else {
        0.
    }
}
fn remove_alert(c: &mut Canvas, x: f32, y: f32, a: &V, col: u32) {
    let b = [x, y, 22., 22.];
    let cmd = format!("hide:{}", crate::weather::alert_key(a));
    c.hit(b, &cmd);
    let hover = c.hovered().is_some_and(|h| h.cmd == cmd);
    if hover {
        c.fill(b, 11., 0x42ef6060);
    }
    c.icon(
        [x + 3., y + 6., 16., 10.],
        '\u{e711}',
        if hover {
            col
        } else {
            (col & 0xffffff) | 0xbb000000
        },
    );
}

fn devices(c: &mut Canvas, data: &V, frame: usize, dx: f32, dy: f32, h: f32, col: u32) {
    let o = &data["o"];
    let mid = (h - 60.) / 2.;
    let swap = o["SwapDevices"] == true;
    for (k, other, pad) in [("Audio", "Pad", false), ("Pad", "Audio", true)] {
        if o[k] == true {
            let key = if pad { "pad" } else { "audio" };
            battery(
                c,
                &data[key],
                key,
                [
                    dx,
                    dy + if o[other] != true {
                        mid
                    } else if swap == pad {
                        0.
                    } else {
                        h - 60.
                    },
                ],
                col,
                frame,
                o,
            )
        }
    }
}
pub fn repaint_devices(c: &mut Canvas, data: &V, frame: usize) {
    let a = layout(data);
    let o = &data["o"];
    let dark = data["dark"] == true;
    let z = c.zoom;
    c.tr = [9., 7., z];
    let b = [a.dx - 2., a.dy - 3., 220., a.h + 5.];
    c.clip(b);
    c.erase();
    c.fill([0., 0., a.w, a.total], 0., HIT_ALPHA);
    c.shadow = if dark { 0xaaffffff } else { 0x88020913 };
    c.font = s(&o["Font"]).into();
    devices(
        c,
        data,
        frame,
        a.dx,
        a.dy,
        a.h,
        if dark { INK } else { WHITE },
    );
    c.pop();
    c.tr = [0., 0., 1.];
    c.shadow = 0;
    c.font = UI.into();
}
pub fn widget(c: &mut Canvas, data: &V, frame: usize, preview: bool) -> f32 {
    let o = &data["o"];
    let t = &data["weather"];
    let a = layout(data);
    let (w, h) = (a.w, a.h);
    let smooth = o["Motion"] == true && !preview;
    let ty = c.meter(6, a.ty, smooth);
    let dy = c.meter(7, a.dy, smooth);
    let media_h = media_height(data);
    let dark = data["dark"] == true;
    let col = if dark { INK } else { WHITE };
    c.shadow = if dark { 0xaaffffff } else { 0x88020913 };
    c.font = s(&o["Font"]).into();
    let (x, dx) = (a.tx, a.dx);
    let mid = (h - 60.) / 2.;
    if o["Clock"] == true {
        let y = ty + if o["Weather"] == true { 0. } else { mid };
        let now = Local::now();
        let date = [x, y + 39., 144., 26.];
        c.hit(date, "calendar");
        let hot = c.hovered().is_some_and(|hit| hit.cmd == "calendar");
        if hot {
            c.fill(date, 6., if dark { 0x18132739 } else { 0x17ffffff });
        }
        c.icon(
            [x + 68., y + 45., 17., 14.],
            '\u{e787}',
            if dark { 0xff005a80 } else { ACC },
        );
        c.rolling(
            2,
            [x, y - 9., 144., 56.],
            &now.format("%H:%M").to_string(),
            46.,
            col,
            0,
        );
        c.text(
            [x + 2., y + 42., 65., 20.],
            &now.format("%-m月%-d日").to_string(),
            13.,
            col,
            true,
            -1,
        );
        c.text(
            [x + 86., y + 42., 56., 20.],
            &format!(
                "星期{}",
                ["一", "二", "三", "四", "五", "六", "日"]
                    [now.weekday().num_days_from_monday() as usize]
            ),
            13.,
            col,
            true,
            1,
        )
    }
    if o["Weather"] == true {
        let y = ty + if o["Clock"] == true { h - 60. } else { mid };
        c.image(
            [x + 3., y - 2., 51., 48.],
            sky(&t["condition"]["code"]),
            Some(frame),
            1.,
        );
        let deg = if t["degrees"].is_null() {
            "—".to_owned()
        } else {
            t["degrees"].to_string()
        };
        c.rolling(
            3,
            [x + 56., y - 5., 85., 31.],
            &format!("{deg}°C"),
            24.,
            col,
            0,
        );
        let city = format!(
            "{} · {}",
            s(&o["City"]),
            t["condition"]["text"]
                .as_str()
                .unwrap_or(if t["configured"] != true {
                    "待设置"
                } else if !s(&t["status"]).is_empty() {
                    "重试中"
                } else {
                    "获取中"
                })
        );
        c.text([x + 53., y + 22., 91., 21.], &city, 12., col, true, 0);
        if o["Daily"] == true
            && let [lo, hi] = list(&t["range"])
        {
            c.text(
                [x, y + 46., 34., 16.],
                &format!("{lo}°"),
                13.,
                if dark { INK } else { ACC },
                true,
                1,
            );
            c.text(
                [x + 109., y + 46., 35., 16.],
                &format!("{hi}°"),
                13.,
                if dark { INK } else { 0xffffcf88 },
                true,
                -1,
            );
            c.fill([x + 42., y + 51., 58., 6.], 3., 0x80071426);
            c.fill([x + 43., y + 52., 56., 4.], 2., 0xff89d6ff);
            let f = if n(hi) > n(lo) {
                ((n(&t["degrees"]) - n(lo)) / (n(hi) - n(lo))).clamp(0., 1.)
            } else {
                0.5
            };
            c.fill(
                [x + 43. + 54. * f, y + 52., 56. - 54. * f, 4.],
                2.,
                0xffffc272,
            );
            c.boxed([x + 40. + 54. * f, y + 51., 6., 6.], 3., WHITE, 0x7412263b);
        }
    }
    devices(c, data, frame, dx, dy, h, col);
    let solo = crate::config::player_only(o);
    if solo && media_h == 0. {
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
        let h = a.my;
        let total = h + media_h;
        let media = &data["media"];
        let artist = s(&media["artist"]);
        let accent = if dark { 0xff005a80 } else { 0xff8ee1ff };
        if !solo {
            c.fill(
                [0., h + 6., w, 1.],
                0.,
                if dark { 0x40000000 } else { 0x55ffffff },
            );
        }
        let art = [1., h + 12., 50., 50.];
        let text_x = if c.draw_cover(art) {
            c.boxed(art, 8., 0, 0x38ffffff);
            61.
        } else {
            c.icon([0., h + 29., 24., 16.], '\u{e8d6}', accent);
            31.
        };
        let narrow = w < 200.;
        let buttons_x = if narrow { (w - 108.) / 2. } else { w - 108. };
        let text_width = (if narrow { w - 2. } else { buttons_x - 5. }) - text_x;
        let cy = if narrow { h + 84. } else { h + 37. };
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
                    c.hit(b, format!("media:{key}"))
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
            if data["lyrics"] == true {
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
                c.fill(line, 0., HIT_ALPHA);
                c.hit(line, if seek { "media:seek" } else { "disabled" });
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
            [text_x, h + 16., text_width, 22.],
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
            [text_x, h + 38., text_width, 18.],
            times.as_deref().unwrap_or(subtitle),
            11.5,
            accent,
            false,
        );
        c.font = s(&o["Font"]).into();
    }
    let h = c.meter(8, a.total, smooth).max(a.total);
    if preview || o["Weather"] != true {
        return h;
    }
    let progress = media_h > 0. && a.my + media_h == a.total && progress_slot(data);
    let start = h + if progress { 1. } else { 9. };
    let mut y = start;
    let mut shift = 0.;
    if let Some((idx, time)) = c.removed {
        let t = (time.elapsed().as_secs_f32() * c.speed / 0.24).min(1.);
        if smooth && t < 1. {
            c.transitioning = true;
            let rh = if w < 295. && idx < 3 { 46. } else { 32. };
            shift = rh * (1. - t).powi(3);
        } else {
            c.removed = None
        }
    }
    let alerts = list(&t["alerts"]);
    if o["Warnings"] == true {
        for (i, a) in alerts.iter().take(4).enumerate() {
            if c.removed.is_some_and(|(idx, _)| idx == i) {
                y += shift;
                shift = 0.;
            }
            let extra = i == 3;
            let id = if extra { "" } else { s(&a["id"]) };
            let active = data["selected"] == id;
            let tall = w < 295. && !extra;
            let rh = if tall { 46. } else { 32. };
            let b = [0., y, w, rh];
            let ac = tone(a, dark);
            if !progress || i > 0 {
                c.fill(
                    [0., y, w, 1.],
                    0.,
                    if dark { 0x40000000 } else { 0x55ffffff },
                );
            }
            c.fill(b, 5., HIT_ALPHA);
            let right = if extra { w } else { w - 24. };
            c.hit([0., y, right, rh], format!("alert:{id}"));
            if !extra {
                remove_alert(c, w - 22., y + 4., a, col);
            }
            let title = if extra {
                format!("另有 {} 条预警", alerts.len() - 3)
            } else {
                s(&a["title"]).to_owned()
            };
            let pulse_color = if o["PriorityPulse"] == true && n(&a["rank"]) >= 3. {
                (ac & 0xffffff) | (((160. + 95. * pulse(frame)) as u32) << 24)
            } else {
                ac
            };
            c.icon([1., y + 7., 21., 16.], '\u{e7ba}', pulse_color);
            c.text(
                [26., y + 1., (right - 49.).min(126.), 28.],
                &title,
                13.5,
                ac,
                true,
                -1,
            );
            if !extra {
                let by = format!(
                    "{}{}",
                    if t["stale"] == true {
                        "上次获取 · "
                    } else {
                        ""
                    },
                    s(&a["by"])
                );
                c.text(
                    if tall {
                        [3., y + 23., w - 6., 19.]
                    } else {
                        [154., y + 1., right - 178., 28.]
                    },
                    &by,
                    11.5,
                    col,
                    false,
                    -1,
                )
            }
            c.icon(
                [right - 18., y + 10., 16., 11.],
                if active { '\u{e70e}' } else { '\u{e70d}' },
                col,
            );
            y += rh;
        }
    }
    y += shift;
    let rates = list(&t["rates"]);
    let peak = rates.iter().map(n).fold(0., f32::max);
    if o["RainChart"] == true && peak > 0. {
        c.text([0., y, w, 22.], "未来两小时雨强", 12., col, true, -1);
        let step = w / rates.len() as f32;
        for (i, v) in rates.iter().enumerate() {
            let a = n(v);
            let bar = (a / peak * 32.).max(1.5);
            let left = step * i as f32;
            c.fill(
                [left, y + 56. - bar, step * 0.78, bar],
                2.,
                if a > 0. { 0xff69c9ff } else { 0x99bcd3ec },
            );
            c.tip(
                [left, y + 20., step, 36.],
                "",
                if v.is_null() {
                    "暂无预报".into()
                } else {
                    format!(
                        "{}  {a:.2} mm/h",
                        if a == 0. {
                            "无雨"
                        } else if a < 0.1 {
                            "零星小雨"
                        } else if a < 1. {
                            "小雨"
                        } else if a < 5. {
                            "中雨"
                        } else if a < 15. {
                            "大雨"
                        } else {
                            "暴雨"
                        }
                    )
                },
            )
        }
        for (i, tick) in list(&t["ticks"]).iter().enumerate() {
            c.text(
                [0., y + 58., w, 17.],
                s(tick),
                11.,
                col,
                false,
                i as i32 - 1,
            )
        }
        y += 78.;
    }
    for (key, opt) in [("drop", "Cooling"), ("rain", "Alerts")] {
        if o[opt] == true && !s(&t[key]).is_empty() {
            let msg = format!(
                "{}{}",
                s(&t[key]),
                if key == "rain" && w > 300. {
                    " · 出门记得带伞"
                } else {
                    ""
                }
            );
            let rh = if w < 200. { 44. } else { 30. };
            let b = [0., y, w, rh];
            c.fill(b, 0., 0x01000000);
            c.hit(b, key);
            if w < 200. && msg.chars().count() > 12 {
                let at = msg.char_indices().nth(11).unwrap().0;
                c.text([0., y, w - 20., 22.], &msg[..at], 12., col, true, -1);
                c.text([0., y + 20., w - 20., 22.], &msg[at..], 12., col, true, -1)
            } else {
                c.text([0., y, w - 23., rh], &msg, 13., col, true, -1);
            }
            c.icon([w - 19., y + (rh - 12.) / 2., 18., 12.], '\u{e711}', col);
            y += rh;
        }
    }
    if y == start { h } else { y }
}
pub fn button(c: &mut Canvas, b: Box4, cmd: &str, title: &str, primary: bool) {
    let hot = inside(b, c.mouse);
    c.boxed(
        b,
        8.,
        if primary {
            if hot && !cmd.starts_with("tone:") {
                0xffc8e8ff
            } else {
                ACC
            }
        } else if hot {
            0x23ffffff
        } else {
            0x0cffffff
        },
        if primary { 0 } else { LINE },
    );
    c.text(b, title, 13., if primary { INK } else { WHITE }, true, 0);
    c.hit(b, cmd)
}
pub fn header(c: &mut Canvas, title: &str, settings: bool, dark: bool) {
    let w = c.w;

    let fg = if dark { INK } else { WHITE };
    c.hit([0., 0., w, 53.], "drag");
    c.icon(
        [18., 17., 23., 19.],
        if settings { '\u{e713}' } else { '\u{e7ba}' },
        if dark { 0xff005683 } else { ACC },
    );
    c.text([50., 0., w - 185., 53.], title, 16., fg, true, -1);
    for (i, (cmd, icon)) in [
        ("close", '\u{e8bb}'),
        ("max", '\u{e922}'),
        ("min", '\u{e921}'),
    ]
    .iter()
    .enumerate()
    .take(if settings { 3 } else { 1 })
    {
        let b = [w - 48. - i as f32 * 39., 8., 38., 36.];
        if inside(b, c.mouse) {
            c.fill(b, 8., if i == 0 { 0xc9ce504d } else { LINE })
        }
        c.icon(
            [b[0], 20., 38., 12.],
            *icon,
            if inside(b, c.mouse) { WHITE } else { fg },
        );
        c.hit(b, *cmd)
    }
}
pub fn scroll(c: &mut Canvas, top: f32, h: f32, pos: f32, max: f32) {
    if max <= 0. {
        return;
    }
    let thumb = (h * h / (max + h)).max(26.);
    let y = top + (h - thumb) * pos / max;
    c.fill([c.w - 9., y, 4., thumb], 2., 0x90c8d9eb);
    c.hit([c.w - 16., top, 16., h], "scroll")
}
pub fn alert(c: &mut Canvas, d: &V, pos: f32) -> f32 {
    let t = &d["weather"];
    let w = c.w;
    let h = c.h;
    let dark = d["dark"] == true;
    let fg = if dark { INK } else { WHITE };
    let sub = if dark { 0xff284054 } else { MUTED };
    let accent = if dark { 0xff005683 } else { ACC };
    c.shadow = if dark { 0xafffffff } else { 0x9a030b16 };
    c.fill([0., 0., w, h], 0., HIT_ALPHA);
    header(
        c,
        &format!("{} · 气象预警", s(&d["o"]["City"])),
        false,
        dark,
    );
    c.fill(
        [20., 52., w - 40., 1.],
        0.,
        if dark { 0x51000000 } else { LINE },
    );
    c.clip([0., 54., w, h - 66.]);
    let mut y = 66. - pos;
    if t["stale"] == true {
        y += c.wrap(
            [22., y, w - 44.],
            "预警更新失败，请以当地气象台最新发布为准。",
            13.,
            if dark { 0xff844300 } else { 0xffffca80 },
            false,
        ) + 10.
    }
    let mut alerts: Vec<_> = list(&t["alerts"]).iter().collect();
    alerts.sort_by_key(|a| a["id"] != d["selected"]);
    for a in alerts {
        let title = a["headline"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(s(&a["title"]));
        remove_alert(c, w - 45., y, a, sub);
        y += c.wrap([22., y, w - 70.], title, 16., tone(a, dark), true) + 3.;
        y += c.wrap([22., y, w - 44.], s(&a["by"]), 12., sub, false) + 12.;
        y += c.wrap([22., y, w - 44.], s(&a["description"]), 14., fg, false) + 12.;
        let mut guide = String::new();
        for ch in s(&a["instruction"]).chars() {
            if ch.is_ascii_digit() && guide.trim_end().ends_with(['。', '；']) {
                guide.push('\n')
            }
            guide.push(ch)
        }
        if !guide.is_empty() {
            y += c.wrap([22., y, w - 44.], "防御指南", 14., accent, true) + 4.;
            y += c.wrap([22., y, w - 44.], &guide, 13., fg, false) + 16.
        }
    }
    y += c.wrap([22., y, w - 44.], &joined(&t["source"]), 11.5, sub, false) + 22.;
    c.pop();
    scroll(c, 55., h - 70., pos, (y + pos - h).max(0.));
    y + pos
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, json};
    #[test]
    fn solo_player_has_no_empty_row() {
        let mut state = json!({"o":config::defaults()});
        for k in config::NON_MEDIA {
            state["o"][k] = json!(false);
        }
        for order in ["TDM", "MDT", "DMT"] {
            state["o"]["Order"] = json!(order);
            state["media"] = V::Null;
            assert_eq!(dimensions(&state), (396., 44., 1.));
            state["media"] = json!({"title":"测试","timeline":{"pending":true}});
            state["o"]["Lyrics"] = json!(false);
            assert_eq!(dimensions(&state), (396., 66., 1.));
            state["o"]["Lyrics"] = json!(true);
            state["o"]["TwoLines"] = json!(true);
            assert_eq!(dimensions(&state), (396., 112., 1.));
        }
    }
    #[test]
    fn native_widget_dimensions() {
        let mut state = json!({"o":config::defaults()});
        assert_eq!(dimensions(&state), (396., 136., 1.));
        state["o"]["Audio"] = json!(false);
        state["o"]["Pad"] = json!(false);
        assert_eq!(dimensions(&state), (144., 136., 1.));
        state["o"]["Clock"] = json!(false);
        state["o"]["Scale"] = json!(160);
        assert_eq!(dimensions(&state), (144., 68., 1.6));
    }
    #[test]
    fn orders() {
        for order in ["TDM", "DTM", "MTD", "MDT", "TMD", "DMT"] {
            let mut d = json!({"o":config::defaults(),"media":{"title":"曲目"}});
            d["o"]["Order"] = json!(order);
            d["o"]["Reverse"] = json!(order.find('D') < order.find('T'));
            let a = layout(&d);
            for y in [a.dy, a.ty] {
                assert!(y + a.h <= a.total);
                assert!(y + a.h <= a.my || y >= a.my + media_height(&d));
            }
        }
    }
    #[test]
    fn stable_lyrics_during_track_change() {
        for order in ["TDM", "TMD", "MTD", "DTM", "DMT", "MDT"] {
            for double in [false, true] {
                for narrow in [false, true] {
                    let mut d = json!({"o":config::defaults(),"media":{"title":"旧曲","timeline":{"duration":100000000}},"lyrics":true});
                    d["o"]["Lyrics"] = json!(true);
                    d["o"]["TwoLines"] = json!(double);
                    d["o"]["Order"] = json!(order);
                    if narrow {
                        d["o"]["Pad"] = json!(false);
                        d["o"]["Audio"] = json!(false);
                    }
                    let position = |d: &V| {
                        let a = layout(d);
                        (a.my + media_height(d) - 4., a.total, a.ty, a.dy)
                    };
                    let baseline = position(&d);
                    d["media"]["title"] = json!("新曲");
                    for clock in [
                        V::Null,
                        json!({"pending":true}),
                        json!({"duration":200000000}),
                    ] {
                        d["media"]["timeline"] = clock;
                        for loaded in [false, true] {
                            d["lyrics"] = json!(loaded);
                            assert_eq!(position(&d), baseline);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn media_row_only_when_active() {
        let mut state =
            json!({"o":config::defaults(),"media":{"title":"测试曲目","artist":"测试艺人"}});
        assert_eq!(dimensions(&state), (396., 202., 1.));
        state["o"]["Media"] = json!(false);
        assert_eq!(dimensions(&state), (396., 136., 1.));
        state["o"]["Media"] = json!(true);
        state["media"] = V::Null;
        assert_eq!(dimensions(&state), (396., 136., 1.));
    }
    #[test]
    fn weather_atlases_match_animation() {
        assert_eq!(FRAMES, 6 * FPS);
        assert!((pulse(0) - pulse(FRAMES)).abs() < 0.001);
    }
    #[test]
    fn weather_sprites_exist() {
        for code in 0..=999 {
            let k = sky(&json!(code));
            assert_eq!(k, sky(&json!(code.to_string())));
            assert!(crate::asset(&format!("/{k}.png")).is_some())
        }
    }
    #[test]
    fn bounds_exclude_adjacent_button() {
        assert!(inside([0., 0., 50., 40.], (0., 0.)));
        assert!(!inside([0., 0., 50., 40.], (50., 30.)))
    }
}
