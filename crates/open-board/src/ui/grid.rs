use gtk4::glib;
use gtk4::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::Path;

#[derive(Debug, Clone)]
enum TagKind {
    Area { name: String, inset: f64 },
    Probe { name: String, area: String, edge: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AreaRect {
    pub name: String,
    pub inset: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeRect {
    pub name: String,
    pub area: String,
    pub edge: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutFile {
    pub scale: f64,
    pub window_width: f64,
    pub window_height: f64,
    pub areas: Vec<AreaRect>,
    pub probes: Vec<ProbeRect>,
}

thread_local! {
    static TAGS: RefCell<Vec<(glib::WeakRef<gtk4::Widget>, TagKind)>> = const { RefCell::new(Vec::new()) };
}

/// Marks a container widget as a layout area with a symmetric horizontal inset in px.
pub fn mark_area(widget: &impl IsA<gtk4::Widget>, name: &str, inset_px: i32) {
    let w: gtk4::Widget = widget.clone().upcast();
    let weak = glib::WeakRef::new();
    weak.set(Some(&w));
    TAGS.with(|tags| {
        tags.borrow_mut().push((
            weak,
            TagKind::Area {
                name: name.to_string(),
                inset: f64::from(inset_px),
            },
        ));
    });
}

/// Marks a child widget inside an area. Probes sharing `(area, edge)` must align on one leading X edge.
/// Pass `edge = ""` for side-by-side items that intentionally do not share a leading column edge.
pub fn mark_probe(widget: &impl IsA<gtk4::Widget>, name: &str, area: &str, edge: &str) {
    let w: gtk4::Widget = widget.clone().upcast();
    let weak = glib::WeakRef::new();
    weak.set(Some(&w));
    TAGS.with(|tags| {
        tags.borrow_mut().push((
            weak,
            TagKind::Probe {
                name: name.to_string(),
                area: area.to_string(),
                edge: edge.to_string(),
            },
        ));
    });
}

pub fn collect(root: &impl IsA<gtk4::Widget>) -> LayoutFile {
    let root: gtk4::Widget = root.clone().upcast();
    let scale = f64::from(root.scale_factor().max(1));
    let mut areas = Vec::new();
    let mut probes = Vec::new();

    TAGS.with(|tags| {
        let mut list = tags.borrow_mut();
        list.retain(|(weak, _)| weak.upgrade().is_some());
        for (weak, kind) in list.iter() {
            let Some(widget) = weak.upgrade() else { continue };
            if !widget.is_visible() || !widget.is_mapped() {
                continue;
            }
            if widget != root && !widget.is_ancestor(&root) {
                continue;
            }
            let Some(bounds) = widget.compute_bounds(&root) else { continue };
            let (x, y, w, h) = (
                f64::from(bounds.x()),
                f64::from(bounds.y()),
                f64::from(bounds.width()),
                f64::from(bounds.height()),
            );
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            match kind {
                TagKind::Area { name, inset } => areas.push(AreaRect {
                    name: name.clone(),
                    inset: *inset,
                    x,
                    y,
                    width: w,
                    height: h,
                }),
                TagKind::Probe { name, area, edge } => probes.push(ProbeRect {
                    name: name.clone(),
                    area: area.clone(),
                    edge: edge.clone(),
                    x,
                    y,
                    width: w,
                    height: h,
                }),
            }
        }
    });

    LayoutFile {
        scale,
        window_width: f64::from(root.width()),
        window_height: f64::from(root.height()),
        areas,
        probes,
    }
}

pub fn write_layout(root: &impl IsA<gtk4::Widget>, path: impl AsRef<Path>) -> std::io::Result<()> {
    let layout = collect(root);
    let json = serde_json::to_string_pretty(&layout).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, json)
}

pub fn overlay_enabled() -> bool {
    std::env::var("APP_GRID").as_deref() == Ok("1")
}

/// Creates a transparent, click-through `DrawingArea` that paints an 8 px grid,
/// blue area bounds + dashed insets, and deep-pink probe bounds when `APP_GRID=1`.
pub fn build_overlay(root: &impl IsA<gtk4::Widget>) -> gtk4::DrawingArea {
    let root_weak = glib::WeakRef::new();
    let root_widget: gtk4::Widget = root.clone().upcast();
    root_weak.set(Some(&root_widget));

    let area = gtk4::DrawingArea::new();
    area.set_can_target(false);
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_visible(overlay_enabled());

    area.set_draw_func(move |_, cr, width, height| {
        if !overlay_enabled() {
            return;
        }
        let Some(root_w) = root_weak.upgrade() else { return };
        let w = f64::from(width);
        let h = f64::from(height);

        // 8 px subtle grid lines
        cr.set_source_rgba(1.0, 0.0, 0.5, 0.14);
        cr.set_line_width(1.0);
        let mut x = 0.0;
        while x < w {
            cr.move_to(x + 0.5, 0.0);
            cr.line_to(x + 0.5, h);
            x += 8.0;
        }
        let mut y = 0.0;
        while y < h {
            cr.move_to(0.0, y + 0.5);
            cr.line_to(w, y + 0.5);
            y += 8.0;
        }
        let _ = cr.stroke();

        let layout = collect(&root_w);

        // Areas in DodgerBlue + dashed horizontal inset lines
        for a in &layout.areas {
            cr.set_dash(&[], 0.0);
            cr.set_source_rgba(0.12, 0.56, 1.0, 0.85);
            cr.set_line_width(1.0);
            cr.rectangle(a.x + 0.5, a.y + 0.5, a.width - 1.0, a.height - 1.0);
            let _ = cr.stroke();

            if a.inset > 0.0 && a.width > 2.0 * a.inset {
                cr.set_dash(&[4.0, 4.0], 0.0);
                cr.rectangle(
                    a.x + a.inset + 0.5,
                    a.y + 0.5,
                    a.width - 2.0 * a.inset - 1.0,
                    a.height - 1.0,
                );
                let _ = cr.stroke();
            }
        }

        // Probes in DeepPink
        cr.set_dash(&[], 0.0);
        for p in &layout.probes {
            cr.set_source_rgba(1.0, 0.08, 0.58, 0.9);
            cr.set_line_width(1.0);
            cr.rectangle(p.x + 0.5, p.y + 0.5, p.width - 1.0, p.height - 1.0);
            let _ = cr.stroke();
        }
    });

    area
}
