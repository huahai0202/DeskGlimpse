use crate::{V, paint::*};
use chrono::{Datelike, Local};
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
        307..=318 => "HeavyRain",
        400 => "LightSnow",
        407 | 457 => "SnowShower",
        402 | 403 | 409 | 410 => "HeavySnow",
        400..=499 => "Snow",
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
fn battery(c: &mut Canvas, v: &V, k: &str, x: f32, y: f32, col: u32, frame: usize) {
    let pad = k == "pad";
    let pct = v["pct"].as_i64();
    let lvl = v["level"].as_u64();
    let status = s(&v["status"]);
    let online = v["online"] == true;
    let name = if pad {
        "黑武士4"
    } else {
        v["name"]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or("蓝牙耳机")
    };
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
    c.image([x, y, 49., 41.], k, None, if online { 1. } else { 0.68 });
    c.text([x + 58., y, 105., 20.], name, 15., col, true, -1);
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
    c.text(
        [x + 71., y + 20., 90., 20.],
        status,
        12.,
        if pct.is_some_and(|i| i <= 20) {
            accent
        } else {
            col
        },
        true,
        -1,
    );
    let val = pct.map(|p| format!("{p}%")).unwrap_or_else(|| {
        lvl.and_then(|i| ["空", "低", "中", "满"].get(i as usize))
            .unwrap_or(&"—")
            .to_string()
    });
    c.text([x + 163., y + 2., 53., 36.], &val, 22., col, true, 1);
    let bar = [x + 3., y + 54., 213., 5.];
    c.fill([bar[0] - 1., bar[1] - 1., 215., 7.], 3.5, 0x6506111f);
    c.fill(bar, 2.5, if online { 0x889daebb } else { 0xd5c8d3dd });
    let f = pct
        .map(|p| p as f32 / 100.)
        .unwrap_or(lvl.unwrap_or(0) as f32 / 3.)
        .clamp(0., 1.);
    if f > 0. {
        c.fill([bar[0], bar[1], 213. * f, 5.], 2.5, accent)
    }
}
pub fn dimensions(data: &V) -> (f32, f32, f32) {
    let o = &data["o"];
    let l = o["Clock"] == true || o["Weather"] == true;
    let r = o["Audio"] == true || o["Pad"] == true;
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
    (w, h, n(&o["Scale"]) / 100.)
}
pub fn widget(c: &mut Canvas, data: &V, frame: usize, preview: bool) -> f32 {
    let o = &data["o"];
    let t = &data["weather"];
    let (w, h, _) = dimensions(data);
    let dark = data["dark"] == true;
    let col = if dark { INK } else { WHITE };
    c.shadow = if dark { 0xaaffffff } else { 0x88020913 };
    c.font = s(&o["Font"]).into();
    let rev = o["Reverse"] == true;
    let x = if rev { w - 144. } else { 0. };
    let dx = if rev { 0. } else { w - 216. };
    let mid = (h - 60.) / 2.;
    if o["Clock"] == true {
        let y = if o["Weather"] == true { 0. } else { mid };
        let now = Local::now();
        c.text(
            [x, y - 9., 144., 56.],
            &now.format("%H:%M").to_string(),
            46.,
            col,
            true,
            0,
        );
        c.text(
            [x + 3., y + 42., 77., 20.],
            &now.format("%-m月%-d日").to_string(),
            13.,
            col,
            true,
            -1,
        );
        c.text(
            [x + 80., y + 42., 61., 20.],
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
        let y = if o["Clock"] == true { h - 60. } else { mid };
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
        c.text(
            [x + 56., y - 5., 85., 31.],
            &format!("{deg}°C"),
            24.,
            col,
            true,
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
    let swap = o["SwapDevices"] == true;
    for (k, other, pad) in [("Audio", "Pad", false), ("Pad", "Audio", true)] {
        if o[k] == true {
            let key = if pad { "pad" } else { "audio" };
            battery(
                c,
                &data[key],
                key,
                dx,
                if o[other] != true {
                    mid
                } else if swap == pad {
                    0.
                } else {
                    h - 60.
                },
                col,
                frame,
            )
        }
    }
    if preview || o["Weather"] != true {
        return h;
    }
    let mut y = h + 9.;
    let alerts = list(&t["alerts"]);
    if o["Warnings"] == true {
        for (i, a) in alerts.iter().take(4).enumerate() {
            let extra = i == 3;
            let id = if extra { "" } else { s(&a["id"]) };
            let active = data["selected"] == id;
            let tall = w < 295. && !extra;
            let rh = if tall { 46. } else { 32. };
            let b = [0., y, w, rh];
            let ac = tone(a, dark);
            c.fill(
                [0., y, w, 1.],
                0.,
                if dark { 0x40000000 } else { 0x55ffffff },
            );
            c.fill(b, 5., HIT_ALPHA);
            c.hit(b, format!("alert:{id}"));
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
                [26., y + 1., (w - 49.).min(126.), 28.],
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
                        [154., y + 1., w - 178., 28.]
                    },
                    &by,
                    11.5,
                    col,
                    false,
                    -1,
                )
            }
            c.icon(
                [w - 18., y + 10., 16., 11.],
                if active { '\u{e70e}' } else { '\u{e70d}' },
                col,
            );
            y += rh;
        }
    }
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
    if y == h + 9. { h } else { y }
}
pub fn button(c: &mut Canvas, b: Box4, cmd: &str, title: &str, primary: bool) {
    let hot = inside(b, c.mouse);
    c.boxed(
        b,
        8.,
        if primary {
            if hot { 0xffc8e8ff } else { ACC }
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
            22.,
            y,
            w - 44.,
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
        y += c.wrap(22., y, w - 44., title, 16., tone(a, dark), true) + 3.;
        y += c.wrap(22., y, w - 44., s(&a["by"]), 12., sub, false) + 12.;
        y += c.wrap(22., y, w - 44., s(&a["description"]), 14., fg, false) + 12.;
        let mut guide = String::new();
        for ch in s(&a["instruction"]).chars() {
            if ch.is_ascii_digit() && guide.trim_end().ends_with(['。', '；']) {
                guide.push('\n')
            }
            guide.push(ch)
        }
        if !guide.is_empty() {
            y += c.wrap(22., y, w - 44., "防御指南", 14., accent, true) + 4.;
            y += c.wrap(22., y, w - 44., &guide, 13., fg, false) + 16.
        }
    }
    y += c.wrap(22., y, w - 44., &joined(&t["source"]), 11.5, sub, false) + 22.;
    c.pop();
    scroll(c, 55., h - 70., pos, (y + pos - h).max(0.));
    y + pos
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, json};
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
    fn weather_atlases_match_animation() {
        use std::collections::BTreeSet;
        let names: BTreeSet<_> = (0..=999).map(|i| sky(&json!(i))).collect();
        for name in names {
            let bytes = crate::asset(&format!("/{name}.png")).unwrap();
            let dimensions = image::ImageReader::with_format(
                std::io::Cursor::new(bytes),
                image::ImageFormat::Png,
            )
            .into_dimensions()
            .unwrap();
            assert_eq!(dimensions, (1152, 960), "{name}");
        }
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
