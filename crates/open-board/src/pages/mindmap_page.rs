//! Interactive Visual Mindmap & Obsidian Knowledge Graph (`gtk4::DrawingArea` + Cairo):
//! - **Knowledge Graph mode**: maps Active Space -> Modules + Knowledgebase -> WorkItems + Docs,
//!   drawing smooth cubic Bezier curves + dashed cross-edges for `[[WikiLinks]]`!
//! - **Brainstorm Mindmap mode**: interactive tree where users add child ideas (`+ Child`),
//!   run `✨ AI Branch` (auto-generating 4 sub-branches), or `Promote -> Task` onto the Kanban Board!
//! - Supports click-to-select hit-testing, drag-to-pan, and zoom (`50%`–`180%`).

use crate::model::{AppModel, MindmapMode};
use crate::ui::space::Space;
use gtk4::prelude::*;
use libadwaita as adw;
use open_board_core::{
    GraphLayout, GraphNodeKind, Lane, layout_brainstorm_tree, layout_knowledge_graph,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct MindmapPage {
    pub root: gtk4::Box,
}

impl MindmapPage {
    pub fn new(model: AppModel) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, Space::SM);
        root.set_hexpand(true);
        root.set_vexpand(true);

        // Row 1: Mode switcher + Zoom controls (fits down to 360 px!)
        let top_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        let mode_graph = gtk4::ToggleButton::with_label("Graph");
        let mode_tree = gtk4::ToggleButton::with_label("Brainstorm");
        mode_tree.set_group(Some(&mode_graph));
        mode_graph.set_active(true);
        let seg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        seg.add_css_class("linked");
        seg.append(&mode_graph);
        seg.append(&mode_tree);
        top_bar.append(&seg);

        let bar_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        bar_spacer.set_hexpand(true);
        top_bar.append(&bar_spacer);

        let zoom_out = gtk4::Button::from_icon_name("zoom-out-symbolic");
        let zoom_rst = gtk4::Button::from_icon_name("zoom-original-symbolic");
        let zoom_in = gtk4::Button::from_icon_name("zoom-in-symbolic");
        top_bar.append(&zoom_out);
        top_bar.append(&zoom_rst);
        top_bar.append(&zoom_in);
        root.append(&top_bar);

        // Row 2: Compact Brainstorm & AI Branch bar (fits down to 360 px!)
        let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, Space::XS);
        let idea_entry = gtk4::Entry::new();
        idea_entry.set_placeholder_text(Some("Branch idea…"));
        idea_entry.set_width_chars(8);
        idea_entry.set_hexpand(true);
        toolbar.append(&idea_entry);

        let add_child_btn = gtk4::Button::with_label("+ Node");
        add_child_btn.set_tooltip_text(Some("Add child branch to selected mindmap node"));
        toolbar.append(&add_child_btn);

        let ai_branch_btn = gtk4::Button::with_label("✨ AI");
        ai_branch_btn.set_action_name(Some("win.ai-branch-mindmap"));
        ai_branch_btn.set_tooltip_text(Some("AI Brainstorm 4 sub-branches (Ctrl+Shift+B)"));
        toolbar.append(&ai_branch_btn);

        let promote_btn = gtk4::Button::with_label("→ Task");
        promote_btn.add_css_class("suggested-action");
        promote_btn.set_tooltip_text(Some("Promote selected mindmap node into a Kanban work item"));
        toolbar.append(&promote_btn);

        let del_node_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
        del_node_btn.add_css_class("destructive-action");
        del_node_btn.set_tooltip_text(Some("Delete selected mindmap node"));
        toolbar.append(&del_node_btn);

        root.append(&toolbar);

        // Interactive Cairo canvas inside a card frame
        let canvas_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        canvas_card.add_css_class("bala-card");
        canvas_card.set_hexpand(true);
        canvas_card.set_vexpand(true);

        let canvas = gtk4::DrawingArea::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);
        canvas_card.append(&canvas);
        root.append(&canvas_card);

        let status_hint = gtk4::Label::new(Some(
            "Tip: Click any node to inspect or select · Drag canvas to pan · Dashed arcs show [[WikiLinks]] between Docs & Tasks",
        ));
        status_hint.add_css_class("caption");
        status_hint.add_css_class("dim-label");
        status_hint.set_halign(gtk4::Align::Start);
        status_hint.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        root.append(&status_hint);

        let zoom = Rc::new(Cell::new(1.0_f64));
        let pan_x = Rc::new(Cell::new(16.0_f64));
        let pan_y = Rc::new(Cell::new(12.0_f64));
        let drag_origin = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
        let cached_layout: Rc<RefCell<GraphLayout>> = Rc::new(RefCell::new(GraphLayout::default()));

        // Zoom buttons
        {
            let z = zoom.clone();
            let c = canvas.clone();
            zoom_in.connect_clicked(move |_| {
                z.set((z.get() + 0.15).min(1.8));
                c.queue_draw();
            });
        }
        {
            let z = zoom.clone();
            let c = canvas.clone();
            zoom_out.connect_clicked(move |_| {
                z.set((z.get() - 0.15).max(0.55));
                c.queue_draw();
            });
        }
        {
            let z = zoom.clone();
            let px = pan_x.clone();
            let py = pan_y.clone();
            let c = canvas.clone();
            zoom_rst.connect_clicked(move |_| {
                z.set(1.0);
                px.set(16.0);
                py.set(12.0);
                c.queue_draw();
            });
        }

        // Drag-to-pan gesture
        {
            let drag = gtk4::GestureDrag::new();
            let px = pan_x.clone();
            let py = pan_y.clone();
            let orig = drag_origin.clone();
            drag.connect_drag_begin(move |_, _, _| {
                orig.set((px.get(), py.get()));
            });
            let px2 = pan_x.clone();
            let py2 = pan_y.clone();
            let orig2 = drag_origin.clone();
            let c = canvas.clone();
            drag.connect_drag_update(move |_, dx, dy| {
                let (ox, oy) = orig2.get();
                px2.set(ox + dx);
                py2.set(oy + dy);
                c.queue_draw();
            });
            canvas.add_controller(drag);
        }

        // Click-to-select hit-test gesture
        {
            let click = gtk4::GestureClick::new();
            let layout_ref = cached_layout.clone();
            let z = zoom.clone();
            let px = pan_x.clone();
            let py = pan_y.clone();
            let m = model.clone();
            let hint = status_hint.clone();
            let c_canvas = canvas.clone();
            click.connect_pressed(move |_, _, cx, cy| {
                let auto_fit = (f64::from(c_canvas.width().max(1)) / 860.0).clamp(0.62, 1.0);
                let eff_zoom = z.get() * auto_fit;
                let wx = (cx - px.get()) / eff_zoom;
                let wy = (cy - py.get()) / eff_zoom;
                let hit = layout_ref.borrow().hit_test(wx, wy).cloned();
                if let Some(node) = hit {
                    hint.set_label(&format!("Selected: {} ({})", node.label, node.sublabel));
                    if let Some(key) = node.id.strip_prefix("task:") {
                        m.select_by_key(key);
                        m.set_inspector_visible(true);
                    } else if let Some(doc_id) = node.id.strip_prefix("doc:") {
                        let sp = m.current_space().id;
                        m.open_doc(&sp, doc_id);
                    } else if let Some(mind_id) = node.id.strip_prefix("mind:") {
                        m.select_mind_node(Some(mind_id.to_string()));
                    }
                }
            });
            canvas.add_controller(click);
        }

        // Toolbar buttons
        let syncing = Rc::new(Cell::new(false));
        {
            let m = model.clone();
            let s = syncing.clone();
            mode_graph.connect_toggled(move |b| {
                if !s.get() && b.is_active() {
                    m.set_mindmap_mode(MindmapMode::KnowledgeGraph);
                }
            });
        }
        {
            let m = model.clone();
            let s = syncing.clone();
            mode_tree.connect_toggled(move |b| {
                if !s.get() && b.is_active() {
                    m.set_mindmap_mode(MindmapMode::BrainstormTree);
                }
            });
        }
        {
            let m = model.clone();
            let e = idea_entry.clone();
            add_child_btn.connect_clicked(move |_| {
                let txt = e.text().to_string();
                let label = if txt.trim().is_empty() { "New idea" } else { txt.trim() };
                let _ = m.add_mind_child(label);
                e.set_text("");
            });
        }
        {
            let m = model.clone();
            let hint = status_hint.clone();
            promote_btn.connect_clicked(move |_| {
                if let Some(it) = m.promote_selected_mind_node() {
                    hint.set_label(&format!("Promoted node to Kanban work item {}!", it.key));
                }
            });
        }

        {
            let m = model.clone();
            del_node_btn.connect_clicked(move |_| m.delete_selected_mind_node());
        }

        // Cairo vector renderer
        {
            let layout_ref = cached_layout.clone();
            let z = zoom.clone();
            let px = pan_x.clone();
            let py = pan_y.clone();
            let m = model.clone();
            canvas.set_draw_func(move |_, cr, width, height| {
                let is_dark = adw::StyleManager::default().is_dark();
                let (bg_r, bg_g, bg_b) = if is_dark { (0.11, 0.11, 0.14) } else { (0.97, 0.98, 0.99) };
                cr.set_source_rgb(bg_r, bg_g, bg_b);
                cr.rectangle(0.0, 0.0, f64::from(width), f64::from(height));
                let _ = cr.fill();

                // Subtle dot-matrix grid
                if is_dark {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
                } else {
                    cr.set_source_rgba(0.1, 0.15, 0.25, 0.10);
                }
                let mut gx = 20.0;
                while gx < f64::from(width) {
                    let mut gy = 20.0;
                    while gy < f64::from(height) {
                        cr.arc(gx, gy, 1.1, 0.0, std::f64::consts::TAU);
                        let _ = cr.fill();
                        gy += 24.0;
                    }
                    gx += 24.0;
                }

                let _ = cr.save();
                let auto_fit = (f64::from(width) / 860.0).clamp(0.62, 1.0);
                let eff_zoom = z.get() * auto_fit;
                cr.translate(px.get(), py.get());
                cr.scale(eff_zoom, eff_zoom);

                let layout = layout_ref.borrow();
                let node_map: std::collections::HashMap<&str, _> =
                    layout.nodes.iter().map(|n| (n.id.as_str(), n)).collect();

                // 1. Draw Bezier edges & dashed WikiLink cross-links
                for edge in &layout.edges {
                    let (Some(a), Some(b)) = (node_map.get(edge.from_id.as_str()), node_map.get(edge.to_id.as_str())) else {
                        continue;
                    };
                    if edge.dashed {
                        cr.set_dash(&[5.0, 4.0], 0.0);
                        cr.set_source_rgba(0.56, 0.31, 0.78, 0.78);
                        cr.set_line_width(1.8);
                        let mid_x = (a.x + b.x) * 0.5 + 48.0;
                        cr.move_to(a.x + a.width * 0.45, a.y);
                        cr.curve_to(mid_x, a.y, mid_x, b.y, b.x + b.width * 0.45, b.y);
                        let _ = cr.stroke();
                    } else {
                        cr.set_dash(&[], 0.0);
                        if is_dark {
                            cr.set_source_rgba(0.55, 0.65, 0.85, 0.45);
                        } else {
                            cr.set_source_rgba(0.25, 0.38, 0.62, 0.38);
                        }
                        cr.set_line_width(2.0);
                        let x1 = a.x + a.width * 0.5;
                        let y1 = a.y;
                        let x2 = b.x - b.width * 0.5;
                        let y2 = b.y;
                        let cx = (x1 + x2) * 0.5;
                        cr.move_to(x1, y1);
                        cr.curve_to(cx, y1, cx, y2, x2, y2);
                        let _ = cr.stroke();
                    }
                }
                cr.set_dash(&[], 0.0);

                let sel_mind = m.selected_mind_node().map(|n| format!("mind:{}", n.id));
                let sel_task = m.selection().map(|t| format!("task:{}", t.key));

                // 2. Draw rounded Mindmap / Graph nodes
                for node in &layout.nodes {
                    let x = node.x - node.width * 0.5;
                    let y = node.y - node.height * 0.5;
                    let selected = sel_mind.as_deref() == Some(node.id.as_str())
                        || sel_task.as_deref() == Some(node.id.as_str());

                    let (accent_r, accent_g, accent_b) = match node.kind {
                        GraphNodeKind::SpaceRoot => (0.20, 0.39, 0.92),
                        GraphNodeKind::ModuleHub => (0.07, 0.65, 0.58),
                        GraphNodeKind::WikiHub | GraphNodeKind::DocPage => (0.56, 0.31, 0.78),
                        GraphNodeKind::WorkItem(Lane::Done) => (0.18, 0.72, 0.46),
                        GraphNodeKind::WorkItem(Lane::InProgress) => (0.20, 0.48, 0.92),
                        GraphNodeKind::WorkItem(_) => (0.45, 0.50, 0.60),
                        GraphNodeKind::MindIdea => (0.92, 0.45, 0.12),
                    };

                    rounded_rect(cr, x, y, node.width, node.height, 10.0);
                    if matches!(node.kind, GraphNodeKind::SpaceRoot) {
                        cr.set_source_rgb(accent_r, accent_g, accent_b);
                    } else if is_dark {
                        cr.set_source_rgb(0.17, 0.18, 0.23);
                    } else {
                        cr.set_source_rgb(1.0, 1.0, 1.0);
                    }
                    let _ = cr.fill_preserve();

                    cr.set_line_width(if selected { 2.6 } else { 1.4 });
                    cr.set_source_rgba(accent_r, accent_g, accent_b, if selected { 1.0 } else { 0.65 });
                    let _ = cr.stroke();

                    // Left color accent bar on leaf cards
                    if !matches!(node.kind, GraphNodeKind::SpaceRoot) {
                        rounded_rect(cr, x + 4.0, y + 8.0, 4.0, node.height - 16.0, 2.0);
                        cr.set_source_rgb(accent_r, accent_g, accent_b);
                        let _ = cr.fill();
                    }

                    // Primary label + sublabel
                    cr.select_font_face("Sans", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
                    cr.set_font_size(12.0);
                    if matches!(node.kind, GraphNodeKind::SpaceRoot) {
                        cr.set_source_rgb(1.0, 1.0, 1.0);
                    } else if is_dark {
                        cr.set_source_rgb(0.94, 0.95, 0.98);
                    } else {
                        cr.set_source_rgb(0.10, 0.12, 0.18);
                    }
                    cr.move_to(x + 14.0, y + 20.0);
                    let _ = cr.show_text(&node.label);

                    cr.select_font_face("Sans", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Normal);
                    cr.set_font_size(10.0);
                    if matches!(node.kind, GraphNodeKind::SpaceRoot) {
                        cr.set_source_rgba(1.0, 1.0, 1.0, 0.85);
                    } else if is_dark {
                        cr.set_source_rgba(0.70, 0.74, 0.82, 0.9);
                    } else {
                        cr.set_source_rgba(0.38, 0.42, 0.50, 0.95);
                    }
                    cr.move_to(x + 14.0, y + 36.0);
                    let _ = cr.show_text(&node.sublabel);
                }

                let _ = cr.restore();
            });
        }

        let refresh = {
            let model = model.clone();
            let syncing = syncing.clone();
            let mode_graph = mode_graph.clone();
            let mode_tree = mode_tree.clone();
            let cached_layout = cached_layout.clone();
            let canvas = canvas.clone();

            move || {
                syncing.set(true);
                let mode = model.mindmap_mode();
                match mode {
                    MindmapMode::KnowledgeGraph => {
                        mode_graph.set_active(true);
                        *cached_layout.borrow_mut() =
                            layout_knowledge_graph(&model.current_space(), &model.active_items(), &model.docs());
                    }
                    MindmapMode::BrainstormTree => {
                        mode_tree.set_active(true);
                        *cached_layout.borrow_mut() =
                            layout_brainstorm_tree(&model.current_space(), &model.mind_nodes());
                    }
                }
                canvas.queue_draw();
                syncing.set(false);
            }
        };

        refresh();
        model.subscribe(refresh);

        Self { root }
    }
}

fn rounded_rect(cr: &gtk4::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let deg = std::f64::consts::PI / 180.0;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -90.0 * deg, 0.0 * deg);
    cr.arc(x + w - r, y + h - r, r, 0.0 * deg, 90.0 * deg);
    cr.arc(x + r, y + h - r, r, 90.0 * deg, 180.0 * deg);
    cr.arc(x + r, y + r, r, 180.0 * deg, 270.0 * deg);
    cr.close_path();
}
