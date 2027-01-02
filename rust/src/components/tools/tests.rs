use super::*;
#[test]
fn mixer_drag_keeps_the_original_session() {
    let mut tools = Tools {
        mixer: true,
        sound: json!([{}, {}, [{"id":"a"}]]),
        ..Default::default()
    };
    tools.slide("level:2", 0.36);
    assert!(!tools.audio_reply(0, json!([{}, {}, [{"id":"b"}]])));
    tools.slide("level:2", 0.42);
    assert_eq!(tools.mixer_target.as_deref(), Some("a"));
    assert_eq!(tools.drag, Some((2, 42)));
}

#[test]
fn timer_pause_resume_and_reset() {
    let mut t = Timer::default();
    let start = Instant::now();
    t.action("toggle", start);
    t.action("toggle", start + Duration::from_secs(10));
    assert_eq!(t.elapsed.as_secs(), 10);
    t.action("toggle", start + Duration::from_secs(100));
    assert_eq!(t.elapsed(start + Duration::from_secs(101)).as_secs(), 11);
    t.action("reset", start);
    t.action("delta:-3600", start);
    assert_eq!(t.duration, 1);
    t.action("watch", start);
    assert!(t.watch && t.elapsed.is_zero());
}
#[test]
fn closing_panel_discards_history_and_late_replies() {
    let mut tools = Tools {
        active: "clipboard".into(),
        ..Default::default()
    };
    tools.receive_clipboard(
        0,
        json!({"rows":[{"name":"demo","id":"test"}]}),
        Default::default(),
    );
    assert_eq!(tools.rows().len(), 1);
    tools.close();
    tools.active = "clipboard".into();
    tools.receive_clipboard(0, json!({"rows":[{"name":"old"}]}), Default::default());
    assert!(tools.rows().is_empty());
}
#[test]
fn independent_slider_preview() {
    let mut tools = Tools {
        active: "brightness".into(),
        ..Default::default()
    };
    tools.slide("level:1", 0.53);
    assert_eq!(tools.drag, Some((1, 53)));
    tools.slide("level:0", 1.2);
    assert_eq!(tools.drag, Some((0, 100)));
    tools.close();
    assert!(tools.drag.is_none());
}

#[test]
fn shared_audio_during_drag_and_external_changes() {
    let mut t = Tools {
        active: "volume".into(),
        ..Default::default()
    };
    let mut p = crate::config::defaults();
    p["Grid"]["sets"][0] = json!(["Audio", "volume"]);
    let mut s = json!({});
    assert!(t.audio_reply(0, json!([{"text":"41%"},{"text":"18%"}])));
    t.samples(&p, &mut s);
    assert_eq!(s["volume"]["text"], "41%");
    t.slide("level:0", 0.68);
    t.samples(&p, &mut s);
    assert_eq!(s["volume"]["text"], "68%");
    assert_eq!(s["volume"]["input"]["text"], "18%");
    t.active = "Audio".into();
    t.slide("level:1", 0.37);
    t.samples(&p, &mut s);
    assert_eq!(s["volume"]["input"]["text"], "37%");
    assert_eq!(s["volume"]["text"], "41%");
    t.close();
    assert!(!t.audio_reply(0, json!([])));
}

#[test]
fn quick_timer_starts_and_keeps_running() {
    let mut t = Timer::default();
    let at = Instant::now();
    t.action("quick:3", at);
    t.action("quick:15", at);
    assert_eq!(t.seconds(at + Duration::from_secs(1)), 179);
}

#[test]
fn extend_countdown_keeps_elapsed_time() {
    let mut t = Timer::default();
    let a = Instant::now();
    t.action("toggle", a);
    let b = a + Duration::from_secs(103);
    assert_eq!(t.seconds(b), 197);
    t.action("extend", b);
    assert_eq!(t.seconds(b), 257);
    t.action("toggle", b);
    assert_eq!(t.seconds(b + Duration::from_secs(5)), 257);
}
#[test]
fn lap_navigation_excludes_pause() {
    let mut t = Timer::default();
    let a = Instant::now();
    t.action("watch", a);
    for (cmd, ms) in [
        ("toggle", 0),
        ("lap", 1200),
        ("toggle", 1500),
        ("toggle", 3000),
        ("lap", 4000),
    ] {
        t.action(cmd, a + Duration::from_millis(ms));
    }
    assert_eq!(t.laps[1] - t.laps[0], Duration::from_millis(1300));
    t.action("older", a);
    assert_eq!(t.lap_index, 0);
    t.action("newer", a);
    assert_eq!(t.lap_index, 1);
    t.action("reset", a);
    assert!(t.laps.is_empty());
}
#[test]
fn desktop_light_drag_only_previews_selected_display() {
    let mut t = Tools {
        lights: json!({"rows":[{"level":70},{"level":29}]}),
        ..Default::default()
    };
    let mut p = crate::config::defaults();
    p["Grid"]["sets"][0] = json!(["brightness"]);
    let mut v = json!({});
    t.slide("level:1", 0.68);
    t.samples(&p, &mut v);
    assert_eq!(v["brightness"]["levels"], json!([70, 68]));
    t.drag = None;
    t.samples(&p, &mut v);
    assert_eq!(v["brightness"]["levels"], json!([70, 29]));
}
#[test]
fn level_step_bounds_and_busy() {
    let mut p = Tools {
        active: "brightness".into(),
        lights: json!({"rows":[{"level":98},{"level":2}]}),
        ..Default::default()
    };
    assert_eq!(p.step_level("brighten:0"), Some((0, 100)));
    assert_eq!(p.step_level("dim:1"), Some((1, 0)));
    assert_eq!(p.step_level("dim:2"), None);
    p.light_job = true;
    assert_eq!(p.step_level("dim:1"), None);
}
#[test]
fn file_drag_respects_refresh_and_row_type() {
    let mut t = Tools {
        active: "clipboard".into(),
        clips: json!({"rows":[{"path":"C:\\a.txt"},{"name":"text"}]}),
        clip_sequence: 7,
        ..Default::default()
    };
    assert_eq!(
        t.clip_path("clipdrag:7:0"),
        Some(std::path::Path::new(r"C:\a.txt"))
    );
    assert!(t.clip_path("clipdrag:7:1").is_none());
    assert!(t.clip_path("clipdrag:6:0").is_none());
    t.clip_job = true;
    assert!(t.clip_path("clipdrag:7:0").is_none());
}
#[test]
fn clipboard_wheel_stops_at_ends() {
    let mut p = Tools {
        active: "clipboard".into(),
        clips: json!({"rows":[1,2,3,4,5,6,7]}),
        ..Default::default()
    };
    assert_eq!(p.wheel(1.), "");
    assert_eq!(p.wheel(-0.5), "");
    assert_eq!(p.wheel(-0.5), "next");
    p.page = 1;
    assert_eq!(p.wheel(-1.), "");
    assert_eq!(p.wheel(1.), "prev");
}

#[test]
fn pin_only_long_lived_tools() {
    let mut tools = Tools::default();
    for id in ["focus", "timer", "clipboard", "volume", "Audio"] {
        tools.active = id.into();
        assert!(tools.can_pin());
    }
    for id in ["brightness", "capture", "Weather", "Media"] {
        tools.active = id.into();
        assert!(!tools.can_pin());
    }
}
#[test]
fn closing_timer_does_not_stop_it() {
    let mut tools = Tools::default();
    let start = Instant::now();
    tools.timer.action("toggle", start);
    tools.close();
    assert_eq!(
        tools
            .timer
            .elapsed(start + Duration::from_secs(7))
            .as_secs(),
        7
    );
}

#[test]
fn old_monitor_reply_cannot_repopulate_invalidated_levels() {
    let mut t = Tools {
        light_job: true,
        last_light: Some(Instant::now()),
        ..Default::default()
    };
    let old = t.display_generation;
    t.invalidate_screens();
    assert!(t.light_job);
    t.receive_brightness(old, json!({"rows":[{"level":30}]}));
    assert!(t.lights.is_null() && !t.light_job && t.last_light.is_none());
    t.receive_brightness(t.display_generation, json!({"rows":[{"level":80}]}));
    assert_eq!(t.lights["rows"][0]["level"], 80);
}
#[test]
fn closing_popup_does_not_invalidate_desktop_brightness() {
    let mut t = Tools::default();
    let serial = t.display_generation;
    t.close();
    t.receive_brightness(serial, json!({"rows":[{"level":55}]}));
    assert_eq!(t.lights["rows"][0]["level"], 55);
}
#[test]
fn catalog_preserves_panel_routes() {
    let mut ids = std::collections::HashSet::new();
    for c in crate::components::CATALOG {
        assert!(ids.insert(c.id), "duplicate component {}", c.id);
        let expected = matches!(
            c.id,
            "Clock"
                | "focus"
                | "timer"
                | "clipboard"
                | "brightness"
                | "Audio"
                | "volume"
                | "capture"
                | "screenTime"
                | "usb"
                | "language"
                | "launcher"
                | "stash"
                | "picker"
        );
        assert_eq!(has_panel(c.id), expected, "{}", c.id);
        assert_eq!(
            c.panel.can_pin(),
            expected && !matches!(c.id, "Clock" | "brightness" | "capture"),
            "{}",
            c.id
        );
    }
    assert!(!has_panel("unknown"));
}
