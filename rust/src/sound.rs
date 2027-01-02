use crate::{V, json};
use std::ptr::null;
use windows::{
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::*,
    },
    core::Result,
};
fn endpoint(input: bool) -> Result<IMMDevice> {
    unsafe {
        let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        list.GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eConsole)
    }
}
pub fn volume(input: bool, command: &str) -> Result<V> {
    unsafe {
        let control: IAudioEndpointVolume = endpoint(input)?.Activate(CLSCTX_ALL, None)?;
        let step = command
            .split_once(':')
            .and_then(|(_, v)| v.parse::<u8>().ok())
            .unwrap_or(5)
            .clamp(1, 20) as f32
            / 100.;
        match command {
            "mic" | "mute" => control.SetMute(!control.GetMute()?.as_bool(), null())?,
            cmd if matches!(cmd, "up" | "down")
                || cmd.starts_with("up:")
                || cmd.starts_with("down:") =>
            {
                control.SetMasterVolumeLevelScalar(
                    (control.GetMasterVolumeLevelScalar()?
                        + if command.starts_with("up") {
                            step
                        } else {
                            -step
                        })
                    .clamp(0., 1.),
                    null(),
                )?
            }
            _ if command.starts_with("level:") => {
                if let Ok(level) = command[6..].parse::<u8>() {
                    control.SetMasterVolumeLevelScalar(level.min(100) as f32 / 100., null())?;
                }
            }
            _ => {}
        }
        let muted = control.GetMute()?.as_bool();
        let level = (control.GetMasterVolumeLevelScalar()? * 100.).round();
        Ok(
            json!({"level":level as u32,"muted":muted,"progress":if muted {0.} else {level/100.},"text":if muted{"静音".to_string()}else{format!("{level}%")},"sub":if muted{"点击解除静音"}else{"点击静音"}}),
        )
    }
}
// A short rolling window of the default render endpoint. No input audio is opened.
pub struct Meter {
    client: IAudioClient,
    reader: IAudioCaptureClient,
    channels: usize,
    rate: f32,
    samples: Vec<f32>,
    values: [f32; 24],
}
impl Drop for Meter {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
impl Meter {
    pub fn new() -> Option<Self> {
        unsafe {
            let client: IAudioClient = endpoint(false).ok()?.Activate(CLSCTX_ALL, None).ok()?;
            let fmt = client.GetMixFormat().ok()?;
            let f = *fmt;
            let float = f.wFormatTag == 3
                || (f.wFormatTag == 65534 && f.cbSize >= 22 && {
                    let subtype = (*fmt.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat;
                    subtype.to_u128()
                }
                    == 0x0000000300000010800000aa00389b71);
            let valid = float
                && f.wBitsPerSample == 32
                && f.nChannels > 0
                && f.nBlockAlign as usize == 4 * f.nChannels as usize;
            let ok = valid
                && client
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_LOOPBACK,
                        3_000_000,
                        0,
                        fmt,
                        None,
                    )
                    .is_ok();
            CoTaskMemFree(Some(fmt.cast()));
            if !ok {
                return None;
            }
            let reader = client.GetService().ok()?;
            client.Start().ok()?;
            Some(Self {
                client,
                reader,
                channels: f.nChannels as usize,
                rate: f.nSamplesPerSec as f32,
                samples: Vec::new(),
                values: [0.; 24],
            })
        }
    }
    pub fn poll(&mut self) -> Result<V> {
        self.samples.clear();
        unsafe {
            for _ in 0..64 {
                if self.reader.GetNextPacketSize()? == 0 {
                    break;
                }
                let (mut ptr, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.reader
                    .GetBuffer(&mut ptr, &mut count, &mut flags, None, None)?;
                if !ptr.is_null() && flags & 2 == 0 {
                    let samples = std::slice::from_raw_parts(
                        ptr.cast::<f32>(),
                        count as usize * self.channels,
                    );
                    self.samples
                        .extend(samples.chunks_exact(self.channels).map(|f| f[0]));
                }
                self.reader.ReleaseBuffer(count)?;
            }
        }
        let tail = &self.samples[self.samples.len().saturating_sub(2048)..];
        for (i, v) in self.values.iter_mut().enumerate() {
            let frequency = 60. * 1.25_f32.powi(i as i32);
            let k = 2. * (std::f32::consts::TAU * frequency / self.rate).cos();
            let (mut a, mut b) = (0., 0.);
            for &x in tail {
                (a, b) = (x + k * a - b, a)
            }
            let power = (a * a + b * b - k * a * b).max(0.).sqrt() / tail.len().max(1) as f32;
            *v = (*v * 0.68).max((power * 140.).ln_1p() / 3.).min(1.);
            if *v < 0.01 {
                *v = 0.
            }
        }
        Ok(json!(self.values))
    }
}

mod mixer;
pub fn panel_state(op: &str, apps: bool) -> V {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    if !initialized {
        return V::Null;
    }
    let mut state = json!([
        volume(false, op.strip_prefix("out:").unwrap_or("")).ok(),
        volume(true, op.strip_prefix("in:").unwrap_or("")).ok()
    ]);
    if apps {
        state
            .as_array_mut()
            .unwrap()
            .push(mixer::sessions(op).unwrap_or_default());
    }
    unsafe { CoUninitialize() };
    state
}
