use super::{Duration, Instant, V, json, mins, notify};

#[derive(Default)]
pub(super) struct Focus {
    pub(super) silent: bool,
    pub(super) auto: bool,
    pub(super) long_breaks: bool,
    pub(super) deadline: Option<Instant>,
    rest: bool,
    long: bool,
    remaining: u64,
    duration: u64,
    completed: u64,
    worked: u64,
    paused: bool,
}

impl Focus {
    pub(super) fn view(&mut self, spec: &str, cmd: &str) -> V {
        self.at(spec, cmd, Instant::now())
    }

    fn at(&mut self, spec: &str, cmd: &str, now: Instant) -> V {
        let (a, b) = spec.split_once('/').unwrap_or(("25", "5"));
        let (work, short) = (mins(a, 25), mins(b, 5));
        let expired = self.deadline.is_some_and(|t| t <= now);
        if expired || cmd == "skip" {
            if expired {
                if !self.rest {
                    self.completed += 1;
                    self.worked += self.duration;
                }
                if !self.silent {
                    notify();
                }
            }
            self.rest = !self.rest;
            self.long = self.rest && expired && self.long_breaks && self.completed % 4 == 0;
            self.duration = 0;
            self.paused = false;
            self.deadline = None;
        }
        if cmd == "reset" {
            self.duration = 0;
            self.paused = false;
            self.deadline = None;
        }
        if self.duration == 0 {
            self.duration = if self.long {
                short * 3
            } else if self.rest {
                short
            } else {
                work
            };
            self.remaining = self.duration;
            if expired && self.auto && cmd != "reset" {
                self.deadline = Some(now + Duration::from_secs(self.duration));
            }
        }
        if let Some(t) = self.deadline {
            self.remaining = t.saturating_duration_since(now).as_secs_f64().ceil() as u64;
        }
        if matches!(cmd, "more" | "less") && !expired && self.deadline.is_none() && !self.paused {
            let upper = if self.long { 1440 } else { 480 };
            self.duration = self
                .duration
                .saturating_add_signed(if cmd == "more" { 60 } else { -60 })
                .clamp(60, upper * 60);
            self.remaining = self.duration;
        }
        if cmd == "focus" && !expired {
            self.paused = self.deadline.is_some();
            self.deadline = if self.paused {
                None
            } else {
                Some(now + Duration::from_secs(self.remaining))
            };
        }
        if cmd == "extend" && !expired && self.duration <= 24 * 3600 - 300 {
            self.duration += 300;
            self.remaining += 300;
            if let Some(t) = &mut self.deadline {
                *t += Duration::from_secs(300);
            }
        }
        if !self.rest
            && !self.paused
            && self.deadline.is_none()
            && let Some(n @ (15 | 25 | 50)) = cmd
                .strip_prefix("quick:")
                .and_then(|s| s.parse::<u64>().ok())
        {
            self.duration = n * 60;
            self.remaining = self.duration;
            self.deadline = Some(now + Duration::from_secs(self.duration));
        }
        let running = self.deadline.is_some();
        let round = if self.rest {
            self.completed.saturating_sub(1) % 4 + 1
        } else {
            self.completed % 4 + 1
        };
        let next_long = self.long_breaks && (self.completed + 1) % 4 == 0;
        let next = if self.rest {
            ("专注", work)
        } else if next_long {
            ("长休息", short * 3)
        } else {
            ("休息", short)
        };
        json!({
            "editable":!running && !self.paused,
            "quick":!running && !self.paused && !self.rest,
            "progress":1.-self.remaining as f64/self.duration as f64,
            "title":if self.long {"长休息"} else if self.rest {"短休息"} else {"番茄专注"},
            "text":format!("{:02}:{:02}",self.remaining/60,self.remaining%60),
            "sub":if running {"暂停"} else if self.paused {"继续"} else {"开始"},
            "status":if running {"进行中"} else if self.paused {"已暂停"} else {"待开始"},
            "next":format!("下一段 · {} {} 分钟",next.0,next.1/60),
            "round":round, "completed":self.completed,"minutes":self.worked/60,
            "rest":self.rest,"auto":self.auto,
            "canExtend":self.duration<=24*3600-300
        })
    }
}

#[test]
fn per_session_adjustment_does_not_change_defaults() {
    let mut f = Focus::default();
    let at = Instant::now();
    assert_eq!(f.at("25/5", "less", at)["text"], "24:00");
    f.at("25/5", "focus", at);
    assert_eq!(f.at("25/5", "more", at)["text"], "24:00");
    assert_eq!(f.at("25/5", "reset", at)["text"], "25:00");
    f.at("25/5", "skip", at);
    assert_eq!(f.at("25/5", "more", at)["text"], "06:00");
}

#[test]
fn manual_transition_waits_and_pause_preserves_time() {
    let mut f = Focus {
        silent: true,
        ..Default::default()
    };
    let t = Instant::now();
    f.at("1/2", "focus", t);
    let paused = f.at("1/2", "focus", t + Duration::from_secs(20));
    assert_eq!(paused["text"], "00:40");
    assert_eq!(
        f.at("1/2", "focus", t + Duration::from_secs(90))["text"],
        "00:40"
    );
    let end = t + Duration::from_secs(130);
    let rest = f.at("1/2", "", end);
    assert_eq!(rest["sub"], "开始");
    assert_eq!(rest["text"], "02:00");
    assert_eq!(
        f.at("1/2", "", end + Duration::from_secs(300))["completed"],
        1
    );
}

#[test]
fn quick_focus_does_not_replace_default() {
    let mut f = Focus::default();
    let now = Instant::now();
    assert_eq!(f.at("33/5", "quick:15", now)["text"], "15:00");
    assert_eq!(f.at("33/5", "quick:25", now)["text"], "15:00");
    assert_eq!(f.at("33/5", "reset", now)["text"], "33:00");
}

#[test]
fn cycles_and_controls() {
    let mut f = Focus {
        silent: true,
        auto: true,
        long_breaks: true,
        ..Default::default()
    };
    let mut t = Instant::now();
    f.at("25/5", "focus", t);
    for i in 1..=4 {
        t += Duration::from_secs(1500);
        let v = f.at("25/5", "", t);
        assert_eq!(v["completed"], i);
        assert_eq!(v["minutes"], 25 * i);
        assert_eq!(v["text"], if i == 4 { "15:00" } else { "05:00" });
        assert_eq!(v["sub"], "暂停");
        t += Duration::from_secs(if i == 4 { 900 } else { 300 });
        assert_eq!(f.at("25/5", "", t)["rest"], false);
    }
    assert_eq!(f.at("25/5", "extend", t)["text"], "30:00");
    assert_eq!(f.at("25/5", "skip", t)["completed"], 4);
    assert_eq!(f.at("25/5", "reset", t)["text"], "05:00");
    assert!(f.deadline.is_none());
}
