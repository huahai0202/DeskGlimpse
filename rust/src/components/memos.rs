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
        MEMO_ROW * n.max(1) as f32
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
        c.text([0., 0., w, h], "暂无近期备忘", 13., col, false, 0);
        c.hit([0., 0., w, h], "calendar");
        return;
    }
    let mut y = 0.;
    let dark = data["dark"] == true;
    let accent = if dark { 0xff075989 } else { ACC };
    for row in list(&data["memos"]) {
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
        c.hit(b, format!("day:{date}"));
        if label == "今天" {
            c.fill(
                [1., y + 7., 46., 20.],
                6.,
                if dark { 0x24005694 } else { 0x305bc6ff },
            );
        }
        c.text([1., y, 46., MEMO_ROW], label, 12., accent, true, 0);
        c.song_text([54., y, w - 70., MEMO_ROW], text, 13., col, false);
        if hover {
            c.icon([w - 15., y + 10., 14., 12.], '\u{e76c}', accent);
        }
        y += MEMO_ROW;
    }
}
