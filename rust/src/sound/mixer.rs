use super::*;
use std::collections::BTreeMap;
use windows::core::Interface;

// Resolve the current default endpoint for every command. Never address sessions by row number.
pub(super) fn sessions(op: &str) -> Result<V> {
    unsafe {
        let manager: IAudioSessionManager2 = endpoint(false)?.Activate(CLSCTX_ALL, None)?;
        let all = manager.GetSessionEnumerator()?;
        let mut groups = BTreeMap::<String, (String, Vec<ISimpleAudioVolume>)>::new();
        for i in 0..all.GetCount()? {
            let Ok(session) = all.GetSession(i) else {
                continue;
            };
            if session.GetState().ok() == Some(AudioSessionStateExpired) {
                continue;
            }
            let (Ok(info), Ok(volume)) = (
                session.cast::<IAudioSessionControl2>(),
                session.cast::<ISimpleAudioVolume>(),
            ) else {
                continue;
            };
            let Ok(pid) = info.GetProcessId() else {
                continue;
            };
            let (key, name) = if pid == 0 {
                ("system".to_owned(), "系统声音".to_owned())
            } else if let Some(path) = crate::components::extras::process_path(pid) {
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                (path.to_lowercase(), name)
            } else {
                (format!("pid-{pid}"), format!("应用 {pid}"))
            };
            groups
                .entry(key)
                .or_insert_with(|| (name, vec![]))
                .1
                .push(volume);
        }
        let mut rows = vec![];
        for (id, (name, controls)) in groups {
            let mute = controls
                .iter()
                .all(|v| v.GetMute().is_ok_and(|m| m.as_bool()));
            let level = op
                .strip_prefix("appset:")
                .and_then(|s| s.split_once(':'))
                .filter(|(_, key)| *key == id)
                .and_then(|(n, _)| n.parse::<u8>().ok());
            for v in &controls {
                if op.strip_prefix("appmute:") == Some(id.as_str()) {
                    let _ = v.SetMute(!mute, null());
                }
                if let Some(value) = level {
                    let _ = v.SetMasterVolume(value.min(100) as f32 / 100., null());
                }
            }
            let Some(vol) = controls
                .iter()
                .filter_map(|v| v.GetMasterVolume().ok())
                .reduce(f32::max)
            else {
                continue;
            };
            let muted = controls
                .iter()
                .all(|v| v.GetMute().is_ok_and(|m| m.as_bool()));
            rows.push(json!({"name":name,"id":id,"muted":muted,"level":(vol*100.).round() as u32}));
        }
        rows.sort_by_cached_key(|row| row["name"].as_str().unwrap_or_default().to_lowercase());
        Ok(V::Array(rows))
    }
}
