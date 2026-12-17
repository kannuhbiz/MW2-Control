//! Render the panel's own test geometry off-screen. Never opens a window or reads a desktop.
use super::*;
use egui::epaint::{ImageData, Primitive};
use image::{Rgba, RgbaImage};

fn render(ctx: &egui::Context, p: &mut Panel, w: u32, h: u32, scale: f32, path: Option<PathBuf>) {
    fonts(ctx);
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            Pos2::ZERO,
            vec2(w as f32, h as f32) / scale,
        )),
        focused: true,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    let mut atlas = egui::ColorImage::default();
    let mut shapes = vec![];
    for _ in 0..3 {
        let output = ctx.run(input.clone(), |ctx| p.paint(ctx));
        for (_, delta) in output.textures_delta.set {
            let ImageData::Color(img) = delta.image;
            if let Some([x, y]) = delta.pos {
                for row in 0..img.height() {
                    for col in 0..img.width() {
                        atlas[(x + col, y + row)] = img[(col, row)];
                    }
                }
            } else {
                atlas = (*img).clone()
            }
        }
        shapes = output.shapes;
    }
    assert!(!shapes.is_empty());
    if p.tab != 7 {
        println!(
            "layout {}x{} page {} vertical delta {}",
            w, h, p.tab, p.body_overflow
        );
    }
    assert!((ctx.pixels_per_point() - scale).abs() < 0.001);
    let cmds = ctx.tessellate(shapes, scale);
    assert!(!cmds.is_empty());
    let Some(path) = path else { return };
    let mut out = RgbaImage::new(w, h);
    for cmd in cmds {
        let Primitive::Mesh(mut mesh) = cmd.primitive else {
            continue;
        };
        for vertex in &mut mesh.vertices {
            vertex.pos *= scale;
        }
        let clip = Rect::from_min_max(cmd.clip_rect.min * scale, cmd.clip_rect.max * scale);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
            let r = Rect::from_min_max(a.pos.min(b.pos).min(c.pos), a.pos.max(b.pos).max(c.pos))
                .intersect(clip);
            let u = b.pos - a.pos;
            let v = c.pos - a.pos;
            let det = u.x * v.y - u.y * v.x;
            if det.abs() < 0.00001 {
                continue;
            }
            for j in r.top().floor() as u32..(r.bottom().ceil() as u32).min(h) {
                for i in r.left().floor() as u32..(r.right().ceil() as u32).min(w) {
                    let d = Pos2::new(i as f32 + 0.5, j as f32 + 0.5) - a.pos;
                    let y = (u.x * d.y - u.y * d.x) / det;
                    let x = (d.x * v.y - d.y * v.x) / det;
                    let z = 1. - x - y;
                    if x < 0. || y < 0. || z < 0. {
                        continue;
                    }
                    let uv = a.uv.to_vec2() * z + b.uv.to_vec2() * x + c.uv.to_vec2() * y;
                    let texel = atlas[(
                        ((uv.x * atlas.width() as f32) as usize).min(atlas.width() - 1),
                        ((uv.y * atlas.height() as f32) as usize).min(atlas.height() - 1),
                    )];
                    let blend = |k: usize| {
                        (a.color[k] as f32 * z + b.color[k] as f32 * x + c.color[k] as f32 * y)
                            * texel[k] as f32
                            / 255.
                    };
                    let old = out.get_pixel(i, j);
                    let alpha = blend(3) / 255.;
                    let pixel =
                        Rgba([0, 1, 2, 3].map(|k| (blend(k) + old[k] as f32 * (1. - alpha)) as u8));
                    out.put_pixel(i, j, pixel);
                }
            }
        }
    }
    out.save(path).unwrap();
}
#[test]
fn both_languages_and_sizes() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("run-test");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("example-game.cfg");
    let mut config = String::from(
        "seta r_displayMode \"windowed (no border)\"\nbind W \"+forward\"\nbind S \"+back\"\n",
    );
    for f in OPTIONS {
        let val = match f.key {
            "sensitivity" => 5.,
            "snd_volume" => 0.8,
            "cg_chatHeight" => 8.,
            "cg_chatTime" => 12000.,
            "r_gamma" => 1.1,
            _ => f.lo,
        };
        config += &format!("seta {} \"{val}\"\n", f.key);
    }
    std::fs::write(&file, config).unwrap();
    for fr in [false, true] {
        let mut prefs = Prefs {
            french: fr,
            theme: fr as u8,
            active: 2,
            ..Default::default()
        };
        prefs.edited().set(FPS, 1.);
        prefs.edited().set(NET, 1.);
        let mut panel = Panel::make(prefs, true);
        panel.startup = true;
        panel.display_info = "3840 × 2160    /    240 Hz".into();
        for tab in 0..10 {
            panel.go(tab);
            if tab == 1 {
                panel.feed.data = Some(crate::tests::sample_fleet());
            }
            if tab == 5 {
                let config = Config::open(&file).unwrap();
                assert_eq!(config.edited.len(), 17);
                panel.config = Some(config);
            }
            if tab == 7 {
                assert_eq!(panel.console.rows.len(), 1777)
            }
            if tab == 8 {
                panel.activity = (0..75)
                    .map(|i| {
                        format!(
                            "2026-12-16  03:{:02}:00   {}",
                            i % 60,
                            if i % 2 == 0 {
                                "Waiting for MW2"
                            } else {
                                "Profile verified"
                            }
                        )
                    })
                    .collect();
            }
            for (size, scale) in [
                (DEFAULT_SIZE, 1.),
                (MIN_SIZE, 1.),
                ([1543., 1109.], 1.5),
                ([1305., 915.], 1.5),
            ] {
                let ctx = egui::Context::default();
                panel.theme = None;
                let suffix = if fr { "fr" } else { "en" };
                let file = if scale != 1. {
                    format!("page-{tab}-{suffix}-{}px.png", size[0])
                } else if fr == (size == MIN_SIZE) {
                    format!("page-{tab}-{suffix}.png")
                } else {
                    format!("page-{tab}-{suffix}-{}.png", size[0])
                };
                render(
                    &ctx,
                    &mut panel,
                    size[0] as u32,
                    size[1] as u32,
                    scale,
                    Some(dir.join(file)),
                );
                if !matches!(tab, 7 | 8) {
                    assert!(
                        panel.body_overflow <= 0.5,
                        "Page {tab} too tall at {size:?}: {}px",
                        panel.body_overflow
                    );
                }
                assert!(!panel.feed.busy());
            }
        }
    }
}

// Drive only an in-memory egui frame. No OS input or desktop interaction.
fn frame(ctx: &egui::Context, p: &mut Panel, events: Vec<egui::Event>) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(MIN_SIZE[0], MIN_SIZE[1]),
            )),
            focused: true,
            events,
            ..Default::default()
        },
        |ctx| p.paint(ctx),
    )
}
fn click_text(ctx: &egui::Context, p: &mut Panel, label: &str) {
    frame(ctx, p, vec![]);
    let screen = frame(ctx, p, vec![]);
    let mut labels = Vec::new();
    for item in &screen.shapes {
        if let egui::Shape::Text(text) = &item.shape {
            let point = text.pos + text.galley.size() * 0.5;
            if !item.clip_rect.contains(point) {
                continue;
            }
            labels.push((text.galley.text(), point));
        }
    }
    // Menus paint on top of the underlying fields, which can carry the same text.
    if egui::Popup::is_any_open(ctx) {
        labels.reverse();
    }
    let pos = labels
        .iter()
        .find(|(s, _)| s.trim() == label)
        .unwrap_or_else(|| panic!("'{label}' not found among {labels:?}"))
        .1;
    frame(ctx, p, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            ctx,
            p,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
}
#[test]
fn compact_widgets_edit_the_correct_profile_and_slot() {
    let ctx = egui::Context::default();
    fonts(&ctx);
    let mut panel = Panel::make(Prefs::default(), true);
    click_text(&ctx, &mut panel, "333 FPS");
    assert_eq!(panel.p.active, 2);
    click_text(&ctx, &mut panel, "Numbers");
    assert_eq!(panel.p.current().ping(), 2);
    click_text(&ctx, &mut panel, "Visuals");
    assert_eq!(panel.tab, 2);
    click_text(&ctx, &mut panel, "Off");
    click_text(&ctx, &mut panel, "On");
    assert_eq!(panel.p.current().get("r_glow"), Some(1.));
    assert_eq!(panel.p.current().get("r_distortion"), Some(0.));
    assert_eq!(panel.p.profiles[0].get("r_glow"), Some(0.));
    click_text(&ctx, &mut panel, "On");
    click_text(&ctx, &mut panel, "Game");
    assert_eq!(panel.p.current().get("r_glow"), None);
    click_text(&ctx, &mut panel, "Off   ›");
    assert_eq!(panel.tab, 4);
    click_text(&ctx, &mut panel, "○  FPS counter");
    assert!(panel.p.current().on(FPS));
    click_text(&ctx, &mut panel, "Clear");
    assert_eq!(panel.p.overlay.bg(), 0);
    click_text(&ctx, &mut panel, "Restore");
    assert_eq!(panel.p.overlay.bg(), 85);
    click_text(&ctx, &mut panel, "HUD & ping");
    assert_eq!(panel.tab, 3);
    click_text(&ctx, &mut panel, "Bars");
    assert_eq!(panel.p.current().ping(), 1);
    click_text(&ctx, &mut panel, "My profiles");
    assert_eq!(panel.tab, 6);
}

#[test]
fn update_states_fit_and_lead_to_settings() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("run-test");
    std::fs::create_dir_all(&dir).unwrap();
    use crate::update::sample;
    for fr in [false, true] {
        let states = [
            ("checking", Status::Checking),
            ("latest", Status::Latest),
            ("offer", Status::Available(sample("12.10.25", true))),
            ("page", Status::Available(sample("12.10.25", false))),
            (
                "download",
                Status::Downloading(sample("12.10.25", true), 45),
            ),
            ("installing", Status::Installing),
            ("waiting", Status::Waiting),
            ("failed", Status::Failed(crate::update::BROKEN)),
        ];
        for (name, status) in states {
            let mut panel = Panel::make(
                Prefs {
                    french: fr,
                    theme: fr as u8,
                    ..Default::default()
                },
                true,
            );
            panel.go(9);
            panel.updates.status = status;
            let ctx = egui::Context::default();
            let lang = if fr { "fr" } else { "en" };
            let [w, h] = MIN_SIZE;
            let file = dir.join(format!("update-{name}-{lang}.png"));
            render(&ctx, &mut panel, w as u32, h as u32, 1., Some(file));
            assert!(panel.body_overflow <= 0.5);
        }
    }
    let ctx = egui::Context::default();
    fonts(&ctx);
    let mut panel = Panel::make(Prefs::default(), true);
    panel.updates.status = Status::Available(sample("9.1.0", true));
    click_text(&ctx, &mut panel, "Update 9.1.0  ›");
    assert_eq!(panel.tab, 9);
    // Unsaved edits come first. Nothing is downloaded in a test either way.
    panel.p.edited().set(CAP, 333.);
    click_text(&ctx, &mut panel, "Install");
    assert!(panel.message.starts_with("Save or revert"));
    assert!(matches!(panel.updates.status, Status::Available(_)));
    let mut panel = Panel::make(Prefs::default(), true);
    panel.go(9);
    // Live changes and notifications come first on this page.
    assert!(panel.p.checks_updates());
    panel.p.enabled = false;
    panel.p.notify = false;
    click_text(&ctx, &mut panel, "On");
    assert!(!panel.p.checks_updates() && panel.p != panel.saved);
    let text = serde_json::to_string(&panel.p).unwrap();
    assert!(text.contains("\"UpdateCheck\":false"));
    panel.p.update_check = None;
    assert!(
        !serde_json::to_string(&panel.p)
            .unwrap()
            .contains("UpdateCheck")
    );
}

#[test]
fn an_untouched_slider_changes_nothing() {
    let ctx = egui::Context::default();
    fonts(&ctx);
    for n in 50..=200 {
        let mut p = Prefs::default();
        p.edited().set("cg_fovScale", n as f64 / 100.);
        p.edited().set("cg_fov", 80.5);
        if p.validate().is_err() {
            continue;
        }
        let file: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(file, p);
        let mut panel = Panel::make(p, true);
        for _ in 0..3 {
            frame(&ctx, &mut panel, vec![]);
        }
        assert!(panel.p == panel.saved, "Scale {n} changed by itself");
    }
}
#[test]
fn saved_message_ends_with_the_next_edit() {
    let ctx = egui::Context::default();
    fonts(&ctx);
    let mut panel = Panel::make(Prefs::default(), true);
    panel.message = "Saved   /   Profile ready".into();
    frame(&ctx, &mut panel, vec![]);
    assert!(!panel.message.is_empty());
    click_text(&ctx, &mut panel, "Numbers");
    assert!(panel.message.is_empty() && panel.p != panel.saved);
}
#[test]
fn close_preserves_unsaved_edits_and_closing_a_clean_panel_stops_the_feed() {
    let ctx = egui::Context::default();
    fonts(&ctx);
    let mut app = Panel::make(Prefs::default(), true);
    app.go(1);
    app.feed.data = Some(crate::tests::sample_fleet());
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    let _ = ctx.run(input.clone(), |ctx| app.paint(ctx));
    assert!(!app.exit_confirm && app.feed.data.is_none() && !app.feed.busy());
    app.go(0);
    app.p.active = 2;
    let out = ctx.run(input, |ctx| app.paint(ctx));
    assert!(app.exit_confirm);
    assert!(
        out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .iter()
            .any(|cmd| matches!(cmd, egui::ViewportCommand::CancelClose))
    );
    click_text(&ctx, &mut app, "Keep editing");
    assert!(!app.exit_confirm);
    assert_eq!(app.p.active, 2);
}
#[test]
fn full_profile_library_fits_compact_size() {
    for fr in [false, true] {
        let ctx = egui::Context::default();
        let mut p = Prefs {
            french: fr,
            ..Default::default()
        };
        for i in 1..=8 {
            p.duplicate(&format!("Very long custom name {i}")).unwrap();
        }
        let mut app = Panel::make(p, true);
        app.go(6);
        render(&ctx, &mut app, 1305, 915, 1.5, None);
        assert!(
            app.body_overflow <= 0.5,
            "Profile overflow {}",
            app.body_overflow
        );
    }
}
#[test]
fn live_toggle_preserves_unsaved_sliders_and_takes_effect_without_save() {
    let ctx = egui::Context::default();
    fonts(&ctx);
    let mut panel = Panel::make(Prefs::default(), true);
    assert!(panel.saved.live_active());
    panel.p.edited().set(CAP, 333.);
    panel.go(9);
    click_text(&ctx, &mut panel, "On");
    assert!(!panel.saved.enabled && !panel.p.enabled);
    assert_eq!(panel.p.current().get(CAP), Some(333.));
    assert_eq!(panel.saved.current().get(CAP), Some(240.));
    click_text(&ctx, &mut panel, "Off");
    assert!(panel.saved.live_active() && panel.p.live_active());
    assert_eq!(panel.p.current().get(CAP), Some(333.));
    assert!(panel.p.legacy_confirmation.is_none());
}
