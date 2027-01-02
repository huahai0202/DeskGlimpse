use crate::{V, paint::*};

pub fn panel_background(c: &mut Canvas, w: f32, h: f32, o: &V) {
    let alpha = crate::config::alpha(&o["CalendarTransparency"]);
    c.boxed(
        [1., 1., w - 2., h - 2.],
        o["Radius"].as_f64().unwrap_or(19.) as f32,
        (alpha << 24) | 0x121e2d,
        0x42ffffff,
    );
}

pub fn pin(c: &mut Canvas, x: f32, pinned: bool) {
    let b = [x, 11., 31., 31.];
    if pinned || inside(b, c.mouse) {
        c.fill(b, 10., if pinned { ACC } else { 0x24ffffff });
    }
    c.icon(
        [x + 7., 18., 17., 17.],
        if pinned { '\u{e77a}' } else { '\u{e718}' },
        if pinned { INK } else { MUTED },
    );
    c.tip(
        b,
        "pin",
        if pinned {
            "取消置顶"
        } else {
            "窗口置顶"
        },
    );
}
pub fn menu(c: &mut Canvas) {
    c.boxed([0.5, 0.5, c.w - 1., c.h - 1.], 14., 0x40071324, 0x65ffffff);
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
pub(crate) fn n(v: &V) -> f32 {
    v.as_f64().unwrap_or_default() as f32
}
pub(crate) fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn joined(v: &V) -> String {
    list(v).iter().map(s).collect::<Vec<_>>().join(" · ")
}
pub(crate) fn sky(code: &V) -> &'static str {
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
pub(crate) const HIT_ALPHA: u32 = 0x01000000;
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
pub(crate) fn pulse(frame: usize) -> f32 {
    ((frame as f32 * std::f32::consts::PI / FPS as f32).cos() + 1.) / 2.
}
pub fn dimensions(data: &V) -> (f32, f32, f32) {
    let (w, h) = crate::grid::draw(None, data, 0, false);
    (w, h, n(&data["o"]["Scale"]) / 100.)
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

// Grid layouts are at least 344 logical pixels across, so weather rows never wrap.
pub fn weather_reserve(data: &V) -> f32 {
    let o = &data["o"];
    if !crate::grid::has(o, "Weather") {
        return 0.;
    }
    let t = &data["weather"];
    let mut h = 0.;
    if o["Warnings"] == true {
        h += 32. * list(&t["alerts"]).len().min(4) as f32;
    }
    if o["RainChart"] == true && list(&t["rates"]).iter().any(|v| n(v) > 0.) {
        h += 78.;
    }
    for (key, opt) in [("drop", "Cooling"), ("rain", "Alerts")] {
        if o[opt] == true && !s(&t[key]).is_empty() {
            h += 30.;
        }
    }
    if h > 0. { h + 6. } else { 0. }
}
pub fn widget(c: &mut Canvas, data: &V, frame: usize, preview: bool) -> f32 {
    let o = &data["o"];
    let t = &data["weather"];
    let dark = data["dark"] == true;
    let col = if dark { INK } else { WHITE };
    let smooth = o["Motion"] == true && !preview;
    let (w, h) = crate::grid::draw(Some(c), data, frame, preview);
    if preview || !crate::grid::has(o, "Weather") {
        return h;
    }
    let y = h + 6.;
    let start = y;
    let mut y = y;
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
            {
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
        let minutes = rates.iter().filter(|v| n(v) > 0.).count() * 5;
        let level = if peak < 2.5 {
            "小雨"
        } else if peak < 10. {
            "中雨"
        } else {
            "大雨"
        };
        let summary = if w >= 300. {
            format!("未来2小时 · 有雨约{minutes}分钟 · 峰值{peak:.1} mm/h（{level}）")
        } else {
            format!("{level}约{minutes}分 · {peak:.1} mm/h")
        };
        c.text([0., y, w, 22.], &summary, 12., col, true, -1);
        let step = w / rates.len() as f32;
        for (i, v) in rates.iter().enumerate() {
            let a = n(v);
            if v.is_null() {
                continue;
            }
            let bar = if a > 0. {
                (a / peak.max(10.)).sqrt().mul_add(28., 4.)
            } else {
                1.5
            };
            let left = step * i as f32;
            c.fill(
                [left, y + 56. - bar, step * 0.78, bar],
                2.,
                if a >= 10. {
                    0xffff9872
                } else if a >= 2.5 {
                    0xff479aff
                } else if a > 0. {
                    0xff82deff
                } else {
                    0x99bcd3ec
                },
            );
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
    let dark = false;
    let (fg, sub, accent) = (WHITE, MUTED, ACC);
    c.shadow = 0x9a030b16;
    panel_background(c, w, h, &d["o"]);
    header(
        c,
        &format!("{} · 气象预警", s(&d["o"]["City"])),
        false,
        dark,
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
        state["o"]["Grid"]["sets"][0] = json!(["Media"]);
        assert_eq!(dimensions(&state), (458., 44., 1.));
        state["media"] = json!({"title":"测试","timeline":{"pending":true}});
        assert_eq!(dimensions(&state), (458., 56., 1.));
        state["o"]["Lyrics"] = json!(true);
        state["o"]["TwoLines"] = json!(true);
        assert_eq!(dimensions(&state), (458., 94., 1.));
    }
    #[test]
    fn stable_lyrics_during_track_change() {
        for double in [false, true] {
            for ids in [
                json!(["Media"]),
                json!(["Clock", "Media", "Audio"]),
                json!(["Media", "Weather", "timer"]),
            ] {
                let mut d = json!({"o":config::defaults(),"media":{"title":"旧曲","timeline":{"duration":100000000}}});
                d["o"]["Grid"]["sets"][0] = ids;
                d["o"]["Lyrics"] = json!(true);
                d["o"]["TwoLines"] = json!(double);
                let baseline = dimensions(&d);
                d["media"]["title"] = json!("新曲");
                for clock in [
                    V::Null,
                    json!({"pending":true}),
                    json!({"duration":200000000}),
                ] {
                    d["media"]["timeline"] = clock;
                    for loaded in [false, true] {
                        d["lyrics"] = json!(loaded);
                        assert_eq!(dimensions(&d), baseline);
                    }
                }
            }
        }
    }
    #[test]
    fn media_row_only_when_active() {
        let mut d = json!({"o":config::defaults()});
        d["o"]["Grid"]["sets"][0] = json!(["Audio", "timer", "Media"]);
        let baseline = dimensions(&d);
        d["media"] = json!({"title":"曲目"});
        assert!(dimensions(&d).1 > baseline.1);
        d["o"]["Grid"]["sets"][0] = json!(["Audio", "timer"]);
        assert_eq!(dimensions(&d), baseline);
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
