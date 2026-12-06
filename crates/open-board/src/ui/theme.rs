use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct AccentChoice {
    pub id: &'static str,
    pub name: &'static str,
    pub hex: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct OmarchyPalette {
    pub mode: String,
    pub accent: String,
    pub background: String,
    pub darker_background: String,
    pub lighter_background: String,
    pub foreground: String,
    pub radius_px: i32,
}

pub const ACCENTS: &[AccentChoice] = &[
    AccentChoice { id: "system", name: "System default", hex: None },
    AccentChoice { id: "omarchy", name: "Omarchy live theme", hex: None },
    AccentChoice { id: "blue", name: "Blue", hex: Some("#3584e4") },
    AccentChoice { id: "purple", name: "Purple", hex: Some("#9141ac") },
    AccentChoice { id: "pink", name: "Pink", hex: Some("#d56199") },
    AccentChoice { id: "red", name: "Red", hex: Some("#e01b24") },
    AccentChoice { id: "orange", name: "Orange", hex: Some("#e66100") },
    AccentChoice { id: "green", name: "Green", hex: Some("#2ec27e") },
    AccentChoice { id: "teal", name: "Teal", hex: Some("#2190a4") },
    AccentChoice { id: "slate", name: "Slate", hex: Some("#5e5c64") },
];

pub const MODES: &[(&str, &str)] = &[
    ("system", "Follow desktop"),
    ("omarchy", "Follow Omarchy theme"),
    ("light", "Light"),
    ("dark", "Dark"),
];

thread_local! {
    static CSS_PROVIDER: RefCell<Option<gtk4::CssProvider>> = const { RefCell::new(None) };
    static OMARCHY_MONITORS: RefCell<Vec<gio::FileMonitor>> = const { RefCell::new(Vec::new()) };
}

pub fn omarchy_colors_path() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".local/state/omarchy/current/theme/colors.toml")
}

/// Reads `~/.local/state/omarchy/current/theme/colors.toml` (supporting quoted, bare, or commented values)
/// and queries Hyprland's `decoration:rounding` when available.
pub fn read_omarchy_palette() -> Option<OmarchyPalette> {
    let content = std::fs::read_to_string(omarchy_colors_path()).ok()?;
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        // Wait: colors start with `#`, so split on `=` first and strip trailing comments outside quotes!
        let _ = line;
        let Some((k, rhs)) = raw_line.split_once('=') else { continue };
        let key = k.trim();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        let rhs = rhs.trim();
        let val = if let Some(stripped) = rhs.strip_prefix('"') {
            stripped.split('"').next().unwrap_or("").trim()
        } else if let Some(stripped) = rhs.strip_prefix('\'') {
            stripped.split('\'').next().unwrap_or("").trim()
        } else {
            rhs.split_whitespace().next().unwrap_or("").trim()
        };
        if !val.is_empty() {
            map.insert(key.to_string(), val.to_string());
        }
    }
    let accent = map.get("accent")?.clone();
    let mode = map.get("mode").cloned().unwrap_or_else(|| "dark".to_string());
    let background = map.get("background").cloned().unwrap_or_else(|| {
        if mode == "light" { "#fafafa".to_string() } else { "#1e1e2e".to_string() }
    });
    let darker_background = map
        .get("darker_background")
        .or_else(|| map.get("dark_background"))
        .cloned()
        .unwrap_or_else(|| background.clone());
    let lighter_background = map
        .get("lighter_background")
        .cloned()
        .unwrap_or_else(|| background.clone());
    let foreground = map.get("foreground").cloned().unwrap_or_else(|| {
        if mode == "light" { "#212121".to_string() } else { "#cdd6f4".to_string() }
    });
    let radius_px = read_hyprland_rounding().unwrap_or(8);

    Some(OmarchyPalette {
        mode,
        accent,
        background,
        darker_background,
        lighter_background,
        foreground,
        radius_px,
    })
}

fn read_hyprland_rounding() -> Option<i32> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return None;
    }
    let out = Command::new("hyprctl")
        .args(["getoption", "decoration:rounding", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    v.get("int").and_then(|n| n.as_i64()).map(|n| n.clamp(0, 24) as i32)
}

fn contrast_fg_for_hex(hex: &str) -> &'static str {
    let h = hex.trim_start_matches('#');
    if h.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        )
    {
        let luma = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
        if luma > 155.0 {
            return "#111111";
        }
    }
    "#ffffff"
}

pub fn apply(mode: &str, accent_id: &str) {
    let omarchy = read_omarchy_palette();
    let style_manager = adw::StyleManager::default();

    let effective_mode = match mode {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        "omarchy" => match omarchy.as_ref().map(|p| p.mode.as_str()) {
            Some("light") => adw::ColorScheme::ForceLight,
            Some(_) => adw::ColorScheme::ForceDark,
            None => adw::ColorScheme::Default,
        },
        _ => adw::ColorScheme::Default,
    };
    style_manager.set_color_scheme(effective_mode);

    let mut css = String::from(
        ".bala-card {
            background-color: var(--card-bg-color);
            border-radius: var(--bala-radius, 12px);
            border: 1px solid color-mix(in srgb, currentColor 10%, transparent);
        }
        .bala-pill {
            border-radius: 999px;
            padding: 2px 8px;
            font-size: 0.85em;
            font-weight: 600;
            background-color: color-mix(in srgb, var(--accent-bg-color) 16%, transparent);
            color: var(--accent-color);
        }
        .ob-selected {
            outline: 2px solid var(--accent-bg-color);
            outline-offset: -2px;
        }
        .ob-key {
            font-family: monospace;
            font-size: 0.85em;
            opacity: 0.7;
        }
        .ob-metric {
            font-size: 2em;
            font-weight: 800;
        }
        .ob-space-pill {
            border-radius: 999px;
            padding: 2px 8px;
            font-weight: 700;
            font-size: 0.85em;
            background-color: var(--accent-bg-color);
            color: var(--accent-fg-color);
        }
        .ob-ai-hero {
            background-image: linear-gradient(135deg,
                color-mix(in srgb, var(--accent-bg-color) 18%, var(--card-bg-color)),
                var(--card-bg-color));
            border-radius: var(--bala-radius, 12px);
            border: 1px solid color-mix(in srgb, var(--accent-bg-color) 35%, transparent);
        }
        .ob-ai-badge {
            border-radius: 999px;
            padding: 2px 10px;
            font-size: 0.8em;
            font-weight: 700;
            background-color: var(--accent-bg-color);
            color: var(--accent-fg-color);
        }\n",
    );

    if accent_id == "omarchy"
        && let Some(pal) = &omarchy
    {
        let fg = contrast_fg_for_hex(&pal.accent);
        let apply_surfaces = mode == "omarchy";
        css.push_str(&format!(
            ":root {{
                --accent-bg-color: {accent};
                --accent-color: {accent};
                --accent-fg-color: {fg};
                --bala-radius: {radius}px;
            }}\n",
            accent = pal.accent,
            fg = fg,
            radius = pal.radius_px,
        ));
        if apply_surfaces {
            css.push_str(&format!(
                ":root {{
                    --window-bg-color: {bg};
                    --window-fg-color: {text_fg};
                    --view-bg-color: {lighter};
                    --headerbar-bg-color: {darker};
                    --sidebar-bg-color: {darker};
                    --card-bg-color: {lighter};
                }}\n",
                bg = pal.background,
                text_fg = pal.foreground,
                lighter = pal.lighter_background,
                darker = pal.darker_background,
            ));
        }
    } else if let Some(choice) = ACCENTS.iter().find(|c| c.id == accent_id)
        && let Some(hex) = choice.hex
    {
        let fg = contrast_fg_for_hex(hex);
        css.push_str(&format!(
            ":root {{
                --accent-bg-color: {hex};
                --accent-color: {hex};
                --accent-fg-color: {fg};
            }}\n"
        ));
    }

    CSS_PROVIDER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let provider = slot.get_or_insert_with(|| {
            let p = gtk4::CssProvider::new();
            if let Some(display) = gdk::Display::default() {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &p,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
            p
        });
        provider.load_from_string(&css);
    });
}

/// Watches `~/.local/state/omarchy/current` via GIO file events (no polling) so theme
/// switches via `omarchy theme set` update the app live.
pub fn watch_omarchy_live(on_change: impl Fn() + 'static) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return };
    let current_dir = home.join(".local/state/omarchy/current");
    let theme_dir = current_dir.join("theme");
    let cb = std::rc::Rc::new(on_change);

    OMARCHY_MONITORS.with(|monitors| {
        let mut list = monitors.borrow_mut();
        list.clear();
        for dir in [current_dir, theme_dir] {
            if !dir.exists() {
                continue;
            }
            let file = gio::File::for_path(&dir);
            if let Ok(mon) = file.monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE) {
                let cb = cb.clone();
                mon.connect_changed(move |_, _, _, event| {
                    if matches!(
                        event,
                        gio::FileMonitorEvent::Changed
                            | gio::FileMonitorEvent::Created
                            | gio::FileMonitorEvent::ChangesDoneHint
                            | gio::FileMonitorEvent::Moved
                    ) {
                        let cb = cb.clone();
                        glib::idle_add_local_once(move || cb());
                    }
                });
                list.push(mon);
            }
        }
    });
}
