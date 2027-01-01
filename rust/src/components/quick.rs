//! Shared, targeted settings for the secondary panel.
use super::tools::Tools;
use crate::{
    V, grid, json,
    paint::*,
    ui::{button, s},
};
fn switches(id: &str) -> &'static [(&'static str, &'static str)] {
    match id {
        "Weather" => &[
            ("Daily", "今日温度范围"),
            ("Warnings", "气象预警"),
            ("RainChart", "降水趋势"),
            ("Alerts", "降雨提醒"),
            ("Cooling", "降温提醒"),
        ],
        "Media" => &[("Lyrics", "桌面歌词"), ("TwoLines", "双行歌词")],
        "Pad" => &[("ShowMode", "模式与连接方式")],
        _ => &[],
    }
}
impl Tools {
    pub fn setting(&self, p: &mut V, cmd: &str) -> bool {
        if let Some(key) = cmd.strip_prefix("switch:") {
            if !switches(&self.active).iter().any(|(k, _)| *k == key) {
                return false;
            }
            p[key] = json!(p[key] != true);
            return true;
        }
        if let Some(key) = cmd.strip_prefix("grid:") {
            let mut parts = key.split(':');
            if matches!(
                parts.next(),
                Some("span" | "size" | "bgColor" | "bgOpacity")
            ) && parts.next() == Some(&self.active)
            {
                grid::change(p, key, &mut String::new());
                return true;
            }
        }
        false
    }
    pub(super) fn settings_height(&self) -> f32 {
        293. + switches(&self.active).len() as f32 * 37.
            + if self.active == "Weather" { 42. } else { 0. }
    }
    pub(super) fn settings_panel(&self, c: &mut Canvas, state: &V, w: f32, h: f32) {
        let id = self.active.as_str();
        let p = &state["o"];
        let mut y = 62.;
        if id == "Weather" {
            let t = &state["weather"];
            let deg = t["degrees"]
                .as_i64()
                .map(|n| format!("{n}°C"))
                .unwrap_or_default();
            c.song_text(
                [18., y, w - 126., 32.],
                &format!("{}  {}  {}", s(&p["City"]), deg, s(&t["condition"]["text"])),
                14.,
                WHITE,
                true,
            );
            button(c, [w - 101., y, 84., 30.], "more", "城市设置", false);
            y += 42.;
        }
        for (k, label) in switches(id) {
            let on = p[*k] == true;
            let b = [16., y, w - 32., 35.];
            if inside(b, c.mouse) {
                c.fill(b, 8., 0x10ffffff);
            }
            c.text([21., y, w - 100., 35.], label, 13., WHITE, false, -1);
            c.fill(
                [w - 60., y + 8., 38., 20.],
                10.,
                if on { ACC } else { 0x45ffffff },
            );
            c.fill(
                [w - 60. + if on { 21. } else { 3. }, y + 11., 14., 14.],
                7.,
                if on { INK } else { WHITE },
            );
            c.hit(b, format!("switch:{k}"));
            y += 37.;
        }
        y += 10.;
        grid::compact_style(c, p, id, y, w);
        let note = if self.error {
            "保存失败"
        } else if state["editing"] == true {
            "随设置一起保存"
        } else {
            "更改自动保存"
        };
        c.text([20., h - 51., 180., 34.], note, 12., MUTED, false, -1);
        button(c, [w - 135., h - 51., 116., 34.], "more", "更多设置", true);
    }
}
#[test]
fn limited_switches() {
    let mut t = Tools::default();
    t.active = "Weather".into();
    let mut p = crate::config::defaults();
    assert!(!t.setting(&mut p, "switch:Startup"));
    assert!(t.setting(&mut p, "switch:Daily"));
    assert_eq!(p["Daily"], false);
    assert!(!t.setting(&mut p, "grid:size:Clock:2"));
    assert!(t.setting(&mut p, "grid:size:Weather:2"));
    assert_eq!(grid::style(&p, "Weather", "size"), 2);
}
