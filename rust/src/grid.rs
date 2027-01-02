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
["Clock","Audio","Weather","Pad","Media","RecentMemos"],
["Clock","focus","RecentMemos","days","work"],
["Clock","perf","net","Pad"]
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
    fn shift(cuts: &mut V, pos: usize) {
        if let Some(list) = cuts.as_array_mut() {
            for cut in list {
                shift(cut, pos);
            }
        } else if let Some(n) = cuts.as_u64()
            && n > pos as u64
        {
            *cuts = json!(n - 1);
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
                    shift(cuts, pos);
                }
            }
        }
    }
    if let Some(pos) = g.get_mut("previous").and_then(merge)
        && let Some(cuts) = g.get_mut("previousBreaks")
    {
        shift(cuts, pos);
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
    fn prune(items: &mut V) {
        if let Some(items) = items.as_array_mut() {
            items.retain(|v| !name(s(v)).is_empty());
            if items.is_empty() {
                items.push(json!("Clock"));
            }
        }
    }
    if let Some(sets) = g.get_mut("sets").and_then(V::as_array_mut) {
        for set in sets {
            prune(set);
        }
    }
    if let Some(previous) = g.get_mut("previous") {
        prune(previous);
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
    for id in ["Clock", "Weather", "Audio", "Pad", "Media", "RecentMemos"] {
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
            ["Pad", "Audio"]
        } else {
            ["Audio", "Pad"]
        };
        let mut add = |id: &str| {
            if p[id] == true {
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
        "Media",
        "RecentMemos",
        "SwapDevices",
        "Order",
        "Reverse",
    ] {
        p.as_object_mut().unwrap().remove(key);
    }
}
pub fn solo(p: &mut V, id: &str) {
    if !active(p) || name(id).is_empty() {
        return;
    }
    let i = index(p);
    if ids(p).len() == 1 && has(p, id) {
        if !p["Grid"]["previous"].is_array() {
            return;
        }
        p["Grid"]["sets"][i] = p["Grid"]["previous"].take();
        p["Grid"]["split"] = p["Grid"]["previousSplit"].take();
        p["Grid"]["breaks"] = p["Grid"]["previousBreaks"].take();
    } else {
        p["Grid"]["previousSplit"] = p["Grid"]["split"].take();
        p["Grid"]["previousBreaks"] = p["Grid"]["breaks"].take();
        p["Grid"]["breaks"] = json!([]);
        p["Grid"]["previous"] = p["Grid"]["sets"][i].take();
        p["Grid"]["sets"][i] = json!([id]);
    }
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
    (BACKGROUNDS[style(p, id, "bgColor")] & 0xffffff) | ((a * 255 + 5) / 10 << 24)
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
            {
                if let Some(component) = components::get(key) {
                    component.select(p, j);
                }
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
        "reset" if has(p, id) => p["Grid"]["style"][i][id] = json!({}),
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

// Use the same page breaks as the desktop. Scale the entire board to fit the work area.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, form::Form};
    #[test]
    fn legacy_migration_is_idempotent_and_preserves_registered_state() {
        for order in ["TDM", "TMD", "DTM", "DMT", "MTD", "MDT"] {
            let mut p = config::defaults();
            load_layout(&mut p, &json!({"Order":order,"Audio":false,"Clock":true}));
            assert!(valid(&p["Grid"]));
            assert!(!has(&p, "Audio") && has(&p, "Clock"));
            assert!(p.get("Audio").is_none());
            let saved = p.clone();
            load_layout(&mut p, &saved);
            assert_eq!(p, saved);
        }
        let mut p = config::defaults();
        let mut stored = p.clone();
        stored["Grid"]["sets"][0] = json!(["net", "hotspot", "Audio", "Weather"]);
        stored["Grid"]["args"]["focus"] = json!("37/9");
        stored["Grid"]["style"][0]["Audio"] = json!({"size":2});
        stored["Audio"] = json!(false);
        load_layout(&mut p, &stored);
        assert_eq!(p["Grid"], stored["Grid"]);
        assert!(has(&p, "Audio"));
    }
    #[test]
    fn all_components_have_a_standalone_layout() {
        let mut p = config::defaults();
        for c in CATALOG {
            p["Grid"]["sets"][0] = json!([c.id]);
            for size in 0..3 {
                p["Grid"]["style"][0][c.id]["size"] = json!(size);
                let d = json!({"o":p});
                let (width, pages) = layout(&d);
                assert_eq!(pages[0].tiles.len(), 1, "{}", c.id);
                let t = &pages[0].tiles[0];
                assert!(t.x >= -0.001 && t.x + t.w * t.z <= width + 0.001 && t.h > 0.);
            }
        }
    }
    #[test]
    fn calendar_countdown_reuses_one_tile_and_preserves_order() {
        let mut p = config::defaults();
        unify(&mut p);
        let date = chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap();
        set_countdown(&mut p, date, Some(" 初期 答辩 "));
        assert_eq!(parts(&p, "days"), ["初期 答辩", "2027-01-04"]);
        assert!(has(&p, "days"));
        let initial = p.clone();
        let order = ids(&initial);
        set_countdown(&mut p, date, Some("发布"));
        assert_eq!(ids(&p), order);
        set_countdown(&mut p, date, None);
        assert_eq!(arg(&p, "days"), "");
        assert_eq!(ids(&p), order);
    }
    #[test]
    fn independent_countdown_dates() {
        let mut p = config::defaults();
        let a = "2030-01-01".parse().unwrap();
        let b = "2030-12-31".parse().unwrap();
        set_countdown(&mut p, a, Some("元旦"));
        set_countdown(&mut p, b, Some("年末"));
        assert_eq!(countdowns(&p).len(), 2);
        cycle_day(&mut p, false);
        assert_eq!(countdowns(&p)[0].0, a);
        set_countdown(&mut p, b, Some("跨年"));
        set_countdown(&mut p, a, None);
        assert_eq!(countdowns(&p), vec![(b, "跨年".into())]);
    }
    #[test]
    fn module_badges_are_distinct() {
        let mut glyphs = std::collections::HashSet::new();
        for id in CATALOG.iter().map(|c| c.id) {
            let glyph = symbol(id);
            assert_ne!(glyph, symbol(""), "{id}");
            assert!(glyphs.insert(glyph), "{id}");
        }
    }
    #[test]
    fn inspector_choices_are_idempotent() {
        let mut f = Form::new(&config::defaults());
        unify(&mut f.draft);
        for cmd in [
            "grid:columns:0",
            "grid:span:Clock:1",
            "grid:size:Clock:2",
            "grid:color:Clock:4",
            "grid:opacity:Clock:3",
        ] {
            f.action(cmd);
            f.action(cmd);
        }
        assert_eq!(f.draft["Grid"]["single"][0], true);
        for (key, n) in [("span", 1), ("size", 2), ("color", 4), ("opacity", 3)] {
            assert_eq!(style(&f.draft, "Clock", key), n);
        }
        f.action("grid:reset:Clock");
        assert_eq!(style(&f.draft, "Clock", "color"), 0);
    }
    #[test]
    fn background_is_independent_and_resets_without_changing_neighbors() {
        let mut f = Form::new(&config::defaults());
        unify(&mut f.draft);
        f.action("grid:bgColor:Clock:3");
        f.action("grid:bgOpacity:Clock:8");
        f.action("grid:opacity:Clock:2");
        assert_eq!(background(&f.draft, "Clock"), 0xcc773e50);
        assert_eq!(background(&f.draft, "Audio") >> 24, 0);
        let d = json!({"o":f.draft});
        let (_, pages) = layout(&d);
        let clock = &pages[0].tiles[0];
        assert!((clock.w * clock.z - 220.).abs() < 0.01);
        f.action("grid:bgOpacity:Clock:0");
        assert_eq!(background(&f.draft, "Clock") >> 24, 0);
        assert_eq!(style(&f.draft, "Clock", "opacity"), 2);
        f.action("grid:reset:Clock");
        assert_eq!(style(&f.draft, "Clock", "bgColor"), 0);
        assert_eq!(style(&f.draft, "Clock", "opacity"), 0);
    }
    #[test]
    fn global_background_inherits_and_only_explicit_apply_replaces_overrides() {
        let original = config::defaults();
        let mut f = Form::new(&original);
        unify(&mut f.draft);
        f.action("grid:size:Clock:2");
        f.action("grid:color:Clock:3");
        f.action("grid:bgColor:Clock:1");
        f.action("grid:bgOpacity:Audio:0");
        f.action("grid:bgColor:*:5");
        f.action("grid:bgOpacity:*:8");
        assert_eq!(background(&f.draft, "Clock"), 0x80244c70);
        assert_eq!(background(&f.draft, "Audio") >> 24, 0);
        f.action("grid:add:net");
        assert_eq!(background(&f.draft, "net"), 0xcc205957);
        let order = ids(&f.draft).to_vec();
        f.action("grid:applyBackground");
        let saved = config::draft(&original, &f.msg(), false).unwrap();
        for component in CATALOG {
            assert_eq!(background(&saved, component.id), 0xcc205957);
        }
        assert_eq!(style(&saved, "Clock", "size"), 2);
        assert_eq!(style(&saved, "Clock", "color"), 3);
        assert_eq!(ids(&saved), order);
        f.action("grid:bgOpacity:Clock:0");
        assert_eq!(background(&f.draft, "Clock") >> 24, 0);
        f.action("grid:reset:Clock");
        assert_eq!(background(&f.draft, "Clock"), 0xcc205957);
        f.action("grid:bgOpacity:*:0");
        assert_eq!(background(&f.draft, "Clock") >> 24, 0);
    }
    #[test]
    fn catalog_roundtrip_and_no_duplicates() {
        let p = config::defaults();
        let mut f = Form::new(&p);
        unify(&mut f.draft);
        for k in CATALOG.iter().map(|c| c.id) {
            f.action(&format!("grid:add:{k}"));
            assert_eq!(background(&f.draft, k) >> 24, 0);
            f.action(&format!("grid:bgColor:{k}:5"));
            assert_eq!(background(&f.draft, k), 0x80205957);
            f.action(&format!("grid:bgOpacity:{k}:10"));
            f.action(&format!("grid:opacity:{k}"));
            assert_eq!(background(&f.draft, k), 0xff205957);
            f.action(&format!("grid:span:{k}"));
        }
        assert_eq!(ids(&f.draft).len(), CATALOG.len());
        let saved = config::draft(&p, &f.msg(), false).unwrap();
        assert_eq!(saved["Grid"], f.draft["Grid"]);
        assert!(serde_json::to_vec(&saved).unwrap().len() < 65536);
        for k in CATALOG.iter().map(|c| c.id) {
            f.action(&format!("grid:remove:{k}"));
        }
        assert_eq!(ids(&f.draft).len(), 1);
        assert!(config::valid(&f.draft).is_ok());
    }
    #[test]
    fn preserve_current_layout_and_solo() {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(3);
        p["Grid"]["auto"] = json!(true);
        let original = ids(&p).to_vec();
        unify(&mut p);
        assert_eq!(original, ids(&p));
        assert!(!has(&p, "Weather"));
        assert!(p["Grid"]["auto"].is_null());
        solo(&mut p, "Media");
        assert_eq!(ids(&p), &[json!("Media")]);
        solo(&mut p, "Media");
        assert_eq!(ids(&p), original);
        unify(&mut p);
        assert_eq!(ids(&p), original);
    }
    #[test]
    fn migrate_old_switches() {
        let mut p = config::defaults();
        load_layout(&mut p, &json!({"SwapDevices":true,"Media":false}));
        assert!(p.get("Media").is_none());
        assert_eq!(
            p["Grid"]["sets"][0],
            json!(["Clock", "Pad", "Weather", "Audio", "RecentMemos"])
        );
    }
    #[test]
    fn quick_settings_and_reveal() {
        let mut p = config::defaults();
        unify(&mut p);
        let mut sel = String::new();
        set_part(&mut p, "focus:0", "37");
        set_part(&mut p, "focus:1", "8");
        for cmd in ["add:focus", "quick:Media:2", "reset:focus"] {
            change(&mut p, cmd, &mut sel);
        }
        assert_eq!(arg(&p, "focus"), "37/8");
        assert_eq!(p["Lyrics"], true);
        assert_eq!(p["TwoLines"], true);
        let mut d = json!({"o":p,"reveal":"focus"});
        assert_eq!(paginate(&mut d, 130., 0), 2);
    }
    #[test]
    fn two_pages_ignore_capacity_and_keep_hidden_tiles() {
        let mut p = config::defaults();
        p["Grid"]["sets"][0] = json!(["Clock", "Pad", "Media", "net"]);
        p["Grid"]["split"] = json!(4);
        let mut sel = String::new();
        edit_pages(&mut p, "board:add");
        assert!(append_to_page(&mut p, "net", 1));
        assert_eq!(boundary(&p), 3);
        assert!(insert_at(&mut p, "Pad", "net", false));
        assert_eq!(boundary(&p), 2);
        for height in [130., 1800.] {
            for title in ["", "live"] {
                let mut d = json!({"o":p,"media":{"title":title},"reveal":"Pad"});
                assert_eq!(paginate(&mut d, height, 0), 1);
                let (_, pages) = layout(&d);
                assert_eq!(pages.len(), 2);
                assert_eq!(pages[1].tiles[0].id, "Pad");
                let pad = &pages[1].tiles[0];
                assert_eq!(pad.x, (220. - pad.w * pad.z) / 2.);
            }
        }
        let mut saved = config::defaults();
        load_layout(&mut saved, &p);
        assert_eq!(saved["Grid"], p["Grid"]);
        solo(&mut saved, "net");
        solo(&mut saved, "net");
        assert_eq!(boundary(&saved), 2);
        change(&mut saved, "remove:Clock", &mut sel);
        assert_eq!(boundary(&saved), 1);
        assert!(append_to_page(&mut saved, "Media", 1));
        assert_eq!(boundary(&saved), 0);
        assert!(append_to_page(&mut saved, "Pad", 0));
        assert_eq!(boundary(&saved), 1);
        assert_eq!(ids(&saved)[0], "Pad");
    }
    #[test]
    fn board_can_receive_drops_on_an_empty_second_page() {
        let mut p = config::defaults();
        let state = json!({"o":p});
        init_pages(&mut p, &state);
        assert_eq!(layout(&json!({"o":p,"organize":true})).1.len(), 1);
        edit_pages(&mut p, "board:add");
        let d = json!({"o":p,"organize":true});
        assert_eq!(layout(&d).1.len(), 2);
        let last = ids(&p).last().unwrap().as_str().unwrap().to_owned();
        assert!(append_to_page(&mut p, &last, 1));
        assert_eq!(boundary(&p), ids(&p).len() - 1);
        assert!(append_to_page(&mut p, &last, 0));
        assert_eq!(boundary(&p), ids(&p).len());
    }
    #[test]
    fn multiple_pages_round_trip_and_delete_only_empty() {
        let mut p = config::defaults();
        p["Grid"]["split"] = json!(2);
        edit_pages(&mut p, "board:add");
        edit_pages(&mut p, "board:add");
        assert!(append_to_page(&mut p, "Clock", 3));
        assert_eq!(breaks(&p).unwrap(), [1, 5, 5]);
        let d = json!({"o":p,"organize":true});
        let (_, pages) = layout(&d);
        assert_eq!(pages.len(), 4);
        assert!(pages[2].tiles.is_empty());
        assert_eq!(pages[3].tiles[0].id, "Clock");
        edit_pages(&mut p, "board:delete:0");
        assert_eq!(breaks(&p).unwrap(), [1, 5, 5]);
        edit_pages(&mut p, "board:delete:2");
        let mut saved = config::defaults();
        load_layout(&mut saved, &p);
        assert_eq!(breaks(&saved).unwrap(), [1, 5]);
        assert!(insert_at(&mut saved, "Clock", "Audio", false));
        assert_eq!(breaks(&saved).unwrap(), [2, 6]);
    }
    #[test]
    fn board_retarget_is_continuous() {
        let now = std::time::Instant::now();
        let mut state = BoardMotion::default();
        let a = [0., 0., 200., 80.];
        let b = [400., 120., 220., 80.];
        assert_eq!(state.position("Clock", a, now, 1.), a);
        assert_eq!(state.position("Clock", b, now, 1.), a);
        let mid = now + std::time::Duration::from_millis(80);
        let pos = state.position("Clock", b, mid, 1.);
        assert!(pos[0] > 0. && pos[0] < 400.);
        let next = state.position("Clock", a, mid, 1.);
        assert!((next[0] - pos[0]).abs() < 0.001);
        assert_eq!(
            state.position("Clock", a, mid + std::time::Duration::from_millis(200), 1.),
            a
        );
        assert_eq!(state.position("Clock", b, mid, 0.), b);
    }
    #[test]
    fn board_insertion_and_fit() {
        let mut p = config::defaults();
        unify(&mut p);
        p["Grid"]["sets"][0] = json!(["Clock", "Media", "Weather", "Pad", "RecentMemos"]);
        assert!(insert_at(&mut p, "Clock", "Pad", true));
        assert_eq!(
            p["Grid"]["sets"][0],
            json!(["Media", "Weather", "Pad", "Clock", "RecentMemos"])
        );
        assert!(insert_at(&mut p, "Clock", "Media", false));
        assert!(!insert_at(&mut p, "Media", "Media", true));
        assert!(!insert_at(&mut p, "Pad", "bad", false));
        let d = json!({"o":p,"organize":true,"pageHeight":100});
        let (_, pages) = layout(&d);
        assert_eq!(
            pages
                .iter()
                .flat_map(|p| p.tiles.iter().map(|t| t.id))
                .collect::<Vec<_>>(),
            vec!["Clock", "Media", "Weather", "Pad", "RecentMemos"]
        );
        for n in 1..=CATALOG.len() {
            let (cols, z) = board_size(n, 1280., 660., 512., 638.);
            assert!(
                cols as f32 * z * 512. <= 1280.01 && n.div_ceil(cols) as f32 * z * 638. <= 660.01
            );
        }
    }
    #[test]
    fn clear_countdown_by_saving_blank() {
        let mut old = config::defaults();
        set_countdown(
            &mut old,
            chrono::NaiveDate::from_ymd_opt(2027, 4, 15).unwrap(),
            Some("生日"),
        );
        for key in ["days:0", "days:1"] {
            let mut draft = old.clone();
            set_part(&mut draft, key, "  ");
            clear_blank_countdown(&mut draft, &old);
            assert_eq!(arg(&draft, "days"), "");
            assert!(has(&draft, "days"));
        }
    }
    #[test]
    fn custom_module_fields() {
        let old = config::defaults();
        let mut p = old.clone();
        unify(&mut p);
        for id in ["focus", "work", "sit", "days"] {
            assert!(choices(id).is_empty());
            change(&mut p, &format!("add:{id}"), &mut String::new());
        }
        assert_eq!(part(&p, "focus:1"), "5");
        set_part(&mut p, "focus:0", "37");
        assert_eq!(arg(&p, "focus"), "37/5");
        set_part(&mut p, "work:0", "2205");
        set_part(&mut p, "work:1", "6：30");
        assert_eq!(arg(&p, "work"), "22:05-06:30");
        set_part(&mut p, "sit:0", "62");
        set_part(&mut p, "days:0", "夏天 去海边");
        set_part(&mut p, "days:1", "20280412");
        assert_eq!(arg(&p, "days"), "夏天 去海边 2028-04-12");
        assert!(validate_fields(&p, &old).is_ok());
        for (key, bad) in [
            ("work:1", "22:05"),
            ("work:0", "25:30"),
            ("focus:1", "0"),
            ("sit:0", "481"),
            ("days:1", "2027-02-29"),
        ] {
            let mut invalid = p.clone();
            set_part(&mut invalid, key, bad);
            assert!(validate_fields(&invalid, &old).is_err(), "{key}");
        }
    }
    #[test]
    fn single_column_fills_width_at_each_size() {
        let mut p = crate::config::defaults();
        p["Grid"]["sets"][0] = json!(["Clock", "Audio", "Weather", "Pad"]);
        for size in 0..=2 {
            for bg in [0, 2] {
                for id in ["Clock", "Audio", "Weather", "Pad"] {
                    p["Grid"]["style"][0][id] = json!({"size":size,"bgOpacity":bg});
                }
                p["Grid"]["single"][0] = json!(true);
                let d = json!({"o":p});
                let (width, pages) = layout(&d);
                for tile in &pages[0].tiles {
                    assert!((tile.w * tile.z - width).abs() < 0.01);
                    assert!(tile.x.abs() < 0.01);
                }
                p["Grid"]["single"][0] = json!(false);
                let dual = json!({"o":p});
                let (_, pages) = layout(&dual);
                for tile in &pages[0].tiles {
                    assert!(tile.w * tile.z <= 220.01);
                }
            }
        }
    }
    #[test]
    fn merge_sound_preserves_pages() {
        let mut g = defaults();
        g["sets"][0] = json!(["mic", "Clock", "volume"]);
        g["sets"][1] = json!(["mic"]);
        g["style"][1] = json!({"mic":{"size":2}});
        g["breaks"] = json!([1, 2]);
        g["previous"] = json!(["volume", "mic", "Clock"]);
        g["previousBreaks"] = json!([2]);
        migrate(&mut g);
        migrate(&mut g);
        assert!(valid(&g));
        assert_eq!(g["sets"][0], json!(["Clock", "volume"]));
        assert_eq!(g["sets"][1], json!(["volume"]));
        assert_eq!(g["style"][1]["volume"]["size"], 2);
        assert_eq!(g["breaks"], json!([0, 1]));
        assert_eq!(g["previousBreaks"], json!([1]));
    }
    #[test]
    fn retired_components_preserve_remaining_layout() {
        let mut g = defaults();
        g["sets"][0] = json!(["Pad", "buds", "Audio", "world", "Media"]);
        g["sets"][1] = json!(["mouse", "keyboard"]);
        g["previous"] = json!(["quote", "net", "steam", "bt"]);
        g["style"][0] = json!({"Audio":{"size":2},"buds":{"color":1}});
        g["args"] = json!({"github":"x","launch":"y","photo":"z","focus":"37/8"});
        migrate(&mut g);
        assert!(valid(&g));
        assert_eq!(g["sets"][0], json!(["Pad", "Audio", "Media"]));
        assert_eq!(g["sets"][1], json!(["Clock"]));
        assert_eq!(g["previous"], json!(["net"]));
        assert_eq!(g["style"][0], json!({"Audio":{"size":2}}));
        assert_eq!(g["args"], json!({"focus":"37/8"}));
    }
    #[test]
    fn bad_layout_rejected() {
        let mut g = defaults();
        g["sets"][1] = json!(["Clock", "Clock"]);
        assert!(!valid(&g));
        g["sets"][1] = json!([]);
        assert!(!valid(&g));
        g["sets"][1] = json!(["missing"]);
        assert!(!valid(&g));
    }

    #[test]
    fn small_screen_with_alerts() {
        let mut d = json!({"o":{"Grid":{"slot":1,"sets":[["net","perf","work","year","disk","Weather"]]},"Warnings":true,"RainChart":true},"weather":{"alerts":[{},{}],"rates":[0,1]}});
        let reserve = crate::ui::weather_reserve(&d);
        assert_eq!(reserve, 148.);
        let available = (720. / 1.5 - 26.) / 1.25 - reserve;
        paginate(&mut d, available, 0);
        assert_eq!(d["pages"], 2);
        assert!(draw(None, &d, 0, false).1 <= available);
        d["weather"] = json!({});
        assert_eq!(crate::ui::weather_reserve(&d), 0.);
    }
    #[test]
    fn compact_tiles_fill_space_beside_memos_in_both_columns() {
        for left in [true, false] {
            let mut p = config::defaults();
            p["Grid"]["slot"] = json!(1);
            p["Grid"]["style"][0]["RecentMemos"]["span"] = json!(0);
            let mut order = ["RecentMemos", "net", "temp", "spectrum", "work"];
            if !left {
                order.swap(0, 1);
            }
            p["Grid"]["sets"][0] = json!(order);
            let d = json!({"o":p,"memos":[{},{},{},{},{}]});
            let (_, pages) = layout(&d);
            let tiles = &pages[0].tiles;
            assert_eq!(tiles.iter().map(|t| t.id).collect::<Vec<_>>(), order);
            let net = &tiles[usize::from(left)];
            let temp = &tiles[2];
            assert_eq!(net.x, temp.x);
            assert!(temp.y >= net.y + net.h + 16.);
            assert!(temp.y + temp.h <= 160.);
            assert_eq!(tiles[3].y, 176.);
        }
    }
    #[test]
    fn pagination_fills_first_page_in_order() {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(1);
        p["Grid"]["single"][0] = json!(true);
        p["Grid"]["sets"][0] = json!(["net", "perf", "work", "year", "disk", "ping", "uptime"]);
        let mut d = json!({"o":p,"pageHeight":500});
        assert_eq!(layout(&d).1.len(), 1);
        d["o"]["Grid"]["sets"][0]
            .as_array_mut()
            .unwrap()
            .push(json!("temp"));
        let (_, pages) = layout(&d);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].tiles[0].id, "temp");
        assert!(pages[0].height <= 500.);
        let next = &pages[1].tiles[0];
        assert!(pages[0].height + 16. + next.h * next.z > 500.);
    }
    #[test]
    fn player_stays_on_first_page_when_there_is_room() {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(1);
        p["Grid"]["style"][0]["RecentMemos"]["span"] = json!(0);
        p["Grid"]["sets"][0] = json!([
            "Clock",
            "Pad",
            "Weather",
            "focus",
            "Audio",
            "volume",
            "hotspot",
            "RecentMemos",
            "Media",
            "holiday",
            "net",
            "sit",
            "perf",
            "temp",
            "uptime",
            "year",
            "days",
            "work",
            "disk",
            "ping",
            "spectrum",
            "codex"
        ]);
        p["Lyrics"] = json!(true);
        p["TwoLines"] = json!(true);
        let mut d = json!({"o":p,"organize":true,"memos":[{},{}],"media":{"title":"live"}});
        let full = layout(&d).1[0].height;
        paginate(&mut d, 950., 0);
        let (_, pages) = layout(&d);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].tiles[8].id, "Media");
        assert!(pages[0].height > 560.);
        assert!(pages.iter().all(|p| p.height + FOOTER <= 950.));
        paginate(&mut d, full, 1);
        assert_eq!(d["pages"], 1);
        assert_eq!(draw(None, &d, 0, false).1, full);
    }
    #[test]
    fn page_rows_and_clamping() {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(1);
        p["Grid"]["sets"][0] = json!(["net", "perf", "spectrum", "uptime", "disk", "ping"]);
        p["Grid"]["style"][0]["spectrum"]["size"] = json!(2);
        let mut d = json!({"o":p});
        assert_eq!(paginate(&mut d, FOOTER + 156., 8), 2);
        let (_, pages) = layout(&d);
        let rows: Vec<Vec<_>> = pages
            .iter()
            .map(|p| p.tiles.iter().map(|t| t.id).collect())
            .collect();
        assert_eq!(
            rows,
            vec![
                vec!["net", "perf"],
                vec!["spectrum"],
                vec!["uptime", "disk", "ping"]
            ]
        );
        assert_eq!(pages[2].tiles[1].x, 238.);
        assert_eq!(pages[2].tiles[2].y, 88.);
        assert_eq!(draw(None, &d, 0, false).1, 156. + FOOTER);
        d["o"]["Grid"]["sets"][0] = json!(["net"]);
        assert_eq!(paginate(&mut d, 500., 2), 0);
        assert_eq!(draw(None, &d, 0, false).1, 72.);
    }
    #[test]
    fn wheel_accumulates_and_limits_steps() {
        let mut delta = 0.;
        assert_eq!(
            wheel(&mut delta, crate::calendar::detents(-3., 3)),
            "page:next"
        );
        assert_eq!(wheel(&mut delta, 0.5), "");
        assert_eq!(wheel(&mut delta, -0.5), "");
        assert_eq!(wheel(&mut delta, -0.5), "page:next");
        assert_eq!(wheel(&mut delta, 4.), "page:prev");
    }
    #[test]
    fn width_and_wrapping() {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(1);
        p["Grid"]["sets"][0] = json!(["net", "perf"]);
        let mut d = json!({"o":p});
        assert_eq!(draw(None, &d, 0, false), (458., 72.));
        d["o"]["Grid"]["style"][0]["net"]["span"] = json!(1);
        assert_eq!(draw(None, &d, 0, false), (458., 160.));
        d["o"]["Grid"]["single"][0] = json!(true);
        assert_eq!(draw(None, &d, 0, false), (344., 160.));
    }
}
