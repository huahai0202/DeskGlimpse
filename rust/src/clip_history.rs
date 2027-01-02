//! Read current files and Windows history on demand. Nothing is persisted.
use crate::{V, json};
use windows::{
    ApplicationModel::DataTransfer::*,
    Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize},
};
fn preview(text: &str) -> String {
    text.chars()
        .take(96)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .into()
}
#[derive(Debug)]
pub struct Thumbnail {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}
pub type Images = std::collections::HashMap<String, Thumbnail>;
#[link(name = "user32")]
unsafe extern "system" {
    fn GetClipboardSequenceNumber() -> u32;
    fn OpenClipboard(hwnd: windows::Win32::Foundation::HWND) -> i32;
    fn CloseClipboard() -> i32;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
    fn GetClipboardData(format: u32) -> *mut std::ffi::c_void;
}
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

fn dimensions(w: u32, h: u32) -> Option<(u32, u32)> {
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 64 * 1024 * 1024 {
        return None;
    }
    let scale = (256. / w as f64).min(88. / h as f64).min(1.);
    Some((
        (w as f64 * scale).round().max(1.) as u32,
        (h as f64 * scale).round().max(1.) as u32,
    ))
}
fn decoder(data: &DataPackageView) -> Option<windows::Graphics::Imaging::BitmapDecoder> {
    use windows::Graphics::Imaging::*;
    let stream = data
        .GetBitmapAsync()
        .ok()?
        .get()
        .ok()?
        .OpenReadAsync()
        .ok()?
        .get()
        .ok()?;
    BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()
}

#[derive(Debug)]
pub enum DragContent {
    Text(String),
    Png(Vec<u8>),
}

fn original(data: &DataPackageView, kind: &str) -> Option<DragContent> {
    use windows::Graphics::Imaging::*;
    match kind {
        "text" => Some(DragContent::Text(
            data.GetTextAsync().ok()?.get().ok()?.to_string(),
        )),
        "image" => {
            let decoder = decoder(data)?;
            let (w, h) = (decoder.PixelWidth().ok()?, decoder.PixelHeight().ok()?);
            dimensions(w, h)?;
            // Same BGRA layout as capture::png, without thumbnail scaling or premultiplication.
            let pixels = decoder
                .GetPixelDataTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Straight,
                    &BitmapTransform::new().ok()?,
                    ExifOrientationMode::IgnoreExifOrientation,
                    ColorManagementMode::ColorManageToSRgb,
                )
                .ok()?
                .get()
                .ok()?
                .DetachPixelData()
                .ok()?;
            let img = image::RgbaImage::from_raw(w, h, pixels.to_vec())?;
            Some(DragContent::Png(crate::capture::png(img).ok()?))
        }
        _ => None,
    }
}

// Resolve the same item, even when another application has just copied something else.
pub fn drag_content(id: &str, kind: &str) -> Option<DragContent> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED).ok()? };
    let result = (|| {
        let history = Clipboard::GetHistoryItemsAsync().ok()?.get().ok()?;
        let items = history.Items().ok()?;
        for i in 0..items.Size().ok()? {
            let Ok(item) = items.GetAt(i) else { continue };
            if item.Id().is_ok_and(|v| v == id) {
                return original(&item.Content().ok()?, kind);
            }
        }
        None
    })();
    unsafe { RoUninitialize() };
    result
}
fn thumbnail(data: &DataPackageView) -> Option<(Thumbnail, String)> {
    use windows::Graphics::Imaging::*;
    let decoder = decoder(data)?;
    let (width, height) = (decoder.PixelWidth().ok()?, decoder.PixelHeight().ok()?);
    let (w, h) = dimensions(width, height)?;
    let transform = BitmapTransform::new().ok()?;
    transform.SetScaledWidth(w).ok()?;
    transform.SetScaledHeight(h).ok()?;
    let bytes = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )
        .ok()?
        .get()
        .ok()?
        .DetachPixelData()
        .ok()?;
    if bytes.len() != (w * h * 4) as usize {
        return None;
    }
    Some((
        Thumbnail {
            w,
            h,
            pixels: bytes.to_vec(),
        },
        format!("{width} × {height}"),
    ))
}
fn current_files() -> Vec<String> {
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    const CF_HDROP: u32 = 15;
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    let mut paths = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 {
            return paths;
        }
        for _ in 0..5 {
            if OpenClipboard(Default::default()) == 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }
            let _guard = Open;
            let drop = HDROP(GetClipboardData(CF_HDROP));
            if drop.0.is_null() {
                break;
            }
            for i in 0..DragQueryFileW(drop, u32::MAX, None).min(256) {
                let len = DragQueryFileW(drop, i, None);
                if !(1..=32767).contains(&len) {
                    continue;
                }
                let mut buf = vec![0; len as usize + 1];
                if DragQueryFileW(drop, i, Some(&mut buf)) == len
                    && let Ok(path) = String::from_utf16(&buf[..len as usize])
                {
                    paths.push(path);
                }
            }
            break;
        }
    }
    paths
}

fn append_file(rows: &mut Vec<V>, path: String) {
    let file = std::path::Path::new(&path);
    if !file.is_absolute() || rows.iter().any(|r| r["path"] == path) {
        return;
    }
    let name = file.file_name().and_then(|v| v.to_str()).unwrap_or(&path);
    rows.push(json!({"name":name,"path":path}));
}

#[test]
fn files_are_separate_and_deduplicated() {
    let mut rows = vec![];
    for path in [
        r"C:\甲\资料.txt",
        r"C:\乙\资料.txt",
        r"C:\甲\资料.txt",
        "plain text",
    ] {
        append_file(&mut rows, path.to_owned());
    }
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "资料.txt");
    assert_ne!(rows[0]["path"], rows[1]["path"]);
}

fn history(copy: Option<&str>, images: &mut Images, filter: u64) -> windows::core::Result<V> {
    if !Clipboard::IsHistoryEnabled()? {
        return Ok(json!({"note":"请先按 Win + V 开启系统剪贴板历史"}));
    }
    let history = Clipboard::GetHistoryItemsAsync()?.get()?;
    if history.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(json!({"note":"Windows 暂不允许读取，请重新打开面板"}));
    }
    let items = history.Items()?;
    let mut rows = vec![];
    let mut note = if copy.is_some() {
        "记录已失效，请重新选择"
    } else {
        "点击重新复制 · 来自 Windows 历史"
    };
    for i in 0..items.Size()?.min(25) {
        let Ok(item) = items.GetAt(i) else { continue };
        let Ok(identifier) = item.Id() else { continue };
        let id = identifier.to_string();
        if Some(id.as_str()) == copy {
            note = if Clipboard::SetHistoryItemAsContent(&item)?
                == SetHistoryItemAsContentStatus::Success
            {
                "已复制到剪贴板"
            } else {
                "复制失败，请重试"
            };
        }
        let Ok(data) = item.Content() else { continue };
        if matches!(filter, 0 | 3)
            && data
                .Contains(&StandardDataFormats::StorageItems()?)
                .unwrap_or(false)
        {
            if let Ok(files) = data.GetStorageItemsAsync().and_then(|op| op.get()) {
                for j in 0..files.Size().unwrap_or(0).min(256) {
                    if let Ok(path) = files.GetAt(j).and_then(|file| file.Path()) {
                        append_file(&mut rows, path.to_string());
                    }
                }
            }
            continue;
        }
        if filter == 3 {
            continue;
        }
        let kind;
        let label = if filter != 1
            && data
                .Contains(&StandardDataFormats::Bitmap()?)
                .unwrap_or(false)
        {
            kind = "image";
            if let Some((image, size)) = thumbnail(&data) {
                images.insert(id.clone(), image);
                size
            } else {
                "图片 · 无法预览".into()
            }
        } else if filter != 2
            && data
                .Contains(&StandardDataFormats::Text()?)
                .unwrap_or(false)
        {
            kind = "text";
            let Ok(t) = data.GetTextAsync().and_then(|op| op.get()) else {
                continue;
            };
            preview(&t.to_string())
        } else {
            if filter != 0 {
                continue;
            }
            kind = "other";
            "其他格式".into()
        };
        rows.push(json!({"id":id,"kind":kind,"name":if label.is_empty(){"空白文本"}else{&label}}));
    }
    if rows.is_empty() {
        note = "暂无记录，复制后自动更新"
    }
    Ok(json!({"rows":rows,"note":note}))
}
pub fn read(copy: Option<&str>, filter: u64) -> (V, Images) {
    let fallback = || json!({"note":"系统剪贴板不可用，请按 Win + V 检查"});
    // The Windows clipboard API rejects a multithreaded apartment (0x8000001D).
    if unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.is_err() {
        return (fallback(), Images::new());
    }
    let mut rows = Vec::new();
    if matches!(filter, 0 | 3) {
        for path in current_files() {
            append_file(&mut rows, path);
        }
    }
    let mut images = Images::new();
    let mut result = history(copy, &mut images, filter).unwrap_or_else(|_| fallback());
    unsafe { RoUninitialize() };
    if let Some(history) = result["rows"].as_array_mut() {
        for item in history.drain(..) {
            if let Some(path) = item["path"].as_str() {
                append_file(&mut rows, path.to_owned());
            } else {
                rows.push(item);
            }
        }
    }
    if copy.is_none()
        && rows
            .iter()
            .any(|r| r["path"].is_string() || matches!(r["kind"].as_str(), Some("text" | "image")))
    {
        result["note"] = json!("单击复制 · 按住拖出");
    } else if filter == 3 && rows.is_empty() {
        result["note"] = json!("在资源管理器中复制文件后可拖出");
    }
    result["rows"] = V::Array(rows);
    (result, images)
}
#[test]
fn bounded_clipboard_preview() {
    assert_eq!(preview(" 一行\n两行 "), "一行 两行");
    assert_eq!(preview(&"字".repeat(1024)).chars().count(), 96);
}

#[test]
fn preview_limits() {
    assert_eq!(dimensions(3840, 2160), Some((156, 88)));
    assert_eq!(dimensions(1, 4000), Some((1, 88)));
    assert_eq!(dimensions(0, 80), None);
    assert_eq!(dimensions(u32::MAX, u32::MAX), None);
}

#[test]
fn in_memory_bitmap_preview() {
    use windows::Storage::Streams::{
        DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
    };
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED).unwrap() };
    {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(800, 400, image::Rgba([240, 50, 10, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let stream = InMemoryRandomAccessStream::new().unwrap();
        let writer = DataWriter::new().unwrap();
        writer.WriteBytes(bytes.get_ref()).unwrap();
        stream
            .WriteAsync(&writer.DetachBuffer().unwrap())
            .unwrap()
            .get()
            .unwrap();
        stream.Seek(0).unwrap();
        let package = DataPackage::new().unwrap();
        package
            .SetBitmap(&RandomAccessStreamReference::CreateFromStream(&stream).unwrap())
            .unwrap();
        let (image, label) = thumbnail(&package.GetView().unwrap()).unwrap();
        assert_eq!((image.w, image.h), (176, 88));
        assert_eq!(label, "800 × 400");
        assert_eq!(image.pixels.len(), 176 * 88 * 4);
        assert_eq!(&image.pixels[..4], &[10, 50, 240, 255]);
        let Some(DragContent::Png(png)) = original(&package.GetView().unwrap(), "image") else {
            panic!("missing PNG")
        };
        let full = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(full.dimensions(), (800, 400));
        assert_eq!(full.get_pixel(0, 0).0, [240, 50, 10, 255]);
        let text = "第一行\n第二行 🌏".repeat(50);
        let package = DataPackage::new().unwrap();
        package
            .SetText(&windows::core::HSTRING::from(&text))
            .unwrap();
        let Some(DragContent::Text(long)) = original(&package.GetView().unwrap(), "text") else {
            panic!("missing text")
        };
        assert_eq!(long, text);
    }
    unsafe { RoUninitialize() };
}
