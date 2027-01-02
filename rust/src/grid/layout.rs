use super::*;
pub(super) struct Tile<'a> {
    pub(super) id: &'a str,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) z: f32,
    row: usize,
    inset: f32,
}
#[derive(Default)]
pub(super) struct Page<'a> {
    pub(super) tiles: Vec<Tile<'a>>,
    pub(super) height: f32,
}
pub(super) const FOOTER: f32 = 22.;
// Import the old automatic break once. Invisible tiles keep their stored order.
pub fn init_pages(p: &mut V, d: &V) {
    let cuts = breaks(p).unwrap_or_else(|| {
        layout(d)
            .1
            .iter()
            .skip(1)
            .filter_map(|page| page.tiles.first())
            .filter_map(|t| ids(p).iter().position(|id| id == t.id))
            .collect()
    });
    set_breaks(p, cuts);
}
pub(super) fn layout(d: &V) -> (f32, Vec<Page<'_>>) {
    let p = &d["o"];
    let single = p["Grid"]["single"][index(p)] == true;
    let gap = p["Gap"].as_f64().unwrap_or(36.) as f32 * 0.5;
    let dy = p["RowGap"].as_f64().unwrap_or(16.) as f32;
    let width = if single { 344. } else { 440. + gap };
    let mut tiles = Vec::new();
    for component in components::enabled(p) {
        let id = component.id;
        let wide = single || style(p, id, "span") == 1;
        let cell = if wide { width } else { 220. };
        let pad = if style(p, id, "bgOpacity") > 0 {
            8.
        } else {
            0.
        };
        let Some((content_w, content_h, z)) =
            component.measure(d, cell - 2. * pad, [0.84, 1., 1.19][style(p, id, "size")])
        else {
            continue;
        };
        // Scale the entire single-column clock, including its hit areas and row height.
        let z = if single && id == "Clock" { z * 1.25 } else { z };
        let inset = pad / z;
        let w = if single || pad > 0. {
            cell / z
        } else {
            content_w
        };
        let content_h = if single_row(p, w - 2. * inset) {
            match id {
                "uptime" | "temp" => 56.,
                "hotspot" | "clipboard" => 60.,
                "ping" | "work" | "year" | "disk" | "sit" => 56.,
                "brightness" => 74.,
                "focus" => 66.,
                "timer" => 60.,
                "volume" => 76.,
                "power" if !d["samples"][id]["limit"].is_number() => 56.,
                "power" => 84.,
                _ => content_h,
            }
        } else {
            content_h
        };
        let h = content_h + inset * 1.5;
        let x = (cell - w * z) / 2.;
        tiles.push((
            wide,
            Tile {
                id,
                x,
                y: 0.,
                row: 0,
                inset,
                w,
                h,
                z,
            },
        ));
    }
    let manual = breaks(p);
    let mut cuts = manual
        .iter()
        .flatten()
        .map(|&n| {
            let first = &ids(p)[..n];
            tiles
                .iter()
                .take_while(|(_, t)| first.iter().any(|v| v == t.id))
                .count()
        })
        .collect::<Vec<_>>();
    let limit = d["pageHeight"].as_f64().unwrap_or(f64::INFINITY) as f32;
    let mut rows = Vec::new();
    // Pack consecutive half-width tiles beside tall content, without crossing
    // full-width sections or changing the reading order. Keep each group atomic.
    let mut start = 0;
    while start < tiles.len() {
        let mut end = start + 1;
        let mut height = tiles[start].1.h * tiles[start].1.z;
        if !cuts.contains(&end) && !tiles[start].0 && tiles.get(end).is_some_and(|t| !t.0) {
            let second = &mut tiles[end].1;
            second.x += 220. + gap;
            let right = second.h * second.z;
            let left_shorter = height < right;
            let mut used = height.min(right);
            height = height.max(right);
            end += 1;
            while !cuts.contains(&end) && end < tiles.len() && !tiles[end].0 {
                let t = &mut tiles[end].1;
                let bottom = used + dy + t.h * t.z;
                if bottom > height {
                    break;
                }
                if !left_shorter {
                    t.x += 220. + gap;
                }
                t.y = used + dy;
                used = bottom;
                end += 1;
            }
            let short = start + usize::from(!left_shorter);
            let offset = ((height - used) * 0.5).min(12.);
            tiles[short].1.y += offset;
            for (_, tile) in &mut tiles[start + 2..end] {
                tile.y += offset;
            }
        }
        rows.push((start..end, height));
        start = end;
    }
    // Only legacy layouts use available height. A manual break takes priority.
    let mut pages = Vec::new();
    let mut page = Page::default();
    let mut stream = tiles.into_iter();
    let mut row = 0;
    for (range, height) in rows {
        while cuts.first() == Some(&range.start) {
            cuts.remove(0);
            pages.push(std::mem::take(&mut page));
        }
        if manual.is_none() && !page.tiles.is_empty() && page.height + dy + height > limit {
            pages.push(std::mem::take(&mut page));
        }
        let top = if page.tiles.is_empty() {
            0.
        } else {
            page.height + dy
        };
        if page.tiles.is_empty() {
            row = 0;
        }
        page.height = top + height;
        for (_, mut t) in stream.by_ref().take(range.len()) {
            t.y += top;
            t.row = row;
            page.tiles.push(t);
        }
        row += 1;
    }
    pages.push(page);
    if d["organize"] == true {
        pages.extend(cuts.iter().map(|_| Page::default()));
    } else {
        pages.retain(|page| !page.tiles.is_empty());
        if pages.is_empty() {
            pages.push(Page::default());
        }
    }
    (width, pages)
}
pub fn paginate(d: &mut V, available: f32, requested: usize) -> usize {
    // A single page has no navigation bar, so let it use the entire work area.
    d["pageHeight"] = json!(available.max(90.));
    let pages = match layout(d).1 {
        pages if pages.len() == 1 => pages,
        _ => {
            d["pageHeight"] = json!((available - FOOTER).max(90.));
            layout(d).1
        }
    };
    let count = pages.len();
    let reveal = s(&d["reveal"]);
    let current = pages
        .iter()
        .position(|p| p.tiles.iter().any(|t| t.id == reveal))
        .unwrap_or(requested.min(count - 1));
    let quota = pages[current].tiles.iter().any(|tile| tile.id == "codex");
    d["pages"] = json!(count);
    d["page"] = json!(current);
    d["codexVisible"] = json!(quota);
    current
}
pub const PAGE_EFFECTS: [&str; 5] = ["横滑", "纵滑", "缩放", "揭幕", "无动画"];

// The same transform drives the desktop and the settings preview.
fn page_layer(
    c: &mut Canvas,
    style: u64,
    offset: f32,
    width: f32,
    height: f32,
    previous_height: f32,
    draw: impl FnOnce(&mut Canvas),
) {
    let tr = c.tr;
    let gap = width.min(344.) * 0.03;
    let split = if offset <= 0. {
        width * (1. + offset)
    } else {
        width * offset
    };
    let clip = match style {
        3 if offset <= 0. => [0., 0., split, height],
        3 => [split, 0., width - split, height],
        _ => [0., 0., width, height],
    };
    if clip[2] <= 0. || clip[3] <= 0. {
        return;
    }
    c.clip(clip);
    match style {
        1 => c.tr[1] += offset * (previous_height + gap) * tr[2],
        2 => {
            let z = 1. - 0.22 * offset.abs();
            c.tr[0] += (offset * width + width * (1. - z) * 0.5) * tr[2];
            c.tr[1] += height * (1. - z) * 0.5 * tr[2];
            c.tr[2] *= z;
        }
        3 => {}
        _ => c.tr[0] += offset * (width + gap) * tr[2],
    }
    draw(c);
    c.pop();
    c.tr = tr;
}

pub fn page_preview(c: &mut Canvas, x: f32, y: f32, style: u64, t: f32) {
    let tr = c.tr;
    let clip = c.clip_y;
    c.tr = [x, y, 1.];
    for i in 0..2 {
        page_layer(c, style, i as f32 - t, 70., 38., 38., |c| {
            let ink = if i == 0 { 0xff87d7be } else { ACC };
            c.fill([0., 0., 70., 38.], 7., 0x27ffffff);
            c.fill([7., 7., if i == 0 { 36. } else { 23. }, 5.], 2.5, ink);
            for j in 0..=i {
                let pitch = 59. / (i + 1) as f32;
                c.fill(
                    [7. + pitch * j as f32, 17., pitch - 3., 14.],
                    3.,
                    (ink & 0xffffff) | 0x68000000,
                );
            }
        });
    }
    c.tr = tr;
    c.clip_y = clip;
}

#[derive(Clone, Copy)]
pub struct PageSlide {
    from: f32,
    to: usize,
    slope: f32,
    started: std::time::Instant,
    duration: f32,
}
impl PageSlide {
    pub fn start(
        previous: Option<Self>,
        current: usize,
        to: usize,
        speed: f32,
        now: std::time::Instant,
    ) -> Option<Self> {
        if current == to {
            return previous;
        }
        let previous = previous.filter(|p| p.to == current);
        let from = previous.map_or(current as f32, |p| p.position(now));
        let delta = to as f32 - from;
        if delta.abs() <= 0.001 {
            return None;
        }
        let duration = (0.245 * delta.abs().sqrt().clamp(0.55, 1.4)) / speed.clamp(0.5, 2.);
        // Preserve speed on successive ticks; stop momentum on reversal.
        let slope = previous.map_or(0., |p| (p.velocity(now) * duration / delta).clamp(0., 3.));
        Some(Self {
            from,
            to,
            slope,
            started: now,
            duration,
        })
    }
    fn progress(self, now: std::time::Instant) -> f32 {
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration).min(1.)
    }
    fn position(self, now: std::time::Instant) -> f32 {
        let t = self.progress(now);
        let ease = 1. - (1. - t).powi(3) * (1. + (3. - self.slope) * t);
        self.from + (self.to as f32 - self.from) * ease.clamp(0., 1.)
    }
    fn velocity(self, now: std::time::Instant) -> f32 {
        let t = self.progress(now);
        (self.to as f32 - self.from) / self.duration
            * (1. - t).powi(2)
            * (self.slope + 4. * (3. - self.slope) * t)
    }
}

#[test]
fn slide_retargets_without_jumps() {
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let mid = t + Duration::from_millis(65);
    let a = PageSlide::start(None, 0, 1, 1., t).unwrap();
    assert_eq!(a.position(t), 0.);
    let x = a.position(mid);
    assert!(x > 0. && x < 1.);
    for to in [0, 2] {
        let b = PageSlide::start(Some(a), 1, to, 1., mid).unwrap();
        if to == 2 {
            assert!((a.velocity(mid) - b.velocity(mid)).abs() < 0.001);
        } else {
            assert_eq!(b.velocity(mid), 0.);
        }
        assert!((b.position(mid) - x).abs() < 0.0001);
        assert_eq!(b.position(t + Duration::from_secs(1)), to as f32);
    }
    assert!(PageSlide::start(None, 0, 0, 1., t).is_none());
    assert!(PageSlide::start(None, 0, 1, 2., t).unwrap().position(mid) > x);
}

pub fn wheel(delta: &mut f32, amount: f32) -> &'static str {
    if *delta * amount < 0. {
        *delta = 0.;
    }
    *delta += amount;
    if delta.abs() < 1. {
        return "";
    }
    let up = *delta > 0.;
    *delta = delta.fract();
    if up { "page:prev" } else { "page:next" }
}
fn draw_tile(c: &mut Canvas, d: &V, frame: usize, preview: bool, tile: &Tile<'_>) {
    let &Tile {
        id, x, y, w, h, z, ..
    } = tile;
    let p = &d["o"];
    let bg = background(p, id);
    let dark = d["dark"] == true && (bg >> 24) < 128;
    let fg = if dark { INK } else { WHITE };
    let tr = c.tr;
    c.tr = [tr[0] + x * tr[2], tr[1] + y * tr[2], tr[2] * z];
    c.font = selected_font(p);
    c.shadow = if dark { 0xaaffffff } else { 0x88020913 };
    let color = COLORS[style(p, id, "color")];
    let component = components::get(id).expect("registered tile");
    if tile.inset > 0. {
        c.swatch(
            [0.5, 0.5, w - 1., h - 1.],
            13.,
            bg,
            (((bg >> 24) / 6) << 24) | 0xffffff,
        );
    } else if !preview {
        c.fill([0., 0., w, h], 0., 0x03000000)
    }
    let inner = if component.fixed_width && p["Grid"]["single"][index(p)] != true {
        component.natural
    } else {
        w - 2. * tile.inset
    };
    c.tr[0] += (w - inner) * 0.5 * c.tr[2];
    c.tr[1] += tile.inset * 0.75 * c.tr[2];
    c.style(color, 1. - style(p, id, "opacity") as f32 * 0.15);
    let accent = if color != 0 {
        color
    } else if dark {
        0xff005a80
    } else {
        ACC
    };
    (component.render)(
        c,
        components::View {
            data: d,
            id: component.id,
            w: inner,
            h: h - 1.5 * tile.inset,
            frame,
            preview,
            fg,
            accent,
        },
    );
    c.style(0, 1.);
    c.tr = tr;
}

pub(super) fn preview_tile(c: &mut Canvas, d: &V, id: &str, frame: usize, [x, y, w, h]: Box4) {
    let mut preview;
    let d = if id == "RecentMemos" {
        preview = d.clone();
        preview["organize"] = json!(true);
        if let Some(rows) = preview["memos"].as_array_mut() {
            rows.truncate(3);
        }
        &preview
    } else {
        d
    };
    let Some(mut tile) = layout(d)
        .1
        .into_iter()
        .flat_map(|page| page.tiles)
        .find(|t| t.id == id)
    else {
        c.text(
            [x, y, w, h],
            if id == "Media" {
                "等待播放媒体"
            } else {
                "暂无内容"
            },
            12.,
            MUTED,
            false,
            0,
        );
        return;
    };
    if !single_row(&d["o"], tile.w - 2. * tile.inset)
        && !components::get(id).unwrap().fixed_width
        && !matches!(id, "Media" | "launcher" | "stash" | "language")
    {
        let min = components::get(id).unwrap().natural + tile.inset * 2.;
        tile.w = tile.w.min((w / tile.z).max(min));
    }
    let z = (w / (tile.w * tile.z)).min(h / (tile.h * tile.z)).min(1.);
    tile.x = 0.;
    tile.y = 0.;
    let before = (
        c.tr,
        c.font.clone(),
        c.shadow,
        c.hits.len(),
        c.mouse,
        c.clip_y,
    );
    c.mouse = (-1., -1.);
    c.tr = [
        x + (w - tile.w * tile.z * z) / 2.,
        y + (h - tile.h * tile.z * z) / 2.,
        z,
    ];
    draw_tile(c, d, frame, true, &tile);
    c.hits.truncate(before.3);
    c.clip_y = before.5;
    (c.tr, c.font, c.shadow, c.mouse) = (before.0, before.1, before.2, before.4);
}

pub(super) fn board_size(count: usize, w: f32, h: f32, pw: f32, ph: f32) -> (usize, f32) {
    let mut best = (1, 0.);
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let scale = (w / (cols as f32 * pw))
            .min(h / (rows as f32 * ph))
            .min(1.15);
        if scale > best.1 {
            best = (cols, scale);
        }
    }
    best
}

type Point = (f32, f32);
struct Moving {
    id: String,
    grip: Point,
    last: Point,
    size: Point,
    original: V,
}
struct Tween {
    start: std::time::Instant,
    from: Box4,
    to: Box4,
}
impl Tween {
    fn at(&self, now: std::time::Instant, speed: f32) -> Box4 {
        let t = (now.duration_since(self.start).as_secs_f32() * speed / 0.19).min(1.);
        if t >= 1. {
            return self.to;
        }
        std::array::from_fn(|i| self.to[i] + (self.from[i] - self.to[i]) * (1. - t).powi(3))
    }
}
#[derive(Default)]
pub struct BoardMotion {
    moving: Option<Moving>,
    poses: std::collections::HashMap<String, Tween>,
}
impl BoardMotion {
    pub fn start(&mut self, p: &V, id: &str, b: Box4, mouse: Point) {
        self.moving = Some(Moving {
            id: id.into(),
            grip: (mouse.0 - b[0], mouse.1 - b[1]),
            last: mouse,
            size: (b[2], b[3]),
            original: p["Grid"].clone(),
        });
    }
    pub fn track(&mut self, p: &mut V, c: &Canvas) {
        let Some(m) = &mut self.moving else { return };
        let (x, y) = c.mouse;
        // Don't let the reflow itself start a second move under a stationary cursor.
        if (x - m.last.0).hypot(y - m.last.1) < 7. {
            return;
        }
        // Share gutters between adjacent cells, so a drop in a narrow gap still lands.
        let distance = |b: Box4| {
            let dx = (x - (b[0] + b[2] * 0.5)).abs() - b[2] * 0.5;
            let dy = (y - (b[1] + b[3] * 0.5)).abs() - b[3] * 0.5;
            dx.max(0.).hypot(dy.max(0.))
        };
        let area = c
            .hits
            .iter()
            .find(|h| h.cmd.starts_with("drop:") && inside(h.b, c.mouse));
        let Some(area) = area else { return };
        let Ok(page) = area.cmd[5..].parse::<usize>() else {
            return;
        };
        let hit = c
            .hits
            .iter()
            .filter(|h| {
                h.cmd.starts_with("arrange:")
                    && inside(area.b, (h.b[0] + h.b[2] / 2., h.b[1] + h.b[3] / 2.))
            })
            .min_by(|a, b| distance(a.b).total_cmp(&distance(b.b)));
        let Some(hit) = hit.filter(|h| distance(h.b) <= 18.) else {
            if append_to_page(p, &m.id, page) {
                m.last = c.mouse;
            }
            return;
        };
        let Some(id) = hit.cmd.strip_prefix("arrange:") else {
            return;
        };
        if id == m.id {
            return;
        }
        let after = x >= hit.b[0] + hit.b[2] * 0.5;
        if insert_at(p, &m.id, id, after) {
            m.last = c.mouse;
        }
    }
    fn removal_zone(c: &Canvas) -> bool {
        let (x, y) = c.mouse;
        if x < 0. || x > c.w || y < 0. || y > c.h {
            return false;
        }
        if y <= 67. {
            return x < c.w - 350.;
        }
        // Keep gaps between pages safe during cross-page moves.
        let mut bounds = [c.w, c.h, 0f32, 0f32];
        for h in c.hits.iter().filter(|h| h.cmd.starts_with("drop:")) {
            bounds[0] = bounds[0].min(h.b[0]);
            bounds[1] = bounds[1].min(h.b[1]);
            bounds[2] = bounds[2].max(h.b[0] + h.b[2]);
            bounds[3] = bounds[3].max(h.b[1] + h.b[3]);
        }
        bounds[2] > 0. && (x < bounds[0] - 10. || x > bounds[2] + 10. || y > bounds[3] + 10.)
    }
    pub fn drop_at(&mut self, p: &mut V, c: &Canvas) -> Option<String> {
        if Self::removal_zone(c) && ids(p).len() > 1 {
            let m = self.moving.take()?;
            p["Grid"] = m.original;
            change(p, &format!("remove:{}", m.id), &mut String::new());
            return ids(p).first().and_then(V::as_str).map(String::from);
        }
        self.release(
            p,
            c.hits
                .iter()
                .any(|h| h.cmd.starts_with("drop:") && inside(h.b, c.mouse)),
        )
    }
    pub fn release(&mut self, p: &mut V, apply: bool) -> Option<String> {
        let m = self.moving.take()?;
        if !apply {
            p["Grid"] = m.original;
            return None;
        }
        Some(m.id)
    }
    pub(super) fn position(
        &mut self,
        id: &str,
        target: Box4,
        now: std::time::Instant,
        speed: f32,
    ) -> Box4 {
        let t = self.poses.entry(id.into()).or_insert(Tween {
            start: now,
            from: target,
            to: target,
        });
        if t.to != target {
            t.from = t.at(now, speed);
            t.to = target;
            t.start = now;
        }
        if speed <= 0. {
            target
        } else {
            t.at(now, speed)
        }
    }
}

fn board_card(
    c: &mut Canvas,
    d: &V,
    t: &Tile<'_>,
    [x, y, cell, h]: Box4,
    z: f32,
    lifted: bool,
    hot: bool,
) {
    let light = d["dark"] == true;
    let fg = if light { INK } else { WHITE };
    let tint = if light { 0xff166698 } else { ACC };
    let b = [x, y, cell, h];
    let line = if hot || lifted {
        tint
    } else if light {
        0x24001122
    } else {
        0x20ffffff
    };
    if lifted {
        c.fill([x - 3., y + 6., cell + 6., h + 3.], 12., 0x60020b17);
    }
    c.boxed(
        b,
        10. * z,
        if lifted {
            if light { 0xffe5f3ff } else { 0xff29445e }
        } else if hot {
            0x285bb7ff
        } else if light {
            0x40ffffff
        } else {
            0x0dffffff
        },
        line,
    );
    let mark = c.hits.len();
    let scale = ((cell - 14. * z) / t.w)
        .min((h - 8. * z) / t.h)
        .min(t.z * z)
        .max(0.001);
    let tile = Tile {
        x: x + (cell - t.w * scale) / 2.,
        y: y + (h - t.h * scale) / 2.,
        z: scale,
        ..*t
    };
    c.clip(b);
    if (t.id == "Media" && components::media_height(d) == 0.)
        || (t.id == "RecentMemos" && d["memos"].as_array().is_none_or(Vec::is_empty))
    {
        c.text(b, name(t.id), 13. * z, fg, true, 0);
    } else {
        let local = Tile {
            x: tile.x - x,
            y: tile.y - y,
            ..tile
        };
        if c.board_bitmap(t.id, b, |canvas| draw_tile(canvas, d, 0, true, &local))
            .is_err()
        {
            draw_tile(c, d, 0, true, &tile);
        }
    }
    c.pop();
    c.font = selected_font(&d["o"]);
    c.shadow = 0;
    c.hits.truncate(mark);
}
pub fn overview(c: &mut Canvas, d: &V, motion: &mut BoardMotion) {
    let (width, pages) = layout(d);
    let p = &d["o"];
    let height = pages.iter().map(|pg| pg.height).fold(240f32, f32::max) + 48.;
    let (pw, ph) = (width + 54., height + 78.);
    let (cols, z) = board_size(
        pages.len(),
        (c.w - 32.).max(1.),
        (c.h - 88.).max(1.),
        pw,
        ph,
    );
    let rows = pages.len().div_ceil(cols);
    let x0 = (c.w - cols as f32 * pw * z) / 2.;
    let y0 = 72. + (c.h - 88. - rows as f32 * ph * z) / 2.;

    c.font = selected_font(&d["o"]);
    c.shadow = 0;
    c.fill([0., 0., c.w, c.h], 0., 0xf2141e2d);
    c.text([28., 12., 140., 44.], "桌面整理", 20., WHITE, true, -1);
    if c.w > 640. {
        c.text(
            [140., 12., c.w - 500., 44.],
            &format!("{} 页  ·  {} 个组件", pages.len(), ids(p).len()),
            13.,
            MUTED,
            false,
            -1,
        );
    }
    if pages.len() < CATALOG.len() {
        button(
            c,
            [c.w - 344., 16., 106., 36.],
            "board:add",
            "＋ 新增页面",
            false,
        );
    }
    button(
        c,
        [c.w - 226., 16., 92., 36.],
        "board:cancel",
        "取消",
        false,
    );
    button(
        c,
        [c.w - 122., 16., 96., 36.],
        "board:done",
        "完成整理",
        true,
    );
    c.fill([24., 67., c.w - 48., 1.], 0., LINE);
    let light = d["dark"] == true;
    let bg = if light { 0xffdce6ee } else { 0xff1e2b3c };
    let fg = if light { INK } else { WHITE };
    let now = std::time::Instant::now();
    let speed = if p["Motion"] == true {
        p["Speed"].as_f64().unwrap_or(100.) as f32 / 100.
    } else {
        0.
    };
    let mut floating = None;
    let mut animating = false;
    let mut cards = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let ox = x0 + (i % cols) as f32 * pw * z;
        let oy = y0 + (i / cols) as f32 * ph * z;
        let dest = [ox, oy, z, ph];
        let page_pose = motion.position(&format!("page:{i}"), dest, now, speed);
        animating |= page_pose != dest;
        c.tr = [page_pose[0], page_pose[1], page_pose[2]];
        c.boxed([8., 8., pw - 16., page_pose[3] - 16.], 18., bg, 0x32ffffff);
        c.text(
            [26., 13., 150., 32.],
            &format!("第 {} 页", i + 1),
            15.,
            fg,
            true,
            -1,
        );
        if !page.tiles.is_empty() {
            c.text(
                [pw - 146., 13., 120., 32.],
                &format!("{} 个组件", page.tiles.len()),
                12.,
                fg,
                false,
                1,
            );
        }
        c.hit([8., 8., pw - 16., page_pose[3] - 16.], format!("drop:{i}"));
        if page.tiles.is_empty() {
            if pages.len() > 1 {
                button(
                    c,
                    [pw - 123., 15., 96., 28.],
                    &format!("board:delete:{i}"),
                    "删除空页",
                    false,
                );
            }
            c.boxed([27., 51., width, height - 8.], 12., 0x084691ce, 0x385bb7ff);
            c.text(
                [27., 51., width, height - 8.],
                "拖动组件到这里",
                14.,
                if light { INK } else { MUTED },
                false,
                0,
            );
        }
        for t in &page.tiles {
            let wide = p["Grid"]["single"][index(p)] == true || style(p, t.id, "span") == 1;
            let cell = if wide { width } else { 220. };
            let x = 27. + t.x - (cell - t.w * t.z) / 2.;
            let y = 51. + t.y;
            let h = t.h * t.z;

            let target = [ox + x * z, oy + y * z, cell * z, h * z];
            cards.push((t, target));
        }
    }
    c.tr = [0., 0., 1.];
    for (t, target) in cards {
        c.hit(target, format!("arrange:{}", t.id));
        if let Some(m) = &motion.moving
            && t.id == m.id
        {
            let b = [
                c.mouse.0 - m.grip.0,
                c.mouse.1 - m.grip.1,
                m.size.0,
                m.size.1,
            ];
            c.boxed(target, 10. * z, 0x2645adff, 0xbb84d7ff);
            motion.poses.insert(
                t.id.into(),
                Tween {
                    start: now,
                    from: b,
                    to: b,
                },
            );
            floating = Some((t, b));
            continue;
        }
        let b = motion.position(t.id, target, now, speed);
        animating |= b != target;
        board_card(c, d, t, b, z, false, inside(target, c.mouse));
    }
    if let Some((t, b)) = floating {
        board_card(c, d, t, b, z, true, false);
    }
    if motion.moving.is_some() {
        let hot = BoardMotion::removal_zone(c);
        let b = [14., 9., (c.w - 370.).max(95.), 48.];
        c.fill(b, 12., if hot { 0xff903745 } else { 0xff412834 });
        c.text(
            b,
            if ids(p).len() < 2 {
                "至少保留一个组件"
            } else if hot {
                "松开移除 · 保留设置"
            } else {
                "拖到这里或页面外侧移除"
            },
            15.,
            0xffffc0c0,
            true,
            0,
        );
    }
    c.transitioning = animating;
}
pub fn draw(mut canvas: Option<&mut Canvas>, d: &V, frame: usize, preview: bool) -> (f32, f32) {
    let (width, pages) = layout(d);
    let count = pages.len();
    let index = (d["page"].as_u64().unwrap_or(0) as usize).min(count - 1);
    let page = &pages[index];

    if preview && !page.tiles.is_empty() {
        let mut height = 0f32;
        for t in page.tiles.iter().take_while(|t| t.row < 2) {
            if let Some(c) = canvas.as_deref_mut() {
                draw_tile(c, d, frame, true, t);
            }
            height = height.max(t.y + t.h * t.z);
        }
        return (width, height);
    }
    let dark = d["dark"] == true;
    let mut height = if page.tiles.is_empty() {
        36.
    } else {
        page.height
    };
    let style = d["o"]["PageEffect"].as_u64().unwrap_or(0);
    let mut position = index as f32;
    if let Some(c) = canvas.as_deref_mut() {
        if !preview && let Some(slide) = c.page_slide {
            if style != 4 && c.motion && slide.to == index && slide.from <= (count - 1) as f32 {
                position = slide
                    .position(std::time::Instant::now())
                    .clamp(0., (count - 1) as f32);
            }
            if (position - index as f32).abs() < 0.0005 {
                position = index as f32;
                c.page_slide = None;
            }
        }
        if position != index as f32 {
            c.transitioning = true;
            let first = position.floor() as usize;
            let last = position.ceil() as usize;
            height =
                pages[first].height + (pages[last].height - pages[first].height) * position.fract();
            let mouse = c.mouse;
            let hits = c.hits.len();
            c.mouse = (-1., -1.);
            // Draw only the visible pair. Moving controls must not capture extra wheel ticks.
            for n in first..=last {
                page_layer(
                    c,
                    style,
                    n as f32 - position,
                    width,
                    height,
                    pages[first].height,
                    |c| {
                        for tile in &pages[n].tiles {
                            draw_tile(c, d, frame, false, tile);
                        }
                    },
                );
            }
            c.mouse = mouse;
            c.hits.truncate(hits);
            c.hit([0., 0., width, height], "disabled");
        } else {
            for t in &page.tiles {
                draw_tile(c, d, frame, preview, t);
            }
        }
    }
    if page.tiles.is_empty()
        && let Some(c) = canvas.as_deref_mut()
    {
        button(
            c,
            [0., 0., width, 36.],
            "settings",
            "暂无内容 · 打开设置",
            false,
        )
    }

    if count == 1 {
        return (width, height);
    }
    if let Some(c) = canvas {
        let mid = width / 2.;
        let cy = height + FOOTER * 0.55;
        let pitch = 18f32.min((width - 12.) / count as f32);
        for n in 0..count {
            let x = mid + (n as f32 - (count - 1) as f32 / 2.) * pitch;
            let b = [x - pitch / 2., cy - 10., pitch, 20.];
            let hot = !preview
                && inside(
                    [
                        c.tr[0] + b[0] * c.tr[2],
                        c.tr[1] + b[1] * c.tr[2],
                        pitch * c.tr[2],
                        20. * c.tr[2],
                    ],
                    c.mouse,
                );
            let weight = (1. - (n as f32 - position).abs()).max(0.);
            let w = if weight > 0. {
                4. + 7. * weight
            } else if hot {
                6.
            } else {
                4.
            };
            let tint = if hot {
                if dark { INK } else { ACC }
            } else {
                let alpha = (72. + 78. * weight).round() as u32;
                (alpha << 24) | if dark { 0x14283b } else { 0xc3e5ff }
            };
            c.fill([x - w / 2., cy - 2., w, 4.], 2., tint);
            if !preview {
                c.hit(b, format!("page:go:{n}"));
            }
        }
    }
    (width, height + FOOTER)
}
