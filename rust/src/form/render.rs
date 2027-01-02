use super::*;
impl Form {
    fn field(&mut self, c: &mut Canvas, b: Box4, key: &str, value: &str) {
        c.input_surface(b);
        c.text(
            [b[0] + 9., b[1], b[2] - 18., b[3]],
            value,
            13.,
            WHITE,
            false,
            -1,
        );
        c.hit(b, format!("edit:{key}"))
    }
    fn card(
        &mut self,
        c: &mut Canvas,
        [x, y, w]: [f32; 3],
        title: &str,
        icon: char,
        items: &[(&str, &str)],
        height: f32,
    ) {
        c.boxed([x, y, w, height], 14., 0x0dffffff, 0x20ffffff);
        c.icon([x + 14., 15. + y, 22., 16.], icon, ACC);
        c.text([x + 44., y + 2., w - 58., 42.], title, 14., ACC, true, -1);
        let end = x + w - 17.;
        for (i, &(key, label)) in items.iter().enumerate() {
            let pitch = if self.tab == 0 && items.len() == 3 {
                62.
            } else {
                47.
            };
            let yy = y + 46. + i as f32 * pitch;
            let off = match key {
                "PriorityPulse" => self.draft["Warnings"] != true,
                "Threshold" => self.draft["Alerts"] != true,
                "CoolingDegrees" => self.draft["Cooling"] != true,
                _ => false,
            } || self.tab == 2 && !crate::grid::has(&self.draft, "Weather");
            let is_bool = self.draft[key].is_boolean();
            c.text(
                [
                    x + 17.,
                    yy,
                    w - if is_bool {
                        95.
                    } else if matches!(key, "Font" | "Tone" | "Theme") {
                        212.
                    } else {
                        168.
                    },
                    34.,
                ],
                label,
                13.,
                if off { 0x80ffffff } else { WHITE },
                false,
                -1,
            );
            let mark = c.hits.len();
            match key {
                "Theme" => {
                    let index = self.draft["Theme"].as_u64().unwrap_or(0) as usize;
                    for (j, &(name, color, _)) in THEMES.iter().enumerate() {
                        let cx = end - 165. + 30. * j as f32;
                        let b = [cx - 14., yy + 2., 28., 30.];
                        if index == j || inside(b, c.mouse) {
                            c.swatch(
                                [cx - 13., yy + 4., 26., 26.],
                                13.,
                                0,
                                if index == j { WHITE } else { 0x70ffffff },
                            );
                        }
                        c.swatch([cx - 10., yy + 7., 20., 20.], 10., color, 0);
                        if index == j {
                            c.icon([cx - 7., yy + 11., 14., 12.], '\u{e73e}', INK);
                        }
                        c.tip(b, format!("theme:{j}"), name);
                    }
                }
                "Tone" => {
                    for (j, t) in ["自动", "浅色", "深色"].into_iter().enumerate() {
                        button(
                            c,
                            [end - 168. + j as f32 * 57., yy + 1., 54., 32.],
                            &format!("tone:{t}"),
                            t,
                            self.draft[key] == t,
                        )
                    }
                }
                "AudioName" => {
                    let name = s(&self.draft[key]).to_owned();
                    let field_w = (w - 132.).min(242.);
                    self.field(
                        c,
                        [end - field_w, yy, field_w, 34.],
                        key,
                        if name.is_empty() {
                            "默认名称"
                        } else {
                            &name
                        },
                    );
                }
                "Font" => {
                    let b = [end - 183., yy, 183., 34.];
                    self.anchor = b;
                    c.boxed(b, 8., 0x18ffffff, LINE);
                    c.text(
                        [b[0] + 10., yy, 146., 34.],
                        s(&self.draft[key]),
                        13.,
                        WHITE,
                        false,
                        -1,
                    );
                    c.icon([end - 23., yy + 11., 15., 11.], '\u{e70d}', MUTED);
                    c.hit(b, "fonts")
                }
                _ if is_bool => {
                    let on = self.draft[key] == true;
                    let amount = if self
                        .transition
                        .as_ref()
                        .is_some_and(|(_, id, _)| id.strip_prefix("toggle:") == Some(key))
                    {
                        self.progress()
                    } else {
                        1.
                    };
                    let b = [end - 38., yy + 6., 38., 22.];
                    c.boxed(b, 11., if on { ACC } else { 0x29000000 }, LINE);
                    c.fill(
                        [
                            b[0] + 3. + 16. * if on { amount } else { 1. - amount },
                            yy + 9.,
                            16.,
                            16.,
                        ],
                        8.,
                        if on { INK } else { MUTED },
                    );
                    c.hit([x + 10., yy, w - 20., 34.], format!("toggle:{key}"))
                }
                _ => {
                    let (_, _, u) = bounds(key);
                    let b = [end - 132., yy, 66., 34.];
                    c.input_surface(b);
                    c.text(b, &format!("{} {u}", self.draft[key]), 13., WHITE, true, 0);
                    c.hit(b, format!("edit:{key}"));
                    button(
                        c,
                        [end - 63., yy, 30., 34.],
                        &format!("dec:{key}"),
                        "−",
                        false,
                    );
                    button(
                        c,
                        [end - 30., yy, 30., 34.],
                        &format!("inc:{key}"),
                        "＋",
                        false,
                    )
                }
            }
            if off {
                c.hits.truncate(mark);
                c.fill([end - 140., yy, 144., 34.], 6., 0x77233040)
            }
        }
    }
    pub(super) fn selected(&self) -> &str {
        if crate::grid::has(&self.draft, &self.tile) {
            &self.tile
        } else {
            crate::grid::ids(&self.draft)
                .first()
                .map(s)
                .unwrap_or_default()
        }
    }
    pub fn draw(&mut self, c: &mut Canvas, d: &V, frame: usize) {
        let w = c.w;
        let h = c.h;
        let width = (w - 44.).min(960.);
        let x = (w - width) / 2.;
        c.boxed(
            [1., 1., w - 2., h - 2.],
            self.draft["Radius"].as_f64().unwrap_or(19.) as f32,
            (crate::config::alpha(&self.draft["Transparency"]) << 24) | 0x17202d,
            0x52ffffff,
        );
        header(c, "DeskGlimpse    /    设置", true, false);
        if self.progress() >= 1. {
            self.transition = None
        }
        // Detail pages belong to the component editor, including during transitions.
        let slot = |tab| match tab {
            0 => 0.,
            5 => 2.,
            3 => 3.,
            _ => 1.,
        };
        let mut pos = slot(self.tab);
        if let Some((_, key, old)) = &self.transition
            && key.starts_with("tab:")
        {
            pos = slot(*old) + (pos - slot(*old)) * self.progress();
        }
        let step = ((width - 119.) / 4.).clamp(65., 100.);
        c.boxed([x, 54., step * 4. + 6., 41.], 12., 0x37101b2b, 0x21ffffff);
        c.fill([x + 3. + step * pos, 57., step, 35.], 9., 0x434894cd);
        for (i, (tab, label, icon)) in [
            (0, "外观", '\u{e790}'),
            (4, "组件", '\u{e8a9}'),
            (5, "布局", '\u{e7f4}'),
            (3, "通用", '\u{e713}'),
        ]
        .into_iter()
        .enumerate()
        {
            let a = x + 3. + i as f32 * step;
            let selected = i as f32 == slot(self.tab);
            let b = [a, 57., step, 35.];
            let col = if selected { ACC } else { MUTED };
            if !selected && inside(b, c.mouse) {
                c.fill(b, 9., 0x14ffffff)
            }
            if step >= 77. {
                c.icon([a + step / 2. - 29., 67., 20., 15.], icon, col);
            }
            c.text(
                [
                    a + step / 2. - if step >= 77. { 3. } else { 14. },
                    57.,
                    36.,
                    35.,
                ],
                label,
                14.,
                col,
                selected,
                -1,
            );
            c.hit(b, format!("tab:{tab}"))
        }
        if self.tab == 2 {
            button(
                c,
                [x + width - 106., 58., 106., 33.],
                "tab:4",
                "‹ 返回组件",
                false,
            );
        } else if self.tab == 4 && crate::grid::can_restore_layout(&self.draft) {
            button(
                c,
                [x + width - 106., 58., 106., 33.],
                "restore_layout",
                "恢复布局",
                false,
            );
        }
        let restore = d["weather"]["hiddenAlerts"] == true;
        let actions_width = if restore { 265. } else { 100. };
        let inline_actions = self.tab == 3 && width >= step * 4. + 18. + actions_width;
        if inline_actions {
            general_actions(c, x + width - actions_width, 58., restore);
        }
        let top = 105.;
        let view = h - top - 68.;
        c.clip([0., top, w, view]);
        let mut y = top - self.pos;
        if self.tab == 4 {
            self.pinned = crate::grid::pin_inspector(width, view);
            if std::mem::take(&mut self.locate_tile) && self.pinned {
                self.pos = crate::grid::scroll_to(&self.draft, &self.tile, view);
                y = top - self.pos;
            }
            y = crate::grid::editor(
                c,
                &self.draft,
                &self.tile,
                [x, y, width],
                [top, view],
                (d, frame, self.section),
            );
        } else if self.tab == 0 {
            let (a, b) = crate::grid::draw(None, d, frame, true);
            let scale = self.draft["Scale"].as_f64().unwrap_or(100.) as f32 / 100.;
            let split = width >= 662.;
            let preview_w = width;
            let preview_h: f32 = if split { 137. } else { 168. };
            let zoom = scale.min((preview_w - 32.) / a).min((preview_h - 26.) / b);
            c.boxed(
                [x, y, preview_w, preview_h],
                15.,
                if d["dark"] == true {
                    0xc5e1eaf3
                } else {
                    0x49101b2b
                },
                LINE,
            );
            c.tr = [
                x + (preview_w - a * zoom) / 2.,
                y + preview_h / 2. - b * zoom / 2.,
                zoom,
            ];
            let mark = c.hits.len();
            widget(c, d, frame, true);
            c.tr = [0., 0., 1.];
            c.font = selected_font(&self.draft);
            c.shadow = 0;
            // Keep the clock shortcuts but suppress unrelated preview actions.
            let shortcuts: Vec<_> = c
                .hits
                .drain(mark..)
                .filter_map(|mut hit| {
                    if hit.cmd == "expand:Clock" {
                        hit.cmd = "tool:Clock".into();
                    }
                    matches!(hit.cmd.as_str(), "calendar" | "tool:Clock").then_some(hit)
                })
                .collect();
            c.hits.extend(shortcuts);
            c.text(
                [x + width - 78., y + 7., 62., 16.],
                &format!("{}%", self.draft["Scale"]),
                11.,
                if d["dark"] == true { INK } else { MUTED },
                false,
                1,
            );
            y += preview_h + 12.;
            y += crate::grid::global_background(c, &self.draft, x, y, width) + 12.;
            let cw = if split { (width - 14.) / 2. } else { width };
            let card_h = 245.;
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + card_h + 14.)
            };
            self.card(
                c,
                [x, y, cw],
                "显示",
                '\u{e7f4}',
                &[
                    ("Theme", "主题色"),
                    ("Tone", "文字颜色"),
                    ("Font", "字体"),
                    ("Scale", "整体缩放"),
                ],
                card_h,
            );
            self.card(
                c,
                [a, b, cw],
                "窗口",
                '\u{e8a9}',
                &[
                    ("Radius", "窗口圆角"),
                    ("Transparency", "设置透明度"),
                    ("CalendarTransparency", "月历透明度"),
                ],
                card_h,
            );
            y = b + card_h;
        } else if self.tab == 5 {
            let l = x + 17.;
            let r = w - l;
            let ww = r - l;
            c.boxed([x, y, width, 78.], 14., 0x224c9fdb, 0x618ecbff);
            c.icon([l, y + 15., 18., 18.], '\u{e80a}', ACC);
            c.text(
                [l + 26., y + 8., ww - 151., 30.],
                "桌面整理",
                15.,
                WHITE,
                true,
                -1,
            );
            c.text(
                [l, y + 38., ww - 130., 28.],
                "跨页拖动、排序或移除组件",
                12.,
                MUTED,
                false,
                -1,
            );
            button(
                c,
                [r - 116., y + 18., 116., 42.],
                "board:open",
                "展开整理",
                true,
            );
            button(
                c,
                [l + 98., y + 10., 54., 26.],
                "guide:layout",
                "教程",
                false,
            );
            y += 92.;
            self.card(c, [x, y, width], "显示器与位置", '\u{e7f4}', &[], 173.);
            button(c, [r - 88., y + 10., 88., 27.], "home", "恢复默认", false);
            let monitor = desktop::screen(&self.screens, &self.draft);
            let number = self
                .screens
                .iter()
                .position(|m| m.id == monitor.id)
                .unwrap_or(0)
                + 1;
            let label = format!(
                "{} {}   ·   {} × {}",
                if monitor.primary {
                    "主显示器"
                } else {
                    "显示器"
                },
                number,
                monitor.bounds.right - monitor.bounds.left,
                monitor.bounds.bottom - monitor.bounds.top
            );
            let has = self.screens.len() > 1;
            c.text([l, y + 49., ww - 90., 34.], &label, 14., WHITE, true, -1);
            if has {
                button(c, [r - 77., y + 49., 34., 32.], "monitor:prev", "‹", false);
                button(c, [r - 36., y + 49., 34., 32.], "monitor:next", "›", false);
            } else {
                c.text([r - 90., y + 49., 90., 34.], "单屏", 12., MUTED, false, 1)
            }
            let bw = (ww - 24.) / 4.;
            for (idx, anchor) in ["左上", "右上", "左下", "右下"].into_iter().enumerate() {
                button(
                    c,
                    [l + idx as f32 * (bw + 8.), y + 94., bw, 34.],
                    &format!("anchor:{anchor}"),
                    anchor,
                    self.draft["Anchor"] == anchor,
                )
            }
            let note = if self.draft["Screen"] != "" && self.draft["Screen"] != monitor.id.as_str()
            {
                "目标屏幕已断开，暂时使用主显示器".into()
            } else if self.draft["LockPosition"] == true {
                "位置已锁定，关闭锁定即可拖动".into()
            } else if self.draft["Anchor"] == "自由" {
                format!(
                    "自由位置   X {}   Y {}    ·    可拖动组件微调",
                    self.draft["OffsetX"], self.draft["OffsetY"]
                )
            } else {
                "拖动桌面组件可自由定位，也可拖到另一台显示器".into()
            };
            c.text([l, y + 132., ww, 31.], &note, 12., MUTED, false, -1);
            y += 187.;
            let split = width >= 662.;
            let cw = if split { (width - 14.) / 2. } else { width };
            self.card(
                c,
                [x, y, cw],
                "位置行为",
                '\u{e718}',
                &[("LockPosition", "锁定桌面位置"), ("Snap", "靠近边缘时吸附")],
                154.,
            );
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + 168.)
            };
            self.card(
                c,
                [a, b, cw],
                "组件间距",
                '\u{e8a9}',
                &[("Gap", "左右间距"), ("RowGap", "上下间距")],
                154.,
            );
            y = b + 154.;
        } else if self.tab == 3 {
            let l = x + 17.;
            let ww = width - 34.;
            if !inline_actions {
                general_actions(c, x, y, restore);
                y += 44.;
            }
            let split = width >= 662.;
            let cw = if split { (width - 14.) / 2. } else { width };
            self.card(
                c,
                [x, y, cw],
                "启动与节能",
                '\u{e7e8}',
                &[("Startup", "登录后自动启动"), ("Eco", "节能模式 · 5 FPS")],
                154.,
            );
            let (a, b) = if split {
                (x + cw + 14., y)
            } else {
                (x, y + 168.)
            };
            self.card(
                c,
                [a, b, cw],
                "动画",
                '\u{e768}',
                &[("Motion", "启用动画"), ("Speed", "动画速度")],
                154.,
            );
            y = b + 168.;
            self.card(c, [x, y, width], "翻页动画", '\u{e8ab}', &[], 126.);
            let effect = self.draft["PageEffect"].as_u64().unwrap_or(0);
            let enabled = self.draft["Motion"] == true;
            let t = if enabled
                && effect != 4
                && self
                    .transition
                    .as_ref()
                    .is_some_and(|(_, cmd, _)| cmd.starts_with("page_effect:"))
            {
                self.progress()
            } else {
                1.
            };
            crate::grid::page_preview(
                c,
                x + width - 87.,
                y + 12.,
                effect,
                t * t * (6. - 8. * t + 3. * t * t),
            );
            c.text(
                [l, y + 35., ww - 82., 23.],
                if !enabled {
                    "请先打开上方的「启用动画」"
                } else if effect == 4 {
                    "仅关闭桌面翻页动画"
                } else {
                    "点击样式预览，滚轮或点击页码切换"
                },
                12.,
                MUTED,
                false,
                -1,
            );
            let pitch = (ww + 6.) / crate::grid::PAGE_EFFECTS.len() as f32;
            for (n, label) in crate::grid::PAGE_EFFECTS.iter().enumerate() {
                button(
                    c,
                    [l + n as f32 * pitch, y + 71., pitch - 6., 36.],
                    &format!("page_effect:{n}"),
                    label,
                    effect == n as u64,
                );
            }
            y += 140.;
            self.card(c, [x, y, width], "运行状态", '\u{e9d9}', &[], 100.);
            y += 50.;
            c.text(
                [l, y, ww, 30.],
                if self.stats.is_empty() {
                    "正在采集主程序性能…"
                } else {
                    &self.stats
                },
                13.,
                WHITE,
                true,
                -1,
            );
            y += 50.;
        } else {
            let columns = width >= 842.;
            let width = if columns { (width - 14.) / 2. } else { width };
            let l = x + 17.;
            let r = x + width - 17.;
            let ww = r - l;
            if !crate::grid::has(&self.draft, "Weather") {
                c.text(
                    [l, y, ww, 30.],
                    "天气组件已关闭，请在「组件」中添加",
                    13.,
                    ACC,
                    false,
                    -1,
                );
                y += 35.
            }
            let first_row = y;
            self.card(c, [x, y, width], "和风天气", '\u{e753}', &[], 244.);
            button(
                c,
                [r - 92., y + 8., 92., 28.],
                "guide:Weather",
                "配置教程",
                false,
            );
            for (k, label, dy, val) in [
                ("host", "API Host", 44., self.host.clone()),
                (
                    "key",
                    "API Key",
                    87.,
                    if self.key.is_empty() && self.has && !self.forget {
                        "已加密保存，留空沿用".into()
                    } else {
                        "•".repeat(self.key.chars().count().min(24))
                    },
                ),
            ] {
                c.text([l, y + dy, 76., 34.], label, 13., WHITE, false, -1);
                self.field(c, [l + 78., y + dy, ww - 78., 34.], k, &val)
            }
            for (j, msg) in [
                "从和风控制台复制 Host 和密钥，更换 Host 时需重新输入密钥。",
                "请启用天气预报、分钟降水、天气预警和 GeoAPI。",
            ]
            .iter()
            .enumerate()
            {
                c.text(
                    [l, y + 130. + j as f32 * 21., ww, 20.],
                    msg,
                    12.,
                    MUTED,
                    false,
                    -1,
                )
            }
            let t = &d["weather"];
            let status = if t["configured"] != true {
                "尚未配置".into()
            } else if !s(&t["status"]).is_empty() {
                s(&t["status"]).into()
            } else {
                t["updated"]
                    .as_i64()
                    .and_then(|x| chrono::DateTime::from_timestamp(x, 0))
                    .map(|v| {
                        v.with_timezone(&chrono::Local)
                            .format("更新于 %H:%M")
                            .to_string()
                    })
                    .unwrap_or("等待更新".into())
            };
            c.text([l, y + 188., ww - 202., 35.], &status, 12., ACC, false, -1);
            button(c, [r - 193., y + 188., 92., 35.], "test", "测试连接", false);
            button(c, [r - 92., y + 188., 92., 35.], "clear", "清除凭据", false);
            y += 258.;
            self.card(c, [x, y, width], "预报地点", '\u{e707}', &[], 164.);
            self.field(
                c,
                [l, y + 45., ww - 135., 34.],
                "query",
                &self.query.clone(),
            );
            button(c, [r - 125., y + 45., 74., 34.], "search", "搜索", false);
            self.anchor = [l, y + 45., ww - 52., 34.];
            if !self.places.is_empty() {
                button(c, [r - 44., y + 45., 44., 34.], "places", "⌄", false)
            }
            c.text(
                [l, y + 87., ww, 26.],
                &format!(
                    "{}     {}",
                    s(&self.draft["City"]),
                    crate::coords(&self.draft)
                ),
                13.,
                ACC,
                true,
                -1,
            );
            c.text(
                [l, y + 118., ww, 25.],
                "输入城市名、拼音或「名称,纬度,经度」",
                12.,
                MUTED,
                false,
                -1,
            );
            let x = if columns {
                y = first_row;
                x + width + 14.
            } else {
                y += 178.;
                x
            };
            let l = x + 17.;
            self.card(
                c,
                [x, y, width],
                "实况与预警",
                '\u{e753}',
                &[
                    ("WeatherMinutes", "实况刷新间隔"),
                    ("PriorityPulse", "橙色、红色预警图标呼吸闪烁"),
                ],
                151.,
            );
            y += 165.;
            self.card(
                c,
                [x, y, width],
                "提醒阈值",
                '\u{e7ed}',
                &[
                    ("CoolingDegrees", "明日降温幅度"),
                    ("Threshold", "未来 3 小时降雨概率"),
                ],
                257.,
            );
            c.fill([l, y + 145., ww, 1.], 0., LINE);
            for (i, note) in [
                "降雨检查使用北京时间，每 5 分钟检查一次。",
                "每两小时最多提醒一次。",
                "如需启用灰色选项，请在「功能」中打开对应开关。",
            ]
            .iter()
            .enumerate()
            {
                c.text(
                    [l, y + 157. + i as f32 * 28., ww, 26.],
                    note,
                    12.,
                    MUTED,
                    false,
                    -1,
                );
            }
            y += 257.;
        }
        c.pop();
        self.max = (y + self.pos - top - view + 6.).max(0.);
        self.pos = self.pos.min(self.max);
        scroll(c, top, view, self.pos, self.max);
        let footer = h;
        c.fill([x, footer - 62., width, 1.], 0., LINE);
        c.text(
            [x, footer - 58., width - 196., 51.],
            &self.note,
            12.,
            ACC,
            false,
            -1,
        );
        button(
            c,
            [x + width - 186., footer - 49., 88., 36.],
            "close",
            "取消",
            false,
        );
        button(
            c,
            [x + width - 88., footer - 49., 88., 36.],
            "save",
            "保存",
            true,
        );
        if let Some(id) = self.popup.strip_prefix("guide:") {
            guide::draw(c, id, self.tab == 2);
            return;
        }
        if !self.popup.is_empty() {
            let items = if self.popup == "fonts" {
                &self.fonts
            } else {
                &self.places
            };
            let [left, ay, ww, _] = self.anchor;
            let hh = items.len().min(6) as f32 * 33. + 10.;
            let py = (if ay + hh + 38. > h {
                ay - hh - 3.
            } else {
                ay + 38.
            })
            .clamp(5., (h - hh - 6.).max(5.));
            c.boxed([left, py, ww, hh], 10., 0xff263548, LINE);
            c.hits.clear();
            for (j, item) in items.iter().enumerate().skip(self.offset).take(6) {
                let b = [
                    left + 4.,
                    py + 5. + (j - self.offset) as f32 * 33.,
                    ww - 8.,
                    33.,
                ];
                if inside(b, c.mouse) || self.draft["Font"] == item.as_str() {
                    c.fill(b, 7., LINE)
                }
                c.text(
                    [left + 12., b[1], ww - 24., 33.],
                    item,
                    13.,
                    WHITE,
                    false,
                    -1,
                );
                c.hit(b, format!("pick:{j}"))
            }
        }
    }
}
