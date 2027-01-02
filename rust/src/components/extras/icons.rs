use crate::{Msg, Proxy, clip_history::Thumbnail, paint::*};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::mpsc,
};
use windows::{
    Win32::{Foundation::SIZE, Graphics::Gdi::*, System::Com::*, UI::Shell::*},
    core::HSTRING,
};
#[derive(Default)]
struct Cache {
    items: HashMap<String, Option<Thumbnail>>,
    tx: Option<mpsc::Sender<String>>,
}
thread_local! {static CACHE: RefCell<Cache>=RefCell::default();}
pub(crate) fn sync<'a>(paths: impl Iterator<Item = &'a String>, proxy: &Proxy) {
    if cfg!(test) {
        return;
    }
    let keep: HashSet<_> = paths.collect();
    CACHE.with_borrow_mut(|cache| {
        cache.items.retain(|p, _| keep.contains(p));
        if keep.is_empty() {
            cache.tx = None;
            return;
        }
        for p in keep {
            if cache.items.contains_key(p) {
                continue;
            }
            let tx = cache.tx.get_or_insert_with(|| {
                let (tx, rx) = mpsc::channel::<String>();
                let proxy = proxy.clone();
                std::thread::spawn(move || unsafe {
                    let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                    for path in rx {
                        let icon = load(&path);
                        if proxy.send_event(Msg::FileIcon(path, icon)).is_err() {
                            break;
                        }
                    }
                    if init {
                        CoUninitialize()
                    }
                });
                tx
            });
            if tx.send(p.clone()).is_ok() {
                cache.items.insert(p.clone(), None);
            }
        }
    });
}
pub(crate) fn receive(path: String, icon: Option<Thumbnail>) -> bool {
    CACHE.with_borrow_mut(|c| {
        if let Some(slot) = c.items.get_mut(&path) {
            *slot = icon;
            slot.is_some()
        } else {
            false
        }
    })
}
pub(super) fn draw(c: &mut Canvas, b: Box4, path: &str, accent: u32) {
    CACHE.with_borrow(|cache| {
        if let Some(Some(t)) = cache.items.get(path) {
            c.thumbnail(b, t)
        } else {
            let ext = std::path::Path::new(path)
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let glyph = match ext.as_str() {
                "exe" | "lnk" => '\u{e8a9}',
                "png" | "jpg" | "webp" => '\u{eb9f}',
                "" => '\u{e8b7}',
                _ => '\u{e8a5}',
            };
            c.icon(b, glyph, accent)
        }
    })
}
fn load(path: &str) -> Option<Thumbnail> {
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bmp = factory
            .GetImage(SIZE { cx: 40, cy: 40 }, SIIGBF_ICONONLY)
            .ok()?;
        let result = (|| {
            let mut info = BITMAP::default();
            if GetObjectW(
                bmp.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut info as *mut BITMAP).cast()),
            ) == 0
            {
                return None;
            }
            let (w, h) = (info.bmWidth as u32, info.bmHeight.unsigned_abs());
            if w == 0 || h == 0 || w > 256 || h > 256 {
                return None;
            }
            let mut pixels = vec![0; (w * h * 4) as usize];
            let mut data = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = GetDC(None);
            let lines = GetDIBits(
                dc,
                bmp,
                0,
                h,
                Some(pixels.as_mut_ptr().cast()),
                &mut data,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            if lines != h as i32 || !pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0) {
                return None;
            }
            Some(Thumbnail { w, h, pixels })
        })();
        let _ = DeleteObject(bmp.into());
        result
    }
}
#[cfg(test)]
pub(crate) fn example(path: &str) {
    CACHE.with_borrow_mut(|cache| {
        cache.items.insert(path.into(), load(path));
    });
}
#[test]
#[ignore = "local shell icon"]
fn shell_icon() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    assert!(load(r"C:\Windows\explorer.exe").is_some());
}
