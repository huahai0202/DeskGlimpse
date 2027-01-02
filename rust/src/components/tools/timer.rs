//! Countdown and stopwatch state. Closing the panel does not reset the timer.
use std::time::{Duration, Instant};
pub(super) struct Timer {
    pub(super) watch: bool,
    pub(super) laps: Vec<Duration>,
    pub(super) lap_index: usize,
    pub(super) duration: u64,
    pub(super) elapsed: Duration,
    pub(super) start: Option<Instant>,
}
impl Default for Timer {
    fn default() -> Self {
        Self {
            watch: false,
            laps: Vec::new(),
            lap_index: 0,
            duration: 300,
            elapsed: Duration::ZERO,
            start: None,
        }
    }
}
impl Timer {
    pub(super) fn elapsed(&self, t: Instant) -> Duration {
        self.elapsed
            + self
                .start
                .map_or(Duration::ZERO, |a| t.saturating_duration_since(a))
    }
    pub(super) fn done(&self) -> bool {
        !self.watch && self.elapsed.as_secs() >= self.duration
    }
    pub(super) fn tick(&mut self, t: Instant) -> bool {
        if self.start.is_none() {
            return false;
        }
        if !self.watch && self.elapsed(t).as_secs() >= self.duration {
            self.elapsed = Duration::from_secs(self.duration);
            self.start = None;
            crate::sources::notify();
        }
        true
    }
    pub(super) fn reset(&mut self) {
        self.laps.clear();
        self.lap_index = 0;
        self.elapsed = Duration::ZERO;
        self.start = None
    }
    pub(super) fn action(&mut self, cmd: &str, t: Instant) {
        match cmd {
            "toggle" => {
                if self.start.is_some() {
                    self.elapsed = self.elapsed(t);
                    self.start = None
                } else {
                    if self.done() {
                        self.reset()
                    }
                    self.start = Some(t)
                }
            }
            "reset" => self.reset(),
            _ if cmd.starts_with("quick:") && !self.watch && self.start.is_none() => {
                if let Ok(n @ (1 | 3 | 5 | 10 | 15 | 30)) = cmd[6..].parse::<u64>() {
                    self.reset();
                    self.duration = n * 60;
                    self.start = Some(t);
                }
            }
            "extend" if !self.watch && !self.done() => {
                if self.duration <= 86339 {
                    self.duration += 60;
                }
            }
            "lap" if self.watch && self.start.is_some() => {
                self.lap_index = self.laps.len();
                self.laps.push(self.elapsed(t));
            }
            "older" => self.lap_index = self.lap_index.saturating_sub(1),
            "newer" if self.lap_index + 1 < self.laps.len() => self.lap_index += 1,
            "watch" | "count" if self.start.is_none() && self.watch != (cmd == "watch") => {
                self.watch = cmd == "watch";
                self.reset()
            }
            _ if !self.watch && self.start.is_none() => {
                if let Some(delta) = cmd
                    .strip_prefix("delta:")
                    .and_then(|n| n.parse::<i64>().ok())
                {
                    self.duration = self.duration.saturating_add_signed(delta).clamp(1, 86399);
                    self.reset();
                }
            }
            _ => {}
        }
    }
    pub(super) fn label(&self) -> String {
        Self::format(self.seconds(Instant::now()))
    }
    pub(super) fn seconds(&self, now: Instant) -> u64 {
        let n = self.elapsed(now).as_secs();
        if self.watch {
            n
        } else {
            self.duration.saturating_sub(n)
        }
    }
    pub(super) fn format(v: u64) -> String {
        format!("{:02}:{:02}:{:02}", v / 3600, v / 60 % 60, v % 60)
    }
    pub(super) fn status(&self) -> &'static str {
        if self.done() {
            "时间到"
        } else if self.start.is_some() {
            if self.watch {
                "秒表计时中"
            } else {
                "倒计时中"
            }
        } else if !self.elapsed.is_zero() {
            "已暂停"
        } else if self.watch {
            "秒表"
        } else {
            "倒计时"
        }
    }
}
