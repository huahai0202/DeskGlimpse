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
#[derive(Default, Copy, Clone)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, p: *mut Rect, flags: u32) -> i32;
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
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: H, flags: u32, x: i32, y: i32, res: i32, h: H, r: usize) -> u32;
    fn DestroyMenu(menu: H) -> i32;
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
pub fn area() -> Rect {
    unsafe {
        let mut r = Rect::default();
        if SystemParametersInfoW(48, 0, &mut r, 0) == 0 {
            r.right = GetSystemMetrics(0);
            r.bottom = GetSystemMetrics(1)
        }
        r
    }
}
pub fn menu(w: &Window) -> u32 {
    unsafe {
        let mut p = Point::default();
        GetCursorPos(&mut p);
        let m = CreatePopupMenu();
        AppendMenuW(m, 0, 1, wide("设置").as_ptr());
        AppendMenuW(m, 0, 2, wide("退出").as_ptr());
        SetForegroundWindow(w.hwnd());
        let item = TrackPopupMenu(m, 0x182, p.x, p.y, 0, w.hwnd(), 0);
        DestroyMenu(m);
        item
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
pub fn position(w: &Window, width: f64, height: f64, under: Option<&Window>) {
    let dpi = w.scale_factor();
    let a = area();
    let mut r = Rect::default();
    let sw = ((width * dpi).ceil() as i32).clamp(1, (a.right - a.left).max(1));
    let sh = ((height * dpi).ceil() as i32).clamp(1, (a.bottom - a.top).max(1));
    let mut x = a.right - sw - (11. * dpi) as i32;
    let mut y = a.top + (7. * dpi) as i32;
    unsafe {
        if let Some(parent) = under {
            GetWindowRect(parent.hwnd(), &mut r);
            x = r.right - sw - (8. * dpi) as i32;
            y = r.bottom + (6. * dpi) as i32
        }
        x = x.max(a.left);
        y = y.min(a.bottom - sh - 4).max(a.top);
        GetWindowRect(w.hwnd(), &mut r);
        if r.left != x || r.top != y || r.right - r.left != sw || r.bottom - r.top != sh {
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
        [(5, 5), (1, 2), (9, 2), (1, 8), (9, 8)]
            .iter()
            .any(|&(x, y)| {
                let at = WindowFromPoint(Point {
                    x: r.left + (r.right - r.left) * x / 10,
                    y: r.top + (r.bottom - r.top) * y / 10,
                });
                at == host || GetAncestor(at, 2) == host || at == h || GetAncestor(at, 2) == h
            })
    }
}
pub fn light(width: f64, height: f64) -> bool {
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
    let (sw, sh) = unsafe { (GetSystemMetrics(0) as f64, GetSystemMetrics(1) as f64) };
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
            let x = 0.5 + sx * (0.5 - (width * (i as f64 + 0.5) / 16. + 11.) / sw);
            let y = 0.5 + sy * ((height * (j as f64 + 0.5) / 10. + 7.) / sh - 0.5);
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
