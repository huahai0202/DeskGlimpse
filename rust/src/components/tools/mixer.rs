use super::*;
impl Tools {
    pub(super) fn mix_rows(&self) -> &[V] {
        self.sound[2].as_array().map_or(&[], Vec::as_slice)
    }
    pub(super) fn mixer_height(&self) -> f32 {
        134. + 56. * self.mix_rows().len().clamp(2, 5) as f32
    }
    pub(super) fn draw_mixer(&self, c: &mut Canvas) {
        let rows = self.mix_rows();
        let pages = rows.len().div_ceil(5).max(1);
        let page = self.page.min(pages - 1);
        c.text(
            [18., 51., 210., 26.],
            "应用音量  ·  当前输出设备",
            13.,
            ACC,
            true,
            -1,
        );
        if pages > 1 {
            button(c, [257., 51., 28., 26.], "mixprev", "‹", false);
            c.text(
                [285., 51., 43., 26.],
                &format!("{}/{}", page + 1, pages),
                11.,
                WHITE,
                true,
                0,
            );
            button(c, [328., 51., 28., 26.], "mixnext", "›", false);
        }
        if rows.is_empty() {
            c.text(
                [15., 117., 344., 34.],
                if self.sound[2].is_array() {
                    "暂无应用，请先播放音频"
                } else {
                    "正在读取应用音量…"
                },
                14.,
                MUTED,
                false,
                0,
            );
        }
        for (i, row) in rows.iter().enumerate().skip(page * 5).take(5) {
            let y = 83. + (i % 5) as f32 * 56.;
            let muted = row["muted"] == true;
            let pct = self
                .drag
                .filter(|(key, _)| *key == i + 2)
                .map_or(row["level"].as_u64().unwrap_or(0) as u32, |(_, pct)| pct);
            c.fill([16., y, 342., 52.], 10., 0x11ffffff);
            c.song_text([27., y + 2., 191., 25.], s(&row["name"]), 13., WHITE, true);
            c.text(
                [220., y + 2., 52., 25.],
                &format!("{pct}%"),
                12.,
                ACC,
                true,
                1,
            );
            button(
                c,
                [281., y + 5., 68., 25.],
                &format!("appmute:{}", s(&row["id"])),
                if muted { "恢复" } else { "静音" },
                false,
            );
            let len = 312. * pct as f32 / 100.;
            c.fill([31., y + 37., 312., 4.], 2., 0x37ffffff);
            c.fill([31., y + 37., len, 4.], 2., if muted { MUTED } else { ACC });
            c.fill([25. + len, y + 33., 12., 12.], 6., WHITE);
            c.hit([31., y + 30., 312., 22.], format!("level:{}", i + 2));
        }
        button(
            c,
            [18., self.mixer_height() - 45., 164., 31.],
            "apps",
            "返回声音控制",
            true,
        );
        button(
            c,
            [192., self.mixer_height() - 45., 164., 31.],
            "mixer",
            "系统音量合成器",
            false,
        );
    }
}
