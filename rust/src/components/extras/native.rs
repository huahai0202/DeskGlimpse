use crate::{V, json};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Storage::FileSystem::*,
        System::{Com::*, Ole::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, s, w},
};

pub fn browse(folder: bool) -> Vec<PathBuf> {
    unsafe {
        let Ok(dialog) =
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        else {
            return vec![];
        };
        let flags = FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_ALLOWMULTISELECT
            | FOS_NODEREFERENCELINKS
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT
            | if folder {
                FOS_PICKFOLDERS
            } else {
                FOS_FILEMUSTEXIST
            };
        if dialog.SetOptions(flags).is_err() || dialog.Show(None).is_err() {
            return vec![];
        }
        let Ok(items) = dialog.GetResults() else {
            return vec![];
        };
        (0..items.GetCount().unwrap_or(0).min(64))
            .filter_map(|i| {
                let path = items
                    .GetItemAt(i)
                    .ok()?
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .ok()?;
                let value = path.to_string().ok();
                CoTaskMemFree(Some(path.0.cast()));
                value.map(PathBuf::from)
            })
            .collect()
    }
}

pub fn open(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    unsafe {
        ShellExecuteW(
            None,
            None,
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWNORMAL,
        )
        .0 as usize
            > 32
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, len: usize) -> isize;
    fn GlobalLock(h: isize) -> *mut u8;
    fn GlobalUnlock(h: isize) -> i32;
    fn GlobalFree(h: isize) -> isize;
}

fn unicode_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_UNICODETEXT.0,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

fn text_data(text: &str) -> windows::core::Result<IDataObject> {
    let wide = crate::devices::wide(text);
    unsafe {
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        let mem = GlobalAlloc(2, wide.len() * 2);
        if mem == 0 {
            return Err(E_OUTOFMEMORY.into());
        }
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            GlobalFree(mem);
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
        GlobalUnlock(mem);
        let medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 {
                hGlobal: HGLOBAL(mem as _),
            },
            ..Default::default()
        };
        // The data object takes ownership only on success.
        if let Err(e) = data.SetData(&unicode_format(), &medium, true) {
            GlobalFree(mem);
            return Err(e);
        }
        Ok(data)
    }
}
pub fn drag_text(text: &str) -> windows::core::Result<()> {
    let data = text_data(text)?;
    unsafe {
        SHDoDragDrop(None, &data, None, DROPEFFECT_COPY)?;
    }
    Ok(())
}
#[test]
fn unicode_drag_round_trip() {
    unsafe {
        OleInitialize(None).unwrap();
        let text = "中文 📝\r\n第二行  ".repeat(24);
        let data = text_data(&text).unwrap();
        let format = unicode_format();
        data.QueryGetData(&format).ok().unwrap();
        let mut result = data.GetData(&format).unwrap();
        let handle = result.u.hGlobal.0 as isize;
        let ptr = GlobalLock(handle);
        assert!(!ptr.is_null());
        let actual = windows::core::PCWSTR(ptr.cast()).to_string().unwrap();
        GlobalUnlock(handle);
        ReleaseStgMedium(&mut result);
        drop(data);
        OleUninitialize();
        assert_eq!(actual, text);
    }
}

fn file_data(path: &Path) -> windows::core::Result<IDataObject> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}
#[test]
fn shell_file_offers_hdrop_without_changing_clipboard() {
    unsafe {
        OleInitialize(None).unwrap();
        let data = file_data(&std::env::current_exe().unwrap()).unwrap();
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        let result = data.QueryGetData(&format);
        drop(data);
        OleUninitialize();
        result.ok().unwrap();
    }
}
pub fn copy_file(path: &Path) -> windows::core::Result<()> {
    unsafe {
        let data = file_data(path)?;
        OleSetClipboard(&data)?;
        OleFlushClipboard()
    }
}
pub fn drag(path: &Path) -> windows::core::Result<()> {
    unsafe {
        let data = file_data(path)?;
        SHDoDragDrop(None, &data, None, DROPEFFECT_COPY)?;
        Ok(())
    }
}

fn eject(root: &str) -> windows::core::Result<()> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(root), None)?;
        let context: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
        let menu = CreatePopupMenu()?;
        let result = context
            .QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL)
            .ok()
            .and_then(|_| {
                context.InvokeCommand(&CMINVOKECOMMANDINFO {
                    cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                    lpVerb: s!("Eject"),
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                })
            });
        let _ = DestroyMenu(menu);
        result
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Disk {
    number: u32,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Partition {
    disk_number: u32,
    drive_letter: Option<u16>,
}

fn usb_letters() -> Vec<u16> {
    let Ok(con) = wmi::WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage") else {
        return vec![];
    };
    let disks = con
        .raw_query::<Disk>("SELECT Number FROM MSFT_Disk WHERE BusType = 7")
        .unwrap_or_default();
    if disks.is_empty() {
        return vec![];
    }
    con.raw_query::<Partition>("SELECT DiskNumber, DriveLetter FROM MSFT_Partition")
        .unwrap_or_default()
        .into_iter()
        .filter(|p| disks.iter().any(|d| p.disk_number == d.number))
        .filter_map(|p| p.drive_letter)
        .collect()
}
pub(crate) fn usb(command: &str) -> V {
    let mut rows = Vec::new();
    let mut result = V::Null;
    let letters = usb_letters();
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i) as char;
            let root = format!("{letter}:\\");
            let path = HSTRING::from(&root);
            let kind = GetDriveTypeW(&path);
            if kind != 2 && !(kind == 3 && letters.contains(&(letter as u16))) {
                continue;
            }
            let mut label = [0u16; 261];
            let mut serial = 0;
            if GetVolumeInformationW(&path, Some(&mut label), Some(&mut serial), None, None, None)
                .is_err()
            {
                continue;
            }
            let name =
                String::from_utf16_lossy(label.split(|n| *n == 0).next().unwrap_or_default());
            let (mut free, mut total) = (0, 0);
            if GetDiskFreeSpaceExW(&path, Some(&mut free), Some(&mut total), None).is_err()
                || total == 0
            {
                continue;
            }
            let key = format!("{letter}-{serial}");
            if command.strip_prefix("eject:") == Some(key.as_str()) {
                result = json!(if eject(&root).is_ok() {
                    "已请求弹出，请等待系统提示"
                } else {
                    "弹出失败，请关闭占用文件后重试"
                });
            }
            rows.push(json!({"id":key,"root":root,"name":format!("{letter}:  {}",if name.is_empty(){"移动存储"}else{&name}),"sub":format!("可用 {:.1} / {:.1} GB",free as f64/1073741824.,total as f64/1073741824.)}));
        }
    }
    if command.starts_with("eject:") && result.is_null() {
        result = json!("设备已变化，请刷新")
    }
    json!({"rows":rows,"eject":result})
}

pub fn copy(value: &str) -> bool {
    use windows::ApplicationModel::DataTransfer::*;
    DataPackage::new()
        .and_then(|p| {
            p.SetText(&HSTRING::from(value))?;
            Clipboard::SetContent(&p)?;
            Clipboard::Flush()
        })
        .is_ok()
}

pub fn pick() -> Option<String> {
    unsafe {
        // A nearly transparent window consumes the click instead of activating what is below.
        let layer = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            None,
            WS_POPUP | WINDOW_STYLE(0x0100), // SS_NOTIFY makes STATIC receive pointer input.
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            None,
            None,
            None,
            None,
        )
        .ok()?;
        if SetLayeredWindowAttributes(layer, COLORREF(0), 1, LWA_ALPHA).is_err() {
            let _ = DestroyWindow(layer);
            return None;
        }
        let _ = ShowWindow(layer, SW_SHOWNORMAL);
        let cursor = LoadCursorW(None, IDC_CROSS).ok();
        let start = std::time::Instant::now();
        let mut point = None;
        'pick: while start.elapsed().as_secs() < 45 {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                match msg.message {
                    WM_CLOSE | WM_QUIT | WM_RBUTTONDOWN => break 'pick,
                    WM_KEYDOWN if msg.wParam.0 == 27 => break 'pick,
                    WM_LBUTTONDOWN => {
                        point = Some((msg.pt.x, msg.pt.y));
                        break 'pick;
                    }
                    _ => {}
                }
                let _ = DispatchMessageW(&msg);
            }
            if let Some(cursor) = cursor {
                SetCursor(Some(cursor));
            }
            if GetAsyncKeyState(27) < 0 || GetAsyncKeyState(2) < 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let _ = DestroyWindow(layer);
        let (x, y) = point?;
        let dc = GetDC(None);
        let pixel = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        if pixel == u32::MAX {
            return None;
        }
        let [r, g, b, _] = pixel.to_le_bytes();
        Some(format!("#{r:02X}{g:02X}{b:02X}"))
    }
}
