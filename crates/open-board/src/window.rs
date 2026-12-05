use crate::app_paths;
use crate::model::{AppModel, SidebarPage};
use crate::pages::items_page::ItemsPage;
use crate::pages::settings_page::SettingsPage;
use crate::ui::grid;
use crate::ui::space::Space;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone)]
pub struct MainWindow {
    pub window: adw::ApplicationWindow,
    pub root_overlay: gtk4::Overlay,
    pub grid_layer: gtk4::DrawingArea,
    content_stack: gtk4::Stack,
    model: AppModel,
}

impl MainWindow {
    pub fn new(app: &adw::Application, model: AppModel) -> Self {
        let is_automated = std::env::var_os("APP_SNAPSHOT").is_some()
            || std::env::args().any(|a| a == "--selftest");
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(app_paths::APP_NAME)
            .default_width(Space::WINDOW_WIDTH)
            .default_height(Space::WINDOW_HEIGHT)
            .width_request(Space::WINDOW_MIN_WIDTH)
            .height_request(Space::WINDOW_MIN_HEIGHT)
            .resizable(!is_automated)
            .build();

        let split = adw::NavigationSplitView::new();
        split.set_min_sidebar_width(f64::from(Space::SIDEBAR_WIDTH));
        split.set_max_sidebar_width(260.0);

        // Sidebar navigation pane
        let sidebar_toolbar = adw::ToolbarView::new();
        let sidebar_header = adw::HeaderBar::new();
        sidebar_header.set_show_end_title_buttons(false);
        let sidebar_title = adw::WindowTitle::new(app_paths::APP_NAME, "");
        sidebar_header.set_title_widget(Some(&sidebar_title));
        sidebar_toolbar.add_top_bar(&sidebar_header);

        let nav_list = gtk4::ListBox::new();
        nav_list.set_selection_mode(gtk4::SelectionMode::Single);
        nav_list.add_css_class("navigation-sidebar");
        nav_list.set_margin_start(Space::SM);
        nav_list.set_margin_end(Space::SM);
        nav_list.set_margin_top(Space::SM);
        nav_list.set_margin_bottom(Space::SM);

        for page in SidebarPage::ALL_PAGES {
            let row = gtk4::ListBoxRow::new();
            row.set_widget_name(page.id());
            let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
            hbox.set_margin_start(Space::SM);
            hbox.set_margin_end(Space::SM);
            hbox.set_margin_top(Space::SM);
            hbox.set_margin_bottom(Space::SM);
            let icon = gtk4::Image::from_icon_name(page.icon_name());
            let label = gtk4::Label::new(Some(page.title()));
            label.set_halign(gtk4::Align::Start);
            hbox.append(&icon);
            hbox.append(&label);
            row.set_child(Some(&hbox));
            nav_list.append(&row);
        }
        if let Some(first_row) = nav_list.row_at_index(0) {
            nav_list.select_row(Some(&first_row));
        }

        sidebar_toolbar.set_content(Some(&nav_list));
        let sidebar_page = adw::NavigationPage::builder()
            .title(app_paths::APP_NAME)
            .child(&sidebar_toolbar)
            .build();
        split.set_sidebar(Some(&sidebar_page));

        // Content pane with HeaderBar + Stack
        let content_toolbar = adw::ToolbarView::new();
        let content_header = adw::HeaderBar::new();

        let help_btn = gtk4::Button::from_icon_name("preferences-desktop-keyboard-shortcuts-symbolic");
        help_btn.set_action_name(Some("win.shortcuts"));
        help_btn.set_tooltip_text(Some("Keyboard shortcuts (Ctrl+?)"));
        content_header.pack_end(&help_btn);

        content_toolbar.add_top_bar(&content_header);

        let content_stack = gtk4::Stack::new();
        content_stack.set_hexpand(true);
        content_stack.set_vexpand(true);

        let items_page = ItemsPage::new(model.clone());
        let settings_page = SettingsPage::new(model.clone());
        content_stack.add_named(&items_page.root, Some("items"));
        content_stack.add_named(&settings_page.root, Some("settings"));
        content_stack.set_visible_child_name("items");

        content_toolbar.set_content(Some(&content_stack));

        let content_nav_page = adw::NavigationPage::builder()
            .title(model.page().title())
            .child(&content_toolbar)
            .build();
        split.set_content(Some(&content_nav_page));

        // Overlay root for optional 8 px grid & probe bounds (`APP_GRID=1`)
        let root_overlay = gtk4::Overlay::new();
        root_overlay.set_child(Some(&split));
        let grid_layer = grid::build_overlay(&root_overlay);
        root_overlay.add_overlay(&grid_layer);
        root_overlay.set_measure_overlay(&grid_layer, false);

        window.set_content(Some(&root_overlay));

        // Keep window focus calm at startup (do not auto-focus the search entry)
        gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);

        let syncing = Rc::new(Cell::new(false));
        {
            let model = model.clone();
            let syncing = syncing.clone();
            nav_list.connect_row_selected(move |_, row| {
                if syncing.get() {
                    return;
                }
                if let Some(r) = row
                    && let Some(page) = SidebarPage::from_id(&r.widget_name())
                {
                    model.set_page(page);
                }
            });
        }

        {
            let content_stack = content_stack.clone();
            let content_nav_page = content_nav_page.clone();
            let nav_list = nav_list.clone();
            let model_ref = model.clone();
            let syncing = syncing.clone();
            model.subscribe(move || {
                syncing.set(true);
                let page = model_ref.page();
                content_nav_page.set_title(page.title());
                match page {
                    SidebarPage::Settings => content_stack.set_visible_child_name("settings"),
                    SidebarPage::All | SidebarPage::Starred => content_stack.set_visible_child_name("items"),
                }
                let idx = SidebarPage::ALL_PAGES
                    .iter()
                    .position(|p| *p == page)
                    .unwrap_or(0) as i32;
                if let Some(r) = nav_list.row_at_index(idx) {
                    nav_list.select_row(Some(&r));
                }
                syncing.set(false);
            });
        }

        let this = Self {
            window: window.clone(),
            root_overlay,
            grid_layer,
            content_stack,
            model: model.clone(),
        };
        this.install_actions(app);
        this
    }

    fn install_actions(&self, app: &adw::Application) {
        // win.new-item
        let new_action = gio::SimpleAction::new("new-item", None);
        {
            let model = self.model.clone();
            new_action.connect_activate(move |_, _| {
                if model.page() == SidebarPage::Settings {
                    model.set_page(SidebarPage::All);
                }
                model.add_item("New item");
            });
        }
        self.window.add_action(&new_action);
        app.set_accels_for_action("win.new-item", &["<Control>n"]);

        // win.toggle-star
        let star_action = gio::SimpleAction::new("toggle-star", None);
        {
            let model = self.model.clone();
            star_action.connect_activate(move |_, _| {
                if let Some(sel) = model.selection() {
                    model.set_starred(&sel.id, !sel.is_starred);
                }
            });
        }
        self.window.add_action(&star_action);
        app.set_accels_for_action("win.toggle-star", &["<Control>d"]);

        // win.delete-item
        let del_action = gio::SimpleAction::new("delete-item", None);
        {
            let model = self.model.clone();
            del_action.connect_activate(move |_, _| {
                if let Some(sel) = model.selection() {
                    model.delete_item(&sel.id);
                }
            });
        }
        self.window.add_action(&del_action);
        app.set_accels_for_action("win.delete-item", &["Delete"]);

        // win.settings
        let settings_action = gio::SimpleAction::new("settings", None);
        {
            let model = self.model.clone();
            settings_action.connect_activate(move |_, _| {
                model.set_page(SidebarPage::Settings);
            });
        }
        self.window.add_action(&settings_action);
        app.set_accels_for_action("win.settings", &["<Control>comma"]);

        // win.shortcuts
        let shortcuts_action = gio::SimpleAction::new("shortcuts", None);
        {
            let win = self.window.clone();
            shortcuts_action.connect_activate(move |_, _| {
                let dialog = adw::AlertDialog::builder()
                    .heading("Keyboard shortcuts")
                    .body(
                        "Ctrl+N — New item\n\
                         Ctrl+D — Toggle star on selected item\n\
                         Delete — Delete selected item\n\
                         Ctrl+, — Open Settings\n\
                         F1 / Ctrl+? — Show keyboard shortcuts\n\
                         Ctrl+Q — Quit",
                    )
                    .default_response("close")
                    .close_response("close")
                    .build();
                dialog.add_response("close", "Close");
                dialog.present(Some(&win));
            });
        }
        self.window.add_action(&shortcuts_action);
        app.set_accels_for_action("win.shortcuts", &["F1", "<Control>question"]);

        // app.quit
        let quit_action = gio::SimpleAction::new("quit", None);
        {
            let app_clone = app.clone();
            quit_action.connect_activate(move |_, _| {
                app_clone.quit();
            });
        }
        app.add_action(&quit_action);
        app.set_accels_for_action("app.quit", &["<Control>q"]);
    }

    pub fn show_page(&self, page_id: &str) {
        if let Some(p) = SidebarPage::from_id(page_id) {
            self.model.set_page(p);
        }
        let _ = &self.content_stack;
    }

    pub fn redraw_grid_overlay(&self) {
        self.grid_layer.set_visible(grid::overlay_enabled());
        self.grid_layer.queue_draw();
    }
}
