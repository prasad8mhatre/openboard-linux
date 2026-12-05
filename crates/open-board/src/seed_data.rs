use open_board_core::{Item, ItemStore};

/// Populates an empty test database with realistic sample items when `APP_SEED=1`.
pub fn seed_if_requested(store: &ItemStore) {
    if std::env::var("APP_SEED").as_deref() != Ok("1") {
        return;
    }
    if !crate::app_paths::is_test_store() {
        return;
    }
    if store.count().unwrap_or(1) > 0 {
        return;
    }

    let samples = [
        (
            "Wire live Omarchy colors.toml watcher",
            "React to GIO directory monitor events without polling timers.",
            true,
            1_730_000_500,
        ),
        (
            "Verify 4 px layout grid across light and dark modes",
            "Run tools/snap.sh, tools/grid-lint.sh, and tools/check-layout.sh before every commit.",
            true,
            1_730_000_400,
        ),
        (
            "Add XDG Desktop Portal file export",
            "Route file save dialogs through org.freedesktop.portal.FileChooser.",
            false,
            1_730_000_300,
        ),
        (
            "Check keyboard navigation and ? shortcut sheet",
            "Every action in the header bar needs a visible tooltip and accelerator.",
            false,
            1_730_000_200,
        ),
        (
            "Ship portable release tarball and Arch PKGBUILD",
            "Test the stripped release binary with --selftest before packaging.",
            false,
            1_730_000_100,
        ),
    ];

    for (title, notes, starred, ts) in samples {
        let mut item = Item::new(title, ts);
        item.notes = notes.to_string();
        item.is_starred = starred;
        let _ = store.upsert(&item);
    }
}
