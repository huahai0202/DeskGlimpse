use crate::{
    V,
    paint::*,
    ui::{pulse, s},
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct AudioPages {
    page: usize,
    count: usize,
    delta: f32,
    due: Option<Instant>,
}

impl AudioPages {
    pub fn set_devices(&mut self, audio: &V) -> usize {
        let count = audio["items"].as_array().map_or(0, Vec::len);
        if self.count != count {
            *self = Self {
                count,
                ..Default::default()
            };
        }
        self.page
    }

    pub fn multiple(&self) -> bool {
        self.count > 1
    }

    fn step(&mut self, previous: bool) {
        let pages = self.count;
        self.page = (self.page + if previous { pages - 1 } else { 1 }) % pages;
    }

    pub fn wheel(&mut self, amount: f32) -> usize {
        self.due = None;
        match crate::grid::wheel(&mut self.delta, amount) {
            "page:prev" => self.step(true),
            "page:next" => self.step(false),
            _ => {}
        }
        self.page
    }

    pub fn advance(&mut self, now: Instant, active: bool) -> Option<usize> {
        if !active || !self.multiple() {
            self.due = None;
            return None;
        }
        self.delta = 0.;
        let next = now + Duration::from_secs(5);
        if now < *self.due.get_or_insert(next) {
            return None;
        }
        self.due = Some(next);
        self.step(false);
        Some(self.page)
    }
}

#[test]
fn audio_paging() {
    let mut p = AudioPages::default();
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let devices = serde_json::json!({"items":[1,2,3]});
    p.set_devices(&devices);
    assert_eq!(p.advance(start, true), None);
    assert_eq!(p.advance(at(5), true), Some(1));
    assert_eq!(p.advance(at(12), false), None);
    assert_eq!(p.wheel(-1.), 2);
    assert_eq!(p.wheel(-1.), 0);
    assert_eq!(p.wheel(1.), 2);
    assert_eq!(p.set_devices(&devices), 2);
    assert_eq!(p.advance(at(14), true), None);
    assert_eq!(p.advance(at(19), true), Some(0));
    assert_eq!(p.set_devices(&serde_json::json!({"items":[1,2]})), 0);
    assert!(p.multiple());
    assert_eq!(p.wheel(1.), 1);
    assert_eq!(p.set_devices(&serde_json::json!({"items":[1]})), 0);
    assert!(!p.multiple());
}

pub(super) fn draw(c: &mut Canvas, view: super::View) {
    let super::View {
        data,
        id,
        w,
        frame,
        fg: col,
        ..
    } = view;
    c.hit([0., 0., w, 68.], format!("expand:{id}"));
    let audio = &data["audio"];
    let (v, page) = match audio["items"].as_array().filter(|items| items.len() > 1) {
        Some(items) => {
            let index = data["audioPage"].as_u64().unwrap_or(0) as usize % items.len();
            (&items[index], Some((index, items.len())))
        }
        None => (audio, None),
    };
    let o = &data["o"];
    let (x, y) = (0., 4.);
    let pct = v["pct"].as_i64();
    let lvl = v["level"].as_u64();
    let status = s(&v["status"]);
    let online = v["online"] == true;
    let name = if page.is_some() {
        s(&v["name"])
    } else {
        device_name(o, v)
    };
    if let Some((i, count)) = page {
        c.text(
            [x + w - 55., y + 34., 55., 16.],
            &format!("{} / {}", i + 1, count),
            11.,
            col,
            false,
            1,
        );
    }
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
    let opacity = c.meter(2, if online { 1. } else { 0.45 }, o["Motion"] == true);
    c.image([x, y, 49., 41.], "audio", None, opacity);
    c.text([x + 58., y, w - 117., 20.], name, 15., col, true, -1);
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
        [x + 71., y + 20., w - 126., 20.],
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
    if page.is_some() {
        c.text([x + w - 53., y + 2., 53., 36.], &val, 22., accent, true, 1);
    } else {
        c.rolling(0, [x + w - 53., y + 2., 53., 36.], &val, 22., col, 1);
    }
    let bar = [x + 3., y + 54., w - 3., 5.];
    c.fill([bar[0] - 1., bar[1] - 1., w - 1., 7.], 3.5, 0x6506111f);
    c.fill(bar, 2.5, if online { 0x889daebb } else { 0xd5c8d3dd });
    let f = pct
        .map(|p| p as f32 / 100.)
        .unwrap_or(lvl.unwrap_or(0) as f32 / 3.)
        .clamp(0., 1.);
    let unknown = pct.is_none() && lvl.is_none();
    let width = if unknown {
        c.reset_meter(0);
        bar[2]
    } else {
        let width = bar[2] * c.meter(0, f, page.is_none() && o["Motion"] == true);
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

pub fn device_name<'a>(o: &'a V, v: &'a V) -> &'a str {
    let custom = s(&o["AudioName"]).trim();
    if !custom.is_empty() {
        custom
    } else {
        v["name"]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or("蓝牙耳机")
    }
}
