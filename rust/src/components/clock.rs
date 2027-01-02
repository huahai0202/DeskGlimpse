use crate::paint::*;
use chrono::{Datelike, FixedOffset, Utc};
use std::{
    net::UdpSocket,
    sync::Mutex,
    time::{Duration, Instant},
};

static SAMPLE: Mutex<Option<(Instant, i64)>> = Mutex::new(None);

fn sample(host: &str) -> Option<(Instant, i64)> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect((host, 123)).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut packet = [0u8; 48];
    packet[0] = 0x23;
    let nonce = Utc::now().timestamp_nanos_opt()?.to_be_bytes();
    packet[40..].copy_from_slice(&nonce);
    let start = Instant::now();
    socket.send(&packet).ok()?;
    if socket.recv(&mut packet).ok()? != 48
        || packet[0] >> 6 == 3
        || packet[0] & 7 != 4
        || !(1..=15).contains(&packet[1])
        || packet[24..32] != nonce
    {
        return None;
    }
    let end = Instant::now();
    let rtt = end - start;
    if rtt > Duration::from_millis(750) {
        return None;
    }
    let sec = u32::from_be_bytes(packet[40..44].try_into().ok()?).wrapping_sub(2208988800);
    let frac = u32::from_be_bytes(packet[44..].try_into().ok()?);
    let ms = sec as i64 * 1000 + ((frac as i64 * 1000) >> 32) + rtt.as_millis() as i64 / 2;
    (ms.abs_diff(Utc::now().timestamp_millis()) < 86400000).then_some((end, ms))
}

pub fn millis() -> i64 {
    SAMPLE
        .lock()
        .unwrap()
        .filter(|(at, _)| at.elapsed() < Duration::from_secs(7200))
        .map_or_else(
            || Utc::now().timestamp_millis(),
            |(at, ms)| ms + at.elapsed().as_millis() as i64,
        )
}

pub fn sync() {
    std::thread::spawn(|| {
        if let Some(value) = ["ntp.aliyun.com", "time.windows.com"]
            .into_iter()
            .find_map(sample)
        {
            *SAMPLE.lock().unwrap() = Some(value);
        }
    });
}

pub(super) fn draw(
    c: &mut Canvas,
    super::View {
        w,
        h,
        fg: col,
        data,
        ..
    }: super::View,
) {
    let dark = col == INK;
    let (x, y) = (0., (h - 60.) / 2.);
    let now = chrono::DateTime::from_timestamp_millis(millis())
        .unwrap()
        .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap());
    let options = &data["o"];
    let short = options["Clock12"] == true;
    let seconds = options["ClockSeconds"] == true;
    let format = match (short, seconds) {
        (true, true) => "%I:%M:%S %p",
        (true, false) => "%I:%M %p",
        (false, true) => "%H:%M:%S",
        _ => "%H:%M",
    };
    let date_text = now
        .format(if options["ClockNumeric"] == true {
            "%m / %d"
        } else {
            "%-m月%-d日"
        })
        .to_string();
    let weekday = format!(
        "星期{}",
        ["一", "二", "三", "四", "五", "六", "日"][now.weekday().num_days_from_monday() as usize]
    );
    if w >= 240. {
        let split = w * 0.66;
        let time = [0., 0., split, h];
        let date = [split, 0., w - split, h];
        for (b, cmd) in [(time, "expand:Clock"), (date, "calendar")] {
            c.hit(b, cmd);
            if c.hovered().is_some_and(|hit| hit.cmd == cmd) {
                c.fill(b, 8., if dark { 0x18132739 } else { 0x17ffffff });
            }
        }
        let size = match (short, seconds) {
            (true, true) => split / 7.2,
            (false, false) => split / 3.2,
            _ => split / 5.2,
        };
        c.text(
            [2., 0., split - 10., h],
            &now.format(format).to_string(),
            size.min(47.),
            col,
            true,
            0,
        );
        c.fill(
            [split, 12., 1., h - 24.],
            0.5,
            (col & 0xffffff) | 0x55000000,
        );
        c.text(
            [split + 5., y + 6., w - split - 8., 25.],
            &date_text,
            16.,
            col,
            true,
            0,
        );
        c.text(
            [split + 5., y + 31., w - split - 8., 22.],
            &weekday,
            13.,
            col,
            true,
            0,
        );
        return;
    }
    let date = [x, y + 39., 144., 26.];
    let time = [0., 0., 144., y + 39.];
    c.hit(time, "expand:Clock");
    if c.hovered().is_some_and(|hit| hit.cmd == "expand:Clock") {
        c.fill(time, 8., if dark { 0x18132739 } else { 0x17ffffff });
    }
    c.hit(date, "calendar");
    let hot = c.hovered().is_some_and(|hit| hit.cmd == "calendar");
    if hot {
        c.fill(date, 6., if dark { 0x18132739 } else { 0x17ffffff });
    }
    c.icon(
        [x + 68., y + 45., 17., 14.],
        '\u{e787}',
        if dark { 0xff005a80 } else { ACC },
    );
    c.text(
        [x, y - 9., 144., 56.],
        &now.format(format).to_string(),
        if short && seconds {
            21.
        } else if short || seconds {
            29.
        } else {
            46.
        },
        col,
        true,
        0,
    );
    c.text([x + 2., y + 42., 65., 20.], &date_text, 13., col, true, -1);
    c.text([x + 86., y + 42., 56., 20.], &weekday, 13., col, true, 1)
}
