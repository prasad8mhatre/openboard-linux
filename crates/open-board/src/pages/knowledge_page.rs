//! Notion + Obsidian Knowledgebase view:
//! - Hierarchical pages & child sub-pages (`parent_id`)
//! - Notion-style slash/quick-insert block bar (`+ Callout`, `+ H2`, `+ Checklist`, `+ [[WikiLink]]`, `+ Code`)
//! - Split / Rendered Preview / Raw Markdown modes (rendering Callout cards, Headings, Checkboxes, Code)
//! - Obsidian bidirectional `[[WikiLinks]]` (jumping to pages OR `[[WEB-4]]` Kanban tasks!) + automatic `Backlinks` panel
//! - `✨ AI Draft` (`win.ai-draft-doc`, `Ctrl+Shift+D`) to write structured specs & SOPs

use crate::model::AppModel;
use crate::ui::space::Space;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::Cell;
use std::rc::Rc;

pub struct KnowledgePage {
    pub root: gtk4::Box,
}

impl KnowledgePage {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        root.set_hexpand(true);
        root.set_vexpand(true);

        // Left: Hierarchical page tree card
        let tree_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        tree_card.add_css_class("bala-card");
        tree_card.set_width_request(164);
        tree_card.set_vexpand(true);

        let tree_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        tree_hdr.set_margin_start(Space::SM);
        tree_hdr.set_margin_end(Space::SM);
        tree_hdr.set_margin_top(Space::SM);

        let new_page_btn = gtk4::Button::with_label("+ Page");
        new_page_btn.set_hexpand(true);
        let new_sub_btn = gtk4::Button::with_label("+ Sub");
        new_sub_btn.set_tooltip_text(Some("Create nested child page under current page"));
        tree_hdr.append(&new_page_btn);
        tree_hdr.append(&new_sub_btn);
        tree_card.append(&tree_hdr);

        let tree_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .build();
        let page_list = gtk4::ListBox::new();
        page_list.set_selection_mode(gtk4::SelectionMode::Single);
        page_list.add_css_class("navigation-sidebar");
        page_list.set_margin_start(Space::XS);
        page_list.set_margin_end(Space::XS);
        page_list.set_margin_bottom(Space::SM);
        tree_scroll.set_child(Some(&page_list));
        tree_card.append(&tree_scroll);
        root.append(&tree_card);

        // Right: Document Studio card
        let studio_card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        studio_card.add_css_class("bala-card");
        studio_card.set_hexpand(true);
        studio_card.set_vexpand(true);

        let studio_stack = gtk4::Stack::new();
        studio_stack.set_hexpand(true);
        studio_stack.set_vexpand(true);
        studio_card.append(&studio_stack);

        let empty_page = adw::StatusPage::builder()
            .icon_name("accessories-dictionary-symbolic")
            .title("No pages in this Space")
            .description("Click '+ Page' to start your Notion & Obsidian knowledge vault.")
            .build();
        studio_stack.add_named(&empty_page, Some("empty"));

        let studio = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        studio.set_margin_start(Space::CARD_PADDING);
        studio.set_margin_end(Space::CARD_PADDING);
        studio.set_margin_top(Space::CARD_PADDING);
        studio.set_margin_bottom(Space::CARD_PADDING);
        studio.set_hexpand(true);
        studio.set_vexpand(true);
        studio_stack.add_named(&studio, Some("doc"));

        // Row 1: Icon + Title + AI Draft + Save + Delete (fits cleanly at 640 px!)
        let title_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        let icon_entry = gtk4::Entry::new();
        icon_entry.set_width_chars(2);
        icon_entry.set_max_width_chars(3);
        title_row.append(&icon_entry);

        let title_entry = gtk4::Entry::new();
        title_entry.set_placeholder_text(Some("Page title"));
        title_entry.set_width_chars(8);
        title_entry.set_hexpand(true);
        title_row.append(&title_entry);

        let ai_draft_btn = gtk4::Button::with_label("✨ AI");
        ai_draft_btn.set_action_name(Some("win.ai-draft-doc"));
        ai_draft_btn.set_tooltip_text(Some("AI Draft Notion/Obsidian page (Ctrl+Shift+D)"));
        title_row.append(&ai_draft_btn);

        let save_btn = gtk4::Button::with_label("Save");
        save_btn.add_css_class("suggested-action");
        title_row.append(&save_btn);

        let del_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
        del_btn.add_css_class("destructive-action");
        del_btn.set_tooltip_text(Some("Delete page"));
        title_row.append(&del_btn);
        studio.append(&title_row);

        // Row 2: View mode switcher + Tags + Slash-Block Insert Bar
        let block_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        let mode_split = gtk4::ToggleButton::with_label("Split");
        let mode_preview = gtk4::ToggleButton::with_label("Read");
        let mode_edit = gtk4::ToggleButton::with_label("Edit");
        mode_preview.set_group(Some(&mode_split));
        mode_edit.set_group(Some(&mode_split));
        mode_split.set_active(true);
        let mode_seg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        mode_seg.add_css_class("linked");
        mode_seg.append(&mode_split);
        mode_seg.append(&mode_preview);
        mode_seg.append(&mode_edit);
        block_bar.append(&mode_seg);

        let tags_entry = gtk4::Entry::new();
        tags_entry.set_placeholder_text(Some("tags…"));
        tags_entry.set_width_chars(6);
        tags_entry.set_hexpand(true);
        block_bar.append(&tags_entry);

        let body_view = gtk4::TextView::new();
        body_view.set_monospace(true);
        body_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        body_view.set_top_margin(Space::SM);
        body_view.set_bottom_margin(Space::SM);
        body_view.set_left_margin(Space::SM);
        body_view.set_right_margin(Space::SM);

        for (label, snippet) in [
            ("+Note", "\n> [!NOTE] Key Insight\n> Summarize decision here.\n"),
            ("+H2", "\n## Section Heading\n"),
            ("+Task", "\n- [ ] Action item\n"),
            ("+Link", " [[WEB-1]] "),
        ] {
            let b = gtk4::Button::with_label(label);
            b.add_css_class("flat");
            let buf = body_view.buffer();
            b.connect_clicked(move |_| {
                buf.insert_at_cursor(snippet);
            });
            block_bar.append(&b);
        }
        studio.append(&block_bar);

        // Row 3: Responsive Editor / Rendered Preview panes
        let panes_row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::MD);
        panes_row.set_homogeneous(true);
        panes_row.set_hexpand(true);
        panes_row.set_vexpand(true);

        let edit_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .build();
        edit_scroll.add_css_class("view");
        edit_scroll.add_css_class("frame");
        edit_scroll.set_child(Some(&body_view));
        panes_row.append(&edit_scroll);

        let preview_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .build();
        let preview_box = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        preview_box.set_margin_start(Space::SM);
        preview_box.set_margin_end(Space::SM);
        preview_box.set_margin_top(Space::SM);
        preview_box.set_margin_bottom(Space::SM);
        preview_scroll.set_child(Some(&preview_box));
        panes_row.append(&preview_scroll);
        studio.append(&panes_row);

        // Row 4: Obsidian Outgoing [[WikiLinks]] + Incoming Backlinks bar
        let graph_bar = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
        let outgoing_flow = gtk4::FlowBox::new();
        outgoing_flow.set_selection_mode(gtk4::SelectionMode::None);
        outgoing_flow.set_max_children_per_line(8);
        outgoing_flow.set_column_spacing(Space::XS as u32);
        outgoing_flow.set_row_spacing(Space::XS as u32);

        let backlinks_flow = gtk4::FlowBox::new();
        backlinks_flow.set_selection_mode(gtk4::SelectionMode::None);
        backlinks_flow.set_max_children_per_line(8);
        backlinks_flow.set_column_spacing(Space::XS as u32);
        backlinks_flow.set_row_spacing(Space::XS as u32);

        graph_bar.append(&outgoing_flow);
        graph_bar.append(&backlinks_flow);
        studio.append(&graph_bar);

        root.append(&studio_card);

        // View mode switching
        {
            let edit_scroll = edit_scroll.clone();
            let preview_scroll = preview_scroll.clone();
            let panes_row = panes_row.clone();
            mode_split.connect_toggled(move |b| {
                if b.is_active() {
                    edit_scroll.set_visible(true);
                    preview_scroll.set_visible(true);
                    panes_row.set_homogeneous(true);
                }
            });
        }
        {
            let edit_scroll = edit_scroll.clone();
            let preview_scroll = preview_scroll.clone();
            let panes_row = panes_row.clone();
            mode_preview.connect_toggled(move |b| {
                if b.is_active() {
                    edit_scroll.set_visible(false);
                    preview_scroll.set_visible(true);
                    panes_row.set_homogeneous(false);
                }
            });
        }
        {
            let edit_scroll = edit_scroll.clone();
            let preview_scroll = preview_scroll.clone();
            let panes_row = panes_row.clone();
            mode_edit.connect_toggled(move |b| {
                if b.is_active() {
                    edit_scroll.set_visible(true);
                    preview_scroll.set_visible(false);
                    panes_row.set_homogeneous(false);
                }
            });
        }

        // Actions
        {
            let model = model.clone();
            new_page_btn.connect_clicked(move |_| {
                let _ = model.add_doc("Untitled page", None);
            });
        }
        {
            let model = model.clone();
            new_sub_btn.connect_clicked(move |_| {
                let parent = model.selected_doc().map(|d| d.id);
                let _ = model.add_doc("Child note", parent);
            });
        }
        {
            let model = model.clone();
            let icon_e = icon_entry.clone();
            let title_e = title_entry.clone();
            let tags_e = tags_entry.clone();
            let body_v = body_view.clone();
            save_btn.connect_clicked(move |_| {
                let buf = body_v.buffer();
                let body = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
                let _ = model.save_selected_doc(&icon_e.text(), &title_e.text(), &tags_e.text(), &body);
            });
        }
        {
            let model = model.clone();
            del_btn.connect_clicked(move |_| model.delete_selected_doc());
        }

        let syncing = Rc::new(Cell::new(false));
        {
            let model = model.clone();
            let syncing = syncing.clone();
            page_list.connect_row_selected(move |_, row| {
                if syncing.get() {
                    return;
                }
                let id = row.map(|r| r.widget_name().to_string()).filter(|s| !s.is_empty());
                model.select_doc(id);
            });
        }

        // Live re-render Notion preview when typing Markdown
        {
            let preview_box_c = preview_box.clone();
            let model_c = model.clone();
            body_view.buffer().connect_changed(move |buf| {
                let txt = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
                render_notion_preview(&preview_box_c, &txt, &model_c);
            });
        }

        let refresh = {
            let model = model.clone();
            let syncing = syncing.clone();
            let page_list = page_list.clone();
            let studio_stack = studio_stack.clone();
            let icon_entry = icon_entry.clone();
            let title_entry = title_entry.clone();
            let tags_entry = tags_entry.clone();
            let body_view = body_view.clone();
            let preview_box = preview_box.clone();
            let outgoing_flow = outgoing_flow.clone();
            let backlinks_flow = backlinks_flow.clone();

            move || {
                syncing.set(true);
                while let Some(c) = page_list.first_child() {
                    page_list.remove(&c);
                }
                let docs = model.docs();
                let sel = model.selected_doc();
                let sel_id = sel.as_ref().map(|d| d.id.as_str());
                let mut select_row: Option<gtk4::ListBoxRow> = None;

                // Order roots then their children for clean Notion hierarchy indentation
                let roots: Vec<_> = docs
                    .iter()
                    .filter(|d| d.parent_id.is_none() || !docs.iter().any(|p| Some(&p.id) == d.parent_id.as_ref()))
                    .collect();
                let mut ordered = Vec::new();
                for r in roots {
                    ordered.push((r, false));
                    for ch in docs.iter().filter(|c| c.parent_id.as_deref() == Some(r.id.as_str())) {
                        ordered.push((ch, true));
                    }
                }

                for (doc, is_child) in ordered {
                    let row = gtk4::ListBoxRow::new();
                    row.set_widget_name(&doc.id);
                    let h = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
                    h.set_margin_start(if is_child { Space::LG } else { Space::XS });
                    h.set_margin_end(Space::XS);
                    h.set_margin_top(Space::XS);
                    h.set_margin_bottom(Space::XS);
                    let prefix = if is_child {
                        format!("↳ {} {}", doc.icon, doc.title)
                    } else {
                        format!("{} {}", doc.icon, doc.title)
                    };
                    let lbl = gtk4::Label::new(Some(&prefix));
                    lbl.set_halign(gtk4::Align::Start);
                    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    lbl.set_hexpand(true);
                    h.append(&lbl);
                    row.set_child(Some(&h));
                    page_list.append(&row);
                    if sel_id == Some(doc.id.as_str()) {
                        select_row = Some(row);
                    }
                }
                page_list.select_row(select_row.as_ref());

                while let Some(c) = outgoing_flow.first_child() {
                    outgoing_flow.remove(&c);
                }
                while let Some(c) = backlinks_flow.first_child() {
                    backlinks_flow.remove(&c);
                }

                if let Some(doc) = sel {
                    studio_stack.set_visible_child_name("doc");
                    if icon_entry.text().as_str() != doc.icon {
                        icon_entry.set_text(&doc.icon);
                    }
                    if title_entry.text().as_str() != doc.title {
                        title_entry.set_text(&doc.title);
                    }
                    if tags_entry.text().as_str() != doc.tags {
                        tags_entry.set_text(&doc.tags);
                    }
                    let buf = body_view.buffer();
                    let cur = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                    if cur.as_str() != doc.body {
                        buf.set_text(&doc.body);
                    } else {
                        render_notion_preview(&preview_box, &doc.body, &model);
                    }

                    let out_links = doc.outgoing_wikilinks();
                    let out_hdr = gtk4::Label::new(Some(&format!("WikiLinks ({}):", out_links.len())));
                    out_hdr.add_css_class("caption");
                    out_hdr.add_css_class("dim-label");
                    outgoing_flow.insert(&out_hdr, -1);
                    for link in out_links {
                        let btn = gtk4::Button::with_label(&format!("[[{link}]]"));
                        btn.add_css_class("flat");
                        btn.add_css_class("bala-pill");
                        let m_c = model.clone();
                        btn.connect_clicked(move |_| {
                            let _ = m_c.follow_wikilink(&link);
                        });
                        outgoing_flow.insert(&btn, -1);
                    }

                    let backlinks = model.backlinks_for_selected_doc();
                    let bl_hdr = gtk4::Label::new(Some(&format!("Backlinks ({}):", backlinks.len())));
                    bl_hdr.add_css_class("caption");
                    bl_hdr.add_css_class("dim-label");
                    backlinks_flow.insert(&bl_hdr, -1);
                    for bl in backlinks {
                        let btn = gtk4::Button::with_label(&format!("← {}", bl.source_label));
                        btn.add_css_class("flat");
                        btn.set_tooltip_text(Some(&bl.excerpt));
                        let m_c = model.clone();
                        let kind = bl.source_kind.clone();
                        let sid = bl.source_id.clone();
                        let sp_id = model.current_space().id;
                        btn.connect_clicked(move |_| {
                            if kind == "task" {
                                m_c.open_item(&sp_id, &sid);
                            } else {
                                m_c.select_doc(Some(sid.clone()));
                            }
                        });
                        backlinks_flow.insert(&btn, -1);
                    }
                } else {
                    studio_stack.set_visible_child_name("empty");
                }

                syncing.set(false);
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { root }
    }
}

fn render_notion_preview(container: &gtk4::Box, markdown: &str, model: &AppModel) {
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }

    let lines: Vec<&str> = markdown.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Notion / GitHub Callout block (`> [!NOTE]` / `> ...`)
        if trimmed.starts_with('>') {
            let mut callout_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                callout_lines.push(lines[i].trim().trim_start_matches('>').trim());
                i += 1;
            }
            let card = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
            card.add_css_class("ob-ai-hero");
            let inner = gtk4::Box::new(gtk4::Orientation::Vertical, Space::XS);
            inner.set_margin_start(Space::MD);
            inner.set_margin_end(Space::MD);
            inner.set_margin_top(Space::SM);
            inner.set_margin_bottom(Space::SM);
            for cl in callout_lines {
                let lbl = gtk4::Label::new(Some(cl));
                lbl.set_wrap(true);
                lbl.set_xalign(0.0);
                inner.append(&lbl);
            }
            card.append(&inner);
            container.append(&card);
            continue;
        }

        // Fenced code block
        if trimmed.starts_with("```") {
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            i += 1;
            let code_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            code_card.add_css_class("bala-card");
            let code_lbl = gtk4::Label::new(Some(&code_lines.join("\n")));
            code_lbl.add_css_class("monospace");
            code_lbl.set_xalign(0.0);
            code_lbl.set_margin_start(Space::SM);
            code_lbl.set_margin_end(Space::SM);
            code_lbl.set_margin_top(Space::SM);
            code_lbl.set_margin_bottom(Space::SM);
            code_card.append(&code_lbl);
            container.append(&code_card);
            continue;
        }

        // Headings
        if let Some(h) = trimmed.strip_prefix("### ") {
            let lbl = gtk4::Label::new(Some(h));
            lbl.add_css_class("heading");
            lbl.set_halign(gtk4::Align::Start);
            container.append(&lbl);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            let lbl = gtk4::Label::new(Some(h));
            lbl.add_css_class("title-3");
            lbl.set_halign(gtk4::Align::Start);
            container.append(&lbl);
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            let lbl = gtk4::Label::new(Some(h));
            lbl.add_css_class("title-2");
            lbl.set_halign(gtk4::Align::Start);
            container.append(&lbl);
        } else if let Some(chk) = trimmed.strip_prefix("- [x] ").or_else(|| trimmed.strip_prefix("- [X] ")) {
            let cb = gtk4::CheckButton::with_label(chk);
            cb.set_active(true);
            cb.set_sensitive(false);
            container.append(&cb);
        } else if let Some(chk) = trimmed.strip_prefix("- [ ] ") {
            let cb = gtk4::CheckButton::with_label(chk);
            cb.set_active(false);
            cb.set_sensitive(false);
            container.append(&cb);
        } else {
            let row = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
            let lbl = gtk4::Label::new(Some(trimmed));
            lbl.set_wrap(true);
            lbl.set_xalign(0.0);
            lbl.set_hexpand(true);
            row.append(&lbl);

            for link in open_board_core::extract_wikilinks(trimmed) {
                let pill = gtk4::Button::with_label(&format!("↗ {link}"));
                pill.add_css_class("flat");
                pill.add_css_class("bala-pill");
                let m_c = model.clone();
                pill.connect_clicked(move |_| {
                    let _ = m_c.follow_wikilink(&link);
                });
                row.append(&pill);
            }
            container.append(&row);
        }
        i += 1;
    }
}
