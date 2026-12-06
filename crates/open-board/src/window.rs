use crate::app_paths;
use crate::model::{AppModel, MoveDir, SidebarPage};
use crate::pages::settings_page::SettingsPage;
use crate::pages::workspace::{WorkspacePage, present_ai_architect, present_command_bar};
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
        let win_w = std::env::var("APP_WINDOW_WIDTH")
            .ok()
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(Space::WINDOW_WIDTH);
        let win_h = std::env::var("APP_WINDOW_HEIGHT")
            .ok()
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(Space::WINDOW_HEIGHT);

        // If starting narrow, keep the overlay inspector closed by default so all lanes breathe.
        if win_w <= 1140 {
            model.set_inspector_visible(false);
        }

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(app_paths::APP_NAME)
            .default_width(win_w)
            .default_height(win_h)
            .width_request(Space::WINDOW_MIN_WIDTH)
            .height_request(Space::WINDOW_MIN_HEIGHT)
            .resizable(!is_automated)
            .build();

        let split = adw::NavigationSplitView::new();
        split.set_min_sidebar_width(196.0);
        split.set_max_sidebar_width(240.0);

        // Sidebar: Space switcher + navigation views + Pinned items
        let sidebar_toolbar = adw::ToolbarView::new();
        let sidebar_header = adw::HeaderBar::new();
        sidebar_header.set_show_end_title_buttons(false);
        let sidebar_title = adw::WindowTitle::new(app_paths::APP_NAME, "");
        sidebar_header.set_title_widget(Some(&sidebar_title));
        sidebar_toolbar.add_top_bar(&sidebar_header);

        let sidebar_vbox = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        sidebar_vbox.set_margin_start(Space::SM);
        sidebar_vbox.set_margin_end(Space::SM);
        sidebar_vbox.set_margin_top(Space::SM);
        sidebar_vbox.set_margin_bottom(Space::SM);

        let spaces = model.spaces();
        let space_names: Vec<String> = spaces
            .iter()
            .map(|s| format!("{} · {}", s.prefix, s.name))
            .collect();
        let space_refs: Vec<&str> = space_names.iter().map(String::as_str).collect();
        let space_dd = gtk4::DropDown::from_strings(&space_refs);
        space_dd.set_tooltip_text(Some("Switch Space (Ctrl+1..3)"));
        sidebar_vbox.append(&space_dd);

        let nav_list = gtk4::ListBox::new();
        nav_list.set_selection_mode(gtk4::SelectionMode::Single);
        nav_list.add_css_class("navigation-sidebar");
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
        sidebar_vbox.append(&nav_list);

        let pinned_hdr = gtk4::Label::new(Some("Pinned"));
        pinned_hdr.add_css_class("caption");
        pinned_hdr.add_css_class("dim-label");
        pinned_hdr.set_halign(gtk4::Align::Start);
        pinned_hdr.set_margin_start(Space::SM);
        pinned_hdr.set_margin_top(Space::SM);
        sidebar_vbox.append(&pinned_hdr);

        let pinned_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
        sidebar_vbox.append(&pinned_box);

        let sidebar_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        sidebar_scroll.set_child(Some(&sidebar_vbox));

        sidebar_toolbar.set_content(Some(&sidebar_scroll));
        let sidebar_page = adw::NavigationPage::builder()
            .title(app_paths::APP_NAME)
            .child(&sidebar_toolbar)
            .build();
        split.set_sidebar(Some(&sidebar_page));

        // Content pane
        let content_toolbar = adw::ToolbarView::new();
        let content_header = adw::HeaderBar::new();

        // Sidebar drawer toggle button (automatically shown when narrow breakpoint collapses sidebar)
        let sidebar_toggle_btn = gtk4::Button::from_icon_name("sidebar-show-symbolic");
        sidebar_toggle_btn.set_action_name(Some("win.toggle-sidebar"));
        sidebar_toggle_btn.set_tooltip_text(Some("Show spaces & views (F9)"));
        sidebar_toggle_btn.set_visible(false);
        content_header.pack_start(&sidebar_toggle_btn);

        let help_btn = gtk4::Button::from_icon_name("preferences-desktop-keyboard-shortcuts-symbolic");
        help_btn.set_action_name(Some("win.shortcuts"));
        help_btn.set_tooltip_text(Some("Keyboard shortcuts (F1 / Ctrl+?)"));
        content_header.pack_end(&help_btn);

        content_toolbar.add_top_bar(&content_header);

        let content_stack = gtk4::Stack::new();
        content_stack.set_hexpand(true);
        content_stack.set_vexpand(true);

        let workspace_page = WorkspacePage::new(model.clone());
        let settings_page = SettingsPage::new(model.clone());
        content_stack.add_named(&workspace_page.split, Some("workspace"));
        content_stack.add_named(&settings_page.root, Some("settings"));
        content_stack.set_visible_child_name("workspace");

        content_toolbar.set_content(Some(&content_stack));

        let content_nav_page = adw::NavigationPage::builder()
            .title(format!("{} › {}", model.current_space().name, model.page().title()))
            .child(&content_toolbar)
            .build();
        split.set_content(Some(&content_nav_page));
        split.set_show_content(true);

        // Responsive Breakpoint 1 (<= 1140sp): collapse right Task Inspector into a slide-over overlay!
        if let Some(cond_med) = adw::BreakpointCondition::parse("max-width: 1140sp").ok() {
            let bp_med = adw::Breakpoint::new(cond_med);
            let insp_split = workspace_page.split.clone();
            let model_med = model.clone();
            bp_med.connect_apply(move |_| {
                insp_split.set_collapsed(true);
                model_med.set_inspector_visible(false);
            });
            let insp_split_un = workspace_page.split.clone();
            bp_med.connect_unapply(move |_| {
                insp_split_un.set_collapsed(false);
            });
            window.add_breakpoint(bp_med);
        }

        // Responsive Breakpoint 2 (<= 780sp): collapse left Space Sidebar into drawer + show toggle icon!
        if let Some(cond_narrow) = adw::BreakpointCondition::parse("max-width: 780sp").ok() {
            let bp_narrow = adw::Breakpoint::new(cond_narrow);
            let nav_split = split.clone();
            let insp_split = workspace_page.split.clone();
            let sb_btn = sidebar_toggle_btn.clone();
            let model_nar = model.clone();
            bp_narrow.connect_apply(move |_| {
                nav_split.set_collapsed(true);
                nav_split.set_show_content(true);
                insp_split.set_collapsed(true);
                model_nar.set_inspector_visible(false);
                sb_btn.set_visible(true);
            });
            let nav_split_un = split.clone();
            let sb_btn_un = sidebar_toggle_btn.clone();
            bp_narrow.connect_unapply(move |_| {
                nav_split_un.set_collapsed(false);
                sb_btn_un.set_visible(false);
            });
            window.add_breakpoint(bp_narrow);
        }

        let root_overlay = gtk4::Overlay::new();
        root_overlay.set_child(Some(&split));
        let grid_layer = grid::build_overlay(&root_overlay);
        root_overlay.add_overlay(&grid_layer);
        root_overlay.set_measure_overlay(&grid_layer, false);

        window.set_content(Some(&root_overlay));
        gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);

        let syncing = Rc::new(Cell::new(false));

        {
            let model = model.clone();
            let syncing = syncing.clone();
            let split_c = split.clone();
            space_dd.connect_selected_notify(move |dd| {
                if syncing.get() {
                    return;
                }
                model.set_space_index(dd.selected() as usize);
                split_c.set_show_content(true);
            });
        }

        {
            let model = model.clone();
            let syncing = syncing.clone();
            let split_c = split.clone();
            nav_list.connect_row_selected(move |_, row| {
                if syncing.get() {
                    return;
                }
                if let Some(r) = row
                    && let Some(page) = SidebarPage::from_id(&r.widget_name())
                {
                    model.set_page(page);
                    split_c.set_show_content(true);
                }
            });
        }

        let sync_chrome = {
            let content_stack = content_stack.clone();
            let content_nav_page = content_nav_page.clone();
            let nav_list = nav_list.clone();
            let space_dd = space_dd.clone();
            let pinned_box = pinned_box.clone();
            let split_c = split.clone();
            let model_ref = model.clone();
            let syncing = syncing.clone();

            move || {
                syncing.set(true);
                let page = model_ref.page();
                let sp = model_ref.current_space();
                content_nav_page.set_title(&format!("{} › {}", sp.name, page.title()));

                match page {
                    SidebarPage::Settings => content_stack.set_visible_child_name("settings"),
                    _ => content_stack.set_visible_child_name("workspace"),
                }
                let page_idx = SidebarPage::ALL_PAGES
                    .iter()
                    .position(|p| *p == page)
                    .unwrap_or(1) as i32;
                if let Some(r) = nav_list.row_at_index(page_idx) {
                    nav_list.select_row(Some(&r));
                }

                let spaces = model_ref.spaces();
                if let Some(si) = spaces.iter().position(|s| s.id == sp.id) {
                    space_dd.set_selected(si as u32);
                }

                while let Some(c) = pinned_box.first_child() {
                    pinned_box.remove(&c);
                }
                for pin in model_ref.pinned_items().into_iter().take(5) {
                    let btn = gtk4::Button::new();
                    btn.add_css_class("flat");
                    let h = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
                    let k = gtk4::Label::new(Some(&pin.key));
                    k.add_css_class("ob-key");
                    let t = gtk4::Label::new(Some(&pin.title));
                    t.set_halign(gtk4::Align::Start);
                    t.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    t.set_hexpand(true);
                    h.append(&k);
                    h.append(&t);
                    btn.set_child(Some(&h));
                    let m = model_ref.clone();
                    let sp_id = pin.space_id.clone();
                    let it_id = pin.id.clone();
                    let sc = split_c.clone();
                    btn.connect_clicked(move |_| {
                        m.open_item(&sp_id, &it_id);
                        sc.set_show_content(true);
                    });
                    pinned_box.append(&btn);
                }

                syncing.set(false);
            }
        };

        sync_chrome();
        model.subscribe(sync_chrome);

        let this = Self {
            window: window.clone(),
            root_overlay,
            grid_layer,
            content_stack,
            model: model.clone(),
        };
        this.install_actions(app, split);
        this
    }

    fn install_actions(&self, app: &adw::Application, nav_split: adw::NavigationSplitView) {
        let add_win_action = |name: &str, accels: &[&str], f: Box<dyn Fn()>| {
            let act = gio::SimpleAction::new(name, None);
            act.connect_activate(move |_, _| f());
            self.window.add_action(&act);
            app.set_accels_for_action(&format!("win.{name}"), accels);
        };

        {
            let ns = nav_split;
            add_win_action(
                "toggle-sidebar",
                &["F9"],
                Box::new(move || ns.set_show_content(!ns.shows_content())),
            );
        }
        {
            let m = self.model.clone();
            add_win_action("new-item", &["<Control>n"], Box::new(move || { let _ = m.add_item("New work item"); }));
        }
        {
            let m = self.model.clone();
            let w = self.window.clone();
            add_win_action("command-bar", &["<Control>k"], Box::new(move || present_command_bar(&w, m.clone())));
        }
        {
            let m = self.model.clone();
            let w = self.window.clone();
            add_win_action("ai-architect", &["<Control><Shift>g"], Box::new(move || present_ai_architect(&w, m.clone())));
        }
        {
            let m = self.model.clone();
            add_win_action("ai-expand", &["<Control><Shift>e"], Box::new(move || { let _ = m.ai_expand_selected(); }));
        }
        {
            let m = self.model.clone();
            add_win_action("ai-draft-doc", &["<Control><Shift>d"], Box::new(move || { let _ = m.ai_draft_selected_doc(); }));
        }
        {
            let m = self.model.clone();
            add_win_action("ai-branch-mindmap", &["<Control><Shift>b"], Box::new(move || { let _ = m.ai_branch_selected_mind_node(); }));
        }
        {
            let m = self.model.clone();
            add_win_action("toggle-inspector", &["<Control>o"], Box::new(move || m.toggle_inspector()));
        }
        {
            let m = self.model.clone();
            add_win_action("move-prev", &["<Control>bracketleft"], Box::new(move || { let _ = m.move_selected(MoveDir::Prev); }));
        }
        {
            let m = self.model.clone();
            add_win_action("move-next", &["<Control>bracketright"], Box::new(move || { let _ = m.move_selected(MoveDir::Next); }));
        }
        {
            let m = self.model.clone();
            add_win_action("mark-done", &["<Control>Return"], Box::new(move || { let _ = m.move_selected(MoveDir::Done); }));
        }
        {
            let m = self.model.clone();
            add_win_action("toggle-pin", &["<Control>d"], Box::new(move || { let _ = m.toggle_pin_selected(); }));
        }
        {
            let m = self.model.clone();
            add_win_action("toggle-archive", &["<Control><Shift>a"], Box::new(move || { let _ = m.toggle_archive_selected(); }));
        }
        for idx in 0..3 {
            let m = self.model.clone();
            let name = format!("space-{}", idx + 1);
            let accel = format!("<Control>{}", idx + 1);
            add_win_action(&name, &[&accel], Box::new(move || m.set_space_index(idx)));
        }
        {
            let m = self.model.clone();
            add_win_action("settings", &["<Control>comma"], Box::new(move || m.set_page(SidebarPage::Settings)));
        }
        {
            let w = self.window.clone();
            add_win_action(
                "shortcuts",
                &["F1", "<Control>question"],
                Box::new(move || {
                    let dialog = adw::AlertDialog::builder()
                        .heading("Keyboard shortcuts")
                        .body(
                            "Ctrl+Shift+G — ✨ AI Architect (goal-to-board)\n\
                             Ctrl+Shift+E — ✨ AI Subtask & Spec Expander\n\
                             Ctrl+Shift+D — ✨ AI Draft Knowledgebase Page\n\
                             Ctrl+Shift+B — ✨ AI Brainstorm Mindmap Branches\n\
                             Ctrl+K — Global command bar (Tasks & Wiki Docs)\n\
                             Ctrl+N — Add work item\n\
                             Ctrl+O — Toggle task inspector\n\
                             F9 — Toggle Space sidebar on narrow windows\n\
                             Ctrl+[ / Ctrl+] — Move item left / right lane\n\
                             Ctrl+Enter — Mark item Done\n\
                             Ctrl+D — Pin or unpin item\n\
                             Ctrl+Shift+A — Archive or restore item\n\
                             Ctrl+1 / 2 / 3 — Switch Spaces\n\
                             Ctrl+, — Open Settings\n\
                             Ctrl+Q — Quit",
                        )
                        .default_response("close")
                        .close_response("close")
                        .build();
                    dialog.add_response("close", "Close");
                    dialog.present(Some(&w));
                }),
            );
        }

        let quit_action = gio::SimpleAction::new("quit", None);
        {
            let app_clone = app.clone();
            quit_action.connect_activate(move |_, _| app_clone.quit());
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
