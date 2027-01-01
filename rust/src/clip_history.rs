//! Use Windows history only on demand. The app never stores full clipboard items.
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
fn thumbnail(data: &DataPackageView) -> Option<(Thumbnail, String)> {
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
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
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
        let label = if filter != 1
            && data
                .Contains(&StandardDataFormats::Bitmap()?)
                .unwrap_or(false)
        {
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
            let Ok(t) = data.GetTextAsync().and_then(|op| op.get()) else {
                continue;
            };
            preview(&t.to_string())
        } else {
            if filter != 0 {
                continue;
            }
            "其他格式".into()
        };
        rows.push(json!({"id":id,"name":if label.is_empty(){"空白文本"}else{&label}}));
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
    let mut images = Images::new();
    let result = history(copy, &mut images, filter);
    unsafe { RoUninitialize() };
    (result.unwrap_or_else(|_| fallback()), images)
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
    }
    unsafe { RoUninitialize() };
}
