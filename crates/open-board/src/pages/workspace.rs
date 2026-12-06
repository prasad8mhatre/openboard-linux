use crate::model::{AppModel, SidebarPage};
use crate::pages::inspector::TaskInspector;
use crate::ui::grid;
use crate::ui::space::Space;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use open_board_core::{Lane, WorkItem};

/// Center workspace hosting Overview, 4-lane Kanban Board, List, Modules, Archive,
/// plus the collapsible right Task Inspector.
pub struct WorkspacePage {
    pub root: gtk4::Box,
}

impl WorkspacePage {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        grid::mark_area(&root, "workspace_page", Space::PAGE_MARGIN);

        let column = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        column.set_margin_start(Space::PAGE_MARGIN);
        column.set_margin_end(Space::PAGE_MARGIN);
        column.set_margin_top(Space::XL);
        column.set_margin_bottom(Space::XL);
        column.set_hexpand(true);
        column.set_vexpand(true);
        root.append(&column);

        // Header row: breadcrumb title + count pill + filter + primary CTA
        let header_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        header_row.set_valign(gtk4::Align::Center);
        grid::mark_probe(&header_row, "header", "workspace_page", "lead");

        let title_label = gtk4::Label::new(Some("Board"));
        title_label.add_css_class("title-1");
        title_label.set_halign(gtk4::Align::Start);
        header_row.append(&title_label);

        let count_pill = gtk4::Label::new(Some("0"));
        count_pill.add_css_class("bala-pill");
        count_pill.set_valign(gtk4::Align::Center);
        header_row.append(&count_pill);

        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header_row.append(&spacer);

        let search_entry = gtk4::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Filter space…"));
        search_entry.set_width_request(200);
        header_row.append(&search_entry);

        let cmd_btn = gtk4::Button::from_icon_name("system-search-symbolic");
        cmd_btn.set_action_name(Some("win.command-bar"));
        cmd_btn.set_tooltip_text(Some("Command bar (Ctrl+K)"));
        header_row.append(&cmd_btn);

        let inspector_btn = gtk4::Button::from_icon_name("sidebar-show-right-symbolic");
        inspector_btn.set_action_name(Some("win.toggle-inspector"));
        inspector_btn.set_tooltip_text(Some("Toggle task panel (Ctrl+O)"));
        header_row.append(&inspector_btn);

        let add_btn = gtk4::Button::with_label("Add work item");
        add_btn.add_css_class("suggested-action");
        add_btn.set_action_name(Some("win.new-item"));
        add_btn.set_tooltip_text(Some("Add work item (Ctrl+N)"));
        header_row.append(&add_btn);

        column.append(&header_row);

        // Body row: active view + collapsible Task Inspector
        let body_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::LG);
        body_row.set_hexpand(true);
        body_row.set_vexpand(true);
        grid::mark_probe(&body_row, "body", "workspace_page", "lead");
        column.append(&body_row);

        let view_stack = gtk4::Stack::new();
        view_stack.set_hexpand(true);
        view_stack.set_vexpand(true);
        body_row.append(&view_stack);

        // 1. Overview view
        let overview_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let overview_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        overview_scroll.set_child(Some(&overview_box));
        view_stack.add_named(&overview_scroll, Some("overview"));

        // 2. Board (4-lane Kanban)
        let board_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        board_row.set_homogeneous(true);
        board_row.set_hexpand(true);
        board_row.set_vexpand(true);
        view_stack.add_named(&board_row, Some("board"));

        // 3. List view
        let list_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let list_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        list_scroll.set_child(Some(&list_box));
        view_stack.add_named(&list_scroll, Some("list"));

        // 4. Modules view
        let modules_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let modules_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        modules_scroll.set_child(Some(&modules_box));
        view_stack.add_named(&modules_scroll, Some("modules"));

        // 5. Archive view
        let archive_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let archive_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        archive_scroll.set_child(Some(&archive_box));
        view_stack.add_named(&archive_scroll, Some("archive"));

        // Right inspector panel
        let inspector = TaskInspector::new(model.clone());
        body_row.append(&inspector.root);

        {
            let model = model.clone();
            search_entry.connect_search_changed(move |e| {
                model.set_search_query(&e.text());
            });
        }

        let refresh = {
            let model = model.clone();
            let title_label = title_label.clone();
            let count_pill = count_pill.clone();
            let view_stack = view_stack.clone();
            let overview_box = overview_box.clone();
            let board_row = board_row.clone();
            let list_box = list_box.clone();
            let modules_box = modules_box.clone();
            let archive_box = archive_box.clone();

            move || {
                let page = model.page();
                title_label.set_label(page.title());
                let visible = model.visible_items();
                count_pill.set_label(&visible.len().to_string());
                let sel_id = model.selection().map(|i| i.id);

                match page {
                    SidebarPage::Overview => {
                        view_stack.set_visible_child_name("overview");
                        rebuild_overview(&overview_box, &model);
                    }
                    SidebarPage::Board => {
                        view_stack.set_visible_child_name("board");
                        rebuild_board(&board_row, &model, sel_id.as_deref());
                    }
                    SidebarPage::List => {
                        view_stack.set_visible_child_name("list");
                        rebuild_list(&list_box, &model, &visible, sel_id.as_deref());
                    }
                    SidebarPage::Modules => {
                        view_stack.set_visible_child_name("modules");
                        rebuild_modules(&modules_box, &model);
                    }
                    SidebarPage::Archive => {
                        view_stack.set_visible_child_name("archive");
                        rebuild_archive(&archive_box, &model, &visible);
                    }
                    SidebarPage::Settings => {}
                }
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { root }
    }
}

fn clear_box(b: &gtk4::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

fn rebuild_overview(container: &gtk4::Box, model: &AppModel) {
    clear_box(container);
    let stats = model.stats();
    let metrics_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
    metrics_row.set_homogeneous(true);

    for (label, value, sub) in [
        ("Active items", stats.active.to_string(), model.current_space().name),
        ("In progress", stats.by_lane[2].to_string(), "Currently underway".into()),
        ("Completed", format!("{}%", stats.done_pct), format!("{} done", stats.by_lane[3])),
        ("Archived", stats.archived.to_string(), "History preserved".into()),
    ] {
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
        card.add_css_class("bala-card");
        let inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
        inner.set_margin_start(Space::CARD_PADDING);
        inner.set_margin_end(Space::CARD_PADDING);
        inner.set_margin_top(Space::CARD_PADDING);
        inner.set_margin_bottom(Space::CARD_PADDING);
        let top = gtk4::Label::new(Some(label));
        top.add_css_class("dim-label");
        top.set_halign(gtk4::Align::Start);
        let num = gtk4::Label::new(Some(&value));
        num.add_css_class("ob-metric");
        num.set_halign(gtk4::Align::Start);
        let foot = gtk4::Label::new(Some(&sub));
        foot.add_css_class("caption");
        foot.add_css_class("dim-label");
        foot.set_halign(gtk4::Align::Start);
        inner.append(&top);
        inner.append(&num);
        inner.append(&foot);
        card.append(&inner);
        metrics_row.append(&card);
    }
    container.append(&metrics_row);

    // Recent audit activity card
    let act_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    act_card.add_css_class("bala-card");
    let act_inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    act_inner.set_margin_start(Space::CARD_PADDING);
    act_inner.set_margin_end(Space::CARD_PADDING);
    act_inner.set_margin_top(Space::CARD_PADDING);
    act_inner.set_margin_bottom(Space::CARD_PADDING);

    let act_heading = gtk4::Label::new(Some("Recent activity"));
    act_heading.add_css_class("heading");
    act_heading.set_halign(gtk4::Align::Start);
    act_inner.append(&act_heading);

    for (key, ev) in model.recent_activity(8) {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        let k = gtk4::Label::new(Some(&key));
        k.add_css_class("ob-key");
        let actor = gtk4::Label::new(Some(&ev.actor));
        actor.add_css_class("bala-pill");
        let msg = gtk4::Label::new(Some(&ev.summary));
        msg.set_halign(gtk4::Align::Start);
        msg.set_hexpand(true);
        msg.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&k);
        row.append(&actor);
        row.append(&msg);
        act_inner.append(&row);
    }
    act_card.append(&act_inner);
    container.append(&act_card);
}

fn rebuild_board(board_row: &gtk4::Box, model: &AppModel, sel_id: Option<&str>) {
    clear_box(board_row);
    for lane in Lane::ALL {
        let lane_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        lane_card.add_css_class("bala-card");
        lane_card.set_vexpand(true);

        let items = model.lane_items(lane);

        let lane_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        lane_hdr.set_margin_start(Space::MD);
        lane_hdr.set_margin_end(Space::MD);
        lane_hdr.set_margin_top(Space::MD);
        let title = gtk4::Label::new(Some(lane.title()));
        title.add_css_class("heading");
        title.set_halign(gtk4::Align::Start);
        title.set_hexpand(true);
        let cnt = gtk4::Label::new(Some(&items.len().to_string()));
        cnt.add_css_class("bala-pill");
        lane_hdr.append(&title);
        lane_hdr.append(&cnt);
        lane_card.append(&lane_hdr);

        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let cards_col = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        cards_col.set_margin_start(Space::SM);
        cards_col.set_margin_end(Space::SM);
        cards_col.set_margin_bottom(Space::SM);
        scroll.set_child(Some(&cards_col));
        lane_card.append(&scroll);

        for item in &items {
            cards_col.append(&build_kanban_card(model, item, sel_id == Some(item.id.as_str())));
        }
        board_row.append(&lane_card);
    }
}

fn build_kanban_card(model: &AppModel, item: &WorkItem, selected: bool) -> gtk4::Button {
    let btn = gtk4::Button::new();
    btn.add_css_class("flat");
    btn.add_css_class("bala-card");
    if selected {
        btn.add_css_class("ob-selected");
    }

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
    vbox.set_margin_start(Space::SM);
    vbox.set_margin_end(Space::SM);
    vbox.set_margin_top(Space::SM);
    vbox.set_margin_bottom(Space::SM);

    let top = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
    let key = gtk4::Label::new(Some(&item.key));
    key.add_css_class("ob-key");
    key.set_halign(gtk4::Align::Start);
    key.set_hexpand(true);
    let kind = gtk4::Label::new(Some(item.kind.badge()));
    kind.add_css_class("bala-pill");
    top.append(&key);
    top.append(&kind);
    vbox.append(&top);

    let title = gtk4::Label::new(Some(&item.title));
    title.set_halign(gtk4::Align::Start);
    title.set_wrap(true);
    title.set_xalign(0.0);
    vbox.append(&title);

    let meta = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
    let prio = gtk4::Label::new(Some(item.priority.bars()));
    prio.add_css_class("caption");
    prio.add_css_class("dim-label");
    meta.append(&prio);

    if !item.module.is_empty() {
        let m = gtk4::Label::new(Some(&item.module));
        m.add_css_class("bala-pill");
        meta.append(&m);
    }
    vbox.append(&meta);

    btn.set_child(Some(&vbox));
    let model = model.clone();
    let id = item.id.clone();
    btn.connect_clicked(move |_| {
        model.select(Some(id.clone()));
    });
    btn
}

fn rebuild_list(container: &gtk4::Box, model: &AppModel, items: &[WorkItem], sel_id: Option<&str>) {
    clear_box(container);
    if items.is_empty() {
        let empty = adw::StatusPage::builder()
            .icon_name("view-list-symbolic")
            .title("No matching work items")
            .description("Clear the filter or press Ctrl+N to add a work item.")
            .build();
        container.append(&empty);
        return;
    }

    for item in items {
        let btn = gtk4::Button::new();
        btn.add_css_class("flat");
        btn.add_css_class("bala-card");
        if sel_id == Some(item.id.as_str()) {
            btn.add_css_class("ob-selected");
        }
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        row.set_margin_start(Space::MD);
        row.set_margin_end(Space::MD);
        row.set_margin_top(Space::SM);
        row.set_margin_bottom(Space::SM);

        let key = gtk4::Label::new(Some(&item.key));
        key.add_css_class("ob-key");
        let kind = gtk4::Label::new(Some(item.kind.badge()));
        kind.add_css_class("bala-pill");
        let title = gtk4::Label::new(Some(&item.title));
        title.set_halign(gtk4::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let lane = gtk4::Label::new(Some(item.status.title()));
        lane.add_css_class("dim-label");

        row.append(&key);
        row.append(&kind);
        row.append(&title);
        row.append(&lane);
        btn.set_child(Some(&row));

        let model = model.clone();
        let id = item.id.clone();
        btn.connect_clicked(move |_| model.select(Some(id.clone())));
        container.append(&btn);
    }
}

fn rebuild_modules(container: &gtk4::Box, model: &AppModel) {
    clear_box(container);
    for (name, total, done) in model.modules() {
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        card.add_css_class("bala-card");
        let inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        inner.set_margin_start(Space::CARD_PADDING);
        inner.set_margin_end(Space::CARD_PADDING);
        inner.set_margin_top(Space::CARD_PADDING);
        inner.set_margin_bottom(Space::CARD_PADDING);

        let top = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        let lbl = gtk4::Label::new(Some(&name));
        lbl.add_css_class("heading");
        lbl.set_halign(gtk4::Align::Start);
        lbl.set_hexpand(true);
        let pct = if total == 0 { 0 } else { (done * 100) / total };
        let stat = gtk4::Label::new(Some(&format!("{done}/{total} done ({pct}%)")));
        stat.add_css_class("dim-label");
        top.append(&lbl);
        top.append(&stat);

        let bar = gtk4::ProgressBar::new();
        bar.set_fraction(if total == 0 { 0.0 } else { done as f64 / total as f64 });

        inner.append(&top);
        inner.append(&bar);
        card.append(&inner);
        container.append(&card);
    }
}

fn rebuild_archive(container: &gtk4::Box, model: &AppModel, items: &[WorkItem]) {
    clear_box(container);
    if items.is_empty() {
        let empty = adw::StatusPage::builder()
            .icon_name("folder-symbolic")
            .title("Archive is empty")
            .description("Archived items stay here with their full audit history.")
            .build();
        container.append(&empty);
        return;
    }

    for item in items {
        let card = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        card.add_css_class("bala-card");
        let inner = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        inner.set_margin_start(Space::MD);
        inner.set_margin_end(Space::MD);
        inner.set_margin_top(Space::SM);
        inner.set_margin_bottom(Space::SM);
        inner.set_hexpand(true);

        let key = gtk4::Label::new(Some(&item.key));
        key.add_css_class("ob-key");
        let title = gtk4::Label::new(Some(&item.title));
        title.set_halign(gtk4::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let restore_btn = gtk4::Button::with_label("Restore");
        restore_btn.add_css_class("suggested-action");
        let model_c = model.clone();
        let id = item.id.clone();
        restore_btn.connect_clicked(move |_| {
            let _ = model_c.restore(&id);
        });

        inner.append(&key);
        inner.append(&title);
        inner.append(&restore_btn);
        card.append(&inner);
        container.append(&card);
    }
}

/// Global Command Bar (`Ctrl+K`) searching across all Spaces out of order.
pub fn present_command_bar(parent: &adw::ApplicationWindow, model: AppModel) {
    let dialog = adw::Dialog::builder()
        .title("Command bar")
        .content_width(520)
        .content_height(400)
        .build();

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
    vbox.set_margin_start(Space::LG);
    vbox.set_margin_end(Space::LG);
    vbox.set_margin_top(Space::LG);
    vbox.set_margin_bottom(Space::LG);

    let entry = gtk4::SearchEntry::new();
    entry.set_placeholder_text(Some("Search every Space by key, title, module, or label…"));
    vbox.append(&entry);

    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .vexpand(true)
        .build();
    let results = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
    scroll.set_child(Some(&results));
    vbox.append(&scroll);

    let populate = {
        let model = model.clone();
        let results = results.clone();
        let dialog = dialog.clone();
        move |query: &str| {
            clear_box(&results);
            for (sp, it) in model.search_all(query, 20) {
                let btn = gtk4::Button::new();
                btn.add_css_class("flat");
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
                let sp_lbl = gtk4::Label::new(Some(&sp.prefix));
                sp_lbl.add_css_class("bala-pill");
                let key_lbl = gtk4::Label::new(Some(&it.key));
                key_lbl.add_css_class("ob-key");
                let title_lbl = gtk4::Label::new(Some(&it.title));
                title_lbl.set_halign(gtk4::Align::Start);
                title_lbl.set_hexpand(true);
                title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                row.append(&sp_lbl);
                row.append(&key_lbl);
                row.append(&title_lbl);
                btn.set_child(Some(&row));

                let model_c = model.clone();
                let dialog_c = dialog.clone();
                let sp_id = sp.id.clone();
                let it_id = it.id.clone();
                btn.connect_clicked(move |_| {
                    model_c.open_item(&sp_id, &it_id);
                    dialog_c.close();
                });
                results.append(&btn);
            }
        }
    };

    populate("");
    entry.connect_search_changed(move |e| populate(&e.text()));

    dialog.set_child(Some(&vbox));
    dialog.present(Some(parent));
    entry.grab_focus();
}
