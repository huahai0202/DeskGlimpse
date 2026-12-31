//! One atomic reading in volatile HKLM. No commands or user data cross into the service.
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use winreg::{RegKey, enums::*};
pub const PATH: &str = r"SYSTEM\CurrentControlSet\Services\DeskGlimpseBattery\Live";
pub const MAX_AGE_MS: u64 = 9000;
pub const VALUE: &str = "ReadingV1";
pub fn ticks() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn read() -> Option<(i32, Option<bool>)> {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(PATH, KEY_QUERY_VALUE)
        .ok()?;
    let value = key.get_raw_value(VALUE).ok()?;
    if value.vtype != REG_BINARY {
        return None;
    }
    decode(&value.bytes, ticks())
}
fn decode(bytes: &[u8], now: u64) -> Option<(i32, Option<bool>)> {
    if bytes.len() != 10 || bytes[8] > 100 || bytes[9] > 2 {
        return None;
    }
    let age = now.checked_sub(u64::from_le_bytes(bytes[..8].try_into().ok()?))?;
    (age < MAX_AGE_MS).then_some((bytes[8].into(), (bytes[9] < 2).then_some(bytes[9] == 1)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_or_stale() {
        let mut v = 100u64.to_le_bytes().to_vec();
        v.extend([75, 1]);
        assert_eq!(decode(&v, 101), Some((75, Some(true))));
        assert_eq!(decode(&v, 99), None);
        assert_eq!(decode(&v, 9100), None);
        assert_eq!(decode(&v[..9], 101), None);
        v[8] = 101;
        assert_eq!(decode(&v, 101), None);
        v[8] = 100;
        v[9] = 2;
        assert_eq!(decode(&v, 101), Some((100, None)));
        v[9] = 3;
        assert_eq!(decode(&v, 101), None);
    }
}
