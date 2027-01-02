use super::*;
impl Extra {
    pub fn height(&self, id: &str, v: &V) -> f32 {
        let count = if local(id) {
            self.items.len()
        } else {
            v["rows"].as_array().map_or(0, Vec::len)
        };
        let top = list_top(id);
        top + count.clamp(2, PAGE_SIZE) as f32 * ROW_HEIGHT
            + if count > PAGE_SIZE { 78. } else { 41. }
    }
    pub fn draw_panel(&self, c: &mut Canvas, id: &str, v: &V) {
        let h = self.height(id, v);
        let rows = v["rows"].as_array().map_or(&[][..], Vec::as_slice);
        let local = local(id);
        let count = if local { self.items.len() } else { rows.len() };
        let pages = count.div_ceil(PAGE_SIZE).max(1);
        let page = self.page.min(pages - 1);
        let note = match id {
            "language" => {
                c.text([18., 60., 210., 34.], "键盘布局", 14., WHITE, true, -1);
                button(
                    c,
                    [246., 60., 110., 32.],
                    "extra:language:settings",
                    "语言设置",
                    false,
                );
                if v["error"] == true {
                    "切换失败，请使用 Win + 空格"
                } else {
                    "点击名称切换输入法"
                }
            }
            "screenTime" => {
                chart(c, [18., 57., 338., 42.], v, ACC);
                c.text(
                    [18., 101., 338., 24.],
                    &format!(
                        "今日 {}    ·    {}",
                        duration(&v["seconds"]),
                        if v["active"] == true {
                            "使用中"
                        } else {
                            "空闲"
                        }
                    ),
                    13.,
                    WHITE,
                    true,
                    -1,
                );
                "按前台应用统计，空闲 3 分钟后暂停"
            }
            "usb" => {
                button(c, [272., 60., 84., 32.], "extra:usb:refresh", "刷新", false);
                c.text(
                    [18., 60., 245., 32.],
                    &format!("移动存储  ·  {count} 个卷"),
                    14.,
                    WHITE,
                    true,
                    -1,
                );
                if self.confirm.is_empty() {
                    v["eject"]
                        .as_str()
                        .unwrap_or("请等待系统提示安全移除后再拔出")
                } else {
                    "再次点击确认弹出，操作前请保存文件"
                }
            }
            "picker" => {
                button(
                    c,
                    [18., 60., 338., 36.],
                    "extra:picker:pick",
                    if self.picking {
                        "单击取色  ·  Esc 取消"
                    } else {
                        "从屏幕取色"
                    },
                    true,
                );
                "点击色值复制 HEX，或选择 RGB"
            }
            _ => {
                let clear = id == "stash" && count > 0;
                let width = if clear { 112. } else { 164. };
                button(
                    c,
                    [18., 60., width, 36.],
                    &format!("extra:{id}:add"),
                    if id == "launcher" {
                        "添加应用"
                    } else {
                        "添加文件"
                    },
                    true,
                );
                button(
                    c,
                    [28. + width, 60., width, 36.],
                    &format!("extra:{id}:folder"),
                    "添加文件夹",
                    false,
                );
                if id == "stash" {
                    if clear {
                        button(
                            c,
                            [262., 60., 94., 36.],
                            "extra:stash:clear",
                            if self.confirm == "clear" {
                                "确认清空"
                            } else {
                                "清空列表"
                            },
                            false,
                        );
                    }
                    if self.confirm == "clear" {
                        "只清空暂存列表，不删除原文件"
                    } else {
                        "拖动文件可复制，移除不会删除原件"
                    }
                } else {
                    if self.sorting.is_some() {
                        "松开调整顺序 · 拖动时可滚轮翻页"
                    } else {
                        "点击启动，按住图标或名称拖动排序"
                    }
                }
            }
        };
        let top = list_top(id);
        if count == 0 {
            c.text(
                [18., top + 23., 338., 38.],
                match id {
                    "usb" => "未检测到带盘符的移动存储",
                    "screenTime" => "等待使用记录",
                    "picker" => "暂无取色记录",
                    "stash" => "将文件拖到这里暂存",
                    _ => "拖入应用、快捷方式或文件夹",
                },
                14.,
                MUTED,
                false,
                0,
            );
        }
        for i in (page * PAGE_SIZE..count).take(PAGE_SIZE) {
            let y = top + (i % PAGE_SIZE) as f32 * ROW_HEIGHT;
            let target = self.sorting.is_some() && self.destination(c.mouse) == Some(i);
            c.fill(
                [16., y, 342., 41.],
                9.,
                if target { 0x352fa0ef } else { 0x11ffffff },
            );
            if target {
                let edge = if self.sorting.unwrap() < i {
                    y + 41.
                } else {
                    y - 2.
                };
                c.fill([19., edge, 336., 2.], 1., ACC);
            }
            let btn = |c: &mut Canvas, x: f32, width: f32, op: &str, arg: &str, title: &str| {
                button(
                    c,
                    [x, y + 6., width, 29.],
                    &format!("extra:{id}:{op}:{arg}"),
                    title,
                    false,
                )
            };
            let index = i.to_string();
            match id {
                "language" => {
                    let row = &rows[i];
                    let b = [16., y, 342., 41.];
                    let selected = v["index"] == i;
                    if selected || inside(b, c.mouse) {
                        c.fill(b, 9., if selected { 0x2863baff } else { 0x11ffffff });
                    }
                    let color = if selected { ACC } else { WHITE };
                    if selected {
                        c.fill([16., y + 10., 3., 21.], 1.5, ACC);
                        c.icon([326., y + 12., 16., 16.], '\u{e73e}', ACC);
                    }
                    c.text(
                        [30., y + 1., 286., 21.],
                        s(&row["name"]),
                        13.,
                        color,
                        true,
                        -1,
                    );
                    c.text(
                        [30., y + 21., 286., 17.],
                        s(&row["sub"]),
                        11.,
                        MUTED,
                        false,
                        -1,
                    );
                    c.hit(b, format!("extra:language:select:{}", s(&row["id"])));
                }
                "screenTime" => {
                    let row = &rows[i];
                    c.text([26., y, 197., 41.], s(&row["name"]), 13., WHITE, true, -1);
                    c.text(
                        [224., y, 124., 41.],
                        &duration(&row["seconds"]),
                        12.,
                        ACC,
                        true,
                        1,
                    );
                }
                "usb" => {
                    let row = &rows[i];
                    let key = s(&row["id"]);
                    c.text(
                        [26., y + 1., 188., 21.],
                        s(&row["name"]),
                        13.,
                        WHITE,
                        true,
                        -1,
                    );
                    c.text(
                        [26., y + 21., 188., 17.],
                        s(&row["sub"]),
                        11.,
                        MUTED,
                        false,
                        -1,
                    );
                    btn(c, 218., 62., "drive", key, "打开");
                    btn(
                        c,
                        286.,
                        65.,
                        "eject",
                        key,
                        if self.confirm == key {
                            "确认"
                        } else {
                            "弹出"
                        },
                    );
                }
                "picker" => {
                    let code = &self.items[i];
                    c.swatch(
                        [25., y + 7., 27., 27.],
                        6.,
                        0xff000000 | color(code).unwrap_or(0),
                        0x44ffffff,
                    );
                    btn(c, 62., 110., "hex", &index, code);
                    btn(c, 180., 94., "rgb", &index, "复制 RGB");
                    btn(c, 282., 68., "remove", &index, "移除");
                }
                _ => {
                    let path = &self.items[i];
                    let launch = id == "launcher";
                    let b = [18., y + 1., if launch { 260. } else { 187. }, 39.];
                    icons::draw(c, [25., y + 8., 25., 25.], path, ACC);
                    c.song_text(
                        [57., y + 1., b[2] - 36., 21.],
                        label(path),
                        13.,
                        if inside(b, c.mouse) { ACC } else { WHITE },
                        true,
                    );
                    let parent = Path::new(path)
                        .parent()
                        .and_then(|p| p.to_str())
                        .unwrap_or("");
                    c.song_text([57., y + 21., b[2] - 36., 17.], parent, 10., MUTED, false);
                    c.hit(b, format!("extra:{id}:open:{i}"));
                    if !launch {
                        btn(c, 208., 72., "path", &index, "复制路径");
                    }
                    btn(c, 286., 64., "remove", &index, "移除");
                }
            }
        }
        c.text(
            [18., h - if pages > 1 { 73. } else { 36. }, 338., 23.],
            if self.note.is_empty() {
                note
            } else {
                &self.note
            },
            12.,
            MUTED,
            false,
            -1,
        );
        if let Some(i) = self.sorting
            && let Some(path) = self.items.get(i)
            && self.destination(c.mouse).is_some()
        {
            let y = c.mouse.1 - 17.;
            let x = (c.mouse.0 - 60.).clamp(12., 168.);
            c.boxed([x, y, 192., 34.], 8., 0xf326394b, ACC);
            icons::draw(c, [x + 7., y + 6., 22., 22.], path, ACC);
            c.song_text([x + 35., y, 150., 34.], label(path), 12., WHITE, true);
        }
        if pages > 1 {
            button(
                c,
                [18., h - 45., 88., 30.],
                &format!("extra:{id}:prev"),
                "上一页",
                false,
            );
            c.text(
                [111., h - 45., 152., 30.],
                &format!("{} / {pages}", page + 1),
                12.,
                WHITE,
                true,
                0,
            );
            button(
                c,
                [268., h - 45., 88., 30.],
                &format!("extra:{id}:next"),
                "下一页",
                false,
            );
        }
    }
}
