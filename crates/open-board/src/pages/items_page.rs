use crate::model::AppModel;
use crate::ui::grid;
use crate::ui::space::Space;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::Cell;
use std::rc::Rc;

pub struct ItemsPage {
    pub root: gtk4::Box,
}

impl ItemsPage {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        grid::mark_area(&root, "page", Space::PAGE_MARGIN);

        let column = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        column.set_margin_start(Space::PAGE_MARGIN);
        column.set_margin_end(Space::PAGE_MARGIN);
        column.set_margin_top(Space::XL);
        column.set_margin_bottom(Space::XL);
        column.set_hexpand(true);
        column.set_vexpand(true);
        root.append(&column);

        // Header row: page title, count badge, calm search box, primary add button
        let header_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        header_row.set_valign(gtk4::Align::Center);
        grid::mark_probe(&header_row, "header", "page", "lead");

        let title_label = gtk4::Label::new(Some(model.page().title()));
        title_label.add_css_class("title-1");
        title_label.set_halign(gtk4::Align::Start);
        header_row.append(&title_label);

        let count_label = gtk4::Label::new(Some("0"));
        count_label.add_css_class("bala-pill");
        count_label.set_valign(gtk4::Align::Center);
        header_row.append(&count_label);

        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header_row.append(&spacer);

        let search_entry = gtk4::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Filter items…"));
        search_entry.set_width_request(220);
        header_row.append(&search_entry);

        let add_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        add_btn.set_label("New item");
        add_btn.add_css_class("suggested-action");
        add_btn.set_action_name(Some("win.new-item"));
        add_btn.set_tooltip_text(Some("New item (Ctrl+N)"));
        header_row.append(&add_btn);

        column.append(&header_row);

        // Workspace stack: empty state vs two-column list + detail view
        let stack = gtk4::Stack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);
        grid::mark_probe(&stack, "workspace", "page", "lead");
        column.append(&stack);

        let empty_status = adw::StatusPage::builder()
            .icon_name("checkbox-checked-symbolic")
            .title("No items yet")
            .description("Add your first item with Ctrl+N or the button below.")
            .build();
        let empty_btn = gtk4::Button::with_label("New item");
        empty_btn.add_css_class("suggested-action");
        empty_btn.add_css_class("pill");
        empty_btn.set_halign(gtk4::Align::Center);
        empty_btn.set_action_name(Some("win.new-item"));
        empty_btn.set_tooltip_text(Some("New item (Ctrl+N)"));
        empty_status.set_child(Some(&empty_btn));
        stack.add_named(&empty_status, Some("empty"));

        let split_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::LG);
        split_row.set_hexpand(true);
        split_row.set_vexpand(true);
        stack.add_named(&split_row, Some("split"));

        // Left column: scrollable list inside a card frame
        let list_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        list_card.add_css_class("bala-card");
        list_card.set_width_request(Space::LIST_COLUMN_WIDTH);
        list_card.set_vexpand(true);

        let list_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let list_box = gtk4::ListBox::new();
        list_box.set_selection_mode(gtk4::SelectionMode::Single);
        list_box.add_css_class("navigation-sidebar");
        list_scroll.set_child(Some(&list_box));
        list_card.append(&list_scroll);
        split_row.append(&list_card);

        // Right column: selected item detail editor
        let detail_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        detail_card.add_css_class("bala-card");
        detail_card.set_hexpand(true);
        detail_card.set_vexpand(true);

        let detail_inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::LG);
        detail_inner.set_margin_start(Space::CARD_PADDING);
        detail_inner.set_margin_end(Space::CARD_PADDING);
        detail_inner.set_margin_top(Space::CARD_PADDING);
        detail_inner.set_margin_bottom(Space::CARD_PADDING);
        detail_inner.set_hexpand(true);
        detail_inner.set_vexpand(true);
        detail_card.append(&detail_inner);

        let detail_toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
        let detail_heading = gtk4::Label::new(Some("Details"));
        detail_heading.add_css_class("heading");
        detail_heading.set_halign(gtk4::Align::Start);
        detail_heading.set_hexpand(true);
        detail_toolbar.append(&detail_heading);

        let star_btn = gtk4::ToggleButton::new();
        star_btn.set_icon_name("starred-symbolic");
        star_btn.set_tooltip_text(Some("Toggle star (Ctrl+D)"));
        detail_toolbar.append(&star_btn);

        let delete_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
        delete_btn.add_css_class("destructive-action");
        delete_btn.set_action_name(Some("win.delete-item"));
        delete_btn.set_tooltip_text(Some("Delete item (Delete)"));
        detail_toolbar.append(&delete_btn);

        detail_inner.append(&detail_toolbar);

        let title_entry = gtk4::Entry::new();
        title_entry.set_placeholder_text(Some("Item title"));
        title_entry.set_hexpand(true);
        detail_inner.append(&title_entry);

        let notes_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .build();
        let notes_view = gtk4::TextView::new();
        notes_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        notes_view.set_top_margin(Space::SM);
        notes_view.set_bottom_margin(Space::SM);
        notes_view.set_left_margin(Space::SM);
        notes_view.set_right_margin(Space::SM);
        notes_scroll.set_child(Some(&notes_view));
        notes_scroll.add_css_class("view");
        notes_scroll.add_css_class("frame");
        detail_inner.append(&notes_scroll);

        split_row.append(&detail_card);

        let syncing = Rc::new(Cell::new(false));

        // Search handler
        {
            let model = model.clone();
            search_entry.connect_search_changed(move |entry| {
                model.set_search_query(&entry.text());
            });
        }

        // Row selection handler
        {
            let model = model.clone();
            let syncing = syncing.clone();
            list_box.connect_row_selected(move |_, row| {
                if syncing.get() {
                    return;
                }
                let id = row.map(|r| r.widget_name().to_string()).filter(|s| !s.is_empty());
                model.select(id);
            });
        }

        // Star toggle handler
        {
            let model = model.clone();
            let syncing = syncing.clone();
            star_btn.connect_toggled(move |btn| {
                if syncing.get() {
                    return;
                }
                if let Some(sel) = model.selection() {
                    model.set_starred(&sel.id, btn.is_active());
                }
            });
        }

        // Title & notes edit handlers
        {
            let model = model.clone();
            let syncing = syncing.clone();
            let notes_buf = notes_view.buffer();
            title_entry.connect_changed(move |entry| {
                if syncing.get() {
                    return;
                }
                if let Some(sel) = model.selection() {
                    let notes = notes_buf
                        .text(&notes_buf.start_iter(), &notes_buf.end_iter(), false)
                        .to_string();
                    model.update_item(&sel.id, &entry.text(), &notes);
                }
            });
        }
        {
            let model = model.clone();
            let syncing = syncing.clone();
            let title_entry_ref = title_entry.clone();
            notes_view.buffer().connect_changed(move |buf| {
                if syncing.get() {
                    return;
                }
                if let Some(sel) = model.selection() {
                    let notes = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
                    model.update_item(&sel.id, &title_entry_ref.text(), &notes);
                }
            });
        }

        let refresh = {
            let model = model.clone();
            let title_label = title_label.clone();
            let count_label = count_label.clone();
            let stack = stack.clone();
            let list_box = list_box.clone();
            let title_entry = title_entry.clone();
            let notes_view = notes_view.clone();
            let star_btn = star_btn.clone();
            let detail_inner = detail_inner.clone();
            let syncing = syncing.clone();

            move || {
                syncing.set(true);
                title_label.set_label(model.page().title());
                let visible = model.visible_items();
                count_label.set_label(&visible.len().to_string());

                if visible.is_empty() {
                    stack.set_visible_child_name("empty");
                } else {
                    stack.set_visible_child_name("split");
                }

                while let Some(child) = list_box.first_child() {
                    list_box.remove(&child);
                }

                let selected_id = model.selection().map(|i| i.id);
                let mut row_to_select: Option<gtk4::ListBoxRow> = None;

                for item in &visible {
                    let row = gtk4::ListBoxRow::new();
                    row.set_widget_name(&item.id);

                    let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::SM);
                    hbox.set_margin_start(Space::MD);
                    hbox.set_margin_end(Space::MD);
                    hbox.set_margin_top(Space::SM);
                    hbox.set_margin_bottom(Space::SM);

                    let lbl = gtk4::Label::new(Some(&item.title));
                    lbl.set_halign(gtk4::Align::Start);
                    lbl.set_hexpand(true);
                    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    lbl.set_tooltip_text(Some(&item.title));
                    hbox.append(&lbl);

                    if item.is_starred {
                        let star_icon = gtk4::Image::from_icon_name("starred-symbolic");
                        star_icon.add_css_class("accent");
                        hbox.append(&star_icon);
                    }

                    row.set_child(Some(&hbox));
                    list_box.append(&row);
                    if selected_id.as_deref() == Some(item.id.as_str()) {
                        row_to_select = Some(row);
                    }
                }

                list_box.select_row(row_to_select.as_ref());

                if let Some(sel) = model.selection() {
                    detail_inner.set_sensitive(true);
                    if title_entry.text().as_str() != sel.title {
                        title_entry.set_text(&sel.title);
                    }
                    let buf = notes_view.buffer();
                    let cur_notes = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                    if cur_notes.as_str() != sel.notes {
                        buf.set_text(&sel.notes);
                    }
                    star_btn.set_active(sel.is_starred);
                } else {
                    detail_inner.set_sensitive(false);
                    title_entry.set_text("");
                    notes_view.buffer().set_text("");
                    star_btn.set_active(false);
                }

                syncing.set(false);
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { root }
    }
}
