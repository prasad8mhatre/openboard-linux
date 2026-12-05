mod agent_log;
mod app_paths;
mod model;
mod pages;
mod seed_data;
mod self_test;
mod snapshot;
mod ui;
mod window;

use open_board_core::{ItemStore, Prefs};
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use model::AppModel;
use window::MainWindow;

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{} {}", app_paths::APP_SLUG, env!("CARGO_PKG_VERSION"));
        return;
    }
    if raw_args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "{} — native Linux desktop app\n\n\
             Usage:\n  {} [--selftest | --version | --help]\n\n\
             Agent environment variables:\n  \
             APP_STORE=/tmp/<file>.db   Test SQLite path\n  \
             APP_SEED=1                 Populate empty test store with sample items\n  \
             APP_SNAPSHOT=/tmp/<dir>    Capture light & dark PNGs + layout JSONs\n  \
             APP_SNAPSHOT_PAGES=a,b     Subset of pages (e.g. all,settings)\n  \
             APP_ACCENT=<id>            Override accent (e.g. omarchy, green, teal)\n  \
             APP_GRID=1                 Draw 8 px grid and layout probes\n  \
             APP_LOG=/tmp/<file>.log    Mirror agent status output",
            app_paths::APP_NAME,
            app_paths::APP_SLUG
        );
        return;
    }

    // Install panic hook so agent harnesses always get a clear CRASH line in APP_LOG.
    std::panic::set_hook(Box::new(|info| {
        agent_log::line(format!("CRASH {info}"));
    }));

    // Use NON_UNIQUE when running isolated test stores so parallel agent runs never collide on D-Bus.
    let flags = if app_paths::is_test_store() {
        gio::ApplicationFlags::NON_UNIQUE
    } else {
        gio::ApplicationFlags::default()
    };

    let app = adw::Application::builder()
        .application_id(app_paths::APP_ID)
        .flags(flags)
        .build();

    app.connect_activate(|app| {
        if let Some(existing) = app.active_window() {
            existing.present();
            return;
        }

        let store = match ItemStore::open(app_paths::store_path()) {
            Ok(s) => s,
            Err(err) => {
                agent_log::line(format!("CRASH failed to open SQLite store: {err}"));
                agent_log::exit(1);
            }
        };
        seed_data::seed_if_requested(&store);

        let mut prefs = Prefs::load(app_paths::prefs_path());
        if let Ok(accent_override) = std::env::var("APP_ACCENT")
            && !accent_override.is_empty()
        {
            prefs.accent = accent_override;
        }
        ui::theme::apply(&prefs.theme_mode, &prefs.accent);

        let model = AppModel::new(store, prefs);
        {
            let model_live = model.clone();
            ui::theme::watch_omarchy_live(move || {
                let p = model_live.prefs();
                if p.theme_mode == "omarchy" || p.accent == "omarchy" {
                    ui::theme::apply(&p.theme_mode, &p.accent);
                }
            });
        }

        let main_win = MainWindow::new(app, model.clone());
        main_win.window.present();

        if self_test::run_if_requested(app, main_win.clone(), model.clone()) {
            return;
        }
        let _ = snapshot::run_if_requested(main_win, model);
    });

    // Strip custom `--selftest` before handing argv to GApplication so GIO doesn't reject it.
    let gtk_args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--selftest")
        .collect();
    app.run_with_args(&gtk_args);
}
