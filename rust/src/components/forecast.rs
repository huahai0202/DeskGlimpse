use crate::{
    paint::*,
    ui::{list, n, s, sky},
};
pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        data,
        w,
        h,
        frame,
        fg: col,
        ..
    }: super::View,
) {
    c.hit([0., 0., w, h], "expand:Weather");
    let dark = col == INK;
    let o = &data["o"];
    let t = &data["weather"];
    let wide = w >= 240.;
    let range = o["Daily"] == true && list(&t["range"]).len() == 2;
    let (x, y) = (0., (h - 60.) / 2.);
    let top = if wide && !range { y + 10. } else { y };
    c.image(
        [x + 3., top - 2., 51., 48.],
        sky(&t["condition"]["code"]),
        Some(frame),
        1.,
    );
    let deg = if t["degrees"].is_null() {
        "—".to_owned()
    } else {
        t["degrees"].to_string()
    };
    c.rolling(
        3,
        if wide {
            [55., top - 1., w * 0.32, 44.]
        } else {
            [x + 56., y - 5., 85., 31.]
        },
        &format!("{deg}°C"),
        if wide { 29. } else { 24. },
        col,
        0,
    );
    let city = format!(
        "{} · {}",
        s(&o["City"]),
        t["condition"]["text"]
            .as_str()
            .unwrap_or(if t["configured"] != true {
                "待设置"
            } else if !s(&t["status"]).is_empty() {
                "重试中"
            } else {
                "获取中"
            })
    );
    if wide {
        let left = 60. + w * 0.32;
        c.text([left, top, w - left - 3., 42.], &city, 16., col, true, 1);
    } else {
        c.text([x + 53., y + 22., 91., 21.], &city, 12., col, true, 0);
    }
    if o["Daily"] == true
        && let [lo, hi] = list(&t["range"])
    {
        c.text(
            [x, y + 46., 34., 16.],
            &format!("{lo}°"),
            13.,
            if dark { INK } else { ACC },
            true,
            1,
        );
        c.text(
            [x + w - 35., y + 46., 35., 16.],
            &format!("{hi}°"),
            13.,
            if dark { INK } else { 0xffffcf88 },
            true,
            -1,
        );
        c.fill([x + 42., y + 51., w - 86., 6.], 3., 0x80071426);
        c.fill([x + 43., y + 52., w - 88., 4.], 2., 0xff89d6ff);
        let f = if n(hi) > n(lo) {
            ((n(&t["degrees"]) - n(lo)) / (n(hi) - n(lo))).clamp(0., 1.)
        } else {
            0.5
        };
        c.fill(
            [
                x + 43. + (w - 90.) * f,
                y + 52.,
                w - 88. - (w - 90.) * f,
                4.,
            ],
            2.,
            0xffffc272,
        );
        c.boxed(
            [x + 40. + (w - 90.) * f, y + 51., 6., 6.],
            3.,
            WHITE,
            0x7412263b,
        );
    }
}
