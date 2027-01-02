//! Component identity is a persistent key, never a position in the registry.
use crate::{V, paint::Canvas, ui::s};
mod battery;
pub(crate) mod clock;
pub(crate) mod codex;
pub(crate) mod extras;
mod forecast;
mod memos;
mod metrics;
mod player;
pub(crate) mod quick;

mod runtime;
pub mod tools;
pub(crate) use battery::AudioPages;
pub use battery::device_name;
pub use player::media_height;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    Net,
    Perf,
    Power,
    Uptime,
    Days,
    Work,
    Holiday,
    Focus,
    Sit,
    Year,
    Volume,
    ScreenTime,
    Language,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Ping,
    Temp,
    Disk,
    Usb,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Clock,
    Weather,
    Audio,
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
/// Panel behavior belongs to the catalog, alongside its renderer and data source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelKind {
    None,
    Clock,
    Timer,
    Focus,
    Clipboard,
    Brightness,
    Headphones,
    Volume,
    Capture,
    /// A list supplied by a system probe.
    SystemList,
    /// A list owned by the application.
    LocalList,
}
impl PanelKind {
    pub fn is_list(self) -> bool {
        matches!(self, Self::SystemList | Self::LocalList)
    }
    pub fn can_pin(self) -> bool {
        match self {
            Self::None | Self::Clock | Self::Brightness | Self::Capture => false,
            Self::Timer
            | Self::Focus
            | Self::Clipboard
            | Self::Headphones
            | Self::Volume
            | Self::SystemList
            | Self::LocalList => true,
        }
    }
}
pub(crate) fn panel_kind(id: &str) -> PanelKind {
    get(id).map_or(PanelKind::None, |c| c.panel)
}
pub struct Component {
    pub(crate) panel: PanelKind,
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
        let h = match self.id {
            "stash" | "launcher" | "language" => {
                extras::grid_height(self.id, w, &d["samples"][self.id], &d["o"])
            }
            _ => (self.height)(d),
        };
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
            Source::Audio => Some("设备设置"),
            Source::Media => Some("歌词设置"),
            _ => None,
        }
    }
    pub fn selection(&self, p: &V) -> usize {
        match self.source {
            Source::Media if p["Lyrics"] == true => 1 + usize::from(p["TwoLines"] == true),
            Source::Slow(_, Probe::Ping) => usize::from(p["Grid"]["chatgptLatency"] == true),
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
            _ => {}
        }
    }
}
