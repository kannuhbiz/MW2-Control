#![windows_subsystem = "windows"]
mod config;
mod game;
mod install;
mod metrics;
mod model;
mod overlay;
mod servers;
#[cfg(test)]
mod tests;
mod tray;
mod ui;
mod update;

fn run() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        #[cfg(feature = "bench-panel")]
        "--bench-panel" => ui::bench(),
        "--panel" => ui::open(),
        "--watch" => tray::run(false, false),
        "--idle-test" => tray::run(false, true),
        "--check" | "--check-servers" => {
            let p = model::load()?;
            let exe = game::find(&p);
            let cfg = exe
                .as_ref()
                .and_then(|e| config::Config::open(&game::config(e)).ok());
            let mut line = format!(
                "MW2 Control {}   /   profile count {} • active index {} • cap {:?} • activation {}\nSteam verified {} • settings {} • key bindings {} • catalogue {} • legacy watcher {}\n",
                env!("CARGO_PKG_VERSION"),
                p.profiles.len(),
                p.active,
                p.current().get(model::CAP),
                p.live_active(),
                exe.is_some_and(|e| game::verified(&e)),
                cfg.as_ref().map_or(0, |v| v.initial.len()),
                cfg.as_ref().map_or(0, |v| v.keys.len()),
                model::catalogue().count(),
                game::legacy()
            );
            if arg == "--check-servers" {
                match servers::diagnose() {
                    Ok(f) => {
                        for (i, row) in f.rows.iter().enumerate() {
                            line += &format!(
                                "{}  {}  {:?} players • link {}\n",
                                servers::NAMES[i],
                                row.state,
                                row.n,
                                f.target(i).is_some()
                            );
                        }
                    }
                    Err(e) => {
                        line += &format!("Server unavailable: {e:#}\n");
                    }
                }
            }
            std::fs::write("check-results.txt", line)?;
            Ok(())
        }
        "--install" => install::launch(false),
        "--install-after-game" => install::after_game(),
        "" => install::launch(true),
        _ => anyhow::bail!("Unknown option"),
    }
}
fn main() {
    if let Err(e) = run() {
        let arg = std::env::args().nth(1);
        if arg.as_deref() == Some("--watch") {
            model::log(&format!("Could not start: {e:#}"));
        }
        if matches!(
            arg.as_deref(),
            None | Some("--panel" | "--install-after-game")
        ) {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::*;
                MessageBoxW(
                    std::ptr::null_mut(),
                    model::wide(format!("{e:#}")).as_ptr(),
                    model::wide("MW2 Control").as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}
