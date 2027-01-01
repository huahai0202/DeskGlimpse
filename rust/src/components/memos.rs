use crate::{
    V,
    paint::*,
    ui::{list, s},
};
const MEMO_ROW: f32 = 32.;
pub(super) fn height(data: &V) -> f32 {
    let n = list(&data["memos"]).len();
    if n == 0 && crate::grid::ids(&data["o"]).len() > 1 && data["organize"] != true {
        0.
    } else {
        MEMO_ROW * n.clamp(1, crate::calendar::ROWS) as f32
    }
}
pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        data,
        w,
        h,
        fg: col,
        ..
    }: super::View,
) {
    if list(&data["memos"]).is_empty() {
        c.text([0., 0., w, h], "暂无备忘", 13., col, false, 0);
        c.hit([0., 0., w, h], "calendar");
        return;
    }
    let mut y = 0.;
    let dark = col == INK;
    let accent = if dark { 0xff075989 } else { ACC };
    let right = w;
    for row in list(&data["memos"]).iter().take(crate::calendar::ROWS) {
        let b = [0., y, w, MEMO_ROW];
        let [ox, oy, z] = c.tr;
        let hover = inside([ox, oy + y * z, w * z, MEMO_ROW * z], c.mouse);
        c.fill(
            b,
            6.,
            if hover {
                if dark { 0x18002030 } else { 0x20ffffff }
            } else {
                crate::ui::HIT_ALPHA
            },
        );
        let text = s(&row["text"]);
        let label = s(&row["label"]);
        let date = s(&row["date"]);
        let index = row["index"].as_u64().unwrap_or(0);
        let done = row["done"] == true;
        c.hit(b, format!("memo_open:{date}:{index}"));
        let check = [0., y, 24., MEMO_ROW];
        c.boxed(
            [3., y + 8., 16., 16.],
            5.,
            if done { accent } else { 0x10ffffff },
            accent,
        );
        if done {
            c.icon(
                [4., y + 9., 14., 14.],
                '\u{e73e}',
                if dark { WHITE } else { INK },
            );
        }
        c.hit(check, format!("memo_check:{date}:{index}"));
        if label == "今天" {
            c.fill(
                [26., y + 6., 46., 20.],
                6.,
                if dark { 0x24005694 } else { 0x305bc6ff },
            );
        }
        let label_width = if label.len() > 6 { 56. } else { 46. };
        c.text(
            [26., y, label_width, MEMO_ROW],
            label,
            if label_width > 46. { 11. } else { 12. },
            accent,
            true,
            0,
        );
        let left = label_width + 31.;
        c.song_text(
            [left, y, (right - left - 2.).max(1.), MEMO_ROW],
            text,
            13.,
            if done {
                (col & 0xffffff) | 0x99000000
            } else {
                col
            },
            false,
        );
        y += MEMO_ROW;
    }
}
