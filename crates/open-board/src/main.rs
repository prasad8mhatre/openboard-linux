mod agent_log;
mod app_paths;
mod cli;
mod model;
mod pages;
mod seed_data;
mod self_test;
mod snapshot;
mod ui;
mod window;

use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use model::AppModel;
use open_board_core::{BoardStore, Prefs};
use window::MainWindow;

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{} {}", app_paths::APP_SLUG, env!("CARGO_PKG_VERSION"));
        return;
    }
    if raw_args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "{} — local-first Linux project manager (built with BALA)\n\n\
             Usage:\n  {} [--selftest | --version | --help | <command>]\n\n\
             {}\n",
            app_paths::APP_NAME,
            app_paths::APP_SLUG,
            cli::USAGE
        );
        return;
    }

    // Run headless CLI & stdio MCP server before GTK touches a display.
    if cli::is_cli(&raw_args) {
        std::process::exit(cli::run(&raw_args));
    }

    std::panic::set_hook(Box::new(|info| {
        agent_log::line(format!("CRASH {info}"));
    }));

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

        let store = match BoardStore::open(app_paths::store_path()) {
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

    let gtk_args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--selftest")
        .collect();
    app.run_with_args(&gtk_args);
}
