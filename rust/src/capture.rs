//! Native screenshot editor and Windows Snipping Tool shortcuts.
mod editor;
mod output;
pub use editor::Shots;
pub(crate) use output::{cleanup, drag_png, expire, png};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
fn keys(video: bool) -> [INPUT; 6] {
    let key = if video { VK_R } else { VK_S };
    let stroke = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let press = KEYBD_EVENT_FLAGS(0);
    [
        stroke(VK_LWIN, press),
        stroke(VK_SHIFT, press),
        stroke(key, press),
        stroke(key, KEYEVENTF_KEYUP),
        stroke(VK_SHIFT, KEYEVENTF_KEYUP),
        stroke(VK_LWIN, KEYEVENTF_KEYUP),
    ]
}
pub fn start(video: bool) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(160));
        let events = keys(video);
        unsafe {
            if SendInput(&events, size_of::<INPUT>() as i32) != events.len() as u32 {
                let _ = SendInput(&events[3..], size_of::<INPUT>() as i32);
                crate::sources::open_settings(windows::core::w!("ms-screenclip:"));
            }
        }
    });
}
#[test]
fn screen_shortcuts_release_all_keys() {
    for video in [false, true] {
        let e = keys(video);
        unsafe {
            assert_eq!(e[2].Anonymous.ki.wVk, if video { VK_R } else { VK_S });
            for i in 0..3 {
                assert_eq!(e[i].Anonymous.ki.wVk, e[5 - i].Anonymous.ki.wVk);
                assert_eq!(e[5 - i].Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
            }
        }
    }
}
