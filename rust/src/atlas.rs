//! Keep indexed rows for the active icon and expand one frame into a reusable buffer.
use crate::paint::FRAMES;
use windows_sys::Win32::Storage::Compression::*;
pub const SIDE: usize = 96;
const ROWS: usize = SIDE * FRAMES;
fn word(b: &[u8]) -> usize {
    u16::from_le_bytes([b[0], b[1]]) as usize
}
fn length(b: &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize)
}
pub struct Atlas {
    data: Vec<u8>,
    ids: usize,
    frame: Vec<u8>,
    last: Option<usize>,
}
impl Atlas {
    pub fn load(bytes: &[u8]) -> Option<Self> {
        let len = length(bytes)?;
        if !(4 + 2 * ROWS..=4 + 65536 * 4 + ROWS * (2 + SIDE * 2)).contains(&len) {
            return None;
        }
        let mut data = vec![0; len];
        unsafe {
            let mut h = std::ptr::null_mut();
            if CreateDecompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut h) == 0 {
                return None;
            }
            let mut n = 0;
            let ok = Decompress(
                h,
                bytes[4..].as_ptr().cast(),
                bytes.len() - 4,
                data.as_mut_ptr().cast(),
                len,
                &mut n,
            );
            CloseDecompressor(h);
            if ok == 0 || n != len {
                return None;
            }
        }
        let ids = 4 + length(&data)?;
        if ids + ROWS * 2 > len {
            return None;
        }
        Some(Self {
            data,
            ids,
            frame: vec![0; SIDE * SIDE * 4],
            last: None,
        })
    }
    pub fn frame(&mut self, index: usize) -> Option<&[u8]> {
        if index >= FRAMES {
            return None;
        }
        if self.last != Some(index) {
            let colors = &self.data[4..self.ids];
            let rows = &self.data[self.ids + ROWS * 2..];
            for y in 0..SIDE {
                let i = self.ids + 2 * ((index / 12 * SIDE + y) * 12 + index % 12);
                let start = word(&self.data[i..]) * SIDE * 2;
                let src = rows.get(start..start + SIDE * 2)?;
                let line = &mut self.frame[y * SIDE * 4..(y + 1) * SIDE * 4];
                for (pixel, id) in line
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(src.as_chunks::<2>().0)
                {
                    let offset = word(id) * 4;
                    pixel.copy_from_slice(colors.get(offset..offset + 4)?);
                }
            }
            self.last = Some(index)
        }
        Some(&self.frame)
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn all_weather_pixels_match_original() {
        for e in std::fs::read_dir("assets").unwrap() {
            let path = e.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if !name.ends_with(".png") || matches!(name, "audio.png" | "pad.png") {
                continue;
            }
            let original = image::open(&path).unwrap().into_rgba8();
            let mut atlas = super::Atlas::load(crate::asset(&format!("/{name}")).unwrap()).unwrap();
            for i in 0..super::FRAMES {
                for (j, dst) in atlas
                    .frame(i)
                    .unwrap()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                {
                    let src = original.get_pixel(
                        ((i % 12) * 96 + j % 96) as u32,
                        ((i / 12) * 96 + j / 96) as u32,
                    );
                    let mul = |k: usize| (src[k] as u16 * src[3] as u16 / 255) as u8;
                    assert_eq!([mul(2), mul(1), mul(0), src[3]], *dst, "{name}");
                }
            }
            assert!(atlas.frame(super::FRAMES).is_none());
        }
    }
}
