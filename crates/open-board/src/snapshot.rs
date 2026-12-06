use crate::agent_log;
use crate::app_paths;
use crate::model::{AppModel, SidebarPage};
use crate::ui::{grid, theme};
use crate::window::MainWindow;
use gtk4::glib;
use gtk4::prelude::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn run_if_requested(win: MainWindow, model: AppModel) -> bool {
    let Ok(dir_str) = std::env::var("APP_SNAPSHOT") else {
        return false;
    };
    if dir_str.is_empty() {
        return false;
    }
    if !app_paths::is_test_store() {
        agent_log::line("SNAPSHOT refused: set APP_STORE to a path inside /tmp");
        agent_log::exit(1);
    }

    let dir = PathBuf::from(&dir_str);
    if let Err(err) = std::fs::create_dir_all(&dir) {
        agent_log::line(format!("SNAPSHOT failed creating {}: {err}", dir.display()));
        agent_log::exit(1);
    }

    let filter: Option<Vec<String>> = std::env::var("APP_SNAPSHOT_PAGES")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.split(',').map(|p| p.trim().to_string()).collect());

    let pages: Vec<&'static str> = SidebarPage::ALL_PAGES
        .iter()
        .map(|p| p.id())
        .filter(|id| filter.as_ref().is_none_or(|f| f.iter().any(|x| x == id)))
        .collect();

    let accent = std::env::var("APP_ACCENT")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| model.prefs().accent);

    glib::MainContext::default().spawn_local(async move {
        glib::timeout_future(Duration::from_millis(250)).await;

        for mode in ["light", "dark"] {
            theme::apply(mode, &accent);
            glib::timeout_future(Duration::from_millis(120)).await;

            for page_id in &pages {
                win.show_page(page_id);
                if *page_id != "settings" && model.selection().is_none() {
                    let first = model.visible_items().first().map(|i| i.id.clone());
                    model.select(first);
                }
                glib::timeout_future(Duration::from_millis(140)).await;
                win.redraw_grid_overlay();
                glib::timeout_future(Duration::from_millis(60)).await;

                let png_path = dir.join(format!("{page_id}-{mode}.png"));
                let layout_path = dir.join(format!("{page_id}-{mode}-layout.json"));

                if let Err(err) = grid::write_layout(&win.root_overlay, &layout_path) {
                    agent_log::line(format!("SNAPSHOT layout failed {}: {err}", layout_path.display()));
                    agent_log::exit(1);
                }
                let mut last_err = String::new();
                for _ in 0..4 {
                    win.window.queue_draw();
                    glib::timeout_future(Duration::from_millis(80)).await;
                    match capture_window(&win.window, &png_path) {
                        Ok(()) => {
                            last_err.clear();
                            break;
                        }
                        Err(e) => last_err = e,
                    }
                }
                if !last_err.is_empty() {
                    agent_log::line(format!("SNAPSHOT failed {}: {last_err}", png_path.display()));
                    agent_log::exit(1);
                }
                agent_log::line(format!("SNAPSHOT {}", png_path.display()));
            }
        }

        agent_log::line(format!("SNAPSHOT done {}", dir.display()));
        agent_log::exit(0);
    });

    true
}

fn capture_window(window: &impl IsA<gtk4::Widget>, path: &Path) -> Result<(), String> {
    let widget: gtk4::Widget = window.clone().upcast();
    let width = widget.width().max(1);
    let height = widget.height().max(1);

    let paintable = gtk4::WidgetPaintable::new(Some(&widget));
    let snapshot = gtk4::Snapshot::new();
    gtk4::prelude::PaintableExt::snapshot(&paintable, &snapshot, f64::from(width), f64::from(height));

    let Some(node) = snapshot.to_node() else {
        return Err("WidgetPaintable produced an empty render node".to_string());
    };

    let renderer = widget
        .native()
        .and_then(|n| n.renderer())
        .ok_or_else(|| "window has no GSK renderer".to_string())?;

    let rect = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(&node, Some(&rect));
    texture
        .save_to_png(path)
        .map_err(|e| format!("save_to_png error: {e}"))
}
