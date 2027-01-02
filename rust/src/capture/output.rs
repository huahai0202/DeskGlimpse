//! Clipboard, Save As, and an on-demand PNG for shell drag and drop.
use image::{ImageEncoder, RgbaImage};
use std::{fs::File, path::PathBuf};
use windows::{
    Win32::{Foundation::HWND, System::Com::*, UI::Shell::*},
    core::{HSTRING, w},
};

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(w: HWND) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, h: isize) -> isize;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, len: usize) -> isize;
    fn GlobalLock(h: isize) -> *mut u8;
    fn GlobalUnlock(h: isize) -> i32;
    fn GlobalFree(h: isize) -> isize;
}
fn header(img: &RgbaImage) -> windows::Win32::Graphics::Gdi::BITMAPINFOHEADER {
    use windows::Win32::Graphics::Gdi::*;
    BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as _,
        biWidth: img.width() as i32,
        biHeight: img.height() as i32,
        biPlanes: 1,
        biBitCount: 32,
        biSizeImage: img.len() as _,
        ..Default::default()
    }
}
pub(super) fn copy(w: HWND, img: &RgbaImage) -> bool {
    unsafe {
        let head = header(img);
        let n = head.biSize as usize;
        let mem = GlobalAlloc(2, n + img.len());
        if mem == 0 {
            return false;
        }
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            GlobalFree(mem);
            return false;
        }
        ptr.cast::<windows::Win32::Graphics::Gdi::BITMAPINFOHEADER>()
            .write(head);
        let stride = img.width() as usize * 4;
        for (y, row) in img.chunks_exact(stride).rev().enumerate() {
            std::ptr::copy_nonoverlapping(row.as_ptr(), ptr.add(n + y * stride), stride);
        }
        GlobalUnlock(mem);
        for _ in 0..5 {
            if OpenClipboard(w) != 0 {
                let ok = EmptyClipboard() != 0 && SetClipboardData(8, mem) != 0; // CF_DIB transfers ownership on success.
                CloseClipboard();
                if ok {
                    return true;
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        GlobalFree(mem);
        false
    }
}
fn name() -> String {
    chrono::Local::now()
        .format("DeskGlimpse-%Y%m%d-%H%M%S-%3f.png")
        .to_string()
}
pub(crate) fn png(mut img: RgbaImage) -> image::ImageResult<Vec<u8>> {
    use image::codecs::png::*;
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub).write_image(
        &img,
        img.width(),
        img.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(bytes)
}
pub(super) fn choose(w: HWND) -> windows::core::Result<PathBuf> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(
            FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
        )?;
        d.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
            pszName: w!("PNG 图片"),
            pszSpec: w!("*.png"),
        }])?;
        d.SetDefaultExtension(w!("png"))?;
        d.SetFileName(&HSTRING::from(name()))?;
        d.Show(Some(w))?;
        let path = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(out?))
    }
}
pub(super) fn save(path: PathBuf, img: RgbaImage) -> bool {
    let Ok(bytes) = png(img) else { return false };
    std::fs::write(path, bytes).is_ok()
}
// Some drop targets open the file asynchronously, after DoDragDrop has returned.
struct Pending(PathBuf, std::time::Instant);
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
thread_local! {static FILES:std::cell::RefCell<Vec<Pending>>=const{std::cell::RefCell::new(Vec::new())};}
pub(crate) fn cleanup() {
    FILES.with_borrow_mut(Vec::clear);
}
pub(crate) fn expire() {
    FILES.with_borrow_mut(|files| files.retain(|f| f.1.elapsed().as_secs() < 600));
}
pub(super) fn drag(img: RgbaImage) -> bool {
    png(img).is_ok_and(|bytes| drag_png(&bytes))
}
pub(crate) fn drag_png(bytes: &[u8]) -> bool {
    use std::io::Write;
    let path = std::env::temp_dir().join(name());
    let Ok(mut file) = File::create_new(&path) else {
        return false;
    };
    let pending = Pending(path, std::time::Instant::now());
    let result = file.write_all(bytes);
    drop(file);
    if result.is_err() || crate::components::extras::drag_file(&pending.0).is_err() {
        return false;
    }
    FILES.with_borrow_mut(|files| files.push(pending));
    true
}
#[test]
fn export_preserves_channels_and_size() {
    let img = RgbaImage::from_pixel(31, 25, image::Rgba([1, 2, 240, 255]));
    assert_eq!(header(&img).biSizeImage, 31 * 25 * 4);
    let decoded = image::load_from_memory(&png(img).unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(decoded.dimensions(), (31, 25));
    assert_eq!(decoded.get_pixel(0, 0).0, [240, 2, 1, 255]);
}
