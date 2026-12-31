//! Windows Mobile Hotspot. Never read credentials or change the saved network configuration.
use crate::{V, json};
use windows::{
    Networking::{
        Connectivity::NetworkInformation,
        NetworkOperators::{
            NetworkOperatorTetheringManager as Manager, TetheringOperationStatus as Status,
            TetheringOperationalState as State,
        },
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

pub fn target(command: &str) -> Option<bool> {
    match command {
        "hotspot_on" => Some(true),
        "hotspot_off" => Some(false),
        _ => None,
    }
}

fn describe(state: State, clients: Option<u32>) -> V {
    match state {
        State::On => {
            json!({"on":true,"text":clients.map_or_else(||"已开启".into(),|n|format!("已连接 {n} 台"))})
        }
        State::Off => json!({"on":false,"text":"已关闭"}),
        State::InTransition => json!({"text":"切换中"}),
        _ => json!({"text":"状态未知"}),
    }
}

fn read_or_apply(target: Option<bool>) -> windows::core::Result<V> {
    let profile = NetworkInformation::GetInternetConnectionProfile()?;
    let manager = Manager::CreateFromConnectionProfile(&profile)?;
    let state = manager.TetheringOperationalState()?;
    // A stale click must never reverse a change made in Windows Settings.
    let operation = match (target, state) {
        (Some(true), State::Off) => Some(manager.StartTetheringAsync()?),
        (Some(false), State::On) => Some(manager.StopTetheringAsync()?),
        _ => None,
    };
    if let Some(op) = operation {
        let status = op.get()?.Status()?;
        let message = match status {
            Status::Success | Status::AlreadyOn | Status::OperationInProgress => None,
            Status::WiFiDeviceOff => Some("请开启 WLAN"),
            Status::NetworkLimitedConnectivity => Some("网络受限"),
            Status::BandInterference => Some("请更换频段"),
            _ => Some("切换失败"),
        };
        if let Some(reason) = message {
            return Ok(json!({"text":reason,"error":true}));
        }
    }
    let current = if target.is_some() {
        manager.TetheringOperationalState()?
    } else {
        state
    };
    let clients = if current == State::On {
        manager.ClientCount().ok()
    } else {
        None
    };
    Ok(describe(current, clients))
}

pub fn query(target: Option<bool>) -> V {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return json!({"text":"接口不可用","error":true});
    }
    let result = read_or_apply(target);
    unsafe { RoUninitialize() };
    result.unwrap_or_else(
        |_| json!({"text":if target.is_some() {"切换失败"} else {"热点不可用"},"error":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_commands_only() {
        assert_eq!(target("hotspot_on"), Some(true));
        assert_eq!(target("hotspot_off"), Some(false));
        for cmd in ["", "hotspot_settings", "show", "hide", "refresh_rest"] {
            assert_eq!(target(cmd), None);
        }
        assert_eq!(describe(State::On, Some(2))["text"], "已连接 2 台");
        assert_eq!(describe(State::Off, None)["on"], false);
        assert!(describe(State::InTransition, None)["on"].is_null());
    }
    #[test]
    #[ignore = "read local Windows hotspot state without changing it"]
    fn local_hotspot() {
        let status = query(None);
        println!("{status}");
        assert!(status["text"].is_string());
    }
}
