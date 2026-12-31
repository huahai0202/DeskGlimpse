//! SCM-only process. Reads the existing Flydigi driver's fixed GamePadInfo report.
use crate::{battery_cache, devices};
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use windows_sys::Win32::System::Services::*;
use winreg::{RegKey, RegValue, enums::*};
static STOP: AtomicBool = AtomicBool::new(false);
const NAME: &str = "DeskGlimpseBattery";
unsafe extern "system" fn control(code: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match code {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => STOP.store(true, Ordering::Release),
        SERVICE_CONTROL_INTERROGATE => (),
        _ => return 120,
    }
    0
}
fn report(h: SERVICE_STATUS_HANDLE, state: u32, error: u32) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
        } else {
            0
        },
        dwWin32ExitCode: error,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: if state == SERVICE_STOP_PENDING {
            2000
        } else {
            0
        },
    };
    unsafe {
        SetServiceStatus(h, &status);
    }
}
fn run(h: SERVICE_STATUS_HANDLE) -> std::io::Result<()> {
    use battery_cache::*;
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey_with_options_flags(
        PATH,
        REG_OPTION_VOLATILE,
        KEY_SET_VALUE,
    )?;
    let _ = key.delete_value(VALUE);
    report(h, SERVICE_RUNNING, 0);
    let mut last_good = None;
    while !STOP.load(Ordering::Acquire) {
        if let Some((pct, power)) = devices::query_receiver() {
            let mut bytes = ticks().to_le_bytes().to_vec();
            bytes.extend([pct as u8, power.map(u8::from).unwrap_or(2)]);
            key.set_raw_value(
                VALUE,
                &RegValue {
                    bytes,
                    vtype: REG_BINARY,
                },
            )?;
            last_good = Some(ticks());
        } else if last_good
            .is_some_and(|at| ticks().saturating_sub(at) >= crate::battery_cache::MAX_AGE_MS)
        {
            // Leave the original timestamp intact across transient filter timeouts.
            let _ = key.delete_value(VALUE);
            last_good = None;
        }
        for _ in 0..12 {
            if STOP.load(Ordering::Acquire) {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
    report(h, SERVICE_STOP_PENDING, 0);
    let _ = key.delete_value(VALUE);
    Ok(())
}
unsafe extern "system" fn service_main(_: u32, _: *mut *mut u16) {
    let name = devices::wide(NAME);
    let h = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(control), ptr::null()) };
    if h.is_null() {
        return;
    }
    let error = match std::panic::catch_unwind(|| run(h)) {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.raw_os_error().unwrap_or(1) as u32,
        Err(_) => 1064,
    };
    report(h, SERVICE_STOPPED, error)
}
pub fn dispatch() {
    let mut name = devices::wide(NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: ptr::null_mut(),
            lpServiceProc: None,
        },
    ];
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        std::process::exit(1)
    }
}
