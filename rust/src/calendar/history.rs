//! A read-through view of calendar notes, including past plans.
use super::{Calendar, Datelike, Memo, NaiveDate, Notes};
use crate::{paint::*, ui::button};

type Key = (NaiveDate, usize);
const FILTERS: [&str; 4] = ["全部", "待办", "已完成", "过往"];
const GREEN: u32 = 0xff82d9b5;

#[derive(Default)]
pub(super) struct History {
    pub open: bool,
    filter: usize,
    first: usize,
    detail: Option<Key>,
}

impl History {
    pub fn opened() -> Self {
        Self {
            open: true,
            ..Default::default()
        }
    }
    pub fn scroll(&mut self, delta: i32) {
        if self.detail.is_none() {
            self.first = self.first.saturating_add_signed(delta as isize);
        }
    }
}

// Preserve each day's original index through filtering so checkboxes and
// the calendar editor always target the same note, even for duplicate texts.
fn collect(notes: &Notes, today: NaiveDate, filter: usize) -> (Vec<Key>, [usize; 4]) {
    let mut keys = Vec::new();
    let mut counts = [0; 4];
    for (&day, items) in notes.range(today..).chain(notes.range(..today).rev()) {
        for (i, n) in items.iter().enumerate() {
            let include = [true, !n.done, n.done, day < today];
            for (count, yes) in counts.iter_mut().zip(include) {
                *count += usize::from(yes);
            }
            if include[filter] {
                keys.push((day, i));
            }
        }
    }
    (keys, counts)
}

fn weekday(day: NaiveDate) -> &'static str {
    ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
        [day.weekday().num_days_from_monday() as usize]
}

fn checkbox(c: &mut Canvas, x: f32, y: f32, done: bool, cmd: String) {
    let hit = [x - 10., y - 10., 38., 38.];
    let tint = if done {
        GREEN
    } else if inside(hit, c.mouse) {
        ACC
    } else {
        0x99b6cde1
    };
    c.boxed(
        [x, y, 18., 18.],
        6.,
        if done { GREEN } else { 0x13000000 },
        tint,
    );
    if done {
        c.icon([x + 1., y + 1., 16., 16.], '\u{e73e}', INK);
    }
    c.tip(
        hit,
        cmd,
        if done {
            "标记为待办"
        } else {
            "标记为已完成"
        },
    );
}

impl Calendar {
    pub(super) fn agenda_action(&mut self, cmd: &str) {
        match cmd {
            "history_back" => {
                if self.history.detail.take().is_none() {
                    self.history.open = false;
                }
            }
            "back" => self.history.scroll(-1),
            "forward" => self.history.scroll(1),
            "agenda_edit" => {
                if let Some((day, i)) = self.history.detail {
                    self.open_note(day, i);
                }
            }
            _ => {
                let Some((action, value)) = cmd.split_once(':') else {
                    return;
                };
                if action == "agenda_filter" {
                    if let Ok(index) = value.parse::<usize>()
                        && index < FILTERS.len()
                    {
                        self.history.filter = index;
                        self.history.first = 0;
                        self.history.detail = None;
                    }
                    return;
                }
                if action == "agenda_page" {
                    if let Ok(index) = value.parse::<usize>() {
                        self.history.first = index;
                    }
                    return;
                }
                let Some((day, index)) = value.split_once(':') else {
                    return;
                };
                let (Ok(day), Ok(index)) = (day.parse::<NaiveDate>(), index.parse::<usize>())
                else {
                    return;
                };
                if !self
                    .memos
                    .get(&day)
                    .is_some_and(|items| index < items.len())
                {
                    return;
                }
                match action {
                    "agenda_note" => self.history.detail = Some((day, index)),
                    "agenda_check" => self.toggle(day, index),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn draw_agenda(&mut self, c: &mut Canvas, pinned: bool, today: NaiveDate) {
        let (w, h) = (c.w, c.h);
        crate::ui::pin(c, w - 89., pinned);
        button(c, [w - 50., 12., 32., 30.], "close", "×", false);
        let detail = self.history.detail;
        button(
            c,
            [16., 12., 74., 30.],
            "history_back",
            if detail.is_some() {
                "‹ 清单"
            } else {
                "‹ 月历"
            },
            false,
        );
        c.text(
            [105., 8., w - 202., 38.],
            if detail.is_some() {
                "备忘详情"
            } else {
                "备忘与计划"
            },
            17.,
            WHITE,
            true,
            -1,
        );
        if let Some((day, i)) = detail
            && let Some(items) = self.memos.get(&day)
            && i < items.len()
        {
            draw_detail(c, day, i, items, self.failed);
            return;
        }
        self.history.detail = None;
        let (keys, counts) = collect(&self.memos, today, self.history.filter);
        let n = keys.len();
        let pitch = (w - 38.) / 4.;
        c.boxed([16., 57., w - 32., 40.], 12., 0x61081726, LINE);
        for (i, label) in FILTERS.iter().enumerate() {
            let b = [19. + pitch * i as f32, 60., pitch, 34.];
            let active = self.history.filter == i;
            if active || inside(b, c.mouse) {
                c.fill(b, 9., if active { 0x474f9fe4 } else { 0x18ffffff });
            }
            c.text(
                b,
                &format!("{label}  {}", counts[i]),
                12.5,
                if active { ACC } else { MUTED },
                active,
                0,
            );
            c.hit(b, format!("agenda_filter:{i}"));
        }
        if n == 0 || self.unreadable {
            let title = if self.unreadable {
                "备忘读取失败"
            } else if counts[0] == 0 {
                "还没有备忘"
            } else {
                [
                    "暂无备忘",
                    "待办已全部完成",
                    "暂无已完成事项",
                    "暂无过往计划",
                ][self.history.filter]
            };
            c.icon([w / 2. - 16., h * 0.41 - 30., 32., 28.], '\u{e73a}', ACC);
            c.text([12., h * 0.41, w - 24., 36.], title, 16., WHITE, true, 0);
            button(
                c,
                [w / 2. - 60., h * 0.41 + 48., 120., 34.],
                "history_back",
                "返回月历",
                false,
            );
            return;
        }
        let count = (((h - 165.) / 61.).floor() as usize).max(1);
        let first = self.history.first.min(n.saturating_sub(count));
        self.history.first = first;
        let last = (first + count).min(n);
        let step = ((h - 165.) / count as f32).clamp(50., 72.);
        let top = 111.;
        let left = 112.;
        let mut i = first;
        while i < last {
            let day = keys[i].0;
            let mut end = i + 1;
            while end < last && keys[end].0 == day {
                end += 1;
            }
            let y = top + (i - first) as f32 * step;
            let delta = (day - today).num_days();
            let tint = if delta == 0 {
                ACC
            } else if delta < 0 {
                MUTED
            } else {
                WHITE
            };
            let label = match delta {
                0 => "今天".into(),
                1 => "明天".into(),
                -1 => "昨天".into(),
                _ => day.format("%-m月%-d日").to_string(),
            };
            let sub = if delta.abs() <= 1 {
                format!("{}  {}", day.format("%-m/%-d"), weekday(day))
            } else if day.year() != today.year() {
                format!("{}  {}", day.year(), weekday(day))
            } else {
                weekday(day).into()
            };
            c.text(
                [12., y + 5., 78., 23.],
                &label,
                if delta.abs() <= 1 { 15. } else { 13. },
                tint,
                true,
                0,
            );
            c.text([12., y + 29., 78., 18.], &sub, 11., MUTED, false, 0);
            let cy = y + (step - 8.) / 2.;
            if end < last {
                c.fill([96., cy, 1.5, (end - i) as f32 * step], 0.7, 0x42bedcff);
            }
            if delta == 0 {
                c.fill([89.75, cy - 7., 14., 14.], 7., 0x444faef4);
            }
            c.fill(
                [93.25, cy - 3.5, 7., 7.],
                3.5,
                if delta == 0 { ACC } else { 0xff819ab1 },
            );
            let group = [left, y, w - left - 17., (end - i) as f32 * step - 8.];
            c.boxed(
                group,
                13.,
                if delta == 0 { 0x254f9fe4 } else { 0x10000000 },
                if delta == 0 { 0x695faeea } else { LINE },
            );
            for (j, &(_, index)) in keys[i..end].iter().enumerate() {
                let item = &self.memos[&day][index];
                let a = y + j as f32 * step;
                let mid = a + (step - 8.) / 2.;
                let body = [left + 40., a, w - left - 60., step - 8.];
                if j > 0 {
                    c.fill([left + 42., a - 4., w - left - 76., 1.], 0., LINE);
                }
                if inside(body, c.mouse) {
                    c.fill(body, 9., 0x17ffffff);
                }
                c.song_text(
                    [left + 43., mid - 14., w - left - 88., 28.],
                    &item.text,
                    14.,
                    if item.done { MUTED } else { WHITE },
                    !item.done,
                );
                c.text([w - 43., mid - 14., 20., 28.], "›", 18., MUTED, false, 0);
                c.hit(body, format!("agenda_note:{day}:{index}"));
                checkbox(
                    c,
                    left + 13.,
                    mid - 9.,
                    item.done,
                    format!("agenda_check:{day}:{index}"),
                );
            }
            i = end;
        }
        c.fill([17., h - 51., w - 34., 1.], 0., LINE);
        let info = if self.failed {
            "保存失败，请重试".to_string()
        } else {
            format!("已完成 {} / {}", counts[2], counts[0])
        };
        c.text(
            [20., h - 44., 100., 32.],
            &info,
            12.,
            if self.failed { 0xffffb9a9 } else { GREEN },
            true,
            -1,
        );
        let len = (w - 340.).clamp(44., 116.);
        if !self.failed && w >= 400. {
            c.fill([119., h - 30., len, 5.], 2.5, 0x25ffffff);
            c.fill(
                [119., h - 30., len * counts[2] as f32 / counts[0] as f32, 5.],
                2.5,
                GREEN,
            );
        }
        if count < n {
            c.text(
                [w - 228., h - 44., 110., 32.],
                &format!("{}–{last} / {n}", first + 1),
                12.,
                MUTED,
                false,
                1,
            );
            if first > 0 {
                button(
                    c,
                    [w - 104., h - 44., 38., 32.],
                    &format!("agenda_page:{}", first.saturating_sub(count)),
                    "‹",
                    false,
                );
            }
            if last < n {
                button(
                    c,
                    [w - 56., h - 44., 38., 32.],
                    &format!("agenda_page:{last}"),
                    "›",
                    false,
                );
            }
        } else {
            c.text(
                [w - 188., h - 44., 168., 32.],
                "点事项查看详情",
                12.,
                MUTED,
                false,
                1,
            );
        }
    }
}

fn draw_detail(c: &mut Canvas, day: NaiveDate, index: usize, items: &[Memo], failed: bool) {
    let note = &items[index];
    let (w, h) = (c.w, c.h);
    c.boxed([17., 62., w - 34., h - 139.], 15., 0x19000000, LINE);
    c.text(
        [35., 78., w - 70., 32.],
        &format!("{}   {}", day.format("%Y 年 %-m 月 %-d 日"), weekday(day)),
        16.,
        ACC,
        true,
        -1,
    );
    c.fill([35., 122., w - 70., 1.], 0., LINE);
    let used = c.wrap([35., 144., w - 70.], &note.text, 16., WHITE, true);
    let line = 170. + used;
    let space = ((h - 190. - line) / 42.).floor().max(0.) as usize;
    if items.len() > 1 && space > 0 {
        c.fill([35., line, w - 70., 1.], 0., LINE);
        c.text(
            [35., line + 10., w - 70., 28.],
            &format!("同日其他事项   {}", items.len() - 1),
            12.,
            MUTED,
            true,
            -1,
        );
        for (j, (other, memo)) in items
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .take(space)
            .enumerate()
        {
            let y = line + 44. + j as f32 * 42.;
            let b = [30., y, w - 60., 37.];
            c.fill(
                b,
                8.,
                if inside(b, c.mouse) {
                    0x24ffffff
                } else {
                    0x0dffffff
                },
            );
            c.fill(
                [43., y + 15., 7., 7.],
                3.5,
                if memo.done { GREEN } else { ACC },
            );
            c.song_text(
                [60., y, w - 158., 37.],
                &memo.text,
                13.,
                if memo.done { MUTED } else { WHITE },
                false,
            );
            c.text(
                [w - 98., y, 55., 37.],
                if memo.done { "已完成" } else { "待办" },
                11.,
                if memo.done { GREEN } else { MUTED },
                false,
                1,
            );
            c.hit(b, format!("agenda_note:{day}:{other}"));
        }
    }
    checkbox(
        c,
        36.,
        h - 119.,
        note.done,
        format!("agenda_check:{day}:{index}"),
    );
    c.text(
        [65., h - 126., w - 96., 32.],
        if failed {
            "保存失败，请重试"
        } else if note.done {
            "已完成"
        } else {
            "待办"
        },
        13.,
        if note.done { GREEN } else { MUTED },
        true,
        -1,
    );
    button(
        c,
        [17., h - 58., w - 34., 38.],
        "agenda_edit",
        "在月历中编辑",
        true,
    );
}

#[cfg(test)]
impl Calendar {
    pub fn test_history(&mut self) {
        let today = super::Local::now().date_naive();
        for (days, text, done) in [
            (0, "整理项目报告", true),
            (0, "提交答辩材料", false),
            (1, "确认出行时间，预订车票", false),
            (3, "准备小组会议", false),
            (3, "更新演示文稿", false),
            (-1, "备份项目文件", true),
        ] {
            let day = today + chrono::Duration::days(days);
            let index = self.memos.get(&day).map_or(0, Vec::len);
            self.change_note(day, index, Some(text));
            if done {
                self.change_note(day, index, None);
            }
        }
        self.action("memo_history");
    }
}

#[test]
fn agenda_uses_current_notes_and_original_indices() {
    let mut cal = Calendar::default();
    cal.test_history();
    let today = super::Local::now().date_naive();
    let (all, counts) = collect(&cal.memos, today, 0);
    assert_eq!(counts, [6, 4, 2, 1]);
    assert_eq!(all.len(), 6);
    assert_eq!(collect(&cal.memos, today, 1).0[0], (today, 1));
    cal.change_note(today, 1, Some("更新后的计划"));
    assert_eq!(collect(&cal.memos, today, 0).0.len(), 6);
    cal.action(&format!("agenda_note:{today}:1"));
    cal.action("agenda_edit");
    assert_eq!(cal.begin_memo(false), "更新后的计划");
    cal.change_note(today, 1, Some(""));
    assert_eq!(collect(&cal.memos, today, 0).1, [5, 3, 2, 1]);
}
