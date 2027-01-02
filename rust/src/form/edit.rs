use super::bounds;
use crate::{devices::wide, paint::*};
use tao::window::Window;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
// The desktop and settings are layered windows. Host a real EDIT in an owned
// popup so IME, selection, password masking and the native caret still work.
const INPUT_CLASS: PCWSTR = w!("DeskGlimpse.Input");
const INPUT_BG: COLORREF = COLORREF(0x0036271a);
const INPUT_TEXT: COLORREF = COLORREF(0x00fffaf7);
const INPUT_EDGE: COLORREF = COLORREF(0x00f7c488);

unsafe extern "system" fn input_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let dc = HDC(wp.0 as _);
                SetTextColor(dc, INPUT_TEXT);
                SetBkColor(dc, INPUT_BG);
                SetDCBrushColor(dc, INPUT_BG);
                LRESULT(GetStockObject(DC_BRUSH).0 as _)
            }
            WM_PAINT | WM_PRINTCLIENT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = if msg == WM_PAINT {
                    BeginPaint(h, &mut ps)
                } else {
                    HDC(wp.0 as _)
                };
                let mut rect = RECT::default();
                let _ = GetClientRect(h, &mut rect);
                let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
                SetDCBrushColor(dc, INPUT_BG);
                FillRect(dc, &rect, brush);
                let region = CreateRectRgn(0, 0, 0, 0);
                if !region.0.is_null() {
                    if GetWindowRgn(h, region) != RGN_ERROR {
                        SetDCBrushColor(dc, INPUT_EDGE);
                        let border = GetWindowLongPtrW(h, GWLP_USERDATA).max(1) as i32;
                        let _ = FrameRgn(dc, region, brush, border, border);
                    }
                    let _ = DeleteObject(region.into());
                }
                if msg == WM_PAINT {
                    let _ = EndPaint(h, &ps);
                }
                LRESULT(0)
            }
            WM_SETFOCUS | WM_LBUTTONDOWN => {
                if let Ok(child) = GetWindow(h, GW_CHILD) {
                    let _ = SetFocus(Some(child));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                // Route Alt+F4 through the same cancellation path as Escape.
                if let Ok(child) = GetWindow(h, GW_CHILD) {
                    let _ = PostMessageW(Some(child), WM_KEYDOWN, WPARAM(27), LPARAM(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
pub struct Edit {
    host: HWND,
    control: HWND,
    pub(super) key: String,
    font: HFONT,
}
impl Drop for Edit {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.host);
            let _ = DeleteObject(self.font.into());
        }
    }
}
impl Edit {
    pub fn focused(&self) -> bool {
        unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() == self.control }
    }
    pub fn numeric(&self) -> Option<&str> {
        (bounds(&self.key).1 != 0).then_some(&self.key)
    }
    pub(crate) fn content(&self) -> String {
        let mut buf = [0u16; 513];
        let len = unsafe { GetWindowTextW(self.control, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }
    pub(crate) fn open(win: &Window, b: Box4, k: &str, v: &str, family: &str) -> Option<Self> {
        unsafe {
            let owner = hwnd(win);
            let instance = HINSTANCE(GetWindowLongPtrW(owner, GWLP_HINSTANCE) as _);
            static REGISTER: std::sync::Once = std::sync::Once::new();
            REGISTER.call_once(|| {
                RegisterClassW(&WNDCLASSW {
                    hInstance: instance,
                    lpfnWndProc: Some(input_proc),
                    lpszClassName: INPUT_CLASS,
                    hCursor: LoadCursorW(None, IDC_IBEAM).unwrap_or_default(),
                    ..Default::default()
                });
            });
            let z = win.scale_factor() as f32;
            let px = |n: f32| (n * z).round() as i32;
            let mut p = POINT {
                x: px(b[0]),
                y: px(b[1]),
            };
            let (width, height) = (px(b[0] + b[2]) - p.x, (px(b[1] + b[3]) - p.y).max(px(28.)));
            let _ = ClientToScreen(owner, &mut p);
            let host = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                INPUT_CLASS,
                None,
                WS_POPUP | WS_CLIPCHILDREN,
                p.x,
                p.y,
                width,
                height,
                Some(owner),
                None,
                Some(instance),
                None,
            )
            .ok()?;
            let mut edit = Self {
                host,
                control: HWND::default(),
                key: k.into(),
                font: HFONT::default(),
            };
            SetWindowLongPtrW(host, GWLP_USERDATA, px(1.).max(1) as isize);
            let diameter = px(16.).min(height);
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
            if !region.0.is_null() && SetWindowRgn(host, Some(region), false) == 0 {
                let _ = DeleteObject(region.into());
            }
            let numeric =
                bounds(k).1 != 0 || k.starts_with("part:focus:") || k.starts_with("part:sit:");
            let flags = if numeric {
                ES_NUMBER | ES_CENTER
            } else if k == "key" {
                ES_PASSWORD
            } else {
                0
            };
            let pad = px(if numeric { 4. } else { 10. });
            edit.font = CreateFontW(
                -px(13.5),
                0,
                0,
                0,
                if numeric { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                PCWSTR(wide(family).as_ptr()),
            );
            let dc = GetDC(Some(host));
            let old = SelectObject(dc, edit.font.into());
            let mut metrics = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut metrics);
            SelectObject(dc, old);
            ReleaseDC(Some(host), dc);
            let line = (metrics.tmHeight + 2).max(px(17.)).min(height - 4);
            let h = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                PCWSTR(wide(v).as_ptr()),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_AUTOHSCROLL | flags) as u32),
                pad,
                (height - line) / 2,
                (width - pad * 2).max(1),
                line,
                Some(host),
                None,
                Some(instance),
                None,
            )
            .ok()?;
            edit.control = h;
            let _ = SendMessageW(h, WM_SETFONT, Some(WPARAM(edit.font.0 as _)), None);
            let _ = SendMessageW(h, 0xd3, Some(WPARAM(3)), Some(LPARAM(0))); // EM_SETMARGINS
            let _ = SendMessageW(
                h,
                0xc5,
                Some(WPARAM(match k {
                    "annotation" => 160,
                    "part:days:0" => 120,
                    "part:days:1" => 12,
                    k if k.starts_with("part:work:") => 8,
                    k if k.starts_with("extra:") => 262,
                    "key" => 256,
                    "host" | "MusicDir" => 262,
                    "query" => 72,
                    "memo" | "new_memo" | "event_name" => 80,
                    "AudioName" => 20,
                    _ => 4,
                })),
                None,
            );
            let _ = ShowWindow(host, SW_SHOW);
            let _ = SetFocus(Some(h));
            let _ = SendMessageW(h, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
            Some(edit)
        }
    }
}
