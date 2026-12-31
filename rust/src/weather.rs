use crate::config::*;
use chrono::{DateTime, FixedOffset, Utc};
use serde_json::{Value as V, json};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    sync::Arc,
    time::Duration,
};
pub fn now() -> i64 {
    Utc::now().timestamp()
}
fn cn_utc(t: i64) -> String {
    DateTime::from_timestamp(t, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S.0000000Z")
        .to_string()
}
fn stamp(v: &V) -> i64 {
    v.as_str()
        .and_then(|s| {
            let mut time = s.to_string();
            if time.is_char_boundary(16)
                && matches!(time.as_bytes().get(16), Some(b'Z' | b'+' | b'-'))
            {
                time.insert_str(16, ":00")
            }
            DateTime::parse_from_rfc3339(&time).ok()
        })
        .map(|d| d.timestamp())
        .unwrap_or(0)
}
fn cn(t: i64, fmt: &str) -> String {
    DateTime::from_timestamp(t, 0)
        .unwrap_or_default()
        .with_timezone(&FixedOffset::east_opt(28800).unwrap())
        .format(fmt)
        .to_string()
}
fn arr(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn temp(v: &V) -> Option<i64> {
    let n = v["value"].as_f64()?;
    ((-90.0..=65.0).contains(&n) && matches!(v["unit"].as_str(), None | Some("" | "°C" | "C")))
        .then_some(n.round() as i64)
}
fn fresh(v: &V, t: i64) -> bool {
    (-600..2700).contains(&(t - stamp(&v["validTime"])))
        && temp(&v["temperature"]).is_some()
        && v["condition"].is_object()
}
fn path(p: &V, k: &str) -> String {
    let a = format!("{:.2}", p["Lat"].as_f64().unwrap_or_default());
    let b = format!("{:.2}", p["Lon"].as_f64().unwrap_or_default());
    match k {
        "warning" => format!("/weatheralert/v1/current/{a}/{b}?lang=zh"),
        "minutely" => format!("/v7/minutely/5m?location={b}%2C{a}&lang=zh"),
        _ => format!(
            "/weather/v1/{k}/{a}/{b}?lang=zh{}",
            match k {
                "daily" => "&days=2",
                "hourly" => "&hours=4",
                _ => "",
            }
        ),
    }
}
fn download(p: &V, path: &str) -> Res<V> {
    let api = secret(p)?;
    let url = format!("https://{}{}", p["ApiHost"].as_str().unwrap(), path);
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(8))
        .tls_connector(Arc::new(
            native_tls::TlsConnector::new().map_err(|_| "TLS 初始化失败")?,
        ))
        .build();
    let res = agent
        .get(&url)
        .set("X-QW-Api-Key", &api)
        .set("User-Agent", "DeskGlimpse/4.0")
        .set("Accept-Encoding", "gzip")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(401 | 403, _) => "认证失败，请检查 Host、密钥和权限",
            ureq::Error::Status(402 | 429, _) => "请求受限，请检查额度",
            ureq::Error::Status(404, _) => "请检查 API Host 和地点",
            _ => "天气连接失败",
        })?;
    if res.status() != 200 {
        return Err("天气服务异常");
    }
    let gzip = res.header("Content-Encoding") == Some("gzip");
    let raw = res.into_reader();
    let body: Box<dyn Read> = if gzip {
        Box::new(flate2::read::GzDecoder::new(raw))
    } else {
        raw
    };
    let mut data = Vec::new();
    body.take(131073)
        .read_to_end(&mut data)
        .map_err(|_| "天气响应读取失败")?;
    if data.len() > 131072 {
        return Err("天气响应过大");
    }
    serde_json::from_slice(&data).map_err(|_| "天气数据无效")
}
pub fn fetch(p: &V, k: &str) -> Res<V> {
    let v = download(p, &path(p, k))?;
    if match k {
        "current" => fresh(&v, now()),
        "hourly" => v["hours"].is_array(),
        "daily" => v["days"].is_array(),
        "minutely" => {
            v["code"] == "200"
                && v["minutely"].is_array()
                && (stamp(&v["updateTime"]) - now()).abs() <= 1200
        }
        "warning" => v["alerts"].is_array() || v["metadata"]["zeroResult"] == true,
        _ => false,
    } {
        Ok(v)
    } else {
        Err("未收到有效天气数据")
    }
}
fn number(v: &V) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
pub fn places(p: &V, q: &str) -> Res<V> {
    let q = q.trim();
    let parts: Vec<_> = q.split([',', '，']).map(str::trim).collect();
    if parts.len() > 1 {
        if let [name, a, b] = &parts[..]
            && let (Ok(x), Ok(y)) = (a.parse::<f64>(), b.parse::<f64>())
            && !name.is_empty()
            && name.chars().count() <= 20
            && x.abs() <= 90.
            && y.abs() <= 180.
        {
            return Ok(json!([{"name":name,"lat":x,"lon":y,"adm1":"自定义坐标"}]));
        }
        return Err("请填写城市名,纬度,经度");
    }
    if matches!(q, "宣州" | "宣州区") {
        return Ok(
            json!([{"name":"宣州","lat":30.94658,"lon":118.7495,"adm1":"安徽","adm2":"宣城"}]),
        );
    }
    if !(2..=30).contains(&q.chars().count()) {
        return Err("请输入 2 至 30 个字的城市名");
    }
    let q = if q.chars().count() > 2 {
        q.trim_end_matches('市')
    } else {
        q
    };
    let r = download(
        p,
        &format!(
            "/geo/v2/city/lookup?range=cn&number=10&lang=zh&location={}",
            urlencoding::encode(q)
        ),
    )?;
    let items: Vec<_> = arr(&r["location"])
        .iter()
        .filter(|v| {
            number(&v["lat"]).is_some_and(|n| n.abs() <= 90.)
                && number(&v["lon"]).is_some_and(|n| n.abs() <= 180.)
                && v["name"].is_string()
        })
        .collect();
    if items.is_empty() {
        Err("未找到城市，请检查名称或 GeoAPI 权限")
    } else {
        Ok(json!(items))
    }
}
fn range(d: &V, t: i64) -> Option<[i64; 2]> {
    arr(&d["days"]).iter().find_map(|v| {
        let a = temp(&v["temperatureMin"])?;
        let b = temp(&v["temperatureMax"])?;
        (a <= b && cn(stamp(&v["forecastStartTime"]), "%F") == cn(t, "%F")).then_some([a, b])
    })
}
fn intensity(v: &V, t: i64) -> [Option<f64>; 24] {
    let mut rates = [None; 24];
    if (stamp(&v["updateTime"]) - t).abs() > 1200 {
        return rates;
    }
    for m in arr(&v["minutely"]) {
        let idx = (stamp(&m["fxTime"]) - t / 300 * 300).div_euclid(300);
        if let Some(mm) = number(&m["precip"]).filter(|v| (0.0..10000.).contains(v))
            && (0..24).contains(&idx)
        {
            rates[idx as usize] = if mm == 0. || m["type"] == "rain" {
                Some(mm * 12.)
            } else if m["type"] == "snow" {
                Some(0.)
            } else {
                None
            }
        }
    }
    rates
}
fn rain(h: &V, m: &V, t: i64, threshold: i64) -> Option<(String, String)> {
    for v in arr(&h["hours"]) {
        let at = stamp(&v["forecastTime"]);
        let r = &v["precipitation"];
        let prob = r["probability"].as_f64().unwrap_or(-1.);
        let text = v["condition"]["text"].as_str().unwrap_or("");
        if !(0..3).contains(&(at / 3600 - t / 3600))
            || prob < threshold as f64 / 100.
            || prob > 1.
            || r["type"] == "snow"
            || (r["type"].as_str().unwrap_or("").is_empty()
                && text.contains('雪')
                && !text.contains('雨'))
        {
            continue;
        }
        let mut first = 0;
        let mut end = 0;
        let mut ended = false;
        if (stamp(&m["updateTime"]) - t).abs() <= 1200 {
            for e in arr(&m["minutely"]) {
                let s = stamp(&e["fxTime"]);
                if s < at || s + 300 <= t {
                    continue;
                }
                let Some(mm) = number(&e["precip"]) else {
                    continue;
                };
                if mm <= 0. || e["type"] != "rain" {
                    if first != 0 {
                        ended = s == end;
                        break;
                    }
                    continue;
                }
                if first == 0 {
                    if s >= at + 3600 {
                        break;
                    }
                    first = s
                } else if s != end {
                    break;
                }
                end = s + 300;
            }
        }
        let msg = if first > 0 {
            format!(
                "{}{} 预计有雨",
                cn(first, "%-m月%-d日 %H:%M"),
                if ended {
                    format!("–{}", cn(end, "%H:%M"))
                } else {
                    " 起".into()
                }
            )
        } else {
            format!(
                "{}{}概率 {}%",
                cn(at, "%-m月%-d日 %H时"),
                if r["type"] == "rain" {
                    "降雨"
                } else {
                    "降水"
                },
                (prob * 100.).round()
            )
        };
        return Some((cn(at, "%Y%m%d%H"), msg));
    }
    None
}
fn alerts(v: &V, t: i64) -> Vec<V> {
    if v["metadata"]["zeroResult"] == true {
        return vec![];
    }
    let all = arr(&v["alerts"]);
    let retired: HashSet<_> = all
        .iter()
        .flat_map(|a| arr(&a["messageType"]["supersedes"]))
        .filter_map(V::as_str)
        .collect();
    let mut result = vec![];
    for a in all {
        let Some(id) = a["id"].as_str() else { continue };
        let end = stamp(&a["expireTime"]);
        if id.is_empty()
            || retired.contains(id)
            || a["messageType"]["code"] == "cancel"
            || end > 0 && end <= t
        {
            continue;
        }
        let (rank, color) = match a["color"]["code"].as_str() {
            Some("red") => (4, "红色"),
            Some("orange") => (3, "橙色"),
            Some("yellow" | "amber") => (2, "黄色"),
            Some("blue") => (1, "蓝色"),
            _ => (
                match a["severity"].as_str() {
                    Some("extreme") => 4,
                    Some("severe") => 3,
                    Some("moderate") => 2,
                    _ => 1,
                },
                "",
            ),
        };
        let name = a["eventType"]["name"].as_str().unwrap_or("");
        let start = stamp(&a["issuedTime"]);
        let title = if !name.is_empty() && !color.is_empty() {
            format!("{name}{color}预警")
        } else {
            a["headline"].as_str().unwrap_or("气象预警").to_owned()
        };
        let mut by = a["senderName"].as_str().unwrap_or("").to_owned();
        if start > 0 {
            if !by.is_empty() {
                by.push_str(" · ")
            }
            by += &format!("{} 发布", cn(start, "%H:%M"))
        }
        result.push(json!({"id":id,"rank":rank,"start":start,"title":title,"by":by,"headline":a["headline"],"description":a["description"],"instruction":a["instruction"]}))
    }
    result.sort_by_key(|v| (-v["rank"].as_i64().unwrap(), -v["start"].as_i64().unwrap()));
    let mut seen = HashSet::new();
    result.retain(|v| seen.insert(v["id"].clone()));
    result
}
fn eligible(n: &[String], id: &str, t: i64) -> bool {
    n.len() != 4 || (n[1] != id && !(0..7200).contains(&(t - stamp(&json!(n[2])))))
}
pub fn alert_key(a: &V) -> String {
    json!([a["id"], a["start"], a["rank"], a["title"]]).to_string()
}

#[derive(Default)]
pub struct HiddenAlerts(Vec<String>);
impl HiddenAlerts {
    pub fn load() -> Self {
        Self(
            key()
                .and_then(|k| k.get_value("HiddenAlertsV1"))
                .unwrap_or_default(),
        )
    }
    pub fn save(&self) {
        if let Ok(k) = key() {
            if self.0.is_empty() {
                let _ = k.delete_value("HiddenAlertsV1");
            } else {
                let _ = k.set_value("HiddenAlertsV1", &self.0);
            }
        }
    }
    pub fn hide(&mut self, p: &V, id: &str) {
        let token = format!("{}|{id}", coords(p));
        if !self.0.contains(&token) {
            self.0.push(token);
            self.0.drain(..self.0.len().saturating_sub(128));
        }
    }
    pub fn restore(&mut self, p: &V) {
        let prefix = format!("{}|", coords(p));
        self.0.retain(|k| !k.starts_with(&prefix));
    }
    pub fn filter(&self, p: &V, w: &mut V) {
        if self.0.is_empty() {
            return;
        }
        let Some(alerts) = w.get_mut("alerts").and_then(V::as_array_mut) else {
            return;
        };
        let city = coords(p);
        let count = alerts.len();
        alerts.retain(|a| !self.0.contains(&format!("{city}|{}", alert_key(a))));
        if count != alerts.len() {
            w["hiddenAlerts"] = json!(true);
        }
    }
}
pub const KINDS: [&str; 5] = ["current", "daily", "hourly", "minutely", "warning"];
#[derive(Default)]
pub struct Weather {
    pub data: HashMap<&'static str, V>,
    pub times: HashMap<&'static str, i64>,
    pub errors: HashMap<&'static str, &'static str>,
    notice: Vec<String>,
    drop: String,
}
impl Weather {
    pub fn load(p: &V) -> Self {
        let mut w = Self::default();
        let coord = coords(p);
        if let Ok(k) = key() {
            w.drop = k.get_value("DismissedDrop").unwrap_or_default();
            if let Ok(n) = k.get_value::<Vec<String>, _>("QWeatherRainNotice")
                && n.len() == 4
                && n[0] == coord
                && n[1].len() == 10
                && n[1].bytes().all(|b| b.is_ascii_digit())
                && n[3].chars().count() <= 100
                && (1..=now()).contains(&stamp(&json!(n[2])))
            {
                w.notice = n
            }
            if !p["ProtectedKey"].is_null()
                && let Ok(b) = k.get_raw_value("QWeatherCurrent")
                && let Some(raw) = b.bytes.strip_prefix(format!("{coord}\n").as_bytes())
                && let Ok(v) = serde_json::from_slice::<V>(raw)
                && fresh(&v, now())
            {
                w.data.insert("current", v);
            }
        }
        w
    }
    pub fn receive(&mut self, k: &'static str, p: &V, r: Res<V>, persist: bool) {
        match r {
            Ok(v) => {
                if k == "current" && persist {
                    let mut b = format!("{}\n", coords(p)).into_bytes();
                    b.extend(serde_json::to_vec(&v).unwrap());
                    let _ = binary("QWeatherCurrent", b);
                }
                self.times.insert(k, now());
                self.data.insert(k, v);
                self.errors.remove(k);
            }
            Err(e) => {
                self.errors.insert(k, e);
                if matches!(k, "hourly" | "daily" | "minutely") {
                    self.data.remove(k);
                }
            }
        }
    }
    fn store(&self) {
        if let Ok(k) = key() {
            let _ = k.set_value("QWeatherRainNotice", &self.notice);
        }
    }
    pub fn dismiss(&mut self, p: &V, which: &str) {
        if which == "rain" && self.notice.len() == 4 {
            self.notice[3] = "-".into();
            self.store()
        }
        if which == "drop" {
            self.drop = format!("{}|{}", coords(p), cn(now() + 86400, "%Y%m%d"));
            if let Ok(k) = key() {
                let _ = k.set_value("DismissedDrop", &self.drop);
            }
        }
    }
    pub fn view(&mut self, p: &V, t: i64, persist: bool) -> V {
        let get = |k| self.data.get(k).unwrap_or(&V::Null);
        let c = get("current");
        let fresh = fresh(c, t);
        let mut result = json!({"configured":!p["ProtectedKey"].is_null(),"status":self.errors.get("current").or_else(||self.errors.values().next()),"updated":self.times.get("current")});
        let mut sources = vec![];
        for k in KINDS {
            for m in ["metadata", "refer"] {
                for ty in ["attributions", "sources"] {
                    for s in arr(&get(k)[m][ty]) {
                        if !sources.contains(s) {
                            sources.push(s.clone())
                        }
                    }
                }
            }
        }
        result["sources"] = json!(sources);
        if p["Warnings"] == true {
            let age = t - self.times.get("warning").unwrap_or(&0);
            let a = get("warning");
            if age < 86400 {
                result["alerts"] = json!(alerts(a, t));
                result["source"] = a["metadata"]["attributions"].clone();
                result["stale"] = json!(age > 720 || self.errors.contains_key("warning"));
            }
        }
        if fresh {
            result["degrees"] = json!(temp(&c["temperature"]));
            result["condition"] = c["condition"].clone();
            let daily = get("daily");
            if p["Daily"] == true {
                result["range"] = json!(range(daily, t))
            }
            if p["Cooling"] == true
                && self.drop != format!("{}|{}", coords(p), cn(t + 86400, "%Y%m%d"))
                && let (Some([_, a]), Some([_, b])) = (range(daily, t), range(daily, t + 86400))
                && a - b >= p["CoolingDegrees"].as_i64().unwrap_or(5)
            {
                result["drop"] = json!(format!("明日降温 {}°C    最高温 {a}° → {b}°", a - b))
            }
            let m = get("minutely");
            if p["RainChart"] == true {
                result["rates"] = json!(intensity(m, t));
                result["ticks"] = json!([0, 3600, 7200].map(|d| cn(t / 300 * 300 + d, "%H:%M")))
            }
            if persist
                && p["Alerts"] == true
                && crate::grid::has(p, "Weather")
                && let Some((id, msg)) =
                    rain(get("hourly"), m, t, p["Threshold"].as_i64().unwrap_or(60))
                && eligible(&self.notice, &id, t)
            {
                self.notice = vec![coords(p), id, cn_utc(t), msg];
                self.store()
            }
        }
        if p["Alerts"] == true && self.notice.len() == 4 && self.notice[3] != "-" {
            result["rain"] = json!(self.notice[3])
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooldown() {
        let t = now();
        let n = [String::new(), "a".into(), cn_utc(t), "-".into()];
        assert!(!eligible(&n, "a", t + 9000));
        assert!(!eligible(&n, "b", t + 7199));
        assert!(eligible(&n, "b", t + 7200));
    }
    #[test]
    fn paths() {
        let p = defaults();
        assert_eq!(
            path(&p, "current"),
            "/weather/v1/current/30.95/118.75?lang=zh"
        );
        assert!(path(&p, "minutely").contains("118.75%2C30.95"))
    }
    #[test]
    fn cooling() {
        let mut w = Weather::default();
        let p = defaults();
        let t = stamp(&json!("2026-12-28T23:30+08:00"));
        w.data.insert(
            "current",
            json!({"temperature":{"value":-1.5},"condition":{},"validTime":cn_utc(t)}),
        );
        w.data.insert("daily",json!({"days":[{"forecastStartTime":"2026-12-27T16:00Z","temperatureMin":{"value":-4},"temperatureMax":{"value":12}},{"forecastStartTime":"2026-12-28T16:00Z","temperatureMin":{"value":-6},"temperatureMax":{"value":7}}]}));
        let v = w.view(&p, t, false);
        assert_eq!(v["degrees"], -2);
        assert_eq!(v["range"], json!([-4, 12]));
        assert!(v["drop"].as_str().unwrap().contains("5°C"));
        assert!(w.view(&p, t + 2700, false)["degrees"].is_null())
    }
    #[test]
    fn manual_alert_removal() {
        let city = json!({"Lat":31.});
        let other = json!({"Lat":32.});
        let mut hidden = HiddenAlerts::default();
        let original =
            json!({"alerts":[{"id":"a","start":1,"rank":1},{"id":"b","start":1,"rank":1}]});
        hidden.hide(&city, &alert_key(&original["alerts"][0]));
        for _ in 0..2 {
            let mut w = original.clone();
            hidden.filter(&city, &mut w);
            assert_eq!(w["alerts"], json!([original["alerts"][1]]));
            assert_eq!(w["hiddenAlerts"], true);
        }
        let mut w = original.clone();
        hidden.filter(&other, &mut w);
        assert_eq!(w, original);
        for field in ["start", "rank"] {
            let mut w = original.clone();
            w["alerts"][0][field] = json!(2);
            hidden.filter(&city, &mut w);
            assert_eq!(w["alerts"].as_array().unwrap().len(), 2);
        }
        hidden.restore(&city);
        hidden.filter(&city, &mut w);
        assert_eq!(w, original);
    }
    #[test]
    fn warning_expiry() {
        let t = stamp(&json!("2026-12-28T08:00Z"));
        let v = json!({"alerts":[{"id":"old"},{"id":"cancel","messageType":{"code":"cancel","supersedes":["old"]}},{"id":"live","color":{"code":"orange"},"eventType":{"name":"暴雨"},"issuedTime":"2026-12-28T07:33Z","expireTime":"2026-12-28T08:10Z"}]});
        let a = alerts(&v, t);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0]["title"], "暴雨橙色预警");
        assert_eq!(a[0]["by"], "15:33 发布");
        assert!(alerts(&v, t + 600).is_empty())
    }
    #[test]
    fn retire() {
        let v = json!({"alerts":[{"id":"a"},{"id":"b","messageType":{"supersedes":["a"]}},{"id":"c","color":{"code":"red"}}]});
        let a = alerts(&v, 100);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["id"], "c")
    }
    #[test]
    fn compact_time() {
        let t = stamp(&json!("2026-12-31T08:00+08:00"));
        assert!(t > 0);
        assert_eq!(t, stamp(&json!("2026-12-31T00:00Z")));
        assert_eq!(stamp(&json!(cn_utc(t))), t)
    }
    #[test]
    fn periods() {
        let time = "2026-12-31T00:00:00Z";
        let t = stamp(&json!(time));
        let h = json!({"hours":[{"forecastTime":time,"precipitation":{"probability":0.7,"type":"rain"}}]});
        let m =
            json!({"updateTime":time,"minutely":[{"fxTime":time,"type":"rain","precip":"0.25"}]});
        assert_eq!(intensity(&m, t)[0], Some(3.));
        assert!(rain(&h, &m, t, 60).unwrap().1.contains("08:00"));
        assert!(rain(&h, &m, t, 80).is_none());
        assert_eq!(intensity(&m, t + 1300)[0], None)
    }
    #[test]
    fn place() {
        assert!(places(&defaults(), "广州,23.1,113.2").is_ok());
        assert!(places(&defaults(), "x,95,10").is_err())
    }
}
