use crate::model::{AppModel, InspectorTab};
use crate::ui::space::Space;
use gtk4::prelude::*;
use open_board_core::{ItemKind, Lane, Priority};
use std::cell::Cell;
use std::rc::Rc;

/// Right-hand Task Inspector (`Ctrl+O`) hosted inside `adw::OverlaySplitView`
/// (docked inline on wide monitors, slide-over drawer on narrow tiled windows).
pub struct TaskInspector {
    pub root: gtk4::Box,
}

impl TaskInspector {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        root.add_css_class("bala-card");
        root.set_vexpand(true);

        let inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        inner.set_margin_start(Space::CARD_PADDING);
        inner.set_margin_end(Space::CARD_PADDING);
        inner.set_margin_top(Space::CARD_PADDING);
        inner.set_margin_bottom(Space::CARD_PADDING);
        inner.set_vexpand(true);
        root.append(&inner);

        let top_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        let key_lbl = gtk4::Label::new(Some("—"));
        key_lbl.add_css_class("ob-key");
        key_lbl.set_halign(gtk4::Align::Start);
        key_lbl.set_hexpand(true);
        top_bar.append(&key_lbl);

        let details_btn = gtk4::ToggleButton::with_label("Details");
        let history_btn = gtk4::ToggleButton::with_label("History");
        history_btn.set_group(Some(&details_btn));
        details_btn.set_active(true);
        let seg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        seg.add_css_class("linked");
        seg.append(&details_btn);
        seg.append(&history_btn);
        top_bar.append(&seg);
        inner.append(&top_bar);

        let tab_stack = gtk4::Stack::new();
        tab_stack.set_vexpand(true);
        inner.append(&tab_stack);

        // --- Details tab ---
        let details_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let details_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::MD);
        details_scroll.set_child(Some(&details_box));
        tab_stack.add_named(&details_scroll, Some("details"));

        let title_entry = gtk4::Entry::new();
        title_entry.set_placeholder_text(Some("Work item title"));
        title_entry.set_hexpand(true);
        details_box.append(&title_entry);

        // Quick action row + AI Break down button
        let actions_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        let prev_btn = gtk4::Button::from_icon_name("go-previous-symbolic");
        prev_btn.set_action_name(Some("win.move-prev"));
        prev_btn.set_tooltip_text(Some("Move lane left (Ctrl+[)"));
        actions_row.append(&prev_btn);

        let next_btn = gtk4::Button::from_icon_name("go-next-symbolic");
        next_btn.set_action_name(Some("win.move-next"));
        next_btn.set_tooltip_text(Some("Move lane right (Ctrl+])"));
        actions_row.append(&next_btn);

        let done_btn = gtk4::Button::from_icon_name("object-select-symbolic");
        done_btn.set_action_name(Some("win.mark-done"));
        done_btn.set_tooltip_text(Some("Mark done (Ctrl+Return)"));
        actions_row.append(&done_btn);

        let pin_btn = gtk4::Button::from_icon_name("view-pin-symbolic");
        pin_btn.set_action_name(Some("win.toggle-pin"));
        pin_btn.set_tooltip_text(Some("Pin item (Ctrl+D)"));
        actions_row.append(&pin_btn);

        let arch_btn = gtk4::Button::from_icon_name("folder-symbolic");
        arch_btn.set_action_name(Some("win.toggle-archive"));
        arch_btn.set_tooltip_text(Some("Archive or restore item (Ctrl+Shift+A)"));
        actions_row.append(&arch_btn);

        let ai_expand_btn = gtk4::Button::with_label("✨ AI Spec");
        ai_expand_btn.set_action_name(Some("win.ai-expand"));
        ai_expand_btn.set_tooltip_text(Some("AI Subtask & Spec Expander (Ctrl+Shift+E)"));
        ai_expand_btn.set_hexpand(true);
        actions_row.append(&ai_expand_btn);

        details_box.append(&actions_row);

        let status_names: Vec<&str> = Lane::ALL.iter().map(|l| l.title()).collect();
        let status_dd = gtk4::DropDown::from_strings(&status_names);
        let kind_names: Vec<&str> = ItemKind::ALL.iter().map(|k| k.badge()).collect();
        let kind_dd = gtk4::DropDown::from_strings(&kind_names);
        let prio_names: Vec<&str> = Priority::ALL.iter().map(|p| p.bars()).collect();
        let prio_dd = gtk4::DropDown::from_strings(&prio_names);

        let prop_grid = gtk4::Grid::new();
        prop_grid.set_row_spacing(Space::SM as u32);
        prop_grid.set_column_spacing(Space::SM as u32);
        for (row_idx, (lbl_txt, widget)) in [
            ("Status", status_dd.clone().upcast::<gtk4::Widget>()),
            ("Type", kind_dd.clone().upcast::<gtk4::Widget>()),
            ("Priority", prio_dd.clone().upcast::<gtk4::Widget>()),
        ]
        .into_iter()
        .enumerate()
        {
            let lbl = gtk4::Label::new(Some(lbl_txt));
            lbl.add_css_class("dim-label");
            lbl.set_halign(gtk4::Align::Start);
            widget.set_hexpand(true);
            prop_grid.attach(&lbl, 0, row_idx as i32, 1, 1);
            prop_grid.attach(&widget, 1, row_idx as i32, 1, 1);
        }
        details_box.append(&prop_grid);

        let module_entry = gtk4::Entry::new();
        module_entry.set_placeholder_text(Some("Module (e.g. Launch, Blog)"));
        module_entry.set_hexpand(true);
        details_box.append(&module_entry);

        let labels_entry = gtk4::Entry::new();
        labels_entry.set_placeholder_text(Some("Labels (e.g. Design, Bug)"));
        labels_entry.set_hexpand(true);
        details_box.append(&labels_entry);

        let notes_lbl = gtk4::Label::new(Some("Notes (Markdown)"));
        notes_lbl.add_css_class("dim-label");
        notes_lbl.set_halign(gtk4::Align::Start);
        details_box.append(&notes_lbl);

        let notes_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .height_request(140)
            .vexpand(true)
            .build();
        notes_scroll.add_css_class("view");
        notes_scroll.add_css_class("frame");
        let notes_view = gtk4::TextView::new();
        notes_view.set_monospace(true);
        notes_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        notes_view.set_top_margin(Space::SM);
        notes_view.set_bottom_margin(Space::SM);
        notes_view.set_left_margin(Space::SM);
        notes_view.set_right_margin(Space::SM);
        notes_scroll.set_child(Some(&notes_view));
        details_box.append(&notes_scroll);

        let save_btn = gtk4::Button::with_label("Save changes");
        save_btn.add_css_class("suggested-action");
        details_box.append(&save_btn);

        // --- History tab ---
        let hist_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let hist_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        hist_scroll.set_child(Some(&hist_box));
        tab_stack.add_named(&hist_scroll, Some("history"));

        let syncing = Rc::new(Cell::new(false));

        {
            let model = model.clone();
            let syncing = syncing.clone();
            details_btn.connect_toggled(move |b| {
                if !syncing.get() && b.is_active() {
                    model.set_inspector_tab(InspectorTab::Details);
                }
            });
        }
        {
            let model = model.clone();
            let syncing = syncing.clone();
            history_btn.connect_toggled(move |b| {
                if !syncing.get() && b.is_active() {
                    model.set_inspector_tab(InspectorTab::History);
                }
            });
        }
        {
            let model = model.clone();
            let syncing = syncing.clone();
            status_dd.connect_selected_notify(move |dd| {
                if !syncing.get()
                    && let Some(lane) = Lane::ALL.get(dd.selected() as usize)
                {
                    model.set_selected_status(*lane);
                }
            });
        }
        {
            let model = model.clone();
            let syncing = syncing.clone();
            kind_dd.connect_selected_notify(move |dd| {
                if !syncing.get()
                    && let Some(kind) = ItemKind::ALL.get(dd.selected() as usize)
                {
                    model.set_selected_kind(*kind);
                }
            });
        }
        {
            let model = model.clone();
            let syncing = syncing.clone();
            prio_dd.connect_selected_notify(move |dd| {
                if !syncing.get()
                    && let Some(prio) = Priority::ALL.get(dd.selected() as usize)
                {
                    model.set_selected_priority(*prio);
                }
            });
        }
        {
            let model = model.clone();
            let title_entry = title_entry.clone();
            let module_entry = module_entry.clone();
            let labels_entry = labels_entry.clone();
            let notes_view = notes_view.clone();
            save_btn.connect_clicked(move |_| {
                let buf = notes_view.buffer();
                let notes = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
                model.save_selected(&title_entry.text(), &module_entry.text(), &labels_entry.text(), &notes);
            });
        }

        let refresh = {
            let model = model.clone();
            let key_lbl = key_lbl.clone();
            let details_btn = details_btn.clone();
            let history_btn = history_btn.clone();
            let tab_stack = tab_stack.clone();
            let details_box = details_box.clone();
            let title_entry = title_entry.clone();
            let status_dd = status_dd.clone();
            let kind_dd = kind_dd.clone();
            let prio_dd = prio_dd.clone();
            let module_entry = module_entry.clone();
            let labels_entry = labels_entry.clone();
            let notes_view = notes_view.clone();
            let hist_box = hist_box.clone();
            let syncing = syncing.clone();

            move || {
                syncing.set(true);
                match model.inspector_tab() {
                    InspectorTab::Details => {
                        details_btn.set_active(true);
                        tab_stack.set_visible_child_name("details");
                    }
                    InspectorTab::History => {
                        history_btn.set_active(true);
                        tab_stack.set_visible_child_name("history");
                    }
                }

                while let Some(c) = hist_box.first_child() {
                    hist_box.remove(&c);
                }

                if let Some(sel) = model.selection() {
                    details_box.set_sensitive(true);
                    key_lbl.set_label(&format!("{} › {}", model.current_space().prefix, sel.key));
                    if title_entry.text().as_str() != sel.title {
                        title_entry.set_text(&sel.title);
                    }
                    if module_entry.text().as_str() != sel.module {
                        module_entry.set_text(&sel.module);
                    }
                    if labels_entry.text().as_str() != sel.labels {
                        labels_entry.set_text(&sel.labels);
                    }
                    let buf = notes_view.buffer();
                    let cur = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                    if cur.as_str() != sel.notes {
                        buf.set_text(&sel.notes);
                    }
                    if let Some(i) = Lane::ALL.iter().position(|l| *l == sel.status) {
                        status_dd.set_selected(i as u32);
                    }
                    if let Some(i) = ItemKind::ALL.iter().position(|k| *k == sel.kind) {
                        kind_dd.set_selected(i as u32);
                    }
                    if let Some(i) = Priority::ALL.iter().position(|p| *p == sel.priority) {
                        prio_dd.set_selected(i as u32);
                    }

                    for ev in model.history_for_selected() {
                        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
                        let actor = gtk4::Label::new(Some(&ev.actor));
                        actor.add_css_class("bala-pill");
                        let summary = gtk4::Label::new(Some(&ev.summary));
                        summary.set_halign(gtk4::Align::Start);
                        summary.set_wrap(true);
                        summary.set_hexpand(true);
                        row.append(&actor);
                        row.append(&summary);
                        hist_box.append(&row);
                    }
                } else {
                    details_box.set_sensitive(false);
                    key_lbl.set_label("No selection");
                    title_entry.set_text("");
                    module_entry.set_text("");
                    labels_entry.set_text("");
                    notes_view.buffer().set_text("");
                }

                syncing.set(false);
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { root }
    }
}
