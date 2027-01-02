use super::*;
use crate::components::{PanelKind, panel_kind};
impl Tools {
    pub fn panel(&self, c: &mut Canvas, state: &V, pinned: bool) -> (f32, f32) {
        let p = &state["o"];
        let w = 374.;
        let kind = panel_kind(&self.active);
        let clip = kind == PanelKind::Clipboard;
        let line = if clip { 45. } else { 76. };
        let count = self
            .rows()
            .len()
            .saturating_sub(self.page * self.limit())
            .min(self.limit());
        let h = match kind {
            PanelKind::SystemList | PanelKind::LocalList => self
                .extra
                .height(&self.active, &state["samples"][&self.active]),
            // Keep the footer stationary even while loading or on a short last page.
            PanelKind::Clipboard => 96. + line * self.limit() as f32 + 36.,
            PanelKind::Clock => 276.,
            PanelKind::Timer | PanelKind::Focus => 301.,
            PanelKind::Capture => 192.,
            PanelKind::Headphones => {
                332. + 66.
                    * state["audio"]["items"]
                        .as_array()
                        .map_or(0, |a| a.len().saturating_sub(1)) as f32
            }
            PanelKind::Volume if self.mixer => self.mixer_height(),
            PanelKind::Volume => 266.,
            PanelKind::Brightness | PanelKind::None => {
                if count == 0 {
                    153.
                } else {
                    96. + line * count as f32 + if self.pages() > 1 { 36. } else { 0. }
                }
            }
        };
        c.font = selected_font(p);
        crate::ui::panel_background(c, w, h, p);
        c.hit([1., 1., w - 2., 51.], "drag");
        if kind.can_pin() {
            crate::ui::pin(c, w - 119., pinned);
        }
        grid::badge(c, &self.active, 16., 13., 27., ACC);
        c.text(
            [52., 10., 180., 32.],
            grid::name(&self.active),
            15.,
            WHITE,
            true,
            -1,
        );
        let icon = |c: &mut Canvas, x: f32, cmd: &str, g: char| {
            let b = [x, 11., 31., 31.];
            if inside(b, c.mouse) {
                c.fill(b, 10., 0x24ffffff);
            }
            c.icon([x + 7., 18., 17., 17.], g, MUTED);
            c.hit(b, cmd);
        };
        icon(c, w - 45., "close", '\u{e711}');
        if !matches!(self.active.as_str(), "timer" | "focus") || grid::has(p, &self.active) {
            icon(c, w - 82., "options", '\u{e713}');
        }
        match kind {
            PanelKind::LocalList | PanelKind::SystemList => {
                self.extra
                    .draw_panel(c, &self.active, &state["samples"][&self.active])
            }
            PanelKind::Clock => self.draw_clock_panel(c, p),
            PanelKind::Capture => Self::capture_panel(c, w),
            PanelKind::Headphones | PanelKind::Volume => {
                if self.mixer {
                    self.draw_mixer(c)
                } else {
                    self.device_panel(c, state, w, h)
                }
            }
            PanelKind::Focus => Self::draw_focus(c, &state["samples"]["focus"]),
            PanelKind::Timer => self.draw_timer(c, w),
            PanelKind::Clipboard | PanelKind::Brightness | PanelKind::None => {
                self.rows_panel(c, [w, h], clip, count, line)
            }
        }
        (w, h)
    }
    fn capture_panel(c: &mut Canvas, w: f32) {
        for (i, (key, label, g, shortcut)) in [
            ("snip", "截图", '\u{e722}', "框选 · 标注 · 拖出"),
            ("record", "录屏", '\u{e714}', "Win + Shift + R"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 16. + i as f32 * 175.;
            let b = [x, 67., 166., 82.];
            c.boxed(
                b,
                12.,
                if inside(b, c.mouse) {
                    0x35368ccb
                } else {
                    0x161788d6
                },
                0x30ffffff,
            );
            c.icon([x + 30., 84., 21., 21.], g, ACC);
            c.text([x + 62., 77., 76., 34.], label, 16., WHITE, true, -1);
            c.text([x, 111., 166., 26.], shortcut, 11., MUTED, false, 0);
            c.hit(b, key);
        }
        c.hit([16., 152., w - 32., 32.], "system_snip");
        c.text(
            [16., 152., w - 32., 32.],
            "打开 Windows 截图工具",
            12.,
            MUTED,
            false,
            0,
        );
    }
    fn rows_panel(&self, c: &mut Canvas, [w, h]: [f32; 2], clip: bool, count: usize, line: f32) {
        let (data, busy) = if clip {
            (&self.clips, self.clip_job)
        } else {
            (&self.lights, self.light_job)
        };
        c.song_text(
            [18., 58., w - 36., 24.],
            if busy && (clip || count == 0) {
                "正在同步…"
            } else {
                s(&data["note"])
            },
            12.,
            MUTED,
            false,
        );
        if count == 0 && !busy {
            button(
                c,
                [16., 94., w - 32., 38.],
                if clip {
                    "clipSettings"
                } else {
                    "displaySettings"
                },
                if clip {
                    "打开系统剪贴板设置"
                } else {
                    "打开系统显示设置"
                },
                false,
            );
        }
        for j in 0..count {
            let i = self.page * self.limit() + j;
            let r = &self.rows()[i];
            let y = 86. + line * j as f32;
            let b = [15., y, w - 30., line - 6.];
            c.fill(
                b,
                9.,
                if inside(b, c.mouse) {
                    0x2516a6fc
                } else {
                    0x0fffffff
                },
            );
            if clip {
                let draggable = r["path"].is_string() || matches!(s(&r["kind"]), "text" | "image");
                if let Some(path) = r["path"].as_str() {
                    c.icon([26., y + 11., 16., 16.], '\u{e8b7}', ACC);
                    c.song_text([51., y + 1., w - 78., 21.], s(&r["name"]), 13., WHITE, true);
                    let parent = std::path::Path::new(path)
                        .parent()
                        .and_then(|p| p.to_str())
                        .unwrap_or("");
                    c.song_text([51., y + 21., w - 78., 16.], parent, 10., MUTED, false);
                } else if let Some(image) = self.images.get(s(&r["id"])) {
                    c.thumbnail([21., y + 3., 117., line - 12.], image);
                    c.song_text(
                        [149., y, w - 176., line - 6.],
                        s(&r["name"]),
                        12.,
                        MUTED,
                        false,
                    );
                } else {
                    c.song_text(
                        [27., y, w - 54., line - 6.],
                        s(&r["name"]),
                        13.,
                        WHITE,
                        false,
                    );
                }
                if !busy {
                    c.hit(
                        b,
                        if draggable {
                            format!("clipdrag:{}:{i}", self.clip_sequence)
                        } else {
                            format!("copy:{i}")
                        },
                    )
                }
            } else {
                c.icon(
                    [27., y + 11., 16., 16.],
                    if r["kind"] == "WMI" {
                        '\u{e7f8}'
                    } else {
                        '\u{e7f4}'
                    },
                    ACC,
                );
                let current = r["level"].as_u64().unwrap_or_default().min(100) as u32;
                let n = self
                    .drag
                    .filter(|(index, _)| *index == i)
                    .map_or(current, |(_, n)| n);
                c.song_text(
                    [52., y + 4., w - 201., 28.],
                    &format!("{}   ·   {}", s(&r["name"]), s(&r["kind"])),
                    13.,
                    WHITE,
                    true,
                );
                c.text(
                    [w - 109., y + 4., 54., 28.],
                    &format!("{n}%"),
                    13.,
                    ACC,
                    true,
                    0,
                );
                for (x, key, text) in [(w - 132., "dim", "−"), (w - 47., "brighten", "+")] {
                    let b = [x, y + 5., 24., 24.];
                    let cmd = format!("{key}:{i}");
                    if self.step_level(&cmd).is_some() {
                        button(c, b, &cmd, text, false)
                    } else {
                        c.text(b, text, 13., MUTED, false, 0);
                    }
                }
                c.fill([31., y + 43., w - 62., 5.], 2.5, 0x45ffffff);
                let len = (w - 62.) * n as f32 / 100.;
                c.fill([31., y + 43., len, 5.], 2.5, ACC);
                c.fill([25. + len, y + 39.5, 12., 12.], 6., WHITE);
                if !busy {
                    c.hit([31., y + 31., w - 62., 29.], format!("level:{i}"))
                }
            }
        }
        if self.pages() > 1 {
            button(c, [16., h - 39., 70., 28.], "prev", "上一页", false);
            button(c, [w - 86., h - 39., 70., 28.], "next", "下一页", false);

            c.text(
                [91., h - 39., w - 182., 28.],
                &format!("{} / {}", self.page + 1, self.pages()),
                12.,
                MUTED,
                false,
                0,
            );
        }
    }
    fn device_panel(&self, c: &mut Canvas, state: &V, w: f32, h: f32) {
        let mut y = 65.;
        if self.active == "Audio" {
            let key = "audio";
            let items = state[key]["items"].as_array().filter(|a| a.len() > 1);
            for v in items.map_or(std::slice::from_ref(&state[key]), |a| a.as_slice()) {
                c.image([18., y, 53., 45.], key, None, 1.);
                c.song_text(
                    [84., y, w - 173., 23.],
                    if items.is_some() {
                        s(&v["name"])
                    } else {
                        crate::components::device_name(&state["o"], v)
                    },
                    15.,
                    WHITE,
                    true,
                );
                let info = ["status", "mode", "link"]
                    .iter()
                    .map(|k| s(&v[*k]))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                c.song_text([84., y + 23., w - 112., 21.], &info, 12., MUTED, false);
                let level = v["pct"]
                    .as_u64()
                    .map(|n| format!("{n}%"))
                    .unwrap_or_else(|| {
                        v["level"]
                            .as_u64()
                            .and_then(|i| ["空", "低", "中", "满"].get(i as usize))
                            .unwrap_or(&"—")
                            .to_string()
                    });
                c.text([w - 91., y, 72., 25.], &level, 18., ACC, true, 1);
                y += 66.;
            }
        }
        if self.audio() {
            for (i, (title, key)) in [("系统默认输出", "out:mute"), ("系统默认麦克风", "in:mic")]
                .iter()
                .enumerate()
            {
                let v = &self.sound[i];
                let muted = v["muted"] == true;
                c.boxed([15., y, w - 30., 67.], 12., 0x11ffffff, 0x12ffffff);
                c.icon(
                    [27., y + 10., 14., 14.],
                    if i == 0 { '\u{e767}' } else { '\u{e720}' },
                    ACC,
                );
                c.text([49., y + 3., 130., 30.], title, 13., WHITE, true, -1);
                if let Some(value) = v["level"].as_u64() {
                    let n = self
                        .drag
                        .filter(|(k, _)| *k == i)
                        .map_or(value as u32, |(_, pct)| pct);
                    c.text(
                        [w - 177., y + 3., 63., 30.],
                        &format!("{n}%"),
                        13.,
                        ACC,
                        true,
                        1,
                    );
                    button(
                        c,
                        [w - 101., y + 5., 76., 25.],
                        key,
                        if muted { "取消静音" } else { "静音" },
                        muted,
                    );
                    let len = (w - 62.) * n as f32 / 100.;
                    c.fill([31., y + 45., w - 62., 5.], 2.5, LINE);
                    c.fill(
                        [31., y + 45., len, 5.],
                        2.5,
                        if muted { MUTED } else { ACC },
                    );
                    c.fill([25. + len, y + 41.5, 12., 12.], 6., WHITE);
                    c.hit([31., y + 33., w - 62., 30.], format!("level:{i}"));
                } else {
                    c.text(
                        [28., y + 31., 220., 27.],
                        if self.sound.is_null() {
                            "读取中…"
                        } else {
                            "设备不可用"
                        },
                        12.,
                        MUTED,
                        false,
                        -1,
                    );
                }
                y += 74.;
            }
        }
        if self.active == "volume" {
            for (i, (cmd, label)) in [
                ("apps", "应用音量"),
                ("privacy", "麦克风权限"),
                ("sound", "系统声音"),
            ]
            .into_iter()
            .enumerate()
            {
                button(
                    c,
                    [18. + i as f32 * 115., h - 43., 108., 30.],
                    cmd,
                    label,
                    false,
                );
            }
            return;
        }
        let (cmd, label) = ("bluetooth", "蓝牙设备");
        button(c, [18., h - 43., 164., 30.], cmd, label, false);
        button(
            c,
            [w - 182., h - 43., 164., 30.],
            "sound",
            "系统声音",
            false,
        );
    }
}
