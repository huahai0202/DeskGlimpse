//! Component identity is a persistent key, never a position in the registry.
use crate::{V, paint::Canvas, ui::s};
mod battery;
mod clock;
pub(crate) mod codex;
mod forecast;
mod memos;
mod metrics;
mod player;
mod quick;
mod runtime;
pub mod tools;
pub use battery::device_name;
pub use player::media_height;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    Net,
    Perf,
    Uptime,
    Days,
    Work,
    Holiday,
    Focus,
    Sit,
    Year,
    Volume,
    Mic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Ping,
    Temp,
    Disk,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Clock,
    Weather,
    Audio,
    Pad,
    Media,
    Calendar,
    Sample(Sampler),
    Slow(u64, Probe),
    Spectrum,
    Hotspot,
    Codex,
    Tool,
}
impl Source {
    pub fn worker(self) -> bool {
        matches!(
            self,
            Self::Sample(_) | Self::Slow(_, _) | Self::Spectrum | Self::Hotspot | Self::Codex
        )
    }
}
pub struct View<'a> {
    pub data: &'a V,
    pub id: &'static str,
    pub w: f32,
    pub h: f32,
    pub frame: usize,
    pub preview: bool,
    pub fg: u32,
    pub accent: u32,
}
pub struct Component {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: char,
    pub source: Source,
    pub help: &'static str,
    pub default: &'static str,
    pub fields: &'static [&'static str],
    pub choices: &'static [&'static str],
    pub wide: bool,
    pub natural: f32,
    pub fixed_width: bool,
    pub boost: f32,
    pub height: fn(&V) -> f32,
    pub render: fn(&mut Canvas, View),
}
impl Component {
    pub fn measure(&self, d: &V, cell: f32, scale: f32) -> Option<(f32, f32, f32)> {
        let z = (scale * self.boost).min(cell / self.natural);
        let w = if self.fixed_width {
            self.natural
        } else {
            cell / z
        };
        let h = (self.height)(d);
        (h > 0.).then_some((w, h, z))
    }
}
pub fn get(id: &str) -> Option<&'static Component> {
    CATALOG.iter().find(|c| c.id == id)
}
pub fn enabled(p: &V) -> impl Iterator<Item = &'static Component> + '_ {
    crate::grid::ids(p).iter().filter_map(|v| get(s(v)))
}
mod registry;
pub use registry::CATALOG;
impl Component {
    pub fn details(&self) -> Option<&'static str> {
        match self.source {
            Source::Weather => Some("天气设置"),
            Source::Audio | Source::Pad => Some("设备设置"),
            Source::Media => Some("歌词设置"),
            _ => None,
        }
    }
    pub fn selection(&self, p: &V) -> usize {
        match self.source {
            Source::Media if p["Lyrics"] == true => 1 + usize::from(p["TwoLines"] == true),
            Source::Pad => usize::from(p["ShowMode"] == true),
            Source::Slow(_, Probe::Ping) => usize::from(p["Grid"]["chatgptLatency"] == true),
            Source::Weather => usize::from(p["Warnings"] == true),
            _ => 0,
        }
    }
    pub fn select(&self, p: &mut V, j: usize) {
        match self.source {
            Source::Media => {
                p["Lyrics"] = (j != 0).into();
                p["TwoLines"] = (j == 2).into();
            }
            Source::Slow(_, Probe::Ping) => p["Grid"]["chatgptLatency"] = (j == 1).into(),
            Source::Weather => p["Warnings"] = (j == 1).into(),
            Source::Pad => p["ShowMode"] = (j == 1).into(),
            _ => {}
        }
    }
}
