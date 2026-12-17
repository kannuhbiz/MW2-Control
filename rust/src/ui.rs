use crate::{
    config::{self, Config},
    game::{self, Phase},
    model::*,
    servers::{self, Feed, Request},
    tray,
    update::{Status, Updater},
};
use anyhow::{Context, Result, ensure};
use eframe::egui::{
    self, Align, Color32 as Color, Frame, Layout, Margin, Pos2, Rect, RichText as Text, Sense,
    Stroke, Ui, vec2,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
#[path = "compact.rs"]
mod compact;
use compact::*;
const GOLD: Color = Color::from_rgb(255, 191, 85);
const INK: Color = Color::from_rgb(17, 21, 27);
const PAGES: [&str; 10] = [
    "Performance|Performance",
    "Servers|Serveurs",
    "Visuals|Affichage",
    "HUD & ping|Interface et ping",
    "Overlay|Superposition",
    "Game settings|Options du jeu",
    "Profiles|Profils",
    "Console|Console",
    "Activity|Historique",
    "Settings|Préférences",
];
const DESC: [&str; 10] = [
    "Frame limit & field of view|Limite d’images et champ de vision",
    "MW2 US Dedi   /   Texas, USA|MW2 US Dedi   /   Texas, États-Unis",
    "Image processing & detail|Effets visuels et détails",
    "In-game display & scoreboard|Affichage en jeu et tableau des scores",
    "FPS, frame time & network|IPS, temps par image et réseau",
    "Local game file   /   Close MW2 before saving|Fichier local   /   Fermez MW2 avant de sauvegarder",
    "Keep separate setups for different play styles|Conservez plusieurs configurations",
    "Search game variables and edit supported settings|Recherchez et modifiez les réglages compatibles",
    "Local activity   /   Newest first|Historique local   /   Plus récent en premier",
    "Game location, startup & appearance|Chemin du jeu, démarrage et apparence",
];

pub fn open() -> Result<()> {
    let image = image::load_from_memory_with_format(
        include_bytes!("../../src/Mark.ico"),
        image::ImageFormat::Ico,
    )?
    .into_rgba8();
    let icon = egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(DEFAULT_SIZE)
            .with_min_inner_size(MIN_SIZE)
            .with_icon(icon)
            .with_title(tray::PANEL),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        tray::PANEL,
        opts,
        Box::new(|cc| Ok(Box::new(Panel::new(&cc.egui_ctx)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn rgb(n: u32) -> Color {
    Color::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
#[derive(Clone, Copy)]
struct Palette {
    back: Color,
    nav: Color,
    panel: Color,
    edge: Color,
    fg: Color,
    muted: Color,
    amber: Color,
    mint: Color,
}
fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            back: rgb(0x101419),
            nav: rgb(0x14191f),
            panel: rgb(0x1a2129),
            edge: rgb(0x2d3842),
            fg: rgb(0xf2f5f8),
            muted: rgb(0xa4b2bf),
            amber: GOLD,
            mint: rgb(0x65debc),
        }
    } else {
        Palette {
            back: rgb(0xf0f3f6),
            nav: rgb(0xffffff),
            panel: Color::WHITE,
            edge: rgb(0xd3dae2),
            fg: rgb(0x17202a),
            muted: rgb(0x546877),
            amber: rgb(0x965700),
            mint: rgb(0x117455),
        }
    }
}
fn card(c: Palette) -> Frame {
    Frame::new()
        .fill(c.panel)
        .inner_margin(Margin::symmetric(12, 8))
        .corner_radius(8)
        .stroke(Stroke::new(1.0f32, c.edge))
}
fn action(ui: &mut Ui, s: impl Into<String>) -> bool {
    ui.add(
        egui::Button::new(Text::new(s).font(weight(13.)).color(INK))
            .fill(GOLD)
            .min_size(vec2(94., 29.))
            .corner_radius(7),
    )
    .clicked()
}
fn tag(ui: &mut Ui, s: &str, color: Color) {
    ui.label(Text::new(s).font(weight(11.)).color(color));
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(Text::new(s).font(weight(14.)));
}
fn line(ui: &mut Ui, name: &str, contents: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(26.);
        ui.label(Text::new(name).font(weight(13.5)));
        ui.with_layout(Layout::right_to_left(Align::Center), contents);
    });
}
fn setup(ctx: &egui::Context, dark: bool) {
    let c = palette(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(c.fg);
    visuals.panel_fill = c.back;
    visuals.window_fill = c.panel;
    visuals.widgets.noninteractive.bg_stroke.color = c.edge;
    visuals.widgets.inactive.weak_bg_fill = flat(c);
    visuals.widgets.inactive.bg_fill = visuals.widgets.inactive.weak_bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, c.amber);
    visuals.selection.bg_fill = if dark { rgb(0x594322) } else { rgb(0xffdf99) };
    visuals.selection.stroke = Stroke::new(1.0f32, c.amber);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.animation_time = 0.09;
        style.spacing.item_spacing = vec2(7., 5.);
        style.spacing.button_padding = vec2(9., 4.);
        style.spacing.slider_width = 184.;
        style.spacing.interact_size.y = 25.;
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
        style
            .text_styles
            .insert(egui::TextStyle::Button, weight(13.));
    });
}
#[derive(Default)]
struct Console {
    rows: Vec<[&'static str; 3]>,
    search: String,
    filter: String,
    cmd: String,
    changed: Option<Instant>,
    history: Vec<String>,
    cursor: usize,
}
impl Console {
    fn rebuild(&mut self) {
        self.filter = self.search.to_ascii_lowercase();
        self.rows = catalogue()
            .filter(|x| self.filter.is_empty() || x[0].to_ascii_lowercase().contains(&self.filter))
            .collect();
        self.rows
            .sort_by_cached_key(|x| (!DISPLAY.iter().any(|f| f.key == x[0]), x[0]));
        self.changed = None;
    }
}
struct Panel {
    saved: Prefs,
    p: Prefs,
    warning: bool,
    had_focus: bool,
    tab: usize,
    theme: Option<bool>,
    status: Phase,
    legacy: bool,
    readback: [Option<f32>; 29],
    startup: bool,
    exe: Option<PathBuf>,
    display_info: String,
    config: Option<Config>,
    feed: Feed,
    updates: Updater,
    looked: bool,
    console: Console,
    message: String,
    profile_name: String,
    activity: Vec<String>,
    exit_confirm: bool,
    permit_close: bool,
    confirm_file: Option<bool>,
    switch_page: Option<usize>,
    removing: Option<usize>,
    last_status: Instant,
    test: bool,
    #[cfg(test)]
    body_overflow: f32,
}
impl Panel {
    fn new(ctx: &egui::Context) -> Self {
        fonts(ctx);
        let prefs = load();
        let warning = prefs.is_err();
        let mut panel = Self::make(prefs.unwrap_or_else(|_| Prefs::paused()), false);
        panel.warning = warning;
        panel.exe = game::find(&panel.p);
        panel.display_info();
        panel.startup = crate::install::startup();
        if warning {
            panel.message = "Invalid profile file. Save blocked to protect your settings.".into();
        }
        panel
    }
    fn make(p: Prefs, test: bool) -> Self {
        let status = if p.live_active() {
            Phase::Waiting
        } else {
            Phase::Off
        };
        Self {
            p: p.clone(),
            saved: p,
            warning: false,
            had_focus: false,
            tab: 0,
            theme: None,
            status,
            readback: [None; 29],
            legacy: false,
            startup: false,
            exe: None,
            display_info: String::new(),
            config: None,
            feed: Feed::default(),
            updates: Updater::default(),
            looked: false,
            console: Console::default(),
            message: String::new(),
            profile_name: String::new(),
            activity: vec![],
            exit_confirm: false,
            permit_close: false,
            confirm_file: None,
            switch_page: None,
            removing: None,
            last_status: Instant::now() - Duration::from_secs(3),
            test,
            #[cfg(test)]
            body_overflow: 0.,
        }
    }
    fn go(&mut self, tab: usize) {
        if self.tab == tab {
            return;
        }
        if self.tab == 5 && self.config.as_ref().is_some_and(Config::changed) {
            self.switch_page = Some(tab);
            return;
        }
        self.feed.stop();
        self.message.clear();
        self.config = None;
        self.activity = Vec::new();
        if self.tab == 7 {
            self.console.rows = Vec::new();
        }
        self.tab = tab;
        if tab == 7 {
            self.console.rebuild()
        }
        if self.test {
            return;
        }
        if tab == 5 {
            self.read_cfg()
        }
        if tab == 8 {
            self.activity = read_bounded(&home().join("activity.log"), 128 * 1024)
                .map(|b| {
                    String::from_utf8_lossy(&b)
                        .lines()
                        .rev()
                        .take(250)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
        }
    }
    fn read_cfg(&mut self) {
        let result = self
            .exe
            .as_deref()
            .context("Locate MW2 in Settings")
            .and_then(|p| Config::open(&game::config(p)));
        self.config = match result {
            Ok(c) => Some(c),
            Err(e) => {
                self.message = e.to_string();
                None
            }
        };
    }
    fn dirty(&self) -> bool {
        self.p != self.saved || self.config.as_ref().is_some_and(Config::changed)
    }
    fn reflect_live(&mut self, enabled: bool) {
        self.p.enabled = enabled;
        self.saved.enabled = enabled;
    }
    fn toggle_live(&mut self) -> Result<()> {
        ensure!(
            !self.warning,
            "Invalid preferences. Existing file preserved."
        );
        let enabled = !self.p.enabled;
        if !self.test {
            set_enabled(enabled)?;
            tray::tell(true);
        }
        self.reflect_live(enabled);
        self.message = pick(
            if enabled {
                "Automatic display changes on|Modifications automatiques activées"
            } else {
                "Off. Owned settings restore when safe.|Désactivé. Restauration dès que possible."
            },
            self.p.french,
        )
        .into();
        Ok(())
    }
    fn commit(&mut self) -> Result<()> {
        ensure!(
            !self.warning,
            "Invalid saved preferences. Existing file preserved."
        );
        let fresh = load()?;
        ensure!(
            fresh == self.saved,
            "The tray changed your profile. Reload before saving."
        );
        save(&self.p)?;
        self.saved = self.p.clone();
        self.exe = game::find(&self.p);
        self.display_info();
        tray::tell(true);
        self.message = pick(
            "Saved   /   Profile ready|Enregistré   /   Profil prêt",
            self.p.french,
        )
        .into();
        Ok(())
    }
    fn reload(&mut self) {
        match load() {
            Ok(p) => {
                self.saved = p.clone();
                self.p = p;
                self.warning = false;
                self.message.clear();
                self.exe = game::find(&self.p);
                self.display_info();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    fn appearance(&mut self, ctx: &egui::Context) -> Palette {
        let dark = match self.p.theme {
            1 => false,
            2 => ctx.system_theme() != Some(egui::Theme::Light),
            _ => true,
        };
        if self.theme != Some(dark) {
            self.theme = Some(dark);
            setup(ctx, dark)
        }
        palette(dark)
    }
    fn page(&mut self, ui: &mut Ui, c: Palette, focused: bool) {
        self.header(ui, c);
        if self.tab == 8 {
            self.activity(ui, c);
            return;
        }
        if self.tab == 7 {
            self.console_page(ui, c);
            return;
        }
        let _body = egui::ScrollArea::vertical()
            .id_salt(("scroll", self.tab))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match self.tab {
                    0 => self.performance(ui, c),
                    1 => self.servers(ui, c, focused),
                    2 | 3 => self.display_rows(ui, c, self.tab == 3),
                    4 => self.overlay(ui, c),
                    5 => self.options(ui, c),
                    6 => self.profiles(ui, c),
                    9 => self.settings(ui, c),
                    _ => {}
                }
            });
        #[cfg(test)]
        {
            self.body_overflow = _body.content_size.y - _body.inner_rect.height();
        }
    }
    fn servers(&mut self, ui: &mut Ui, c: Palette, active: bool) {
        let fr = self.p.french;
        let mut request = None;
        let fleet = self.feed.data.as_ref();
        let mut best = None;
        let mut n = 0;
        if let Some(f) = fleet {
            best = f.best();
            n = f
                .rows
                .iter()
                .enumerate()
                .filter(|(i, _)| f.fresh(*i))
                .filter_map(|(_, r)| r.n)
                .sum::<u8>();
        }
        card(c).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                title(
                    ui,
                    &if fleet.is_some() {
                        format!("{n} / 81  {}", pick("players|joueurs", fr))
                    } else {
                        pick("Server status|État des serveurs", fr).into()
                    },
                );
                let text = if let Some(f) = fleet {
                    format!("{} {}s", pick("Updated|Actualisé", fr), f.age())
                } else if self.feed.failed {
                    pick("Unavailable|Indisponible", fr).into()
                } else {
                    pick("Checking…|Connexion…", fr).into()
                };
                ui.label(Text::new(text).color(c.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let quick = best.map_or_else(
                        || pick("Quick join|Accès rapide", fr).into(),
                        |i| format!("{}  ·  {}", pick("Quick join|Accès", fr), servers::NAMES[i]),
                    );
                    if ui
                        .add_enabled(
                            active && best.is_some() && !self.feed.acting(),
                            egui::Button::new(Text::new(quick).color(INK).strong()).fill(GOLD),
                        )
                        .clicked()
                    {
                        request = Some(Request::Quick)
                    }
                    if ui
                        .add_enabled(
                            active && !self.feed.acting(),
                            egui::Button::new(pick("Refresh|Actualiser", fr)),
                        )
                        .clicked()
                    {
                        request = Some(Request::Refresh)
                    }
                });
            });
        });
        for (i, name) in servers::NAMES.iter().enumerate() {
            let row = fleet.map(|f| &f.rows[i]);
            let live = fleet.is_some_and(|f| f.fresh(i));
            let cap: u8 = if i == 4 { 17 } else { 16 };
            let players = row.filter(|_| live).and_then(|r| r.n);
            let open = fleet.and_then(|f| f.target(i)).is_some();
            let muted = c.muted;
            let color = if row.is_some_and(|r| r.state == "Full") {
                c.amber
            } else if row.is_some_and(|r| r.direct) {
                if c.amber == GOLD {
                    rgb(0x7fc0ff)
                } else {
                    rgb(0x246ca1)
                }
            } else if open {
                c.mint
            } else {
                muted
            };
            card(c).fill(c.nav).show(ui, |ui| {
                let width = ui.available_width();
                ui.set_min_width(width);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(100., 44.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(100.);
                            ui.spacing_mut().item_spacing.y = 3.;
                            title(ui, name);
                            let status = if !active {
                                "Paused"
                            } else if row.is_some_and(|r| r.observed > 0) && !live {
                                "Stale"
                            } else {
                                row.map_or("Waiting", |r| r.state)
                            };
                            let status = if fr {
                                match status {
                                    "Paused" => "Pause",
                                    "Full" => "Complet",
                                    "In match" => "En partie",
                                    "Checking" => "Vérification",
                                    "Direct join" => "Accès direct",
                                    "Stale" | "No signal" => "Sans signal",
                                    "Changing map" => "Changement",
                                    "Waiting" => "En attente",
                                    "Loading" => "Chargement",
                                    "Offline" => "Hors ligne",
                                    "Lobby" => "Salon",
                                    "Starting" => "Démarrage",
                                    _ => status,
                                }
                            } else {
                                status
                            };
                            tag(ui, status, color);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2((width * 0.32).min(230.), 44.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width((width * 0.32).min(230.));
                            ui.spacing_mut().item_spacing.y = 3.;
                            let map = row.map_or("", |r| r.map.as_str());
                            ui.add(
                                egui::Label::new(
                                    Text::new(if map.is_empty() { "—" } else { map }).strong(),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    Text::new(row.map_or("", |r| r.mode.as_str()))
                                        .size(12.)
                                        .color(muted),
                                )
                                .truncate(),
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2((ui.available_width() - 105.).max(100.), 44.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    Text::new(
                                        players
                                            .map_or_else(|| "—".into(), |n| format!("{n} / {cap}")),
                                    )
                                    .strong(),
                                );
                                if live && let Some(seats) = row.and_then(|r| r.free) {
                                    let mut text = format!("{} {}", seats, pick("open|libres", fr));
                                    // Seats taken by someone who is not in the match yet.
                                    let held = cap.saturating_sub(players.unwrap_or(0) + seats);
                                    if held > 0 {
                                        text += &format!(
                                            "   ·   {held} {}",
                                            pick("reserved|réservées", fr)
                                        );
                                    }
                                    ui.label(Text::new(text).color(muted).size(11.));
                                }
                            });
                            let (r, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 5.),
                                Sense::hover(),
                            );
                            let dx = r.width() / cap as f32;
                            for k in 0..cap {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        r.min + vec2(k as f32 * dx, 0.),
                                        vec2(dx - 2., 5.),
                                    ),
                                    1,
                                    if k < players.unwrap_or(0) {
                                        color
                                    } else {
                                        c.edge
                                    },
                                );
                            }
                        },
                    );
                    if ui
                        .add_enabled(
                            active && open && !self.feed.acting(),
                            egui::Button::new(
                                Text::new(pick(
                                    if row.is_some_and(|r| r.state == "Full") {
                                        "Full|Complet"
                                    } else {
                                        "Join  ↗|Jouer  ↗"
                                    },
                                    fr,
                                ))
                                .color(c.amber),
                            )
                            .min_size(vec2(72., 27.)),
                        )
                        .clicked()
                    {
                        request = Some(Request::Join(i))
                    }
                });
            });
        }
        if let Some(k) = request
            && active
            && let Err(e) = self.feed.request(ui.ctx(), k)
        {
            self.message = e.to_string()
        }
        ui.label(Text::new(pick("Refreshes every 4 seconds while focused. Join checks free seats again before opening Steam.|Actualisation toutes les 4 s au premier plan. Les places sont vérifiées avant l’ouverture de Steam.",fr)).color(c.muted).size(12.));
        ui.label(pick(&self.feed.message, fr));
    }
    fn console_page(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let console = &mut self.console;
        let mut run = false;
        ui.horizontal(|ui| {
            let r = ui.add_sized(
                [ui.available_width() - 83., 27.],
                egui::TextEdit::singleline(&mut console.cmd)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("get cg_fov   /   set com_maxfps 240   /   reset r_glow"),
            );
            if r.has_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                    console.cursor = console.cursor.saturating_sub(1);
                    console.cmd = console
                        .history
                        .get(console.cursor)
                        .cloned()
                        .unwrap_or_default();
                }
                if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                    console.cursor = (console.cursor + 1).min(console.history.len());
                    console.cmd = console
                        .history
                        .get(console.cursor)
                        .cloned()
                        .unwrap_or_default();
                }
            }
            run = (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || ui.button(pick("Run|Exécuter", fr)).clicked();
        });
        if run {
            match self.p.edited().command(&console.cmd) {
                Ok(msg) => {
                    console.history.push(std::mem::take(&mut console.cmd));
                    console.history.truncate(61);
                    if console.history.len() > 60 {
                        console.history.remove(0);
                    }
                    console.cursor = console.history.len();
                    self.message = msg
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        let changed = Instant::now();
        ui.horizontal(|ui| {
            if ui
                .add_sized(
                    [ui.available_width() - 70., 26.],
                    egui::TextEdit::singleline(&mut console.search)
                        .hint_text(pick("Search settings|Rechercher", fr)),
                )
                .changed()
            {
                console.changed = Some(changed)
            }
            tag(ui, &format!("{}", console.rows.len()), c.muted);
        });
        if let Some(t) = console.changed {
            let delay = Duration::from_millis(120);
            if t.elapsed() >= delay {
                console.rebuild()
            } else {
                ui.ctx()
                    .request_repaint_after(delay - t.elapsed().min(delay));
            }
        }
        ui.spacing_mut().item_spacing.y = 1.;
        ui.spacing_mut().interact_size.y = 22.;
        egui::ScrollArea::vertical()
            .id_salt("vars")
            .auto_shrink([false, false])
            .show_rows(ui, 23., console.rows.len(), |ui, range| {
                for idx in range {
                    let [k, desc, default] = console.rows[idx];
                    let can = DISPLAY.iter().any(|f| f.key == k);
                    ui.horizontal(|ui| {
                        let b = egui::Label::new(Text::new(k).monospace().color(if can {
                            c.amber
                        } else {
                            c.fg
                        }))
                        .truncate()
                        .sense(Sense::click());
                        if ui
                            .allocate_ui_with_layout(
                                vec2(ui.available_width() * 0.52, 23.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_size(ui.available_size());
                                    ui.add(b)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                },
                            )
                            .inner
                        {
                            console.cmd = if can {
                                format!(
                                    "set {k} {}",
                                    self.p
                                        .current()
                                        .get(k)
                                        .map_or(String::new(), |v| v.to_string())
                                )
                            } else {
                                format!("get {k}")
                            };
                        }
                        let val = self
                            .p
                            .current()
                            .get(k)
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| default.to_string());
                        ui.add(
                            egui::Label::new(Text::new(format!("{desc}   {val}")).color(c.muted))
                                .truncate(),
                        );
                    });
                }
            });
    }
    fn profiles(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_name)
                    .char_limit(24)
                    .hint_text(pick("New profile name|Nom du profil", fr)),
            );
            if action(ui, pick("Duplicate|Dupliquer", fr)) {
                match self.p.duplicate(&self.profile_name) {
                    Ok(()) => self.profile_name.clear(),
                    Err(e) => self.message = e.to_string(),
                }
            }
        });
        let cols = if self.p.profiles.len() > 7 { 2 } else { 1 };
        for first in (0..self.p.profiles.len()).step_by(cols) {
            ui.columns(cols, |columns| {
                for (j, ui) in columns.iter_mut().enumerate() {
                    let i = first + j;
                    if i >= self.p.profiles.len() {
                        break;
                    }
                    ui.push_id(i, |ui| {
                        row(c).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let is_current = self.p.active == i;
                            let p = &self.p.profiles[i];
                            let info = format!(
                                "{} FPS    ·    {}°    ·    {} {}",
                                p.get(CAP).map_or_else(|| "Auto".into(), |v| v.to_string()),
                                p.get("cg_fov")
                                    .map_or_else(|| "Auto".into(), |v| v.to_string()),
                                p.values.len(),
                                pick("settings|réglages", fr)
                            );
                            ui.horizontal(|ui| {
                                let width = ui.available_width() - if i >= 4 { 133. } else { 101. };
                                ui.allocate_ui_with_layout(
                                    vec2(width, 35.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(width);
                                        ui.spacing_mut().item_spacing.y = 0.;
                                        let name = self.p.label(i);
                                        ui.add(
                                            egui::Label::new(
                                                Text::new(name)
                                                    .font(weight(13.5))
                                                    .color(if is_current { c.amber } else { c.fg }),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(name);
                                        ui.add(
                                            egui::Label::new(
                                                Text::new(&info).size(12.).color(c.muted),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&info);
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let label = if is_current {
                                        "Selected|Sélectionné"
                                    } else {
                                        "Select|Choisir"
                                    };
                                    if switch(ui, pick(label, fr), is_current, c, 92.).clicked() {
                                        self.p.active = i
                                    }
                                    if i >= 4
                                        && ui
                                            .button("×")
                                            .on_hover_text(pick("Remove|Supprimer", fr))
                                            .clicked()
                                    {
                                        self.removing = Some(i)
                                    }
                                });
                            });
                        });
                    });
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button(pick("Import JSON|Importer JSON", fr)).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Profile", &["json"])
                    .pick_file()
            {
                match json::<Profile>(&path).and_then(|mut p| {
                    p.validate()?;
                    p.name = self.p.current().name.clone();
                    Ok(p)
                }) {
                    Ok(p) => *self.p.edited() = p,
                    Err(e) => self.message = e.to_string(),
                }
            }
            if ui
                .button(pick("Export selected|Exporter la sélection", fr))
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("MW2 Control.json")
                    .add_filter("Profile", &["json"])
                    .save_file()
            {
                let result = self.p.current().validate().and_then(|_| {
                    ensure!(
                        path.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("json")),
                        "Choose a JSON file"
                    );
                    save_json(&path, self.p.current())
                });
                self.message = match result {
                    Ok(()) => pick("Exported|Exporté", fr).into(),
                    Err(e) => e.to_string(),
                };
            }
        });
    }
    fn activity(&mut self, ui: &mut Ui, c: Palette) {
        if self.activity.is_empty() {
            ui.label(pick(
                "No Rust activity yet.|Aucun événement pour le moment.",
                self.p.french,
            ));
        }
        ui.spacing_mut().item_spacing.y = 2.;
        ui.spacing_mut().interact_size.y = 20.;
        egui::ScrollArea::vertical()
            .id_salt("history")
            .auto_shrink([false, false])
            .show_rows(ui, 21., self.activity.len(), |ui, range| {
                for i in range {
                    let line = &self.activity[i];
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 21.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_size(ui.available_size());
                            ui.add(
                                egui::Label::new(
                                    Text::new(line).size(12.).monospace().color(c.muted),
                                )
                                .truncate(),
                            )
                            .on_hover_text(line);
                        },
                    );
                }
            });
    }
    fn overlay(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let mut fps = self.p.current().on(FPS);
        let mut net = self.p.current().on(NET);
        let o = &mut self.p.overlay;
        ui.columns(2,|cols|{
            let a=&mut cols[0];
            card(c).fill(if c.amber==GOLD{rgb(0x202e3a)}else{rgb(0xd5e1ec)}).show(a,|ui|{
                tag(ui,pick("PREVIEW   /   SAMPLE DATA|APERÇU   /   EXEMPLE",fr),c.muted);
                let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),145.),Sense::hover());
                let paint=ui.painter_at(r);
                paint.rect_filled(r,4,rgb(0x354653));
                if !fps && !net {
                    paint.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        pick("Select a counter|Activez une mesure", fr),
                        egui::FontId::proportional(14.),
                        Color::WHITE,
                    );
                } else {
                    let compact = fps && o.minimal;
                    let network = net && !compact;
                    let scale = (o.scale as f32 / 128.)
                        .min((r.width() - 48.) / 220.)
                        .min((r.height() - 44.) / 110.);
                    let w = scale * if compact { 96. } else { 220. };
                    let h = scale
                        * (12.
                            + if fps {
                                30. + 20. * (o.frame_plot && !compact) as u8 as f32
                            } else {
                                0.
                            }
                            + if network {
                                30. + 20. * o.net_plot as u8 as f32
                            } else {
                                0.
                            });
                    let pad = (o.inset as f32 / 5.).min(r.width() - w).min(r.height() - h);
                    let pos = Pos2::new(
                        if o.corner.is_multiple_of(2) {
                            r.left() + pad
                        } else {
                            r.right() - w - pad
                        },
                        if o.corner < 2 {
                            r.top() + pad
                        } else {
                            r.bottom() - h - pad
                        },
                    );
                    let rect = Rect::from_min_size(pos, vec2(w, h));
                    paint.rect_filled(rect, 4, INK.gamma_multiply(o.bg() as f32 / 100.));
                    let mut y = pos.y + scale * 6.;
                    for (enabled, label, plot, color) in [
                        (
                            fps,
                            "296 FPS",
                            o.frame_plot && !compact,
                            rgb(crate::overlay::COLORS[o.color as usize]),
                        ),
                        (network, "54 ms", o.net_plot, rgb(0x58e0bd)),
                    ] {
                        if !enabled {
                            continue;
                        }
                        let color = color.gamma_multiply(o.opacity as f32 / 100.);
                        paint.text(
                            Pos2::new(pos.x + 8. * scale, y),
                            egui::Align2::LEFT_TOP,
                            label,
                            egui::FontId::proportional(18. * scale),
                            color,
                        );
                        if !compact {
                            let s = if label == "54 ms" {
                                if o.jitter { "2.7 jitter" } else { "" }
                            } else {
                                match (o.low, o.time) {
                                    (true, true) => "218 low    3.38 ms",
                                    (true, false) => "218 low",
                                    (false, true) => "3.38 ms",
                                    _ => "",
                                }
                            };
                            paint.text(
                                Pos2::new(pos.x + w - scale * 8., y + 4. * scale),
                                egui::Align2::RIGHT_TOP,
                                s,
                                egui::FontId::proportional(12. * scale),
                                Color::WHITE.gamma_multiply(o.opacity as f32 / 100.),
                            );
                        }
                        y += 30. * scale;
                        if plot {
                            let points = (0..55)
                                .map(|k| {
                                    Pos2::new(
                                        pos.x + w * (0.04 + k as f32 * 0.017),
                                        y + scale
                                            * (8. + (k as f32 * 0.8).sin() * 3.
                                                - if k % 17 == 0 { 6. } else { 0. }),
                                    )
                                })
                                .collect();
                            paint.add(egui::Shape::line(points, Stroke::new(1.4f32, color)));
                            y += 20. * scale;
                        }
                    }
                }
            });

            a.add_space(2.);
            title(a,pick("Show in MW2|Dans MW2",fr));
            for pair in [
                [("FPS counter|Compteur IPS",&mut fps),("Network|Réseau",&mut net)],
                [("FPS only|IPS uniquement",&mut o.minimal),("1% low|1 % bas",&mut o.low)],
                [("Frame time|Temps par image",&mut o.time),("Jitter|Variation du ping",&mut o.jitter)],
                [("Frame graph|Graphe des IPS",&mut o.frame_plot),("Ping graph|Graphe réseau",&mut o.net_plot)]
            ]{
                a.columns(2,|slots|{
                    for (slot,(caption,flag)) in slots.iter_mut().zip(pair){
                        let marker=if *flag{"●"}else{"○"};
                        let label=format!("{marker}  {}",pick(caption,fr));
                        if switch(slot,&label,*flag,c,slot.available_width()).clicked(){*flag = !*flag;}
                    }
                });
            }
            card(c).show(&mut cols[1],|ui|{
                ui.set_width(ui.available_width());
                let corners=["Top left|Haut gauche","Top right|Haut droit","Bottom left|Bas gauche","Bottom right|Bas droit"];
                let colors=["Amber|Ambre","Mint|Menthe","Blue|Bleu","Violet|Violet","White|Blanc"];
                for (name,index,items) in [("Position",&mut o.corner,&corners[..]),("Accent|Couleur",&mut o.color,&colors[..])]{
                    line(ui,pick(name,fr),|ui|{
                        egui::ComboBox::from_id_salt(name).width(138.)
                            .selected_text(pick(items[*index as usize],fr))
                            .show_ui(ui,|ui|{for (i,v)in items.iter().enumerate(){ui.selectable_value(index,i as u8,pick(v,fr));}});
                    });
                }
                let hot=|n|if n==0{pick("Off|Non",fr).to_string()}else{format!("Ctrl + Shift + F{n}")};
                line(ui,pick("Show / hide|Afficher / masquer",fr),|ui|{
                    egui::ComboBox::from_id_salt("hot").width(138.).selected_text(hot(o.shortcut)).show_ui(ui,|ui|{
                        for k in [0,6,7,8,9,10,11]{ui.selectable_value(&mut o.shortcut,k,hot(k));}
                    });
                });
                ui.add_space(1.);
                let mut bg=o.bg();
                let mut restore=false;
                ui.horizontal(|ui|{
                    ui.label(Text::new(pick("Background opacity|Opacité du fond",fr)).font(weight(13.)));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                       ui.label(Text::new(format!("{bg}%")).font(weight(13.)).color(c.amber));
                       restore=ui.small_button(if bg==0{pick("Restore|Rétablir",fr)}else{pick("Clear|Masquer",fr)}).clicked();
                    });
                });
                if restore{bg=if bg==0{o.last_background_opacity.unwrap_or(o.opacity)}else{0};}
                track(ui,c,egui::Slider::new(&mut bg,0..=100));
                if bg!=o.bg(){o.background(bg);}
                macro_rules! adjust {
                    ($name:literal,$v:expr,$min:expr,$max:expr,$unit:literal)=>{
                        ui.horizontal(|ui|{
                            ui.label(Text::new(pick($name,fr)).font(weight(13.)));
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                if ui.add(egui::DragValue::new(&mut $v).range($min..=$max).suffix($unit)).changed(){ui.ctx().request_repaint();}
                            });
                        });
                        track(ui,c,egui::Slider::new(&mut $v,$min..=$max));
                    }
                }
                adjust!("Text & graph opacity|Opacité des données",o.opacity,15,100,"%");
                adjust!("Size|Taille",o.scale,60,200,"%");
                adjust!("Distance from edge|Distance du bord",o.inset,0,200," px");
                note(ui,c,pick("0 px aligns the overlay with the corner.|0 px place le panneau dans le coin.",fr));
            });
        });
        if fps != self.p.current().on(FPS) {
            self.p.edited().set(FPS, fps as u8 as f64);
        }
        if net != self.p.current().on(NET) {
            self.p.edited().set(NET, net as u8 as f64);
        }
        note(
            ui,
            c,
            pick(
                "Use borderless or windowed mode for the external overlay.|Utilisez le mode fenêtré ou sans bordure pour la superposition.",
                fr,
            ),
        );
    }
    fn settings(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        row(c).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let path = self.exe.as_ref().map_or_else(
                || pick("MW2 not found|MW2 introuvable", fr).to_string(),
                |v| v.display().to_string(),
            );
            right(
                ui,
                &format!("{}    ·    {path}", pick("Steam game|Jeu Steam", fr)),
                &path,
                190.,
                |ui| {
                    if ui.button(pick("Browse…|Parcourir…", fr)).clicked()
                        && !self.test
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("MW2", &["exe"])
                            .pick_file()
                    {
                        if game::verified(&path) {
                            self.p.game_path = path.to_string_lossy().into_owned();
                            self.exe = Some(path);
                            self.display_info();
                        } else {
                            self.message =
                                pick("Unsupported executable|Version incompatible", fr).into()
                        }
                    }
                    if ui.button(pick("Detect|Détecter", fr)).clicked() && !self.test {
                        self.p.game_path.clear();
                        self.exe = game::find(&self.p);
                        self.display_info();
                    }
                },
            );
        });
        card(c).show(ui,|ui|{
            ui.set_width(ui.available_width());
            line(ui,pick("Live display changes|Modifications en jeu",fr),|ui|{
                let active=self.p.enabled;
                let label=pick(if active{"On|Oui"}else{"Off|Non"},fr);
                if switch(ui,label,active,c,72.).on_hover_text(pick("Takes effect immediately|Effet immédiat",fr)).clicked()
                  && let Err(e)=self.toggle_live(){self.message=e.to_string();}
            });
            note(ui,c,pick("Your saved profile applies automatically when MW2 is active. Turn this off to pause. Third-party tools can put a VAC account at risk.|Votre profil enregistré s’applique automatiquement en jeu. Désactivez cette option pour le suspendre. Les outils tiers peuvent exposer votre compte VAC à des sanctions.",fr));
            if self.legacy{ui.colored_label(c.amber,pick("Live changes are paused while MW2 Control v1 is running.|Modifications suspendues tant que la version 1 est ouverte.",fr));}
        });
        ui.columns(2, |cols| {
            let auto = self.p.checks_updates();
            for (col, label, on) in [
                (0, "Desktop notifications|Notifications", self.p.notify),
                (1, "Automatic update check|Recherche de mises à jour", auto),
            ] {
                row(c).show(&mut cols[col], |ui| {
                    ui.set_width(ui.available_width());
                    line(ui, pick(label, fr), |ui| {
                        let state = pick(if on { "On|Oui" } else { "Off|Non" }, fr);
                        if switch(ui, state, on, c, 72.).clicked() {
                            if col == 0 {
                                self.p.notify = !on;
                            } else {
                                self.p.update_check = on.then_some(false);
                            }
                        }
                    });
                });
            }
        });
        row(c).show(ui,|ui|{
            ui.set_width(ui.available_width());
            line(ui,pick("Start with Windows   ·   Applies immediately|Démarrer avec Windows   ·   Effet immédiat",fr),|ui|{
                if switch(ui,pick(if self.startup{"On|Oui"}else{"Off|Non"},fr),self.startup,c,72.).clicked()&&!self.test{
                    match crate::install::set_startup(!self.startup){Ok(())=>self.startup = !self.startup,Err(e)=>self.message=e.to_string()}
                }
            });
        });
        ui.columns(2, |cols| {
            row(c).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                line(ui, pick("Theme|Thème", fr), |ui| {
                    let choices = ["Dark|Sombre", "Light|Clair", "System|Système"];
                    egui::ComboBox::from_id_salt("theme")
                        .width(112.)
                        .selected_text(pick(choices[self.p.theme as usize], fr))
                        .show_ui(ui, |ui| {
                            for (i, l) in choices.iter().enumerate() {
                                ui.selectable_value(&mut self.p.theme, i as u8, pick(l, fr));
                            }
                        });
                });
            });
            row(c).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                line(ui, pick("Language|Langue", fr), |ui| {
                    egui::ComboBox::from_id_salt("language")
                        .width(112.)
                        .selected_text(pick("English|Français", fr))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.p.french, false, "English");
                            ui.selectable_value(&mut self.p.french, true, "Français");
                        });
                });
            });
        });
        self.update_row(ui, c);
        note(
            ui,
            c,
            pick(
                "Close the window to keep watching in the tray. Choose Exit there to quit.|Fermez la fenêtre pour conserver la surveillance. Sélectionnez Quitter dans la zone de notification pour arrêter.",
                fr,
            ),
        );
        note(ui, c, "Rust   ·   Steam 25374019");
    }
    fn update_row(&mut self, ui: &mut Ui, c: Palette) {
        let fr = self.p.french;
        let mut text = concat!("MW2 Control ", env!("CARGO_PKG_VERSION")).to_string();
        let mut say = |s: &str| text = format!("{text}   ·   {}", pick(s, fr));
        match &self.updates.status {
            Status::Idle => {}
            Status::Checking => say("Checking GitHub…|Connexion à GitHub…"),
            Status::Latest => say("Up to date|À jour"),
            Status::Available(r) if fr => text = format!("Version {} disponible", r.version),
            Status::Available(r) => text = format!("Version {} is available", r.version),
            Status::Downloading(r, n) => {
                text = format!(
                    "{} {}   ·   {n} %",
                    pick("Downloading|Téléchargement de", fr),
                    r.version
                )
            }
            Status::Installing => {
                text = pick(
                    "Installing. The new version opens by itself.|Installation. La nouvelle version s’ouvrira seule.",
                    fr,
                )
                .into()
            }
            Status::Waiting => {
                text = pick(
                    "Update ready. It installs after you close MW2 and this window.|Mise à jour prête. Fermez MW2 et cette fenêtre pour l’installer.",
                    fr,
                )
                .into()
            }
            Status::Failed(why) => text = pick(why, fr).into(),
        }
        let offer = match &self.updates.status {
            Status::Available(r) => Some(r.installable()),
            _ => None,
        };
        let reserve = match offer {
            Some(true) => 220.,
            _ if self.updates.busy() => 0.,
            _ => 190.,
        };
        row(c).show(ui, |ui| {
            ui.set_width(ui.available_width());
            right(ui, &text, &text, reserve, |ui| {
                let mut page = false;
                match offer {
                    Some(true) => {
                        if action(ui, pick("Install|Installer", fr)) {
                            if self.dirty() {
                                self.message = pick(
                                    "Save or revert your changes first.|Enregistrez ou annulez d’abord vos modifications.",
                                    fr,
                                )
                                .into();
                            } else if !self.test {
                                self.updates.install(ui.ctx());
                            }
                        }
                        page = ui.button(pick("What’s new|Nouveautés", fr)).clicked();
                    }
                    Some(false) => {
                        page = action(ui, pick("Open download page|Page de téléchargement", fr))
                    }
                    None if self.updates.busy() => {}
                    None => {
                        if ui
                            .button(pick("Check for updates|Rechercher une mise à jour", fr))
                            .clicked()
                            && !self.test
                        {
                            self.updates.check(ui.ctx(), false);
                        }
                    }
                }
                if page
                    && !self.test
                    && let Err(e) = self.updates.page()
                {
                    self.message = e.to_string();
                }
            });
        });
    }
    fn confirm(&mut self, ctx: &egui::Context) {
        let fr = self.p.french;
        if let Some(undo) = self.confirm_file {
            egui::Modal::new("review".into()).show(ctx,|ui|{
          ui.set_min_width(408.);
          title(ui,if undo{pick("Restore the previous game config?|Rétablir la configuration précédente ?",fr)}else{pick("Review game settings|Vérifier les réglages",fr)});
          if let Some(cfg)=&self.config{
             if !undo{egui::ScrollArea::vertical().max_height(296.).show(ui,|ui|{
                for(k,v)in &cfg.edited{if v!=&cfg.initial[k]{ui.label(format!("{k}     {}  →  {v}",cfg.initial[k]));}}
                for(k,v)in &cfg.keys{if k!=v{ui.label(format!("{}    {k} → {v}",pick(&cfg.bindings[k],fr)));}}
             });}
             ui.label(pick("Close MW2 first. A local undo copy will be kept.|Quittez MW2. Une copie de sauvegarde sera créée.",fr));
          }
          ui.horizontal(|ui|{
             if ui.button(pick("Cancel|Annuler",fr)).clicked(){self.confirm_file=None}
             if action(ui,pick("Confirm|Confirmer",fr))&&!self.test{
                self.confirm_file=None;
                if let Some(cfg)=&self.config{
                   let result=cfg.commit(undo,game::closed);
                   match result{Ok(())=>{self.message=pick("Game settings saved|Options enregistrées",fr).into();self.read_cfg()},Err(e)=>self.message=e.to_string()}
                }
             }
          });
       });
        } else if let Some(i) = self.removing {
            egui::Modal::new("remove-profile".into()).show(ctx, |ui| {
                title(ui, pick("Remove this profile?|Supprimer ce profil ?", fr));
                ui.label(self.p.label(i));
                ui.horizontal(|ui| {
                    if ui.button(pick("Cancel|Annuler", fr)).clicked() {
                        self.removing = None;
                    }
                    if action(ui, pick("Remove|Supprimer", fr)) {
                        self.p.profiles.remove(i);
                        if self.p.active == i {
                            self.p.active = 0;
                        } else if self.p.active > i {
                            self.p.active -= 1;
                        }
                        self.removing = None;
                    }
                });
            });
        } else if self.exit_confirm || self.switch_page.is_some() {
            egui::Modal::new("discard".into()).show(ctx, |ui| {
                title(
                    ui,
                    pick("Discard unsaved changes?|Abandonner les changements ?", fr),
                );
                ui.horizontal(|ui| {
                    if ui.button(pick("Keep editing|Continuer", fr)).clicked() {
                        if self.exit_confirm && !self.test {
                            tray::editor_event(false)
                        }
                        self.exit_confirm = false;
                        self.switch_page = None;
                    }
                    if ui.button(pick("Discard|Abandonner", fr)).clicked() {
                        if self.exit_confirm {
                            self.permit_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                        } else if let Some(tab) = self.switch_page.take() {
                            self.config = None;
                            if tab == 5 {
                                self.read_cfg();
                            } else {
                                self.go(tab);
                            }
                        }
                    }
                });
            });
        }
    }
    fn paint(&mut self, ctx: &egui::Context) {
        let (before, said) = (self.p.clone(), self.message.clone());
        self.compose(ctx);
        // "Saved" stops being true with the next edit.
        if self.p != before && self.message == said {
            self.message.clear();
        }
    }
    fn compose(&mut self, ctx: &egui::Context) {
        let c = self.appearance(ctx);
        let (focus, minimized) =
            ctx.input(|i| (i.focused, i.viewport().minimized.unwrap_or(false)));
        let focused = focus && !minimized;
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            self.feed.stop();
            if !self.permit_close && self.dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm_file = None;
                self.switch_page = None;
                self.removing = None;
                self.exit_confirm = true;
            } else {
                return;
            }
        }
        if focused
            && !self.test
            && !self.had_focus
            && !self.warning
            && let Ok(fresh) = load()
        {
            self.reflect_live(fresh.enabled);
        }
        self.had_focus = focused;
        if focused && !self.test {
            if self.last_status.elapsed() >= Duration::from_secs(2) {
                self.last_status = Instant::now();
                (self.status, self.readback) = tray::state();
                self.legacy = game::legacy();
            }
            if tray::updates_wanted() {
                self.go(9);
                self.updates.check(ctx, false);
            }
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        if !self.test {
            if !std::mem::replace(&mut self.looked, true) && self.p.checks_updates() {
                self.updates.check(ctx, true);
            }
            self.updates.tick(ctx, self.dirty());
        }
        if focused
            && !self.test
            && !self.exit_confirm
            && self.confirm_file.is_none()
            && self.removing.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S))
        {
            if self.tab == 5 {
                if self.config.as_ref().is_some_and(Config::changed) {
                    self.confirm_file = Some(false)
                }
            } else if let Err(e) = self.commit() {
                self.message = e.to_string()
            }
        }
        self.sidebar(ctx, c);
        let active = servers::visible(self.tab == 1, focus, minimized) && !self.exit_confirm;
        if !self.test {
            self.feed.tick(ctx, active);
        }
        let fr = self.p.french;
        if self.tab != 1 || !self.message.is_empty() {
            egui::TopBottomPanel::bottom("footer")
                .frame(
                    Frame::new()
                        .fill(c.back)
                        .inner_margin(Margin::symmetric(19, 9)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let dirty = self.p != self.saved;
                        let label = if !self.message.is_empty() {
                            self.message.clone()
                        } else if self.tab == 5 {
                            String::new()
                        } else if dirty {
                            pick("Unsaved changes|Modifications non enregistrées", fr).into()
                        } else {
                            format!(
                                "{}    ·    {}",
                                pick("Current profile|Profil actuel", fr),
                                self.p.label(self.p.active)
                            )
                        };
                        if !label.is_empty() {
                            let width = if self.tab == 1 {
                                ui.available_width()
                            } else {
                                (ui.available_width() - if self.tab == 5 { 400. } else { 322. })
                                    .max(135.)
                            };
                            ui.allocate_ui_with_layout(
                                vec2(width, 28.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_width(width);
                                    ui.add(
                                        egui::Label::new(
                                            Text::new(&label)
                                                .color(if dirty || !self.message.is_empty() {
                                                    c.amber
                                                } else {
                                                    c.muted
                                                })
                                                .size(12.5),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&label);
                                },
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.tab == 5 {
                                self.file_footer(ui, c);
                            } else if self.tab != 1 {
                                if action(ui, pick("Save profile|Enregistrer", fr))
                                    && let Err(e) = self.commit()
                                {
                                    self.message = e.to_string()
                                }
                                if ui.button(pick("Revert|Rétablir", fr)).clicked() {
                                    self.reload()
                                }
                            }
                        });
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(c.back)
                    .inner_margin(Margin::symmetric(19, 14)),
            )
            .show(ctx, |ui| self.page(ui, c, active));
        self.confirm(ctx);
    }
}
impl eframe::App for Panel {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.paint(ctx)
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.feed.stop();
        if !self.test {
            tray::editor_event(true)
        }
    }
}
#[cfg(test)]
#[path = "preview.rs"]
mod preview;

fn nav_icon(ui: &Ui, o: Pos2, i: usize, color: Color) {
    let p = ui.painter();
    let pt = |x: f32, y: f32| o + vec2(x, y);
    let stroke = Stroke::new(1.4f32, color);
    let line = |x, y, x2, y2| {
        p.line_segment([pt(x, y), pt(x2, y2)], stroke);
    };
    let ring = |x, y, r| {
        p.circle_stroke(pt(x, y), r, stroke);
    };
    let rect = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h)),
            2,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match i {
        0 => {
            for (x, h) in [(-6., -1.), (-1., -6.), (4., -4.)] {
                line(x, 6., x, h);
                line(x + 1., 6., x + 1., h);
            }
        }
        1 => {
            for y in [-6., 1.] {
                rect(-7., y, 14., 5.);
                line(-4., y + 2.5, -3., y + 2.5)
            }
        }
        2 => {
            ring(0., 0., 3.5);
            for k in 0..8 {
                let (x, y) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(x * 5.5, y * 5.5, x * 7., y * 7.);
            }
        }
        3 => {
            ring(0., 0., 5.6);
            line(-8., 0., -3., 0.);
            line(3., 0., 8., 0.);
            line(0., -8., 0., -3.);
            line(0., 3., 0., 8.);
        }
        4 => {
            rect(-7., -5., 14., 10.);
            line(-4., -2., 0., -2.);
            line(-4., 1., -2., 1.);
        }
        5 => {
            for (y, x) in [(-5., -3.), (0., 3.), (5., -1.)] {
                ring(x, y, 1.8);
                line(-7., y, x - 2., y);
                line(x + 2., y, 7., y);
            }
        }
        6 => {
            ring(0., -4., 3.);
            line(-6., 6., -6., 4.);
            line(-6., 4., -3., 1.);
            line(-3., 1., 3., 1.);
            line(3., 1., 6., 4.);
            line(6., 4., 6., 6.);
        }
        7 => {
            line(-6., -5., -1., 0.);
            line(-1., 0., -6., 5.);
            line(1., 5., 7., 5.);
        }
        8 => {
            line(-8., 0., -4., 0.);
            line(-4., 0., -1., -6.);
            line(-1., -6., 2., 6.);
            line(2., 6., 4., 0.);
            line(4., 0., 8., 0.);
        }
        _ => {
            ring(0., 0., 6.);
            ring(0., 0., 2.);
            for k in 0..8 {
                let (x, y) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(x * 6., y * 6., x * 7.6, y * 7.6)
            }
        }
    }
}

// QA build only. Exercise the real OpenGL backend before eframe presents any
// native window. No input simulation, game launch, profile write or live feed.
#[cfg(feature = "bench-panel")]
pub fn bench() -> Result<()> {
    use eframe::glow::HasContext;
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let passed = done.clone();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_visible(false)
            .with_active(false)
            .with_inner_size([1040., 752.]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let result = eframe::run_native(
        "MW2 Panel Bench",
        opts,
        Box::new(move |cc| {
            let gl = cc.gl.clone().ok_or("No GL context")?;
            let mut painter = eframe::egui_glow::Painter::new(gl.clone(), "", None, true)?;
            let ctx = &cc.egui_ctx;
            let mut demo = Panel::new(ctx);
            demo.test = true;
            for tab in [0, 7, 1, 4, 0] {
                demo.go(tab);
                for _ in 0..4 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040., 752.))),
                        focused: true,
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| demo.paint(ctx));
                    let prim = ctx.tessellate(output.shapes, output.pixels_per_point);
                    painter.paint_and_update_textures(
                        [1040, 752],
                        output.pixels_per_point,
                        &prim,
                        &output.textures_delta,
                    );
                }
                unsafe { gl.finish() };
                std::thread::sleep(Duration::from_millis(1950));
            }
            painter.destroy();
            passed.store(true, std::sync::atomic::Ordering::Release);
            Err(std::io::Error::other("Completed offscreen check").into())
        }),
    );
    ensure!(
        done.load(std::sync::atomic::Ordering::Acquire),
        "Panel test failed: {result:?}"
    );
    Ok(())
}
