use std::time::Instant;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{GetCurrentProcess, GetProcessTimes},
    },
};
#[derive(Default)]
pub struct Monitor(Option<(Instant, u64, u32)>);
impl Monitor {
    pub fn sample(&mut self, frames: u32) -> String {
        let now = Instant::now();
        let mut mem: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        let mut ts = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        unsafe {
            let h = GetCurrentProcess();
            if K32GetProcessMemoryInfo(
                h,
                &mut mem,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ) == 0
                || GetProcessTimes(h, &mut ts[0], &mut ts[1], &mut ts[2], &mut ts[3]) == 0
            {
                return "暂时无法采集性能数据".into();
            }
        }
        let cpu = ts[2..]
            .iter()
            .map(|v| ((v.dwHighDateTime as u64) << 32) + v.dwLowDateTime as u64)
            .sum::<u64>();
        let Some((prev, t, f)) = self.0.replace((now, cpu, frames)) else {
            return String::new();
        };
        let secs = (now - prev).as_secs_f64().max(0.001);
        let cores = std::thread::available_parallelism().map_or(1, |v| v.get());
        format!(
            "桌面  {:.1} FPS     ·     内存  {:.1} MB     ·     CPU  {:.2}%",
            frames.wrapping_sub(f) as f64 / secs,
            mem.WorkingSetSize as f64 / 1048576.,
            cpu.saturating_sub(t) as f64 / 100000. / secs / cores as f64
        )
    }
}
