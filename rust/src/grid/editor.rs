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
    glyph(c, x + side / 2., y + side / 2., g, side * 0.55, color);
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
        let empty = values[i].is_empty();
        let placeholder = match (id, i) {
            ("work", _) => "HH:MM",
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

fn inspector(c: &mut Canvas, p: &V, sel: &str, x: f32, y: f32, w: f32) -> f32 {
    let &Component {
        name: title,
        help,
        default,
        ..
    } = components::get(sel).unwrap();
    let chat = sel == "ping" && p["Grid"]["chatgptLatency"] == true;
    let help = if chat {
        "chatgpt.com · HTTPS · 每 10 秒"
    } else {
        help
    };
    let editable = !chat && (!default.is_empty() || matches!(sel, "days" | "ping"));
    let quick = choices(sel);
    let split_fields = !fields(sel).is_empty();
    let base = if split_fields {
        325.
    } else if editable {
        316.
    } else if !help.is_empty() {
        277.
    } else {
        248.
    };
    let height = base + if quick.is_empty() { 0. } else { 42. };
    let edge = x + w - 15.;
    let start = x + 15.;
    let field = start + 62.;
    let fw = edge - field;
    c.boxed([x, y, w, height + 43.], 15., 0x65101b2b, 0x28ffffff);
    let col = style(p, sel, "color");
    badge(c, sel, start, y + 13., 32., COLORS[col]);
    c.text(
        [start + 41., y + 8., w - 150., 42.],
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
            c.hit(b, format!("grid:{key}:{sel}"));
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
    c.fill([start, y + 57., w - 30., 1.], 0., LINE);
    for (i, label) in ["占宽", "大小", "颜色", "不透明度"].iter().enumerate() {
        c.text(
            [start, y + 69. + i as f32 * 44., 62., 34.],
            label,
            12.,
            MUTED,
            false,
            -1,
        );
    }
    options(
        c,
        [field, y + 69., fw, 34.],
        &["半行", "整行"],
        style(p, sel, "span"),
        &format!("grid:span:{sel}"),
    );
    options(
        c,
        [field, y + 113., fw, 34.],
        &["小", "中", "大"],
        style(p, sel, "size"),
        &format!("grid:size:{sel}"),
    );
    let step = fw / COLORS.len() as f32;
    for (j, &v) in COLORS.iter().enumerate() {
        let a = field + step * j as f32;
        let cx = a + step / 2.;
        let b = [a, y + 157., step, 34.];
        if j == col || inside(b, c.mouse) {
            c.boxed(
                [cx - 12., y + 162., 24., 24.],
                12.,
                0,
                if j == col { WHITE } else { 0x70ffffff },
            )
        }
        let color = if j == 0 { ACC } else { v };
        c.fill(
            [cx - 9., y + 165., 18., 18.],
            9.,
            if j == 0 { 0x44ffffff } else { color },
        );
        if j == 0 {
            glyph(c, cx, y + 174., '\u{e790}', 12., WHITE)
        } else if j == col {
            glyph(c, cx, y + 174., '\u{e73e}', 11., INK)
        }
        c.hit(b, format!("grid:color:{sel}:{j}"));
    }
    let alpha = style(p, sel, "opacity");
    let len = fw - 54.;
    let cy = y + 218.;
    c.fill([field + 5., cy - 2., len, 4.], 2., 0x40ffffff);
    c.fill(
        [field + 5., cy - 2., len * (4 - alpha) as f32 / 4., 4.],
        2.,
        ACC,
    );
    for i in 0..5 {
        let dx = len / 4.;
        let cx = field + 5. + dx * i as f32;
        let b = [cx - dx / 2., cy - 13., dx, 26.];
        let r = if 4 - i == alpha {
            5.5
        } else if inside(b, c.mouse) {
            4.
        } else {
            2.5
        };
        c.fill(
            [cx - r, cy - r, 2. * r, 2. * r],
            r,
            if 4 - i == alpha { WHITE } else { 0xc0c7e1fc },
        );
        c.hit(b, format!("grid:opacity:{sel}:{}", 4 - i));
    }
    c.text(
        [edge - 47., cy - 15., 47., 30.],
        &format!("{}%", 100 - alpha * 15),
        12.,
        WHITE,
        true,
        1,
    );
    if split_fields {
        draw_fields(c, p, sel, start, y + 250., w - 30.);
    } else if !help.is_empty() {
        c.fill([start, y + 245., w - 30., 1.], 0., LINE);
        c.song_text([start, y + 248., w - 28., 25.], help, 11., MUTED, false);
    }
    if editable && !split_fields {
        let b = [start, y + 273., w - 30., 32.];
        c.input_surface(b);
        c.song_text(
            [start + 9., y + 273., w - 48., 32.],
            if sel == "ping" && arg(p, sel).is_empty() {
                "留空自动检测网关"
            } else {
                arg(p, sel)
            },
            12.,
            WHITE,
            false,
        );
        c.hit(b, format!("edit:extra:{sel}"));
    }
    if !quick.is_empty() {
        let choice = components::get(sel).unwrap().selection(p);
        options(
            c,
            [start, y + base, w - 30., 33.],
            quick,
            choice,
            &format!("grid:quick:{sel}"),
        );
    }
    let by = y + height;
    button(
        c,
        [start, by, 102., 30.],
        &format!("grid:reset:{sel}"),
        "重置样式",
        false,
    );
    match sel {
        "holiday" => button(
            c,
            [edge - 112., by, 112., 30.],
            "open_rest",
            "月历标休",
            false,
        ),
        "days" if !part(p, "days:1").is_empty() => button(
            c,
            [edge - 112., by, 112., 30.],
            "clear_countdown",
            "清空倒数日",
            false,
        ),
        _ => {
            if let Some(label) = components::get(sel).unwrap().details() {
                button(
                    c,
                    [edge - 112., by, 112., 30.],
                    &format!("details:{sel}"),
                    label,
                    false,
                );
            }
        }
    }
    height + 43.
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

pub fn editor(
    c: &mut Canvas,
    p: &V,
    selected: &str,
    x: f32,
    mut y: f32,
    w: f32,
    viewport: [f32; 2],
) -> f32 {
    let split = w >= 652.;
    let r = x + w;
    let sel = if has(p, selected) {
        selected
    } else {
        s(&ids(p)[0])
    };
    let side = if split {
        (w * 0.385).clamp(276., 340.)
    } else {
        w
    };
    let left = if split { w - side - 16. } else { w };
    let sticky = split && viewport[1] >= 405.;
    let iy = if sticky { viewport[0] } else { y };
    let bottom = y + inspector(c, p, sel, r - side, iy, side);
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
