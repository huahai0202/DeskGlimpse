use super::*;

#[test]
fn keyboard_timer_edits() {
    let mut panel = Tools {
        timer_field: Some(0),
        ..Default::default()
    };
    for digit in [0, 1, 2, 3, 4, 5] {
        panel.input_digit(digit);
    }
    assert_eq!(panel.timer.duration, 5025);
    panel.timer_field = Some(1);
    panel.input_digit(5);
    panel.input_digit(9);
    assert_eq!(panel.timer.duration, 7185);
    panel.toggle_timer();
    panel.input_digit(3);
    assert_eq!(panel.timer.duration, 7185);
}

const MINT: u32 = 0xff78e3c0;

fn pill(c: &mut Canvas, b: Box4, cmd: &str, label: &str, tint: u32, primary: bool) {
    let hot = inside(b, c.mouse);
    let base = tint & 0xffffff;
    c.boxed(
        b,
        11.,
        if primary {
            if hot { WHITE } else { tint }
        } else {
            base | if hot { 0x37000000 } else { 0x16000000 }
        },
        if primary { 0 } else { base | 0x35000000 },
    );
    c.text(
        b,
        label,
        if primary { 16. } else { 13. },
        if primary { INK } else { WHITE },
        true,
        0,
    );
    c.hit(b, cmd);
}

fn bar(c: &Canvas, x: f32, y: f32, w: f32, f: f32, color: u32) {
    c.fill([x, y, w, 5.], 2.5, 0x28ffffff);
    if f > 0. {
        c.fill([x, y, w * f.min(1.), 5.], 2.5, color);
    }
}

impl Tools {
    pub(super) fn draw_clock_panel(&self, c: &mut Canvas, p: &V) {
        for (i, (key, title)) in [
            ("Clock12", "12 小时制"),
            ("ClockSeconds", "显示秒数"),
            ("ClockNumeric", "数字日期"),
        ]
        .iter()
        .enumerate()
        {
            let y = 55. + i as f32 * 38.;
            let b = [16., y, 342., 36.];
            if inside(b, c.mouse) {
                c.fill(b, 9., 0x12ffffff);
            }
            c.text([24., y, 220., 36.], title, 14., WHITE, false, -1);
            let on = p[key] == true;
            c.fill(
                [307., y + 8., 39., 20.],
                10.,
                if on { ACC } else { 0x42ffffff },
            );
            c.fill(
                [if on { 329. } else { 310. }, y + 11., 14., 14.],
                7.,
                if on { INK } else { WHITE },
            );
            c.hit(b, *key);
        }
        c.fill([20., 174., 334., 1.], 0., LINE);
        pill(
            c,
            [18., 188., 164., 42.],
            "launch:timer",
            "计时器",
            ACC,
            false,
        );
        pill(
            c,
            [192., 188., 164., 42.],
            "launch:focus",
            "番茄专注",
            ACC,
            false,
        );
        let b = [18., 235., 338., 33.];
        c.text(
            b,
            if self.clock_error {
                "未能保存，请重试"
            } else {
                "Windows 日期和时间设置"
            },
            12.,
            if self.clock_error { 0xffff9090 } else { ACC },
            false,
            0,
        );
        c.hit(b, "system_time");
    }

    pub fn focus_wheel(&mut self, amount: f32) -> &'static str {
        match grid::wheel(&mut self.wheel_delta, amount) {
            "page:prev" => "focus:more",
            "page:next" => "focus:less",
            _ => "",
        }
    }
    pub(super) fn draw_focus(c: &mut Canvas, v: &V) {
        if !v["text"].is_string() {
            c.text(
                [16., 130., 342., 45.],
                "正在准备专注计时…",
                15.,
                MUTED,
                false,
                0,
            );
            return;
        }
        let rest = v["rest"] == true;
        let tint = if rest { MINT } else { ACC };
        let round = v["round"].as_u64().unwrap_or(1);
        let progress = v["progress"].as_f64().unwrap_or(0.) as f32;
        let editable = v["editable"] == true;
        c.boxed([17., 56., 340., 146.], 17., 0x760b1625, LINE);
        c.fill([33., 74., 7., 7.], 3.5, tint);
        c.text(
            [47., 65., 160., 25.],
            &format!("{} · {}", s(&v["title"]), s(&v["status"])),
            13.,
            tint,
            true,
            -1,
        );
        c.text(
            [199., 65., 141., 25.],
            &format!("{} 轮  ·  {} 分钟", v["completed"], v["minutes"]),
            12.,
            MUTED,
            false,
            1,
        );
        if editable {
            pill(c, [32., 103., 43., 40.], "focus:less", "−1", tint, false);
            pill(c, [299., 103., 43., 40.], "focus:more", "+1", tint, false);
            c.hit([76., 93., 222., 60.], "focus:more");
        }
        c.text([76., 86., 222., 70.], s(&v["text"]), 49., WHITE, true, 0);
        let next = format!(
            "{}  ·  {}",
            s(&v["next"]),
            if v["auto"] == true {
                "自动开始"
            } else {
                "手动开始"
            }
        );
        c.text([27., 150., 320., 24.], &next, 12., MUTED, false, 0);
        for i in 0..4 {
            let x = 33. + 79. * i as f32;
            let f = if i + 1 < round || rest && i + 1 == round {
                1.
            } else if i + 1 == round {
                progress
            } else {
                0.
            };
            bar(c, x, 182., 71., f, tint);
            if i + 1 == round && !rest {
                c.fill([x + 65. * f, 180., 9., 9.], 4.5, tint);
            }
        }
        if v["quick"] == true {
            for (i, n) in [15, 25, 50].iter().enumerate() {
                let label = ["短时", "标准", "深度"][i];
                pill(
                    c,
                    [17. + 115. * i as f32, 215., 110., 36.],
                    &format!("focus:quick:{n}"),
                    &format!("{label}  {n} 分"),
                    tint,
                    false,
                );
            }
        } else {
            if v["canExtend"] == true {
                pill(
                    c,
                    [17., 215., 165., 36.],
                    "focus:extend",
                    "+5 分钟",
                    tint,
                    false,
                );
            }
            pill(
                c,
                [192., 215., 165., 36.],
                "focus:skip",
                if rest { "跳过休息" } else { "提前休息" },
                tint,
                false,
            );
        }
        pill(
            c,
            [17., 264., 235., 48.],
            "focus:focus",
            &format!("{}{}", s(&v["sub"]), if rest { "休息" } else { "专注" }),
            tint,
            true,
        );
        pill(
            c,
            [262., 264., 95., 48.],
            "focus:reset",
            "重置",
            MUTED,
            false,
        );
    }

    pub fn input_digit(&mut self, n: u64) {
        let Some(i) = self.timer_field else { return };
        let t = &mut self.timer;
        if t.watch || t.start.is_some() || !t.elapsed.is_zero() || n > 9 {
            return;
        }
        let unit = [3600, 60, 1][i];
        let limit = if i == 0 { 23 } else { 59 };
        let first = self.first_digit.take();
        let val = first.unwrap_or(0) * 10 + n;
        if val > limit {
            self.first_digit = first;
            return;
        }
        let old = t.duration / unit % (limit + 1);
        t.duration = (t.duration - old * unit + val * unit).max(1);
        if first.is_none() && n <= limit / 10 {
            self.first_digit = Some(n);
        } else {
            self.timer_field = Some((i + 1) % 3);
        }
    }

    pub(super) fn draw_timer(&self, c: &mut Canvas, _w: f32) {
        let t = &self.timer;
        let running = t.start.is_some();
        let sec = t.seconds(Instant::now());
        let idle = !t.watch && !running && t.elapsed.is_zero();
        c.fill([17., 55., 340., 36.], 10., 0x77091320);
        for (i, (cmd, label)) in [("count", "倒计时"), ("watch", "秒表")].iter().enumerate() {
            let b = [20. + i as f32 * 168., 58., 166., 30.];
            let selected = t.watch == (i == 1);
            if selected {
                c.fill(b, 8., 0x394caefb);
            }
            c.text(b, label, 14., if selected { ACC } else { MUTED }, true, 0);
            if !running {
                c.hit(b, *cmd);
            }
        }
        if idle {
            for (i, (cmd, label, unit)) in [
                ("hour", "时", 3600),
                ("minute", "分", 60),
                ("second", "秒", 1),
            ]
            .iter()
            .enumerate()
            {
                let x = 17. + i as f32 * 116.;
                let b = [x, 103., 108., 82.];
                let selected = self.timer_field == Some(i);
                c.boxed(
                    b,
                    13.,
                    if selected { 0x42226799 } else { 0x80091727 },
                    if selected { ACC } else { LINE },
                );
                c.text(
                    [x, 103., 108., 51.],
                    &format!("{:02}", sec / unit % 60),
                    36.,
                    WHITE,
                    true,
                    0,
                );
                c.hit([x, 103., 108., 49.], *cmd);
                c.text([x + 35., 152., 38., 28.], label, 12., MUTED, false, 0);
                for (j, sign) in [-1i64, 1].iter().enumerate() {
                    let b = [x + 5. + j as f32 * 65., 151., 33., 28.];
                    c.fill(
                        b,
                        7.,
                        if inside(b, c.mouse) {
                            0x38ffffff
                        } else {
                            0x13ffffff
                        },
                    );
                    c.text(b, if j == 0 { "−" } else { "+" }, 17., ACC, true, 0);
                    c.hit(b, format!("delta:{}", sign * (*unit as i64)));
                }
            }
            c.text(
                [17., 187., 340., 24.],
                if self.timer_field.is_some() {
                    "输入两位数字自动跳转 · 回车开始"
                } else {
                    "点数字输入或滚轮调整 · 下方一键启动"
                },
                12.,
                MUTED,
                false,
                0,
            );
            for (j, n) in [1, 3, 5, 10, 15, 30].iter().enumerate() {
                pill(
                    c,
                    [17. + j as f32 * 57.5, 215., 52.5, 36.],
                    &format!("quick:{n}"),
                    &format!("{n}分"),
                    ACC,
                    false,
                );
            }
        } else {
            c.boxed([17., 104., 340., 98.], 15., 0x80091727, LINE);
            c.text(
                [23., 110., 328., 55.],
                &Timer::format(sec),
                42.,
                WHITE,
                true,
                0,
            );
            let status = if t.watch {
                t.status().into()
            } else {
                format!("{}   ·   总计 {}", t.status(), Timer::format(t.duration))
            };
            c.text([25., 163., 324., 23.], &status, 13., ACC, false, 0);
            if !t.watch {
                bar(c, 32., 190., 310., 1. - sec as f32 / t.duration as f32, ACC);
                if !t.done() && t.duration <= 86339 {
                    pill(c, [17., 215., 340., 36.], "extend", "+1 分钟", ACC, false);
                }
                if t.done() {
                    c.text(
                        [17., 213., 340., 38.],
                        "计时结束 · 重置可修改时长",
                        13.,
                        MINT,
                        true,
                        0,
                    );
                }
            } else {
                if running {
                    pill(c, [274., 215., 83., 36.], "lap", "记圈", ACC, false);
                }
                let i = t.lap_index;
                if let Some(&end) = t.laps.get(i) {
                    let lap = if i == 0 { end } else { end - t.laps[i - 1] };
                    if i > 0 {
                        button(c, [17., 215., 30., 36.], "older", "‹", false);
                    }
                    if i + 1 < t.laps.len() {
                        button(c, [235., 215., 30., 36.], "newer", "›", false);
                    }
                    c.text(
                        [48., 215., 186., 36.],
                        &format!(
                            "第 {} 圈  {}.{:02}",
                            i + 1,
                            Timer::format(lap.as_secs()),
                            lap.subsec_millis() / 10
                        ),
                        13.,
                        WHITE,
                        true,
                        0,
                    );
                } else {
                    c.text(
                        [17., 215., 245., 36.],
                        "开始后可记录每圈用时",
                        12.,
                        MUTED,
                        false,
                        0,
                    );
                }
            }
        }
        let label = if running {
            "暂停"
        } else if t.done() {
            "重新开始"
        } else if !t.elapsed.is_zero() {
            "继续"
        } else if t.watch {
            "开始秒表"
        } else {
            "开始倒计时"
        };
        pill(c, [17., 264., 235., 48.], "toggle", label, ACC, true);
        pill(c, [262., 264., 95., 48.], "reset", "重置", MUTED, false);
    }
}
