mod history;
use crate::paint::*;
use chinese_lunisolar_calendar::LunisolarDate;
use chrono::{Datelike, Duration, Local, NaiveDate};

// 国务院办公厅 2026、2027 年部分节假日安排。月份和日期按 MMDD 编码。
fn default_rest(d: NaiveDate) -> bool {
    matches!((d.year(),d.month()*100+d.day()),
        (
            2026,
            101..=103 | 215..=223 | 404..=406 | 501..=505 | 619..=621 | 925..=927 | 1001..=1007,
        )
        | (2027, 101..=103 | 205..=213 | 403..=405 | 501..=505 | 609 | 915 | 1001..=1007))
}
const REST_KEY: &str = "CalendarRestOverridesV1";
#[derive(Default)]
struct RestDays(BTreeMap<NaiveDate, bool>);
impl RestDays {
    fn is_rest(&self, d: NaiveDate) -> bool {
        self.0.get(&d).copied().unwrap_or_else(|| default_rest(d))
    }
    fn toggle(&mut self, d: NaiveDate) {
        if self.0.remove(&d).is_none() {
            self.0.insert(d, !default_rest(d));
        }
    }
    fn encode(&self) -> Vec<u8> {
        let entries: BTreeMap<_, _> = self
            .0
            .iter()
            .map(|(d, rest)| (d.to_string(), *rest))
            .collect();
        serde_json::to_vec(&entries).unwrap()
    }
    fn decode(bytes: &[u8]) -> Self {
        let map = serde_json::from_slice::<BTreeMap<String, bool>>(bytes).unwrap_or_default();
        Self(
            map.into_iter()
                .filter_map(|(s, v)| Some((s.parse().ok()?, v)))
                .collect(),
        )
    }
}
fn label(d: NaiveDate) -> (String, bool) {
    let Ok(l) = LunisolarDate::from_date(d) else {
        return (String::new(), false);
    };
    let m = l.to_lunar_month();
    let day = l.to_lunar_day();
    let name = match (d.month(), d.day()) {
        (1, 1) => "元旦",
        (5, 1) => "劳动节",
        (10, 1) => "国庆",
        (4, 5) if matches!(d.year(), 2026 | 2027) => "清明",
        _ => match (m.to_u8_raw(), day.to_u8()) {
            (1, 1) => "春节",
            (1, 15) => "元宵",
            (5, 5) => "端午",
            (7, 7) => "七夕",
            (8, 15) => "中秋",
            (9, 9) => "重阳",
            (12, 29 | 30)
                if LunisolarDate::from_date(d + Duration::days(1))
                    .is_ok_and(|t| t.to_lunar_day().to_u8() == 1) =>
            {
                "除夕"
            }
            _ => "",
        },
    };
    if !name.is_empty() {
        return (name.into(), true);
    }
    (
        if day.to_u8() == 1 {
            format!("{m:#}")
        } else {
            day.to_string()
        },
        false,
    )
}
use std::time::Instant;
fn month_id(d: NaiveDate) -> i32 {
    d.year() * 12 + d.month0() as i32
}
fn date(ix: i32, day: u32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(ix / 12, (ix % 12 + 1) as u32, 1).unwrap();
    first.with_day(day).unwrap_or_else(|| {
        first
            .checked_add_months(chrono::Months::new(1))
            .unwrap()
            .pred_opt()
            .unwrap()
    })
}
use std::collections::BTreeMap;
const MEMOS: &str = "CalendarMemosV1";
pub fn detents(lines: f32, setting: u32) -> f32 {
    // Match Tao's fallback when Windows is set to scroll a whole page.
    lines
        / match setting {
            0 | u32::MAX => 3.,
            n => n as f32,
        }
}
// Cache only immutable day metadata. Selection, today, hover and memos stay live.
struct Day {
    date: NaiveDate,
    number: String,
    lunar: String,
    festival: bool,
}
struct Month {
    id: i32,
    days: Vec<Day>,
}
impl Month {
    fn new(id: i32) -> Self {
        let first = date(id, 1);
        let start = first - Duration::days(first.weekday().num_days_from_monday() as i64);
        let count = if (start + Duration::days(35)).month() == first.month() {
            42
        } else {
            35
        };
        let days = (0..count)
            .map(|i| {
                let date = start + Duration::days(i);
                let (lunar, festival) = label(date);
                Day {
                    date,
                    number: date.day().to_string(),
                    lunar,
                    festival,
                }
            })
            .collect();
        Self { id, days }
    }
}
#[derive(Default)]
struct Months(std::collections::VecDeque<Month>);
impl Months {
    // Adjacent grids may contain the same week. Keep it on the nearer
    // page and clip it from the other, including across 5/6-row months.
    fn offsets(&mut self, id: i32, t: f32, height: f32) -> (f32, f32, f32) {
        let upper = &self.get(id).days;
        let top_row = height * 7. / upper.len() as f32;
        let last = upper.last().unwrap().date;
        let lower = &self.get(id + 1).days;
        let shared = lower[0].date <= last;
        let top = if shared && t >= 0.5 {
            height - top_row
        } else {
            height
        };
        let bottom = if shared && t < 0.5 {
            height * 7. / lower.len() as f32
        } else {
            0.
        };
        let seam = top + (bottom - top) * t;
        (seam, seam - top, seam - bottom)
    }

    fn get(&mut self, id: i32) -> &Month {
        if let Some(i) = self.0.iter().position(|m| m.id == id) {
            return &self.0[i];
        }
        if self.0.len() >= 3 {
            self.0.pop_front();
        }
        self.0.push_back(Month::new(id));
        self.0.back().unwrap()
    }
}
// Position in fractional months. A new wheel event continues from the
// last displayed frame, including when direction changes during a slide.
struct Slide {
    from: f64,
    shown: f64,
    start: Instant,
}
#[derive(Clone, Debug, PartialEq)]
struct Memo {
    text: String,
    done: bool,
}
type Notes = BTreeMap<NaiveDate, Vec<Memo>>;
pub const MAX_ROWS: i64 = 10;
pub fn memo_rows(p: &crate::V) -> usize {
    p["MemoRows"].as_i64().unwrap_or(5).clamp(1, MAX_ROWS) as usize
}

fn decode_day(value: &crate::V) -> Option<Vec<Memo>> {
    if let Some(text) = value.as_str() {
        return Some(vec![Memo {
            text: text.into(),
            done: false,
        }]);
    }
    value
        .as_array()?
        .iter()
        .map(|v| {
            Some(Memo {
                text: v["text"].as_str()?.into(),
                done: v["done"].as_bool()?,
            })
        })
        .collect()
}
pub fn valid_day(v: &crate::V) -> bool {
    decode_day(v).is_some()
}
fn decode_notes(raw: &[u8]) -> Option<Notes> {
    let data: crate::V = serde_json::from_slice(raw).ok()?;
    data.as_object()?
        .iter()
        .map(|(date, v)| Some((date.parse().ok()?, decode_day(v)?)))
        .collect()
}
fn encode_notes(notes: &Notes) -> Vec<u8> {
    let map: BTreeMap<_, _> = notes
        .iter()
        .map(|(date, items)| {
            let v = if items.len() == 1 && !items[0].done {
                serde_json::json!(items[0].text)
            } else {
                crate::V::Array(
                    items
                        .iter()
                        .map(|n| serde_json::json!({"text":n.text,"done":n.done}))
                        .collect(),
                )
            };
            (date.to_string(), v)
        })
        .collect();
    serde_json::to_vec(&map).unwrap()
}
#[derive(Default)]
pub struct Calendar {
    history: history::History,
    pub picking: bool,
    pub event_name: Option<String>,
    pub event_error: bool,
    pub countdown: Option<(NaiveDate, String)>,
    months: Months,
    pub drawn_on: Option<NaiveDate>,
    displayed: Option<i32>,
    selected: Option<NaiveDate>,
    rest: RestDays,
    rest_failed: bool,
    editing: Option<(NaiveDate, usize)>,
    memo_index: usize,
    memos: Notes,
    unreadable: bool,
    failed: bool,
    year: Option<i32>,
    delta: f32,
    slide: Option<Slide>,
}
thread_local! {
    // The desktop can show notes before the calendar window has ever been opened.
    static RECENT: std::cell::RefCell<Option<(NaiveDate, crate::V)>> = const { std::cell::RefCell::new(None) };
}
pub fn recent(offset: &mut usize, p: &crate::V) -> (crate::V, usize) {
    let today = Local::now().date_naive();
    RECENT.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(day, _)| *day != today) {
            let mut cal = Calendar::default();
            cal.load_memos();
            *cache = Some((today, cal.all_rows(today)));
        }
        let rows = cache.as_ref().unwrap().1.as_array().unwrap();
        let limit = memo_rows(p);
        let cutoff = today.to_string();
        let mut rows: Vec<_> = rows
            .iter()
            .filter(|r| p["MemoDone"] != false || r["done"] != true)
            .filter(|r| p["MemoPast"] != false || crate::ui::s(&r["date"]) >= cutoff.as_str())
            .collect();
        if p["MemoOldest"] == true {
            rows.sort_by_key(|r| crate::ui::s(&r["date"]));
        }
        *offset = (*offset).min(rows.len().saturating_sub(limit));
        (
            crate::V::Array(
                rows.iter()
                    .skip(*offset)
                    .take(limit)
                    .copied()
                    .cloned()
                    .collect(),
            ),
            rows.len(),
        )
    })
}
impl Calendar {
    fn all_rows(&self, today: NaiveDate) -> crate::V {
        let mut rows = Vec::new();
        for (day, items) in self
            .memos
            .range(today..)
            .chain(self.memos.range(..today).rev())
        {
            let label = match (*day - today).num_days() {
                0 => "今天".into(),
                1 => "明天".into(),
                -1 => "昨天".into(),
                _ if day.year() != today.year() => day.format("%y/%-m/%-d").to_string(),
                _ => format!("{}/{}", day.month(), day.day()),
            };
            for (index, n) in items.iter().enumerate() {
                rows.push(serde_json::json!({"date":day.to_string(),"index":index,"label":label,"text":n.text,"done":n.done}));
            }
        }
        crate::V::Array(rows)
    }
    pub fn load_local(&mut self) {
        if let Ok(raw) = crate::config::key().and_then(|k| k.get_raw_value(REST_KEY)) {
            self.rest = RestDays::decode(&raw.bytes);
        }
        self.load_memos();
    }
    fn load_memos(&mut self) {
        match crate::config::key().and_then(|k| k.get_raw_value(MEMOS)) {
            Ok(raw) => {
                if let Some(mut notes) = decode_notes(&raw.bytes) {
                    notes.retain(|_, items| !items.is_empty());
                    self.memos = notes;
                } else {
                    self.unreadable = true
                }
            }
            Err(e) => self.unreadable = e.kind() != std::io::ErrorKind::NotFound,
        }
        self.failed = self.unreadable;
    }
    fn note(&self, d: NaiveDate) -> Option<&Memo> {
        self.memos.get(&d)?.get(self.memo_index)
    }
    pub fn chosen(&self) -> Option<(NaiveDate, String)> {
        if self.year.is_some() {
            return None;
        }
        let date = self.focused_day(Local::now().date_naive())?;
        Some((
            date,
            self.note(date).map(|n| n.text.clone()).unwrap_or_default(),
        ))
    }
    pub fn jump(&mut self, date: NaiveDate, picking: bool) {
        self.history.open = false;
        self.event_name = None;
        self.picking = picking;
        let today = Local::now().date_naive();
        self.select(date, today);
        self.slide = None;
    }
    pub fn begin_memo(&mut self, add: bool) -> String {
        let Some(d) = self.focused_day(Local::now().date_naive()) else {
            return String::new();
        };
        let index = if add {
            self.memos.get(&d).map_or(0, Vec::len)
        } else {
            self.memo_index
        };
        self.editing = Some((d, index));
        if add {
            String::new()
        } else {
            self.note(d).map(|n| n.text.clone()).unwrap_or_default()
        }
    }
    fn change_note(&mut self, d: NaiveDate, index: usize, text: Option<&str>) -> bool {
        let mut items = self.memos.get(&d).cloned().unwrap_or_default();
        match text {
            Some("") if index < items.len() => {
                items.remove(index);
            }
            Some("") => return false,
            Some(t) if index == items.len() => items.push(Memo {
                text: t.into(),
                done: false,
            }),
            Some(t) if index < items.len() => items[index].text = t.into(),
            None if index < items.len() => items[index].done = !items[index].done,
            _ => return false,
        }
        if self.focused_day(Local::now().date_naive()) == Some(d) {
            self.memo_index = index.min(items.len().saturating_sub(1));
        }
        if items.is_empty() {
            self.memos.remove(&d);
        } else {
            self.memos.insert(d, items);
        }
        true
    }
    fn persist(&mut self, d: NaiveDate, index: usize, text: Option<&str>) {
        if self.unreadable {
            return;
        }
        let old = self.memos.get(&d).cloned();
        let previous = self.memo_index;
        if !self.change_note(d, index, text) {
            return;
        }
        self.failed = crate::config::binary(MEMOS, encode_notes(&self.memos)).is_err();
        if self.failed {
            self.memo_index = previous;
            if let Some(items) = old {
                self.memos.insert(d, items);
            } else {
                self.memos.remove(&d);
            }
        } else {
            RECENT.set(None);
        }
    }
    pub fn save_memo(&mut self, text: &str) {
        if let Some((d, i)) = self.editing.take() {
            self.persist(d, i, Some(text.trim()))
        }
    }
    pub fn toggle(&mut self, d: NaiveDate, index: usize) {
        self.persist(d, index, None)
    }
    pub fn open_note(&mut self, d: NaiveDate, index: usize) {
        self.jump(d, false);
        self.year = None;
        self.memo_index = index.min(self.memos.get(&d).map_or(0, Vec::len).saturating_sub(1));
    }
    fn month_has_memo(&self, ix: i32) -> bool {
        self.memos
            .range(date(ix, 1)..date(ix + 1, 1))
            .next()
            .is_some()
    }
    fn adjacent(&self, d: NaiveDate, next: bool) -> Option<NaiveDate> {
        if next {
            self.memos
                .range((std::ops::Bound::Excluded(d), std::ops::Bound::Unbounded))
                .next()
        } else {
            self.memos.range(..d).next_back()
        }
        .map(|(day, _)| *day)
    }
    fn visible_month(&self, today: NaiveDate) -> i32 {
        self.displayed.unwrap_or_else(|| month_id(today))
    }
    fn focused_day(&self, today: NaiveDate) -> Option<NaiveDate> {
        let d = self.selected.unwrap_or(today);
        (month_id(d) == self.visible_month(today)).then_some(d)
    }
    fn neighbor_memo(&self, today: NaiveDate, next: bool) -> Option<NaiveDate> {
        let current = self.visible_month(today);
        let anchor = self.focused_day(today).unwrap_or_else(|| {
            if next {
                date(current, 1) - Duration::days(1)
            } else {
                date(current + 1, 1)
            }
        });
        self.adjacent(anchor, next)
    }
    fn select(&mut self, d: NaiveDate, today: NaiveDate) {
        if (month_id(d) - month_id(today)).abs() > 600 {
            return;
        }
        self.browse(month_id(d), today);
        self.selected = (d != today).then_some(d);
    }
    fn browse(&mut self, ix: i32, today: NaiveDate) {
        self.memo_index = 0;
        let old = self.visible_month(today);
        self.rest_failed = false;
        self.slide = if self.year.is_none() && old != ix {
            let shown = self.slide.as_ref().map_or(old as f64, |s| s.shown);
            let end = ix as f64;
            // Skip intermediate pages for large jumps, keeping the last page animated.
            let from = if (shown - end).abs() > 2. {
                end + (shown - end).signum()
            } else {
                shown
            };
            (from != end).then(|| Slide {
                from,
                shown: from,
                start: Instant::now(),
            })
        } else {
            None
        };
        self.displayed = (ix != month_id(today)).then_some(ix);
        self.year = None;
    }
    fn step(&mut self, n: i32, today: NaiveDate) -> bool {
        if let Some(y) = self.year {
            let next = (y + n).clamp(today.year() - 50, today.year() + 50);
            self.year = Some(next);
            return next != y;
        }
        let current = self.visible_month(today);
        let ix = (current + n).clamp(month_id(today) - 600, month_id(today) + 600);
        if ix == current {
            return false;
        }
        self.browse(ix, today);
        true
    }
    pub fn wheel(&mut self, amount: f32) -> bool {
        if self.event_name.is_some() {
            return false;
        }
        if amount * self.delta < 0. {
            self.delta = 0.;
        }
        self.delta += amount;
        let steps = self.delta.trunc() as i32;
        self.delta = self.delta.fract();
        if self.history.open {
            self.history.scroll(-steps.clamp(-12, 12));
            return steps != 0;
        }
        steps != 0 && self.step(-steps.clamp(-12, 12), Local::now().date_naive())
    }
    pub fn in_history(&self) -> bool {
        self.history.open
    }
    pub fn action(&mut self, cmd: &str) {
        if cmd == "memo_history" {
            self.delta = 0.;
            self.slide = None;
            self.history = history::History::opened();
            return;
        }
        if self.history.open {
            if cmd.starts_with("day:") {
                self.history.open = false;
            } else {
                self.agenda_action(cmd);
                return;
            }
        }
        if cmd == "event_edit" {
            if let Some((d, memo)) = self.chosen() {
                self.event_name = Some(
                    self.countdown
                        .as_ref()
                        .filter(|(day, _)| *day == d)
                        .map(|(_, name)| name.clone())
                        .unwrap_or(memo),
                );
                self.event_error = false;
            }
            return;
        }
        self.event_name = None;
        self.event_error = false;
        let today = Local::now().date_naive();
        let current = self.visible_month(today);
        self.delta = 0.;
        match cmd {
            "back" | "forward" => {
                self.step(if cmd == "back" { -1 } else { 1 }, today);
            }
            "same_prev" | "same_next" => {
                if let Some(d) = self.focused_day(today)
                    && let Some(items) = self.memos.get(&d)
                {
                    let n = items.len();
                    self.memo_index =
                        (self.memo_index + if cmd == "same_next" { 1 } else { n - 1 }) % n;
                }
            }
            "memo_prev" | "memo_next" => {
                let next = cmd == "memo_next";
                if let Some(d) = self.neighbor_memo(today, next) {
                    self.select(d, today);
                }
            }
            "toggle_rest" if self.year.is_none() => {
                if let Some(d) = self.focused_day(today) {
                    self.slide = None;
                    self.rest.toggle(d);
                    self.rest_failed = crate::config::binary(REST_KEY, self.rest.encode()).is_err();
                    if self.rest_failed {
                        self.rest.toggle(d);
                    }
                }
            }
            "today" => self.select(today, today),
            "picker" => {
                self.slide = None;
                self.year = if self.year.is_some() {
                    None
                } else {
                    Some(current / 12)
                };
            }
            _ => {
                if let Some(s) = cmd.strip_prefix("day:")
                    && let Ok(d) = s.parse::<NaiveDate>()
                {
                    self.select(d, today);
                } else if let Some(s) = cmd.strip_prefix("month:")
                    && let Ok(ix) = s.parse::<i32>()
                    && (ix - month_id(today)).abs() <= 600
                {
                    self.browse(ix, today);
                }
            }
        }
    }
}
const MEMO_GOLD: u32 = 0xffffc35e;

fn memo_bar(c: &Canvas, [x, y, w, h]: Box4, selected: bool) {
    let width = (w * 0.68).min(45.);
    let left = x + (w - width) * 0.5;
    let top = y + h - 6.;
    if selected {
        c.fill([left - 1., top - 1., width + 2., 5.5], 3., INK);
    }
    c.fill([left, top, width, 3.5], 2., MEMO_GOLD);
}

fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn panel_size(aw: f32, ah: f32) -> (f32, f32) {
    (476f32.min(aw), 566f32.min(ah))
}

pub fn draw(
    c: &mut Canvas,
    state: &mut Calendar,
    motion: bool,
    speed: f32,
    options: &crate::V,
    pinned: bool,
) {
    let today = Local::now().date_naive();
    if state.drawn_on != Some(today) || state.slide.is_none() {
        c.clear_pages();
    }
    state.drawn_on = Some(today);
    let end = state.visible_month(today);
    let page = date(end, 1);
    let title = if let Some(year) = state.year {
        format!("{year} 年  ▴")
    } else {
        page.format("%Y 年 %-m 月  ▾").to_string()
    };
    let w = c.w;
    let h = c.h;
    crate::ui::panel_background(c, w, h, options);
    // Register the background first so all controls keep their own click targets.
    c.hit([0., 0., w, h], "drag");
    c.fill([w / 2. - 24., 4., 48., 3.], 1.5, 0x77afcbe0);
    if state.history.open {
        state.draw_agenda(c, pinned, today);
        return;
    }
    crate::ui::pin(c, w - 204., pinned);
    if !state.picking && state.event_name.is_none() {
        let width = if w >= 456. { 78. } else { 42. };
        crate::ui::button(
            c,
            [w - 212. - width, 12., width, 30.],
            "memo_history",
            if width > 60. {
                "备忘清单"
            } else {
                "清单"
            },
            false,
        );
    }
    let title_box = [12., 8., (w - 258.).min(158.), 38.];
    c.hit(title_box, "picker");
    if inside(title_box, c.mouse) {
        c.fill(title_box, 9., 0x18a8d9ff)
    }
    c.text(
        [20., 8., (w - 271.).min(158.), 38.],
        &title,
        20.,
        WHITE,
        true,
        -1,
    );
    for (i, (cmd, txt)) in [
        ("back", "‹"),
        ("today", "今天"),
        ("forward", "›"),
        ("close", "×"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = [w - 166. + i as f32 * 39., 12., 36., 30.];
        if inside(b, c.mouse) || i == 1 {
            c.fill(b, 9., 0x20a8d9ff)
        }
        c.text(
            b,
            txt,
            if i == 1 { 12. } else { 19. },
            if i == 1 { ACC } else { WHITE },
            false,
            0,
        );
        c.hit(b, cmd);
    }
    if let Some(year) = state.year {
        let width = (w - 32.) / 3.;
        let height = (h - 106.) / 4.;
        for m in 0..12 {
            let ix = year * 12 + m;
            let b = [
                20. + (m % 3) as f32 * width,
                63. + (m / 3) as f32 * height,
                width - 8.,
                height - 8.,
            ];
            let enabled = (ix - month_id(today)).abs() <= 600;
            let on = ix == end;
            if enabled {
                c.hit(b, format!("month:{ix}"));
            }
            c.fill(
                b,
                12.,
                if on {
                    ACC
                } else if enabled && inside(b, c.mouse) {
                    0x32a8d9ff
                } else {
                    0x0effffff
                },
            );
            if enabled && state.month_has_memo(ix) {
                memo_bar(c, b, on);
            }
            c.text(
                b,
                &format!("{} 月", m + 1),
                16.,
                if on {
                    INK
                } else if !enabled {
                    0x60ffffff
                } else if ix == month_id(today) {
                    ACC
                } else {
                    WHITE
                },
                true,
                0,
            );
        }
        c.text(
            [14., h - 41., w - 28., 30.],
            "滚轮切换年份  ·  点击月份跳转",
            12.,
            MUTED,
            false,
            0,
        );
        return;
    }
    let cw = (w - 26.) / 7.;
    for (i, day) in ["一", "二", "三", "四", "五", "六", "日"]
        .into_iter()
        .enumerate()
    {
        c.text(
            [13. + cw * i as f32, 51., cw, 24.],
            day,
            14.,
            if i >= 5 { ACC } else { MUTED },
            false,
            0,
        );
    }
    let height = (h - 195.).max(1.);
    if let Some(slide) = &mut state.slide {
        let t = slide.start.elapsed().as_secs_f32() * speed / 0.22;
        if motion && t < 1. {
            slide.shown = slide.from + (end as f64 - slide.from) * ease(t) as f64;
        } else {
            state.slide = None;
        }
    }
    if let Some(slide) = &state.slide {
        c.transitioning = true;
        let pos = slide.shown;
        let upper = pos.floor() as i32;
        let t = pos.fract() as f32;
        let (seam, top_y, bottom_y) = state.months.offsets(upper, t, height);
        for (id, dy, y, visible) in [
            (upper, top_y, 0., seam),
            (upper + 1, bottom_y, seam, height - seam),
        ] {
            if visible <= 0. {
                continue;
            }
            c.clip([10., 79. + y, w - 20., visible]);
            let day = date(id, 1);
            if c.slide_page(day, dy, |target| {
                grid(target, state, today, day, height, 0., false)
            })
            .is_err()
            {
                grid(c, state, today, day, height, dy, false);
            }
            c.pop();
        }
    } else {
        c.clear_pages();
        grid(c, state, today, page, height, 0., true);
    }
    if state.picking {
        c.fill([20., h - 110., w - 40., 1.], 0., LINE);
        c.text(
            [20., h - 104., w - 40., 26.],
            "选择倒数日的目标日期",
            14.,
            WHITE,
            true,
            -1,
        );
        if let Some((selected, note)) = state.chosen() {
            c.song_text(
                [20., h - 76., w - 40., 22.],
                if note.is_empty() {
                    "点击日期后确认，滚轮翻月"
                } else {
                    &note
                },
                12.,
                MUTED,
                false,
            );
            crate::ui::button(
                c,
                [20., h - 46., w - 40., 32.],
                "use_countdown",
                &format!("选用  {}", selected.format("%Y 年 %-m 月 %-d 日")),
                true,
            );
        } else {
            c.text(
                [20., h - 72., w - 40., 28.],
                "请选择本月的日期",
                12.,
                MUTED,
                false,
                -1,
            );
        }
        return;
    }
    if let Some(title) = &state.event_name
        && let Some(date) = state.focused_day(today)
    {
        let active = state
            .countdown
            .as_ref()
            .is_some_and(|(target, _)| *target == date);
        let replacing = state.countdown.is_some() && !active;
        c.fill([20., h - 110., w - 40., 1.], 0., LINE);
        let label = if state.event_error {
            "保存失败，请重试"
        } else if replacing {
            "替换当前倒数日"
        } else if active {
            "编辑倒数日"
        } else {
            "设置倒数日"
        };
        c.text(
            [20., h - 105., w - 132., 36.],
            &format!("{}   ·   {label}", date.format("%-m 月 %-d 日")),
            13.,
            WHITE,
            true,
            -1,
        );
        if active {
            crate::ui::button(
                c,
                [w - 87., h - 101., 67., 27.],
                "event_clear",
                "移除",
                false,
            );
        }
        let b = [20., h - 57., w - 180., 34.];
        c.input_surface(b);
        c.song_text(
            [29., h - 57., w - 198., 34.],
            if title.is_empty() && active {
                "留空保存即移除"
            } else if title.is_empty() {
                "倒数日名称"
            } else {
                title
            },
            12.,
            if title.is_empty() { MUTED } else { WHITE },
            false,
        );
        c.hit(b, "edit:event_name");
        crate::ui::button(
            c,
            [w - 153., h - 57., 62., 34.],
            "event_cancel",
            "取消",
            false,
        );
        crate::ui::button(c, [w - 84., h - 57., 64., 34.], "event_save", "保存", true);
        return;
    }
    memo_navigation_buttons(c, state, today);
    let Some(selected) = state.focused_day(today) else {
        let rest_count = (0..31)
            .map(|i| page + Duration::days(i))
            .take_while(|d| d.month() == page.month())
            .filter(|d| state.rest.is_rest(*d))
            .count();
        let notes = state
            .memos
            .range(page..date(end + 1, 1))
            .map(|(_, v)| v.len())
            .sum::<usize>();
        c.fill([20., h - 110., w - 40., 1.], 0., LINE);
        c.text(
            [20., h - 102., w - 40., 32.],
            &format!("本月标休 {rest_count} 天    ·    备忘 {notes} 条"),
            14.,
            WHITE,
            true,
            -1,
        );
        c.text(
            [20., h - 46., w - 119., 32.],
            "点选日期可设置休息或添加备忘",
            12.,
            MUTED,
            false,
            -1,
        );
        return;
    };
    let event = state
        .countdown
        .as_ref()
        .filter(|(d, _)| *d == selected)
        .map(|(_, title)| title.as_str());
    details(c, selected, today, h, &state.rest, state.rest_failed, event);
    let note = state.note(selected);
    let count = state.memos.get(&selected).map_or(0, Vec::len);
    let mut right = w - 99.;
    if count > 0 {
        right -= 32.;
        let add = [right, h - 46., 32., 32.];
        c.fill(
            add,
            8.,
            if inside(add, c.mouse) {
                0x35a8d9ff
            } else {
                0x18a8d9ff
            },
        );
        c.text(add, "＋", 17., ACC, true, 0);
        c.tip(add, "edit:new_memo", "添加同日备忘");
        right -= 5.;
    }
    if count > 1 {
        right -= 82.;
        for (dx, cmd, text) in [(0., "same_prev", "‹"), (59., "same_next", "›")] {
            let b = [right + dx, h - 46., 23., 32.];
            c.fill(
                b,
                7.,
                if inside(b, c.mouse) {
                    0x35a8d9ff
                } else {
                    0x18a8d9ff
                },
            );
            c.text(b, text, 17., ACC, true, 0);
            c.tip(b, cmd, "切换当日备忘");
        }
        c.text(
            [right + 22., h - 46., 38., 32.],
            &format!("{}/{}", state.memo_index + 1, count),
            11.,
            MUTED,
            false,
            0,
        );
        right -= 4.;
    }
    let b = [20., h - 46., right - 20., 32.];
    if note.is_some() {
        c.boxed(
            b,
            8.,
            0xa632291f,
            if inside(b, c.mouse) {
                MEMO_GOLD
            } else {
                0x95ffc35e
            },
        );
        c.fill([b[0] + 6., b[1] + 7., 3.5, b[3] - 14.], 2., MEMO_GOLD);
    } else {
        c.input_surface(b);
    }
    let inset = if note.is_some() { 16. } else { 10. };
    let label = if state.failed {
        if state.unreadable {
            "备忘数据读取失败".into()
        } else {
            "保存失败，点击重试".into()
        }
    } else if let Some(n) = note {
        format!("{}{}", if n.done { "✓ " } else { "" }, n.text)
    } else {
        "+  添加当日备忘".to_owned()
    };
    c.song_text(
        [b[0] + inset, b[1], b[2] - inset - 9., b[3]],
        &label,
        12.,
        if state.failed {
            0xffffb5a3
        } else if note.is_some() {
            WHITE
        } else {
            ACC
        },
        false,
    );
    c.hit(b, "edit:memo");
}
fn memo_navigation_buttons(c: &mut Canvas, state: &Calendar, today: NaiveDate) {
    let (w, h) = (c.w, c.h);
    for (i, cmd, glyph) in [(0., "memo_prev", "‹"), (1., "memo_next", "›")] {
        let b = [w - 90. + i * 37., h - 46., 32., 32.];
        let live = state.neighbor_memo(today, i == 1.).is_some();
        if live {
            c.hit(b, cmd);
            c.fill(
                b,
                9.,
                if inside(b, c.mouse) {
                    0x35a8d9ff
                } else {
                    0x18a8d9ff
                },
            );
        }
        c.text(b, glyph, 19., if live { ACC } else { 0x66ffffff }, false, 0);
    }
}
fn grid(
    c: &mut Canvas,
    state: &mut Calendar,
    today: NaiveDate,
    page: NaiveDate,
    height: f32,
    dy: f32,
    interactive: bool,
) {
    let month = state.months.get(month_id(page));
    let rh = height / (month.days.len() / 7) as f32;
    let cw = (c.w - 26.) / 7.;
    let scale = (cw / 53.).min(rh / 47.).clamp(1., 1.2);
    for (i, cell) in month.days.iter().enumerate() {
        let d = cell.date;
        let x = 13. + cw * (i % 7) as f32;
        let y = 79. + rh * (i / 7) as f32 + dy;
        if y + rh <= 79. || y >= 79. + height {
            continue;
        }
        let active = d == state.selected.unwrap_or(today) && d.month() == page.month();
        let b = [x + 2., y, cw - 4., rh - 2.];
        if interactive && (month_id(d) - month_id(today)).abs() <= 600 {
            c.hit(b, format!("day:{d}"));
            if !active && inside(b, c.mouse) {
                c.fill(b, 12., 0x22a8d9ff)
            }
        }
        if d == today && !active {
            c.boxed(b, 12., 0, ACC)
        }
        let other = d.month() != page.month();
        let rest = state.rest.is_rest(d);
        if active {
            c.fill([x + 2., y, cw - 4., rh - 2.], 12., ACC)
        }
        if state
            .countdown
            .as_ref()
            .is_some_and(|(target, _)| *target == d)
        {
            c.boxed(
                [x + 2., y, cw - 4., rh - 2.],
                12.,
                0,
                if active { INK } else { 0xffffac8c },
            );
            c.fill(
                [x + cw - 10., y + rh * 0.53, 5., 5.],
                2.5,
                if active { INK } else { 0xffffac8c },
            );
        }
        if state.memos.contains_key(&d) {
            memo_bar(c, b, active);
        }
        let muted = 0x7094a6bc;
        let fg = if active {
            INK
        } else if other {
            muted
        } else if i % 7 >= 5 {
            ACC
        } else {
            WHITE
        };
        if !rest {
            c.text(
                [x, y + 1., cw, rh * 0.5],
                &cell.number,
                15. * scale,
                fg,
                true,
                0,
            );
        } else {
            // Keep the holiday and its date together, leaving the lunar label and memo visible.
            let tint = 0xff84d7ff;
            let bar = [x + 4., y + 2., cw - 8., (rh * 0.44).min(22. * scale)];
            let bg = if active {
                INK
            } else if other {
                (tint & 0xffffff) | 0xc0000000
            } else {
                tint
            };
            let color = if active { tint } else { INK };
            c.fill(bar, bar[3] * 0.5, bg);
            c.text(
                [bar[0] + 2., bar[1], bar[2] * 0.55, bar[3]],
                &cell.number,
                14. * scale,
                color,
                true,
                0,
            );
            c.text(
                [bar[0] + bar[2] * 0.56, bar[1], bar[2] * 0.38, bar[3]],
                "休",
                11. * scale,
                color,
                true,
                0,
            );
        }
        c.text(
            [x, y + rh * 0.46, cw, rh * 0.37],
            &cell.lunar,
            10.5 * scale,
            if active {
                INK
            } else if other {
                muted
            } else if cell.festival {
                ACC
            } else {
                MUTED
            },
            false,
            0,
        );
    }
}
fn details(
    c: &mut Canvas,
    d: NaiveDate,
    today: NaiveDate,
    h: f32,
    rest: &RestDays,
    failed: bool,
    event: Option<&str>,
) {
    let w = c.w;
    let h = h - 44.;
    let days = (d - today).num_days();
    let when = match days {
        0 => "今天".into(),
        1 => "明天".into(),
        -1 => "昨天".into(),
        n if n < 0 => format!("{} 天前", -n),
        n => format!("{n} 天后"),
    };
    let weekday =
        ["一", "二", "三", "四", "五", "六", "日"][d.weekday().num_days_from_monday() as usize];
    let title = format!("{}月{}日  星期{}", d.month(), d.day(), weekday);
    let mut parts = vec![when];
    if let Some(title) = event {
        parts.push(format!("倒数日 · {title}"));
    }
    if let Ok(l) = LunisolarDate::from_date(d) {
        parts.push(format!("农历{:#}{}", l.to_lunar_month(), l.to_lunar_day()));
    }
    let (name, festival) = label(d);
    if festival {
        parts.push(name)
    }
    let on = rest.is_rest(d);
    if failed {
        parts.push("保存失败，请重试".into());
    } else if rest.0.contains_key(&d) {
        parts.push(
            if on {
                "自定休息"
            } else {
                "已取消休息"
            }
            .into(),
        );
    }
    c.fill([20., h - 66., w - 40., 1.], 0., LINE);
    c.text([20., h - 61., w - 220., 26.], &title, 13., WHITE, true, -1);
    let button = [w - 206., h - 57., 90., 28.];
    c.boxed(
        button,
        9.,
        if inside(button, c.mouse) {
            0x4884d7ff
        } else {
            0x1b84d7ff
        },
        0x8084d7ff,
    );
    c.text(
        button,
        if on { "取消休息" } else { "设为休息" },
        12.,
        ACC,
        true,
        0,
    );
    c.hit(button, "toggle_rest");
    c.song_text(
        [20., h - 30., w - 40., 20.],
        &parts.join("  ·  "),
        11.5,
        MUTED,
        false,
    );
    let b = [w - 106., h - 57., 86., 28.];
    c.boxed(
        b,
        9.,
        if inside(b, c.mouse) {
            0x4884d7ff
        } else {
            0x1b84d7ff
        },
        0x8084d7ff,
    );
    c.text(
        b,
        if event.is_some() {
            "编辑倒数日"
        } else {
            "设倒数日"
        },
        12.,
        ACC,
        true,
        0,
    );
    c.hit(b, "event_edit");
}
#[test]
fn memo_marker_across_years() {
    let mut cal = Calendar::default();
    let jan = 2027 * 12;
    let d = date(jan, 1);
    assert!(default_rest(d));
    cal.change_note(d, 0, Some("备忘"));
    assert!(!cal.month_has_memo(jan - 1));
    assert!(cal.month_has_memo(jan));
    cal.memos.remove(&d);
    assert!(!cal.month_has_memo(jan));
    cal.change_note(date(jan, 31), 0, Some("月底"));
    assert!(cal.month_has_memo(jan));
    assert!(!cal.month_has_memo(jan + 1));
}
#[test]
fn shared_week_only_appears_once() {
    let mut pages = Months::default();
    let december = 2026 * 12 + 11;
    assert_eq!(pages.offsets(december, 0., 280.), (280., 0., 224.));
    assert_eq!(pages.offsets(december, 0.5, 280.), (112., -112., 112.));
    assert_eq!(pages.offsets(december, 1., 280.), (0., -224., 0.));
    // January 2027 ends on Sunday, so there is no shared week.
    assert_eq!(pages.offsets(december + 1, 0.5, 280.), (140., -140., 140.));
}
#[test]
fn bounded_month_cache() {
    let mut months = Months::default();
    for id in 2024 * 12..2028 * 12 {
        let page = months.get(id);
        assert!(matches!(page.days.len(), 35 | 42));
        assert_eq!(page.days[0].date.weekday(), chrono::Weekday::Mon);
        assert!(page.days.iter().any(|d| d.date == date(id, 1)));
    }
    assert_eq!(months.0.len(), 3);
}
#[test]
fn reverse_mid_slide() {
    let now = Local::now().date_naive();
    let mut cal = Calendar::default();
    cal.step(1, now);
    let halfway = month_id(now) as f64 + 0.5;
    cal.slide.as_mut().unwrap().shown = halfway;
    cal.step(-1, now);
    assert_eq!(cal.slide.unwrap().from, halfway);
}
#[test]
fn scroll_units() {
    for setting in [1, 3, 5, 9, u32::MAX] {
        let lines = if setting == u32::MAX {
            3.
        } else {
            setting as f32
        };
        let mut state = Calendar::default();
        let today = Local::now().date_naive();
        assert!(state.wheel(detents(-lines, setting)));
        assert_eq!(state.visible_month(today), month_id(today) + 1);
        state.action("picker");
        assert!(state.wheel(detents(lines, setting)));
        assert_eq!(state.year, Some(state.visible_month(today) / 12 - 1));
    }
}
#[test]
fn all_dates_and_multiple_notes() {
    let mut cal = Calendar::default();
    let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    cal.memos = decode_notes(br#"{"2026-12-31":"old"}"#).unwrap();
    assert!(cal.change_note(d, 1, Some("second")));
    assert!(cal.change_note(d, 1, None));
    assert!(cal.change_note(d, 1, Some("edited")));
    assert!(cal.change_note(d + Duration::days(80), 0, Some("later")));
    assert!(cal.change_note(d - Duration::days(90), 0, Some("past")));
    assert_eq!(
        decode_notes(&encode_notes(&cal.memos)),
        Some(cal.memos.clone())
    );
    let rows = cal.all_rows(d);
    assert_eq!(rows.as_array().unwrap().len(), 4);
    assert_eq!(rows[0]["label"], "今天");
    assert_eq!(rows[1]["done"], true);
    assert_eq!(rows[2]["text"], "later");
    assert_eq!(rows[3]["text"], "past");
    cal.change_note(d, 0, Some(""));
    assert_eq!(cal.memos[&d][0].text, "edited");
    cal.change_note(d, 0, None);
    assert!(!cal.memos[&d][0].done);
    cal.change_note(d, 0, Some(""));
    assert!(!cal.memos.contains_key(&d));
}
#[test]
fn browse_notes_window_and_day() {
    let today = Local::now().date_naive();
    let mut cal = Calendar::default();
    for i in 0..8 {
        assert!(cal.change_note(today, i, Some(&i.to_string())));
    }
    cal.open_note(today, 0);
    cal.action("same_prev");
    assert_eq!(cal.begin_memo(false), "7");
    cal.action("same_next");
    assert_eq!(cal.begin_memo(false), "0");
    assert_eq!(cal.begin_memo(true), "");
    assert_eq!(cal.editing, Some((today, 8)));
    RECENT.set(Some((today, cal.all_rows(today))));
    let mut offset = 100;
    let (rows, n) = recent(&mut offset, &crate::config::defaults());
    assert_eq!((offset, n), (3, 8));
    assert_eq!(rows.as_array().unwrap().len(), 5);
    assert_eq!(rows[4]["text"], "7");
    offset = 100;
    let (rows, _) = recent(&mut offset, &serde_json::json!({"MemoRows":1}));
    assert_eq!(offset, 7);
    assert_eq!(rows[0]["text"], "7");
    let (rows, _) = recent(&mut offset, &serde_json::json!({"MemoRows":10}));
    assert_eq!(offset, 0);
    assert_eq!(rows.as_array().unwrap().len(), 8);
    let past = (today - Duration::days(1)).to_string();
    RECENT.set(Some((
        today,
        serde_json::json!([
            {"date":today.to_string(),"done":true,"index":0},
            {"date":today.to_string(),"done":false,"index":1},
            {"date":past,"done":false,"index":0}
        ]),
    )));
    let (rows, n) = recent(
        &mut offset,
        &serde_json::json!({"MemoDone":false,"MemoPast":false}),
    );
    assert_eq!(n, 1);
    assert_eq!(rows[0]["index"], 1);
    let (rows, _) = recent(&mut offset, &serde_json::json!({"MemoOldest":true}));
    assert_eq!(rows[0]["date"], past);
    RECENT.set(None);
}
#[test]
fn memo_navigation() {
    let mut state = Calendar::default();
    let d = Local::now().date_naive();
    state.change_note(d, 0, Some("今天"));
    state.change_note(d + Duration::days(3), 0, Some("提醒"));
    state.action("memo_next");
    assert_eq!(state.begin_memo(false), "提醒");
    state.action("memo_prev");
    assert_eq!(state.begin_memo(false), "今天");
    assert!(state.adjacent(d, false).is_none());
}
#[test]
fn navigation() {
    let mut s = Calendar::default();
    let today = Local::now().date_naive();
    assert!(!s.wheel(0.5));
    assert!(s.wheel(0.5));
    assert_eq!(s.visible_month(today), month_id(today) - 1);
    assert!(s.slide.is_some());
    assert!(!s.wheel(0.5));
    assert!(s.wheel(-1.));
    s.action("picker");
    assert!(s.wheel(-1.));
    assert_eq!(s.year, Some(today.year() + 1));
    s.action(&format!("month:{}", month_id(today) + 12));
    assert!(s.year.is_none());
    assert_eq!(s.visible_month(today), month_id(today) + 12);
    s.action("today");
    assert!(s.selected.is_none());
    s.step(600, today);
    assert!(!s.wheel(-1.));
    assert_eq!(date(2028 * 12 + 1, 31).day(), 29);
    assert_eq!(date(2027 * 12 + 1, 31).day(), 28);
    assert_eq!(ease(0.), 0.);
    assert_eq!(ease(1.), 1.);
}
#[test]
fn date_stays_in_its_month() {
    let mut cal = Calendar::default();
    let today = date(2026 * 12, 2);
    let picked = date(2026 * 12, 31);
    cal.select(picked, today);
    cal.step(1, today);
    assert_eq!(cal.focused_day(today), None);
    assert_eq!(cal.selected, Some(picked));
    cal.step(-1, today);
    assert_eq!(cal.focused_day(today), Some(picked));
    cal.browse(2027 * 12, today);
    assert_eq!(cal.focused_day(today), None);
}
#[test]
fn override_rest_days() {
    let holiday = date(2027 * 12, 1);
    let other = date(2027 * 12, 31);
    let mut days = RestDays::default();
    days.toggle(holiday);
    days.toggle(other);
    let mut saved = RestDays::decode(&days.encode());
    assert!(!saved.is_rest(holiday));
    assert!(saved.is_rest(other));
    saved.toggle(holiday);
    saved.toggle(other);
    assert!(saved.0.is_empty());
    assert!(saved.is_rest(holiday));
    assert!(!saved.is_rest(other));
}
#[test]
fn picker_preserves_memo_and_date() {
    let mut c = Calendar::default();
    let target = Local::now().date_naive() + Duration::days(65);
    c.change_note(target, 0, Some("旅行"));
    c.jump(target, true);
    assert_eq!(c.chosen(), Some((target, "旅行".into())));
    c.action("forward");
    assert!(c.chosen().is_none());
    c.jump(target, false);
    assert_eq!(c.begin_memo(false), "旅行");
    assert!(!c.picking);
}
#[test]
fn new_year() {
    let d = NaiveDate::from_ymd_opt(2027, 2, 6).unwrap();
    assert_eq!(label(d).0, "春节");
    assert_eq!(label(d - Duration::days(1)).0, "除夕");
    assert!(default_rest(d));
    assert!(!default_rest(d + Duration::days(8)));
    assert!(!default_rest(NaiveDate::from_ymd_opt(2028, 2, 6).unwrap()));
}

pub fn next_rest(today: NaiveDate) -> Option<(NaiveDate, String)> {
    let rest = crate::config::key()
        .and_then(|k| k.get_raw_value(REST_KEY))
        .map(|v| RestDays::decode(&v.bytes))
        .unwrap_or_default();
    (0..=730)
        .map(|n| today + Duration::days(n))
        .find(|d| rest.is_rest(*d))
        .map(|d| {
            let (t, holiday) = label(d);
            (d, if holiday { t } else { "标休日".into() })
        })
}
