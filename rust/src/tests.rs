//! Tests do not launch Steam, contact servers, or apply a game profile.
use crate::{config::*, game::*, model::*, servers::*};
use serde_json::json;
use std::path::PathBuf;

#[test]
fn schema_and_roundtrip() {
    let p = Prefs::default();
    assert_eq!(p.profiles[2].get(CAP), Some(333.));
    assert_eq!(p.profiles[1].get(CAP), Some(144.));
    assert_eq!(p.profiles[3].values.len(), 0);
    assert_eq!(DISPLAY.len(), 29);
    assert_eq!(DISPLAY[16].key, GRAPH);
    assert_eq!(DISPLAY[17].key, TEXT);
    assert_eq!(DISPLAY.iter().filter(|x| x.native()).count(), 27);
    assert_eq!(catalogue().count(), 1777);
    assert_eq!(ACTIONS.len(), 24);
    assert_eq!(OPTIONS.len(), 16);
    let copy: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(p, copy);
    copy.validate().unwrap();
    assert!(serde_json::from_str::<Prefs>(r#"{"Other":2}"#).is_err());
    for f in DISPLAY {
        assert!(f.valid(f.lo) && f.valid(f.hi));
        assert!(!f.valid(f.lo - 1.) && !f.valid(f.hi + 1.) && !f.valid(f64::NAN));
        if f.kind == Kind::Enum {
            assert_eq!(f.options.len(), f.hi as usize + 1)
        }
        assert!((f.unpack(f.pack(f.lo)) - f.lo).abs() < 0.0001);
    }
}
#[test]
fn profile_compatibility() {
    let mut p:Prefs=serde_json::from_str(r#"{"Active":2,"Enabled":true,"Confirmed":true,"Profiles":[{},{},{"Values":{"cg_drawFPS":1,"drawLagometer":1,"com_maxfps":333}},{}],"Overlay":{"Opacity":71}}"#).unwrap();
    p.validate().unwrap();
    assert_eq!(p.overlay.bg(), 71);
    p.overlay.background(0);
    assert_eq!(p.overlay.last_background_opacity, Some(71));
    p.duplicate("Alpha").unwrap();
    assert_eq!(p.current().get(CAP), Some(333.));
    assert!(p.duplicate("ALPHA").is_err());
    assert!(p.duplicate("bad/name").is_err());
    p.overlay.inset = 201;
    assert!(p.validate().is_err());
}
#[test]
fn narrow_commands() {
    let mut p = Profile::preset(0);
    p.command("set cg_scoreboardPingGraph 0").unwrap();
    assert_eq!(p.ping(), 2);
    p.command("set cg_scoreboardPingText 0").unwrap();
    assert_eq!(p.ping(), 1);
    p.command("reset cg_scoreboardPingGraph").unwrap();
    assert_eq!(p.ping(), 0);
    for cmd in [
        "exec abc",
        "set com_maxfps 501",
        "set cg_fov NaN",
        "set cg_fov 92;disconnect",
        "set foo 1",
        "set cg_fovMin 99",
        "get",
    ] {
        let before = p.clone();
        assert!(p.command(cmd).is_err());
        assert_eq!(before, p);
    }
}
fn play(i: u32) -> Sample {
    Sample {
        foreground: true,
        playing: Some(true),
        end: Some(false),
        clock: Some((i, 50 * i)),
        hud: Hud::Ready,
    }
}
#[test]
fn foreground_and_transition() {
    let mut g = Guard::default();
    for i in 1..=3 {
        assert_eq!(g.observe(play(i), 550 * i as u64), Some(Phase::Loading));
    }
    assert_eq!(g.observe(play(4), 2200), None);
    assert!(g.permit(play(4), 2202));
    let back = Sample {
        foreground: false,
        ..play(5)
    };
    assert!(!g.permit(back, 2203));
    assert_eq!(g.observe(back, 2750), Some(Phase::Background));
    assert_eq!(g.observe(play(6), 3300), Some(Phase::Loading));
    for j in 0..8 {
        assert_eq!(g.observe(play(6), 4000 + 500 * j), Some(Phase::Loading))
    }
    let load = Sample {
        playing: Some(false),
        clock: None,
        ..play(7)
    };
    for j in 0..20 {
        assert_eq!(g.observe(load, 9000 + 500 * j), Some(Phase::Loading))
    }
    for i in 1..=4 {
        g.observe(play(i), 20000 + i as u64 * 550);
    }
    assert!(g.permit(play(4), 22210));
    assert!(!g.permit(play(1), 22214));
    assert!(!g.permit(
        Sample {
            end: Some(true),
            ..play(5)
        },
        22220
    ));
}
#[test]
fn hud_warning_requires_evidence() {
    let mut g = Guard::default();
    for k in 1..8 {
        assert_ne!(
            g.observe(
                Sample {
                    playing: None,
                    hud: Hud::Empty,
                    ..play(k)
                },
                500 * k as u64
            ),
            Some(Phase::Hud)
        );
    }
    g.observe(play(8), 4000);
    let empty = Sample {
        hud: Hud::Empty,
        ..play(9)
    };
    assert_eq!(g.observe(empty, 4550), Some(Phase::Loading));
    assert_eq!(g.observe(empty, 5100), Some(Phase::Hud));
    assert_eq!(g.observe(play(11), 5650), Some(Phase::Hud));
    let mut new = Guard::default();
    for k in 0..3 {
        new.observe(empty, 500 * k);
    }
    assert!(new.alarm);
}
#[test]
fn focus_gate() {
    for tab in [false, true] {
        for focused in [false, true] {
            for minimized in [false, true] {
                assert_eq!(
                    visible(tab, focused, minimized),
                    tab && focused && !minimized
                );
            }
        }
    }
}
const URL: &str = "steam://joinlobby/10190/109775212345678901/76561190000000001";
pub fn sample_fleet() -> Fleet {
    let servers= ["mix","mix2","mix3","mix4","ffa"].iter().enumerate().map(|(i,id)|{
    let n=[14,9,15,16,11][i];let cap=if i==4{17}else{16};
    json!({"id":id,"state":"match","players":n,"max_players":cap,"lobby_open":if i==1{0}else{cap-n},"observed":19000,"join":URL,
       "map_name":(["Highrise","Terminal","Estate","Scrapyard","Favela"][i]),"mode_name":if i==4{"Free-for-All"}else{"Team Deathmatch"},
       "mix_search":if i==2{"standby"}else{"open"},"live":{"started":18900,"over":false,"players":vec![0;n]}})
 }).collect::<Vec<_>>();
    Fleet::parse(
        &serde_json::to_vec(&json!({"generated":19000,"servers":servers})).unwrap(),
        19000,
    )
    .unwrap()
}
#[test]
fn feed_guards() {
    let f = sample_fleet();
    assert_eq!(f.best(), Some(0));
    assert_eq!(f.target(3), None);
    assert_eq!(f.target(4), Some(URL));
    assert!(valid_link(URL));
    for invalid in [
        URL.to_owned() + "?bad",
        URL.replace("10190", "4129"),
        URL.to_owned() + "\n",
        "file:///game".into(),
        URL.replace("10977", "999999999999999"),
    ] {
        assert!(!valid_link(&invalid));
    }
    for (free, observed, over, age) in [
        (0, 100, false, 0),
        (10, 80, false, 0),
        (11, 100, true, 0),
        (11, 100, false, 90),
    ] {
        let r = json!({"generated":100,"servers":[{"id":"mix","state":"match","players":5,"max_players":16,"lobby_open":free,"observed":observed,"join":URL,"live":{"started":10,"over":over,"players":[1,2,3,4,5]}}]});
        assert!(
            Fleet::parse(&serde_json::to_vec(&r).unwrap(), 100 + age)
                .map_or(true, |f| f.best().is_none())
        )
    }
}
#[test]
fn config_safe_roundtrip() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("run-test/unit-{}", std::process::id()));
    std::fs::create_dir_all(&root)?;
    let file = root.join("config_mp.cfg");
    let orig=b"\xef\xbb\xbfseta r_displayMode \"fullscreen\"\r\nseta sensitivity \"1.5\" // \xff\r\nseta r_vsync \"0\"\r\nseta R_VSYNC \"1\"\r\nbind W \"+forward\"\r\nbind S \"+back\"\r\nbind J \"other custom command\"\r\n";
    std::fs::write(&file, orig)?;
    let mut cfg = Config::open(&file)?;
    assert!(!cfg.edited.contains_key("r_vsync"));
    assert!(cfg.remap("W", "J").is_err());
    cfg.remap("W", "S")?;
    assert_eq!(cfg.keys["S"], "W");
    cfg.edited.insert(DISPLAY_MODE.into(), MODES[1].into());
    assert!(cfg.commit(false, || false).is_err());
    assert_eq!(std::fs::read(&file)?, orig);
    cfg.commit(false, || true)?;
    let saved = Config::open(&file)?;
    assert_eq!(saved.initial[DISPLAY_MODE], MODES[1]);
    assert!(saved.can_undo());
    saved.commit(true, || true)?;
    assert_eq!(std::fs::read(&file)?, orig);
    std::fs::write(&file, b"external change")?;
    assert!(cfg.commit(false, || true).is_err());
    Ok(())
}
/// The game's own rule: a number outside a setting's limits is refused and the old one stays.
fn game_takes(limits: (u32, u32), value: f32) -> bool {
    f32::from_bits(limits.0) <= value && value <= f32::from_bits(limits.1)
}
#[test]
fn held_settings_refuse_the_games_reset() {
    for (key, sent, stock) in HELD {
        let d = DISPLAY.iter().find(|d| d.key == key).unwrap();
        assert!(d.kind == Kind::Float && d.native());
        assert!(stock.0 <= sent && sent <= stock.1 && d.valid(sent as f64));
        let bits = (stock.0.to_bits(), stock.1.to_bits());
        let target = |value: f64, want: Option<f64>, limits| {
            hold_target(
                d,
                sent,
                stock,
                d.pack(value),
                want.map(|w| d.pack(w)),
                limits,
            )
        };
        // Stock limits let the script's value in. That is the snap after every spawn.
        assert!(game_takes(bits, sent));
        for goal in [d.lo, (d.lo + d.hi) / 2., d.hi] {
            let g = d.pack(goal);
            if g == sent.to_bits() {
                assert_eq!(target(goal, Some(goal), bits), Some(bits));
                continue;
            }
            // Not before the value itself is in place.
            assert_eq!(target(sent as f64, Some(goal), bits), None);
            let held = target(goal, Some(goal), bits).unwrap();
            assert_eq!(held, (g, g));
            assert!(!game_takes(held, sent) && game_takes(held, goal as f32));
            // Already narrowed: nothing changes. A new choice moves the limits along.
            assert_eq!(target(goal, Some(goal), held), Some(held));
            let other = if goal == d.hi { d.lo + 0.25 } else { d.hi };
            let o = d.pack(other);
            assert_eq!(target(other, Some(other), held), Some((o, o)));
            // Switched off, removed from the profile or left by an earlier run: stock again.
            assert_eq!(target(goal, None, held), Some(bits));
            assert_eq!(target(sent as f64, None, held), Some(bits));
            assert_eq!(target(goal, Some(sent as f64), held), Some(bits));
        }
        assert_eq!(target(sent as f64, None, bits), Some(bits));
        // Limits this build does not register, or numbers the app never writes: hands off.
        let wide = (d.hi * 2.0) as f32;
        for odd in [
            (bits.0, wide.to_bits()),
            (0, 0),
            (wide.to_bits(), wide.to_bits()),
            (f32::NAN.to_bits(), f32::NAN.to_bits()),
            (bits.1, bits.0),
        ] {
            assert_eq!(target(d.hi, Some(d.hi), odd), None);
            assert_eq!(target(d.hi, None, odd), None);
        }
    }
    // The stored numbers of the verified build, as read from a running copy.
    assert_eq!(
        HELD[0].2.0.to_bits().to_le_bytes(),
        [0x00, 0x00, 0x82, 0x42]
    );
    assert_eq!(
        HELD[0].2.1.to_bits().to_le_bytes(),
        [0x00, 0x00, 0xa0, 0x42]
    );
    assert_eq!(
        HELD[1].2.0.to_bits().to_le_bytes(),
        [0xcd, 0xcc, 0x4c, 0x3e]
    );
    assert_eq!(
        HELD[1].2.1.to_bits().to_le_bytes(),
        [0x00, 0x00, 0x00, 0x40]
    );
}

#[test]
fn a_half_done_file_replace_leaves_a_whole_file() {
    use std::fs;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("run-test/mend-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (path, tmp, bak) = (
        dir.join("a.json"),
        dir.join("a.json.1.tmp"),
        dir.join("a.json.bak"),
    );
    // Windows moved the old file to the backup and then could not move the new one in.
    fs::write(&tmp, b"new").unwrap();
    fs::write(&bak, b"old").unwrap();
    assert!(mend(&path, &tmp, Some(&bak)));
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert_eq!(fs::read(&bak).unwrap(), b"old");
    assert!(!tmp.exists());
    // A name that still has its file is left alone.
    fs::write(&tmp, b"newer").unwrap();
    assert!(!mend(&path, &tmp, Some(&bak)));
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert!(tmp.exists());
    // With the new file lost as well, the old one comes back.
    fs::remove_file(&path).unwrap();
    fs::remove_file(&tmp).unwrap();
    assert!(!mend(&path, &tmp, Some(&bak)));
    assert_eq!(fs::read(&path).unwrap(), b"old");
    // And the ordinary paths of a save still hold: new file, replace with a backup.
    let saved = dir.join("b.json");
    atomic(&saved, b"one", None).unwrap();
    atomic(&saved, b"two", Some(&dir.join("b.json.bak"))).unwrap();
    assert_eq!(fs::read(&saved).unwrap(), b"two");
    assert_eq!(fs::read(dir.join("b.json.bak")).unwrap(), b"one");
    assert!(
        fs::read_dir(&dir).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp"))
    );
    fs::remove_dir_all(&dir).unwrap();
}
