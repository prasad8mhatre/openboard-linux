use crate::model::{AppModel, SidebarPage};
use crate::pages::inspector::TaskInspector;
use crate::pages::knowledge_page::KnowledgePage;
use crate::pages::mindmap_page::MindmapPage;
use crate::ui::grid;
use crate::ui::space::Space;
use gtk4::gdk::prelude::DisplayExt;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use open_board_core::{Lane, WorkItem};
use std::cell::Cell;
use std::rc::Rc;

/// Responsive center workspace wrapped in `adw::OverlaySplitView` so the right-hand
/// Task Inspector docks inline on wide screens and slides over as an overlay drawer
/// on narrow Hyprland splits.
pub struct WorkspacePage {
    pub split: adw::OverlaySplitView,
}

impl WorkspacePage {
    pub fn new(model: AppModel) -> Self {
        let split = adw::OverlaySplitView::new();
        split.set_sidebar_position(gtk4::PackType::End);
        split.set_min_sidebar_width(272.0);
        split.set_max_sidebar_width(f64::from(Space::INSPECTOR_WIDTH));
        split.set_show_sidebar(model.inspector_visible());

        let inspector = TaskInspector::new(model.clone());
        inspector.root.set_margin_start(Space::SM);
        inspector.root.set_margin_end(Space::MD);
        inspector.root.set_margin_top(Space::MD);
        inspector.root.set_margin_bottom(Space::MD);
        split.set_sidebar(Some(&inspector.root));

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        grid::mark_area(&root, "workspace_page", Space::PAGE_MARGIN);
        split.set_content(Some(&root));

        let column = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        column.set_margin_start(Space::PAGE_MARGIN);
        column.set_margin_end(Space::PAGE_MARGIN);
        column.set_margin_top(Space::LG);
        column.set_margin_bottom(Space::LG);
        column.set_hexpand(true);
        column.set_vexpand(true);
        root.append(&column);

        // Compact, fluid header row (fits cleanly down to 360 px width!)
        let header_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        header_row.set_valign(gtk4::Align::Center);
        grid::mark_probe(&header_row, "header", "workspace_page", "lead");

        let title_label = gtk4::Label::new(Some("Board"));
        title_label.add_css_class("title-2");
        title_label.set_halign(gtk4::Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        header_row.append(&title_label);

        let count_pill = gtk4::Label::new(Some("0"));
        count_pill.add_css_class("bala-pill");
        count_pill.set_valign(gtk4::Align::Center);
        header_row.append(&count_pill);

        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header_row.append(&spacer);

        let search_entry = gtk4::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Filter…"));
        search_entry.set_width_chars(8);
        search_entry.set_max_width_chars(16);
        header_row.append(&search_entry);

        let ai_btn = gtk4::Button::with_label("✨ AI");
        ai_btn.set_action_name(Some("win.ai-architect"));
        ai_btn.set_tooltip_text(Some("AI Architect: generate project board (Ctrl+Shift+G)"));
        header_row.append(&ai_btn);

        let cmd_btn = gtk4::Button::from_icon_name("system-search-symbolic");
        cmd_btn.set_action_name(Some("win.command-bar"));
        cmd_btn.set_tooltip_text(Some("Command bar (Ctrl+K)"));
        header_row.append(&cmd_btn);

        let inspector_btn = gtk4::Button::from_icon_name("sidebar-show-right-symbolic");
        inspector_btn.set_action_name(Some("win.toggle-inspector"));
        inspector_btn.set_tooltip_text(Some("Toggle task panel (Ctrl+O)"));
        header_row.append(&inspector_btn);

        let add_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        add_btn.add_css_class("suggested-action");
        add_btn.set_action_name(Some("win.new-item"));
        add_btn.set_tooltip_text(Some("Add work item (Ctrl+N)"));
        header_row.append(&add_btn);

        column.append(&header_row);

        let view_stack = gtk4::Stack::new();
        view_stack.set_hhomogeneous(false);
        view_stack.set_vhomogeneous(false);
        view_stack.set_hexpand(true);
        view_stack.set_vexpand(true);
        grid::mark_probe(&view_stack, "body", "workspace_page", "lead");
        column.append(&view_stack);

        // 1. Overview
        let overview_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let overview_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        overview_scroll.set_child(Some(&overview_box));
        view_stack.add_named(&overview_scroll, Some("overview"));

        // 2. Board: Horizontally scrollable on narrow splits, full-bleed 4 columns on wide screens!
        let board_outer = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .hexpand(true)
            .vexpand(true)
            .build();
        let board_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        board_row.set_hexpand(true);
        board_row.set_vexpand(true);
        board_outer.set_child(Some(&board_row));
        view_stack.add_named(&board_outer, Some("board"));

        // 3. List
        let list_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let list_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        list_scroll.set_child(Some(&list_box));
        view_stack.add_named(&list_scroll, Some("list"));

        // 4. Knowledgebase (Notion + Obsidian Wiki)
        let knowledge_page = KnowledgePage::new(model.clone());
        view_stack.add_named(&knowledge_page.root, Some("knowledge"));

        // 5. Interactive Visual Mindmap & Knowledge Graph
        let mindmap_page = MindmapPage::new(model.clone());
        view_stack.add_named(&mindmap_page.root, Some("mindmap"));

        // 6. Modules
        let modules_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let modules_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        modules_scroll.set_child(Some(&modules_box));
        view_stack.add_named(&modules_scroll, Some("modules"));

        // 5. AI Copilot (Standup, Bottleneck Radar & Goal Planner)
        let copilot_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let copilot_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        copilot_scroll.set_child(Some(&copilot_box));
        view_stack.add_named(&copilot_scroll, Some("copilot"));

        // 6. Archive
        let archive_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let archive_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        archive_scroll.set_child(Some(&archive_box));
        view_stack.add_named(&archive_scroll, Some("archive"));

        {
            let model = model.clone();
            search_entry.connect_search_changed(move |e| {
                model.set_search_query(&e.text());
            });
        }

        let syncing = Rc::new(Cell::new(false));
        {
            let model = model.clone();
            let syncing = syncing.clone();
            split.connect_show_sidebar_notify(move |s| {
                if !syncing.get() {
                    model.set_inspector_visible(s.shows_sidebar());
                }
            });
        }

        let refresh = {
            let model = model.clone();
            let split = split.clone();
            let syncing = syncing.clone();
            let title_label = title_label.clone();
            let count_pill = count_pill.clone();
            let view_stack = view_stack.clone();
            let overview_box = overview_box.clone();
            let board_row = board_row.clone();
            let list_box = list_box.clone();
            let modules_box = modules_box.clone();
            let copilot_box = copilot_box.clone();
            let archive_box = archive_box.clone();

            move || {
                syncing.set(true);
                split.set_show_sidebar(model.inspector_visible());
                let page = model.page();
                title_label.set_label(page.title());
                let visible = model.visible_items();
                let badge_num = match page {
                    SidebarPage::Knowledge => model.docs().len(),
                    SidebarPage::Mindmap => model.mind_nodes().len(),
                    _ => visible.len(),
                };
                count_pill.set_label(&badge_num.to_string());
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
                    SidebarPage::Knowledge => {
                        view_stack.set_visible_child_name("knowledge");
                    }
                    SidebarPage::Mindmap => {
                        view_stack.set_visible_child_name("mindmap");
                    }
                    SidebarPage::Modules => {
                        view_stack.set_visible_child_name("modules");
                        rebuild_modules(&modules_box, &model);
                    }
                    SidebarPage::Copilot => {
                        view_stack.set_visible_child_name("copilot");
                        rebuild_copilot(&copilot_box, &model);
                    }
                    SidebarPage::Archive => {
                        view_stack.set_visible_child_name("archive");
                        rebuild_archive(&archive_box, &model, &visible);
                    }
                    SidebarPage::Settings => {}
                }
                syncing.set(false);
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { split }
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
    let report = model.standup_report();

    // Responsive FlowBox for the 4 metric tiles so narrow windows wrap cleanly into 2x2!
    let metrics_flow = gtk4::FlowBox::new();
    metrics_flow.set_selection_mode(gtk4::SelectionMode::None);
    metrics_flow.set_homogeneous(true);
    metrics_flow.set_min_children_per_line(2);
    metrics_flow.set_max_children_per_line(4);
    metrics_flow.set_column_spacing(Space::MD as u32);
    metrics_flow.set_row_spacing(Space::MD as u32);

    for (label, value, sub) in [
        ("Active items", stats.active.to_string(), model.current_space().name),
        ("In progress", stats.by_lane[2].to_string(), "Currently underway".into()),
        ("Completed", format!("{}%", stats.done_pct), format!("{} done", stats.by_lane[3])),
        ("Space health", format!("{}/100", report.health_score), "AI Radar score".into()),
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
        foot.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        inner.append(&top);
        inner.append(&num);
        inner.append(&foot);
        card.append(&inner);
        metrics_flow.insert(&card, -1);
    }
    container.append(&metrics_flow);

    // AI Next Best Action banner on Overview
    let ai_banner = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
    ai_banner.add_css_class("ob-ai-hero");
    let ai_inner = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
    ai_inner.set_margin_start(Space::CARD_PADDING);
    ai_inner.set_margin_end(Space::CARD_PADDING);
    ai_inner.set_margin_top(Space::MD);
    ai_inner.set_margin_bottom(Space::MD);
    ai_inner.set_hexpand(true);

    let badge = gtk4::Label::new(Some("✨ NEXT BEST"));
    badge.add_css_class("ob-ai-badge");
    badge.set_valign(gtk4::Align::Center);
    ai_inner.append(&badge);

    let reason = gtk4::Label::new(Some(&report.next_best_reason));
    reason.set_halign(gtk4::Align::Start);
    reason.set_hexpand(true);
    reason.set_wrap(true);
    reason.set_xalign(0.0);
    ai_inner.append(&reason);

    let open_copilot = gtk4::Button::with_label("Open Copilot");
    open_copilot.set_valign(gtk4::Align::Center);
    let m_c = model.clone();
    open_copilot.connect_clicked(move |_| m_c.set_page(SidebarPage::Copilot));
    ai_inner.append(&open_copilot);
    ai_banner.append(&ai_inner);
    container.append(&ai_banner);

    // Recent audit activity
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

    for (key, ev) in model.recent_activity(6) {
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
        lane_card.set_width_request(Space::LANE_MIN_WIDTH);
        lane_card.set_hexpand(true);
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
        model.set_inspector_visible(true);
    });
    btn
}

fn rebuild_list(container: &gtk4::Box, model: &AppModel, items: &[WorkItem], sel_id: Option<&str>) {
    clear_box(container);
    if items.is_empty() {
        let empty = adw::StatusPage::builder()
            .icon_name("view-list-symbolic")
            .title("No matching work items")
            .description("Use ✨ AI (Ctrl+Shift+G) to generate a project board or press Ctrl+N.")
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
        btn.connect_clicked(move |_| {
            model.select(Some(id.clone()));
            model.set_inspector_visible(true);
        });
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

fn rebuild_copilot(container: &gtk4::Box, model: &AppModel) {
    clear_box(container);
    let report = model.standup_report();

    // 1. AI Architect Hero Card (Inline Goal-to-Board Generator)
    let hero = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
    hero.add_css_class("ob-ai-hero");
    let hero_in = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
    hero_in.set_margin_start(Space::CARD_PADDING);
    hero_in.set_margin_end(Space::CARD_PADDING);
    hero_in.set_margin_top(Space::CARD_PADDING);
    hero_in.set_margin_bottom(Space::CARD_PADDING);

    let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
    let badge = gtk4::Label::new(Some("✨ AI ARCHITECT"));
    badge.add_css_class("ob-ai-badge");
    let provider_lbl = gtk4::Label::new(Some(&report.provider));
    provider_lbl.add_css_class("caption");
    provider_lbl.add_css_class("dim-label");
    provider_lbl.set_halign(gtk4::Align::End);
    provider_lbl.set_hexpand(true);
    provider_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    top_row.append(&badge);
    top_row.append(&provider_lbl);
    hero_in.append(&top_row);

    let desc = gtk4::Label::new(Some(
        "Describe any milestone or goal and AI Architect builds structured Kanban tasks, priorities, modules, and Markdown checklists into this Space.",
    ));
    desc.set_wrap(true);
    desc.set_xalign(0.0);
    hero_in.append(&desc);

    let prompt_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
    let goal_entry = gtk4::Entry::new();
    goal_entry.set_placeholder_text(Some("e.g. Ship v0.2 plugin system with offline search…"));
    goal_entry.set_hexpand(true);
    let gen_btn = gtk4::Button::with_label("Generate board");
    gen_btn.add_css_class("suggested-action");
    prompt_row.append(&goal_entry);
    prompt_row.append(&gen_btn);
    hero_in.append(&prompt_row);

    {
        let model = model.clone();
        let goal_entry_c = goal_entry.clone();
        let gen_btn_c = gen_btn.clone();
        gen_btn.connect_clicked(move |_| {
            let goal = goal_entry_c.text().to_string();
            let goal = if goal.trim().is_empty() {
                format!("Deliver next milestone for {}", model.current_space().name)
            } else {
                goal
            };
            gen_btn_c.set_sensitive(false);
            gen_btn_c.set_label("Planning…");
            let model_inner = model.clone();
            let btn_inner = gen_btn_c.clone();
            glib::MainContext::default().spawn_local(async move {
                let (_, planned) = gio::spawn_blocking(move || open_board_core::plan_goal(&goal))
                    .await
                    .unwrap_or_else(|_| ("Offline".into(), Vec::new()));
                btn_inner.set_sensitive(true);
                btn_inner.set_label("Generate board");
                model_inner.apply_ai_plan(&planned);
            });
        });
    }

    hero.append(&hero_in);
    container.append(&hero);

    // 2. Space Health & Bottleneck Radar Card
    let radar = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    radar.add_css_class("bala-card");
    let radar_in = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    radar_in.set_margin_start(Space::CARD_PADDING);
    radar_in.set_margin_end(Space::CARD_PADDING);
    radar_in.set_margin_top(Space::CARD_PADDING);
    radar_in.set_margin_bottom(Space::CARD_PADDING);

    let r_top = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
    let r_title = gtk4::Label::new(Some("Standup & Bottleneck Radar"));
    r_title.add_css_class("heading");
    r_title.set_halign(gtk4::Align::Start);
    r_title.set_hexpand(true);
    let score_pill = gtk4::Label::new(Some(&format!("Health {}/100", report.health_score)));
    score_pill.add_css_class("bala-pill");
    r_top.append(&r_title);
    r_top.append(&score_pill);
    radar_in.append(&r_top);

    let bar = gtk4::ProgressBar::new();
    bar.set_fraction(f64::from(report.health_score) / 100.0);
    radar_in.append(&bar);

    let next_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
    let next_lbl = gtk4::Label::new(Some(&format!("Recommended focus: {}", report.next_best_reason)));
    next_lbl.set_wrap(true);
    next_lbl.set_xalign(0.0);
    next_lbl.set_hexpand(true);
    next_row.append(&next_lbl);

    if let Some(best_key) = report.next_best_key.clone() {
        let focus_btn = gtk4::Button::with_label("Focus item");
        let m_c = model.clone();
        focus_btn.connect_clicked(move |_| {
            m_c.select_by_key(&best_key);
            m_c.set_inspector_visible(true);
        });
        next_row.append(&focus_btn);
    }
    radar_in.append(&next_row);

    for alert in &report.bottlenecks {
        let al = gtk4::Label::new(Some(&format!("• {alert}")));
        al.add_css_class("dim-label");
        al.set_wrap(true);
        al.set_xalign(0.0);
        radar_in.append(&al);
    }
    radar.append(&radar_in);
    container.append(&radar);

    // 3. Copy-ready Daily Standup Markdown Card
    let standup_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    standup_card.add_css_class("bala-card");
    let st_in = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
    st_in.set_margin_start(Space::CARD_PADDING);
    st_in.set_margin_end(Space::CARD_PADDING);
    st_in.set_margin_top(Space::CARD_PADDING);
    st_in.set_margin_bottom(Space::CARD_PADDING);

    let st_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
    let st_title = gtk4::Label::new(Some("Daily standup brief (Markdown)"));
    st_title.add_css_class("heading");
    st_title.set_halign(gtk4::Align::Start);
    st_title.set_hexpand(true);
    let copy_btn = gtk4::Button::with_label("Copy Markdown");
    let md_copy = report.markdown_brief.clone();
    copy_btn.connect_clicked(move |b| {
        if !crate::app_paths::is_test_store()
            && let Some(disp) = gtk4::gdk::Display::default()
        {
            disp.clipboard().set_text(&md_copy);
        }
        b.set_label("Copied ✓");
    });
    st_hdr.append(&st_title);
    st_hdr.append(&copy_btn);
    st_in.append(&st_hdr);

    let md_lbl = gtk4::Label::new(Some(&report.markdown_brief));
    md_lbl.set_selectable(true);
    md_lbl.set_wrap(true);
    md_lbl.set_xalign(0.0);
    md_lbl.add_css_class("monospace");
    st_in.append(&md_lbl);

    standup_card.append(&st_in);
    container.append(&standup_card);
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
        .content_width(480)
        .content_height(380)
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
            for (sp, doc) in model.search_docs_all(query, 8) {
                let btn = gtk4::Button::new();
                btn.add_css_class("flat");
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
                let sp_lbl = gtk4::Label::new(Some(&sp.prefix));
                sp_lbl.add_css_class("bala-pill");
                let kind_lbl = gtk4::Label::new(Some("DOC"));
                kind_lbl.add_css_class("ob-key");
                let title_lbl = gtk4::Label::new(Some(&format!("{} {}", doc.icon, doc.title)));
                title_lbl.set_halign(gtk4::Align::Start);
                title_lbl.set_hexpand(true);
                title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                row.append(&sp_lbl);
                row.append(&kind_lbl);
                row.append(&title_lbl);
                btn.set_child(Some(&row));

                let model_c = model.clone();
                let dialog_c = dialog.clone();
                let sp_id = sp.id.clone();
                let doc_id = doc.id.clone();
                btn.connect_clicked(move |_| {
                    model_c.open_doc(&sp_id, &doc_id);
                    dialog_c.close();
                });
                results.append(&btn);
            }
            for (sp, it) in model.search_all(query, 15) {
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

/// AI Architect modal sheet (`Ctrl+Shift+G`): decomposes any goal into structured Space items.
pub fn present_ai_architect(parent: &adw::ApplicationWindow, model: AppModel) {
    let dialog = adw::Dialog::builder()
        .title("✨ AI Architect")
        .content_width(480)
        .content_height(320)
        .build();

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
    vbox.set_margin_start(Space::LG);
    vbox.set_margin_end(Space::LG);
    vbox.set_margin_top(Space::LG);
    vbox.set_margin_bottom(Space::LG);

    let sub = gtk4::Label::new(Some(&format!(
        "Generate structured tasks, priorities, modules, and Markdown checklists into {} ({})",
        model.current_space().name,
        open_board_core::detect_backend().label()
    )));
    sub.set_wrap(true);
    sub.set_xalign(0.0);
    sub.add_css_class("dim-label");
    vbox.append(&sub);

    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("Describe your goal (e.g. Move into 2BHK apartment in 3 weeks)…"));
    vbox.append(&entry);

    let presets_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
    for preset in [
        "Move into a 2BHK apartment smoothly",
        "Ship v1.0 Rust CLI & documentation website",
        "Master distributed systems & Raft consensus",
    ] {
        let chip = gtk4::Button::with_label(preset);
        chip.add_css_class("flat");
        let e_c = entry.clone();
        chip.connect_clicked(move |_| e_c.set_text(preset));
        presets_box.append(&chip);
    }
    vbox.append(&presets_box);

    let run_btn = gtk4::Button::with_label("Generate 5 work items");
    run_btn.add_css_class("suggested-action");
    vbox.append(&run_btn);

    {
        let entry_c = entry.clone();
        let dialog_c = dialog.clone();
        run_btn.connect_clicked(move |btn| {
            let raw = entry_c.text().to_string();
            let goal = if raw.trim().is_empty() {
                format!("Next milestone for {}", model.current_space().name)
            } else {
                raw
            };
            btn.set_sensitive(false);
            btn.set_label("Generating…");
            let model_c = model.clone();
            let dlg = dialog_c.clone();
            glib::MainContext::default().spawn_local(async move {
                let (_, planned) = gio::spawn_blocking(move || open_board_core::plan_goal(&goal))
                    .await
                    .unwrap_or_else(|_| ("Offline".into(), Vec::new()));
                model_c.apply_ai_plan(&planned);
                dlg.close();
            });
        });
    }

    dialog.set_child(Some(&vbox));
    dialog.present(Some(parent));
    entry.grab_focus();
}
