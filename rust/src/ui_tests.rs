//! Interactive Windows tests. Run one test per process to isolate the native event loop.
use super::*;
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn timer_window_smoke() {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_TOPMOST};
    let events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(["timer", "volume"]);
    let mut app = App::new(
        events.create_proxy(),
        p,
        Weather::default(),
        Default::default(),
    );
    app.state = json!({"o":app.p});
    app.panel(DESK, &events);
    app.action(DESK, "expand:timer", &events);
    app.render(detail("timer"));
    let panel = app.views[detail("timer")].as_mut().unwrap();
    assert!(panel.shown);
    for (x, cmd) in [
        (90., "drag"),
        (270., "pin"),
        (305., "options"),
        (345., "close"),
    ] {
        panel.c.mouse = (x, 24.);
        assert_eq!(panel.c.hovered().unwrap().cmd, cmd);
    }
    let h = hwnd(&panel.window);
    let top = || unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0 };
    assert!(!top());
    app.action(detail("timer"), "pin", &events);
    assert!(top());
    app.action(detail("timer"), "toggle", &events);
    app.input(detail("timer"), WindowEvent::Focused(false), &events);
    app.action(DESK, "expand:volume", &events);
    app.render(detail("volume"));
    assert!(app.views[detail("volume")].is_some() && top());
    let panel = app.views[detail("timer")].as_ref().unwrap();
    let a = desktop::screen(&app.screens, &app.p).work;
    panel
        .window
        .set_outer_position(PhysicalPosition::new(a.left + 40, a.top + 40));
    let before = desktop::rect(&panel.window);
    app.render(detail("timer"));
    let after = desktop::rect(&app.views[detail("timer")].as_ref().unwrap().window);
    assert_eq!((before.left, before.top), (after.left, after.top));
    assert!(app.tools[detail("timer")].tick(Instant::now() + Duration::from_secs(1)));
    app.action(detail("timer"), "pin", &events);
    assert!(!top());
    app.input(detail("timer"), WindowEvent::Focused(false), &events);

    assert!(app.views[detail("timer")].is_some());
    // Opening the settings replaces the popup, but the timer keeps running.
    app.action(detail("timer"), "options", &events);
    assert!(app.views[detail("timer")].is_none());
    assert_eq!(app.views[SETTINGS].as_ref().unwrap().form.tile, "timer");
    assert!(app.tools[detail("timer")].tick(Instant::now() + Duration::from_secs(2)));
    app.close(SETTINGS);
    app.action(DESK, "expand:timer", &events);
    app.render(detail("timer"));
    assert!(app.views[detail("timer")].as_ref().unwrap().shown);
    assert_eq!(app.tools[detail("timer")].timer_sample()["running"], true);
    for id in ["clipboard", "brightness"] {
        let i = detail(id);
        app.tools[i].active = id.into();
        app.panel(i, &events);
        app.render(i);
        let v = app.views[i].as_ref().unwrap();
        assert_eq!(
            v.c.hits.iter().filter(|h| h.cmd == "pin").count(),
            usize::from(id == "clipboard")
        );
        assert!(!v.c.hits.iter().any(|h| h.cmd == "refresh"));
        app.input(i, WindowEvent::Focused(false), &events);
    }
    assert_eq!(app.views[DETAIL..].iter().flatten().count(), 4);
    app.close(detail("brightness"));
    assert_eq!(app.views[DETAIL..].iter().flatten().count(), 3);
}

#[test]
#[ignore = "uses a user-selected local file and desktop"]
fn local_lyric_render() {
    use tao::platform::run_return::EventLoopExtRunReturn;
    let mut events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    let title = std::env::var("DG_TEST_TITLE").unwrap();
    let artist = std::env::var("DG_TEST_ARTIST").unwrap();
    let dir = std::env::var("DESKGLIMPSE_TEST_MUSIC").unwrap();
    let seconds: f64 = std::env::var("DG_TEST_SECONDS").unwrap().parse().unwrap();
    p["Grid"]["sets"][0] = json!(["Media"]);
    p["Lyrics"] = json!(true);
    p["TwoLines"] = json!(true);
    p["Motion"] = json!(false);
    p["Scale"] = json!(105);
    p["MusicDir"] = json!(dir);
    let mut app = App::new(
        events.create_proxy(),
        p,
        Weather::default(),
        Default::default(),
    );
    app.panel(DESK, &events);
    // Render into the test window without displaying playback metadata.
    app.views[DESK].as_mut().unwrap().shown = true;
    let song = json!({"title":title,"artist":artist,"playing":false,"source":"Salt Player for Windows.exe","timeline":{"position":100000000,"updated":0,"duration":(seconds*1e7) as i64}});
    app.media = song.clone();
    app.update();
    let deadline = Instant::now() + Duration::from_secs(5);
    events.run_return(|event, _, control| {
        if let Event::UserEvent(Msg::Lyrics(id, lines, source)) = event {
            app.accept_lyrics(id, lines, source);
        }
        *control = if !app.lyrics.is_empty() || Instant::now() >= deadline {
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(deadline)
        };
    });
    assert!(!app.lyrics.is_empty(), "async lookup failed");
    println!("source={}, rows={}", app.lyric_source, app.lyrics.len());
    assert!(app.views[DESK].as_ref().unwrap().c.lyric_pixels() > 15);
    let mut positions = vec![10000, 60000, 137000, 170000, 225000];
    if let Ok(value) = std::env::var("DG_TEST_POSITION") {
        positions = vec![value.parse::<i64>().unwrap()];
    }
    if std::env::var_os("DG_TEST_BILINGUAL").is_some() {
        let rows = &app.lyrics;
        let pairs = rows.iter().filter(|row| row.translation.is_some()).count();
        println!("paired={pairs}");
        for ms in [59497, 60000, 61163, 61164] {
            let row = &rows[lyrics::current(rows, ms).unwrap()];
            assert_eq!(row.start, if ms < 61164 { 59497 } else { 61164 });
            assert!(!row.cues.is_empty() && row.text.chars().any(|c| c.is_ascii_alphabetic()));
            assert!(
                row.translation
                    .as_ref()
                    .unwrap()
                    .text
                    .chars()
                    .any(|c| ('一'..='龥').contains(&c))
            );
        }
        positions = vec![59497, 60000, 61163, 61164, 137000, 225000];
    }
    for ms in positions {
        let stale = app.lyric_serial;
        app.media = json!({"source":"com.bilibili.bilibiliPC","title":"test","artist":"","playing":true,"timeline":null});
        app.update();
        assert!(app.lyrics.is_empty());
        app.media = song.clone();
        app.media["timeline"]["position"] = json!(ms * 10000);
        app.update();
        app.accept_lyrics(stale, Default::default(), "");
        assert!(!app.lyrics.is_empty());
        let panel = app.views[DESK].as_ref().unwrap();
        let count = panel.c.lyric_pixels();
        app.lyrics = lyrics::parse("[00:00]");
        app.render(DESK);
        let blank = app.views[DESK].as_ref().unwrap().c.lyric_pixels();
        assert!(count > blank + 15, "same as blank at {ms}");
        assert!(count > 15, "no visible lyrics at {ms}: {count}");
        println!("ms={ms}, pixels={count}");
    }
}

#[test]
#[ignore = "requires Windows Direct2D"]
fn component_inspector_render() {
    let events = tao::event_loop::EventLoopBuilder::<Msg>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(components::CATALOG.iter().map(|c| c.id).collect::<Vec<_>>());
    p["Font"] = json!("Microsoft YaHei");
    let mut focus = Panel::new(detail("focus"), &events, &p);
    focus.window.set_inner_size(LogicalSize::new(374., 301.));
    let mut tools = components::tools::Tools::default();
    tools.open("focus", &events.create_proxy());
    let data = json!({"o":p,"samples":{"focus":sources::preview_focus("25/5")}});
    focus.c.begin(&focus.window).unwrap();
    tools.panel(&mut focus.c, &data, false);
    assert_eq!(focus.c.font, "Microsoft YaHei");
    focus.c.end(&focus.window).unwrap();
    for cmd in [
        "focus:focus",
        "focus:quick:15",
        "focus:reset",
        "focus:quick:25",
        "pin",
    ] {
        assert!(focus.c.hits.iter().any(|h| h.cmd == cmd));
    }
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("FocusPanel.png"));
    }
    for (id, height, hit) in [
        ("timer", 301., "quick:5"),
        ("clipboard", 402., "clipdrag:0:0"),
        ("Clock", 276., "launch:timer"),
        ("volume", 266., "level:0"),
        ("Audio", 332., "bluetooth"),
    ] {
        let mut panel = Panel::new(detail(id), &events, &p);
        panel.window.set_inner_size(LogicalSize::new(374., height));
        let mut t = components::tools::Tools::default();
        t.active = id.into();
        if id == "clipboard" {
            let sample = clip_history::Thumbnail {
                w: 66,
                h: 32,
                pixels: [235, 175, 83, 255].repeat(66 * 32),
            };
            t.receive_clipboard(
                0,
                json!({"note":"单击复制 · 按住拖出","rows":[
                    {"path":"D:\\资料\\旅行计划.pdf","name":"旅行计划.pdf"},
                    {"name":"周六上午出发","id":"text1","kind":"text"},
                    {"name":"800 × 400","id":"pic","kind":"image"}
                ]}),
                [("pic".to_owned(), sample)].into(),
            );
        }
        t.audio_reply(0, json!([{"level":40},{"level":61}]));
        let d =
            json!({"o":p,"audio":{"name":"vivo TWS 4","pct":40,"online":true,"status":"已连接"}});
        panel.c.begin(&panel.window).unwrap();
        let (_, h) = t.panel(&mut panel.c, &d, false);
        assert_eq!(panel.c.font, "Microsoft YaHei");
        if id == "Clock" {
            for cmd in [
                "launch:focus",
                "Clock12",
                "ClockSeconds",
                "ClockNumeric",
                "system_time",
            ] {
                assert!(panel.c.hits.iter().any(|a| a.cmd == cmd));
            }
        }
        if t.audio() {
            for cmd in ["in:mic", "out:mute", "level:0", "level:1", "sound"] {
                assert!(panel.c.hits.iter().any(|hit| hit.cmd == cmd));
            }
        }
        if id == "clipboard" {
            for index in 0..3 {
                assert!(
                    panel
                        .c
                        .hits
                        .iter()
                        .any(|h| h.cmd == format!("clipdrag:0:{index}"))
                );
            }
        }
        assert_eq!(h, height);
        panel.c.end(&panel.window).unwrap();
        assert!(panel.c.hits.iter().any(|a| a.cmd == hit), "{id}");
        assert_eq!(
            panel
                .c
                .hits
                .iter()
                .filter(|h| h.cmd.starts_with("level:"))
                .count(),
            2 * usize::from(t.audio())
        );
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("Panel-{id}.png")));
        }
        if id == "clipboard" {
            let row = json!({"kind":"text","name":"文本记录","id":"text"});
            for (total, next, visible) in [(7, false, 6), (7, true, 1), (0, false, 0)] {
                t.receive_clipboard(
                    0,
                    json!({"rows":vec![row.clone();total]}),
                    Default::default(),
                );
                if next {
                    t.action("next", &events.create_proxy());
                }
                panel.c.begin(&panel.window).unwrap();
                let (_, page_height) = t.panel(&mut panel.c, &d, false);
                panel.c.end(&panel.window).unwrap();
                assert_eq!(page_height, height);
                assert_eq!(
                    panel
                        .c
                        .hits
                        .iter()
                        .filter(|hit| hit.cmd.starts_with("clipdrag:"))
                        .count(),
                    visible
                );
                assert_eq!(panel.c.hits.iter().any(|hit| hit.cmd == "prev"), total > 6);
            }
        }
        if id == "timer" {
            for cmd in [
                "hour",
                "minute",
                "second",
                "delta:-1",
                "delta:3600",
                "watch",
                "toggle",
                "reset",
            ] {
                assert!(panel.c.hits.iter().any(|h| h.cmd == cmd), "{cmd}");
            }
            for (name, commands, expected) in [
                ("Running", &["quick:5"][..], "extend"),
                ("Paused", &["toggle"][..], "extend"),
                ("Stopwatch", &["reset", "watch"][..], "count"),
                ("Laps", &["toggle", "lap", "lap"][..], "older"),
            ] {
                for cmd in commands {
                    t.action(cmd, &events.create_proxy());
                }
                panel.c.begin(&panel.window).unwrap();
                let (_, height) = t.panel(&mut panel.c, &d, false);
                assert!(panel.c.hits.iter().any(|h| h.cmd == expected), "{name}");
                assert!(panel.c.hits.iter().all(|h| h.b[1] + h.b[3] <= height));
                panel.c.end(&panel.window).unwrap();
                if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
                    panel.c.export_test_frame(
                        &std::path::Path::new(&dir).join(format!("Timer-{name}.png")),
                    );
                }
            }
        }
    }
    focus.c.begin(&focus.window).unwrap();
    let clock = components::get("Clock").unwrap();
    (clock.render)(
        &mut focus.c,
        components::View {
            data: &data,
            id: "Clock",
            w: 144.,
            h: 60.,
            frame: 0,
            preview: false,
            fg: paint::WHITE,
            accent: paint::ACC,
        },
    );
    for (y, cmd) in [(19., "expand:Clock"), (50., "calendar")] {
        focus.c.mouse = (72., y);
        assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
    }
    focus.c.end(&focus.window).unwrap();
    let mut single = p.clone();
    single["Grid"]["sets"][0] = json!(["Clock", "Audio", "Weather"]);
    single["Grid"]["single"][0] = json!(true);
    single["ClockSeconds"] = json!(true);
    single["Motion"] = json!(false);
    let snap = json!({"o":single,"audio":{"name":"vivo TWS 4","pct":60,"online":true,"status":"已连接"},"weather":{"degrees":6,"condition":{"code":"100","text":"晴"},"range":[0,8]}});
    focus.window.set_inner_size(LogicalSize::new(344., 380.));
    focus.c.begin(&focus.window).unwrap();
    focus.c.mouse = (-1., -1.);
    grid::draw(Some(&mut focus.c), &snap, 0, false);
    for cmd in ["expand:Audio", "expand:Weather"] {
        let hit = focus.c.hits.iter().find(|h| h.cmd == cmd).unwrap();
        assert!((hit.b[2] - 344.).abs() < 0.1);
    }
    for (x, y, cmd) in [
        (172., 21., "expand:Clock"),
        (102., 76., "calendar"),
        (172., 76., "calendar"),
        (242., 76., "calendar"),
    ] {
        focus.c.mouse = (x, y);
        assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
    }
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("Single.png"));
    }

    let mut extras = snap.clone();
    extras["o"]["Grid"]["sets"][0] = json!([
        "usb",
        "screenTime",
        "picker",
        "stash",
        "launcher",
        "language"
    ]);
    extras["samples"] = json!({"usb":{"rows":[{"name":"E:  工作资料","root":"E:\\"},{"name":"F:  移动存储","root":"F:\\"}]},"screenTime":{"seconds":11102,"hours":[0,0,0,0,0,0,0,350,2500,1600,3000,200,0,3300]},"picker":{"items":["#8FCDF2"]},"language":{"index":0,"rows":[{"id":"en","name":"美式键盘"},{"id":"cn","name":"微软拼音"}]}});
    let (ew, eh) = grid::draw(None, &extras, 0, false);
    focus
        .window
        .set_inner_size(LogicalSize::new(ew as f64, eh.ceil() as f64));
    focus.c.begin(&focus.window).unwrap();
    grid::draw(Some(&mut focus.c), &extras, 0, false);
    for cmd in [
        "expand:usb",
        "extra:picker:pick",
        "extra:launcher:add",
        "extra:stash:add",
        "extra:language:select:en",
    ] {
        assert!(focus.c.hits.iter().any(|hit| hit.cmd == cmd), "{cmd}");
    }
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("ExtrasColumn.png"));
    }
    focus.window.set_inner_size(LogicalSize::new(344., 380.));
    let mut column = snap.clone();
    column["o"]["Grid"]["sets"][0] = json!(["Clock", "Weather", "net", "days"]);
    column["o"]["Grid"]["style"][0]["days"] = json!({"bgOpacity":5});
    column["samples"] = json!({"net":{"text":"↓ 12 KB/s   ↑ 0 KB/s","bars":[0.1,0.2,0.12,0.4,0.2,0.1]},"days":{"title":"初期答辩","text":"还有 1 天","sub":"2027-01-03"}});
    focus.c.begin(&focus.window).unwrap();
    focus.c.mouse = (-1., -1.);
    grid::draw(Some(&mut focus.c), &column, 0, false);
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("Column.png"));
    }
    let mut clock_only = snap.clone();
    clock_only["o"]["Grid"]["sets"][0] = json!(["Clock"]);
    for (twelve, seconds) in [(false, true), (true, true), (true, false), (false, false)] {
        clock_only["o"]["Clock12"] = json!(twelve);
        clock_only["o"]["ClockSeconds"] = json!(seconds);
        clock_only["o"]["ClockNumeric"] = json!(twelve);
        let (width, height) = grid::draw(None, &clock_only, 0, false);
        focus
            .window
            .set_inner_size(LogicalSize::new(width as f64, height.ceil() as f64));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &clock_only, 0, false);
        focus.c.end(&focus.window).unwrap();
        let hit = focus.c.hits.iter().find(|h| h.cmd == "calendar").unwrap();
        let time = focus
            .c
            .hits
            .iter()
            .find(|h| h.cmd == "expand:Clock")
            .unwrap();
        assert_eq!(hit.b[2], width);
        assert_eq!(time.b[2], width);
        assert!((time.b[1] + time.b[3] - hit.b[1]).abs() < 0.01);
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            focus.c.export_test_frame(
                &std::path::Path::new(&dir).join(format!("Clock-{twelve}-{seconds}.png")),
            );
        }
    }
    let mut metrics = snap.clone();
    metrics["samples"] = json!({
        "hotspot":{"on":false,"text":"已关闭"},
        "perf":{"text":"CPU 18%   GPU 43%","sub":"内存  81%  ·  3.0 GB 可用","progress":0.81},
        "sit":{"text":"已使用 1 分钟","sub":"点击重置 · 空闲 3 分钟重置","progress":0.1},
        "timer":{"text":"00:05:00","sub":"倒计时"},
        "year":{"text":"今年 0.4%","sub":"今日 49%   本月 4%","progress":0.004},
        "uptime":{"text":"0 小时 37 分","sub":"今天 09:42 启动"},"temp":{"text":"GPU 86°C","sub":"NVIDIA"},
        "volume":{"text":"44%","progress":0.44,"input":{"text":"60%","progress":0.6}},
        "disk":{"title":"E 盘 · 可用空间","text":"558.0 / 954 GB","sub":"已用 41%","progress":0.41},
        "focus":sources::preview_focus("25/5"),
        "ping":{"text":"694.34 ms","sub":"ChatGPT · HTTPS"},
        "work":{"text":"06:08:32","sub":"09:00–18:00","progress":0.26},
        "brightness":{"levels":[70,29],"text":"70% · 29%","sub":"2 块可控屏幕"},
        "codex":{"plan":"PLUS","time":"11:32","hour":{"left":56,"reset":chrono::Local::now().timestamp()+3600},"week":{"left":84,"reset":chrono::Local::now().timestamp()+86400}},
        "power":{"text":"99% · 已接电源","sub":"电池供电时始终节能","progress":0.99,"limit":100}
    });
    for (name, ids, actions) in [
        (
            "System",
            json!([
                "hotspot",
                "perf",
                "sit",
                "timer",
                "clipboard",
                "year",
                "uptime",
                "temp"
            ]),
            vec![
                "timer_toggle",
                "expand:clipboard",
                "clipboard_history",
                "component:sit:sit",
                "component:hotspot:hotspot_on",
            ],
        ),
        (
            "Controls",
            json!([
                "capture",
                "volume",
                "disk",
                "focus",
                "ping",
                "work",
                "codex",
                "brightness",
                "power"
            ]),
            vec![
                "snip",
                "record",
                "component:volume:mic",
                "component:volume:mute",
                "component:focus:focus",
                "component:codex:refresh",
                "expand:brightness",
                "level:0",
                "level:1",
                "component:power:limit:100",
            ],
        ),
    ] {
        metrics["o"]["Grid"]["sets"][0] = ids;
        let (width, height) = grid::draw(None, &metrics, 0, false);
        focus
            .window
            .set_inner_size(LogicalSize::new(width as f64, height.ceil() as f64));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &metrics, 0, false);
        for cmd in actions {
            let b = focus
                .c
                .hits
                .iter()
                .find(|hit| hit.cmd == cmd)
                .unwrap_or_else(|| panic!("{cmd}"))
                .b;
            focus.c.mouse = (b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
            assert_eq!(focus.c.hovered().unwrap().cmd, cmd);
            if cmd == "component:sit:sit" {
                focus.c.desktop_button_feedback("");
                focus.c.desktop_button_feedback(cmd);
            }
        }
        focus.c.end(&focus.window).unwrap();
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            focus
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("{name}.png")));
        }
    }
    let mut flip = metrics.clone();
    flip["o"]["Grid"]["sets"][0] = json!(["timer", "clipboard", "perf"]);
    flip["o"]["Grid"]["breaks"] = json!([2]);
    flip["page"] = json!(1);
    for style in 0..4 {
        flip["o"]["PageEffect"] = json!(style);
        focus.c.motion = true;
        focus.c.page_slide =
            grid::PageSlide::start(None, 0, 1, 0.5, Instant::now() - Duration::from_millis(70));
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &flip, 0, false);
        assert!(focus.c.transitioning);
        assert!(focus.c.hits.iter().any(|h| h.cmd == "disabled"));
        assert!(
            !focus
                .c
                .hits
                .iter()
                .any(|h| h.cmd == "timer_toggle" || h.cmd == "expand:perf")
        );
        focus.c.end(&focus.window).unwrap();
        focus.c.motion = false;
        focus.c.begin(&focus.window).unwrap();
        grid::draw(Some(&mut focus.c), &flip, 0, false);
        assert!(focus.c.page_slide.is_none());
        assert!(focus.c.hits.iter().any(|h| h.cmd == "expand:perf"));
        focus.c.end(&focus.window).unwrap();
    }
    let mut sample = json!({"o":p,"samples":{
        "screenTime":{"active":true,"seconds":15280,"hours":[0,0,0,0,0,0,0,0,700,2600,1800,2350,800,2000,1500,2700,830],"rows":[{"name":"Code","seconds":8400},{"name":"Chrome","seconds":6100}]},
        "language":{"text":"微信输入法","index":0,"sub":"简体中文（中国大陆）","count":3,"rows":[{"id":"wx","name":"微信输入法","sub":"简体中文（中国大陆）"},{"id":"py","name":"微软拼音","sub":"简体中文（中国大陆）"},{"id":"us","name":"美式键盘","sub":"英语（美国）"}]},
        "usb":{"rows":[{"id":"E-1","name":"E:  工作文件","sub":"可用 62.4 / 128 GB"}]},
        "picker":{"items":["#A8D9FF"]},
        "launcher":{"items":["Code.exe","终端.lnk","音乐.lnk"]},
        "stash":{"items":["项目计划.docx","演示文稿.pptx"]}
    }});
    sample["o"]["Grid"]["sets"][0] = json!([
        "screenTime",
        "language",
        "launcher",
        "stash",
        "picker",
        "usb"
    ]);
    sample["o"]["Grid"]["single"][0] = json!(true);
    focus.window.set_inner_size(LogicalSize::new(344., 510.));
    focus.c.begin(&focus.window).unwrap();
    grid::draw(Some(&mut focus.c), &sample, 0, false);
    for cmd in [
        "expand:screenTime",
        "expand:language",
        "extra:launcher:open:0",
        "expand:stash",
        "extra:picker:pick",
        "expand:usb",
    ] {
        assert!(focus.c.hits.iter().any(|h| h.cmd == cmd), "{cmd}");
    }
    focus.c.end(&focus.window).unwrap();
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        focus
            .c
            .export_test_frame(&std::path::Path::new(&dir).join("Extras.png"));
    }
    let mut example = sample.clone();
    let mut preview = Panel::new(detail("launcher"), &events, &p);
    for cols in 1..=6 {
        let mut manual = sample.clone();
        manual["o"]["LauncherColumns"] = json!(cols);
        manual["samples"]["launcher"]["items"] = json!(vec!["Code.exe"; cols + 1]);
        let c = &mut preview.c;
        preview.window.set_inner_size(LogicalSize::new(344., 111.));
        c.begin(&preview.window).unwrap();
        components::extras::draw(
            c,
            components::View {
                data: &manual,
                id: "launcher",
                w: 344.,
                h: 111.,
                frame: 0,
                preview: false,
                fg: paint::WHITE,
                accent: paint::ACC,
            },
        );
        assert!(!c.hits.iter().any(|hit| hit.cmd == "extra:launcher:choose"));
        let cells = c
            .hits
            .iter()
            .filter(|hit| hit.cmd.starts_with("extra:launcher:open:"))
            .collect::<Vec<_>>();
        assert_eq!(cells.len(), cols + 1);
        let last = cells[cols - 1].b;
        assert!((last[0] + last[2] - 344.).abs() < 0.01);
        assert!(cells[cols].b[1] > last[1]);
        c.end(&preview.window).unwrap();
    }
    let apps = [
        r"C:\Windows\explorer.exe",
        r"C:\Windows\System32\notepad.exe",
        r"C:\Windows\System32\calc.exe",
        r"C:\Windows\System32\cmd.exe",
    ];
    for path in apps {
        components::extras::icons::example(path);
    }
    for width in [170., 344.] {
        example["samples"]["launcher"]["items"] = json!(apps);
        example["samples"]["stash"]["items"] = json!([
            "项目计划.docx",
            "演示文稿.pptx",
            "预算表.xlsx",
            "参考图片.png"
        ]);
        let ids = ["stash", "launcher", "language"];
        let heights = ids.map(|id| {
            components::get(id)
                .unwrap()
                .measure(&example, width, 1.)
                .unwrap()
                .1
        });
        let height = heights.iter().sum::<f32>() + 64.;
        preview
            .window
            .set_inner_size(LogicalSize::new(width + 32., height));
        preview.c.begin(&preview.window).unwrap();
        let c = &mut preview.c;
        c.fill([0., 0., width + 32., height], 16., 0xff162232);
        let mut top = 15.;
        for (id, h) in ids.into_iter().zip(heights) {
            c.tr = [16., top, 1.];
            let start = c.hits.len();
            components::extras::draw(
                c,
                components::View {
                    data: &example,
                    id,
                    w: width,
                    h,
                    frame: 0,
                    preview: false,
                    fg: paint::WHITE,
                    accent: paint::ACC,
                },
            );
            let hits = &c.hits[start..];
            assert!(hits.iter().all(|hit| hit.b[0] >= 15.
                && hit.b[0] + hit.b[2] <= width + 17.
                && hit.b[1] + hit.b[3] <= top + h + 1.));
            let prefix = if id == "language" {
                "extra:language:select:".into()
            } else {
                format!("extra:{id}:open:")
            };
            let actions = hits
                .iter()
                .filter(|hit| hit.cmd.starts_with(&prefix))
                .collect::<Vec<_>>();
            assert_eq!(actions.len(), if id == "language" { 3 } else { 4 });
            assert!(actions.iter().all(|h| h.hint.is_empty()));
            assert!(!hits.iter().any(|hit| hit.cmd == "extra:stash:add"));
            top += h + 17.;
        }
        c.tr = [0., 0., 1.];
        c.end(&preview.window).unwrap();
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            c.export_test_frame(&std::path::Path::new(&dir).join(format!("Tools-{width}.png")));
        }
    }
    let mut usb = components::extras::Extra::default();
    let proxy = events.create_proxy();
    let mut files = components::extras::Extra::default();
    files.add("launcher", vec![r"C:\one.exe".into(), r"C:\two.exe".into()]);
    files.sorting = Some(1);
    files.drop_launcher((45., 120.));
    assert_eq!(files.sample()["items"][0], r"C:\two.exe");
    files.sorting = Some(0);
    files.drop_launcher((45., 165.));
    assert_eq!(files.sample()["items"][0], r"C:\one.exe");
    let mut stash = components::extras::Extra::default();
    stash.add("stash", vec![r"C:\test.docx".into()]);
    stash.action("stash", "clear", &V::Null, &proxy);
    assert_eq!(stash.sample()["items"][0], r"C:\test.docx");
    stash.action("stash", "clear", &V::Null, &proxy);
    assert_eq!(stash.sample()["items"], json!([]));
    let drives = &sample["samples"]["usb"];
    assert_eq!(usb.action("usb", "eject:E-1", drives, &proxy), None);
    assert_eq!(usb.action("usb", "eject:E-2", drives, &proxy), None);
    assert_eq!(
        usb.action("usb", "eject:E-1", drives, &proxy).as_deref(),
        Some("usb:eject:E-1")
    );
    for id in [
        "screenTime",
        "language",
        "usb",
        "stash",
        "picker",
        "launcher",
        "volume",
    ] {
        let mut t = components::tools::Tools::default();
        t.active = id.into();
        if matches!(id, "stash" | "launcher") {
            t.extra.add(
                id,
                sample["samples"][id]["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| std::path::Path::new(r"C:\示例").join(name.as_str().unwrap()))
                    .collect(),
            );
        }
        if id == "volume" {
            t.action("apps", &events.create_proxy());
            t.audio_reply(0,json!([{}, {}, [{"name":"Chrome","id":"a","level":40},{"name":"音乐","id":"b","level":85}]]));
        }
        let mut panel = Panel::new(detail(id), &events, &p);
        panel.window.set_inner_size(LogicalSize::new(374., 440.));
        panel.c.begin(&panel.window).unwrap();
        let (_, h) = t.panel(&mut panel.c, &sample, false);
        assert!(
            panel.c.hits.iter().all(|hit| hit.b[1] + hit.b[3] <= h + 1.),
            "{id}"
        );
        if id == "language" {
            assert_eq!(
                panel
                    .c
                    .hits
                    .iter()
                    .filter(|h| h.cmd.starts_with("extra:language:select:"))
                    .count(),
                3
            );
        }
        if id == "launcher" {
            let hits = &panel.c.hits;
            assert!(
                !hits
                    .iter()
                    .any(|hit| hit.cmd.starts_with("extra:launcher:first:"))
            );
            assert!(hits.iter().any(|hit| hit.cmd == "extra:launcher:remove:1"));
        }
        if id == "volume" {
            assert!(panel.c.hits.iter().any(|hit| hit.cmd == "level:2"));
        }
        panel.c.end(&panel.window).unwrap();
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("Extra-{id}.png")));
        }
    }
    let mut board = Panel::new(BOARD, &events, &p);
    board.window.set_inner_size(LogicalSize::new(960., 660.));
    let mut draft = p.clone();
    draft["Grid"]["sets"][0] = json!(["Clock", "days", "timer"]);
    draft["Grid"]["args"]["days"] = json!("测试 2030-01-01");
    let snapshot = json!({"o":draft,"organize":true});
    board.c.begin(&board.window).unwrap();
    grid::overview(&mut board.c, &snapshot, &mut board.board);
    board.c.end(&board.window).unwrap();
    let tile = board
        .c
        .hits
        .iter()
        .find(|h| h.cmd == "arrange:days")
        .unwrap()
        .b;
    board.board.start(&draft, "days", tile, (tile[0], tile[1]));
    board.c.mouse = (80., 35.);
    board.board.drop_at(&mut draft, &board.c);
    assert!(!grid::has(&draft, "days"));
    assert_eq!(grid::arg(&draft, "days"), "测试 2030-01-01");
    assert_eq!(grid::ids(&draft), &[json!("Clock"), json!("timer")]);
    let mut cal = Panel::new(CAL, &events, &p);
    cal.window.set_inner_size(LogicalSize::new(476., 566.));
    let example = format!("agenda_note:{}:1", chrono::Local::now().date_naive());
    for name in ["Calendar", "Agenda", "PlanDetail", "Pending"] {
        if name == "Agenda" {
            cal.form.calendar.test_history();
        }
        if name == "Pending" {
            cal.form.calendar.action("history_back");
            cal.form.calendar.action("agenda_filter:1");
        }
        if name == "PlanDetail" {
            cal.form.calendar.action(&example);
        }
        cal.c.begin(&cal.window).unwrap();
        calendar::draw(&mut cal.c, &mut cal.form.calendar, false, 1., &p, false);
        cal.c.end(&cal.window).unwrap();
        let cmd = match name {
            "Calendar" => "memo_history",
            "Agenda" | "Pending" => &example,
            _ => "agenda_edit",
        };
        assert!(cal.c.hits.iter().any(|h| h.cmd == cmd));
        if name == "Calendar" {
            for (point, action) in [
                ((80., 24.), "picker"),
                ((220., 25.), "memo_history"),
                ((80., 62.), "drag"),
                ((238., 5.), "drag"),
            ] {
                cal.c.mouse = point;
                assert_eq!(cal.c.hovered().unwrap().cmd, action);
            }
        }
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            cal.c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("{name}.png")));
        }
    }
    let mut menu = Panel::new(MENU, &events, &p);
    menu.c.begin(&menu.window).unwrap();
    ui::menu(&mut menu.c);
    menu.c.end(&menu.window).unwrap();
    assert_eq!(
        menu.c
            .hits
            .iter()
            .map(|h| h.cmd.as_str())
            .collect::<Vec<_>>(),
        ["settings", "exit"]
    );
    if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
        menu.c
            .export_test_frame(&std::path::Path::new(&dir).join("Menu.png"));
    }
    let mut panel = Panel::new(SETTINGS, &events, &p);
    let d = json!({"o":p,"samples":{"work":sources::schedule("09:00-18:00",chrono::Local::now().time())},"memos":[{"label":"今天","text":"提交报告"},{"label":"1/3","text":"初期答辩"}]});
    for (width, height) in [(440., 348.), (792., 646.)] {
        panel.window.set_inner_size(LogicalSize::new(width, height));
        panel.form.action("tab:3");
        for n in 0..grid::PAGE_EFFECTS.len() {
            panel.form.action(&format!("page_effect:{n}"));
            assert_eq!(panel.form.draft["PageEffect"], n);
            panel.c.begin(&panel.window).unwrap();
            panel.form.draw(&mut panel.c, &d, 0);
            panel.c.end(&panel.window).unwrap();
            if width > 500. {
                assert!(
                    panel
                        .c
                        .hits
                        .iter()
                        .any(|hit| hit.cmd == format!("page_effect:{n}"))
                );
            }
        }
        panel.form.action("tab:5");
        panel.c.begin(&panel.window).unwrap();
        panel.form.draw(&mut panel.c, &d, 0);
        panel.c.end(&panel.window).unwrap();
        assert!(
            panel
                .c
                .hits
                .iter()
                .any(|hit| hit.cmd == "board:open" && hit.b[1] < 160.)
        );
        if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join(format!("Layout-{width}.png")));
        }
        panel.form.action("tab:4");
        for id in components::CATALOG.iter().map(|item| item.id) {
            panel.form.tile = id.into();
            panel.form.action(&format!("guide:{id}"));
            panel.c.begin(&panel.window).unwrap();
            panel.form.draw(&mut panel.c, &d, 0);
            panel.c.end(&panel.window).unwrap();
            assert!(panel.c.hits.iter().any(|hit| hit.cmd == "guide_close"));
            if id == "Weather" {
                for cmd in ["guide_project", "guide_host", "guide_weather"] {
                    let b = panel.c.hits.iter().find(|hit| hit.cmd == cmd).unwrap().b;
                    panel.c.mouse = (b[0] + b[2] / 2., b[1] + b[3] / 2.);
                    assert_eq!(panel.c.hovered().unwrap().cmd, cmd);
                }
                panel.c.mouse = (-1., -1.);
            }
            assert!(panel.c.hits.iter().all(|hit| hit.cmd.starts_with("guide_")));
            if matches!(id, "Weather" | "RecentMemos" | "days")
                && let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW")
            {
                panel.c.export_test_frame(
                    &std::path::Path::new(&dir).join(format!("Guide-{id}-{width}.png")),
                );
            }
            panel.form.action("guide_close");
        }
    }
    panel.form.action("guide:Weather");
    panel.form.action("guide_weather");
    assert_eq!(panel.form.tab, 2);
    assert!(panel.form.popup.is_empty());
    panel.window.set_inner_size(LogicalSize::new(964., 646.));
    for enabled in [false, true] {
        for key in ["Warnings", "Alerts", "Cooling"] {
            panel.form.draft[key] = json!(enabled);
        }
        panel.c.begin(&panel.window).unwrap();
        panel.form.draw(&mut panel.c, &d, 0);
        panel.c.end(&panel.window).unwrap();
        let has = |cmd: &str| panel.c.hits.iter().any(|h| h.cmd == cmd);
        for (key, _) in components::quick::switches("Weather") {
            assert!(!has(&format!("toggle:{key}")));
        }
        assert!(has("edit:WeatherMinutes"));
        for cmd in [
            "toggle:PriorityPulse",
            "edit:CoolingDegrees",
            "edit:Threshold",
        ] {
            assert_eq!(has(cmd), enabled, "{cmd}");
        }
        if enabled && let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW") {
            panel
                .c
                .export_test_frame(&std::path::Path::new(&dir).join("WeatherDetail.png"));
        }
    }
    let mut d = d;
    d["samples"]["launcher"] = sample["samples"]["launcher"].clone();
    d["samples"]["focus"] = sources::preview_focus("25/5");
    d["samples"]["days"] = json!({"title":"1/2  旅行","sub":"2030-06-01","text":"还有 20 天"});
    panel.form.draft["Grid"]["args"]["days"] = json!("旅行 2030-06-01");
    panel.form.draft["ExtraDays"] = json!(["生日 2030-08-08"]);
    d["samples"]["power"] =
        json!({"text":"67% · 电池供电","sub":"低于 20% 自动节能","limit":20,"progress":0.67});
    panel.form.tab = 4;
    panel.form.tile = "Clock".into();
    panel.form.section = 1;
    for single in [true, false] {
        panel.form.draft["Grid"]["single"][0] = json!(single);
        panel.c.begin(&panel.window).unwrap();
        panel.form.draw(&mut panel.c, &d, 0);
        panel.c.end(&panel.window).unwrap();
        assert_eq!(
            panel
                .c
                .hits
                .iter()
                .any(|h| h.cmd.starts_with("grid:span:Clock:")),
            !single
        );
        assert!(
            panel
                .c
                .hits
                .iter()
                .any(|h| h.cmd.starts_with("grid:size:Clock:"))
        );
    }
    for width in [792., 440.] {
        panel.window.set_inner_size(LogicalSize::new(width, 646.));
        for component in components::CATALOG {
            let id = component.id;
            panel.form.tile = id.into();
            for section in 0..3 {
                panel.form.section = section;
                panel.c.begin(&panel.window).unwrap();
                panel.form.draw(&mut panel.c, &d, 0);
                panel.c.end(&panel.window).unwrap();
                let hits = &panel.c.hits;
                assert!(
                    !hits
                        .iter()
                        .any(|h| h.cmd.starts_with("component:") || h.cmd.starts_with("expand:"))
                );
                assert!(
                    !hits
                        .iter()
                        .any(|h| matches!(h.cmd.as_str(), "solo" | "restore_layout"))
                );
                assert!(!hits.iter().any(|h| h.cmd == "board:open"));
                if form::guide::available(id) {
                    assert!(hits.iter().any(|h| h.cmd == format!("guide:{id}")));
                }
                assert!(hits.iter().any(|h| h.cmd == "section:0"), "{id}");
                assert!(hits.iter().any(|h| h.cmd == "section:1"), "{id}");
                if section == 1 {
                    assert!(
                        hits.iter().any(|h| h.cmd == format!("grid:reset:{id}")),
                        "{id}"
                    );
                }
                if id == "launcher" && section == 0 {
                    assert!(!hits.iter().any(|hit| hit.cmd == "extra:launcher:choose"));
                    for command in [
                        "extra:launcher:add",
                        "extra:launcher:folder",
                        "launcher_columns:0",
                        "launcher_columns:6",
                    ] {
                        assert!(
                            hits.iter().any(|hit| hit.cmd == command),
                            "{command} at {width}"
                        );
                    }
                    assert!(
                        !hits
                            .iter()
                            .any(|hit| hit.cmd.starts_with("extra:launcher:open:"))
                    );
                }
                if section == 0 {
                    for (key, _) in components::quick::switches(id) {
                        assert!(
                            hits.iter().any(|h| h.cmd == format!("toggle:{key}")),
                            "{id} {key}"
                        );
                    }
                }
                if let Ok(dir) = std::env::var("DG_INSPECTOR_PREVIEW")
                    && matches!(
                        (id, section, width as i32),
                        ("RecentMemos", 0, 792)
                            | ("launcher", 0, 792)
                            | ("Clock", 1, 792)
                            | ("focus", 0, 792)
                            | ("power", 0, 792)
                            | ("days", 0, 792)
                            | ("work", 0, 440)
                            | ("Weather", 0, 792)
                    )
                {
                    panel
                        .c
                        .export_test_frame(&std::path::Path::new(&dir).join(format!("{id}.png")));
                }
            }
        }
    }
}
