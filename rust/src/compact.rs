//! Compact panel rows. All measurements are logical pixels and scale with the window DPI.
use super::*;

pub(super) const DEFAULT_SIZE: [f32; 2] = [960., 640.];
pub(super) const MIN_SIZE: [f32; 2] = [870., 610.];
const ORDER: [usize; 10] = [0, 1, 4, 3, 2, 5, 6, 7, 8, 9];

pub(super) fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular = egui::FontFamily::Proportional;
    let semibold = egui::FontFamily::Name("semibold".into());
    fonts
        .families
        .insert(semibold.clone(), fonts.families[&regular].clone());
    let root = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
        .join("Fonts");
    for (family, file) in [(regular, "segoeui.ttf"), (semibold, "seguisb.ttf")] {
        if let Ok(bytes) = std::fs::read(root.join(file)) {
            fonts
                .font_data
                .insert(file.into(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, file.into());
        }
    }
    ctx.set_fonts(fonts);
}
pub(super) fn weight(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}
pub(super) fn accent_fill(c: Palette) -> Color {
    if c.amber == GOLD {
        rgb(0x392f22)
    } else {
        rgb(0xffedc7)
    }
}
pub(super) fn flat(c: Palette) -> Color {
    if c.amber == GOLD {
        rgb(0x232c35)
    } else {
        rgb(0xe7edf3)
    }
}
pub(super) fn row(c: Palette) -> Frame {
    card(c).inner_margin(Margin::symmetric(10, 6))
}
pub(super) fn note(ui: &mut Ui, c: Palette, text: &str) {
    ui.label(Text::new(text).size(12.).color(c.muted));
}
fn value_label(fr: bool, f: &Field, n: f64) -> &'static str {
    match f.kind {
        Kind::Boolean => pick(if n == 0. { "Off|Non" } else { "On|Oui" }, fr),
        Kind::Enum => pick(f.options[n as usize], fr),
        _ => unreachable!(),
    }
}
pub(super) fn switch(
    ui: &mut Ui,
    label: &str,
    active: bool,
    c: Palette,
    width: f32,
) -> egui::Response {
    ui.add_sized(
        [width, 27.],
        egui::Button::new(Text::new(label).font(weight(13.)).color(if active {
            c.amber
        } else {
            c.fg
        }))
        .fill(if active { accent_fill(c) } else { flat(c) })
        .corner_radius(5)
        .stroke(Stroke::NONE)
        .truncate(),
    )
}
fn segmented(ui: &mut Ui, c: Palette, labels: &[&str], current: usize, fr: bool) -> usize {
    let mut selection = current;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for i in (0..labels.len()).rev() {
            let selected = i == current;
            let label = pick(labels[i], fr);
            let button = egui::Button::new(Text::new(label).font(weight(13.)).color(if selected {
                INK
            } else {
                c.fg
            }))
            .corner_radius(5)
            .min_size(vec2(54., 27.))
            .stroke(Stroke::NONE)
            .fill(if selected { GOLD } else { flat(c) });
            if ui.add(button).clicked() {
                selection = i;
            }
        }
    });
    selection
}
// Render the original two-peak Mark.ico design as vector paths at any scale.
fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
    ui.painter().rect_filled(r, 7, rgb(0x161c22));
    for (x, color) in [(32.0f32, GOLD), (97.0f32, rgb(0xf4f7f9))] {
        let pt = |a, b| r.min + vec2(x + a, b) * (r.width() / 256.);
        for points in [
            vec![pt(0., 193.), pt(54., 63.), pt(64., 117.), pt(33., 193.)],
            vec![pt(54., 63.), pt(116., 128.), pt(95., 151.), pt(64., 117.)],
        ] {
            ui.painter()
                .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
        }
    }
}
pub(super) fn right(
    ui: &mut Ui,
    label: &str,
    tip: &str,
    reserve: f32,
    controls: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.set_min_height(27.);
        let w = (ui.available_width() - reserve - ui.spacing().item_spacing.x).max(40.);
        ui.allocate_ui_with_layout(vec2(w, 27.), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(w);
            ui.add(egui::Label::new(Text::new(label).font(weight(13.5))).truncate())
                .on_hover_text(tip);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), controls);
    });
}

pub(super) fn track(ui: &mut Ui, c: Palette, slider: egui::Slider<'_>) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 16.;
        ui.spacing_mut().slider_width = ui.available_width();
        ui.spacing_mut().slider_rail_height = 3.;
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_fill = if c.amber == GOLD {
            rgb(0xb3bfcb)
        } else {
            rgb(0x758392)
        };
        w.inactive.bg_stroke = Stroke::new(1.0f32, c.fg);
        w.inactive.corner_radius = egui::CornerRadius::same(1);
        w.hovered.bg_fill = GOLD;
        w.active.bg_fill = GOLD;
        ui.add(
            slider
                .show_value(false)
                .trailing_fill(false)
                .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.54 }),
        )
        .changed()
    })
    .inner
}
impl Panel {
    pub(super) fn sidebar(&mut self, ctx: &egui::Context, c: Palette) {
        let fr = self.p.french;
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(181.)
            .frame(
                Frame::new()
                    .fill(c.nav)
                    .inner_margin(Margin::symmetric(11, 15)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    brand(ui);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.label(Text::new("MW2").font(weight(18.)));
                        ui.label(Text::new("C O N T R O L").font(weight(10.)).color(c.muted));
                    });
                });
                ui.add_space(13.);
                ui.horizontal(|ui| {
                    ui.add_space(9.);
                    tag(ui, pick("GAME OPTIONS|OPTIONS DE JEU", fr), c.muted);
                });
                ui.add_space(5.);
                for i in ORDER {
                    let label = pick(PAGES[i], fr);
                    let active = self.tab == i;
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
                    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            active,
                            label,
                        )
                    });
                    let col = if active {
                        c.amber
                    } else if response.hovered() {
                        c.fg
                    } else {
                        c.muted
                    };
                    if active || response.hovered() || response.has_focus() {
                        ui.painter()
                            .rect_filled(r, 6, if active { flat(c) } else { c.panel });
                    }
                    nav_icon(ui, r.left_center() + vec2(18., 0.), i, col);
                    ui.painter().text(
                        r.left_center() + vec2(37., 0.),
                        egui::Align2::LEFT_CENTER,
                        label,
                        weight(13.5),
                        col,
                    );
                    if response.clicked()
                        || response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        self.go(i)
                    }
                }
                let newer = match &self.updates.status {
                    Status::Available(_) if fr => Some("Mise à jour  ›".into()),
                    Status::Available(r) => Some(format!("Update {}  ›", r.version)),
                    _ => None,
                };
                let card_height = if newer.is_some() { 144. } else { 133. };
                ui.add_space((ui.available_height() - card_height).max(0.));
                ui.scope(|ui| {
                    card(c).fill(c.back).inner_margin(11).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.;
                            tag(ui, "MW2   /   2009", c.amber);
                            ui.label(
                                Text::new(pick("Multiplayer|Multijoueur", fr)).font(weight(14.5)),
                            );
                            if let Some(newer) = newer {
                                if switch(ui, &newer, true, c, ui.available_width())
                                    .on_hover_text(pick(
                                        "Update available|Mise à jour disponible",
                                        fr,
                                    ))
                                    .clicked()
                                {
                                    self.go(9)
                                }
                            } else {
                                note(ui, c, concat!("Rust   ·   ", env!("CARGO_PKG_VERSION")));
                            }
                            ui.add_space(6.);
                            let col = if self.legacy
                                || matches!(
                                    self.status,
                                    Phase::Hud
                                        | Phase::Partial
                                        | Phase::Unavailable
                                        | Phase::Conflict
                                ) {
                                c.amber
                            } else if self.status == Phase::Applied {
                                c.mint
                            } else {
                                c.muted
                            };
                            let state = if self.legacy {
                                pick("v1 watcher running|Version 1 active", fr)
                            } else {
                                self.status.label(fr)
                            };
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(vec2(6., 6.), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 2.5, col);
                                ui.add(
                                    egui::Label::new(Text::new(state).size(12.).color(c.fg)).wrap(),
                                );
                            });
                            note(
                                ui,
                                c,
                                if self.p.live_active() && !self.legacy {
                                    pick("Profile enabled|Profil actif", fr)
                                } else {
                                    pick("Changes suspended|Modifications en pause", fr)
                                },
                            );
                        });
                    });
                });
            });
    }

    pub(super) fn header(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.label(Text::new(pick(PAGES[self.tab], fr)).font(weight(25.)));
                let desc = if matches!(self.tab, 0 | 2 | 3 | 4) {
                    let mode = pick("Display profile|Profil d’affichage", fr);
                    if self.display_info.is_empty() {
                        mode.to_string()
                    } else {
                        format!("{}    ·    {mode}", self.display_info)
                    }
                } else {
                    pick(DESC[self.tab], fr).into()
                };
                note(ui, c, &desc);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, pick("Launch MW2  ↗|Lancer MW2  ↗", fr), false, c, 116.).clicked()
                    && !self.test
                {
                    if game::closed() {
                        if let Err(e) = game::launch("steam://rungameid/10190") {
                            self.message = e.to_string()
                        }
                    } else {
                        self.message = pick("MW2 is already running|MW2 est déjà lancé", fr).into()
                    }
                }
            });
        });
        ui.add_space(4.);
        if matches!(self.tab, 0 | 2 | 3 | 4 | 7) {
            ui.columns(5, |cols| {
                for (i, col) in cols.iter_mut().enumerate().take(4) {
                    let label = self.p.label(i);
                    if switch(col, label, self.p.active == i, c, col.available_width()).clicked() {
                        self.p.active = i
                    }
                }
                let col = &mut cols[4];
                let custom = self.p.active >= 4;
                let label = if custom {
                    self.p.label(self.p.active)
                } else {
                    pick("My profiles|Mes profils", fr)
                };
                if self.p.profiles.len() == 4 {
                    if switch(col, label, false, c, col.available_width()).clicked() {
                        self.go(6)
                    }
                } else {
                    egui::ComboBox::from_id_salt("custom")
                        .width(col.available_width())
                        .truncate()
                        .selected_text(Text::new(label).font(weight(13.)).color(if custom {
                            c.amber
                        } else {
                            c.fg
                        }))
                        .show_ui(col, |ui| {
                            for i in 4..self.p.profiles.len() {
                                if ui
                                    .selectable_label(i == self.p.active, self.p.label(i))
                                    .clicked()
                                {
                                    self.p.active = i
                                }
                            }
                            ui.separator();
                            if ui
                                .button(pick("Manage profiles|Gérer les profils", fr))
                                .clicked()
                            {
                                self.go(6)
                            }
                        });
                }
            });
            ui.add_space(4.);
        }
    }
    pub(super) fn display_info(&mut self) {
        self.display_info.clear();
        if let Some(exe) = &self.exe
            && let Ok(bytes) = read_bounded(&game::config(exe), 1048576)
        {
            let raw = String::from_utf8_lossy(&bytes);
            let value = |key: &str| {
                raw.lines().find_map(|s| {
                    let (setting, v) = s.trim_start().strip_prefix("seta ")?.split_once('"')?;
                    let value = v.split('"').next()?;
                    (setting.trim() == key
                        && value.len() <= 24
                        && value
                            .chars()
                            .all(|c| c.is_ascii_digit() || "x .Hz".contains(c)))
                    .then_some(value)
                })
            };
            if let (Some(mode), Some(rate)) = (value("r_mode"), value("r_displayRefresh")) {
                self.display_info = format!("{}    /    {rate}", mode.replace('x', " × "));
            }
        }
    }

    pub(super) fn ping(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let mode = self.p.current().ping();
        row(c).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    title(ui, pick("Scoreboard ping|Ping du tableau", fr));
                    note(
                        ui,
                        c,
                        pick(
                            "Numbers show your ping in ms.|Les chiffres indiquent le ping en ms.",
                            fr,
                        ),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let chosen = segmented(
                        ui,
                        c,
                        &["Auto", "Bars|Barres", "Numbers|Chiffres"],
                        mode,
                        fr,
                    );
                    if chosen != mode {
                        self.p.edited().set_ping(chosen);
                    }
                });
            });
        });
    }

    fn hint(&self, index: usize) -> String {
        let d = &DISPLAY[index];
        let mut tip = d.key.to_owned();
        if matches!(d.kind, Kind::Integer | Kind::Float) {
            tip.push_str(&format!("   ·   {} – {}", d.lo, d.hi));
        }
        if let Some(v) = self.readback[index] {
            tip.push_str(&format!("\n{}  {v}", pick("Live|Actuel", self.p.french)));
        }
        tip
    }

    fn display_row(&mut self, ui: &mut Ui, c: Palette, index: usize, overlay_link: bool) {
        let fr = self.p.french;
        let d = &DISPLAY[index];
        let label = if fr { d.fr } else { d.en };
        let value = self.p.current().get(d.key);
        let tip = if overlay_link {
            pick("Edit overlay|Modifier la superposition", fr).to_string()
        } else {
            self.hint(index)
        };
        let numeric = matches!(d.kind, Kind::Integer | Kind::Float);
        ui.push_id(d.key, |ui| {
            row(c).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let reserve = if overlay_link {
                    66.
                } else if numeric {
                    122.
                } else if d.kind == Kind::Enum {
                    113.
                } else {
                    74.
                };
                right(ui, label, &tip, reserve, |ui| {
                    if overlay_link {
                        let on = self.p.current().on(d.key);
                        let label = if on {
                            "On   ›|Oui   ›"
                        } else {
                            "Off   ›|Non   ›"
                        };
                        if switch(ui, pick(label, fr), on, c, 66.)
                            .on_hover_text(&tip)
                            .clicked()
                        {
                            self.go(4)
                        }
                    } else if numeric {
                        let mut n = value.unwrap_or_else(|| match d.key {
                            "cg_ScoresPing_Interval" => 100.,
                            _ => d.lo.max(1.),
                        });
                        let step = if d.kind == Kind::Float { 0.01 } else { 1. };
                        if ui
                            .button("Auto")
                            .on_hover_text(pick("Use the game value|Utiliser la valeur du jeu", fr))
                            .clicked()
                        {
                            self.p.edited().values.remove(d.key);
                        }
                        let default = pick("Game|Jeu", fr);
                        let mut edit = egui::DragValue::new(&mut n)
                            .range(d.lo..=d.hi)
                            .speed(step)
                            .max_decimals(if step == 1. { 0 } else { 2 });
                        if value.is_none() {
                            edit = edit.custom_formatter(move |_, _| default.into());
                        }
                        if ui.add_sized([62., 26.], edit).on_hover_text(&tip).changed() {
                            self.p.edited().set(d.key, d.tidy(n));
                        }
                    } else {
                        let auto = pick("Game|Jeu", fr);
                        let current = value.map_or(auto, |v| value_label(fr, d, v));
                        let mut next = value;
                        let choice = egui::ComboBox::from_id_salt("choice")
                            .width(reserve)
                            .selected_text(
                                Text::new(current)
                                    .font(weight(13.))
                                    .color(if value.is_some() { c.amber } else { c.fg }),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut next, None, auto);
                                for n in 0..=d.hi as u8 {
                                    ui.selectable_value(
                                        &mut next,
                                        Some(n as f64),
                                        value_label(fr, d, n as f64),
                                    );
                                }
                            });
                        choice.response.on_hover_text(&tip);
                        if next != value {
                            if let Some(v) = next {
                                self.p.edited().set(d.key, v)
                            } else {
                                self.p.edited().values.remove(d.key);
                            }
                        }
                    }
                });
            });
        });
    }

    pub(super) fn display_rows(&mut self, ui: &mut Ui, c: Palette, hud: bool) {
        let fr = self.p.french;
        if hud {
            self.ping(ui, c);
        }
        let indices = if hud {
            [15, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28]
        } else {
            [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
        };
        for pair in indices.as_chunks::<2>().0 {
            ui.columns(2, |cols| {
                for (col, &i) in cols.iter_mut().zip(pair) {
                    self.display_row(col, c, i, !DISPLAY[i].native());
                }
            });
        }
        note(
            ui,
            c,
            pick(
                if hud {
                    "Bar settings affect the scale. Open Overlay to customize the counter and graphs.|Réglez l’échelle des barres ici et les graphes dans Superposition."
                } else {
                    "Game keeps MW2’s own value. Hover over a name to see the console setting.|Jeu conserve la valeur de MW2. Survolez le nom pour voir la commande."
                },
                fr,
            ),
        );
    }

    fn performance_field(&mut self, ui: &mut Ui, c: Palette, index: usize) {
        let d = &DISPLAY[index];
        let fr = self.p.french;
        let val = self.p.current().get(d.key);
        let mut n = val.unwrap_or(match d.key {
            CAP => 240.,
            "cg_fov" => 65.,
            _ => 1.,
        });
        let display = val.map_or_else(|| pick("Game|Jeu", fr).to_owned(), |v| v.to_string());
        let step = if d.key == "cg_fovScale" { 0.01 } else { 1. };
        ui.push_id(d.key, |ui| {
            card(c).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 1.;
                ui.spacing_mut().interact_size.y = 17.;
                let label = if fr { d.fr } else { d.en };
                ui.horizontal(|ui| {
                    ui.label(Text::new(label).font(weight(13.5)))
                        .on_hover_text(self.hint(index));
                    if let Some(v) = self.readback[index] {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            tag(ui, &format!("{}  {v}", pick("Live|Actuel", fr)), c.mint)
                        });
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(Text::new(display).font(weight(22.)).color(c.amber));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Auto").clicked() {
                            self.p.edited().values.remove(d.key);
                        }
                        let edit = egui::DragValue::new(&mut n)
                            .range(d.lo..=d.hi)
                            .speed(step)
                            .max_decimals(if step == 1. { 0 } else { 2 });
                        if ui
                            .add_sized([62., 26.], edit)
                            .on_hover_text(pick(
                                "Click to type or drag to adjust|Cliquez ou faites glisser",
                                fr,
                            ))
                            .changed()
                        {
                            self.p.edited().set(d.key, d.tidy(n));
                        }
                    });
                });
                // The slider snaps to its step every frame, also when nobody touches it.
                // Only take a value that is a step away from the one it was given.
                let before = n;
                if track(ui, c, egui::Slider::new(&mut n, d.lo..=d.hi).step_by(step))
                    && (n - before).abs() > step * 0.51
                {
                    self.p.edited().set(d.key, d.tidy(n));
                }
                ui.horizontal(|ui| {
                    note(ui, c, &d.lo.to_string());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        note(ui, c, &d.hi.to_string())
                    });
                });
            });
        });
    }
    pub(super) fn performance(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        for first in [0, 2] {
            ui.columns(2, |cols| {
                self.performance_field(&mut cols[0], c, first);
                self.performance_field(&mut cols[1], c, first + 1);
            });
        }
        self.ping(ui, c);
        row(c).fill(c.nav).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    title(ui, pick("Session controls|Paramètres de session", fr));
                    note(
                        ui,
                        c,
                        pick(
                            "Auto keeps MW2’s value.|Auto conserve la valeur du jeu.",
                            fr,
                        ),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(pick("Reset preset|Réinitialiser", fr)).clicked() {
                        let a = self.p.active;
                        if a < 4 {
                            self.p.profiles[a] = Profile::preset(a)
                        } else {
                            self.p.edited().values.clear()
                        }
                    }
                    if ui.button(pick("Match Hz|Fréquence", fr)).clicked() {
                        self.match_rate();
                    }
                    if ui.button(pick("Overlay|Superposition", fr)).clicked() {
                        self.go(4)
                    }
                });
            });
        });
        note(
            ui,
            c,
            pick(
                "Live display changes are managed in Settings. Third-party tools can put your VAC account at risk.|Gérez les modifications en jeu dans Préférences. Les outils tiers peuvent exposer votre compte VAC à des sanctions.",
                fr,
            ),
        );
    }
    fn match_rate(&mut self) {
        let fr = self.p.french;
        let hz = self
            .exe
            .as_ref()
            .and_then(|p| read_bounded(&game::config(p), 1048576).ok())
            .and_then(|data| {
                String::from_utf8_lossy(&data)
                    .lines()
                    .find(|s| s.trim_start().starts_with("seta r_displayRefresh "))
                    .and_then(|s| s.split('"').nth(1))
                    .and_then(|s| {
                        s.trim_end_matches(" Hz")
                            .trim_end_matches("Hz")
                            .trim()
                            .parse::<f64>()
                            .ok()
                    })
            });
        if let Some(h) = hz.filter(|v| DISPLAY[0].valid(*v)) {
            self.p.edited().set(CAP, h)
        } else {
            self.message = pick("No saved refresh rate found|Fréquence introuvable", fr).into()
        }
    }

    pub(super) fn options(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let Some(cfg) = self.config.as_mut() else {
            note(
                ui,
                c,
                pick(
                    "Locate MW2 in Settings and check that config_mp.cfg exists.|Choisissez le chemin de MW2 et vérifiez config_mp.cfg.",
                    fr,
                ),
            );
            if ui.button(pick("Retry|Réessayer", fr)).clicked() {
                self.read_cfg();
            }
            return;
        };
        if let Some(value) = cfg.edited.get_mut(config::DISPLAY_MODE) {
            row(c).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        title(ui, pick("Display mode|Mode d’affichage", fr));
                        note(
                            ui,
                            c,
                            pick("Applies at next launch.|Au prochain lancement.", fr),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let idx = config::MODES.iter().position(|n| n == value).unwrap_or(0);
                        let new = segmented(
                            ui,
                            c,
                            &[
                                "Fullscreen|Plein écran",
                                "Borderless|Sans bordure",
                                "Windowed|Fenêtré",
                            ],
                            idx,
                            fr,
                        );
                        if new != idx {
                            *value = config::MODES[new].into();
                        }
                    });
                });
            });
        }
        let fields = OPTIONS
            .iter()
            .filter(|d| cfg.edited.contains_key(d.key))
            .collect::<Vec<_>>();
        for pair in fields.chunks(2) {
            ui.columns(2, |cols| {
                for (col, d) in cols.iter_mut().zip(pair) {
                    let Some(value) = cfg.edited.get_mut(d.key) else {
                        continue;
                    };
                    col.push_id(d.key, |ui| {
                        row(c).inner_margin(Margin::symmetric(9, 4)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let label = if fr { d.fr } else { d.en };
                            let tip = format!("{}   ·   {} – {}", d.key, d.lo, d.hi);
                            right(ui, label, &tip, 84., |ui| {
                                if d.hi == 1. && d.lo == 0. && d.places == 0 {
                                    let on = value == "1";
                                    if switch(
                                        ui,
                                        pick(if on { "On|Oui" } else { "Off|Non" }, fr),
                                        on,
                                        c,
                                        82.,
                                    )
                                    .clicked()
                                    {
                                        *value = if on { "0" } else { "1" }.into();
                                    }
                                } else {
                                    let mut n = value.parse::<f64>().unwrap_or(d.lo);
                                    let edit = egui::DragValue::new(&mut n)
                                        .range(d.lo..=d.hi)
                                        .speed(10f64.powi(-d.places).max(0.01))
                                        .max_decimals(d.places as usize);
                                    if ui.add_sized([82., 26.], edit).on_hover_text(&tip).changed()
                                    {
                                        *value = config::norm(
                                            d.key,
                                            &format!("{:.*}", d.places as usize, n),
                                        )
                                        .unwrap_or_else(|| value.clone());
                                    }
                                }
                            });
                        });
                    });
                }
            });
        }
        if !cfg.bindings.is_empty() {
            ui.collapsing(
                pick("Keyboard & mouse bindings|Touches et souris", fr),
                |ui| {
                    let mut assign = None;
                    let pairs = cfg.bindings.iter().collect::<Vec<_>>();
                    for pair in pairs.chunks(2) {
                        ui.columns(2, |cols| {
                            for (col, &(k, name)) in cols.iter_mut().zip(pair) {
                                row(c)
                                    .inner_margin(Margin::symmetric(9, 4))
                                    .show(col, |ui| {
                                        ui.set_width(ui.available_width());
                                        right(ui, pick(name, fr), k, 120., |ui| {
                                            egui::ComboBox::from_id_salt(k)
                                                .width(118.)
                                                .selected_text(&cfg.keys[k])
                                                .show_ui(ui, |ui| {
                                                    for key in ('A'..='Z')
                                                        .chain('0'..='9')
                                                        .map(|v| v.to_string())
                                                        .chain(
                                                            config::EXTRA
                                                                .iter()
                                                                .map(|s| s.to_string()),
                                                        )
                                                    {
                                                        if !cfg.blocked.contains(&key)
                                                            && ui
                                                                .selectable_label(
                                                                    cfg.keys[k] == key,
                                                                    &key,
                                                                )
                                                                .clicked()
                                                        {
                                                            assign = Some((k.clone(), key))
                                                        }
                                                    }
                                                });
                                        });
                                    });
                            }
                        });
                    }
                    if let Some((k, key)) = assign
                        && let Err(e) = cfg.remap(&k, &key)
                    {
                        self.message = e.to_string()
                    }
                },
            );
        }
        note(
            ui,
            c,
            pick(
                "Click a number to type, or drag it to adjust. Hover for the range.|Cliquez sur un nombre pour le saisir ou glissez pour le régler. Survolez pour voir les limites.",
                fr,
            ),
        );
    }
    pub(super) fn file_footer(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let Some(cfg) = self.config.as_ref() else {
            return;
        };
        let changed = cfg.changed();
        let undo = cfg.can_undo();
        if ui
            .add_enabled(
                changed,
                egui::Button::new(
                    Text::new(pick("Preview & save|Vérifier et enregistrer", fr))
                        .font(weight(13.))
                        .color(INK),
                )
                .fill(GOLD)
                .min_size(vec2(100., 29.)),
            )
            .clicked()
        {
            self.confirm_file = Some(false);
        }
        if ui
            .button(pick("Reload|Recharger", fr))
            .on_hover_text(pick(
                "Discard edits and reload from disk|Rétablir les valeurs du fichier",
                fr,
            ))
            .clicked()
        {
            if changed {
                self.switch_page = Some(5)
            } else {
                self.read_cfg();
            }
        }
        if ui
            .add_enabled(
                undo,
                egui::Button::new(pick("Undo last save|Annuler la sauvegarde", fr)),
            )
            .clicked()
        {
            self.confirm_file = Some(true);
        }
        if self.message.is_empty() {
            let text = pick(
                if changed {
                    "Unsaved changes|Modifications non enregistrées"
                } else {
                    "No pending changes|Aucune modification"
                },
                fr,
            );
            ui.add(
                egui::Label::new(Text::new(text).size(12.).color(if changed {
                    c.amber
                } else {
                    c.muted
                }))
                .truncate(),
            );
        }
    }
}
