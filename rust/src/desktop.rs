use crate::devices::wide;
use std::collections::BTreeSet;
use tao::{platform::windows::WindowExtWindows, window::Window};
use winreg::{RegKey, enums::*};
type H = isize;
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Default, Copy, Clone, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, p: *mut std::ffi::c_void, flags: u32) -> i32;
    fn GetWindow(h: H, cmd: u32) -> H;
    fn GetAncestor(h: H, cmd: u32) -> H;
    fn GetShellWindow() -> H;
    fn FindWindowExW(parent: H, after: H, class: *const u16, title: usize) -> H;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn WindowFromPoint(p: Point) -> H;
    fn GetWindowRect(h: H, r: &mut Rect) -> i32;
    fn GetCursorPos(p: &mut Point) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn IsIconic(h: H) -> i32;
    fn ShowWindow(h: H, n: i32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn GetSystemMetrics(n: i32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attr: usize, initial: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
}
pub fn single() -> bool {
    unsafe {
        let name = wide(r"Local\HeadsetMeter.8DA6CA85");
        let h = CreateMutexW(0, 1, name.as_ptr());
        h != 0 && GetLastError() != 183
    }
}
// Tao converts wheel detents to the user's preferred number of text lines.
pub fn wheel_lines() -> u32 {
    let mut lines = 3u32;
    unsafe {
        SystemParametersInfoW(0x68, 0, (&raw mut lines).cast(), 0);
    }
    lines
}
pub fn area() -> Rect {
    unsafe {
        let mut r = Rect::default();
        if SystemParametersInfoW(48, 0, (&raw mut r).cast(), 0) == 0 {
            r.right = GetSystemMetrics(0);
            r.bottom = GetSystemMetrics(1)
        }
        r
    }
}
pub fn position_menu(w: &Window, screens: &[Screen]) {
    let Some((x, y)) = pointer() else { return };
    let Some(m) = screens.iter().find(|m| {
        let a = m.bounds;
        (a.left..a.right).contains(&x) && (a.top..a.bottom).contains(&y)
    }) else {
        return;
    };
    let a = m.work;
    let size = w.outer_size();
    let (sw, sh) = (size.width as i32, size.height as i32);
    let (x, y) = clamp_xy(
        a,
        sw,
        sh,
        if x + sw > a.right { x - sw } else { x },
        if y + sh > a.bottom { y - sh } else { y },
    );
    unsafe {
        SetWindowPos(w.hwnd(), -1, x, y, sw, sh, 0x0010);
    }
}
pub fn activate(w: &Window) {
    unsafe {
        SetForegroundWindow(w.hwnd());
    }
}
fn shell() -> H {
    unsafe {
        let s = GetShellWindow();
        let cls = wide("SHELLDLL_DefView");
        if s == 0 || FindWindowExW(s, 0, cls.as_ptr(), 0) != 0 {
            return s;
        }
        let mut worker = 0;
        let name = wide("WorkerW");
        for _ in 0..32 {
            worker = FindWindowExW(0, worker, name.as_ptr(), 0);
            if worker == 0 {
                break;
            }
            if IsWindowVisible(worker) != 0 && FindWindowExW(worker, 0, cls.as_ptr(), 0) != 0 {
                return worker;
            }
        }
        s
    }
}

use serde_json::{Value as V, json};
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub id: String,
    pub work: Rect,
    pub bounds: Rect,
    pub primary: bool,
}
#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    size: u32,
    bounds: Rect,
    work: Rect,
    flags: u32,
    device: [u16; 32],
}
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayMonitors(
        dc: H,
        clip: usize,
        cb: unsafe extern "system" fn(H, H, *mut Rect, isize) -> i32,
        data: isize,
    ) -> i32;
    fn GetMonitorInfoW(m: H, info: *mut MonitorInfo) -> i32;
    fn GetAsyncKeyState(v: i32) -> i16;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(p: *mut [u32; 3]) -> i32;
}
pub fn power_status() -> Option<[u32; 3]> {
    let mut data = [0; 3];
    (unsafe { GetSystemPowerStatus(&mut data) } != 0).then_some(data)
}
pub fn on_battery() -> bool {
    power_status().is_some_and(|data| data[0] & 255 == 0 || data[0] >> 24 == 1)
}
unsafe extern "system" fn collect(m: H, _: H, _: *mut Rect, param: isize) -> i32 {
    let mut info = MonitorInfo {
        size: size_of::<MonitorInfo>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
        let screens = unsafe { &mut *(param as *mut Vec<Screen>) };
        screens.push(Screen {
            id: String::from_utf16_lossy(info.device.split(|&c| c == 0).next().unwrap_or_default()),
            work: info.work,
            bounds: info.bounds,
            primary: info.flags & 1 != 0,
        })
    }
    1
}
pub fn screens() -> Vec<Screen> {
    let mut result: Vec<Screen> = Vec::new();
    unsafe {
        EnumDisplayMonitors(0, 0, collect, &mut result as *mut _ as isize);
    }
    if result.is_empty() {
        let a = area();
        result.push(Screen {
            id: String::new(),
            work: a,
            bounds: a,
            primary: true,
        })
    }
    result.sort_by_key(|d| (!d.primary, d.bounds.left, d.bounds.top));
    result
}
pub fn screen<'a>(all: &'a [Screen], o: &V) -> &'a Screen {
    all.iter()
        .find(|m| o["Screen"] == m.id.as_str())
        .unwrap_or(&all[0])
}
pub fn rect(w: &Window) -> Rect {
    let mut r = Rect::default();
    unsafe {
        GetWindowRect(w.hwnd(), &mut r);
    }
    r
}
pub fn pointer() -> Option<(i32, i32)> {
    let mut p = Point::default();
    unsafe { (GetCursorPos(&mut p) != 0).then_some((p.x, p.y)) }
}
pub fn held() -> bool {
    unsafe { GetAsyncKeyState(1) < 0 }
}
fn clamp_xy(a: Rect, w: i32, h: i32, x: i32, y: i32) -> (i32, i32) {
    (
        x.clamp(a.left, (a.right - w).max(a.left)),
        y.clamp(a.top, (a.bottom - h).max(a.top)),
    )
}
pub fn drag(w: &Window, pt: (i32, i32), grip: (i32, i32), screens: &[Screen], o: &mut V) {
    let Some(m) = screens.iter().find(|m| {
        let a = m.bounds;
        pt.0 >= a.left && pt.0 < a.right && pt.1 >= a.top && pt.1 < a.bottom
    }) else {
        return;
    };
    let r = rect(w);
    let dpi = w.scale_factor();
    let a = m.work;
    let (sw, sh) = (r.right - r.left, r.bottom - r.top);
    let (mut x, mut y) = clamp_xy(a, sw, sh, pt.0 - grip.0, pt.1 - grip.1);
    if o["Snap"] == true {
        let n = (14. * dpi) as i32;
        if x - a.left < n {
            x = a.left
        } else if a.right - x - sw < n {
            x = a.right - sw
        }
        if y - a.top < n {
            y = a.top
        } else if a.bottom - y - sh < n {
            y = a.bottom - sh
        }
    }
    o["Screen"] = json!(m.id);
    o["Anchor"] = json!("自由");
    o["OffsetX"] = json!(((x - a.left).max(0) as f64 / dpi).round() as i64);
    o["OffsetY"] = json!(((y - a.top).max(0) as f64 / dpi).round() as i64);
    unsafe {
        SetWindowPos(w.hwnd(), 0, x, y, 0, 0, 0x15);
    }
}
fn origin(a: Rect, sw: i32, sh: i32, dpi: f64, o: &V, missing: bool) -> (i32, i32) {
    let anchor = if missing {
        "右上"
    } else {
        o["Anchor"].as_str().unwrap_or("右上")
    };
    let (x, y) = if anchor == "自由" {
        (
            a.left + (o["OffsetX"].as_f64().unwrap_or(0.) * dpi).round() as i32,
            a.top + (o["OffsetY"].as_f64().unwrap_or(0.) * dpi).round() as i32,
        )
    } else {
        (
            if anchor.starts_with('左') {
                a.left + (11. * dpi) as i32
            } else {
                a.right - sw - (11. * dpi) as i32
            },
            if anchor.ends_with('下') {
                a.bottom - sh - (7. * dpi) as i32
            } else {
                a.top + (7. * dpi) as i32
            },
        )
    };
    clamp_xy(a, sw, sh, x, y)
}
fn popup_xy(
    area: Rect,
    desk: Rect,
    panels: &[Rect],
    (w, h): (i32, i32),
    gap: i32,
    (ax, ay): (i32, i32),
) -> (i32, i32) {
    let ax = ax.clamp(desk.left, desk.right);
    let ay = ay.clamp(desk.top, desk.bottom);
    let obstacles = std::iter::once(&desk).chain(panels);
    let xs = std::iter::once(ax - w / 2).chain(
        obstacles
            .clone()
            .flat_map(|r| [r.left - w - gap, r.right + gap]),
    );
    let ys = std::iter::once((ay - 4 * gap).max(desk.top)).chain(
        obstacles
            .clone()
            .flat_map(|r| [r.top - h - gap, r.bottom + gap]),
    );
    xs.flat_map(|x| ys.clone().map(move |y| (x, y)))
        .map(|(x, y)| clamp_xy(area, w, h, x, y))
        .min_by_key(|&(x, y)| {
            let overlap = obstacles
                .clone()
                .map(|r| {
                    let dx = (r.right.min(x + w) - r.left.max(x)).max(0);
                    let dy = (r.bottom.min(y + h) - r.top.max(y)).max(0);
                    i64::from(dx) * i64::from(dy)
                })
                .sum::<i64>();
            let dx = i64::from(ax - ax.clamp(x, x + w));
            let dy = i64::from(ay - ay.clamp(y, y + h));
            (
                overlap,
                dx * dx + dy * dy,
                (y + 4 * gap).abs_diff(ay),
                (x + w / 2).abs_diff(ax),
            )
        })
        .unwrap()
}
#[test]
fn popup_follows_clicked_row_and_avoids_pins() {
    let area = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1200,
    };
    let desk = Rect {
        left: 1420,
        top: 10,
        right: 1910,
        bottom: 800,
    };
    let pos = |others: &[Rect]| popup_xy(area, desk, others, (400, 300), 8, (1500, 42));
    assert_eq!(pos(&[]), (1012, 10));
    let pin = Rect {
        left: 1012,
        top: 10,
        right: 1412,
        bottom: 310,
    };
    assert_eq!(pos(&[pin]), (1012, 318));
}
// Preserve the dragged position when switching pages or changing panel size.
pub fn resize_panel(w: &Window, width: f64, height: f64) {
    let r = rect(w);
    let a = screens()
        .into_iter()
        .max_by_key(|s| {
            let b = s.bounds;
            (b.right.min(r.right) - b.left.max(r.left)).max(0) as i64
                * (b.bottom.min(r.bottom) - b.top.max(r.top)).max(0) as i64
        })
        .unwrap()
        .work;
    let dpi = w.scale_factor();
    let sw = ((width * dpi).ceil() as i32).min(a.right - a.left);
    let sh = ((height * dpi).ceil() as i32).min(a.bottom - a.top);
    let (x, y) = clamp_xy(a, sw, sh, r.left, r.top);
    unsafe {
        SetWindowPos(w.hwnd(), 0, x, y, sw, sh, 0x14);
    }
}
pub fn position(
    w: &Window,
    width: f64,
    height: f64,
    under: Option<(&Window, &[Rect])>,
    m: &Screen,
    o: &V,
) {
    let dpi = w.scale_factor();
    let a = m.work;
    let sw = ((width * dpi).ceil() as i32).clamp(1, (a.right - a.left).max(1));
    let sh = ((height * dpi).ceil() as i32).clamp(1, (a.bottom - a.top).max(1));
    let missing = o["Screen"] != "" && o["Screen"] != m.id.as_str();
    let (x, y) = if let Some((parent, panels)) = under {
        let r = rect(parent);
        popup_xy(
            a,
            r,
            panels,
            (sw, sh),
            (8. * dpi) as i32,
            pointer().unwrap_or((r.left, r.top)),
        )
    } else {
        origin(a, sw, sh, dpi, o, missing)
    };
    let r = rect(w);
    if r.left != x || r.top != y || r.right - r.left != sw || r.bottom - r.top != sh {
        unsafe {
            SetWindowPos(w.hwnd(), 0, x, y, sw, sh, 0x14);
        }
    }
}
pub fn sync(w: &Window) -> bool {
    unsafe {
        let h = w.hwnd();
        let host = shell();
        if host == 0 {
            return true;
        }
        if IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
            ShowWindow(h, 4);
        }
        let above = GetWindow(host, 3);
        if above != h && above != 0 {
            SetWindowPos(h, above, 0, 0, 0, 0, 0x13);
        }
        let mut r = Rect::default();
        GetWindowRect(h, &mut r);
        // Check edges as well as the centre so split windows do not freeze a visible strip.
        [
            (5, 5),
            (1, 1),
            (9, 1),
            (1, 9),
            (9, 9),
            (5, 0),
            (0, 5),
            (10, 5),
            (5, 10),
            (0, 0),
            (10, 10),
            (10, 0),
            (0, 10),
        ]
        .iter()
        .any(|&(x, y)| {
            let at = WindowFromPoint(Point {
                x: r.left + 2 + (r.right - r.left - 5) * x / 10,
                y: r.top + 2 + (r.bottom - r.top - 5) * y / 10,
            });
            at == host || GetAncestor(at, 2) == host || at == h || GetAncestor(at, 2) == h
        })
    }
}
pub fn light(bounds: Rect, location: Rect) -> bool {
    let Ok(path) = std::env::var("APPDATA") else {
        return false;
    };
    let Ok(img) = image::open(
        std::path::Path::new(&path).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"),
    )
    .or_else(|_| {
        let f = std::fs::File::open(
            std::path::Path::new(&path).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"),
        )?;
        image::ImageReader::new(std::io::BufReader::new(f))
            .with_guessed_format()?
            .decode()
    }) else {
        return false;
    };
    let b = img.thumbnail(360, 360).to_rgb8();
    let (sw, sh) = (
        (bounds.right - bounds.left) as f64,
        (bounds.bottom - bounds.top) as f64,
    );
    let (width, height) = (
        (location.right - location.left) as f64,
        (location.bottom - location.top) as f64,
    );
    let ratio = sw / sh * b.height() as f64 / b.width() as f64;
    let style = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Desktop")
        .ok()
        .and_then(|k| k.get_value::<String, _>("WallpaperStyle").ok())
        .unwrap_or_default();
    let (sx, sy) = match style.as_str() {
        "6" => (ratio.max(1.), (1. / ratio).max(1.)),
        "10" | "22" => (ratio.min(1.), (1. / ratio).min(1.)),
        _ => (1., 1.),
    };
    let mut sum = 0.;
    for i in 0..16 {
        for j in 0..10 {
            let x = 0.5
                + sx * (((location.left - bounds.left) as f64 + width * (i as f64 + 0.5) / 16.)
                    / sw
                    - 0.5);
            let y = 0.5
                + sy * ((height * (j as f64 + 0.5) / 10. + (location.top - bounds.top) as f64)
                    / sh
                    - 0.5);
            if (0.0..1.).contains(&x) && (0.0..1.).contains(&y) {
                let [r, g, b] = b
                    .get_pixel(
                        (x * b.width() as f64) as u32,
                        (y * b.height() as f64) as u32,
                    )
                    .0;
                sum += 0.213 * r as f64 + 0.715 * g as f64 + 0.072 * b as f64
            }
        }
    }
    sum / 160. > 151.
}
pub fn fonts() -> BTreeSet<String> {
    let mut names = BTreeSet::from(["Segoe UI".into(), "Microsoft YaHei UI".into()]);
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Ok(k) =
            RegKey::predef(root).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts")
        {
            for (key, _) in k.enum_values().flatten() {
                for part in key.split(" (").next().unwrap_or("").split(" & ") {
                    let mut f = part;
                    for suffix in [
                        " Italic",
                        " Bold",
                        " Regular",
                        " Medium",
                        " Light",
                        " SemiBold",
                    ] {
                        f = f.trim_end_matches(suffix)
                    }
                    if !f.is_empty() && !f.contains(['#', '/', ':', '\\']) {
                        names.insert(f.to_owned());
                    }
                }
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_screen_and_unplug() {
        let a = Rect {
            left: -1920,
            top: -300,
            right: 0,
            bottom: 740,
        };
        let mut o = json!({"Anchor":"左下"});
        assert_eq!(origin(a, 400, 200, 1., &o, false), (-1909, 533));
        o = json!({"Anchor":"自由","OffsetX":1800,"OffsetY":1000});
        assert_eq!(origin(a, 400, 200, 1.25, &o, false), (-400, 540));
        assert_eq!(origin(a, 400, 200, 1., &o, true), (-411, -293));
    }
}
