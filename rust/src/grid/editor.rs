use super::*;
pub(super) fn symbol(id: &str) -> char {
    components::get(id).map_or('\u{e8a9}', |c| c.icon)
}
fn glyph(c: &mut Canvas, x: f32, y: f32, g: char, size: f32, tint: u32) {
    let old = std::mem::replace(&mut c.font, "Segoe Fluent Icons".into());
    c.text(
        [x - size, y - size, size * 2., size * 2.],
        &g.to_string(),
        size,
        tint,
        false,
        0,
    );
    c.font = old
}
pub fn badge(c: &mut Canvas, id: &str, x: f32, y: f32, side: f32, tint: u32) {
    let g = symbol(id);
    let color = if tint == 0 { ACC } else { tint };
    c.fill(
        [x, y, side, side],
        side * 0.3,
        0x22_000000 | (color & 0xffffff),
    );
    if matches!(id, "timer" | "focus") {
        let p = |a: f32, b: f32| [x + side * a, y + side * b];
        if id == "timer" {
            c.segment(p(0.24, 0.24), p(0.76, 0.24), color);
            c.segment(p(0.24, 0.76), p(0.76, 0.76), color);
            for (a, b) in [(0.24, 0.76), (0.76, 0.24)] {
                c.segment(
                    p(a + 0.04 * (b - a), 0.25),
                    p(b - 0.04 * (b - a), 0.75),
                    color,
                );
            }
            c.fill(
                [x + side * 0.38, y + side * 0.66, side * 0.24, side * 0.08],
                1.,
                color,
            );
        } else {
            for r in [0.28, 0.16] {
                let size = side * r;
                c.boxed(
                    [
                        x + side * 0.5 - size,
                        y + side * 0.5 - size,
                        size * 2.,
                        size * 2.,
                    ],
                    size,
                    0,
                    color,
                );
            }
            c.fill(
                [x + side * 0.44, y + side * 0.44, side * 0.12, side * 0.12],
                side * 0.06,
                color,
            );
        }
    } else {
        glyph(c, x + side / 2., y + side / 2., g, side * 0.55, color);
    }
}
fn options(c: &mut Canvas, [x, y, w, h]: Box4, labels: &[&str], selected: usize, prefix: &str) {
    c.boxed([x, y, w, h], 9., 0x60101c2b, 0x16ffffff);
    let step = (w - 6.) / labels.len() as f32;
    for (i, label) in labels.iter().enumerate() {
        let b = [x + 3. + i as f32 * step, y + 3., step, h - 6.];
        let on = selected == i;
        if on || inside(b, c.mouse) {
            c.fill(b, 7., if on { 0x454eaaf9 } else { 0x14ffffff })
        }
        c.text(b, label, 12., if on { 0xffb9e3ff } else { MUTED }, on, 0);
        c.hit(b, format!("{prefix}:{i}"));
    }
}
// Keep the compact format used by existing installations and the data sources.
fn draw_fields(c: &mut Canvas, p: &V, id: &str, x: f32, y: f32, w: f32) {
    let labels = fields(id);
    let pitch = (w + 10.) / labels.len() as f32;
    let values = parts(p, id);
    for (i, label) in labels.iter().enumerate() {
        let left = x + i as f32 * pitch;
        let width = pitch - 10.;
        c.text([left, y, width, 26.], label, 11.5, MUTED, false, -1);
        let b = [left, y + 28., width, 34.];
        c.input_surface(b);
        if id == "days" && i == 1 {
            c.icon([left + 7., y + 37., 17., 15.], '\u{e787}', ACC);
            c.song_text(
                [left + 28., y + 28., width - 31., 34.],
                if values[1].is_empty() {
                    "选择日期"
                } else {
                    values[1]
                },
                11.5,
                ACC,
                true,
            );
            c.hit(b, "pick_countdown");
            continue;
        }
        if id != "days" {
            let middle = [left + 28., y + 28., width - 56., 34.];
            button(
                c,
                [left, y + 28., 26., 34.],
                &format!("step:{id}:{i}:down"),
                "−",
                false,
            );
            button(
                c,
                [left + width - 26., y + 28., 26., 34.],
                &format!("step:{id}:{i}:up"),
                "＋",
                false,
            );
            c.text(middle, values[i], 12., WHITE, true, 0);
            c.hit(middle, format!("edit:part:{id}:{i}"));
            continue;
        }
        let empty = values[i].is_empty();
        let placeholder = match (id, i) {
            ("days", 0) => "输入名称",
            _ => "1–480",
        };
        c.song_text(
            [left + 9., y + 28., width - 18., 34.],
            if empty { placeholder } else { values[i] },
            12.5,
            if empty { MUTED } else { WHITE },
            false,
        );
        c.hit(b, format!("edit:part:{id}:{i}"));
    }
}

fn style_controls(
    c: &mut Canvas,
    p: &V,
    sel: &str,
    row: usize,
    [field, cy, fw]: [f32; 3],
    slider: [f32; 3],
) {
    let (key, palette) = if row == 0 {
        ("color", COLORS)
    } else {
        ("bgColor", BACKGROUNDS)
    };
    let step = fw / palette.len() as f32;
    let index = style(p, sel, key);
    for (j, color) in palette.into_iter().enumerate() {
        let x = field + step * j as f32;
        let cx = x + step / 2.;
        let b = [x, cy - 16., step, 32.];
        let active = index == j && (row == 0 || style(p, sel, "bgOpacity") > 0);
        if active || inside(b, c.mouse) {
            c.swatch(
                [cx - 12., cy - 12., 24., 24.],
                12.,
                0,
                if active { WHITE } else { 0x70ffffff },
            );
        }
        c.swatch(
            [cx - 9., cy - 9., 18., 18.],
            9.,
            if color == 0 { 0x44ffffff } else { color },
            0x50ffffff,
        );
        if color == 0 {
            glyph(c, cx, cy, '\u{e790}', 12., WHITE)
        } else if active {
            glyph(
                c,
                cx,
                cy,
                '\u{e73e}',
                11.,
                if row == 0 { INK } else { WHITE },
            )
        }
        c.hit(b, format!("grid:{key}:{sel}:{j}"));
    }
    let (key, max, unit) = if row == 0 {
        ("opacity", 4, 15)
    } else {
        ("bgOpacity", 10, 10)
    };
    let val = style(p, sel, key);
    let pos = if row == 0 { max - val } else { val };
    let pct = if row == 0 {
        100 - val * unit
    } else {
        val * unit
    };
    let [field, cy, fw] = slider;
    let edge = field + fw;
    let len = fw - 54.;
    let dx = len / max as f32;
    c.fill([field + 5., cy - 2., len, 4.], 2., 0x40ffffff);
    c.fill([field + 5., cy - 2., dx * pos as f32, 4.], 2., ACC);
    for i in 0..=max {
        let cx = field + 5. + dx * i as f32;
        let b = [cx - dx / 2., cy - 14., dx, 28.];
        let r = if pos == i {
            5.5
        } else if inside(b, c.mouse) {
            4.
        } else {
            1.7
        };
        c.fill(
            [cx - r, cy - r, r * 2., r * 2.],
            r,
            if pos == i { WHITE } else { 0xaac7e1fc },
        );
        let target = if row == 0 { max - i } else { i };
        c.hit(b, format!("grid:{key}:{sel}:{target}"));
    }
    c.text(
        [edge - 47., cy - 15., 47., 30.],
        &format!("{pct}%"),
        12.,
        WHITE,
        true,
        1,
    );
}
pub fn global_background(c: &mut Canvas, p: &V, x: f32, y: f32, w: f32) -> f32 {
    let wide = w >= 630.;
    let height = if wide { 62. } else { 110. };
    c.boxed([x, y, w, height], 15., 0x39101b2b, LINE);
    let middle = y + height * 0.5;
    let title_y = if wide { middle } else { y + 25. };
    c.text(
        [x + 16., title_y - 16., 100., 32.],
        "全局背景",
        14.,
        WHITE,
        true,
        -1,
    );
    let (palette, slider) = if wide {
        let sw = (w * 0.29).min(216.);
        let left = x + 101. + sw;
        c.text(
            [left + 10., middle - 15., 56., 30.],
            "不透明度",
            12.,
            MUTED,
            false,
            -1,
        );
        (
            [x + 96., middle, sw],
            [left + 74., middle, x + w - left - 208.],
        )
    } else {
        let sw = (w - 126.).min(218.);
        c.text(
            [x + 16., y + 48., 65., 23.],
            "不透明度",
            12.,
            MUTED,
            false,
            -1,
        );
        ([x + 96., title_y, sw], [x + 20., y + 86., w - 159.])
    };
    style_controls(c, p, GLOBAL, 1, palette, slider);
    let overrides = p["Grid"]["style"][index(p)].as_object().is_some_and(|m| {
        m.values()
            .any(|item| item.get("bgColor").is_some() || item.get("bgOpacity").is_some())
    });
    let cy = if wide { middle } else { y + 81. };
    button(
        c,
        [x + w - 121., cy - 16., 106., 32.],
        "grid:applyBackground",
        if overrides {
            "应用到全部"
        } else {
            "全部已同步"
        },
        overrides,
    );
    height
}
fn inspector(
    c: &mut Canvas,
    p: &V,
    sel: &str,
    [x, y, w]: [f32; 3],
    (d, frame, section): (&V, usize, usize),
) -> f32 {
    use components::quick::{link, number, switches};
    let component = components::get(sel).unwrap();
    let title = component.name;
    let start = x + 15.;
    let edge = x + w - 15.;
    let width = w - 30.;
    let field = start + 72.;
    let fw = width - 72.;
    let height = if section == 1 && p["Grid"]["single"][index(p)] == true {
        412.
    } else {
        444.
    };
    c.boxed([x, y, w, height], 16., 0x77101b2b, 0x30ffffff);
    let tutorial = crate::form::guide::available(sel);
    if tutorial {
        button(
            c,
            [edge - 145., y + 15., 57., 28.],
            &format!("guide:{sel}"),
            "教程",
            false,
        );
    }
    let col = style(p, sel, "color");
    badge(c, sel, start, y + 13., 32., COLORS[col]);
    c.text(
        [
            start + 41.,
            y + 8.,
            w - if tutorial { 221. } else { 158. },
            42.,
        ],
        title,
        14.,
        WHITE,
        true,
        -1,
    );
    let pos = ids(p).iter().position(|k| k == sel).unwrap_or(0);
    for (i, (key, g, enabled)) in [
        ("up", '\u{e74a}', pos > 0),
        ("down", '\u{e74b}', pos + 1 < ids(p).len()),
        ("remove", '\u{e74d}', ids(p).len() > 1),
    ]
    .into_iter()
    .enumerate()
    {
        let b = [edge - 82. + i as f32 * 29., y + 15., 27., 28.];
        if enabled {
            if inside(b, c.mouse) {
                c.fill(b, 7., if i == 2 { 0x30ff776d } else { 0x19ffffff })
            }
            c.tip(
                b,
                format!("grid:{key}:{sel}"),
                ["上移", "下移", "移除组件"][i],
            );
        }
        glyph(
            c,
            b[0] + 13.5,
            y + 29.,
            g,
            13.,
            if !enabled {
                0x48ffffff
            } else if i == 2 {
                0xffffada8
            } else {
                MUTED
            },
        );
    }
    let bg = if d["dark"] == true {
        0xffd6e3f2
    } else {
        0x66050e1c
    };
    c.boxed([start, y + 55., width, 99.], 12., bg, LINE);
    super::layout::preview_tile(c, d, sel, frame, [start + 8., y + 62., width - 16., 85.]);
    let advanced = component.details().is_some()
        || matches!(
            sel,
            "net" | "disk" | "ping" | "RecentMemos" | "clipboard" | "Clock" | "volume" | "spectrum"
        );
    let tabs: &[&str] = if advanced {
        &["功能", "外观", "高级"]
    } else {
        &["功能", "外观"]
    };
    let section = if section < tabs.len() { section } else { 0 };
    options(c, [start, y + 166., width, 34.], tabs, section, "section");
    let mut row = y + 210.;
    if section == 1 {
        if p["Grid"]["single"][index(p)] != true {
            c.text([start, row, 70., 30.], "占宽", 11.5, MUTED, false, -1);
            options(
                c,
                [field, row, fw, 30.],
                &["半行", "整行"],
                style(p, sel, "span"),
                &format!("grid:span:{sel}"),
            );
            row += 32.;
        }
        for (i, label) in [
            "大小",
            "文字颜色",
            "文字不透明度",
            "背景颜色",
            "背景不透明度",
        ]
        .iter()
        .enumerate()
        {
            c.text(
                [start, row + i as f32 * 32., 70., 30.],
                label,
                11.5,
                MUTED,
                false,
                -1,
            );
        }
        options(
            c,
            [field, row, fw, 30.],
            &["小", "中", "大"],
            style(p, sel, "size"),
            &format!("grid:size:{sel}"),
        );
        for i in 0..2 {
            let cy = row + 47. + i as f32 * 64.;
            style_controls(c, p, sel, i, [field, cy, fw], [field, cy + 32., fw]);
        }
        button(
            c,
            [start, row + 163., width, 29.],
            &format!("grid:reset:{sel}"),
            "恢复默认外观",
            false,
        );
        return height;
    }
    let detail = section == 2;
    if !detail {
        if sel == "launcher" {
            c.text(
                [start, row, width, 24.],
                "每行显示数量",
                12.,
                MUTED,
                false,
                -1,
            );
            options(
                c,
                [start, row + 27., width, 34.],
                &["自动", "1", "2", "3", "4", "5", "6"],
                p["LauncherColumns"].as_u64().unwrap_or(0) as usize,
                "launcher_columns",
            );
            row += 72.;
            let half = (width - 8.) / 2.;
            button(
                c,
                [start, row, half, 34.],
                "extra:launcher:add",
                "添加应用",
                false,
            );
            button(
                c,
                [start + half + 8., row, half, 34.],
                "extra:launcher:folder",
                "添加文件夹",
                false,
            );
            row += 42.;
        }
        if sel == "clipboard" {
            options(
                c,
                [start, row, width, 32.],
                &["全部", "文字", "图片", "文件"],
                p["ClipType"].as_u64().unwrap_or(0) as usize,
                "cliptype",
            );
            row += 42.;
        }
        let quick = choices(sel);
        if !quick.is_empty() {
            options(
                c,
                [start, row, width, 32.],
                quick,
                component.selection(p),
                &format!("grid:quick:{sel}"),
            );
            row += 40.;
        }
        if !fields(sel).is_empty() {
            draw_fields(c, p, sel, start, row, width);
            row += 76.;
            if sel == "days" {
                let count = countdowns(p).len();
                let step = (width + 4.) / 3.;
                button(
                    c,
                    [start, row, step - 4., 32.],
                    "add_countdown",
                    "＋ 新增",
                    true,
                );
                if count > 1 || count == 1 && part(p, "days:1").is_empty() {
                    button(
                        c,
                        [start + step, row, step - 4., 32.],
                        "next_countdown",
                        &format!("切换 · {count}"),
                        false,
                    );
                }
                if !part(p, "days:1").is_empty() {
                    button(
                        c,
                        [start + 2. * step, row, step - 4., 32.],
                        "clear_countdown",
                        "移除当前",
                        false,
                    );
                }
                row += 40.;
            }
        }
        if sel == "disk" {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetLogicalDrives() -> u32;
            }
            let drives = unsafe { GetLogicalDrives() };
            let saved = arg(p, sel).to_ascii_uppercase();
            c.text(
                [start, row, width, 24.],
                "监测磁盘 · 可多选",
                12.,
                MUTED,
                false,
                -1,
            );
            row += 29.;
            let mut count = 0;
            for (i, letter) in ('A'..='Z').enumerate() {
                let checked = saved.contains(letter);
                if drives & (1 << i) == 0 && !checked {
                    continue;
                }
                let pitch = (width + 5.) / 6.;
                let b = [
                    start + (count % 6) as f32 * pitch,
                    row + (count / 6) as f32 * 34.,
                    pitch - 5.,
                    29.,
                ];
                button(
                    c,
                    b,
                    &format!("drive:{letter}"),
                    &format!("{letter}:"),
                    checked,
                );
                count += 1;
            }
            row += ((count + 5) / 6) as f32 * 34.;
        }
        if sel == "ping" && p["Grid"]["chatgptLatency"] != true {
            let b = [start, row, width, 34.];
            c.input_surface(b);
            let target = arg(p, sel);
            c.song_text(
                [start + 10., row, width - 20., 34.],
                if target.is_empty() {
                    "自动检测网关 · 可填 IPv4"
                } else {
                    target
                },
                12.,
                WHITE,
                false,
            );
            c.hit(b, "edit:extra:ping");
            row += 44.;
        }
        for &(key, label) in switches(sel) {
            let b = [start, row, width, 35.];
            if inside(b, c.mouse) {
                c.fill(b, 8., 0x14ffffff);
            }
            c.text(
                [start + 3., row, width - 48., 35.],
                label,
                13.,
                WHITE,
                false,
                -1,
            );
            let on = p[key] == true;
            c.fill(
                [edge - 39., row + 8., 36., 19.],
                10.,
                if on { ACC } else { 0x45ffffff },
            );
            c.fill(
                [edge - if on { 19. } else { 36. }, row + 11., 13., 13.],
                7.,
                if on { INK } else { WHITE },
            );
            c.hit(b, format!("toggle:{key}"));
            row += 36.;
        }
    }
    if let Some((key, label, unit)) = number(sel)
        && (sel == "ping") == detail
    {
        c.text(
            [start + 3., row, width - 136., 32.],
            label,
            12.,
            WHITE,
            false,
            -1,
        );
        button(
            c,
            [edge - 131., row, 30., 32.],
            &format!("dec:{key}"),
            "−",
            false,
        );
        let b = [edge - 98., row, 65., 32.];
        c.input_surface(b);
        c.text(b, &format!("{} {unit}", p[key]), 12., WHITE, true, 0);
        c.hit(b, format!("edit:{key}"));
        button(
            c,
            [edge - 30., row, 30., 32.],
            &format!("inc:{key}"),
            "＋",
            false,
        );
        row += 42.;
    }
    if detail && sel == "disk" {
        c.text(
            [start, row, width, 28.],
            "自定义盘符 · 用逗号分隔",
            12.,
            MUTED,
            false,
            -1,
        );
        let b = [start, row + 32., width, 34.];
        c.input_surface(b);
        c.song_text(
            [start + 9., row + 32., width - 18., 34.],
            arg(p, sel),
            13.,
            WHITE,
            false,
        );
        c.hit(b, "edit:extra:disk");
        row += 76.;
    }
    if !detail && !components::quick::presets(sel).is_empty() {
        let choices = components::quick::presets(sel);
        let labels = choices.iter().map(|(name, _)| *name).collect::<Vec<_>>();
        let current = choices
            .iter()
            .position(|(_, spec)| *spec == arg(p, sel))
            .unwrap_or(usize::MAX);
        options(
            c,
            [start, row, width, 34.],
            &labels,
            current,
            &format!("preset:{sel}"),
        );
        row += 44.;
    }
    if detail && sel == "net" {
        let names = crate::ui::list(&d["samples"]["net"]["interfaces"]);
        let current = arg(p, "net");
        let index = names.iter().position(|n| n == current).map_or(0, |i| i + 1);
        let next = |i: usize| if i == 0 { "" } else { s(&names[i - 1]) };
        c.text([start, row, width, 26.], "监测网卡", 12., MUTED, false, -1);
        row += 29.;
        button(
            c,
            [start, row, 32., 32.],
            &format!(
                "adapter:{}",
                next((index + names.len()) % (names.len() + 1))
            ),
            "‹",
            false,
        );
        button(
            c,
            [edge - 32., row, 32., 32.],
            &format!("adapter:{}", next((index + 1) % (names.len() + 1))),
            "›",
            false,
        );
        c.text(
            [start + 35., row, width - 70., 32.],
            if current.is_empty() {
                "全部网卡"
            } else {
                current
            },
            12.,
            WHITE,
            true,
            0,
        );
        row += 42.;
        if !current.is_empty() {
            button(
                c,
                [start, row, width, 30.],
                "adapter:",
                "恢复全部网卡",
                false,
            );
            row += 38.;
        }
    }
    if detail && matches!(sel, "Audio" | "Media") {
        let (key, label, empty) = match sel {
            "Audio" => ("AudioName", "耳机显示名称", "使用设备名称"),
            _ => ("MusicDir", "本地歌词 · FLAC 文件夹", "粘贴文件夹路径"),
        };
        c.text([start, row, width, 26.], label, 12., MUTED, false, -1);
        row += 28.;
        let b = [start, row, width, 34.];
        c.input_surface(b);
        let value = s(&p[key]);
        c.song_text(
            [start + 9., row, width - 18., 34.],
            if value.is_empty() { empty } else { value },
            12.,
            if value.is_empty() { MUTED } else { WHITE },
            false,
        );
        c.hit(b, format!("edit:{key}"));
        row += 45.;
        if sel == "Media" {
            let status = if d["lyrics"] == true {
                s(&d["lyricSource"])
            } else {
                "读取所选文件夹内的内嵌歌词"
            };
            c.song_text([start, row, width, 26.], status, 12., MUTED, false);
            row += 32.;
        }
    }
    if detail
        && sel == "Weather"
        && let Some(label) = component.details()
    {
        button(
            c,
            [start, row, width, 34.],
            &format!("details:{sel}"),
            label,
            false,
        );
        row += 43.;
    }
    if detail == advanced
        && let Some((cmd, label)) = link(sel)
    {
        button(c, [start, row, width, 34.], cmd, label, false);
        row += 43.;
    }
    if detail && sel == "RecentMemos" {
        button(
            c,
            [start, row, width, 34.],
            "memo_history",
            "查看备忘与计划",
            false,
        );
        row += 43.;
    }
    if !detail && components::tools::has_panel(sel) {
        button(
            c,
            [start, row, width, 34.],
            &format!("tool:{sel}"),
            "打开操作面板",
            false,
        );
        row += 42.;
    }
    let hint = match sel {
        "work" => "每次调整 15 分钟，支持跨夜",
        "timer" => "运行中的倒计时不受影响",
        "volume" => "关闭快捷静音后，单击麦克风打开声音面板",
        "brightness" => "在操作面板中分别调节各块屏幕",
        "clipboard" => "仅在展开操作面板时读取剪贴板历史",
        "launcher" => "空间较窄时仅显示图标，添加后立即保存",
        "focus" => "预设时间为专注分钟数 / 休息分钟数",
        "sit" => "空闲 3 分钟后重新计时",

        "ping" => "可自动检测网关，也可指定 IPv4",
        "net" if detail => "保存后开始采集所选网卡的流量",
        "net" => "箭头分别表示下载与上传",
        "days" => "每个日期一个事件，桌面滚轮切换",
        "capture" => "截图或录屏前可选择区域",
        "hotspot" => "连接信息由 Windows 管理",
        "Media" => "联网查词会向 LRCLIB 发送歌名和歌手",
        "Weather" if detail => "管理城市、天气服务和预警阈值",
        "RecentMemos" => "滚轮浏览列表，点击方框标记完成",
        _ => component.help,
    };
    if !hint.is_empty() && row <= y + 398. {
        c.song_text(
            [start + 2., y + 401., width - 4., 29.],
            hint,
            11.5,
            MUTED,
            false,
        );
    }
    height
}
fn tile_positions(p: &V, x: f32, mut y: f32, w: f32) -> Vec<Box4> {
    let mut positions = Vec::with_capacity(ids(p).len());
    let single = p["Grid"]["single"][index(p)] == true;
    let mut right = false;
    for id in ids(p).iter().map(s) {
        let wide = single || style(p, id, "span") == 1;
        if wide && right {
            y += 57.;
            right = false
        }
        let width = if wide { w } else { (w - 10.) / 2. };
        let a = if right { x + width + 10. } else { x };
        let b = [a, y, width, 49.];
        positions.push(b);
        if wide || right {
            y += 57.;
            right = false
        } else {
            right = true
        }
    }

    positions
}
pub fn scroll_to(p: &V, selected: &str, view: f32) -> f32 {
    let positions = tile_positions(p, 0., 42., 400.);
    let bottom = positions.last().map_or(0., |b| b[1] + b[3]);
    let target = ids(p)
        .iter()
        .position(|v| v == selected)
        .map_or(0., |i| positions[i][1]);
    (target - view * 0.35).clamp(0., (bottom - view).max(0.))
}
fn tiles(c: &mut Canvas, p: &V, sel: &str, x: f32, y: f32, w: f32) -> f32 {
    let positions = tile_positions(p, x, y, w);
    let bottom = positions.last().map_or(y, |b| b[1] + b[3]);
    for (j, id) in ids(p).iter().map(s).enumerate() {
        let b = positions[j];
        let [a, y, width, _] = b;
        let on = id == sel;
        let hot = inside(b, c.mouse);
        let col = COLORS[style(p, id, "color")];
        c.boxed(
            b,
            12.,
            if on {
                0x444691ce
            } else if hot {
                0x25ffffff
            } else {
                0x10ffffff
            },
            if on {
                0xd087cdff
            } else if hot {
                0x56a8d9ff
            } else {
                0x1effffff
            },
        );
        let bg = background(p, id);
        if bg >> 24 > 0 {
            c.swatch([a + 1., y + 1., width - 2., 47.], 11., bg, 0);
        }
        badge(c, id, a + 10., y + 9., 31., col);
        c.text(
            [
                a + 51.,
                y,
                width - if width < 180. { 78. } else { 103. },
                49.,
            ],
            name(id),
            13.,
            if col == 0 { WHITE } else { col },
            true,
            -1,
        );
        let end = a + width;
        if width >= 180. {
            c.text(
                [end - 54., y, 24., 49.],
                ["小", "中", "大"][style(p, id, "size")],
                11.,
                if on { ACC } else { 0xaaaabed3 },
                false,
                0,
            );
        }
        for q in 0..2 {
            for r in 0..3 {
                c.fill(
                    [
                        end - 21. + q as f32 * 4.5,
                        y + 19. + r as f32 * 4.5,
                        2.3,
                        2.3,
                    ],
                    1.2,
                    if hot { WHITE } else { 0x92bfd6e9 },
                )
            }
        }
        c.hit(b, format!("tile:{j}"));
    }
    bottom
}

pub fn pin_inspector(width: f32, view: f32) -> bool {
    width >= 652. && view >= 451.
}
pub fn editor(
    c: &mut Canvas,
    p: &V,
    selected: &str,
    [x, mut y, w]: [f32; 3],
    viewport: [f32; 2],
    context: (&V, usize, usize),
) -> f32 {
    let split = w >= 652.;
    let r = x + w;
    let sel = if has(p, selected) {
        selected
    } else {
        s(&ids(p)[0])
    };
    let side = if split {
        (w * 0.43).clamp(298., 380.)
    } else {
        w
    };
    let left = if split { w - side - 16. } else { w };
    let sticky = pin_inspector(w, viewport[1]);
    let iy = if sticky { viewport[0] } else { y };
    let bottom = y + inspector(c, p, sel, [r - side, iy, side], context);
    if !split {
        y = bottom + 12.
    }
    c.text(
        [x, y, 94., 32.],
        &format!("已启用  {}", ids(p).len()),
        14.,
        WHITE,
        true,
        -1,
    );
    options(
        c,
        [x + left - 116., y, 116., 32.],
        &["单列", "双列"],
        if p["Grid"]["single"][index(p)] == true {
            0
        } else {
            1
        },
        "grid:columns",
    );
    y = tiles(c, p, sel, x, y + 42., left).max(bottom) + 12.;
    if ids(p).len() == CATALOG.len() {
        return y;
    }
    let w = if split { left } else { w };
    c.fill([x, y, w, 1.], 0., LINE);
    let cols = (w / 166.).floor().max(2.) as usize;
    let pitch = (w + 10.) / cols as f32;
    {
        let items = CATALOG.iter().filter(|v| !has(p, v.id));
        c.text([x, y, w, 40.], "添加组件", 14., WHITE, true, -1);
        y += 40.;
        let mut count = 0usize;
        for (j, item) in items.enumerate() {
            let (id, title) = (item.id, item.name);
            let a = x + (j % cols) as f32 * pitch;
            let top = y + (j / cols) as f32 * 53.;
            let b = [a, top, pitch - 10., 44.];
            let hot = inside(b, c.mouse);
            c.boxed(
                b,
                11.,
                if hot { 0x28a8d9ff } else { 0x0dffffff },
                if hot { 0x70a8d9ff } else { 0x1cffffff },
            );
            badge(c, id, a + 9., top + 8., 28., 0);
            c.text(
                [a + 46., top, pitch - 83., 44.],
                title,
                12.5,
                WHITE,
                false,
                -1,
            );
            glyph(
                c,
                a + pitch - 29.,
                top + 22.,
                '\u{e710}',
                12.,
                if hot { ACC } else { 0xbbc4d5e9 },
            );
            c.hit(b, format!("grid:add:{id}"));
            count += 1;
        }
        y += count.div_ceil(cols) as f32 * 53. + 6.;
    }
    y
}
