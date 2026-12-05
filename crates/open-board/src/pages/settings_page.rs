use crate::app_paths;
use crate::model::AppModel;
use crate::ui::grid;
use crate::ui::space::Space;
use crate::ui::theme::{ACCENTS, MODES, read_omarchy_palette};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct SettingsPage {
    pub root: gtk4::Box,
}

impl SettingsPage {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        grid::mark_area(&root, "settings_page", Space::PAGE_MARGIN);

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .build();
        root.append(&scroll);

        let column = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XL);
        column.set_margin_start(Space::PAGE_MARGIN);
        column.set_margin_end(Space::PAGE_MARGIN);
        column.set_margin_top(Space::XL);
        column.set_margin_bottom(Space::XL);
        scroll.set_child(Some(&column));

        let title = gtk4::Label::new(Some("Settings"));
        title.add_css_class("title-1");
        title.set_halign(gtk4::Align::Start);
        grid::mark_probe(&title, "settings_header", "settings_page", "lead");
        column.append(&title);

        let groups_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XL);
        grid::mark_probe(&groups_box, "settings_groups", "settings_page", "lead");
        column.append(&groups_box);

        // Appearance group
        let appearance = adw::PreferencesGroup::builder()
            .title("Appearance")
            .description("Follow your Linux desktop portal, live Omarchy theme, or pick an accent.")
            .build();

        let mode_names: Vec<&str> = MODES.iter().map(|(_, label)| *label).collect();
        let mode_row = adw::ComboRow::builder()
            .title("Color scheme")
            .subtitle("Light, dark, or synced with the active desktop")
            .model(&gtk4::StringList::new(&mode_names))
            .build();

        let accent_names: Vec<&str> = ACCENTS.iter().map(|a| a.name).collect();
        let accent_row = adw::ComboRow::builder()
            .title("Accent color")
            .subtitle("Drives buttons, selection badges, and active highlights")
            .model(&gtk4::StringList::new(&accent_names))
            .build();

        appearance.add(&mode_row);
        appearance.add(&accent_row);
        groups_box.append(&appearance);

        // Desktop integration status group
        let system_group = adw::PreferencesGroup::builder()
            .title("Desktop integration")
            .build();

        let omarchy_status = match read_omarchy_palette() {
            Some(p) => format!("Detected ({}, accent {}, radius {} px)", p.mode, p.accent, p.radius_px),
            None => "Not active (using standard XDG / Libadwaita portal)".to_string(),
        };
        let omarchy_row = adw::ActionRow::builder()
            .title("Omarchy theme link")
            .subtitle(&omarchy_status)
            .build();
        system_group.add(&omarchy_row);

        let store_row = adw::ActionRow::builder()
            .title("Local SQLite database")
            .subtitle(app_paths::store_path().to_string_lossy().as_ref())
            .build();
        system_group.add(&store_row);
        groups_box.append(&system_group);

        // About group
        let about_group = adw::PreferencesGroup::builder().title("About").build();
        let about_row = adw::ActionRow::builder()
            .title(app_paths::APP_NAME)
            .subtitle(format!("Application ID: {} · Built with BALA (Rust + GTK 4 + Libadwaita)", app_paths::APP_ID))
            .build();
        about_group.add(&about_row);
        groups_box.append(&about_group);

        let syncing = Rc::new(Cell::new(true));
        let prefs = model.prefs();
        if let Some(idx) = MODES.iter().position(|(id, _)| *id == prefs.theme_mode) {
            mode_row.set_selected(idx as u32);
        }
        if let Some(idx) = ACCENTS.iter().position(|a| a.id == prefs.accent) {
            accent_row.set_selected(idx as u32);
        }
        syncing.set(false);

        {
            let model = model.clone();
            let syncing = syncing.clone();
            mode_row.connect_selected_notify(move |row| {
                if syncing.get() {
                    return;
                }
                let idx = row.selected() as usize;
                if let Some((mode_id, _)) = MODES.get(idx) {
                    let mut p = model.prefs();
                    p.theme_mode = (*mode_id).to_string();
                    model.set_prefs(p);
                }
            });
        }

        {
            let model = model.clone();
            let syncing = syncing.clone();
            accent_row.connect_selected_notify(move |row| {
                if syncing.get() {
                    return;
                }
                let idx = row.selected() as usize;
                if let Some(choice) = ACCENTS.get(idx) {
                    let mut p = model.prefs();
                    p.accent = choice.id.to_string();
                    model.set_prefs(p);
                }
            });
        }

        Self { root }
    }
}
