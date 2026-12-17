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
