use serde_json::Value as V;
use std::{io::Read, sync::Arc, time::Duration};
pub type Lines = Arc<Vec<Line>>;
#[derive(Debug)]
pub struct Line {
    pub start: i64,
    pub text: String,
    pub translation: Option<Box<Line>>,
    // Relative milliseconds and UTF-16 positions used by DirectWrite.
    pub cues: Arc<[(i64, u32)]>,
}
impl Line {
    pub fn highlight(&self, ms: i64, end: i64) -> Option<(u32, u32, f32)> {
        if self.cues.is_empty() {
            return None;
        }
        let age = ms - self.start;
        let i = self.cues.partition_point(|(t, _)| *t <= age);
        if i == 0 {
            return Some((0, 0, 0.));
        }
        let (t, x) = self.cues[i - 1];
        let (next, y) = self.cues.get(i).copied().unwrap_or((
            (end - self.start).min(t + 600),
            self.text.encode_utf16().count() as u32,
        ));
        Some((
            x,
            y,
            ((age - t) as f32 / (next - t).max(1) as f32).clamp(0., 1.),
        ))
    }
}
fn time(tag: &str) -> Option<i64> {
    let (m, s) = tag.split_once(':')?;
    let m = m.parse::<u16>().ok()?;
    let s = s.parse::<f64>().ok()?;
    if !(0.0..60.).contains(&s) {
        return None;
    }
    Some(m as i64 * 60000 + (s * 1000.).round() as i64)
}
// Enhanced LRC may place a timestamp before every syllable.
fn sentence(text: &str, start: i64) -> (String, Arc<[(i64, u32)]>) {
    let mut cues = vec![(0, 0)];
    let mut units = 0u32;
    let mut out = String::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if matches!(ch, '[' | '<') {
            let close = if ch == '[' { ']' } else { '>' };
            let tag = &text[i + 1..];
            if let Some(end) = tag
                .as_bytes()
                .iter()
                .take(18)
                .position(|&c| c == close as u8)
                && let Some(ms) = time(&tag[..end])
            {
                let t = (ms - start).max(0);
                if let Some(last) = cues.last_mut()
                    && t >= last.0
                {
                    if units == last.1 || t == last.0 {
                        *last = (t, units);
                    } else {
                        cues.push((t, units));
                    }
                }
                while chars.next_if(|(j, _)| *j <= i + 1 + end).is_some() {}
                continue;
            }
        }
        if out.is_empty() && ch.is_whitespace() {
            continue;
        }
        out.push(ch);
        units += ch.len_utf16() as u32;
        if units >= 180 {
            break;
        }
    }
    let out = out.trim_end().to_owned();
    let len = out.encode_utf16().count() as u32;
    if cues.len() == 1 {
        cues.clear();
    }
    for (_, x) in &mut cues {
        *x = (*x).min(len);
    }
    (out, cues.into())
}
pub(crate) fn parse(text: &str) -> Lines {
    let mut rows = Vec::new();
    let mut offset = 0i64;
    for line in text.trim_start_matches('\u{feff}').lines().take(4096) {
        let mut rest = line.trim();
        if let Some(n) = rest
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse::<i32>().ok())
        {
            offset = n as i64;
            continue;
        }
        let mut stamps = Vec::new();
        while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|v| v.split_once(']')) {
            let Some(t) = time(tag) else { break };
            stamps.push(t);
            rest = tail;
            if stamps.len() >= 16 {
                break;
            }
        }
        if !stamps.is_empty() {
            let (line, cues) = sentence(rest, stamps[0]);
            for t in stamps {
                rows.push(Line {
                    start: t,
                    text: line.clone(),
                    translation: None,
                    cues: cues.clone(),
                });
            }
        }
    }
    for line in &mut rows {
        line.start -= offset
    }
    rows.sort_by_key(|r| r.start);
    // Equal timestamps describe a single cue. Keep the syllable-timed
    // original first, even when the translation block precedes it.
    let mut groups: Vec<Line> = Vec::with_capacity(rows.len());
    for mut line in rows {
        let Some(group) = groups.last_mut().filter(|g| g.start == line.start) else {
            groups.push(line);
            continue;
        };
        if line.text.is_empty() {
            continue;
        }
        if group.text.is_empty() || (group.cues.is_empty() && !line.cues.is_empty()) {
            std::mem::swap(&mut group.text, &mut line.text);
            std::mem::swap(&mut group.cues, &mut line.cues);
        }
        if !line.text.is_empty() && line.text != group.text && group.translation.is_none() {
            group.translation = Some(Box::new(line));
        }
    }
    Arc::new(groups)
}
pub fn current(lines: &Lines, ms: i64) -> Option<usize> {
    lines
        .partition_point(|line| line.start <= ms)
        .checked_sub(1)
}
#[cfg(test)]
pub fn at(lines: &Lines, ms: i64) -> &str {
    current(lines, ms)
        .map(|i| lines[i].text.as_str())
        .unwrap_or("")
}
fn fetch(title: &str, artist: &str, seconds: f64) -> Option<Lines> {
    if artist.is_empty() {
        return None;
    }
    let agent = crate::http::agent(Duration::from_secs(12))?;
    let res = agent
        .get("https://lrclib.net/api/search")
        .set(
            "User-Agent",
            "DeskGlimpse (https://github.com/huahai0202/DeskGlimpse)",
        )
        .query("track_name", title)
        .query("artist_name", artist)
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    res.into_reader()
        .take(1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    let data: V = serde_json::from_slice(&bytes).ok()?;
    let item = data
        .as_array()?
        .iter()
        .filter(|v| {
            v["trackName"]
                .as_str()
                .is_some_and(|s| s.to_lowercase() == title.to_lowercase())
                && v["artistName"]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase() == artist.to_lowercase())
                && v["syncedLyrics"].is_string()
                && v["duration"]
                    .as_f64()
                    .is_some_and(|n| (n - seconds).abs() < 3.)
        })
        .min_by_key(|v| ((v["duration"].as_f64().unwrap() - seconds).abs() * 1000.) as u64)?;
    Some(parse(item["syncedLyrics"].as_str()?))
}
pub fn lookup(
    title: &str,
    artist: &str,
    seconds: f64,
    online: bool,
    folder: &str,
) -> (Lines, &'static str) {
    if let Some(lines) = crate::flac::lookup(folder, title, artist, seconds) {
        return (lines, "FLAC 内嵌歌词");
    }
    if online
        && let Some(lines) = fetch(title, artist, seconds)
        && !lines.is_empty()
    {
        return (lines, "LRCLIB 在线歌词");
    }
    (Lines::default(), "")
}
#[test]
fn sync() {
    assert_eq!(
        sentence("一[00:02.300]句<00:02.900>话[00:04.000]", 0).0,
        "一句话"
    );
    assert_eq!(sentence("[合唱] A <B>", 0).0, "[合唱] A <B>");

    let l = parse("[offset:100]\n[00:03.50][00:01.00]A\n[00:02.2]B\n[00:04.000]\n[ar:name]");
    for (ms, s) in [
        (899, ""),
        (900, "A"),
        (2100, "B"),
        (3400, "A"),
        (3900, ""),
        (1000, "A"),
    ] {
        assert_eq!(at(&l, ms), s)
    }
}

#[test]
fn syllables() {
    let l = parse(
        "[offset:100]\n[00:01.00]甲[00:01.500]🌙[00:02.000]乙[00:02.5]\n[00:03.0] <00:03.0>春<00:04.0>风<00:05.0>\n[00:06.0]整行",
    );
    assert_eq!(l[0].text, "甲🌙乙");
    assert_eq!(l[0].highlight(1650, 2900), Some((1, 3, 0.5)));
    assert_eq!(l[0].highlight(2150, 2900), Some((3, 4, 0.5)));
    assert_eq!(l[1].highlight(3400, 5900), Some((0, 1, 0.5)));
    assert_eq!(l[2].highlight(6100, 8000), None);
    assert_eq!(current(&l, 2500), Some(0));
    assert_eq!(current(&l, 3000), Some(1));
    assert_eq!(current(&l, 0), None);
}

#[test]
fn bilingual_cues_have_one_playback_interval() {
    let lines = parse("[00:01.000]A[00:01.500]B\n[00:01.000]甲乙\n[00:02.000]C\n[00:02.000]丙");
    assert_eq!(lines.len(), 2);
    for ms in [1000, 1499, 1999] {
        let row = &lines[current(&lines, ms).unwrap()];
        assert_eq!(row.text, "AB");
        assert_eq!(row.translation.as_ref().unwrap().text, "甲乙");
        assert!(row.highlight(ms, 2000).is_some());
    }
    assert_eq!(at(&lines, 2000), "C");
    assert_eq!(lines[1].translation.as_ref().unwrap().text, "丙");
}
#[test]
fn original_survives_reversed_blank_and_duplicate_cues() {
    let lines = parse("[00:01]译文\n[00:01]A[00:01.5]B\n[00:02]C\n[00:02]C\n[00:02]\n[00:03]D");
    assert_eq!(at(&lines, 1000), "AB");
    assert_eq!(lines[0].translation.as_ref().unwrap().text, "译文");
    assert_eq!(at(&lines, 2000), "C");
    assert!(lines[1].translation.is_none());
    assert_eq!(at(&lines, 3000), "D");
}
