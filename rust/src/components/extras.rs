pub(crate) mod icons;
mod native;
pub(crate) use native::{copy_file, drag as drag_file, drag_text};
mod usage;
use super::View;
use crate::{
    Msg, Proxy, V, config, grid, json,
    paint::*,
    ui::{button, s},
};
pub(crate) use native::usb;
use std::path::{Path, PathBuf};
pub(crate) use usage::{Usage, language, process_path};

const PAGE_SIZE: usize = 5;
const MAX_ITEMS: usize = 64;
const ROW_HEIGHT: f32 = 46.;
const LIST_TOP: f32 = 110.;
fn list_top(id: &str) -> f32 {
    if id == "screenTime" { 132. } else { LIST_TOP }
}
fn local(id: &str) -> bool {
    super::panel_kind(id) == super::PanelKind::LocalList
}
fn duration(n: &V) -> String {
    let seconds = n.as_u64().unwrap_or(0);
    if seconds < 60 {
        format!("{seconds} 秒")
    } else if seconds < 3600 {
        format!("{} 分钟", seconds / 60)
    } else {
        format!("{} 小时 {:02} 分", seconds / 3600, seconds / 60 % 60)
    }
}
fn label(path: &str) -> &str {
    let path = Path::new(path);
    let stem = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("lnk"));
    if stem {
        path.file_stem()
    } else {
        path.file_name()
    }
    .and_then(|x| x.to_str())
    .unwrap_or("文件")
}
fn color(code: &str) -> Option<u32> {
    u32::from_str_radix(code.strip_prefix('#')?, 16)
        .ok()
        .filter(|_| code.len() == 7)
}
fn rgb(n: u32) -> String {
    format!("rgb({}, {}, {})", n >> 16, (n >> 8) & 255, n & 255)
}
#[derive(Default)]
pub(crate) struct Extra {
    pub(super) items: Vec<String>,
    loaded: bool,
    storage_unavailable: bool,
    note: String,
    page: usize,
    confirm: String,
    pub(crate) sorting: Option<usize>,
    pub(crate) press: Option<(f32, f32)>,
    pub(crate) wheel: f32,
    picking: bool,
}
fn storage_key(id: &str) -> Option<&'static str> {
    match id {
        "launcher" => Some("QuickLaunchV1"),
        "stash" => Some("FileShelfV1"),
        _ => None,
    }
}
fn decode_paths(bytes: &[u8]) -> serde_json::Result<Vec<String>> {
    let mut paths: Vec<String> = serde_json::from_slice(bytes)?;
    paths.retain(|v| Path::new(v).is_absolute() && !v.contains('\0'));
    paths.truncate(MAX_ITEMS);
    Ok(paths)
}
impl Extra {
    pub fn load(&mut self, id: &str) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if cfg!(test) {
            return;
        }
        let Some(key) = storage_key(id) else {
            return;
        };
        // A missing value is an empty list. Other read failures must not turn
        // the next addition into an overwrite of an unreadable list.
        match config::key().and_then(|k| k.get_raw_value(key)) {
            Ok(raw) => match decode_paths(&raw.bytes) {
                Ok(items) => self.items = items,
                Err(_) => self.storage_unavailable = true,
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => self.storage_unavailable = true,
        }
    }
    pub fn reset(&mut self) {
        self.page = 0;
        self.confirm.clear();
        self.note.clear();
        self.press = None;
        self.sorting = None;
    }
    pub fn sample(&self) -> V {
        json!({"items":self.items,"note":self.note,"picking":self.picking})
    }
    fn save(&mut self, id: &str) {
        let Some(key) = storage_key(id) else {
            return;
        };
        if self.storage_unavailable
            || (!cfg!(test)
                && config::binary(key, json!(self.items).to_string().into_bytes()).is_err())
        {
            self.note = "保存失败，仅本次有效".into();
        }
    }
    pub fn add(&mut self, id: &str, paths: Vec<PathBuf>) {
        self.load(id);
        self.confirm.clear();
        self.note.clear();
        for path in paths {
            if !path.is_absolute() {
                continue;
            }
            let Some(name) = path.to_str() else { continue };
            if self.items.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                continue;
            }
            if self.items.len() >= MAX_ITEMS {
                self.note = "已满 64 项，请先移除部分条目".into();
                break;
            }
            self.items.push(name.into());
            self.page = (self.items.len() - 1) / PAGE_SIZE;
        }
        self.save(id);
    }
    pub fn picked(&mut self, value: Option<String>) {
        self.picking = false;
        let Some(hex) = value else {
            self.note = "已取消取色".into();
            return;
        };
        self.items.retain(|x| x != &hex);
        self.items.insert(0, hex.clone());
        self.items.truncate(12);
        self.page = 0;
        self.copy(&hex);
    }
    fn copy(&mut self, text: &str) {
        self.note = if native::copy(text) {
            "已复制".into()
        } else {
            "剪贴板忙，请重试".into()
        };
    }
    fn destination(&self, (x, y): (f32, f32)) -> Option<usize> {
        if !(12. ..362.).contains(&x)
            || !(LIST_TOP - 4. ..LIST_TOP + PAGE_SIZE as f32 * ROW_HEIGHT).contains(&y)
        {
            return None;
        }
        let first = self.page * PAGE_SIZE;
        let end = (first + PAGE_SIZE).min(self.items.len());
        if first >= end {
            return None;
        }
        Some((first + ((y - (LIST_TOP - 2.)) / ROW_HEIGHT) as usize).min(end - 1))
    }
    pub(crate) fn drop_launcher(&mut self, pos: (f32, f32)) {
        let Some(from) = self.sorting.take() else {
            return;
        };
        if let Some(to) = self.destination(pos)
            && from < self.items.len()
            && from != to
        {
            let item = self.items.remove(from);
            self.items.insert(to, item);
            self.save("launcher");
        }
    }
    pub fn drag(&mut self, i: usize) {
        if let Some(path) = self.items.get(i)
            && native::drag(Path::new(path)).is_err()
        {
            self.note = "无法拖出，请检查原文件".into()
        }
    }
    pub fn action(&mut self, id: &str, cmd: &str, v: &V, proxy: &Proxy) -> Option<String> {
        let (op, arg) = cmd.split_once(':').unwrap_or((cmd, ""));
        let index = arg.parse::<usize>().unwrap_or(usize::MAX);
        let item = self.items.get(index).cloned();
        if !matches!(op, "eject" | "clear") {
            self.confirm.clear()
        }
        self.note.clear();
        match op {
            "pick" if id == "picker" && !self.picking => {
                self.picking = true;
                let tx = proxy.clone();
                std::thread::spawn(move || {
                    let _ = tx.send_event(Msg::Picked(native::pick()));
                });
            }
            "add" | "folder" if matches!(id, "launcher" | "stash") => {
                let paths = native::browse(op == "folder");
                if !paths.is_empty() {
                    self.add(id, paths);
                }
            }
            "open" if matches!(id, "stash" | "launcher") => {
                if let Some(path) = item
                    && !native::open(Path::new(&path))
                {
                    self.note = "无法打开，请检查原文件".into();
                }
            }
            "clear" if id == "stash" && !self.items.is_empty() => {
                if self.confirm == "clear" {
                    self.items.clear();
                    self.page = 0;
                    self.confirm.clear();
                    self.save(id);
                } else {
                    self.confirm = "clear".into();
                }
            }
            "path" if id == "stash" => {
                if let Some(path) = item {
                    self.copy(&path);
                }
            }
            "remove" if item.is_some() => {
                self.items.remove(index);
                self.page = self
                    .page
                    .min(self.items.len().saturating_sub(1) / PAGE_SIZE);
                self.save(id);
            }
            "hex" | "rgb" if id == "picker" => {
                if let Some(code) = item
                    && let Some(n) = color(&code)
                {
                    self.copy(&if op == "rgb" { rgb(n) } else { code })
                }
            }
            "drive" | "eject" if id == "usb" => {
                let row = v["rows"].as_array()?.iter().find(|row| row["id"] == arg)?;
                if op == "drive" {
                    native::open(Path::new(s(&row["root"])));
                } else if self.confirm == arg {
                    self.confirm.clear();
                    return Some(format!("usb:eject:{arg}"));
                } else {
                    self.confirm = arg.into();
                }
            }
            "refresh" if id == "usb" => return Some("usb:refresh".into()),
            "prev" => self.page = self.page.saturating_sub(1),
            "next" => {
                let count = if local(id) {
                    self.items.len()
                } else {
                    v["rows"].as_array().map_or(0, Vec::len)
                };
                self.page = (self.page + 1).min(count.saturating_sub(1) / PAGE_SIZE);
            }
            _ => {}
        }
        None
    }
}
fn chart(c: &mut Canvas, box4: Box4, v: &V, accent: u32) {
    let [x, y, w, h] = box4;
    let step = w / 24.;
    for i in 0..24 {
        let val = v["hours"][i].as_u64().unwrap_or(0);
        let bar = (h * val.min(3600) as f32 / 3600.).max(2.);
        c.fill(
            [x + i as f32 * step, y + h - bar, step - 2., bar],
            1.,
            if val == 0 {
                (accent & 0xffffff) | 0x49000000
            } else {
                accent
            },
        );
    }
}
// Keep measurement and hit testing on exactly the same row and column boundaries.
fn columns(id: &str, w: f32) -> usize {
    let cell = match id {
        "language" => 105.,
        "stash" => 158.,
        "launcher" if w < 210. => 43.,
        _ => 103.,
    };
    ((w + 6.) / cell).floor().max(1.) as usize
}
fn grid_size(id: &str, w: f32, n: usize, options: &V) -> (usize, usize) {
    if id == "launcher"
        && let Some(cols @ 1..=6) = options["LauncherColumns"].as_u64()
    {
        let cols = cols as usize;
        return (cols, n.div_ceil(cols).clamp(1, 5));
    }
    let cols = columns(id, w).min(n).max(1);
    let rows = n.div_ceil(cols).max(1);
    // Balance partial rows without hiding items or adding an extra row.
    let cols = if rows <= 5 && n > 0 {
        n.div_ceil(rows)
    } else {
        cols
    };
    (cols, if id == "language" { rows } else { rows.min(5) })
}
fn usb_summary(v: &V, rows: &[V], limit: usize) -> String {
    match rows {
        [] if v.is_null() => "正在检测…".into(),
        [] => "未连接移动存储".into(),
        [one] => s(&one["name"]).to_owned(),
        _ => {
            let mut drives = rows
                .iter()
                .take(limit)
                .map(|row| s(&row["root"]).trim_end_matches('\\'))
                .collect::<Vec<_>>()
                .join("  ");
            if rows.len() > limit {
                drives.push_str(&format!("  +{}", rows.len() - limit));
            }
            format!("{} 个  ·  {drives}", rows.len())
        }
    }
}

pub(super) fn grid_height(id: &str, w: f32, v: &V, options: &V) -> f32 {
    let n = v[if id == "language" { "rows" } else { "items" }]
        .as_array()
        .map_or(0, Vec::len);
    let (cols, rows) = grid_size(id, w, n, options);
    68. + 43. * (rows - 1) as f32 + if n > cols * rows { 29. } else { 0. }
}
pub fn draw(
    c: &mut Canvas,
    View {
        id,
        data,
        w,
        h,
        fg,
        accent,
        preview,
        ..
    }: View,
) {
    let v = &data["samples"][id];
    let b = [0., 0., w, h];
    let items = v["items"].as_array().map_or(&[][..], Vec::as_slice);
    let rows = v["rows"].as_array().map_or(&[][..], Vec::as_slice);
    if !preview {
        c.hit(
            b,
            if id == "language" && !v["rows"].is_array() {
                "extra:language:cycle-next".into()
            } else {
                format!("expand:{id}")
            },
        );
    }
    grid::badge(c, id, 0., 0., 22., accent);
    c.text(
        [29., 0., w - 30., 22.],
        grid::name(id),
        13.,
        accent,
        true,
        -1,
    );
    let muted = fg & 0xffffff | 0xc9000000;
    match id {
        "screenTime" => {
            let text = format!("今日 {}", duration(&v["seconds"]));
            let left = c.label_width(&text, 14.) + 20.;
            if w >= left + 92. {
                c.text([0., 26., left - 8., 34.], &text, 14., fg, true, -1);
                chart(c, [left, 29., w - left, 27.], v, accent);
            } else {
                c.text([0., 25., w, 22.], &text, 13., fg, true, -1);
                chart(c, [0., 50., w, 16.], v, accent);
            }
        }
        "language" => {
            if rows.is_empty() {
                c.text(
                    [0., 25., w, 22.],
                    v["text"].as_str().unwrap_or("正在读取输入法"),
                    14.,
                    fg,
                    true,
                    -1,
                );
                c.text([0., 47., w, 20.], s(&v["sub"]), 11., muted, false, -1);
            } else {
                let (cols, _) = grid_size(id, w, rows.len(), &data["o"]);
                let width = (w + 6.) / cols as f32;
                for (i, row) in rows.iter().enumerate() {
                    let b = [
                        (i % cols) as f32 * width,
                        28. + (i / cols) as f32 * 43.,
                        width - 6.,
                        37.,
                    ];
                    let active = v["index"] == i;
                    let cmd = format!("extra:language:select:{}", s(&row["id"]));
                    c.fill(
                        b,
                        9.,
                        if active {
                            accent
                        } else if inside(b, c.mouse) {
                            0x32ffffff
                        } else {
                            0x19ffffff
                        },
                    );
                    let text = s(&row["name"]);
                    if active {
                        c.contrast_label(b, text, accent);
                    } else {
                        c.text(b, text, 12., fg, true, 0);
                    }
                    if !preview {
                        c.hit(b, cmd);
                    }
                }
            }
        }
        "usb" => {
            let summary = usb_summary(v, rows, if w >= 300. { 5 } else { 3 });
            let sub = if rows.len() == 1 {
                s(&rows[0]["sub"])
            } else {
                ""
            };
            let right = c.label_width(sub, 11.) + 6.;
            if !sub.is_empty() && w >= right + 115. {
                c.song_text([0., 26., w - right - 10., 34.], &summary, 14., fg, true);
                c.text([w - right, 26., right, 34.], sub, 11., muted, false, 1);
            } else if !sub.is_empty() {
                c.song_text([0., 25., w, 22.], &summary, 14., fg, true);
                c.text([0., 48., w, 18.], sub, 11., muted, false, -1);
            } else {
                c.song_text(
                    [0., 26., w, 34.],
                    &summary,
                    13.,
                    if rows.is_empty() { muted } else { fg },
                    !rows.is_empty(),
                );
            }
        }
        "picker" => {
            let hits = c.hits.len();
            let hex = s(&v["items"][0]);
            c.swatch(
                [1., 31., 26., 26.],
                7.,
                color(hex).map_or(0x24ffffff, |n| n | 0xff000000),
                0x55ffffff,
            );
            c.text(
                [35., 27., w - 100., 34.],
                if hex.is_empty() { "选择颜色" } else { hex },
                13.,
                fg,
                true,
                -1,
            );
            button(
                c,
                [w - 61., 28., 61., 32.],
                "extra:picker:pick",
                if v["picking"] == true {
                    "选取中"
                } else {
                    "取色"
                },
                false,
            );
            if preview {
                c.hits.truncate(hits);
            }
        }
        _ => {
            let stash = id == "stash";
            let count = items.len();
            let start = c.hits.len();
            let wide = grid::single_row(&data["o"], w);
            if !wide && count > 0 && w >= 202. {
                c.text(
                    [w - 46., 0., 46., 22.],
                    &format!("{count} 项"),
                    11.,
                    muted,
                    false,
                    1,
                );
            }
            if stash && count == 0 {
                let b = [0., 26., w, 40.];
                c.fill([0., 29., 34., 34.], 10., (accent & 0xffffff) | 0x23000000);
                c.icon([8., 37., 18., 18.], '\u{e896}', accent);
                c.song_text([43., 26., w - 45., 21.], "拖入文件或文件夹", 13., fg, true);
                c.song_text([43., 47., w - 45., 18.], "点击选择文件", 11., muted, false);
                c.hit(b, "extra:stash:add");
            } else if count == 0 {
                let buttons = [
                    ("add", "添加应用", '\u{e8a9}'),
                    ("folder", "文件夹", '\u{e8b7}'),
                ];
                let width = (w - 7.) / 2.;
                for (i, (op, title, glyph)) in buttons.iter().enumerate() {
                    let b = [(width + 7.) * i as f32, 29., width, 35.];
                    c.fill(
                        b,
                        9.,
                        if inside(b, c.mouse) {
                            0x35ffffff
                        } else {
                            0x19ffffff
                        },
                    );
                    let x = b[0] + (width - if i == 0 { 70. } else { 58. }) / 2.;
                    c.icon([x, 39., 15., 15.], *glyph, accent);
                    c.text(
                        [x + 20., 29., if i == 0 { 51. } else { 39. }, 35.],
                        title,
                        12.,
                        fg,
                        true,
                        -1,
                    );
                    c.hit(b, format!("extra:launcher:{op}"));
                }
            } else {
                let (cols, rows) = grid_size(id, w, count, &data["o"]);
                let width = (w + 6.) / cols as f32;
                for pos in 0..count.min(cols * rows) {
                    let i = if stash { count - 1 - pos } else { pos };
                    let path = s(&items[i]);
                    let b = [
                        width * (pos % cols) as f32,
                        28. + 43. * (pos / cols) as f32,
                        width - 6.,
                        37.,
                    ];
                    c.fill(
                        b,
                        9.,
                        if inside(b, c.mouse) {
                            0x33ffffff
                        } else {
                            0x16ffffff
                        },
                    );
                    if !stash && b[2] < 78. {
                        let size = (b[2] - 4.).min(24.);
                        icons::draw(
                            c,
                            [
                                b[0] + (b[2] - size) * 0.5,
                                b[1] + (b[3] - size) * 0.5,
                                size,
                                size,
                            ],
                            path,
                            accent,
                        );
                    } else {
                        icons::draw(c, [b[0] + 7., b[1] + 8., 21., 21.], path, accent);
                        c.song_text(
                            [b[0] + 34., b[1], b[2] - 39., 37.],
                            label(path),
                            12.,
                            fg,
                            true,
                        );
                    }
                    c.hit(b, format!("extra:{id}:open:{i}"));
                }
                if count > cols * rows {
                    let b = [0., h - 27., w, 26.];
                    c.text(b, &format!("查看全部 {count} 项"), 12., accent, true, 0);
                    c.hit(b, format!("expand:{id}"));
                }
            }
            if preview {
                c.hits.truncate(start)
            }
        }
    }
}

mod panels;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_storage_never_falls_back_to_the_shelf() {
        assert_ne!(storage_key("launcher"), storage_key("stash"));
        assert_eq!(storage_key("picker"), None);
        assert_eq!(storage_key("unknown"), None);
        assert!(decode_paths(b"bad data").is_err());
        let data = serde_json::to_vec(&[r"C:\demo", "relative", "D:\\bad\0path"]).unwrap();
        assert_eq!(decode_paths(&data).unwrap(), [r"C:\demo"]);
        let mut t = Extra {
            storage_unavailable: true,
            ..Default::default()
        };
        t.add("launcher", vec![r"C:\demo".into()]);
        assert!(!t.note.is_empty());
    }
    #[test]
    fn shelf_is_bounded_and_unique() {
        let mut extra = Extra::default();
        extra.add(
            "stash",
            vec![
                r"C:\test.txt".into(),
                r"c:\TEST.txt".into(),
                "relative".into(),
            ],
        );
        assert_eq!(extra.items.len(), 1);
        extra.add(
            "stash",
            (0..100)
                .map(|i| PathBuf::from(format!(r"C:\{i}")))
                .collect(),
        );
        assert_eq!(extra.items.len(), 64);
        assert_eq!(extra.page, 12);
    }
    #[test]
    fn reorder_across_pages_and_cancel() {
        let mut t = Extra::default();
        t.add(
            "launcher",
            (0..7)
                .map(|i| PathBuf::from(format!(r"C:\app{i}.exe")))
                .collect(),
        );
        t.sorting = Some(0);
        t.drop_launcher((80., 165.));
        assert_eq!(t.items[6], r"C:\app0.exe");
        t.sorting = Some(6);
        t.drop_launcher((-1., 20.));
        assert_eq!(t.items[6], r"C:\app0.exe");
        assert!(t.sorting.is_none());
    }
    #[test]
    fn launcher_columns_use_exact_counts_and_keep_overflow_accessible() {
        for n in 1usize..=6 {
            let p = json!({"LauncherColumns":n});
            for w in [170., 220., 344.] {
                assert_eq!(grid_size("launcher", w, n + 1, &p), (n, 2));
                assert_eq!(
                    grid_height("launcher", w, &json!({"items":vec![0;n+1]}), &p),
                    111.
                );
                assert_eq!(
                    grid_height("launcher", w, &json!({"items":vec![0;5*n+1]}), &p),
                    269.
                );
                assert_eq!(
                    grid_size("stash", w, 4, &p),
                    grid_size("stash", w, 4, &V::Null)
                );
            }
        }
        assert_eq!(
            grid_size("launcher", 344., 4, &json!({"LauncherColumns":0})),
            (2, 2)
        );
        assert_eq!(
            grid_size("launcher", 344., 4, &json!({"LauncherColumns":3})),
            (3, 2)
        );
    }
    #[test]
    fn file_rows_wrap_and_shrink() {
        for (id, n) in [("launcher", 3), ("stash", 2), ("language", 3)] {
            let h = |count| {
                grid_height(
                    id,
                    344.,
                    &json!({"items":vec![0;count],"rows":vec![0;count]}),
                    &V::Null,
                )
            };
            assert_eq!(h(0), 68.);
            assert_eq!(h(n), 68.);
            assert_eq!(h(n + 1), 111.);
            if id != "language" {
                assert_eq!(h(64), 269.);
            }
        }
    }
    #[test]
    fn colors_and_times() {
        assert_eq!(rgb(color("#A8D9FF").unwrap()), "rgb(168, 217, 255)");
        assert_eq!(color("#ABC"), None);
        assert_eq!(duration(&json!(3780)), "1 小时 03 分");
    }
    #[test]
    #[ignore = "read-only local device checks"]
    fn local_devices() {
        let audio = crate::sound::panel_state("", true);
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
        }
        let lang = language("");
        if let Some(rows) = lang["rows"].as_array() {
            assert_eq!(
                rows[lang["index"].as_u64().unwrap() as usize]["name"],
                lang["text"]
            );
        }
        let drives = usb("");
        assert!(audio[2].is_array());
        assert!(lang["text"].is_string());
        assert!(drives["rows"].is_array());
        println!(
            "Audio groups: {}, keyboard layouts: {}, removable volumes: {}",
            audio[2].as_array().unwrap().len(),
            lang["count"],
            drives["rows"].as_array().unwrap().len()
        );
    }
}
