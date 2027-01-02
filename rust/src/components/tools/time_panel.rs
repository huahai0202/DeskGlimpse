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

fn time_action(tint: u32) -> impl Fn(&mut Canvas, Box4, &str, &str, bool) {
    move |c: &mut Canvas, b: Box4, key: &str, label: &str, selected: bool| {
        let hover = inside(b, c.mouse);
        if hover {
            c.fill(b, 7., 0x14ffffff);
        }
        c.text(
            b,
            label,
            13.,
            if selected || hover { tint } else { MUTED },
            selected,
            0,
        );
        c.hit(b, key);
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
        let action = time_action(tint);
        let idle = v["quick"] == true;
        if !idle {
            c.fill([20., 64., 6., 6.], 3., tint);
            c.text(
                [34., 54., 160., 26.],
                &format!("{} · {}", s(&v["title"]), s(&v["status"])),
                12.,
                tint,
                true,
                -1,
            );
        }
        let show_stats = !idle || v["completed"].as_u64().unwrap_or(0) > 0;
        if show_stats {
            c.text(
                if idle {
                    [19., 54., 336., 26.]
                } else {
                    [193., 54., 161., 26.]
                },
                &format!("{} 轮  ·  {} 分钟", v["completed"], v["minutes"]),
                12.,
                MUTED,
                false,
                if idle { 0 } else { 1 },
            );
        }
        let shift = if show_stats { 0. } else { 12. };
        if editable {
            action(c, [19., 96. - shift, 48., 39.], "focus:less", "−1", false);
            action(c, [307., 96. - shift, 48., 39.], "focus:more", "+1", false);
            c.hit([68., 82. - shift, 238., 65.], "focus:more");
        }
        c.text(
            [68., 78. - shift, 238., 73.],
            s(&v["text"]),
            52.,
            WHITE,
            true,
            0,
        );
        let next = format!(
            "{}  ·  {}",
            s(&v["next"]),
            if v["auto"] == true {
                "自动开始"
            } else {
                "手动开始"
            }
        );
        c.text(
            [17., 148. - shift * 0.5, 340., 22.],
            &next,
            12.,
            MUTED,
            false,
            0,
        );
        for i in 0..4 {
            let x = 19. + 86. * i as f32;
            let f = if i + 1 < round || rest && i + 1 == round {
                1.
            } else if i + 1 == round {
                progress.clamp(0., 1.)
            } else {
                0.
            };
            c.fill([x, 181., 78., 3.], 1.5, 0x2bffffff);
            if f > 0. || i + 1 == round {
                c.fill([x, 181., (78. * f).max(4.), 3.], 1.5, tint);
            }
        }
        if v["quick"] == true {
            for (i, n) in [15, 25, 50].iter().enumerate() {
                let x = 17. + 114. * i as f32;
                if i > 0 {
                    c.fill([x - 1., 206., 1., 12.], 0., LINE);
                }
                action(
                    c,
                    [x + 3., 194., 106., 36.],
                    &format!("focus:quick:{n}"),
                    &format!("{n} 分钟"),
                    s(&v["text"]) == format!("{n}:00"),
                );
            }
        } else {
            let extend = v["canExtend"] == true;
            if extend {
                action(c, [17., 194., 165., 36.], "focus:extend", "+5 分钟", false);
                c.fill([187., 206., 1., 12.], 0., LINE);
            }
            action(
                c,
                if extend {
                    [192., 194., 165., 36.]
                } else {
                    [17., 194., 340., 36.]
                },
                "focus:skip",
                if rest { "跳过休息" } else { "提前休息" },
                false,
            );
        }
        pill(
            c,
            [17., 241., 250., 43.],
            "focus:focus",
            &format!("{}{}", s(&v["sub"]), if rest { "休息" } else { "专注" }),
            tint,
            true,
        );
        action(c, [275., 241., 82., 43.], "focus:reset", "重置", false);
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
        let action = time_action(ACC);
        for (i, (cmd, label)) in [("count", "倒计时"), ("watch", "秒表")]
            .into_iter()
            .enumerate()
        {
            let x = 17. + i as f32 * 76.;
            let b = [x, 49., 70., 31.];
            let active = t.watch == (i == 1);
            if active {
                c.fill([x + 21., 79., 28., 2.5], 1.25, ACC);
            }
            if !running {
                action(c, b, cmd, label, active);
            } else {
                c.text(
                    b,
                    label,
                    13.,
                    if active { ACC } else { 0x87d0d9e4 },
                    active,
                    0,
                );
            }
        }
        let status = if !running && t.elapsed.is_zero() {
            "待开始"
        } else {
            t.status()
        };
        c.text(
            [177., 49., 178., 31.],
            status,
            12.,
            if running {
                ACC
            } else if t.done() {
                MINT
            } else {
                MUTED
            },
            false,
            1,
        );
        if idle {
            for (i, (cmd, label, unit)) in [
                ("hour", "时", 3600),
                ("minute", "分", 60),
                ("second", "秒", 1),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 28. + i as f32 * 111.;
                let digits = [x, 86., 96., 61.];
                let selected = self.timer_field == Some(i);
                if i > 0 {
                    for y in [107., 124.] {
                        c.fill([x - 10., y, 5., 5.], 2.5, MUTED);
                    }
                }
                c.text(
                    digits,
                    &format!("{:02}", sec / unit % 60),
                    45.,
                    if selected || inside(digits, c.mouse) {
                        ACC
                    } else {
                        WHITE
                    },
                    true,
                    0,
                );
                c.hit(digits, cmd);
                if selected {
                    c.fill([x + 20., 144., 56., 2.], 1., ACC);
                }
                c.text([x + 32., 148., 32., 28.], label, 12., MUTED, false, 0);
                c.hit([x + 32., 148., 32., 28.], cmd);
                for (j, sign) in [-1i64, 1].into_iter().enumerate() {
                    let b = [x + j as f32 * 64., 148., 32., 28.];
                    let hot = inside(b, c.mouse);
                    if hot {
                        c.fill(b, 7., 0x16ffffff);
                    }
                    c.text(
                        b,
                        if j == 0 { "−" } else { "+" },
                        17.,
                        if hot { WHITE } else { ACC },
                        false,
                        0,
                    );
                    c.hit(b, format!("delta:{}", sign * unit as i64));
                }
            }
            c.fill([19., 184., 336., 1.], 0., LINE);
            for (i, n) in [1, 3, 5, 10, 15, 30].into_iter().enumerate() {
                action(
                    c,
                    [17. + i as f32 * 57., 194., 55., 36.],
                    &format!("quick:{n}"),
                    &format!("{n}分"),
                    sec == n * 60,
                );
            }
        } else {
            c.text(
                [17., 87., 340., 65.],
                &Timer::format(sec),
                44.,
                WHITE,
                true,
                0,
            );
            if t.watch {
                let n = t.laps.len();
                let summary = if n == 0 {
                    "开始后可记录每圈用时".into()
                } else {
                    format!("已记录 {n} 圈")
                };
                c.text([17., 151., 340., 25.], &summary, 12., MUTED, false, 0);
                c.fill([19., 184., 336., 1.], 0., LINE);
                let i = t.lap_index;
                if let Some(&end) = t.laps.get(i) {
                    let lap = if i == 0 { end } else { end - t.laps[i - 1] };
                    if i > 0 {
                        action(c, [17., 194., 30., 36.], "older", "‹", false);
                    }
                    if i + 1 < n {
                        action(c, [235., 194., 30., 36.], "newer", "›", false);
                    }
                    c.text(
                        [47., 194., 188., 36.],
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
                } else if running {
                    c.text([19., 194., 236., 36.], "第 1 圈", 13., WHITE, true, -1);
                } else {
                    c.text(
                        [17., 194., 340., 36.],
                        "记圈精确到百分之一秒",
                        12.,
                        MUTED,
                        false,
                        0,
                    );
                }
                if running {
                    action(c, [274., 194., 83., 36.], "lap", "记圈", true);
                }
            } else {
                let progress = 1. - sec as f32 / t.duration as f32;
                c.text(
                    [17., 151., 340., 25.],
                    &format!(
                        "总计 {}    ·    {:.0}%",
                        Timer::format(t.duration),
                        progress * 100.
                    ),
                    12.,
                    MUTED,
                    false,
                    0,
                );
                bar(
                    c,
                    19.,
                    181.,
                    336.,
                    progress,
                    if t.done() { MINT } else { ACC },
                );
                if t.done() {
                    c.text(
                        [17., 194., 340., 36.],
                        "计时结束 · 重置可修改时长",
                        13.,
                        MINT,
                        true,
                        0,
                    );
                } else if t.duration <= 86339 {
                    action(c, [122., 194., 130., 36.], "extend", "+1 分钟", true);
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
        pill(c, [17., 241., 250., 43.], "toggle", label, ACC, true);
        action(c, [275., 241., 82., 43.], "reset", "重置", false);
    }
}
