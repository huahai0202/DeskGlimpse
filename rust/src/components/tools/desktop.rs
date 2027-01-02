use super::*;
pub fn draw(c: &mut Canvas, v: View) {
    let View {
        id,
        data,
        w,
        h,
        fg,
        accent,
        ..
    } = v;
    let sample = &data["samples"][id];
    let wide = grid::single_row(&data["o"], w);
    if id == "clipboard" {
        let filter = match data["o"]["ClipType"].as_u64() {
            Some(1) => "仅文字",
            Some(2) => "仅图片",
            Some(3) => "仅文件",
            _ => "全部类型",
        };
        let ink = accent & 0xffffff;
        let b = [0., 0., w, h];
        c.hit(b, "expand:clipboard");

        grid::badge(c, id, 0., 0., 22., accent);
        c.text(
            [29., 0., w - 30., 22.],
            grid::name(id),
            13.,
            accent,
            true,
            -1,
        );
        let rows = data["o"]["ClipRows"].as_u64().unwrap_or(6).clamp(1, 8);
        let detail = format!("{filter}  ·  每页 {rows} 条");
        let width = if wide { 98. } else { 90. };
        let label = if c.label_width(&detail, 12.) + width + 14. <= w {
            &detail
        } else {
            filter
        };
        c.text([0., 25., w - width - 8., 32.], label, 12., fg, false, -1);
        let button = [w - width, 25., width, 32.];
        c.hit(button, "clipboard_history");
        let [x, y, width, height] = button;
        c.boxed(button, 10., ink | 0x22000000, ink | 0x54000000);
        c.icon(
            [x + width * 0.5 - 35., y + (height - 15.) / 2., 15., 15.],
            '\u{e81c}',
            accent,
        );
        c.text(
            [x + width * 0.5 - 14., y, 55., height],
            "查看历史",
            12.,
            accent,
            true,
            -1,
        );
        return;
    }
    grid::badge(c, id, 0., 0., 22., accent);
    c.song_text([29., 0., w - 30., 22.], grid::name(id), 13., accent, true);
    if id == "capture" {
        c.hit([0., 0., w, 24.], "expand:capture");
        let mut entries = [("snip", "截图", '\u{e722}'), ("record", "录屏", '\u{e714}')];
        if data["o"]["RecordFirst"] == true {
            entries.reverse();
        }
        for (i, (key, title, g)) in entries.into_iter().enumerate() {
            let y = 29.;
            let width = (w - 7.) * 0.5;
            let x = i as f32 * (width + 7.);
            c.boxed(
                [x, y, width, 34.],
                10.,
                (accent & 0xffffff) | 0x22000000,
                (accent & 0xffffff) | 0x45000000,
            );
            c.icon([x + width * 0.5 - 26., y + 10., 15., 15.], g, accent);
            c.text(
                [x + width * 0.5 - 3., y, 42., 34.],
                title,
                13.,
                fg,
                true,
                -1,
            );
            c.hit([x, y, width, 34.], key);
        }
        return;
    }
    if id == "timer" {
        c.hit([0., 0., w, h], "expand:timer");
        if wide {
            c.text([0., 23., 138., 36.], s(&sample["text"]), 22., fg, true, -1);
            c.text(
                [141., 23., w - 210., 36.],
                s(&sample["sub"]),
                12.,
                fg,
                false,
                0,
            );
        } else {
            c.text(
                [0., 24., w - 57., 27.],
                s(&sample["text"]),
                18.,
                fg,
                true,
                -1,
            );
            c.text(
                [0., 49., w - 50., 18.],
                s(&sample["sub"]),
                11.,
                fg,
                false,
                -1,
            );
        }
        let b = if wide {
            [w - 64., 25., 64., 32.]
        } else {
            [w - 51., 28., 51., 30.]
        };
        c.boxed(
            b,
            9.,
            (accent & 0xffffff) | 0x34000000,
            (accent & 0xffffff) | 0x54000000,
        );
        c.text(
            b,
            if sample["running"] == true {
                "暂停"
            } else if sample["sub"] == "已暂停" {
                "继续"
            } else {
                "开始"
            },
            12.,
            accent,
            true,
            0,
        );
        c.hit(b, "timer_toggle");
        return;
    }
    if wide
        && id == "brightness"
        && let Some(levels) = sample["levels"].as_array().filter(|a| !a.is_empty())
    {
        let busy = sample["busy"] == true;
        c.hit([0., 0., w, 23.], "expand:brightness");
        let gap = 16.;
        let pitch = (w + gap) / levels.len() as f32;
        for (i, n) in levels.iter().enumerate() {
            let x = i as f32 * pitch;
            let width = pitch - gap;
            let n = n.as_u64().unwrap_or_default().min(100);
            let screen = if busy {
                "同步中".to_owned()
            } else if width >= 120. {
                format!("屏 {} / {}", i + 1, levels.len())
            } else {
                format!("屏 {}", i + 1)
            };
            c.text([x, 25., width * 0.56, 21.], &screen, 12., fg, false, -1);
            c.text(
                [x + width * 0.56, 25., width * 0.44, 21.],
                &format!("{n}%"),
                14.,
                fg,
                true,
                1,
            );
            let len = width - 12.;
            let fill = len * n as f32 / 100.;
            c.fill([x + 6., 56., len, 5.], 2.5, (fg & 0xffffff) | 0x44000000);
            if fill > 0. {
                c.fill([x + 6., 56., fill, 5.], 2.5, accent);
            }
            c.fill([x + fill, 52.5, 12., 12.], 6., fg);
            if !busy {
                c.hit([x + 6., 45., len, 28.], format!("level:{i}"));
            }
        }
        return;
    }
    if wide && id == "brightness" {
        let label = s(&sample["text"]);
        c.text(
            [0., 23., w * 0.63, 30.],
            if label.is_empty() {
                "点击展开"
            } else {
                label
            },
            16.,
            fg,
            true,
            -1,
        );
        c.text(
            [w * 0.64, 23., w * 0.36, 30.],
            s(&sample["sub"]),
            12.,
            fg,
            false,
            1,
        );
        c.hit([0., 0., w, h], "expand:brightness");
        return;
    }
    let (title, sub) = (s(&sample["text"]), s(&sample["sub"]));
    c.song_text(
        [1., 23., w - 1., 25.],
        if title.is_empty() {
            "点击展开"
        } else {
            title
        },
        16.,
        fg,
        true,
    );
    c.song_text(
        [1., 48., w - 1., 19.],
        sub,
        11.5,
        (fg & 0xffffff) | 0xcc000000,
        false,
    );
    c.hit([0., 0., w, h], format!("expand:{id}"));
}
