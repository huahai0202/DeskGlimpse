use crate::paint::*;
use chinese_lunisolar_calendar::LunisolarDate;
use chrono::{Datelike, Duration, Local, NaiveDate};

// 国务院办公厅 2026、2027 年部分节假日安排。月份和日期按 MMDD 编码。
fn schedule(d: NaiveDate) -> &'static str {
    match (d.year(), d.month() * 100 + d.day()) {
        (2026, 104 | 214 | 228 | 509 | 920 | 1010) | (2027, 131 | 214 | 508 | 926 | 1009) => "班",
        (
            2026,
            101..=103 | 215..=223 | 404..=406 | 501..=505 | 619..=621 | 925..=927 | 1001..=1007,
        )
        | (2027, 101..=103 | 205..=213 | 403..=405 | 501..=505 | 609 | 915 | 1001..=1007) => "休",
        _ => "",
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
    mark: &'static str,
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
                    mark: schedule(date),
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
    previous: NaiveDate,
}
#[derive(Default)]
pub struct Calendar {
    months: Months,
    pub drawn_on: Option<NaiveDate>,
    selected: Option<NaiveDate>,
    editing: Option<NaiveDate>,
    memos: BTreeMap<NaiveDate, String>,
    failed: bool,
    year: Option<i32>,
    delta: f32,
    slide: Option<Slide>,
}
impl Calendar {
    pub fn load_memos(&mut self) {
        if let Ok(raw) = crate::config::key().and_then(|k| k.get_raw_value(MEMOS))
            && let Ok(items) = serde_json::from_slice::<BTreeMap<String, String>>(&raw.bytes)
        {
            self.memos = items
                .into_iter()
                .filter_map(|(date, text)| Some((date.parse().ok()?, text)))
                .collect();
        }
    }
    pub fn begin_memo(&mut self) -> String {
        let d = self.selected.unwrap_or_else(|| Local::now().date_naive());
        self.editing = Some(d);
        self.memos.get(&d).cloned().unwrap_or_default()
    }
    pub fn save_memo(&mut self, text: &str) {
        let Some(d) = self.editing.take() else { return };
        if text.is_empty() {
            self.memos.remove(&d);
        } else {
            self.memos.insert(d, text.into());
        }
        let map: BTreeMap<_, _> = self.memos.iter().map(|(d, n)| (d.to_string(), n)).collect();
        self.failed = crate::config::binary(MEMOS, serde_json::to_vec(&map).unwrap()).is_err();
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
    fn select(&mut self, d: NaiveDate, today: NaiveDate) {
        if (month_id(d) - month_id(today)).abs() > 600 {
            return;
        }
        let old = self.selected.unwrap_or(today);
        self.slide = if self.year.is_none() && month_id(old) != month_id(d) {
            let shown = self
                .slide
                .as_ref()
                .map_or(month_id(old) as f64, |s| s.shown);
            let end = month_id(d) as f64;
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
                previous: old,
            })
        } else {
            None
        };
        self.selected = (d != today).then_some(d);
        self.year = None;
    }
    fn step(&mut self, n: i32, today: NaiveDate) -> bool {
        if let Some(y) = self.year {
            let next = (y + n).clamp(today.year() - 50, today.year() + 50);
            self.year = Some(next);
            return next != y;
        }
        let current = self.selected.unwrap_or(today);
        let ix = (month_id(current) + n).clamp(month_id(today) - 600, month_id(today) + 600);
        if ix == month_id(current) {
            return false;
        }
        self.select(date(ix, current.day()), today);
        true
    }
    pub fn wheel(&mut self, amount: f32) -> bool {
        if amount * self.delta < 0. {
            self.delta = 0.;
        }
        self.delta += amount;
        let steps = self.delta.trunc() as i32;
        self.delta = self.delta.fract();
        steps != 0 && self.step(-steps.clamp(-12, 12), Local::now().date_naive())
    }
    pub fn action(&mut self, cmd: &str) {
        let today = Local::now().date_naive();
        let current = self.selected.unwrap_or(today);
        self.delta = 0.;
        match cmd {
            "back" | "forward" => {
                self.step(if cmd == "back" { -1 } else { 1 }, today);
            }
            "memo_prev" | "memo_next" => {
                if let Some(d) = self.adjacent(current, cmd == "memo_next") {
                    self.select(d, today);
                }
            }
            "today" => self.select(today, today),
            "picker" => {
                self.slide = None;
                self.year = if self.year.is_some() {
                    None
                } else {
                    Some(current.year())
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
                    self.select(date(ix, current.day()), today);
                }
            }
        }
    }
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn draw(
    c: &mut Canvas,
    state: &mut Calendar,
    motion: bool,
    speed: f32,
    alpha: u32,
    radius: f32,
) {
    let today = Local::now().date_naive();
    if state.drawn_on != Some(today) || state.slide.is_none() {
        c.clear_pages();
    }
    state.drawn_on = Some(today);
    let selected = state.selected.unwrap_or(today);
    let title = if let Some(year) = state.year {
        format!("{year} 年  ▴")
    } else {
        selected.format("%Y 年 %-m 月  ▾").to_string()
    };
    let w = c.w;
    let h = c.h;
    c.boxed(
        [1., 1., w - 2., h - 2.],
        radius,
        (alpha << 24) | 0x121e2d,
        0x42ffffff,
    );
    c.hit([0., 0., w, 53.], "drag");
    let title_box = [12., 8., (w - 188.).min(158.), 38.];
    c.hit(title_box, "picker");
    if inside(title_box, c.mouse) {
        c.fill(title_box, 9., 0x18a8d9ff)
    }
    c.text([20., 8., w - 190., 38.], &title, 18., WHITE, true, -1);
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
            let on = ix == month_id(selected);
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
            12.,
            if i >= 5 { ACC } else { MUTED },
            false,
            0,
        );
    }
    let height = (h - 195.).max(1.);
    let end = month_id(selected);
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
        let previous = slide.previous;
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
            let day = if id == end {
                selected
            } else if id == month_id(previous) {
                previous
            } else {
                date(id, selected.day())
            };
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
        grid(c, state, today, selected, height, 0., true);
    }
    details(c, selected, today, h);
    let b = [20., h - 46., w - 119., 32.];
    c.input_surface(b);
    let note = state.memos.get(&selected);
    let label = if state.failed {
        "保存失败，点击重试".into()
    } else if let Some(n) = note {
        if n.chars().count() > 19 {
            format!("{}…", n.chars().take(18).collect::<String>())
        } else {
            n.clone()
        }
    } else {
        "+  添加当日备忘".to_owned()
    };
    c.text(
        [b[0] + 10., b[1], b[2] - 20., b[3]],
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
        -1,
    );
    c.tip(b, "edit:memo", "回车保存 · 清空删除 · Esc 取消");
    for (i, cmd, glyph, hint) in [
        (0., "memo_prev", "‹", "上一个有备忘的日期"),
        (1., "memo_next", "›", "下一个有备忘的日期"),
    ] {
        let b = [w - 90. + i * 37., h - 46., 32., 32.];
        let live = state.adjacent(selected, i == 1.).is_some();
        if live {
            c.tip(b, cmd, hint);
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
    selected: NaiveDate,
    height: f32,
    dy: f32,
    interactive: bool,
) {
    let month = state.months.get(month_id(selected));
    let rh = height / (month.days.len() / 7) as f32;
    let cw = (c.w - 26.) / 7.;
    for (i, cell) in month.days.iter().enumerate() {
        let d = cell.date;
        let x = 13. + cw * (i % 7) as f32;
        let y = 79. + rh * (i / 7) as f32 + dy;
        if y + rh <= 79. || y >= 79. + height {
            continue;
        }
        let active = d == selected;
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
        let other = d.month() != selected.month();
        let mark = cell.mark;
        if active {
            c.fill([x + 2., y, cw - 4., rh - 2.], 12., ACC)
        }
        if state.memos.contains_key(&d) {
            c.fill(
                [x + 6., y + 6., 5., 5.],
                2.5,
                if active { INK } else { 0xffffcc83 },
            );
        }
        let muted = 0x7094a6bc;
        let fg = if active {
            INK
        } else if other {
            muted
        } else if mark == "休" || (i % 7 >= 5 && mark != "班") {
            ACC
        } else {
            WHITE
        };
        c.text([x, y + 1., cw, rh * 0.5], &cell.number, 15., fg, true, 0);
        c.text(
            [x, y + rh * 0.47, cw, rh * 0.44],
            &cell.lunar,
            10.5,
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
        if !other && !mark.is_empty() {
            c.text(
                [x + cw - 14., y + 1., 13., 14.],
                mark,
                9.,
                if active {
                    INK
                } else if mark == "班" {
                    0xffffba86
                } else {
                    ACC
                },
                true,
                0,
            )
        }
    }
}
fn details(c: &mut Canvas, d: NaiveDate, today: NaiveDate, h: f32) {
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
    let title = format!(
        "{}月{}日  星期{}   ·   第 {} 周",
        d.month(),
        d.day(),
        weekday,
        d.iso_week().week()
    );
    let mut parts = Vec::new();
    if let Ok(l) = LunisolarDate::from_date(d) {
        parts.push(format!("农历{:#}{}", l.to_lunar_month(), l.to_lunar_day()));
    }
    let (name, festival) = label(d);
    if festival {
        parts.push(name)
    }
    match schedule(d) {
        "休" => parts.push("假期".into()),
        "班" => parts.push("调休上班".into()),
        _ if !matches!(d.year(), 2026 | 2027) => parts.push("未收录调休".into()),
        _ => (),
    }
    c.fill([20., h - 66., w - 40., 1.], 0., LINE);
    c.text([20., h - 61., w - 120., 26.], &title, 13., WHITE, true, -1);
    c.text(
        [20., h - 36., w - 40., 24.],
        &parts.join("  ·  "),
        12.,
        MUTED,
        false,
        -1,
    );
    let b = [w - 106., h - 53., 86., 30.];
    c.fill(b, 10., 0x20a8d9ff);
    c.text(b, &when, 12., ACC, true, 0);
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
        assert_eq!(month_id(state.selected.unwrap()), month_id(today) + 1);
        state.action("picker");
        assert!(state.wheel(detents(lines, setting)));
        assert_eq!(state.year, Some(state.selected.unwrap().year() - 1));
    }
}
#[test]
fn memo_navigation() {
    let mut state = Calendar::default();
    let d = Local::now().date_naive();
    state.memos.insert(d, "今天".into());
    state.memos.insert(d + Duration::days(3), "提醒".into());
    state.action("memo_next");
    assert_eq!(state.begin_memo(), "提醒");
    state.action("memo_prev");
    assert_eq!(state.begin_memo(), "今天");
    assert!(state.adjacent(d, false).is_none());
}
#[test]
fn navigation() {
    let mut s = Calendar::default();
    let today = Local::now().date_naive();
    assert!(!s.wheel(0.5));
    assert!(s.wheel(0.5));
    assert_eq!(month_id(s.selected.unwrap()), month_id(today) - 1);
    assert!(s.slide.is_some());
    assert!(!s.wheel(0.5));
    assert!(s.wheel(-1.));
    s.action("picker");
    assert!(s.wheel(-1.));
    assert_eq!(s.year, Some(today.year() + 1));
    s.action(&format!("month:{}", month_id(today) + 12));
    assert!(s.year.is_none());
    assert_eq!(month_id(s.selected.unwrap()), month_id(today) + 12);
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
fn new_year() {
    let d = NaiveDate::from_ymd_opt(2027, 2, 6).unwrap();
    assert_eq!(label(d).0, "春节");
    assert_eq!(label(d - Duration::days(1)).0, "除夕");
    assert_eq!(schedule(d), "休");
    assert_eq!(schedule(d + Duration::days(8)), "班");
    assert_eq!(schedule(NaiveDate::from_ymd_opt(2028, 2, 6).unwrap()), "");
}
