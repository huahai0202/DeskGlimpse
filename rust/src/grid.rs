mod editor;
mod layout;
use crate::{
    V, json,
    paint::*,
    ui::{button, s},
};
#[cfg(test)]
use editor::symbol;
pub use editor::{badge, editor, global_background, pin_inspector, scroll_to};
pub use layout::{
    BoardMotion, PAGE_EFFECTS, PageSlide, draw, init_pages, overview, page_preview, paginate, wheel,
};
#[cfg(test)]
use layout::{FOOTER, board_size, layout};

use crate::components::{self, CATALOG};
pub fn name(id: &str) -> &'static str {
    components::get(id).map_or("", |c| c.name)
}
pub fn defaults() -> V {
    json!({"slot":1,"sets":[
["Clock","Audio","Weather","Media","RecentMemos"],
["Clock","focus","RecentMemos","days","work"],
["Clock","perf","net"]
],"style":[{},{},{}],"single":[false,false,false],"args":{}})
}
pub fn slot(p: &V) -> usize {
    p["Grid"]["slot"].as_u64().unwrap_or(0).min(3) as usize
}
pub fn single_row(p: &V, w: f32) -> bool {
    w >= 264. && p["Grid"]["single"][index(p)] == true
}
pub fn active(p: &V) -> bool {
    slot(p) > 0
}
pub fn index(p: &V) -> usize {
    slot(p).saturating_sub(1)
}
pub fn ids(p: &V) -> &[V] {
    p["Grid"]["sets"][index(p)]
        .as_array()
        .map_or(&[], Vec::as_slice)
}
// Sorted offsets between pages. Equal offsets represent empty drop targets.
pub fn breaks(p: &V) -> Option<Vec<usize>> {
    let n = ids(p).len();
    if let Some(items) = p["Grid"]["breaks"].as_array() {
        let mut cuts: Vec<_> = items
            .iter()
            .take(CATALOG.len() - 1)
            .filter_map(V::as_u64)
            .map(|v| (v as usize).min(n))
            .collect();
        cuts.sort_unstable();
        return Some(cuts);
    }
    p["Grid"]["split"].as_u64().map(|cut| {
        if (cut as usize) < n {
            vec![cut as usize]
        } else {
            vec![]
        }
    })
}
fn set_breaks(p: &mut V, cuts: Vec<usize>) {
    p["Grid"]["breaks"] = json!(cuts);
    p["Grid"].as_object_mut().unwrap().remove("split");
}
pub fn edit_pages(p: &mut V, cmd: &str) {
    let mut cuts = breaks(p).unwrap_or_default();
    if cmd == "board:add" && cuts.len() + 1 < CATALOG.len() {
        cuts.push(ids(p).len());
    } else if let Some(i) = cmd
        .strip_prefix("board:delete:")
        .and_then(|s| s.parse::<usize>().ok())
        && !cuts.is_empty()
        && i <= cuts.len()
    {
        let start = if i == 0 { 0 } else { cuts[i - 1] };
        if start != cuts.get(i).copied().unwrap_or(ids(p).len()) {
            return;
        }
        cuts.remove(i.min(cuts.len() - 1));
    } else {
        return;
    }
    set_breaks(p, cuts);
}
#[cfg(test)]
fn boundary(p: &V) -> usize {
    breaks(p)
        .unwrap_or_default()
        .first()
        .copied()
        .unwrap_or(ids(p).len())
}
pub fn has(p: &V, k: &str) -> bool {
    active(p) && ids(p).iter().any(|v| v == k)
}
pub fn arg<'a>(p: &'a V, k: &str) -> &'a str {
    if k == "ping" && p["Grid"]["chatgptLatency"] == true {
        return "chatgpt.com";
    }
    p["Grid"]["args"][k]
        .as_str()
        .unwrap_or_else(|| components::get(k).map_or("", |v| v.default))
}
fn shift_breaks(cuts: &mut V, pos: usize) {
    if let Some(list) = cuts.as_array_mut() {
        for cut in list {
            shift_breaks(cut, pos);
        }
    } else if let Some(n) = cuts.as_u64()
        && n > pos as u64
    {
        *cuts = json!(n - 1);
    }
}
pub fn merge_sound(g: &mut V) {
    fn merge(items: &mut V) -> Option<usize> {
        let rows = items.as_array_mut()?;
        let pos = rows.iter().position(|id| id == "mic")?;
        if rows.iter().any(|id| id == "volume") {
            rows.remove(pos);
            Some(pos)
        } else {
            rows[pos] = json!("volume");
            None
        }
    }
    let active = g["slot"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
    if let Some(sets) = g.get_mut("sets").and_then(V::as_array_mut) {
        let mut removed = None;
        for (i, set) in sets.iter_mut().enumerate() {
            let pos = merge(set);
            if i == active {
                removed = pos;
            }
        }
        if let Some(pos) = removed {
            for key in ["breaks", "split"] {
                if let Some(cuts) = g.get_mut(key) {
                    shift_breaks(cuts, pos);
                }
            }
        }
    }
    if let Some(pos) = g.get_mut("previous").and_then(merge)
        && let Some(cuts) = g.get_mut("previousBreaks")
    {
        shift_breaks(cuts, pos);
    }
    if let Some(styles) = g.get_mut("style").and_then(V::as_array_mut) {
        for style in styles.iter_mut().filter_map(V::as_object_mut) {
            if let Some(old) = style.remove("mic") {
                style.entry("volume").or_insert(old);
            }
        }
    }
}
// Filter legacy layouts before validation, including the player-only restore list.
pub fn migrate(g: &mut V) {
    merge_sound(g);
    fn prune(items: &mut V) -> Vec<usize> {
        let mut removed = Vec::new();
        if let Some(items) = items.as_array_mut() {
            for i in (0..items.len()).rev() {
                if name(s(&items[i])).is_empty() {
                    items.remove(i);
                    removed.push(i);
                }
            }
            if items.is_empty() {
                items.push(json!("Clock"));
            }
        }
        removed
    }
    let active = g["slot"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
    let mut removed = Vec::new();
    if let Some(sets) = g.get_mut("sets").and_then(V::as_array_mut) {
        for (i, set) in sets.iter_mut().enumerate() {
            let positions = prune(set);
            if i == active {
                removed = positions;
            }
        }
    }
    for key in ["breaks", "split"] {
        if let Some(cuts) = g.get_mut(key) {
            for &pos in &removed {
                shift_breaks(cuts, pos);
            }
        }
    }
    if let Some(previous) = g.get_mut("previous") {
        let removed = prune(previous);
        if let Some(cuts) = g.get_mut("previousBreaks") {
            for pos in removed {
                shift_breaks(cuts, pos);
            }
        }
    }
    if let Some(args) = g.get_mut("args").and_then(V::as_object_mut) {
        args.retain(|k, _| !name(k).is_empty());
    }
    if let Some(styles) = g.get_mut("style").and_then(V::as_array_mut) {
        for style in styles.iter_mut().filter_map(V::as_object_mut) {
            style.retain(|k, _| !name(k).is_empty());
        }
    }
}
fn valid_items(items: &V) -> bool {
    items.as_array().is_some_and(|a| {
        !a.is_empty()
            && a.len() <= CATALOG.len()
            && a.iter()
                .enumerate()
                .all(|(i, k)| !name(s(k)).is_empty() && !a[..i].contains(k))
    })
}
pub fn valid(g: &V) -> bool {
    (g["previous"].is_null() || valid_items(&g["previous"]))
        && g["slot"].as_u64().is_some_and(|n| n <= 3)
        && g["args"].as_object().is_some_and(|a| {
            a.len() <= CATALOG.len()
                && a.values()
                    .all(|x| x.as_str().is_some_and(|s| s.chars().count() <= 262))
        })
        && ["sets", "style", "single"]
            .iter()
            .all(|k| g[*k].as_array().is_some_and(|a| a.len() == 3))
        && (0..3).all(|i| {
            g["single"][i].is_boolean()
                && g["style"][i]
                    .as_object()
                    .is_some_and(|m| m.values().all(V::is_object))
                && valid_items(&g["sets"][i])
        })
}
// Keep the active set in place so old installations retain their styles and ordering.
pub fn load_layout(p: &mut V, stored: &V) {
    let mut g = stored["Grid"].clone();
    migrate(&mut g);
    if valid(&g) && g["slot"] != 0 {
        p["Grid"] = g;
        return;
    }
    p["Grid"] = defaults();
    if !stored["Grid"].is_null() && stored["Grid"]["slot"] != 0 {
        return;
    }
    for id in ["Clock", "Weather", "Audio", "Media", "RecentMemos"] {
        p[id] = json!(stored[id] != false);
    }
    p["Grid"]["slot"] = json!(0);
    p["SwapDevices"] = stored["SwapDevices"].clone();
    let order = match s(&stored["Order"]) {
        "TMD" | "DTM" | "DMT" | "MTD" | "MDT" => s(&stored["Order"]),
        _ if stored["Reverse"] == true => "DTM",
        _ => "TDM",
    };
    p["Order"] = json!(order);
    unify(p);
}
pub fn unify(p: &mut V) {
    if !active(p) {
        let mut items = Vec::new();
        let devices = if p["SwapDevices"] == true {
            ["", "Audio"]
        } else {
            ["Audio", ""]
        };
        let mut add = |id: &str| {
            if !id.is_empty() && p[id] == true {
                items.push(json!(id))
            }
        };
        let order = s(&p["Order"]);
        let mut groups = order.chars().peekable();
        while let Some(g) = groups.next() {
            if g == 'M' {
                add("Media");
                continue;
            }
            if groups.peek().is_some_and(|k| *k != 'M') {
                groups.next();
                for (t, d) in ["Clock", "Weather"].into_iter().zip(devices) {
                    for id in if g == 'T' { [t, d] } else { [d, t] } {
                        add(id);
                    }
                }
            } else {
                for id in if g == 'T' {
                    ["Clock", "Weather"]
                } else {
                    devices
                } {
                    add(id);
                }
            }
        }
        add("RecentMemos");
        if items.is_empty() {
            items.push(json!("Clock"));
        }
        p["Grid"]["sets"][0] = json!(items);
        p["Grid"]["style"][0] = json!({});
        p["Grid"]["single"][0] = json!(false);
        p["Grid"]["slot"] = json!(1);
    }
    p["Grid"].as_object_mut().unwrap().remove("auto");
    // Legacy flags are input to migration only. Grid is the sole enablement state.
    for key in [
        "Clock",
        "Weather",
        "Audio",
        "Pad",
        "PadName",
        "PadSeconds",
        "ShowMode",
        "Media",
        "RecentMemos",
        "SwapDevices",
        "Order",
        "Reverse",
    ] {
        p.as_object_mut().unwrap().remove(key);
    }
}
pub fn can_restore_layout(p: &V) -> bool {
    active(p) && ids(p).len() == 1 && p["Grid"]["previous"].is_array()
}
// Keep the way back for profiles saved in the old single-component mode.
pub fn restore_layout(p: &mut V) {
    if !can_restore_layout(p) {
        return;
    }
    let i = index(p);
    p["Grid"]["sets"][i] = p["Grid"]["previous"].take();
    p["Grid"]["split"] = p["Grid"]["previousSplit"].take();
    p["Grid"]["breaks"] = p["Grid"]["previousBreaks"].take();
}
const COLORS: [u32; 6] = [
    0, 0xff87d9ff, 0xffc4afff, 0xffffb292, 0xffffdb81, 0xff92e4cd,
];
const BACKGROUNDS: [u32; 6] = [
    0xff101722, 0xff244c70, 0xff514177, 0xff773e50, 0xff75512d, 0xff205957,
];
const GLOBAL: &str = "*";
fn background(p: &V, id: &str) -> u32 {
    let a = style(p, id, "bgOpacity") as u32;
    (BACKGROUNDS[style(p, id, "bgColor")] & 0xffffff) | (((a * 255 + 5) / 10) << 24)
}
pub fn style(p: &V, id: &str, k: &str) -> usize {
    let n = p["Grid"]["style"][index(p)][id][k]
        .as_u64()
        .or_else(|| match k {
            "bgOpacity" | "bgColor" => p["Grid"]["background"][k].as_u64(),
            _ => None,
        })
        .map(|n| n as usize);
    match k {
        "span" => n.unwrap_or(components::get(id).is_some_and(|c| c.wide) as usize) % 2,
        "size" => n.unwrap_or(1) % 3,
        "bgColor" => n.unwrap_or(0) % BACKGROUNDS.len(),
        "bgOpacity" => n.unwrap_or(0).min(10),
        "color" => n.unwrap_or(0) % COLORS.len(),
        _ => n.unwrap_or(0) % 5,
    }
}
pub fn change(p: &mut V, cmd: &str, sel: &mut String) {
    let (op, id) = cmd.split_once(':').unwrap_or((cmd, ""));
    let i = index(p);
    match op {
        "quick" => {
            if let Some((key, n)) = id.split_once(':')
                && let Ok(j) = n.parse::<usize>()
                && j < choices(key).len()
                && let Some(component) = components::get(key)
            {
                component.select(p, j);
            }
        }
        "applyBackground" => {
            // Keep order, size, foreground and all other per-component preferences.
            if let Some(styles) = p["Grid"]["style"][i].as_object_mut() {
                for item in styles.values_mut().filter_map(V::as_object_mut) {
                    item.remove("bgColor");
                    item.remove("bgOpacity");
                }
            }
        }
        "reset" if has(p, id) => {
            let single = p["Grid"]["single"][i] == true;
            let item = &mut p["Grid"]["style"][i][id];
            *item = if single && item["span"].is_number() {
                json!({"span": item["span"]})
            } else {
                json!({})
            };
        }
        "columns" => {
            p["Grid"]["single"][i] = json!(if id.is_empty() {
                p["Grid"]["single"][i] != true
            } else {
                id == "0"
            })
        }
        "add" if !has(p, id) && !name(id).is_empty() => {
            if let Some(cuts) = breaks(p) {
                set_breaks(p, cuts);
            }
            p["Grid"]["sets"][i].as_array_mut().unwrap().push(json!(id));
            *sel = id.into()
        }
        "remove" if ids(p).len() > 1 => {
            if let Some(mut cuts) = breaks(p)
                && let Some(pos) = ids(p).iter().position(|k| k == id)
            {
                for n in &mut cuts {
                    if pos < *n {
                        *n -= 1;
                    }
                }
                set_breaks(p, cuts);
            }
            p["Grid"]["sets"][i]
                .as_array_mut()
                .unwrap()
                .retain(|k| k != id);
            sel.clear()
        }
        "size" | "span" | "color" | "opacity" | "bgColor" | "bgOpacity" => {
            let (id, choice) = id.split_once(':').unwrap_or((id, ""));
            let n = style(p, id, op);
            let max = match op {
                "size" => 3,
                "span" => 2,
                "color" => COLORS.len(),
                "bgColor" => BACKGROUNDS.len(),
                "bgOpacity" => 11,
                _ => 5,
            };
            let bg = matches!(op, "bgColor" | "bgOpacity");
            let color = style(p, id, "bgColor");
            let opacity = style(p, id, "bgOpacity");
            let target = if id == GLOBAL && bg {
                &mut p["Grid"]["background"]
            } else if has(p, id) {
                &mut p["Grid"]["style"][i][id]
            } else {
                return;
            };
            if bg {
                target["bgColor"] = json!(color);
                target["bgOpacity"] = json!(if op == "bgColor" && opacity == 0 {
                    5
                } else {
                    opacity
                });
            }
            target[op] = json!(
                choice
                    .parse::<usize>()
                    .ok()
                    .filter(|v| *v < max)
                    .unwrap_or((n + 1) % max)
            )
        }
        "up" | "down" => {
            if let Some(j) = ids(p).iter().position(|k| k == id) {
                let to = if op == "up" {
                    j.saturating_sub(1)
                } else {
                    (j + 1).min(ids(p).len() - 1)
                };
                swap(p, j, to)
            }
        }
        _ => {}
    }
}
pub fn swap(p: &mut V, a: usize, b: usize) {
    let i = index(p);
    if a < ids(p).len() && b < ids(p).len() {
        p["Grid"]["sets"][i].as_array_mut().unwrap().swap(a, b)
    }
}

// Segoe Fluent Icons is installed with Windows 11. The same glyph and tint
// identify a module in the layout, the inspector and the library.
fn fields(id: &str) -> &'static [&'static str] {
    components::get(id).map_or(&[], |c| c.fields)
}
fn parts<'a>(p: &'a V, id: &str) -> [&'a str; 2] {
    let raw = arg(p, id);
    let (a, b) = match id {
        "focus" => raw.split_once('/'),
        "work" => raw.split_once('-'),
        "days" => raw.rsplit_once(' '),
        _ => None,
    }
    .unwrap_or((raw, ""));
    [a.trim(), b.trim()]
}
pub fn part<'a>(p: &'a V, key: &str) -> &'a str {
    let (id, n) = key.split_once(':').unwrap_or((key, "0"));
    parts(p, id)[usize::from(n == "1")]
}
fn time_value(v: &str) -> Option<String> {
    let v = v.replace('：', ":");
    let t = if v.len() == 4 && v.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}:{}", &v[..2], &v[2..])
    } else {
        v
    };
    chrono::NaiveTime::parse_from_str(&t, "%H:%M")
        .ok()
        .map(|t| t.format("%H:%M").to_string())
}
pub fn set_part(p: &mut V, key: &str, input: &str) {
    let Some((id, n)) = key.split_once(':') else {
        return;
    };
    let v = input.trim();
    let mut pair = parts(p, id).map(str::to_owned);
    let i = usize::from(n == "1");
    pair[i] = match id {
        "work" => time_value(v).unwrap_or_else(|| v.replace('-', "")),
        "days" if i == 1 => {
            let compact = v.replace(' ', "").replace(['/', '.'], "-");
            chrono::NaiveDate::parse_from_str(
                &compact,
                if compact.contains('-') {
                    "%Y-%m-%d"
                } else {
                    "%Y%m%d"
                },
            )
            .map(|t| t.to_string())
            .unwrap_or(compact)
        }
        _ => v.to_owned(),
    };
    let value = match id {
        "focus" => pair.join("/"),
        "work" => pair.join("-"),
        "days" if pair.iter().all(String::is_empty) => String::new(),
        "days" => pair.join(" "),
        "sit" => pair[0].clone(),
        _ => return,
    };
    p["Grid"]["args"][id] = json!(value);
}
// Treat clearing either existing field as removal only at save time, never during typing.
pub fn clear_blank_countdown(p: &mut V, old: &V) {
    let [name, day] = parts(p, "days");
    let [old_name, old_day] = parts(old, "days");
    if !old_name.is_empty()
        && !old_day.is_empty()
        && ((name.is_empty() && day == old_day) || (day.is_empty() && name == old_name))
    {
        cycle_day(p, true);
    }
}
pub fn validate_fields(p: &V, old: &V) -> Result<(), &'static str> {
    if has(p, "days")
        && (arg(p, "days") != arg(old, "days")
            || p["ExtraDays"] != old["ExtraDays"]
            || p["AnnualEvent"] != old["AnnualEvent"])
    {
        let mut seen = std::collections::HashSet::new();
        if countdowns(p).iter().any(|(date, _)| !seen.insert(*date)) {
            return Err("此日期已有倒数日，请切换到该事件编辑或选择其他日期");
        }
    }
    for id in ["focus", "sit", "work", "days"] {
        if !has(p, id) || (has(old, id) && arg(p, id) == arg(old, id)) {
            continue;
        }
        let [a, b] = parts(p, id);
        let minutes = |v: &str| v.parse::<u32>().is_ok_and(|n| (1..=480).contains(&n));
        match id {
            "focus" if !minutes(a) || !minutes(b) => return Err("专注和休息时间请填 1–480 分钟"),
            "sit" if !minutes(a) => return Err("久坐提醒请填 1–480 分钟"),
            "work" if time_value(a).is_none() || time_value(b).is_none() => {
                return Err("上下班时间请用 24 小时制，如 08:30");
            }
            "work" if time_value(a) == time_value(b) => return Err("上下班时间不能相同"),
            "days"
                if !(a.is_empty() && b.is_empty())
                    && (a.is_empty() || b.parse::<chrono::NaiveDate>().is_err()) =>
            {
                return Err("请填写事件名称及有效日期，如 2027-05-01");
            }
            _ => {}
        }
    }
    Ok(())
}
fn choices(id: &str) -> &'static [&'static str] {
    components::get(id).map_or(&[], |c| c.choices)
}
// The editable event stays in the legacy field so older settings remain readable.
pub fn countdowns(p: &V) -> Vec<(chrono::NaiveDate, String)> {
    let today = chrono::Local::now().date_naive();
    std::iter::once(arg(p, "days"))
        .chain(
            p["ExtraDays"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(V::as_str),
        )
        .filter_map(|s| {
            let (title, raw) = s.rsplit_once(' ')?;
            let date = raw.parse().ok()?;
            let d = if p["AnnualEvent"] == true {
                crate::sources::annual_date(date, today)
            } else {
                date
            };
            (!title.trim().is_empty()).then(|| (d, title.trim().to_string()))
        })
        .collect()
}

pub fn cycle_day(p: &mut V, remove: bool) {
    let current = arg(p, "days").to_string();
    let mut others = p["ExtraDays"].as_array().cloned().unwrap_or_default();
    if !remove && !current.trim().is_empty() {
        others.push(json!(current));
    }
    p["Grid"]["args"]["days"] = if others.is_empty() {
        json!("")
    } else {
        others.remove(0)
    };
    p["ExtraDays"] = json!(others);
}

pub fn set_countdown(p: &mut V, date: chrono::NaiveDate, title: Option<&str>) {
    let valid_primary = part(p, "days:1").parse::<chrono::NaiveDate>().is_ok();
    let mut other = p["ExtraDays"].as_array().cloned().unwrap_or_default();
    let primary = arg(p, "days").to_owned();
    let today = chrono::Local::now().date_naive();
    let same = |spec: &str| {
        spec.rsplit_once(' ')
            .and_then(|(_, s)| s.parse().ok())
            .is_some_and(|d| {
                d == date
                    || p["AnnualEvent"] == true && crate::sources::annual_date(d, today) == date
            })
    };
    let selected = same(&primary);
    other.retain(|s| !same(s.as_str().unwrap_or_default()));
    if let Some(title) = title {
        if !has(p, "days") {
            change(p, "add:days", &mut String::new());
        }
        if !selected && valid_primary {
            other.push(json!(primary));
        }
        p["Grid"]["args"]["days"] = json!(format!("{} {date}", title.trim()));
    } else if selected {
        p["Grid"]["args"]["days"] = if other.is_empty() {
            json!("")
        } else {
            other.remove(0)
        };
    }
    p["ExtraDays"] = json!(other);
}

pub fn insert_at(p: &mut V, source: &str, target: &str, after: bool) -> bool {
    let list = ids(p);
    let (Some(from), Some(to)) = (
        list.iter().position(|k| k == source),
        list.iter().position(|k| k == target),
    ) else {
        return false;
    };
    if from == to {
        return false;
    }
    let dest = to + usize::from(after) - usize::from(from < to);
    let page = breaks(p)
        .unwrap_or_default()
        .partition_point(|&cut| cut <= to);
    relocate(p, from, dest, page)
}
fn append_to_page(p: &mut V, id: &str, page: usize) -> bool {
    let Some(from) = ids(p).iter().position(|v| v == id) else {
        return false;
    };
    let cuts = breaks(p).unwrap_or_default();
    if page > cuts.len() {
        return false;
    }
    let end = cuts.get(page).copied().unwrap_or(ids(p).len());
    relocate(p, from, end - usize::from(from < end), page)
}
fn relocate(p: &mut V, from: usize, dest: usize, page: usize) -> bool {
    let mut cuts = breaks(p).unwrap_or_default();
    let old = cuts.partition_point(|&n| n <= from);
    if old == page && from == dest {
        return false;
    }
    if old != page {
        for (i, n) in cuts.iter_mut().enumerate() {
            *n = *n - usize::from(old <= i) + usize::from(page <= i);
        }
        set_breaks(p, cuts);
    }
    let i = index(p);
    let items = p["Grid"]["sets"][i].as_array_mut().unwrap();
    let value = items.remove(from);
    items.insert(dest, value);
    true
}

#[cfg(test)]
mod tests;
