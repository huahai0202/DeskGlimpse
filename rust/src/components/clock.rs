use crate::paint::*;
use chrono::{Datelike, Local};
pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        h, fg: col, data, ..
    }: super::View,
) {
    let dark = col == INK;
    let (x, y) = (0., (h - 60.) / 2.);
    let now = Local::now();
    let options = &data["o"];
    let short = options["Clock12"] == true;
    let seconds = options["ClockSeconds"] == true;
    let format = match (short, seconds) {
        (true, true) => "%I:%M:%S %p",
        (true, false) => "%I:%M %p",
        (false, true) => "%H:%M:%S",
        _ => "%H:%M",
    };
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
        &now.format(format).to_string(),
        if short && seconds {
            21.
        } else if short || seconds {
            29.
        } else {
            46.
        },
        col,
        true,
        0,
    );
    c.text(
        [x + 2., y + 42., 65., 20.],
        &now.format(if options["ClockNumeric"] == true {
            "%m / %d"
        } else {
            "%-m月%-d日"
        })
        .to_string(),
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
