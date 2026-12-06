use open_board_core::{BoardStore, ItemKind, Lane, Priority};

/// Seeds starter Spaces & realistic items either when `APP_SEED=1` on a test store
/// OR on a brand-new empty user database at first launch so every Space (`WEB`, `READ`, `MOVE`)
/// opens ready to explore immediately.
pub fn seed_if_requested(store: &BoardStore) {
    let is_test = crate::app_paths::is_test_store();
    if is_test && std::env::var("APP_SEED").as_deref() != Ok("1") {
        return;
    }
    if store.count().unwrap_or(1) > 0 {
        return;
    }
    populate_starter_items(store);
}

pub fn populate_starter_items(store: &BoardStore) {
    use ItemKind::*;
    use Lane::*;
    use Priority::*;

    #[allow(clippy::type_complexity)]
    let samples: &[(&str, &str, Lane, Lane, ItemKind, Priority, &str, &str, &str, bool)] = &[
        ("WEB", "Write the About page", Todo, Done, Task, Medium, "Portfolio", "Content", "Short bio, photo, and links.", false),
        ("WEB", "Pick a typeface pairing", Backlog, Done, Task, Low, "Portfolio", "Design", "Bricolage Grotesque + Inter.", false),
        ("WEB", "Draft three case studies", Todo, InProgress, Task, High, "Portfolio", "Content", "One per shipped project.", false),
        ("WEB", "Fix the HTTPS redirect loop", Todo, InProgress, Bug, Urgent, "Launch", "Bug", "```nginx\nreturn 301 https://$host$request_uri;\n```", false),
        ("WEB", "Lighthouse score above 95", Backlog, Backlog, Task, High, "Launch", "", "", false),
        ("WEB", "Set up RSS feed", Backlog, Backlog, Idea, Low, "Blog", "Content", "", false),
        ("WEB", "Contact page", Todo, Todo, Task, Medium, "Launch", "Design", "Form posts to a mailto: fallback.", true),
        ("WEB", "Dark mode for the blog", Backlog, Todo, Idea, Medium, "Blog", "Design", "Follow `prefers-color-scheme` and the Omarchy palette.", true),
        ("READ", "Designing Data-Intensive Applications", Todo, InProgress, Task, Medium, "Books", "Systems", "Chapter 7: transactions.", true),
        ("READ", "The Rust Book chapter 16", Backlog, Todo, Task, Low, "Books", "Rust", "", false),
        ("READ", "Notes on Wayland protocols", Backlog, Backlog, Idea, Low, "Articles", "Linux", "", false),
        ("MOVE", "Book movers for Dec 20", Todo, Todo, Task, Urgent, "Logistics", "Admin", "Compare 3 insured local crews.", true),
        ("MOVE", "Pack kitchen & fragile boxes", Todo, InProgress, Task, High, "Packing", "Home", "Label fragile glassware clearly.", false),
        ("MOVE", "Transfer fiber internet contract", Backlog, Backlog, Task, High, "Utilities", "Admin", "Schedule technician 48h prior.", false),
        ("MOVE", "Meter readings & key handover", Backlog, Done, Task, Medium, "Logistics", "Checklist", "Signed lease walkthrough complete.", false),
    ];

    let mut ts = 1_733_300_000_i64;
    for (prefix, title, start, end, kind, prio, module, labels, notes, pinned) in samples {
        ts += 600;
        let Ok(item) = store.add_item(prefix, title, *start, *kind, *prio, module, labels, notes, "user", ts) else {
            continue;
        };
        let mut lane = *start;
        while lane != *end {
            lane = lane.next();
            ts += 300;
            let _ = store.move_lane(&item.key, lane, "agent", ts);
        }
        if *pinned
            && let Ok(Some(mut fresh)) = store.find_by_key_or_id(&item.key)
        {
            fresh.is_pinned = true;
            ts += 60;
            let _ = store.update_item(&fresh, "user", "Pinned", ts);
        }
    }

    ts += 600;
    if let Ok(old) = store.add_item("WEB", "Old landing hero copy", Done, Task, Low, "Launch", "Content", "", "user", ts) {
        let _ = store.set_archived(&old.key, true, "user", ts + 60);
    }
}
