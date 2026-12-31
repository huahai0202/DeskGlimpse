use std::{sync::Arc, time::Duration};

pub fn agent(timeout: Duration) -> Option<ureq::Agent> {
    let mut builder = ureq::AgentBuilder::new().try_proxy_from_env(true);
    // Explorer-launched GUI applications may not inherit a shell's proxy environment.
    if std::env::var_os("HTTPS_PROXY").is_none()
        && std::env::var_os("https_proxy").is_none()
        && let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        && k.get_value::<u32, _>("ProxyEnable").ok() == Some(1)
        && let Ok(server) = k.get_value::<String, _>("ProxyServer")
        && !server.contains([';', '='])
        && let Ok(proxy) = ureq::Proxy::new(&server)
    {
        builder = builder.proxy(proxy)
    }
    Some(
        builder
            .redirects(0)
            .timeout(timeout)
            .tls_connector(Arc::new(native_tls::TlsConnector::new().ok()?))
            .build(),
    )
}
