use crate::components::{self, Probe, Sampler, Source};
use crate::{
    Msg, Proxy, V,
    devices::wide,
    grid::{arg, has},
    json, sound,
};
use chrono::{Datelike, Duration as Days, Local, NaiveDate, NaiveTime, Timelike};
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        NetworkManagement::IpHelper::*,
        Networking::WinSock::AF_INET,
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{Performance::*, SystemInformation::*},
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    },
    core::{PCWSTR, w},
};

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: isize,
        verb: *const u16,
        path: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
pub(crate) fn open_settings(uri: PCWSTR) {
    unsafe {
        ShellExecuteW(
            0,
            w!("open").as_ptr(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}
struct Perf {
    query: PDH_HQUERY,
    cpu: PDH_HCOUNTER,
    gpu: PDH_HCOUNTER,
}
impl Drop for Perf {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Perf {
    fn new() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut obj = Self {
                query,
                cpu: Default::default(),
                gpu: Default::default(),
            };
            PdhAddEnglishCounterW(
                query,
                w!(r"\Processor(_Total)\% Processor Time"),
                0,
                &mut obj.cpu,
            );
            PdhAddEnglishCounterW(
                query,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut obj.gpu,
            );
            PdhCollectQueryData(query);
            Some(obj)
        }
    }
    fn sample(&self) -> V {
        unsafe {
            let mut m = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            let _ = GlobalMemoryStatusEx(&mut m);
            PdhCollectQueryData(self.query);
            let mut v = PDH_FMT_COUNTERVALUE::default();
            let cpu = if PdhGetFormattedCounterValue(self.cpu, PDH_FMT_DOUBLE, None, &mut v) == 0
                && v.CStatus <= 1
            {
                format!("{:.0}%", v.Anonymous.doubleValue)
            } else {
                "—".into()
            };
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(self.gpu, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            let mut engines = HashMap::new();
            if (1..8_388_608).contains(&bytes) {
                let mut a = vec![
                    PDH_FMT_COUNTERVALUE_ITEM_W::default();
                    (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
                ];
                if PdhGetFormattedCounterArrayW(
                    self.gpu,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    Some(a.as_mut_ptr()),
                ) == 0
                {
                    for item in a.iter().take(count as usize) {
                        if item.FmtValue.CStatus <= 1 && !item.szName.is_null() {
                            let name = item.szName.to_string().unwrap_or_default();
                            let engine = name.split_once("_luid_").map_or(name.as_str(), |a| a.1);
                            *engines.entry(engine.to_owned()).or_insert(0f64) +=
                                item.FmtValue.Anonymous.doubleValue;
                        }
                    }
                }
            }
            let gpu = engines
                .into_values()
                .reduce(f64::max)
                .map_or("—".into(), |v| format!("{:.0}%", v.min(100.)));
            json!({"text":format!("CPU {cpu}   GPU {gpu}"),"sub":format!("内存  {}%  ·  {:.1} GB 可用",m.dwMemoryLoad,m.ullAvailPhys as f64/1073741824.),"progress":m.dwMemoryLoad as f32/100.})
        }
    }
}
#[derive(Default)]
struct Traffic {
    last: HashMap<u32, (u64, u64)>,
    at: Option<Instant>,
    history: [f64; 28],
}
impl Traffic {
    fn sample(&mut self, adapter: &str) -> V {
        unsafe {
            let mut table = std::ptr::null_mut();
            if GetIfTable2(&mut table).is_err() {
                return text("无法获取网络接口");
            }
            let mut next = HashMap::new();
            let (mut down, mut up) = (0, 0);
            let mut interfaces = Vec::new();
            let rows = std::slice::from_raw_parts(
                std::ptr::addr_of!((*table).Table).cast::<MIB_IF_ROW2>(),
                (*table).NumEntries as usize,
            );
            for r in rows {
                if !matches!(r.Type, 6 | 71 | 243 | 244) {
                    continue;
                }
                let end = r
                    .Alias
                    .iter()
                    .position(|&ch| ch == 0)
                    .unwrap_or(r.Alias.len());
                let name = String::from_utf16_lossy(&r.Alias[..end]);
                let selected = adapter.is_empty() || adapter == name;
                if !name.is_empty() {
                    interfaces.push(name);
                }
                if !selected || r.OperStatus.0 != 1 {
                    continue;
                }
                if let Some(&(a, b)) = self.last.get(&r.InterfaceIndex) {
                    down += r.InOctets.saturating_sub(a);
                    up += r.OutOctets.saturating_sub(b)
                }
                next.insert(r.InterfaceIndex, (r.InOctets, r.OutOctets));
            }
            FreeMibTable(table.cast());
            self.last = next;
            let elapsed = self
                .at
                .replace(Instant::now())
                .map_or(1., |t| t.elapsed().as_secs_f64().max(0.1));
            let speed = |n: u64| {
                let v = n as f64 / elapsed / 1024.;
                if v >= 1024. {
                    format!("{:.1} MB/s", v / 1024.)
                } else {
                    format!("{v:.0} KB/s")
                }
            };
            self.history.rotate_left(1);
            self.history[27] = (down + up) as f64 / elapsed;
            let max = self.history.iter().copied().fold(1024., f64::max);
            json!({"text":format!("↓ {}   ↑ {}",speed(down),speed(up)),"interfaces":interfaces,"down":down as f64 / elapsed,"up":up as f64 / elapsed,"bars":self.history.map(|x|x/max)})
        }
    }
}
fn text(t: impl Into<String>) -> V {
    json!({"text":t.into()})
}
fn local_address(ip: Ipv4Addr) -> bool {
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetUnicastIpAddressTable(AF_INET, &mut table).is_err() {
            return false;
        }
        let entries = std::slice::from_raw_parts(
            std::ptr::addr_of!((*table).Table).cast::<MIB_UNICASTIPADDRESS_ROW>(),
            (*table).NumEntries as usize,
        );
        let found = entries
            .iter()
            .any(|row| row.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes() == ip.octets());
        FreeMibTable(table.cast());
        found
    }
}
fn gateway() -> Option<Ipv4Addr> {
    // Among active IPv4 default routes Windows prefers the lowest combined metric.
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetIpForwardTable2(AF_INET, &mut table).is_err() {
            return None;
        }
        let routes = std::slice::from_raw_parts(
            std::ptr::addr_of!((*table).Table).cast::<MIB_IPFORWARD_ROW2>(),
            (*table).NumEntries as usize,
        );
        let best = routes
            .iter()
            .filter(|r| r.DestinationPrefix.PrefixLength == 0 && !r.Loopback)
            .filter_map(|r| {
                let ip = Ipv4Addr::from(r.NextHop.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
                let mut iface = MIB_IPINTERFACE_ROW {
                    Family: AF_INET,
                    InterfaceIndex: r.InterfaceIndex,
                    ..Default::default()
                };
                if ip.is_unspecified()
                    || GetIpInterfaceEntry(&mut iface).is_err()
                    || !iface.Connected
                {
                    return None;
                }
                Some((r.Metric.saturating_add(iface.Metric), ip))
            })
            .min();
        FreeMibTable(table.cast());
        best.map(|(_, ip)| ip)
    }
}
fn ping_target(
    host: &str,
    local: impl FnOnce(Ipv4Addr) -> bool,
) -> Result<Option<Ipv4Addr>, &'static str> {
    let host = host.trim();
    if host.is_empty() {
        return Ok(None);
    }
    let ip = host.parse::<Ipv4Addr>().map_err(|_| "请设置 IPv4 地址")?;
    if ip.is_multicast() || ip.is_broadcast() || ip.is_unspecified() {
        return Err("地址无效");
    }
    Ok((!ip.is_loopback() && !local(ip)).then_some(ip))
}
fn latency(elapsed: Duration) -> String {
    if elapsed < Duration::from_micros(10) {
        return "<0.01 ms".into();
    }
    format!("{:.2} ms", elapsed.as_secs_f64() * 1000.)
}
fn chatgpt_probe() -> V {
    let Some(client) = crate::http::agent(Duration::from_secs(6)) else {
        return json!({"text":"TLS 初始化失败","sub":"ChatGPT"});
    };
    // A fresh connection includes the proxy tunnel and TLS. No browser cookies or API tokens.
    let req = client
        .head("https://chatgpt.com/")
        .set("User-Agent", "DeskGlimpse")
        .set("Connection", "close");
    let started = Instant::now();
    let reply = req.call();
    let elapsed = started.elapsed();
    let status = match reply {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(code, _)) => code,
        Err(_) => {
            return json!({"text":if elapsed>=Duration::from_millis(5900){"请求超时"}else{"连接失败"},"sub":"ChatGPT · HTTPS"});
        }
    };
    let sub = if (200..300).contains(&status) {
        "ChatGPT · HTTPS".to_string()
    } else {
        format!("ChatGPT · HTTP {status}")
    };
    json!({"text":latency(elapsed),"sub":sub,"status":status})
}
fn ping(host: &str) -> V {
    if host.trim().eq_ignore_ascii_case("chatgpt.com") {
        return chatgpt_probe();
    }

    let (ip, sub) = match ping_target(host, local_address) {
        Ok(Some(ip)) => (ip, ip.to_string()),
        Ok(None) => match gateway() {
            Some(ip) => (ip, format!("网关 · {ip}")),
            None => return text("未找到网关"),
        },
        Err(msg) => return text(msg),
    };
    unsafe {
        let Ok(h) = IcmpCreateFile() else {
            return text("无法测速");
        };
        let mut reply = [0u64; 64];
        let packet = [0u8; 16];
        // RoundTripTime is integer milliseconds. Time only the synchronous echo call.
        let started = Instant::now();
        let ok = IcmpSendEcho(
            h,
            u32::from_ne_bytes(ip.octets()),
            packet.as_ptr().cast(),
            16,
            None,
            reply.as_mut_ptr().cast(),
            512,
            950,
        );
        let elapsed = started.elapsed();
        let _ = IcmpCloseHandle(h);
        let r = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        if ok == 0 || r.Status != 0 {
            return json!({"text":"超时或未响应","sub":sub});
        }
        json!({"text":latency(elapsed),"sub":sub})
    }
}
fn disk_sample(rows: &V, tick: usize) -> V {
    match rows.as_array() {
        Some(a) if !a.is_empty() => a[tick % a.len()].clone(),
        Some(_) => text("无可用分区"),
        None => text("正在读取磁盘…"),
    }
}

fn disks(spec: &str) -> V {
    let mut rows = Vec::new();
    for l in spec
        .to_ascii_uppercase()
        .chars()
        .filter(char::is_ascii_uppercase)
        .take(26)
    {
        let (mut avail, mut total) = (0, 0);
        if unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide(&format!("{l}:\\")).as_ptr()),
                Some(&mut avail),
                Some(&mut total),
                None,
            )
        }
        .is_ok()
            && total != 0
        {
            rows.push(json!({"title":format!("{l} 盘 · 可用空间"),"text":format!("{:.1} / {:.0} GB",avail as f64/1073741824.,total as f64/1073741824.),"sub":format!("已用 {:.0}%",100.-100.*avail as f64/total as f64),"progress":1.-avail as f64/total as f64}))
        }
    }
    json!(rows)
}
mod temperature;
use temperature::temperature;
fn hhmm(t: u64) -> String {
    format!("{} 小时 {:02} 分", t / 3600, t / 60 % 60)
}
fn countdown(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
fn mins(s: &str, fallback: u64) -> u64 {
    s.trim().parse::<u64>().unwrap_or(fallback).clamp(1, 480) * 60
}
pub(crate) fn schedule(setting: &str, now: NaiveTime) -> V {
    let Some((a, b)) = setting.split_once('-').and_then(|(a, b)| {
        Some((
            NaiveTime::parse_from_str(a.trim(), "%H:%M").ok()?,
            NaiveTime::parse_from_str(b.trim(), "%H:%M").ok()?,
        ))
    }) else {
        return text("请填写 09:00-18:00");
    };
    let start = a.num_seconds_from_midnight();
    let span = (86400 + b.num_seconds_from_midnight() - start) % 86400;
    let elapsed = (86400 + now.num_seconds_from_midnight() - start) % 86400;
    if span == 0 {
        return text("班次时间相同");
    }
    if elapsed >= span {
        return json!({"text":"休息中","sub":format!("距上班 {}",countdown((86400-elapsed) as u64))});
    }
    json!({"text":countdown((span-elapsed) as u64),"sub":setting,"progress":elapsed as f32/span as f32})
}
mod focus;
mod power;
use focus::Focus;
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBeep(kind: u32) -> i32;
}
pub(crate) fn notify() {
    unsafe {
        MessageBeep(0x40);
    }
}
pub(crate) fn preview_focus(spec: &str) -> V {
    Focus::default().view(spec, "")
}
#[derive(Default)]
struct LocalData {
    sit_silent: bool,
    screen_time: crate::components::extras::Usage,
    focus: Focus,
    power: power::Power,
    sitting: Option<Instant>,
    reminded: bool,
    perf: Option<Perf>,
    traffic: Traffic,
}
pub(crate) fn annual_date(date: NaiveDate, today: NaiveDate) -> NaiveDate {
    if date >= today {
        return date;
    }
    (today.year()..=today.year() + 8)
        .filter_map(|year| date.with_year(year))
        .find(|d| *d >= today)
        .unwrap_or(date)
}
pub fn countdown_day(spec: &str, day: NaiveDate) -> V {
    let Some((name, date)) = spec.rsplit_once(' ') else {
        return text("设置名称和日期");
    };
    let Ok(d) = date.parse::<NaiveDate>() else {
        return text("日期格式 YYYY-MM-DD");
    };
    let delta = (d - day).num_days();
    let remaining = match delta.cmp(&0) {
        std::cmp::Ordering::Equal => "就是今天".into(),
        std::cmp::Ordering::Greater => format!("还有 {delta} 天"),
        std::cmp::Ordering::Less => format!("已过 {} 天", -delta),
    };
    json!({"title":name,"text":remaining,"sub":date})
}

impl LocalData {
    fn measure(&mut self, k: Sampler, spec: &str, cmd: &str) -> V {
        let t = Local::now();
        let day = t.date_naive();
        match k {
            Sampler::Power => self.power.sample(cmd),
            Sampler::Net => self.traffic.sample(spec),
            Sampler::Perf => {
                if self.perf.is_none() {
                    self.perf = Perf::new()
                }
                self.perf
                    .as_ref()
                    .map_or_else(|| text("计数器不可用"), Perf::sample)
            }
            Sampler::Uptime => {
                let elapsed = unsafe { GetTickCount64() };
                let boot = t - Days::milliseconds(elapsed as i64);
                let format = if boot.date_naive() == day {
                    "今天 %H:%M 启动"
                } else {
                    "%m/%d %H:%M 启动"
                };
                json!({"text":hhmm(elapsed / 1000),"sub":boot.format(format).to_string()})
            }
            Sampler::Days => countdown_day(spec, day),
            Sampler::Work => schedule(spec, t.time()),
            Sampler::Holiday => crate::calendar::next_rest(day).map_or_else(
                || text("暂无标休安排"),
                |(d, title)| {
                    let remaining = if d == day {
                        "今天休息".into()
                    } else {
                        format!("还有 {} 天", (d - day).num_days())
                    };
                    json!({"title":title,"text":remaining,"sub":d.to_string()})
                },
            ),
            Sampler::Focus => self.focus.view(spec, cmd),
            Sampler::Sit => self.sit(spec, cmd),
            Sampler::Year => {
                let f = t.num_seconds_from_midnight() as f32 / 86400.;
                let first = day.with_day(1).unwrap();
                let next = (first + Days::days(32)).with_day(1).unwrap();
                let length = (next - first).num_days();
                let y = (day.ordinal0() as f32 + f) / if day.leap_year() { 366. } else { 365. };
                let sub = format!(
                    "今日 {:.0}%   本月 {:.0}%",
                    (f * 100.).floor(),
                    ((day.day0() as f32 + f) * 100. / length as f32).floor()
                );
                json!({"text":format!("今年 {:.1}%",(y*1000.).floor()/10.),"sub":sub,"progress":y})
            }
            Sampler::ScreenTime => self.screen_time.sample(),
            Sampler::Language => crate::components::extras::language(cmd),
            Sampler::Volume => {
                let mut output = sound::volume(false, if cmd == "mic" { "" } else { cmd })
                    .unwrap_or_else(|_| text("不可用"));
                output["input"] = sound::volume(true, if cmd == "mic" { cmd } else { "" })
                    .unwrap_or_else(|_| text("不可用"));
                output
            }
        }
    }
    fn sit(&mut self, spec: &str, cmd: &str) -> V {
        let mut li = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            ..Default::default()
        };
        let idle = unsafe {
            GetLastInputInfo(&mut li).as_bool()
                && (GetTickCount64() as u32).wrapping_sub(li.dwTime) > 180_000
        };
        if idle || cmd == "sit" {
            self.sitting = None;
            self.reminded = false
        }
        let seconds = self
            .sitting
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs();
        let due = seconds >= mins(spec, 45);
        if due && !self.reminded {
            if !self.sit_silent {
                notify();
            }
            self.reminded = true
        }
        let label = if due {
            "起来活动一下".into()
        } else {
            format!("已使用 {} 分钟", seconds / 60)
        };
        json!({"text":label,"progress":seconds as f64/mins(spec,45) as f64,"sub":"点击重置 · 空闲 3 分钟重置"})
    }
}
type Job = (u64, &'static str, V);
enum Request {
    Configure(u64, V),
    Command(String),
}
fn worker_config(p: &V) -> V {
    let mut ids: Vec<_> = components::enabled(p)
        .filter(|c| c.source.worker())
        .map(|c| c.id)
        .collect();
    if ids.is_empty() {
        return V::Null;
    }
    ids.sort_unstable();
    let args: serde_json::Map<_, _> = ids
        .iter()
        .map(|&id| (id.to_string(), json!(arg(p, id))))
        .collect();
    json!({"Grid":{"slot":1,"sets":[ids],"args":args},"Eco":p["Eco"],"PingSeconds":p["PingSeconds"],"FocusAuto":p["FocusAuto"],"FocusLong":p["FocusLong"],"FocusSound":p["FocusSound"],"SitSound":p["SitSound"]})
}
impl LocalData {
    // Carry state across layout edits only while the source remains active.
    fn reconcile(&mut self, old: &V, new: &V) {
        let keep = |id| has(new, id) && has(old, id) && arg(new, id) == arg(old, id);
        if !keep("focus") {
            self.focus = Focus::default();
        }
        if !keep("screenTime") {
            self.screen_time = Default::default();
        }
        if !keep("sit") {
            self.sitting = None;
            self.reminded = false;
        }
        if !keep("perf") {
            self.perf = None;
        }
        if !keep("net") {
            self.traffic = Traffic::default();
        }
    }
}

#[derive(Default)]
pub struct Hub {
    codex_visible: bool,
    tx: Option<Sender<Request>>,
    hidden: bool,
    pub values: V,
    pub generation: u64,
    config: V,
}
impl Hub {
    pub fn codex_visible(&mut self, visible: bool) {
        if self.codex_visible != visible {
            self.codex_visible = visible;
            self.command(if visible { "quota:on" } else { "quota:off" });
        }
    }
    pub fn visibility(&mut self, visible: bool) {
        let hidden = !visible;
        if self.hidden != hidden {
            self.hidden = hidden;
            self.command(if hidden { "hide" } else { "show" })
        }
    }
    pub fn dispatch(&self, p: &V, cmd: &str) {
        let Some((id, op)) = cmd.split_once(':') else {
            return;
        };
        if has(p, id) && has(&self.config, id) && arg(p, id) == arg(&self.config, id) {
            if id == "volume" && matches!(op, "up" | "down") {
                let step = p["VolumeStep"].as_u64().unwrap_or(5).clamp(1, 20);
                self.command(&format!("{id}:{op}:{step}"));
            } else {
                self.command(&format!("{id}:{op}"));
            }
        }
    }
    pub fn sync(&mut self, p: &V, proxy: &Proxy) {
        let snapshot = worker_config(p);
        if self.config == snapshot {
            return;
        }
        self.generation += 1;
        if let Some(map) = self.values.as_object_mut() {
            map.retain(|k, _| has(&snapshot, k) && arg(&snapshot, k) == arg(&self.config, k));
        }
        self.config = snapshot;
        if self.config.is_null() {
            self.tx = None;
            self.values = V::Null;
            return;
        }
        if let Some(tx) = &self.tx
            && tx
                .send(Request::Configure(self.generation, self.config.clone()))
                .is_ok()
        {
            return;
        }
        self.codex_visible = false;
        self.hidden = false;
        let (tx, rx) = mpsc::channel();
        self.tx = Some(tx);
        let generation = self.generation;
        let proxy = proxy.clone();
        let config = self.config.clone();
        thread::spawn(move || run(config, proxy, generation, rx));
    }
    pub fn command(&self, cmd: &str) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Request::Command(cmd.into()));
        }
    }
}
fn run(mut p: V, proxy: Proxy, mut generation: u64, rx: mpsc::Receiver<Request>) {
    use windows::Win32::System::Com::*;
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let mut local = LocalData::default();
    let mut meter = None;
    let (tx, results) = mpsc::channel::<Job>();
    let mut due = HashMap::new();
    let mut pending = std::collections::HashSet::new();
    let mut usb_request = None;
    let mut vals = json!({});
    let mut disk_rows = V::Null;
    let mut old = V::Null;
    let mut enabled: Vec<_> = crate::components::enabled(&p)
        .filter(|c| c.source.worker())
        .collect();
    let mut codex = None;
    let mut quota_visible = false;
    let mut hidden = false;
    let mut next = Instant::now();
    let mut audio_retry = next;
    let mut hotspot_due = next;
    let mut command = String::new();
    loop {
        let now = Instant::now();
        match command.as_str() {
            "quota:on" => quota_visible = true,
            "quota:off" => quota_visible = false,
            "hide" => {
                hidden = true;
                meter = None;
                local.perf = None;
                local.traffic = Traffic::default();
            }
            "show" => {
                hidden = false;
                audio_retry = now;
            }
            _ => {}
        }
        let spectrum = !hidden && has(&p, "spectrum");
        while let Ok((epoch, key, data)) = results.try_recv() {
            if epoch != generation {
                continue;
            }
            pending.remove(key);
            if key == "codex" {
                let interval = data["interval"].as_u64().unwrap_or(60);
                vals[key] = data;
                due.insert(key, now + Duration::from_secs(interval));
                continue;
            }
            if key == "hotspot" {
                hotspot_due = now + Duration::from_secs(if data["error"] == true { 6 } else { 1 });
            }
            if key == "usb" && data["eject"].is_string() {
                due.insert(key, now + Duration::from_secs(2));
            }
            if key == "disk" {
                disk_rows = data;
                next = now;
                continue;
            }
            vals[key] = data;
        }
        if now >= next || !command.is_empty() {
            next = now + Duration::from_secs(1);
            let tick = (Local::now().timestamp() / 5) as usize;
            for component in &enabled {
                let k = component.id;
                if hidden
                    && !matches!(
                        component.source,
                        Source::Sample(Sampler::Sit | Sampler::Focus | Sampler::ScreenTime)
                    )
                {
                    continue;
                }
                let action = command
                    .split_once(':')
                    .filter(|(owner, _)| *owner == k)
                    .map_or("", |(_, op)| op);
                if component.source == Source::Codex {
                    let manual = action == "refresh";
                    if (manual || (quota_visible && due.get(k).is_none_or(|t| now >= *t)))
                        && pending.insert(k)
                    {
                        vals[k]["busy"] = json!(true);
                        let worker =
                            codex.get_or_insert_with(|| components::codex::worker(tx.clone()));
                        if worker.send((generation, manual)).is_err() {
                            codex = None;
                            pending.remove(k);
                            vals[k]["busy"] = json!(false);
                        }
                    }
                    continue;
                }
                if component.source == Source::Hotspot {
                    if action == "hotspot_settings" {
                        open_settings(w!("ms-settings:network-mobilehotspot"));
                    }
                    if let Some(target) = crate::hotspot::target(action) {
                        if pending.insert(k) {
                            vals[k] = text(if target {
                                "正在开启"
                            } else {
                                "正在关闭"
                            });
                            let tx = tx.clone();
                            thread::spawn(move || {
                                let result = crate::hotspot::query(Some(target));
                                let _ = tx.send((generation, k, result));
                            });
                        }
                    } else if !pending.contains(k) && (now >= hotspot_due || command == "show") {
                        vals[k] = crate::hotspot::query(None);
                        hotspot_due =
                            now + Duration::from_secs(if vals[k]["on"] == false { 5 } else { 2 });
                    }
                    continue;
                }
                let spec = arg(&p, k);
                if let Source::Slow(interval, probe) = component.source {
                    let interval = if k == "ping" {
                        p["PingSeconds"].as_u64().unwrap_or(interval).clamp(5, 120)
                    } else {
                        interval
                    };
                    let key = k;
                    if probe == Probe::Usb && action.starts_with("eject:") {
                        usb_request = Some((now, action.to_owned()));
                    }
                    if (due.get(key).is_none_or(|t| now >= *t)
                        || (probe == Probe::Usb && (!action.is_empty() || usb_request.is_some())))
                        && pending.insert(key)
                    {
                        due.insert(key, now + Duration::from_secs(interval));
                        let tx = tx.clone();
                        let spec = if probe == Probe::Usb {
                            usb_request
                                .take()
                                .filter(|(t, _)| t.elapsed() < Duration::from_secs(5))
                                .map(|(_, cmd)| cmd)
                                .unwrap_or_default()
                        } else {
                            spec.to_owned()
                        };
                        thread::spawn(move || {
                            let res = match probe {
                                Probe::Ping => ping(&spec),
                                Probe::Temp => temperature(),
                                Probe::Usb => components::extras::usb(&spec),
                                Probe::Disk => disks(&spec),
                            };
                            let _ = tx.send((generation, key, res));
                        });
                    }
                    if probe == Probe::Disk {
                        vals[k] = disk_sample(&disk_rows, tick);
                    }
                } else if let Source::Sample(sample) = component.source {
                    local.focus.auto = p["FocusAuto"] == true;
                    local.focus.long_breaks = p["FocusLong"] != false;
                    local.focus.silent = p["FocusSound"] == false;
                    local.sit_silent = p["SitSound"] == false;
                    vals[k] = local.measure(sample, spec, action)
                }
            }
        }
        if spectrum {
            if meter.is_none() && now >= audio_retry {
                meter = sound::Meter::new();
                audio_retry = now + Duration::from_secs(5)
            }
            if let Some(bands) = meter.as_mut().and_then(|m| m.poll().ok()) {
                vals["spectrum"] = bands
            } else {
                meter = None;
                vals["spectrum"] = text("系统输出不可用")
            }
        }
        if old != vals {
            if proxy
                .send_event(Msg::Samples(generation, vals.clone()))
                .is_err()
            {
                break;
            }
            old = vals.clone();
        }
        let wait = if spectrum {
            Duration::from_millis(if p["Eco"] == true { 180 } else { 65 })
        } else {
            next.saturating_duration_since(Instant::now())
        };
        let wait = if pending.contains("codex") {
            wait.min(Duration::from_millis(90))
        } else {
            wait
        };
        command = match rx.recv_timeout(wait) {
            Ok(Request::Command(s)) => s,
            Ok(Request::Configure(epoch, config)) => {
                local.reconcile(&p, &config);
                if !has(&config, "disk") || arg(&p, "disk") != arg(&config, "disk") {
                    disk_rows = V::Null;
                }
                if !has(&config, "spectrum") {
                    meter = None;
                }
                vals.as_object_mut()
                    .unwrap()
                    .retain(|id, _| has(&config, id) && arg(&p, id) == arg(&config, id));
                p = config;
                generation = epoch;
                enabled = components::enabled(&p)
                    .filter(|c| c.source.worker())
                    .collect();
                if !has(&p, "codex") {
                    codex = None;
                }
                due.retain(|key, _| *key == "codex" && codex.is_some());
                if pending.contains("codex") && codex.is_some() {
                    due.remove("codex");
                    vals["codex"]["busy"] = json!(false);
                }
                pending.clear();
                usb_request = None;
                old = V::Null;
                hotspot_due = Instant::now();
                audio_retry = hotspot_due;
                "configure".into()
            }
            Err(mpsc::RecvTimeoutError::Timeout) => String::new(),
            Err(_) => break,
        }
    }
    drop(meter);
    drop(local);
    if initialized {
        unsafe { CoUninitialize() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sampler(id: &str) -> Sampler {
        let Source::Sample(k) = components::get(id).unwrap().source else {
            panic!("{id}")
        };
        k
    }
    #[test]
    fn timer_survives_unrelated_edits_and_is_released_on_removal() {
        let mut p = crate::config::defaults();
        assert!(worker_config(&p).is_null());
        let mut local = LocalData::default();
        local.focus.view("25/5", "focus");
        let deadline = local.focus.deadline.unwrap();
        p["Grid"]["sets"][0] = json!(["focus", "Clock", "net"]);
        let before = worker_config(&p);
        p["Grid"]["sets"][0] = json!(["net", "Audio", "focus"]);
        assert_eq!(worker_config(&p), before);
        p["Grid"]["sets"][0] = json!(["focus", "temp"]);
        let after = worker_config(&p);
        local.reconcile(&before, &after);
        assert_eq!(local.focus.deadline, Some(deadline));
        p["Grid"]["sets"][0] = json!(["temp"]);
        local.reconcile(&after, &worker_config(&p));
        assert!(local.focus.deadline.is_none());
    }
    #[test]
    fn day_and_night_shifts() {
        let time = NaiveTime::from_hms_opt(23, 30, 0).unwrap();
        assert_eq!(schedule("21:00-06:00", time)["text"], "06:30:00");
        assert_eq!(schedule("08:00-17:30", time)["text"], "休息中");
        assert_eq!(schedule("23:30-23:30", time)["text"], "班次时间相同");
        assert!(schedule("bad", time)["progress"].is_null());
    }
    #[test]
    fn disk_never_publishes_an_array_or_blank() {
        let rows = json!([{"text":"C"},{"text":"D"}]);
        for (i, drive) in ["C", "D", "C"].iter().enumerate() {
            assert_eq!(disk_sample(&rows, i)["text"], *drive);
        }
        for rows in [V::Null, json!([])] {
            assert!(!disk_sample(&rows, 0)["text"].as_str().unwrap().is_empty());
        }
    }
    #[test]
    fn timer_pause_and_reset() {
        let mut f = Focus::default();
        assert_eq!(f.view("22/4", "focus")["sub"], "暂停");
        f.deadline = Some(Instant::now() + Duration::from_secs(120));
        assert_eq!(f.view("22/4", "focus")["text"], "02:00");
        assert!(f.deadline.is_none());
        assert_eq!(f.view("22/4", "reset")["text"], "22:00");
    }
    #[test]
    fn chatgpt_selection_preserves_ip() {
        let mut p = crate::config::defaults();
        p["Grid"]["sets"][0] = json!(["ping"]);
        p["Grid"]["args"]["ping"] = json!("192.168.1.1");
        let c = components::get("ping").unwrap();
        c.select(&mut p, 1);
        assert_eq!(arg(&worker_config(&p), "ping"), "chatgpt.com");
        assert_eq!(c.selection(&p), 1);
        c.select(&mut p, 0);
        assert_eq!(arg(&worker_config(&p), "ping"), "192.168.1.1");
    }
    #[test]
    #[ignore = "opt-in ChatGPT connectivity diagnostic"]
    fn chatgpt_live() {
        if std::env::var_os("DESKGLIMPSE_TEST_CHATGPT").is_none() {
            return;
        }
        let reply = ping("chatgpt.com");
        println!("{reply}");
        assert!(reply["status"].is_number());
    }
    #[test]
    fn ping_routes_and_precision() {
        let ip = Ipv4Addr::new(192, 168, 1, 10);
        for host in ["", "127.0.0.1", "192.168.1.10"] {
            assert_eq!(ping_target(host, |a| a == ip), Ok(None));
        }
        assert_eq!(
            ping_target(" 192.168.1.1 ", |a| a == ip),
            Ok(Some(Ipv4Addr::new(192, 168, 1, 1)))
        );
        for host in ["0.0.0.0", "bad", "255.255.255.255", "224.0.0.1"] {
            assert!(ping_target(host, |_| false).is_err());
        }
        assert_eq!(latency(Duration::ZERO), "<0.01 ms");
        assert_eq!(latency(Duration::from_micros(241)), "0.24 ms");
        assert_eq!(latency(Duration::from_millis(12)), "12.00 ms");
    }
    #[test]
    #[ignore = "local ICMP diagnostic using a supplied adapter address"]
    fn ping_adapter() {
        let Ok(addr) = std::env::var("DESKGLIMPSE_TEST_ADAPTER") else {
            return;
        };
        assert!(local_address(addr.parse().unwrap()));
        let gw = gateway().unwrap().to_string();
        for host in [addr.as_str(), "", &gw] {
            let v = ping(host);
            println!("{host} -> {v}");
            assert!(v["sub"].as_str().unwrap().ends_with(&gw));
            assert!(v["text"].as_str().unwrap().ends_with(" ms"));
        }
    }
    #[test]
    fn local_sources() {
        let mut local = LocalData::default();
        for id in [
            "net", "days", "year", "uptime", "sit", "work", "focus", "holiday",
        ] {
            assert!(
                local.measure(sampler(id), arg(&V::Null, id), "")["text"].is_string(),
                "{id}"
            );
        }
    }
    #[test]
    #[ignore = "local read-only diagnostics"]
    fn local_machine() {
        use windows::Win32::System::Com::*;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut local = LocalData::default();
        let _ = local.measure(Sampler::Perf, "", "");
        let mut meter = sound::Meter::new();
        local.measure(Sampler::Net, "", "");
        thread::sleep(Duration::from_millis(1100));
        for k in ["net", "perf", "volume", "uptime"] {
            println!("{k} {}", local.measure(sampler(k), "", ""))
        }
        println!(
            "Loopback: {:?}",
            meter
                .as_mut()
                .and_then(|m| m.poll().ok())
                .and_then(|v| v.as_array().map(Vec::len))
        );
        println!(
            "Disk rows {} · temp {} · ping {}",
            disks("CE").as_array().unwrap().len(),
            temperature(),
            ping("127.0.0.1")
        );
    }
}

#[test]
fn annual_events_respect_leap_days() {
    let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    assert_eq!(
        annual_date(date(2024, 2, 29), date(2027, 1, 1)),
        date(2028, 2, 29)
    );
    assert_eq!(
        annual_date(date(2023, 1, 1), date(2027, 1, 1)),
        date(2027, 1, 1)
    );
    assert_eq!(
        annual_date(date(2028, 5, 3), date(2027, 1, 1)),
        date(2028, 5, 3)
    );
}
