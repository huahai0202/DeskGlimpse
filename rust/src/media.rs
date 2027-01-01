//! Metadata and transport controls from Windows global media sessions, off the UI thread.
use crate::V;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
fn apartment() -> Option<Apartment> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).ok()? };
    Some(Apartment)
}
use serde_json::json;
use windows::Media::{
    Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    MediaPlaybackType as Kind,
};

pub type Cover = std::sync::Arc<[u8]>;
pub const SIDE: u32 = 192;
pub fn decode(bytes: &[u8]) -> Option<Cover> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut img = reader
        .decode()
        .ok()?
        .resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mid = SIDE as f32 / 2.;
    let radius = mid * 0.32;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let edge = |z: u32| ((z as f32 + 0.5 - mid).abs() - mid + radius).max(0.);
        let mask = (radius + 0.5 - edge(x).hypot(edge(y))).clamp(0., 1.);
        p[3] = (p[3] as f32 * mask).round() as u8;
        p.0.swap(0, 2);
        for c in 0..3 {
            p[c] = (p[c] as u16 * p[3] as u16 / 255) as u8
        }
    }
    Some(img.into_raw().into())
}
fn thumbnail(s: &Session, expected: &V) -> Option<Cover> {
    use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    if clean(&props.Title().ok()?.to_string()) != expected["title"]
        || clean(&props.Artist().unwrap_or_default().to_string()) != expected["artist"]
    {
        return None;
    }
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = u32::try_from(stream.Size().ok()?).ok()?;
    if !(1..=8 * 1024 * 1024).contains(&size) {
        return None;
    }
    let buf = Buffer::Create(size).ok()?;
    let data = stream
        .GetInputStreamAt(0)
        .ok()?
        .ReadAsync(&buf, size, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let mut bytes = vec![0; data.Length().ok()? as usize];
    DataReader::FromBuffer(&data)
        .ok()?
        .ReadBytes(&mut bytes)
        .ok()?;
    decode(&bytes)
}
fn clean(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}
fn track(session: &Session) -> Option<V> {
    let info = session.GetPlaybackInfo().ok()?;
    let status = info.PlaybackStatus().ok()?;
    if !matches!(status, Status::Playing | Status::Paused) {
        return None;
    }
    let kind = info.PlaybackType().and_then(|v| v.Value()).ok();
    if matches!(kind, Some(Kind::Video | Kind::Image)) {
        return None;
    }
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let kind = props
        .PlaybackType()
        .and_then(|v| v.Value())
        .ok()
        .filter(|k| *k != Kind::Unknown)
        .or(kind);
    let title = clean(&props.Title().ok()?.to_string());
    let artist = clean(&props.Artist().unwrap_or_default().to_string());
    if title.is_empty()
        || matches!(kind, Some(Kind::Video | Kind::Image))
        || kind != Some(Kind::Music) && artist.is_empty()
    {
        return None;
    }
    let controls = info.Controls().ok();
    let playing = status == Status::Playing;
    let enabled = |get: fn(
        &windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackControls,
    ) -> windows::core::Result<bool>| {
        controls.as_ref().and_then(|c| get(c).ok()).unwrap_or(false)
    };
    let direct = if playing {
        enabled(|c| c.IsPauseEnabled())
    } else {
        enabled(|c| c.IsPlayEnabled())
    };
    Some(
        json!({"title":title,"artist":artist,"album":props.AlbumTitle().ok().map(|a|clean(&a.to_string())),"playing":playing,
        "source":session.SourceAppUserModelId().ok().map(|id|id.to_string()),
        "prev":enabled(|c|c.IsPreviousEnabled()),"next":enabled(|c|c.IsNextEnabled()),
        "direct":direct,"toggle":direct || enabled(|c|c.IsPlayPauseToggleEnabled())}),
    )
}
fn priority(v: &V) -> u8 {
    let source = v["source"].as_str().unwrap_or("").to_ascii_lowercase();
    let browser = [
        "chrome",
        "msedge",
        "microsoftedge",
        "firefox",
        "brave",
        "bilibili",
        "opera",
        "vivaldi",
    ]
    .iter()
    .any(|id| source.contains(id));
    2 * u8::from(v["playing"] == true) + u8::from(!browser)
}
fn candidates(manager: &Manager) -> Vec<Session> {
    let mut result = Vec::new();
    if let Ok(current) = manager.GetCurrentSession() {
        result.push(current);
    }
    if let Ok(all) = manager.GetSessions() {
        for i in 0..all.Size().unwrap_or(0).min(16) {
            if let Ok(s) = all.GetAt(i)
                && !result.contains(&s)
            {
                result.push(s);
            }
        }
    }
    result
}
fn preferred(sessions: &[Session]) -> Option<(Session, V)> {
    // Keep system order for equally ranked sessions. Browsers can label videos as music.
    let mut best = None;
    let mut score = 0;
    for s in sessions {
        let Some(v) = track(s) else { continue };
        let rank = priority(&v);
        if best.is_none() || rank > score {
            best = Some((s.clone(), v));
            score = rank;
        }
        if score == 3 {
            break;
        }
    }
    best
}
#[cfg(test)]
fn select(manager: &Manager) -> Option<(Session, V)> {
    preferred(&candidates(manager))
}
fn timeline(s: &Session) -> Option<V> {
    let t = s.GetTimelineProperties().ok()?;
    let start = t.StartTime().ok()?.Duration;
    let end = t.EndTime().ok()?.Duration;
    let duration = end.checked_sub(start)?;
    if !(1..=86400 * 10_000_000).contains(&duration) {
        return None;
    }
    let pos = t.Position().ok()?.Duration.clamp(start, end);
    let updated = t
        .LastUpdatedTime()
        .ok()?
        .UniversalTime
        .saturating_sub(116444736000000000)
        / 10_000;
    let info = s.GetPlaybackInfo().ok()?;
    let rate = info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.);
    let low = t
        .MinSeekTime()
        .map(|v| v.Duration)
        .unwrap_or(start)
        .max(start);
    let high = t.MaxSeekTime().map(|v| v.Duration).unwrap_or(end).min(end);
    let seek = high > low
        && info
            .Controls()
            .and_then(|c| c.IsPlaybackPositionEnabled())
            .unwrap_or(false);
    Some(
        json!({"start":start,"duration":duration,"position":pos-start,"updated":updated,"rate":rate,"seek":seek,"low":low,"high":high}),
    )
}
pub fn progress(m: &V, now: i64) -> Option<(f32, f64)> {
    let t = &m["timeline"];
    let duration = t["duration"].as_i64()? as f64 / 1e7;
    if duration <= 0. {
        return None;
    }
    let position = t["position"].as_i64()? as f64 / 1e7;
    let age = now.saturating_sub(t["updated"].as_i64()?);
    let elapsed = if m["playing"] == true && (0..=86400000).contains(&age) {
        age as f64 / 1000. * t["rate"].as_f64().unwrap_or(1.)
    } else {
        0.
    };
    Some((
        ((position + elapsed) / duration).clamp(0., 1.) as f32,
        duration,
    ))
}
fn seek_target(t: &V, fraction: f64) -> Option<i64> {
    if t["seek"] != true || !fraction.is_finite() {
        return None;
    }
    let time = t["start"]
        .as_i64()?
        .checked_add((fraction.clamp(0., 1.) * t["duration"].as_i64()? as f64).round() as i64)?;
    Some(time.clamp(t["low"].as_i64()?, t["high"].as_i64()?))
}
fn control(session: &Session, cmd: &str, expected: &V) -> Option<bool> {
    let current = track(session)?;
    if &current != expected {
        return None;
    }
    if let Some(f) = cmd.strip_prefix("seek:") {
        let target = seek_target(&timeline(session)?, f.parse().ok()?)?;
        return session
            .TryChangePlaybackPositionAsync(target)
            .ok()?
            .get()
            .ok();
    }
    if current[cmd] != true {
        return None;
    }
    let op = match cmd {
        "prev" => session.TrySkipPreviousAsync(),
        "next" => session.TrySkipNextAsync(),
        "toggle" if current["direct"] != true => session.TryTogglePlayPauseAsync(),
        "toggle" if current["playing"] == true => session.TryPauseAsync(),
        "toggle" => session.TryPlayAsync(),
        _ => return None,
    };
    op.ok()?.get().ok()
}
// Callbacks only signal a refresh. Keep all WinRT queries on the media thread.
struct Listeners(Vec<Box<dyn FnOnce()>>);
impl Drop for Listeners {
    fn drop(&mut self) {
        for remove in self.0.drain(..) {
            remove();
        }
    }
}
macro_rules! listen {
    ($target:expr,$proxy:expr,$($add:ident => $remove:ident),+) => {{
        let mut listeners=Listeners(Vec::new());
        $(
            let proxy=$proxy.clone();
            let callback=windows::Foundation::TypedEventHandler::new(move |_,_|{
                let _=proxy.send_event(crate::Msg::MediaChanged);
                Ok(())
            });
            if let Ok(token)=$target.$add(&callback) {
                let source=(*$target).clone();
                listeners.0.push(Box::new(move||{let _=source.$remove(token);}));
            }
        )+
        listeners
    }};
}
pub fn same_track(a: &V, b: &V) -> bool {
    ["source", "title", "artist", "album"]
        .iter()
        .all(|&key| a[key] == b[key])
}

// Windows may deliver new metadata before replacing the previous timeline.
#[derive(Default)]
struct TrackClock {
    last: V,
    previous: V,
    missing_since: Option<std::time::Instant>,
}
impl TrackClock {
    fn sample(&mut self, changed: bool, raw: Option<V>, settling: bool) -> V {
        if changed && self.last.is_object() {
            self.previous = self.last.take();
            self.missing_since = None;
        }
        let Some(t) = raw else {
            // A transient read failure is not a track change. Never borrow a
            // clock across titles or players, and disable seeking until refreshed.
            if !changed
                && self.last.is_object()
                && self
                    .missing_since
                    .get_or_insert_with(std::time::Instant::now)
                    .elapsed()
                    < std::time::Duration::from_secs(5)
            {
                let mut cached = self.last.clone();
                cached["seek"] = json!(false);
                return cached;
            }
            return if settling && self.previous.is_object() {
                json!({"pending":true})
            } else {
                V::Null
            };
        };
        if self.previous.is_object() && self.previous["duration"] == t["duration"] {
            let identical = self.previous["updated"] == t["updated"]
                && self.previous["position"] == t["position"];
            let continuing = t["position"].as_i64().unwrap_or_default() > 20_000_000
                && t["position"].as_i64() >= self.previous["position"].as_i64();
            if settling && (identical || continuing) {
                return json!({"pending":true});
            }
        }
        self.previous = V::Null;
        self.missing_since = None;
        self.last = t.clone();
        t
    }
}
// Some players reuse the timestamp from the pause when another session
// gives back playback. Count elapsed playback from resume, not from pause.
#[derive(Default)]
struct ResumeClock {
    anchors: std::collections::VecDeque<(V, V, Option<i64>)>,
}
impl ResumeClock {
    fn observe(&mut self, track: &V, raw: &mut V, now: i64) {
        if !raw["position"].is_number() {
            return;
        }
        let index = self
            .anchors
            .iter()
            .position(|(prior, _, _)| prior["source"] == track["source"]);
        if track["playing"] != true {
            if let Some(i) = index {
                self.anchors.remove(i);
            }
            self.anchors.push_front((track.clone(), raw.clone(), None));
            self.anchors.truncate(6);
        } else if let Some(i) = index {
            let (prior, stamp, anchor) = &mut self.anchors[i];
            if same_track(prior, track)
                && ["duration", "updated", "position"]
                    .iter()
                    .all(|&k| stamp[k] == raw[k])
            {
                raw["updated"] = json!(*anchor.get_or_insert(now));
            } else {
                self.anchors.remove(i);
            }
        }
    }
}
pub type Request = (u64, Option<(String, V)>);
pub fn start(proxy: crate::Proxy) -> std::sync::mpsc::Sender<Request> {
    let (tx, rx) = std::sync::mpsc::channel::<Request>();
    std::thread::spawn(move || {
        let Some(_apartment) = apartment() else {
            return;
        };
        let mut manager = None;
        let mut _manager_events = None;
        let mut _session_events = None;
        let mut watched: Vec<(Session, Listeners)> = Vec::new();
        let mut cover: Option<Cover> = None;
        let mut selected: Option<(Session, V)> = None;
        let mut clock = TrackClock::default();
        let mut resume = ResumeClock::default();
        let mut retries = Vec::new().into_iter();
        loop {
            let incoming = if let Some(delay) = retries.next() {
                match rx.recv_timeout(std::time::Duration::from_millis(delay)) {
                    Ok(request) => request,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if proxy.send_event(crate::Msg::MediaChanged).is_err() {
                            break;
                        }
                        // Acknowledge this wake before scheduling the next one.
                        let Ok(request) = rx.recv() else { break };
                        request
                    }
                    Err(_) => break,
                }
            } else if let Ok(request) = rx.recv() {
                request
            } else {
                break;
            };
            let (generation, command) = incoming;
            if let Some((cmd, expected)) = command
                && let Some((s, v)) = &selected
                && v == &expected
                && control(s, &cmd, v) == Some(true)
                && matches!(cmd.as_str(), "next" | "prev")
            {
                retries = vec![40, 90, 180, 350].into_iter();
            }
            if manager.is_none() {
                manager = Manager::RequestAsync().ok().and_then(|a| a.get().ok());
                _manager_events=manager.as_ref().map(|m|listen!(m,proxy,CurrentSessionChanged=>RemoveCurrentSessionChanged,SessionsChanged=>RemoveSessionsChanged));
            }
            let sessions = manager.as_ref().map(candidates).unwrap_or_default();
            // A paused player can resume without a CurrentSessionChanged notification.
            watched.retain(|(s, _)| sessions.contains(s));
            for s in &sessions {
                if !watched.iter().any(|(old, _)| old == s) {
                    let events = listen!(s,proxy,PlaybackInfoChanged=>RemovePlaybackInfoChanged,MediaPropertiesChanged=>RemoveMediaPropertiesChanged);
                    watched.push((s.clone(), events));
                }
            }
            let next = preferred(&sessions);
            let changed = matches!((&selected,&next),(Some((_,a)),Some((_,b))) if !same_track(a,b));
            let switched = selected.as_ref().map(|(s, _)| s) != next.as_ref().map(|(s, _)| s);
            // Timeline metadata belongs to one session. A returning player may reuse the exact
            // position and timestamp from before a browser interruption.
            if switched {
                if let Some((session, track)) = &selected
                    && session
                        .GetPlaybackInfo()
                        .and_then(|info| info.PlaybackStatus())
                        .ok()
                        == Some(Status::Paused)
                    && let Some(mut raw) = timeline(session)
                {
                    let mut paused = track.clone();
                    paused["playing"] = json!(false);
                    resume.observe(&paused, &mut raw, chrono::Utc::now().timestamp_millis());
                }
                clock = TrackClock::default();
            }
            if changed || switched || next.is_none() {
                cover = None;
            }
            if changed || switched && next.is_some() {
                retries = vec![40, 90, 180, 350, 700].into_iter();
            }
            if switched {
                _session_events=next.as_ref().map(|(s,_)|listen!(s,proxy,TimelinePropertiesChanged=>RemoveTimelinePropertiesChanged));
            }
            selected = next;
            if selected.is_none() && manager.as_ref().is_some_and(|m| m.GetSessions().is_err()) {
                _manager_events = None;
                manager = None;
            }
            let mut value = selected.as_ref().map(|(_, v)| v.clone()).unwrap_or(V::Null);
            if let Some((s, _)) = &selected {
                let mut raw = timeline(s);
                if let Some(stamp) = raw.as_mut() {
                    resume.observe(&value, stamp, chrono::Utc::now().timestamp_millis());
                }
                value["timeline"] = clock.sample(changed, raw, retries.len() > 0);
            }
            if proxy
                .send_event(crate::Msg::Music(generation, value, cover.clone()))
                .is_err()
            {
                break;
            }
            // Do not block the first new title / duration on artwork decoding.
            if cover.is_none()
                && let Some((s, v)) = &selected
                && let Some(art) = thumbnail(s, v)
            {
                cover = Some(art.clone());
                if proxy
                    .send_event(crate::Msg::CoverReady(generation, v.clone(), art))
                    .is_err()
                {
                    break;
                }
            }
        }
    });
    tx
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn returning_player_beats_browser() {
        let mut song = json!({"source":"Salt Player for Windows.exe","playing":false});
        let mut web = json!({"source":"Chrome","playing":true});
        assert!(priority(&web) > priority(&song));
        song["playing"] = json!(true);
        assert!(priority(&song) > priority(&web));
        web["playing"] = json!(false);
        assert!(priority(&song) > priority(&web));
    }
    #[test]
    fn unchanged_timestamp_after_interruption() {
        let mut clock = TrackClock::default();
        let t = json!({"duration":1800000000,"position":900000000,"updated":1200});
        clock.sample(false, Some(t.clone()), false);
        assert_eq!(clock.sample(true, Some(t.clone()), true)["pending"], true);
        assert_eq!(clock.sample(false, Some(t.clone()), false), t);
        assert!(progress(&json!({"timeline":t}), 1200).is_some());
    }
    #[test]
    fn resume_after_bilibili_preserves_position() {
        let mut resume = ResumeClock::default();
        let mut salt = json!({"source":"Salt Player for Windows.exe","title":"A","playing":false});
        let t = json!({"duration":2959400000i64,"position":1234260000,"updated":1000});
        resume.observe(&salt, &mut t.clone(), 1000);
        let web = json!({"source":"com.bilibili.bilibiliPC","title":"B","playing":true});
        let mut unrelated = t.clone();
        resume.observe(&web, &mut unrelated, 240000);
        assert_eq!(unrelated, t);
        salt["playing"] = json!(true);
        let mut resumed = t.clone();
        resume.observe(&salt, &mut resumed, 241000);
        assert_eq!(resumed["updated"], 241000);
        let mut next = t.clone();
        resume.observe(&salt, &mut next, 244000);
        assert_eq!(next, resumed);
        next["updated"] = json!(245000);
        next["position"] = json!(1274260000);
        resume.observe(&salt, &mut next, 245100);
        assert_eq!(next["updated"], 245000);
        let mut clock = TrackClock::default();
        clock.sample(false, Some(next), false);
        assert_eq!(clock.sample(false, None, false)["position"], 1274260000);
        assert!(clock.sample(true, None, true)["position"].is_null());
    }
    #[test]
    fn delayed_duration() {
        let mut c = TrackClock::default();
        let old = json!({"duration":1800000000,"position":900000000,"updated":1200});
        let new = json!({"duration":1400000000,"position":0,"updated":1250});
        assert_eq!(c.sample(false, Some(old.clone()), false), old);
        assert_eq!(c.sample(true, Some(old.clone()), true)["pending"], true);
        assert_eq!(c.sample(false, None, true)["pending"], true);
        assert_eq!(c.sample(false, Some(new.clone()), true), new);
        let mut equal_length = new.clone();
        equal_length["updated"] = json!(1350);
        assert_eq!(
            c.sample(true, Some(equal_length.clone()), true),
            equal_length
        );
    }
    #[test]
    fn timeline_math() {
        let mut m = json!({"playing":true,"timeline":{"position":20_000_000,"duration":100_000_000,"updated":1000,"rate":1.5,"start":1_000_000,"low":2_000_000,"high":97_000_000,"seek":true}});
        assert_eq!(progress(&m, 3000), Some((0.5, 10.)));
        assert_eq!(progress(&m, 9000), Some((1., 10.)));
        m["playing"] = json!(false);
        assert_eq!(progress(&m, 3000), Some((0.2, 10.)));
        assert_eq!(seek_target(&m["timeline"], 0.5), Some(51_000_000));
        assert_eq!(seek_target(&m["timeline"], 1.), Some(97_000_000));
        m["timeline"]["seek"] = json!(false);
        assert_eq!(seek_target(&m["timeline"], 0.2), None);
        assert!(progress(&V::Null, 3000).is_none());
    }
    #[test]
    fn cover_pixels() {
        assert!(decode(b"not an image").is_none());
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(48, 25, image::Rgba([240, 50, 10, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let art = decode(png.get_ref()).unwrap();
        assert_eq!(&art[..4], &[0; 4]);
        let center = ((SIDE * SIDE + SIDE) * 2) as usize;
        assert_eq!(&art[center..center + 4], &[10, 50, 240, 255]);
    }
    #[test]
    fn bounded_single_line() {
        assert_eq!(clean("  A  B  "), "A B");
        assert_eq!(clean(&"音".repeat(300)).chars().count(), 160);
    }
    #[test]
    #[ignore]
    fn local_sessions() {
        let _apartment = apartment().unwrap();
        let m = Manager::RequestAsync().unwrap().get().unwrap();
        if let Some((s, v)) = select(&m) {
            println!("cover={}", thumbnail(&s, &v).is_some());
            if let Ok(folder) = std::env::var("DESKGLIMPSE_TEST_MUSIC") {
                let mut track = v.clone();
                track["timeline"] = timeline(&s).unwrap_or(V::Null);
                let (pos, duration) =
                    progress(&track, chrono::Utc::now().timestamp_millis()).expect("timeline");
                let (lines, source) = crate::lyrics::lookup(
                    crate::ui::s(&track["title"]),
                    crate::ui::s(&track["artist"]),
                    duration,
                    false,
                    &folder,
                );
                println!(
                    "source={source}, rows={}, current_chars={}",
                    lines.len(),
                    crate::lyrics::at(&lines, (pos as f64 * duration * 1000.) as i64)
                        .chars()
                        .count()
                );
                assert_eq!(source, "FLAC 内嵌歌词");
            }
        }
        println!(
            "sessions={} track={}",
            m.GetSessions().unwrap().Size().unwrap(),
            select(&m).is_some()
        );
    }
}
