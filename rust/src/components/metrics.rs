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
    let v = &d["samples"][id];
    let p = &d["o"];
    let data = |k: &str| s(&v[k]);
    let action = |c: &mut Canvas, b: Box4, k: &str, label: &str| {
        let [ox, oy, z] = c.tr;
        let hot = inside([ox + b[0] * z, oy + b[1] * z, b[2] * z, b[3] * z], c.mouse);
        c.boxed(b, 7., if hot { 0x42a8d9ff } else { 0x19a8d9ff }, 0x42a8d9ff);
        c.text(b, label, 12., accent, true, 0);
        c.hit(b, format!("component:{id}:{k}"));
    };
    let header = |c: &mut Canvas, title: &str| {
        badge(
            c,
            id,
            0.,
            0.,
            22.,
            if d["dark"] == true || style(p, id, "color") != 0 {
                accent
            } else {
                0
            },
        );
        c.song_text([29., 0., w - 30., 22.], title, 13., accent, true);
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
        let edge = w - 49.;
        let available = if on.is_some() { edge - 52. } else { edge - 5. };
        c.song_text([0., 25., available, 32.], label, 12., fg, true);
        if let Some(enabled) = on {
            let x = edge - 47.;
            c.fill(
                [x, 31., 38., 20.],
                10.,
                if enabled { accent } else { 0x858694a1 },
            );
            c.fill(
                [x + if enabled { 21. } else { 3. }, 34., 14., 14.],
                7.,
                if enabled && d["dark"] != true {
                    INK
                } else {
                    WHITE
                },
            );
            c.hit(
                [x - 4., 25., 46., 32.],
                if enabled {
                    "component:hotspot:hotspot_off"
                } else {
                    "component:hotspot:hotspot_on"
                },
            );
        }
        action(c, [edge, 25., 48., 32.], "hotspot_settings", "设置");
        return;
    }
    if v.is_null() {
        header(c, name(id));
        c.fill([1., 35., w * 0.45, 5.], 2.5, (fg & 0xffffff) | 0x36_000000);
        return;
    }
    if id == "spectrum" && v.is_array() {
        if v.as_array()
            .is_some_and(|a| a.iter().all(|v| v.as_f64() == Some(0.)))
        {
            header(c, name(id));
            c.song_text([1., 23., w - 2., 23.], "等待系统声音", 13., fg, false);
        }
        bars(c, v, [1., 4., w - 2., h - 8.], accent);
        return;
    }
    let title = if data("title").is_empty() {
        name(id)
    } else {
        data("title")
    };
    header(c, title);
    let value = if data("text").is_empty() {
        "—"
    } else {
        data("text")
    };
    let line = |c: &mut Canvas, y: f32, t: &str, size: f32| {
        c.song_text([1., y, w - 2., 23.], t, size, fg, true)
    };
    match id {
        "volume" => {
            let pitch = w / 4.;
            for (i, (k, l)) in [
                ("down", "−"),
                ("mute", value),
                ("up", "＋"),
                ("output", "输出"),
            ]
            .iter()
            .enumerate()
            {
                action(c, [pitch * i as f32, 26., pitch - 3., 32.], k, l)
            }
        }
        "focus" => {
            c.text([0., 23., w - 99., 35.], value, 16., fg, true, -1);
            action(c, [w - 100., 24., 49., 32.], "focus", data("sub"));
            action(c, [w - 47., 24., 46., 32.], "reset", "重置")
        }
        "mic" | "sit" => {
            line(c, 23., value, 14.);
            c.text([0., 46., w, 20.], data("sub"), 11., accent, false, -1);
            c.hit([0., 0., w, h], format!("component:{id}:{id}"))
        }
        "net" => {
            line(c, 24., value, 13.);
            if let Some(samples) = v["bars"].as_array() {
                let step = (w - 4.) / samples.len().saturating_sub(1).max(1) as f32;
                for (i, pair) in samples.windows(2).enumerate() {
                    let y = |v: &V| h - 3. - 18. * v.as_f64().unwrap_or(0.).clamp(0., 1.) as f32;
                    let x = 2. + i as f32 * step;
                    c.segment([x, y(&pair[0])], [x + step, y(&pair[1])], accent);
                }
            }
        }
        _ => {
            let detail = data("sub");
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
                c.song_text([1., 46., w - 2., 20.], detail, 11.5, fg, false);
            }
            if let Some(f) = v["progress"].as_f64() {
                c.fill([0., h - 3., w, 3.], 1.5, 0x55a5afbb);
                c.fill([0., h - 3., w * f.clamp(0., 1.) as f32, 3.], 1.5, accent)
            }
        }
    }
}
fn bars(c: &Canvas, v: &V, [x, y, w, h]: Box4, color: u32) {
    if let Some(a) = v.as_array() {
        let step = w / a.len().max(1) as f32;
        for (i, n) in a.iter().enumerate() {
            let len = (n.as_f64().unwrap_or(0.).clamp(0., 1.) as f32 * h).max(2.);
            c.fill(
                [x + i as f32 * step, y + h - len, step * 0.72, len],
                1.5,
                color,
            )
        }
    }
}
