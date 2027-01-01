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
fn history(copy: Option<&str>) -> windows::core::Result<V> {
    if !Clipboard::IsHistoryEnabled()? {
        return Ok(json!({"note":"请先按 Win + V 开启系统剪贴板历史"}));
    }
    let history = Clipboard::GetHistoryItemsAsync()?.get()?;
    if history.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(json!({"note":"Windows 暂不允许读取，请刷新重试"}));
    }
    let items = history.Items()?;
    let mut rows = vec![];
    let mut note = if copy.is_some() {
        "记录已失效，请刷新"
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
        let label = if data
            .Contains(&StandardDataFormats::Text()?)
            .unwrap_or(false)
        {
            let Ok(t) = data.GetTextAsync().and_then(|op| op.get()) else {
                continue;
            };
            preview(&t.to_string())
        } else if data
            .Contains(&StandardDataFormats::Bitmap()?)
            .unwrap_or(false)
        {
            "图片".into()
        } else {
            "其他格式".into()
        };
        rows.push(json!({"id":id,"name":if label.is_empty(){"空白文本"}else{&label}}));
    }
    if rows.is_empty() {
        note = "暂无记录，复制内容后刷新"
    }
    Ok(json!({"rows":rows,"note":note}))
}
pub fn read(copy: Option<&str>) -> V {
    let fallback = || json!({"note":"系统剪贴板不可用，请按 Win + V 检查"});
    // The Windows clipboard API rejects a multithreaded apartment (0x8000001D).
    if unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.is_err() {
        return fallback();
    }
    let result = history(copy);
    unsafe { RoUninitialize() };
    result.unwrap_or_else(|_| fallback())
}
#[test]
fn bounded_clipboard_preview() {
    assert_eq!(preview(" 一行\n两行 "), "一行 两行");
    assert_eq!(preview(&"字".repeat(1024)).chars().count(), 96);
}
