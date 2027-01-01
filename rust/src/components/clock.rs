use crate::paint::*;
use chrono::{Datelike, Local};
pub(super) fn draw(c: &mut Canvas, super::View { h, fg: col, .. }: super::View) {
    let dark = col == INK;
    let (x, y) = (0., (h - 60.) / 2.);
    let now = Local::now();
    let date = [x, y + 39., 144., 26.];
    c.hit([0., 0., 144., h], "expand:Clock");
    c.hit(date, "calendar");
    let hot = c.hovered().is_some_and(|hit| hit.cmd == "calendar");
    if hot {
        c.fill(date, 6., if dark { 0x18132739 } else { 0x17ffffff });
    }
    c.icon(
        [x + 68., y + 45., 17., 14.],
        '\u{e787}',
        if dark { 0xff005a80 } else { ACC },
    );
    c.text(
        [x, y - 9., 144., 56.],
        &now.format("%H:%M").to_string(),
        46.,
        col,
        true,
        0,
    );
    c.text(
        [x + 2., y + 42., 65., 20.],
        &now.format("%-m月%-d日").to_string(),
        13.,
        col,
        true,
        -1,
    );
    c.text(
        [x + 86., y + 42., 56., 20.],
        &format!(
            "星期{}",
            ["一", "二", "三", "四", "五", "六", "日"]
                [now.weekday().num_days_from_monday() as usize]
        ),
        13.,
        col,
        true,
        1,
    )
}
