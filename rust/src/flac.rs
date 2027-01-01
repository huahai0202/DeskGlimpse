//! Read only the FLAC metadata chain. Skip pictures and never decode audio frames.
use crate::lyrics::{Lines, parse};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

fn field<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = number(input)?;
    input.split_off(..n)
}
fn number(input: &mut &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(input.split_off(..4)?.try_into().ok()?) as usize)
}
fn normalized(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !matches!(c, '\u{feff}' | '\u{200b}' | '\u{200e}' | '\u{200f}'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn comments(mut data: &[u8], title: &str, artist: &str) -> Option<Lines> {
    field(&mut data)?;
    let count = number(&mut data)?;
    let mut song = false;
    let mut singer = artist.is_empty();
    let mut lyric = None;
    for _ in 0..count.min(4096) {
        let Ok(entry) = std::str::from_utf8(field(&mut data)?) else {
            continue;
        };
        let Some((name, value)) = entry.split_once('=') else {
            continue;
        };
        match name.to_ascii_uppercase().as_str() {
            "TITLE" => song |= normalized(value) == title,
            "ARTIST" => singer |= normalized(value) == artist,
            "LYRICS" | "SYNCEDLYRICS" | "SYNCED LYRICS" | "UNSYNCEDLYRICS" | "UNSYNCED LYRICS"
                if value.len() <= 256 * 1024 && lyric.is_none() =>
            {
                let lines = parse(value);
                if lines.iter().any(|line| !line.text.is_empty()) {
                    lyric = Some(lines);
                }
            }
            _ => {}
        }
    }
    if song && singer { lyric } else { None }
}
fn read(file: &mut (impl Read + Seek), title: &str, artist: &str, duration: f64) -> Option<Lines> {
    let mut h = [0u8; 4];
    file.read_exact(&mut h).ok()?;
    if &h != b"fLaC" {
        return None;
    }
    for block in 0..128 {
        file.read_exact(&mut h).ok()?;
        let size = u32::from_be_bytes(h) & 0x00ffffff;
        match h[0] & 0x7f {
            0 if block == 0 && size == 34 => {
                let mut info = [0; 34];
                file.read_exact(&mut info).ok()?;
                let packed = u64::from_be_bytes(info[10..18].try_into().ok()?);
                let rate = packed >> 44;
                let samples = packed & 0xfffffffff;
                if duration > 0.
                    && rate > 0
                    && samples > 0
                    && (samples as f64 / rate as f64 - duration).abs() > 3.
                {
                    return None;
                }
            }
            4 if size <= 1024 * 1024 => {
                let mut data = vec![0; size as usize];
                file.read_exact(&mut data).ok()?;
                return comments(&data, title, artist);
            }
            _ => {
                file.seek(SeekFrom::Current(size as i64)).ok()?;
            }
        }
        if h[0] & 0x80 != 0 {
            break;
        }
    }
    None
}

pub fn lookup(folder: &str, title: &str, artist: &str, duration: f64) -> Option<Lines> {
    let dir = Path::new(folder);
    if title.is_empty()
        || !dir.is_absolute()
        || !matches!(dir.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
    {
        return None;
    }
    let title = normalized(title);
    let artist = normalized(artist);
    let mut others = Vec::new();
    let check = |p: &Path| read(&mut File::open(p).ok()?, &title, &artist, duration);
    // Avoid enumerating the library for common file names. Metadata is still
    // checked, and player-supplied strings must never address another folder.
    if !title.contains(['/', '\\', ':']) && !artist.contains(['/', '\\', ':']) {
        for name in [
            format!("{title} - {artist}.flac"),
            format!("{artist} - {title}.flac"),
            format!("{title}.flac"),
        ] {
            let path = dir.join(name);
            if path.symlink_metadata().is_ok_and(|m| m.is_file())
                && let Some(lines) = check(&path)
            {
                return Some(lines);
            }
        }
    }
    // Player duration can temporarily belong to the prior video. For an exact
    // filename AND matching artist/title tags, use the embedded timestamps.
    if !artist.is_empty()
        && !title.is_empty()
        && !title.contains(['/', '\\', ':'])
        && !artist.contains(['/', '\\', ':'])
    {
        for name in [
            format!("{title} - {artist}.flac"),
            format!("{artist} - {title}.flac"),
        ] {
            let path = dir.join(name);
            if path.symlink_metadata().is_ok_and(|m| m.is_file())
                && let Ok(mut f) = File::open(path)
                && let Some(lines) = read(&mut f, &title, &artist, 0.)
            {
                return Some(lines);
            }
        }
    }
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("flac"))
            || !entry.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        if entry
            .file_name()
            .to_string_lossy()
            .to_lowercase()
            .contains(&title)
        {
            if let Some(lines) = check(&path) {
                return Some(lines);
            }
        } else if others.len() < 512 {
            others.push(path);
        }
    }
    others.iter().find_map(|p| check(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn embedded() {
        let mut data = vec![0, 0, 0, 0, 3, 0, 0, 0];
        for s in [
            "title=曲目",
            "artist=歌手",
            "LYRICS=[00:01.0]自[00:02.0]测[00:03.0]",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut file = b"fLaC\x00\x00\x00\x22".to_vec();
        let mut info = [0; 34];
        info[10..18].copy_from_slice(&((48000u64 << 44) + 48000 * 100).to_be_bytes());
        file.extend(info);
        file.extend([6, 0, 0, 2, 42, 42]);
        file.extend((0x84000000u32 | data.len() as u32).to_be_bytes());
        file.extend(data);
        let lookup = |bytes: &[u8], name: &str, seconds: f64| {
            read(&mut Cursor::new(bytes), "曲目", name, seconds)
        };
        let lines = lookup(&file, "歌手", 101.).unwrap();
        assert_eq!(lines[0].start, 1000);
        assert_eq!(lines[0].text, "自测");
        assert_eq!(lines[0].highlight(1500, 3000), Some((0, 1, 0.5)));
        assert!(lookup(&file, "他人", 101.).is_none());
        assert!(lookup(&file, "歌手", 120.).is_none());
        for end in 0..file.len() {
            assert!(lookup(&file[..end], "歌手", 100.).is_none());
        }
    }
}
