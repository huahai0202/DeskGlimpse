use crate::{
    V,
    grid::{badge, name, style},
    paint::*,
    ui::s,
};
pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        data: d,
        id,
        w,
        h,
        fg,
        accent,
        ..
    }: super::View,
) {
    let wide = crate::grid::single_row(&d["o"], w);
    let full_hit = wide && matches!(id, "uptime" | "temp" | "hotspot");
    c.hit(
        [0., 0., w, if full_hit { h } else { 22. }],
        format!("expand:{id}"),
    );
    let v = &d["samples"][id];
    let p = &d["o"];
    let data = |k: &str| s(&v[k]);
    let action = |c: &mut Canvas, b: Box4, k: &str, label: &str| {
        let [ox, oy, z] = c.tr;
        let hot = inside([ox + b[0] * z, oy + b[1] * z, b[2] * z, b[3] * z], c.mouse);
        let ink = accent & 0xffffff;
        let primary = matches!(k, "focus" | "mute");
        let alpha = if hot {
            0x50000000
        } else if primary {
            0x34000000
        } else {
            0x16000000
        };
        c.boxed(
            b,
            9.,
            ink | alpha,
            ink | if hot { 0x80000000 } else { 0x34000000 },
        );
        c.text(b, label, 12., accent, true, 0);
        c.hit(b, format!("component:{id}:{k}"));
    };
    let muted = (fg & 0xffffff) | 0xc9000000;
    let progress = |c: &Canvas, x: f32, y: f32, width: f32| {
        if let Some(f) = v["progress"].as_f64() {
            let fill = width * f.clamp(0., 1.) as f32;
            c.fill([x, y, width, 3.5], 1.75, (fg & 0xffffff) | 0x37000000);
            if fill > 0. {
                c.fill([x, y, fill, 3.5], 1.75, accent);
            }
        }
    };
    let header = |c: &mut Canvas, title: &str| {
        badge(
            c,
            id,
            0.,
            0.,
            22.,
            if fg == INK || style(p, id, "color") != 0 {
                accent
            } else {
                0
            },
        );
        let width = w - if !wide && id == "net" && p["NetWifi"] != false {
            80.
        } else {
            30.
        };
        c.song_text([29., 0., width, 22.], title, 13., accent, true);
    };
    if matches!(id, "holiday" | "days") {
        c.hit(
            [0., 0., w, h],
            if id == "days" {
                "open_countdown"
            } else {
                "open_rest"
            },
        );
    }
    if id == "hotspot" {
        header(c, name(id));
        let label = v["text"].as_str().unwrap_or("读取中");
        let on = v["on"].as_bool();
        let shortcut = if wide { 76. } else { 48. };
        let edge = w - if p["HotspotShortcut"] == false {
            0.
        } else {
            shortcut
        };
        let available = if on.is_some() { edge - 52. } else { edge - 5. };
        let y = 25.;
        c.song_text(
            [0., y, available, 32.],
            label,
            if wide { 14. } else { 12. },
            fg,
            true,
        );
        if let Some(enabled) = on {
            let x = edge - 47.;
            c.fill(
                [x, y + 6., 38., 20.],
                10.,
                if enabled { accent } else { 0x858694a1 },
            );
            c.fill(
                [x + if enabled { 21. } else { 3. }, y + 9., 14., 14.],
                7.,
                if enabled && fg != INK { INK } else { WHITE },
            );
            c.hit(
                [x - 4., y, 46., 32.],
                if enabled {
                    "component:hotspot:hotspot_off"
                } else {
                    "component:hotspot:hotspot_on"
                },
            );
        }
        if p["HotspotShortcut"] != false {
            action(
                c,
                [edge, y, shortcut, 32.],
                "hotspot_settings",
                if wide { "热点设置" } else { "系统" },
            );
        }
        return;
    }
    if v.is_null() {
        header(c, name(id));
        c.fill([1., 32., w * 0.45, 5.], 2.5, (fg & 0xffffff) | 0x36_000000);
        return;
    }
    if id == "spectrum" && v.is_array() {
        let top = if p["SpectrumTitle"] == true {
            header(c, name(id));
            25.
        } else {
            4.
        };
        bars(
            c,
            v,
            [1., top, w - 2., h - top - 4.],
            accent,
            p["SpectrumMirror"] == true,
        );
        return;
    }
    let title = if data("title").is_empty() {
        name(id)
    } else {
        data("title")
    };
    header(c, title);
    let value = if id == "disk" && data("text").is_empty() {
        "正在读取磁盘…"
    } else if data("text").is_empty() {
        "—"
    } else {
        data("text")
    };
    let line = |c: &mut Canvas, y: f32, t: &str, size: f32| {
        c.song_text([1., y, w - 2., 23.], t, size, fg, true)
    };
    let pair = |c: &mut Canvas, a: &str, b: &str, size: f32| {
        let split = if b.is_empty() { w } else { w * 0.52 };
        c.text([0., 23., split - 3., 26.], a, size, fg, true, -1);
        if !b.is_empty() {
            c.text([split, 23., w - split, 26.], b, 12., muted, false, 1);
        }
    };
    match id {
        "uptime" if wide => {
            let label = if p["UptimeCompact"] == true {
                value.replace(" 小时 ", "h  ").replace(" 分", "m")
            } else {
                value.to_owned()
            };
            let boot = data("sub");
            let right = c.label_width(boot, 11.5) + 5.;
            if !boot.is_empty() && c.label_width(&label, 15.) + right + 18. < w {
                c.text([0., 25., w - right - 8., 29.], &label, 15., fg, true, -1);
                c.text([w - right, 25., right, 29.], boot, 11.5, muted, false, 1);
            } else {
                c.song_text([0., 25., w, 29.], &label, 15., fg, true);
            }
        }
        "temp" if wide => {
            let label = if p["TempF"] == true {
                fahrenheit(value)
            } else {
                value.to_owned()
            };
            let mut parts = label.split("   ");
            let n = parts.clone().count();
            if n == 1 || n as f32 * 92. > w {
                let source = if n == 1 { data("sub") } else { "" };
                let right = if source.is_empty() {
                    0.
                } else {
                    c.label_width(source, 11.5) + 8.
                };
                c.song_text([0., 25., w - right, 29.], &label, 15., fg, true);
                if right > 0. {
                    c.text([w - right, 25., right, 29.], source, 11.5, muted, false, 1);
                }
            } else {
                let width = w / n as f32;
                for (i, part) in parts.by_ref().enumerate() {
                    let x = i as f32 * width;
                    if i > 0 {
                        c.fill([x, 32., 1., 15.], 0., (fg & 0xffffff) | 0x45000000);
                    }
                    c.text([x, 25., width, 29.], part, 14., fg, true, 0);
                }
            }
        }
        "disk" | "ping" | "work" | "sit" | "year" if wide => {
            let detail = if id == "year" && p["YearDetail"] == false {
                ""
            } else {
                data("sub")
            };
            if id == "sit" {
                c.hit([0., 22., w, h - 22.], "component:sit:sit");
                pair(c, value, detail, 15.);
            } else if id == "year"
                && let Some((day, month)) = detail.split_once("   ")
            {
                for (i, item) in [value, month, day].into_iter().enumerate() {
                    c.text(
                        [w * i as f32 / 3., 23., w / 3., 26.],
                        item,
                        if i == 0 { 15. } else { 13. },
                        fg,
                        i == 0,
                        i as i32 - 1,
                    );
                }
            } else {
                pair(c, value, detail, if id == "ping" { 17. } else { 15. });
            }
            if id != "year" || p["YearBar"] != false {
                progress(c, 0., h - 3.5, w);
            }
        }
        "power" => {
            c.hit([0., 0., w, h], "power_settings");
            if wide {
                pair(c, value, data("sub"), 15.);
            } else {
                line(c, 22., value, 15.);
                c.song_text([0., 44., w, 18.], data("sub"), 11., muted, false);
            }
            if v["limit"].is_number() {
                let pitch = (w + 3.) / 5.;
                for (i, (n, label)) in [
                    (0, "关"),
                    (20, "20%"),
                    (30, "30%"),
                    (50, "50%"),
                    (100, "常开"),
                ]
                .iter()
                .enumerate()
                {
                    let b = [
                        pitch * i as f32,
                        if wide { 51. } else { 64. },
                        pitch - 3.,
                        23.,
                    ];
                    if v["limit"] == *n {
                        c.fill(b, 6., (accent & 0xffffff) | 0x55000000);
                    }
                    action(c, b, &format!("limit:{n}"), label);
                }
            }
            progress(c, 0., h - 3.5, w);
        }
        "volume" if wide => {
            let split = w * 0.55;
            for (i, (x, width, label, row)) in [
                (0., split - 9., "输出", v),
                (split + 9., w - split - 9., "麦克风", &v["input"]),
            ]
            .into_iter()
            .enumerate()
            {
                let b = [x, 28., width, 35.];
                let key = if i == 0 { "mute" } else { "mic" };
                if i == 0 {
                    action(c, [x, 28., 27., 35.], "down", "−");
                    action(c, [x + width - 27., 28., 27., 35.], "up", "＋");
                }
                let mid = if i == 0 {
                    [x + 30., 28., width - 60., 35.]
                } else {
                    b
                };
                let text = format!("{} {}", label, row["text"].as_str().unwrap_or("—"));
                if i == 1 && p["MicTap"] == false {
                    c.text(mid, &text, 12., accent, true, 0);
                    c.hit(mid, "expand:volume");
                } else {
                    action(c, mid, key, &text);
                }
                c.fill([x, 69., width, 3.5], 1.75, (fg & 0xffffff) | 0x37000000);
                let f = row["progress"].as_f64().unwrap_or(0.).clamp(0., 1.) as f32;
                if f > 0. {
                    c.fill([x, 69., width * f, 3.5], 1.75, accent);
                }
            }
        }
        "volume" => {
            c.text([0., 25., 45., 27.], "输出", 12., fg, true, -1);
            action(c, [46., 25., 29., 27.], "down", "−");
            action(c, [79., 25., w - 112., 27.], "mute", value);
            action(c, [w - 29., 25., 29., 27.], "up", "＋");
            c.text([0., 58., 45., 27.], "麦克风", 12., fg, true, -1);
            let b = [46., 58., w - 46., 27.];
            let input = v["input"]["text"].as_str().unwrap_or("—");
            if p["MicTap"] == false {
                c.text(b, input, 12., accent, true, 0);
                c.hit([0., 56., w, 32.], "expand:volume");
            } else {
                action(c, b, "mic", input);
            }
        }
        "focus" => {
            c.hit([0., 0., w, h], "expand:focus");
            let tint = if fg == INK {
                accent
            } else if v["rest"] == true {
                0xff79e5bc
            } else {
                accent
            };
            let round = v["round"].as_u64().unwrap_or(1);
            let (dots_x, dots_y) = if wide {
                (94. + (w - 162. - 45.) * 0.5, 48.)
            } else {
                (w - 46., 9.)
            };
            for i in 0..4 {
                c.fill(
                    [dots_x + 12. * i as f32, dots_y, 9., 4.],
                    2.,
                    if i < round {
                        tint
                    } else {
                        (fg & 0xffffff) | 0x39000000
                    },
                );
            }
            if wide {
                c.text([0., 22., 92., 36.], value, 25., fg, true, -1);
                c.text(
                    [94., 22., w - 162., 23.],
                    data("next"),
                    11.,
                    muted,
                    false,
                    0,
                );
                action(c, [w - 64., 24., 64., 32.], "focus", data("sub"));
                progress(c, 0., h - 3.5, w);
                return;
            }
            c.text([0., 22., w - 59., 38.], value, 26., fg, true, -1);
            action(c, [w - 54., 26., 54., 30.], "focus", data("sub"));
            c.text([0., 57., w, 19.], data("next"), 11., muted, false, -1);
            progress(c, 0., h - 3.5, w);
        }
        "sit" => {
            line(c, 22., value, 15.);
            c.song_text([1., 44., w - 2., 17.], data("sub"), 11., muted, false);
            progress(c, 0., h - 3.5, w);
            c.hit([0., 22., w, h - 22.], format!("component:{id}:{id}"))
        }
        "net" => {
            let y = if p["NetGraph"] == false { 32. } else { 24. };
            let wifi = p["NetWifi"] != false;
            if wifi {
                action(
                    c,
                    [w - 46., if wide { y } else { 0. }, 46., 22.],
                    "wifi",
                    "Wi-Fi",
                );
            }
            let width = w - if wide && wifi { 56. } else { 2. };
            let rates;
            let label = if p["NetBits"] == true && v["down"].is_number() {
                let rate = |key: &str| v[key].as_f64().unwrap_or(0.) * 8e-6;
                rates = format!("↓ {:.2}   ↑ {:.2} Mbps", rate("down"), rate("up"));
                &rates
            } else {
                value
            };
            c.song_text([1., y, width, 23.], label, 13., fg, true);
            if p["NetGraph"] == false {
                return;
            }
            if let Some(samples) = v["bars"].as_array() {
                let step = (w - 6.) / samples.len().saturating_sub(1).max(1) as f32;
                for (i, pair) in samples.windows(2).enumerate() {
                    let y = |v: &V| h - 3. - 18. * v.as_f64().unwrap_or(0.).clamp(0., 1.) as f32;
                    let x = 3. + i as f32 * step;
                    let top = y(&pair[0]);
                    c.fill(
                        [x, top, step, h - 2. - top],
                        1.,
                        (accent & 0xffffff) | 0x24000000,
                    );
                    if i + 2 == samples.len() {
                        c.fill([x + step - 2.5, y(&pair[1]) - 2.5, 5., 5.], 2.5, accent);
                    }
                    c.segment([x, y(&pair[0])], [x + step, y(&pair[1])], accent);
                }
            }
        }
        "ping" if value.ends_with(" ms") => {
            c.song_text([0., 22., w - 4., 26.], value, 17., fg, true);
            c.song_text([0., 47., w - 3., 20.], data("sub"), 11.5, muted, false);
        }
        "temp" if value.contains("°C") => {
            let converted;
            let value = if p["TempF"] == true {
                converted = fahrenheit(value);
                &converted
            } else {
                value
            };
            let mut parts = value.split("   ");
            let count = parts.clone().count().min(2);
            let pitch = (w + 6.) / count as f32;
            for (i, item) in parts.by_ref().take(count).enumerate() {
                let x = i as f32 * pitch;
                c.fill(
                    [x, 26., pitch - 6., 27.],
                    8.,
                    (accent & 0xffffff) | 0x20000000,
                );
                c.text(
                    [x, 26., pitch - 6., 27.],
                    item,
                    if count == 1 { 15. } else { 12. },
                    fg,
                    true,
                    0,
                );
            }
        }
        "uptime" if let Some((hours, minutes)) = value.split_once(" 小时 ") => {
            if p["UptimeCompact"] == true {
                line(
                    c,
                    27.,
                    &format!("{hours}h  {}", minutes.replace(" 分", "m")),
                    16.,
                );
                return;
            }
            let pitch = (w + 6.) * 0.5;
            for (i, t) in [format!("{hours} 小时"), minutes.to_owned()]
                .iter()
                .enumerate()
            {
                let x = pitch * i as f32;
                c.fill(
                    [x, 26., pitch - 6., 27.],
                    8.,
                    (accent & 0xffffff) | 0x20000000,
                );
                c.text([x, 26., pitch - 6., 27.], t, 14., fg, true, 0);
            }
        }
        "perf" if value.contains("   ") => {
            let (cpu, gpu) = value.split_once("   ").unwrap();
            let main = match (p["PerfCpu"] != false, p["PerfGpu"] != false) {
                (true, true) => value,
                (true, false) => cpu,
                (false, true) => gpu,
                _ => "",
            };
            if wide {
                let (used, free) = data("sub").split_once('·').unwrap_or((data("sub"), ""));
                let stats = [
                    ("CPU", cpu, p["PerfCpu"] != false),
                    ("GPU", gpu, p["PerfGpu"] != false),
                    ("内存", used, p["PerfMemory"] != false),
                ];
                let count = stats.iter().filter(|s| s.2).count();
                if count == 0 {
                    return;
                }
                let pitch = (w + 14.) / count as f32;
                for (i, (label, raw, _)) in stats.into_iter().filter(|s| s.2).enumerate() {
                    let x = i as f32 * pitch;
                    let width = pitch - 14.;
                    let value = raw.split_whitespace().last().unwrap_or("—");
                    let heading = if label == "内存" && !free.trim().is_empty() {
                        format!(
                            "内存 · {}",
                            free.trim().replace(" GB", "G").replace(" 可用", "可用")
                        )
                    } else {
                        label.to_owned()
                    };
                    c.text([x, 23., width, 16.], &heading, 11., muted, false, -1);
                    c.text([x, 38., width, 20.], value, 15., fg, true, -1);
                    c.fill([x, 59., width, 5.], 2.5, (fg & 0xffffff) | 0x37000000);
                    if let Some(n) = value
                        .strip_suffix('%')
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|n| *n > 0.)
                    {
                        c.fill([x, 59., width * n.min(100.) / 100., 5.], 2.5, accent);
                    }
                }
                return;
            }
            if !main.is_empty() {
                line(
                    c,
                    if p["PerfMemory"] == false { 32. } else { 23. },
                    main,
                    14.,
                );
            }
            if p["PerfMemory"] != false {
                line(c, if main.is_empty() { 31. } else { 45. }, data("sub"), 12.);
                progress(c, 0., h - 3.5, w);
            }
        }
        "days" if p["ShowEventDate"] == false => line(c, 32., value, 16.),
        "holiday" if p["ShowRestDate"] == false => line(c, 32., value, 16.),
        "days" | "holiday" if w >= 202. && !data("sub").is_empty() => {
            let date = data("sub");
            let width = 87.;
            c.boxed(
                [0., 29., width, 32.],
                9.,
                (accent & 0xffffff) | 0x25000000,
                (accent & 0xffffff) | 0x38000000,
            );
            c.text([0., 29., width, 32.], date, 11.5, accent, true, 0);
            c.song_text(
                [width + 10., 26., w - width - 10., 38.],
                value,
                16.,
                fg,
                true,
            );
        }
        _ => {
            let detail = if id == "year" && p["YearDetail"] == false {
                ""
            } else {
                data("sub")
            };
            let solo = detail.is_empty() && v["progress"].is_null();
            let y = if solo { 22. + (h - 45.) * 0.5 } else { 23. };
            let size = if value.chars().count() > 14 {
                12.
            } else if solo {
                17.
            } else {
                15.
            };
            line(c, y, value, size);
            if !detail.is_empty() {
                c.song_text([1., 46., w - 2., 20.], detail, 11.5, muted, false);
            }
            if id != "year" || p["YearBar"] != false {
                progress(c, 0., h - 3.5, w);
            }
        }
    }
}
fn bars(c: &Canvas, v: &V, [x, y, w, h]: Box4, color: u32, centered: bool) {
    if let Some(a) = v.as_array() {
        let step = w / a.len().max(1) as f32;
        if a.iter().all(|n| n.as_f64().unwrap_or_default() <= 0.) {
            let diameter = (step * 0.2).min(3.).min(h.max(0.));
            let ink = (color & 0xffffff) | (((color >> 24) / 3) << 24);
            let cy = y + if centered { h / 2. } else { h - diameter / 2. };
            for i in 0..a.len() {
                let cx = x + (i as f32 + 0.36) * step;
                c.fill(
                    [cx - diameter / 2., cy - diameter / 2., diameter, diameter],
                    diameter / 2.,
                    ink,
                );
            }
            return;
        }
        for (i, n) in a.iter().enumerate() {
            let len = (n.as_f64().unwrap_or(0.).clamp(0., 1.) as f32 * h).max(2.);
            c.fill(
                [
                    x + i as f32 * step,
                    y + (h - len) * if centered { 0.5 } else { 1. },
                    step * 0.72,
                    len,
                ],
                (step * 0.36).min(5.),
                color,
            )
        }
    }
}

fn fahrenheit(value: &str) -> String {
    value
        .split("   ")
        .map(|item| {
            item.trim_end_matches("°C")
                .rsplit_once(' ')
                .and_then(|(name, n)| {
                    n.parse::<f32>()
                        .ok()
                        .map(|c| format!("{name} {:.0}°F", c * 1.8 + 32.))
                })
                .unwrap_or_else(|| item.to_owned())
        })
        .collect::<Vec<_>>()
        .join("   ")
}
