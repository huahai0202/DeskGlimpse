pub(crate) mod guide;
use crate::{V, desktop, json, paint::*, ui::*};
use tao::window::Window;
mod edit;
pub use edit::Edit;
fn bounds(k: &str) -> (i64, i64, &'static str) {
    match k {
        "LightStep" => (1, 20, "%"),
        "ClipRows" => (1, 8, "条"),
        "VolumeStep" => (1, 20, "%"),
        "TimerMinutes" => (1, 99, "分"),
        "PingSeconds" => (5, 120, "秒"),
        "MemoRows" => (1, crate::calendar::MAX_ROWS, "条"),
        "Scale" => (70, 160, "%"),
        "Speed" => (50, 200, "%"),
        "Transparency" | "CalendarTransparency" => (0, 75, "%"),
        "Radius" => (0, 30, "px"),
        "Gap" => (12, 80, "px"),
        "RowGap" => (8, 40, "px"),
        "HeadSeconds" => (5, 300, "秒"),
        "WeatherMinutes" => (5, 30, "分钟"),
        "Threshold" => (10, 100, "%"),
        "CoolingDegrees" => (1, 20, "°C"),
        _ => (0, 0, ""),
    }
}
fn general_actions(c: &mut Canvas, x: f32, y: f32, restore: bool) {
    button(c, [x, y, 100., 32.], "calendar", "切换月历", false);
    if restore {
        button(
            c,
            [x + 110., y, 155., 32.],
            "restore_alerts",
            "恢复已移除的预警",
            false,
        );
    }
}
#[derive(Default)]
pub struct Form {
    pub section: usize,
    pub tile: String,
    pub calendar: crate::calendar::Calendar,
    pub stats: String,
    pub tab: usize,
    pub pos: f32,
    pub max: f32,
    pub note: String,
    pub edit: Option<Edit>,
    pub draft: V,
    pub screens: Vec<desktop::Screen>,
    transition: Option<(std::time::Instant, String, usize)>,
    host: String,
    key: String,
    query: String,
    has: bool,
    forget: bool,
    serial: u64,
    fonts: Vec<String>,
    places: Vec<String>,
    results: V,
    pub popup: String,
    offset: usize,
    anchor: Box4,
    pinned: bool,
    pub locate_tile: bool,
}
impl Form {
    pub fn new(p: &V) -> Self {
        let mut draft = p.clone();
        draft["ApiHost"] = V::Null;
        draft["ProtectedKey"] = V::Null;
        Self {
            draft,
            screens: desktop::screens(),
            host: s(&p["ApiHost"]).into(),
            has: !p["ProtectedKey"].is_null(),
            fonts: desktop::fonts().into_iter().collect(),
            ..Default::default()
        }
    }
    pub fn input(&mut self, win: &Window, k: &str, b: Box4, family: &str) {
        let val = match k {
            k if k.starts_with("part:") => crate::grid::part(&self.draft, &k[5..]).into(),
            k if k.starts_with("extra:") => crate::grid::arg(&self.draft, &k[6..]).into(),
            "event_name" => self.calendar.event_name.clone().unwrap_or_default(),
            "memo" | "new_memo" => self.calendar.begin_memo(k == "new_memo"),
            "host" => self.host.clone(),
            "key" => self.key.clone(),
            "query" => self.query.clone(),
            "AudioName" | "MusicDir" => s(&self.draft[k]).to_owned(),
            _ => self.draft[k].to_string(),
        };
        self.edit = Edit::open(win, b, k, &val, family)
    }
    pub fn commit(&mut self) -> Option<String> {
        let e = self.edit.take()?;
        let v = e.content();
        match e.key.as_str() {
            k if k.starts_with("part:") => crate::grid::set_part(&mut self.draft, &k[5..], &v),
            k if k.starts_with("extra:") => {
                self.draft["Grid"]["args"][&k[6..]] = json!(v.trim().trim_matches('"'))
            }
            "event_name" => self.calendar.event_name = Some(v.trim().into()),
            "memo" | "new_memo" => self.calendar.save_memo(v.trim()),
            "host" => self.host = v,
            "MusicDir" => self.draft["MusicDir"] = json!(v.trim().trim_matches('"')),
            k @ "AudioName" => self.draft[k] = json!(v.trim()),
            "key" => self.key = v,
            "query" => {
                if v != self.query {
                    self.places.clear()
                }
                self.query = v
            }
            k => {
                let (lo, hi, u) = bounds(k);
                if let Ok(a) = v.parse::<i64>() {
                    self.draft[k] = json!(a.clamp(lo, hi));
                    if !(lo..=hi).contains(&a) {
                        self.note = format!("已限制在 {lo}–{hi} {u}")
                    }
                }
            }
        }
        self.serial += 1;
        Some(e.key.clone())
    }
    pub fn msg(&self) -> V {
        json!({"options":self.draft,"host":self.host,"key":self.key,"query":self.query,"forget":self.forget,"serial":self.serial})
    }
    fn location(&mut self, i: usize) {
        let a = &self.results[i];
        if a.is_null() {
            return;
        }
        self.draft["City"] = a["name"].clone();
        for (dest, src) in [("Lat", "lat"), ("Lon", "lon")] {
            self.draft[dest] = a[src]
                .as_str()
                .and_then(|v| v.parse::<f64>().ok())
                .map(|x| json!(x))
                .unwrap_or(a[src].clone())
        }
        self.query = s(&a["name"]).into();
        self.note = "已选择地点，保存后生效".into()
    }
    pub fn reply(&mut self, v: V) -> bool {
        if v["serial"] != self.serial {
            return false;
        }
        if let Some(err) = v["error"].as_str() {
            self.note = err.into();
            return false;
        }
        let a = &v["value"];
        if v["type"] == "test" {
            self.note = format!(
                "连接成功   {} {}°C   {}  {}",
                s(&a["text"]),
                a["degrees"],
                s(&a["time"]),
                a["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(s)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            return false;
        }
        self.results = a.clone();
        self.places = a
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                ["name", "adm1", "adm2"]
                    .iter()
                    .map(|k| s(&p[k]))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .collect();
        if self.places.is_empty() {
            self.note = "未找到匹配地点".into()
        } else if self.places.len() == 1 {
            self.location(0);
            return true;
        } else {
            self.note = "请选择预报地点".into();
            self.popup = "places".into();
            self.offset = 0
        }
        false
    }
    pub fn wheel(&mut self, dy: f32) {
        if self.popup.starts_with("guide:") {
            return;
        }
        if self.popup.is_empty() {
            self.pos = (self.pos + dy).clamp(0., self.max)
        } else {
            let len = if self.popup == "fonts" {
                self.fonts.len()
            } else {
                self.places.len()
            };
            self.offset =
                ((self.offset as f32 + dy / 24.).round() as usize).min(len.saturating_sub(6))
        }
    }
    fn progress(&self) -> f32 {
        if self.draft["Motion"] != true {
            return 1.;
        }
        let Some((t, _, _)) = self.transition.as_ref() else {
            return 1.;
        };
        if self
            .transition
            .as_ref()
            .is_some_and(|(_, cmd, _)| cmd.starts_with("page_effect:"))
        {
            return (t.elapsed().as_secs_f32()
                * self.draft["Speed"].as_f64().unwrap_or(100.) as f32
                / 42.)
                .min(1.);
        }
        1. - (1.
            - (t.elapsed().as_secs_f32() * self.draft["Speed"].as_f64().unwrap_or(100.) as f32
                / 18.)
                .min(1.))
        .powi(3)
    }
    pub fn animating(&self) -> bool {
        self.transition.is_some()
    }
    pub fn action<'a>(&mut self, cmd: &'a str) -> &'a str {
        let (op, k) = cmd.split_once(':').unwrap_or((cmd, ""));
        let i = k.parse::<usize>().unwrap_or_default();
        match op {
            "guide" if guide::available(k) => {
                self.popup = cmd.into();
                return "";
            }
            "guide_body" => return "",
            "guide_close" => {
                self.popup.clear();
                return "";
            }
            "guide_weather" => {
                self.popup.clear();
                return self.action("details:Weather");
            }
            _ => {}
        }
        if !matches!(op, "preview" | "") {
            self.note.clear();
        }
        if matches!(op, "tab" | "toggle") {
            self.transition = Some((std::time::Instant::now(), cmd.into(), self.tab))
        }
        match op {
            "page_effect" if i < crate::grid::PAGE_EFFECTS.len() => {
                self.draft["PageEffect"] = json!(i);
                self.transition = Some((std::time::Instant::now(), cmd.into(), self.tab));
            }
            "section" => {
                self.section = i.min(2);
                if !self.pinned {
                    self.pos = 0.;
                }
                return "";
            }
            "launcher_columns" if i <= 6 => self.draft["LauncherColumns"] = json!(i),
            "cliptype" if i <= 3 => self.draft["ClipType"] = json!(i),
            "preset" => {
                if let Some((id, n)) = k.split_once(':')
                    && let Ok(ix) = n.parse::<usize>()
                    && let Some(&(_, spec)) = crate::components::quick::presets(id).get(ix)
                {
                    self.draft["Grid"]["args"][id] = json!(spec);
                }
            }
            "adapter" if k.len() <= 262 => self.draft["Grid"]["args"]["net"] = json!(k),
            "drive" if k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase() => {
                let mut drives: Vec<_> = crate::grid::arg(&self.draft, "disk")
                    .to_ascii_uppercase()
                    .chars()
                    .filter(char::is_ascii_uppercase)
                    .collect();
                let drive = k.as_bytes()[0] as char;
                if drives.contains(&drive) {
                    drives.retain(|d| *d != drive);
                } else {
                    drives.push(drive);
                }
                drives.sort_unstable();
                drives.dedup();
                if drives.is_empty() {
                    self.note = "至少选择一个盘符".into();
                    return "";
                }
                self.draft["Grid"]["args"]["disk"] = json!(
                    drives
                        .iter()
                        .map(char::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                );
            }
            "step" => {
                let Some((key, direction)) = k.rsplit_once(':') else {
                    return "";
                };
                let value = crate::grid::part(&self.draft, key);
                let delta = if direction == "up" { 1 } else { -1 };
                let new = if key.starts_with("work:") {
                    let time =
                        chrono::NaiveTime::parse_from_str(value, "%H:%M").unwrap_or_default();
                    (time + chrono::Duration::minutes(15 * delta))
                        .format("%H:%M")
                        .to_string()
                } else {
                    (value.parse::<i64>().unwrap_or(1) + delta)
                        .clamp(1, 480)
                        .to_string()
                };
                crate::grid::set_part(&mut self.draft, key, &new);
            }
            "details"
                if crate::grid::has(&self.draft, k)
                    && crate::components::get(k)
                        .and_then(|c| c.details())
                        .is_some() =>
            {
                self.tile = k.into();
                self.transition = None;
                self.tab = if k == "Weather" { 2 } else { 4 };
                self.section = 2;
                self.pos = 0.;
                return "";
            }
            "grid" => {
                crate::grid::change(&mut self.draft, k, &mut self.tile);
                if k.starts_with("add:") || k.starts_with("remove:") {
                    self.section = 0;
                    self.locate_tile = true;
                }
                if !self.pinned && k.starts_with("add") {
                    self.pos = 0.
                }
            }
            "tile" => {
                self.section = 0;
                self.tile = s(&crate::grid::ids(&self.draft)[i]).into();
                if !self.pinned {
                    self.pos = 0.;
                }
                return "";
            }
            "monitor" => {
                let len = self.screens.len();
                if len < 2 {
                    return "";
                }
                let current = self
                    .screens
                    .iter()
                    .position(|m| self.draft["Screen"] == m.id.as_str())
                    .unwrap_or(0);
                let index = (current + if k == "next" { 1 } else { len - 1 }) % len;
                self.draft["Screen"] = json!(self.screens[index].id);
                if self.draft["Anchor"] == "自由" {
                    self.draft["Anchor"] = json!("右上")
                }
            }
            "anchor" => {
                self.draft["Anchor"] = json!(k);
            }
            "home" => {
                self.draft["Screen"] = json!("");
                self.draft["Anchor"] = json!("右上");
                self.draft["OffsetX"] = json!(0);
                self.draft["OffsetY"] = json!(0);
            }
            "tab" => {
                self.locate_tile = i == 4 && !self.tile.is_empty();
                self.tab = i;
                self.pos = 0.;
                return "";
            }
            "add_countdown" | "next_countdown" => {
                let current = crate::grid::arg(&self.draft, "days").to_string();
                if !current.is_empty()
                    && (crate::grid::part(&self.draft, "days:0").is_empty()
                        || crate::grid::part(&self.draft, "days:1")
                            .parse::<chrono::NaiveDate>()
                            .is_err())
                {
                    self.note = "请先填写事件名称并选择日期".into();
                    return "";
                }
                if op == "add_countdown" {
                    if !current.is_empty()
                        && let Some(list) = self.draft["ExtraDays"].as_array_mut()
                    {
                        list.insert(0, json!(current));
                        self.draft["Grid"]["args"]["days"] = json!("");
                    }
                    self.note = "输入新事件名称，点击日期框选择日期".into();
                } else {
                    crate::grid::cycle_day(&mut self.draft, false);
                }
            }
            "clear_countdown" => crate::grid::cycle_day(&mut self.draft, true),
            "restore_layout" if crate::grid::can_restore_layout(&self.draft) => {
                crate::grid::restore_layout(&mut self.draft);
                self.tile = self.selected().to_owned();
                self.locate_tile = true;
                self.pos = 0.;
            }
            "toggle" => {
                if k.starts_with("Perf")
                    && self.draft[k] == true
                    && ["PerfCpu", "PerfMemory", "PerfGpu"]
                        .iter()
                        .filter(|&&key| self.draft[key] == true)
                        .count()
                        == 1
                {
                    self.note = "至少显示一项性能指标".into();
                    return "";
                }
                self.draft[k] = json!(self.draft[k] != true);
            }
            "theme" if i < THEMES.len() => self.draft["Theme"] = json!(i),
            "tone" => self.draft["Tone"] = json!(k),
            "dec" | "inc" => {
                let (lo, hi, _) = bounds(k);
                self.draft[k] = json!(
                    (self.draft[k].as_i64().unwrap_or(lo) + if op == "inc" { 1 } else { -1 })
                        .clamp(lo, hi)
                )
            }
            "fonts" | "places" => {
                self.popup = op.into();
                self.offset = if op == "fonts" {
                    self.fonts
                        .iter()
                        .position(|x| self.draft["Font"] == x.as_str())
                        .unwrap_or_default()
                        .saturating_sub(2)
                        .min(self.fonts.len().saturating_sub(6))
                } else {
                    0
                };
                return "";
            }
            "pick" => {
                if self.popup == "fonts" {
                    self.draft["Font"] = json!(self.fonts[i])
                } else {
                    self.location(i)
                }
                self.popup.clear()
            }
            "clear" => {
                self.forget = true;
                self.serial += 1;
                self.key.clear();
                self.host.clear();
                self.note = "保存后清除本机凭据，取消可保留".into();
                return "";
            }
            "test" | "search" => {
                self.serial += 1;
                self.note = "正在查询…".into();
                return cmd;
            }
            _ => return cmd,
        }
        "preview"
    }
}
mod render;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;
    #[test]
    fn countdown_settings_preserve_previous_entries() {
        let mut p = config::defaults();
        crate::grid::set_countdown(&mut p, "2030-01-01".parse().unwrap(), Some("元旦"));
        let mut f = Form::new(&p);
        f.action("add_countdown");
        crate::grid::set_part(&mut f.draft, "days:0", "旅行");
        crate::grid::set_part(&mut f.draft, "days:1", "20300601");
        let saved = config::draft(&p, &f.msg(), false).unwrap();
        assert_eq!(crate::grid::countdowns(&saved).len(), 2);
        f.action("next_countdown");
        assert_eq!(crate::grid::part(&f.draft, "days:0"), "元旦");
        f.action("clear_countdown");
        assert_eq!(crate::grid::part(&f.draft, "days:0"), "旅行");
        assert_eq!(crate::grid::countdowns(&p).len(), 1);
    }
    #[test]
    fn theme_roundtrip() {
        let p = config::defaults();
        let mut f = Form::new(&p);
        for i in 0..THEMES.len() {
            f.action(&format!("theme:{i}"));
            let draft = config::draft(&p, &f.msg(), false).unwrap();
            assert_eq!(draft["Theme"], i);
            assert_eq!(draft["Grid"], p["Grid"]);
        }
        assert_eq!(p["Theme"], 0);
    }
    #[test]
    fn component_controls_roundtrip() {
        let base = config::defaults();
        for component in crate::components::CATALOG {
            let mut f = Form::new(&base);
            let id = component.id;
            for &(key, _) in crate::components::quick::switches(id) {
                assert!(base[key].is_boolean(), "{key}");
                f.action(&format!("toggle:{key}"));
                let next = config::draft(&base, &f.msg(), false).unwrap();
                assert_ne!(next[key], base[key], "{key}");
                f.action(&format!("toggle:{key}"));
            }
            if let Some((key, _, _)) = crate::components::quick::number(id) {
                f.action(&format!("inc:{key}"));
                let next = config::draft(&base, &f.msg(), false).unwrap();
                assert_eq!(next[key], base[key].as_i64().unwrap() + 1);
            }
        }
        let mut f = Form::new(&base);
        f.action("step:focus:0:up");
        assert_eq!(crate::grid::arg(&f.draft, "focus"), "26/5");
        f.action("step:work:1:down");
        assert_eq!(crate::grid::arg(&f.draft, "work"), "09:00-17:45");
        f.action("drive:D");
        assert_eq!(crate::grid::arg(&f.draft, "disk"), "C,E");
    }
    #[test]
    fn memo_row_limits() {
        let p = config::defaults();
        let mut f = Form::new(&p);
        assert_eq!(f.draft["MemoRows"], 5);
        for (cmd, expected) in [("dec:MemoRows", 1), ("inc:MemoRows", 10)] {
            for _ in 0..12 {
                f.action(cmd);
            }
            let draft = config::draft(&p, &f.msg(), false).unwrap();
            assert_eq!(draft["MemoRows"], expected);
        }
        f.draft["MemoRows"] = json!(11);
        assert!(config::valid(&f.draft).is_err());
    }
    #[test]
    fn independent_transparency() {
        let mut f = Form::new(&config::defaults());
        f.action("inc:CalendarTransparency");
        assert_eq!(f.draft["Transparency"], 18);
        assert!(f.draft["CalendarTransparency"].as_u64().unwrap() > 18);
        assert_eq!(config::alpha(&f.draft["Transparency"]), 209);
        f.draft["CalendarTransparency"] = json!(76);
        assert!(config::valid(&f.draft).is_err());
    }
    #[test]
    fn selecting_components_preserves_layout() {
        let mut f = Form::new(&config::defaults());
        crate::grid::unify(&mut f.draft);
        f.action("tab:4");
        for id in crate::components::CATALOG.iter().map(|c| c.id) {
            f.action(&format!("grid:add:{id}"));
        }
        let before = crate::grid::ids(&f.draft).to_vec();
        for i in 0..before.len() {
            f.action(&format!("tile:{i}"));
            assert_eq!(crate::grid::ids(&f.draft), before);
        }
        for id in ["Weather", "Audio", "Media"] {
            f.action(&format!("details:{id}"));
            assert_eq!(f.tile, id);
            f.action("tab:4");
            assert!(f.locate_tile);
            assert_eq!(f.selected(), id);
        }
    }
    #[test]
    fn launcher_columns_are_saved_in_settings() {
        let p = config::defaults();
        let mut form = Form::new(&p);
        for n in [1, 3, 6, 0] {
            assert_eq!(form.action(&format!("launcher_columns:{n}")), "preview");
            assert_eq!(form.draft["LauncherColumns"], n);
            assert!(config::valid(&form.draft).is_ok());
        }
        form.action("launcher_columns:7");
        assert_eq!(form.draft["LauncherColumns"], 0);
    }
    #[test]
    fn local_draft() {
        let mut f = Form {
            draft: config::defaults(),
            ..Default::default()
        };
        for _ in 0..100 {
            f.action("inc:Scale");
        }
        assert_eq!(f.draft["Scale"], 160);
        crate::grid::unify(&mut f.draft);
        f.action("grid:remove:Audio");
        assert!(!crate::grid::has(&f.draft, "Audio"));
        f.action("tone:深色");
        assert_eq!(f.draft["Tone"], "深色");
    }
    #[test]
    fn stale_search_and_city_selection() {
        let mut f = Form {
            draft: config::defaults(),
            ..Default::default()
        };
        f.action("search");
        let mut res =
            json!({"serial":0,"type":"search","value":[{"name":"杭州","lat":"30","lon":"120"}]});
        assert!(!f.reply(res.clone()));
        res["serial"] = json!(1);
        assert!(f.reply(res));
        assert_eq!(config::coords(&f.draft), "30.00000,120.00000");
    }
}
