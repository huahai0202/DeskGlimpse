use super::*;
use crate::{config, form::Form};
#[test]
fn quota_visibility_follows_page_and_reveal() {
    let mut d = json!({"o":config::defaults()});
    d["o"]["Grid"]["sets"][0] = json!(["Clock", "codex"]);
    d["o"]["Grid"]["breaks"] = json!([1]);
    paginate(&mut d, 700., 0);
    assert_eq!(d["codexVisible"], false);
    paginate(&mut d, 700., 1);
    assert_eq!(d["codexVisible"], true);
    d["reveal"] = json!("Clock");
    paginate(&mut d, 700., 1);
    assert_eq!(d["codexVisible"], false);
}
#[test]
fn legacy_migration_is_idempotent_and_preserves_registered_state() {
    for order in ["TDM", "TMD", "DTM", "DMT", "MTD", "MDT"] {
        let mut p = config::defaults();
        load_layout(&mut p, &json!({"Order":order,"Audio":false,"Clock":true}));
        assert!(valid(&p["Grid"]));
        assert!(!has(&p, "Audio") && has(&p, "Clock"));
        assert!(p.get("Audio").is_none());
        let saved = p.clone();
        load_layout(&mut p, &saved);
        assert_eq!(p, saved);
    }
    let mut p = config::defaults();
    let mut stored = p.clone();
    stored["Grid"]["sets"][0] = json!(["net", "hotspot", "Audio", "Weather"]);
    stored["Grid"]["args"]["focus"] = json!("37/9");
    stored["Grid"]["style"][0]["Audio"] = json!({"size":2});
    stored["Audio"] = json!(false);
    load_layout(&mut p, &stored);
    assert_eq!(p["Grid"], stored["Grid"]);
    assert!(has(&p, "Audio"));
}
#[test]
fn all_components_have_a_standalone_layout() {
    let mut p = config::defaults();
    for c in CATALOG {
        p["Grid"]["sets"][0] = json!([c.id]);
        for size in 0..3 {
            p["Grid"]["style"][0][c.id]["size"] = json!(size);
            let d = json!({"o":p});
            let (width, pages) = layout(&d);
            assert_eq!(pages[0].tiles.len(), 1, "{}", c.id);
            let t = &pages[0].tiles[0];
            assert!(t.x >= -0.001 && t.x + t.w * t.z <= width + 0.001 && t.h > 0.);
        }
    }
}
#[test]
fn calendar_countdown_reuses_one_tile_and_preserves_order() {
    let mut p = config::defaults();
    unify(&mut p);
    let date = chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap();
    set_countdown(&mut p, date, Some(" 初期 答辩 "));
    assert_eq!(parts(&p, "days"), ["初期 答辩", "2027-01-04"]);
    assert!(has(&p, "days"));
    let initial = p.clone();
    let order = ids(&initial);
    set_countdown(&mut p, date, Some("发布"));
    assert_eq!(ids(&p), order);
    set_countdown(&mut p, date, None);
    assert_eq!(arg(&p, "days"), "");
    assert_eq!(ids(&p), order);
}
#[test]
fn independent_countdown_dates() {
    let mut p = config::defaults();
    let a = "2030-01-01".parse().unwrap();
    let b = "2030-12-31".parse().unwrap();
    set_countdown(&mut p, a, Some("元旦"));
    set_countdown(&mut p, b, Some("年末"));
    assert_eq!(countdowns(&p).len(), 2);
    cycle_day(&mut p, false);
    assert_eq!(countdowns(&p)[0].0, a);
    set_countdown(&mut p, b, Some("跨年"));
    set_countdown(&mut p, a, None);
    assert_eq!(countdowns(&p), vec![(b, "跨年".into())]);
}
#[test]
fn module_badges_are_distinct() {
    let mut glyphs = std::collections::HashSet::new();
    for id in CATALOG.iter().map(|c| c.id) {
        let glyph = symbol(id);
        assert_ne!(glyph, symbol(""), "{id}");
        assert!(glyphs.insert(glyph), "{id}");
    }
}
#[test]
fn inspector_choices_are_idempotent() {
    let mut f = Form::new(&config::defaults());
    unify(&mut f.draft);
    for cmd in [
        "grid:columns:0",
        "grid:span:Clock:1",
        "grid:size:Clock:2",
        "grid:color:Clock:4",
        "grid:opacity:Clock:3",
    ] {
        f.action(cmd);
        f.action(cmd);
    }
    assert_eq!(f.draft["Grid"]["single"][0], true);
    for (key, n) in [("span", 1), ("size", 2), ("color", 4), ("opacity", 3)] {
        assert_eq!(style(&f.draft, "Clock", key), n);
    }
    f.action("grid:reset:Clock");
    assert_eq!(style(&f.draft, "Clock", "color"), 0);
    assert_eq!(style(&f.draft, "Clock", "span"), 1);
    f.action("grid:columns:1");
    assert_eq!(style(&f.draft, "Clock", "span"), 1);
}
#[test]
fn background_is_independent_and_resets_without_changing_neighbors() {
    let mut f = Form::new(&config::defaults());
    unify(&mut f.draft);
    f.action("grid:bgColor:Clock:3");
    f.action("grid:bgOpacity:Clock:8");
    f.action("grid:opacity:Clock:2");
    assert_eq!(background(&f.draft, "Clock"), 0xcc773e50);
    assert_eq!(background(&f.draft, "Audio") >> 24, 0);
    let d = json!({"o":f.draft});
    let (_, pages) = layout(&d);
    let clock = &pages[0].tiles[0];
    assert!((clock.w * clock.z - 220.).abs() < 0.01);
    f.action("grid:bgOpacity:Clock:0");
    assert_eq!(background(&f.draft, "Clock") >> 24, 0);
    assert_eq!(style(&f.draft, "Clock", "opacity"), 2);
    f.action("grid:reset:Clock");
    assert_eq!(style(&f.draft, "Clock", "bgColor"), 0);
    assert_eq!(style(&f.draft, "Clock", "opacity"), 0);
}
#[test]
fn global_background_inherits_and_only_explicit_apply_replaces_overrides() {
    let original = config::defaults();
    let mut f = Form::new(&original);
    unify(&mut f.draft);
    f.action("grid:size:Clock:2");
    f.action("grid:color:Clock:3");
    f.action("grid:bgColor:Clock:1");
    f.action("grid:bgOpacity:Audio:0");
    f.action("grid:bgColor:*:5");
    f.action("grid:bgOpacity:*:8");
    assert_eq!(background(&f.draft, "Clock"), 0x80244c70);
    assert_eq!(background(&f.draft, "Audio") >> 24, 0);
    f.action("grid:add:net");
    assert_eq!(background(&f.draft, "net"), 0xcc205957);
    let order = ids(&f.draft).to_vec();
    f.action("grid:applyBackground");
    let saved = config::draft(&original, &f.msg(), false).unwrap();
    for component in CATALOG {
        assert_eq!(background(&saved, component.id), 0xcc205957);
    }
    assert_eq!(style(&saved, "Clock", "size"), 2);
    assert_eq!(style(&saved, "Clock", "color"), 3);
    assert_eq!(ids(&saved), order);
    f.action("grid:bgOpacity:Clock:0");
    assert_eq!(background(&f.draft, "Clock") >> 24, 0);
    f.action("grid:reset:Clock");
    assert_eq!(background(&f.draft, "Clock"), 0xcc205957);
    f.action("grid:bgOpacity:*:0");
    assert_eq!(background(&f.draft, "Clock") >> 24, 0);
}
#[test]
fn catalog_roundtrip_and_no_duplicates() {
    let p = config::defaults();
    let mut f = Form::new(&p);
    unify(&mut f.draft);
    for k in CATALOG.iter().map(|c| c.id) {
        f.action(&format!("grid:add:{k}"));
        assert_eq!(background(&f.draft, k) >> 24, 0);
        f.action(&format!("grid:bgColor:{k}:5"));
        assert_eq!(background(&f.draft, k), 0x80205957);
        f.action(&format!("grid:bgOpacity:{k}:10"));
        f.action(&format!("grid:opacity:{k}"));
        assert_eq!(background(&f.draft, k), 0xff205957);
        f.action(&format!("grid:span:{k}"));
    }
    assert_eq!(ids(&f.draft).len(), CATALOG.len());
    let saved = config::draft(&p, &f.msg(), false).unwrap();
    assert_eq!(saved["Grid"], f.draft["Grid"]);
    assert!(serde_json::to_vec(&saved).unwrap().len() < 65536);
    for k in CATALOG.iter().map(|c| c.id) {
        f.action(&format!("grid:remove:{k}"));
    }
    assert_eq!(ids(&f.draft).len(), 1);
    assert!(config::valid(&f.draft).is_ok());
}
#[test]
fn preserve_current_layout_and_restore_legacy_snapshot() {
    let mut p = config::defaults();
    p["Grid"]["slot"] = json!(3);
    p["Grid"]["auto"] = json!(true);
    let original = ids(&p).to_vec();
    unify(&mut p);
    assert_eq!(original, ids(&p));
    assert!(!has(&p, "Weather"));
    assert!(p["Grid"]["auto"].is_null());
    p["Grid"]["previous"] = p["Grid"]["sets"][2].take();
    p["Grid"]["previousBreaks"] = json!([2]);
    p["Grid"]["sets"][2] = json!(["Media"]);
    assert!(can_restore_layout(&p));
    restore_layout(&mut p);
    assert!(!can_restore_layout(&p));
    assert_eq!(breaks(&p), Some(vec![2]));
    assert_eq!(ids(&p), original);
    unify(&mut p);
    assert_eq!(ids(&p), original);
}
#[test]
fn removed_controller_preserves_page_boundaries() {
    let mut g = defaults();
    g["slot"] = json!(1);
    g["sets"][0] = json!(["Clock", "Pad", "Weather", "Audio"]);
    g["previous"] = g["sets"][0].clone();
    g["breaks"] = json!([1, 3]);
    g["previousBreaks"] = json!([2]);
    migrate(&mut g);
    assert_eq!(g["sets"][0], json!(["Clock", "Weather", "Audio"]));
    assert_eq!(g["breaks"], json!([1, 2]));
    assert_eq!(g["previousBreaks"], json!([1]));
}
#[test]
fn migrate_old_switches() {
    let mut p = config::defaults();
    load_layout(&mut p, &json!({"SwapDevices":true,"Media":false}));
    assert!(p.get("Media").is_none());
    assert_eq!(
        p["Grid"]["sets"][0],
        json!(["Clock", "Weather", "Audio", "RecentMemos"])
    );
}
#[test]
fn quick_settings_and_reveal() {
    let mut p = config::defaults();
    unify(&mut p);
    let mut sel = String::new();
    set_part(&mut p, "focus:0", "37");
    set_part(&mut p, "focus:1", "8");
    for cmd in ["add:focus", "quick:Media:2", "reset:focus"] {
        change(&mut p, cmd, &mut sel);
    }
    assert_eq!(arg(&p, "focus"), "37/8");
    assert_eq!(p["Lyrics"], true);
    assert_eq!(p["TwoLines"], true);
    let mut d = json!({"o":p,"reveal":"focus"});
    assert_eq!(paginate(&mut d, 130., 0), 1);
}
#[test]
fn two_pages_ignore_capacity_and_keep_hidden_tiles() {
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(["Clock", "timer", "Media", "net"]);
    p["Grid"]["split"] = json!(4);
    let mut sel = String::new();
    edit_pages(&mut p, "board:add");
    assert!(append_to_page(&mut p, "net", 1));
    assert_eq!(boundary(&p), 3);
    assert!(insert_at(&mut p, "timer", "net", false));
    assert_eq!(boundary(&p), 2);
    for height in [130., 1800.] {
        for title in ["", "live"] {
            let mut d = json!({"o":p,"media":{"title":title},"reveal":"timer"});
            assert_eq!(paginate(&mut d, height, 0), 1);
            let (_, pages) = layout(&d);
            assert_eq!(pages.len(), 2);
            assert_eq!(pages[1].tiles[0].id, "timer");
            let pad = &pages[1].tiles[0];
            assert_eq!(pad.x, (220. - pad.w * pad.z) / 2.);
        }
    }
    let mut saved = config::defaults();
    load_layout(&mut saved, &p);
    assert_eq!(saved["Grid"], p["Grid"]);
    assert_eq!(boundary(&saved), 2);
    change(&mut saved, "remove:Clock", &mut sel);
    assert_eq!(boundary(&saved), 1);
    assert!(append_to_page(&mut saved, "Media", 1));
    assert_eq!(boundary(&saved), 0);
    assert!(append_to_page(&mut saved, "timer", 0));
    assert_eq!(boundary(&saved), 1);
    assert_eq!(ids(&saved)[0], "timer");
}
#[test]
fn board_can_receive_drops_on_an_empty_second_page() {
    let mut p = config::defaults();
    let state = json!({"o":p});
    init_pages(&mut p, &state);
    assert_eq!(layout(&json!({"o":p,"organize":true})).1.len(), 1);
    edit_pages(&mut p, "board:add");
    let d = json!({"o":p,"organize":true});
    assert_eq!(layout(&d).1.len(), 2);
    let last = ids(&p).last().unwrap().as_str().unwrap().to_owned();
    assert!(append_to_page(&mut p, &last, 1));
    assert_eq!(boundary(&p), ids(&p).len() - 1);
    assert!(append_to_page(&mut p, &last, 0));
    assert_eq!(boundary(&p), ids(&p).len());
}
#[test]
fn multiple_pages_round_trip_and_delete_only_empty() {
    let mut p = config::defaults();
    p["Grid"]["sets"][0] = json!(["Clock", "Audio", "Weather", "timer", "Media", "RecentMemos"]);
    p["Grid"]["split"] = json!(2);
    edit_pages(&mut p, "board:add");
    edit_pages(&mut p, "board:add");
    assert!(append_to_page(&mut p, "Clock", 3));
    assert_eq!(breaks(&p).unwrap(), [1, 5, 5]);
    let d = json!({"o":p,"organize":true});
    let (_, pages) = layout(&d);
    assert_eq!(pages.len(), 4);
    assert!(pages[2].tiles.is_empty());
    assert_eq!(pages[3].tiles[0].id, "Clock");
    edit_pages(&mut p, "board:delete:0");
    assert_eq!(breaks(&p).unwrap(), [1, 5, 5]);
    edit_pages(&mut p, "board:delete:2");
    let mut saved = config::defaults();
    load_layout(&mut saved, &p);
    assert_eq!(breaks(&saved).unwrap(), [1, 5]);
    assert!(insert_at(&mut saved, "Clock", "Audio", false));
    assert_eq!(breaks(&saved).unwrap(), [2, 6]);
}
#[test]
fn board_retarget_is_continuous() {
    let now = std::time::Instant::now();
    let mut state = BoardMotion::default();
    let a = [0., 0., 200., 80.];
    let b = [400., 120., 220., 80.];
    assert_eq!(state.position("Clock", a, now, 1.), a);
    assert_eq!(state.position("Clock", b, now, 1.), a);
    let mid = now + std::time::Duration::from_millis(80);
    let pos = state.position("Clock", b, mid, 1.);
    assert!(pos[0] > 0. && pos[0] < 400.);
    let next = state.position("Clock", a, mid, 1.);
    assert!((next[0] - pos[0]).abs() < 0.001);
    assert_eq!(
        state.position("Clock", a, mid + std::time::Duration::from_millis(200), 1.),
        a
    );
    assert_eq!(state.position("Clock", b, mid, 0.), b);
}
#[test]
fn board_insertion_and_fit() {
    let mut p = config::defaults();
    unify(&mut p);
    p["Grid"]["sets"][0] = json!(["Clock", "Media", "Weather", "timer", "RecentMemos"]);
    assert!(insert_at(&mut p, "Clock", "timer", true));
    assert_eq!(
        p["Grid"]["sets"][0],
        json!(["Media", "Weather", "timer", "Clock", "RecentMemos"])
    );
    assert!(insert_at(&mut p, "Clock", "Media", false));
    assert!(!insert_at(&mut p, "Media", "Media", true));
    assert!(!insert_at(&mut p, "timer", "bad", false));
    let d = json!({"o":p,"organize":true,"pageHeight":100});
    let (_, pages) = layout(&d);
    assert_eq!(
        pages
            .iter()
            .flat_map(|p| p.tiles.iter().map(|t| t.id))
            .collect::<Vec<_>>(),
        vec!["Clock", "Media", "Weather", "timer", "RecentMemos"]
    );
    for n in 1..=CATALOG.len() {
        let (cols, z) = board_size(n, 1280., 660., 512., 638.);
        assert!(cols as f32 * z * 512. <= 1280.01 && n.div_ceil(cols) as f32 * z * 638. <= 660.01);
    }
}
#[test]
fn clear_countdown_by_saving_blank() {
    let mut old = config::defaults();
    set_countdown(
        &mut old,
        chrono::NaiveDate::from_ymd_opt(2027, 4, 15).unwrap(),
        Some("生日"),
    );
    for key in ["days:0", "days:1"] {
        let mut draft = old.clone();
        set_part(&mut draft, key, "  ");
        clear_blank_countdown(&mut draft, &old);
        assert_eq!(arg(&draft, "days"), "");
        assert!(has(&draft, "days"));
    }
}
#[test]
fn custom_module_fields() {
    let old = config::defaults();
    let mut p = old.clone();
    unify(&mut p);
    for id in ["focus", "work", "sit", "days"] {
        assert!(choices(id).is_empty());
        change(&mut p, &format!("add:{id}"), &mut String::new());
    }
    assert_eq!(part(&p, "focus:1"), "5");
    set_part(&mut p, "focus:0", "37");
    assert_eq!(arg(&p, "focus"), "37/5");
    set_part(&mut p, "work:0", "2205");
    set_part(&mut p, "work:1", "6：30");
    assert_eq!(arg(&p, "work"), "22:05-06:30");
    set_part(&mut p, "sit:0", "62");
    set_part(&mut p, "days:0", "夏天 去海边");
    set_part(&mut p, "days:1", "20280412");
    assert_eq!(arg(&p, "days"), "夏天 去海边 2028-04-12");
    assert!(validate_fields(&p, &old).is_ok());
    for (key, bad) in [
        ("work:1", "22:05"),
        ("work:0", "25:30"),
        ("focus:1", "0"),
        ("sit:0", "481"),
        ("days:1", "2027-02-29"),
    ] {
        let mut invalid = p.clone();
        set_part(&mut invalid, key, bad);
        assert!(validate_fields(&invalid, &old).is_err(), "{key}");
    }
}
#[test]
fn single_column_fills_width_at_each_size() {
    let mut p = crate::config::defaults();
    p["Grid"]["sets"][0] = json!(["Clock", "Audio", "Weather", "timer"]);
    for size in 0..=2 {
        for bg in [0, 2] {
            for id in ["Clock", "Audio", "Weather", "timer"] {
                p["Grid"]["style"][0][id] = json!({"size":size,"bgOpacity":bg});
            }
            p["Grid"]["single"][0] = json!(true);
            let d = json!({"o":p});
            let (width, pages) = layout(&d);
            for tile in &pages[0].tiles {
                assert!((tile.w * tile.z - width).abs() < 0.01);
                assert!(tile.x.abs() < 0.01);
            }
            p["Grid"]["single"][0] = json!(false);
            let dual = json!({"o":p});
            let (_, pages) = layout(&dual);
            for tile in &pages[0].tiles {
                assert!(tile.w * tile.z <= 220.01);
            }
        }
    }
}
#[test]
fn merge_sound_preserves_pages() {
    let mut g = defaults();
    g["sets"][0] = json!(["mic", "Clock", "volume"]);
    g["sets"][1] = json!(["mic"]);
    g["style"][1] = json!({"mic":{"size":2}});
    g["breaks"] = json!([1, 2]);
    g["previous"] = json!(["volume", "mic", "Clock"]);
    g["previousBreaks"] = json!([2]);
    migrate(&mut g);
    migrate(&mut g);
    assert!(valid(&g));
    assert_eq!(g["sets"][0], json!(["Clock", "volume"]));
    assert_eq!(g["sets"][1], json!(["volume"]));
    assert_eq!(g["style"][1]["volume"]["size"], 2);
    assert_eq!(g["breaks"], json!([0, 1]));
    assert_eq!(g["previousBreaks"], json!([1]));
}
#[test]
fn retired_components_preserve_remaining_layout() {
    let mut g = defaults();
    g["sets"][0] = json!(["timer", "buds", "Audio", "world", "Media"]);
    g["sets"][1] = json!(["mouse", "keyboard"]);
    g["previous"] = json!(["quote", "net", "steam", "bt"]);
    g["style"][0] = json!({"Audio":{"size":2},"buds":{"color":1}});
    g["args"] = json!({"github":"x","launch":"y","photo":"z","focus":"37/8"});
    migrate(&mut g);
    assert!(valid(&g));
    assert_eq!(g["sets"][0], json!(["timer", "Audio", "Media"]));
    assert_eq!(g["sets"][1], json!(["Clock"]));
    assert_eq!(g["previous"], json!(["net"]));
    assert_eq!(g["style"][0], json!({"Audio":{"size":2}}));
    assert_eq!(g["args"], json!({"focus":"37/8"}));
}
#[test]
fn bad_layout_rejected() {
    let mut g = defaults();
    g["sets"][1] = json!(["Clock", "Clock"]);
    assert!(!valid(&g));
    g["sets"][1] = json!([]);
    assert!(!valid(&g));
    g["sets"][1] = json!(["missing"]);
    assert!(!valid(&g));
}

#[test]
fn small_screen_with_alerts() {
    let mut d = json!({"o":{"Grid":{"slot":1,"sets":[["net","perf","work","year","disk","Weather"]]},"Warnings":true,"RainChart":true},"weather":{"alerts":[{},{}],"rates":[0,1]}});
    let reserve = crate::ui::weather_reserve(&d);
    assert_eq!(reserve, 148.);
    let available = (720. / 1.5 - 26.) / 1.25 - reserve;
    paginate(&mut d, available, 0);
    assert_eq!(d["pages"], 2);
    assert!(draw(None, &d, 0, false).1 <= available);
    d["weather"] = json!({});
    assert_eq!(crate::ui::weather_reserve(&d), 0.);
}
#[test]
fn compact_tiles_fill_space_beside_memos_in_both_columns() {
    for left in [true, false] {
        let mut p = config::defaults();
        p["Grid"]["slot"] = json!(1);
        p["Grid"]["style"][0]["RecentMemos"]["span"] = json!(0);
        let mut order = ["RecentMemos", "net", "temp", "spectrum", "work"];
        if !left {
            order.swap(0, 1);
        }
        p["Grid"]["sets"][0] = json!(order);
        let d = json!({"o":p,"memos":[{},{},{},{},{}]});
        let (_, pages) = layout(&d);
        let tiles = &pages[0].tiles;
        assert_eq!(tiles.iter().map(|t| t.id).collect::<Vec<_>>(), order);
        let net = &tiles[usize::from(left)];
        let temp = &tiles[2];
        assert_eq!(net.x, temp.x);
        assert!(temp.y >= net.y + net.h + 16.);
        assert!(temp.y + temp.h <= 160.);
        assert_eq!(tiles[3].y, 176.);
    }
}
#[test]
fn single_column_reserves_content_below_widget_titles() {
    let mut p = config::defaults();
    p["Grid"]["single"][0] = json!(true);
    p["Grid"]["sets"][0] = json!([
        "hotspot",
        "uptime",
        "clipboard",
        "temp",
        "language",
        "stash",
        "launcher",
        "screenTime",
        "picker",
        "usb"
    ]);
    let d = json!({"o":p,"samples":{"language":{"rows":[{"name":"微软拼音"}]}}});
    let (_, pages) = layout(&d);
    assert_eq!(pages[0].tiles.len(), 10);
    for tile in &pages[0].tiles {
        assert!(tile.h >= 54., "{}", tile.id);
    }
    assert_eq!(name("language"), "输入法");
}
#[test]
fn pagination_fills_first_page_in_order() {
    let mut p = config::defaults();
    p["Grid"]["slot"] = json!(1);
    p["Grid"]["single"][0] = json!(true);
    p["Grid"]["sets"][0] = json!(["net", "perf", "work", "year", "disk", "ping", "uptime"]);
    let mut d = json!({"o":p,"pageHeight":500});
    assert_eq!(layout(&d).1[1].tiles[0].id, "uptime");
    d["pageHeight"] = json!(520);
    assert_eq!(layout(&d).1.len(), 1);
    d["o"]["Grid"]["sets"][0]
        .as_array_mut()
        .unwrap()
        .push(json!("temp"));
    let (_, pages) = layout(&d);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].tiles[0].id, "temp");
    assert!(pages[0].height <= 520.);
    let next = &pages[1].tiles[0];
    assert!(pages[0].height + 16. + next.h * next.z > 520.);
}
#[test]
fn player_stays_on_first_page_when_there_is_room() {
    let mut p = config::defaults();
    p["Grid"]["slot"] = json!(1);
    p["Grid"]["style"][0]["RecentMemos"]["span"] = json!(0);
    p["Grid"]["sets"][0] = json!([
        "Clock",
        "timer",
        "Weather",
        "focus",
        "Audio",
        "volume",
        "hotspot",
        "RecentMemos",
        "Media",
        "holiday",
        "net",
        "sit",
        "perf",
        "temp",
        "uptime",
        "year",
        "days",
        "work",
        "disk",
        "ping",
        "spectrum",
        "codex"
    ]);
    p["Lyrics"] = json!(true);
    p["TwoLines"] = json!(true);
    let mut d = json!({"o":p,"organize":true,"memos":[{},{}],"media":{"title":"live"}});
    let full = layout(&d).1[0].height;
    paginate(&mut d, 950., 0);
    let (_, pages) = layout(&d);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].tiles[8].id, "Media");
    assert!(pages[0].height > 560.);
    assert!(pages.iter().all(|p| p.height + FOOTER <= 950.));
    paginate(&mut d, full, 1);
    assert_eq!(d["pages"], 1);
    assert_eq!(draw(None, &d, 0, false).1, full);
}
#[test]
fn page_rows_and_clamping() {
    let mut p = config::defaults();
    p["Grid"]["slot"] = json!(1);
    p["Grid"]["sets"][0] = json!(["net", "perf", "spectrum", "uptime", "disk", "ping"]);
    p["Grid"]["style"][0]["spectrum"]["size"] = json!(2);
    let mut d = json!({"o":p});
    assert_eq!(paginate(&mut d, FOOTER + 156., 8), 2);
    let (_, pages) = layout(&d);
    let rows: Vec<Vec<_>> = pages
        .iter()
        .map(|p| p.tiles.iter().map(|t| t.id).collect())
        .collect();
    assert_eq!(
        rows,
        vec![
            vec!["net", "perf"],
            vec!["spectrum"],
            vec!["uptime", "disk", "ping"]
        ]
    );
    assert_eq!(pages[2].tiles[1].x, 238.);
    assert_eq!(pages[2].tiles[2].y, 88.);
    assert_eq!(draw(None, &d, 0, false).1, 156. + FOOTER);
    d["o"]["Grid"]["sets"][0] = json!(["net"]);
    assert_eq!(paginate(&mut d, 500., 2), 0);
    assert_eq!(draw(None, &d, 0, false).1, 72.);
}
#[test]
fn wheel_accumulates_and_limits_steps() {
    let mut delta = 0.;
    assert_eq!(
        wheel(&mut delta, crate::calendar::detents(-3., 3)),
        "page:next"
    );
    assert_eq!(wheel(&mut delta, 0.5), "");
    assert_eq!(wheel(&mut delta, -0.5), "");
    assert_eq!(wheel(&mut delta, -0.5), "page:next");
    assert_eq!(wheel(&mut delta, 4.), "page:prev");
}
#[test]
fn width_and_wrapping() {
    let mut p = config::defaults();
    p["Grid"]["slot"] = json!(1);
    p["Grid"]["sets"][0] = json!(["net", "perf"]);
    let mut d = json!({"o":p});
    assert_eq!(draw(None, &d, 0, false), (458., 72.));
    d["o"]["Grid"]["style"][0]["net"]["span"] = json!(1);
    assert_eq!(draw(None, &d, 0, false), (458., 160.));
    d["o"]["Grid"]["single"][0] = json!(true);
    assert_eq!(draw(None, &d, 0, false), (344., 160.));
}
