use open_board_core::{BoardStore, ItemKind, Lane, Priority};

/// Seeds starter Spaces, Kanban items, Knowledgebase Wiki pages (`[[WikiLinks]]`),
/// and Mindmap brainstorm trees when empty.
pub fn seed_if_requested(store: &BoardStore) {
    let is_test = crate::app_paths::is_test_store();
    if is_test && std::env::var("APP_SEED").as_deref() != Ok("1") {
        return;
    }
    if store.count().unwrap_or(1) == 0 {
        populate_starter_items(store);
    }
    if store.docs_count().unwrap_or(1) == 0 {
        populate_starter_docs_and_mindmaps(store);
    }
}

pub fn populate_starter_items(store: &BoardStore) {
    use ItemKind::*;
    use Lane::*;
    use Priority::*;

    #[allow(clippy::type_complexity)]
    let samples: &[(&str, &str, Lane, Lane, ItemKind, Priority, &str, &str, &str, bool)] = &[
        ("WEB", "Write the About page", Todo, Done, Task, Medium, "Portfolio", "Content", "Short bio, photo, and links. See [[Site Architecture]].", false),
        ("WEB", "Pick a typeface pairing", Backlog, Done, Task, Low, "Portfolio", "Design", "Bricolage Grotesque + Inter in [[Design Tokens]].", false),
        ("WEB", "Draft three case studies", Todo, InProgress, Task, High, "Portfolio", "Content", "One per shipped project.", false),
        ("WEB", "Fix the HTTPS redirect loop", Todo, InProgress, Bug, Urgent, "Launch", "Bug", "Tracked in [[Launch Runbook]].\n```nginx\nreturn 301 https://$host$request_uri;\n```", false),
        ("WEB", "Lighthouse score above 95", Backlog, Backlog, Task, High, "Launch", "", "", false),
        ("WEB", "Set up RSS feed", Backlog, Backlog, Idea, Low, "Blog", "Content", "", false),
        ("WEB", "Contact page", Todo, Todo, Task, Medium, "Launch", "Design", "Form posts to a mailto: fallback.", true),
        ("WEB", "Dark mode for the blog", Backlog, Todo, Idea, Medium, "Blog", "Design", "Follow [[Design Tokens]] and the Omarchy palette.", true),
        ("READ", "Designing Data-Intensive Applications", Todo, InProgress, Task, Medium, "Books", "Systems", "Chapter 7 notes in [[Distributed Systems Notes]].", true),
        ("READ", "The Rust Book chapter 16", Backlog, Todo, Task, Low, "Books", "Rust", "", false),
        ("READ", "Notes on Wayland protocols", Backlog, Backlog, Idea, Low, "Articles", "Linux", "", false),
        ("MOVE", "Book movers for Dec 20", Todo, Todo, Task, Urgent, "Logistics", "Admin", "Compare 3 insured crews in [[Moving Master Plan]].", true),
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

pub fn populate_starter_docs_and_mindmaps(store: &BoardStore) {
    let ts = 1_733_320_000_i64;

    // WEB Knowledgebase pages with bidirectional [[WikiLinks]] to tasks & sibling docs
    if let Ok(arch) = store.add_doc(
        "WEB",
        None,
        "🧭",
        "Site Architecture",
        "architecture, ssg",
        "> [!NOTE] Single-Source Second Brain\n\
         > Replaces Notion docs & Obsidian vaults right alongside your Kanban board.\n\n\
         ## Connected Pages & Tasks\n\
         - Visual tokens live in [[Design Tokens]]\n\
         - Production checklist lives in [[Launch Runbook]]\n\
         - Active tasks: [[WEB-1]], [[WEB-3]], [[WEB-8]]\n\n\
         ## Principles\n\
         - [x] Static HTML + zero client-side tracking\n\
         - [ ] Sub-50 ms page transitions\n",
        ts,
    ) {
        let _ = store.add_doc(
            "WEB",
            Some(arch.id.clone()),
            "🎨",
            "Design Tokens",
            "design, css, omarchy",
            "> [!TIP] Theme Harmony\n\
             > Syncs with [[Site Architecture]] and drives [[WEB-2]] + [[WEB-8]].\n\n\
             ## Typography & Grid\n\
             - 4 px spacing scale (`4, 8, 12, 16, 24, 36`)\n\
             - Dark & light surfaces tested automatically\n",
            ts + 100,
        );
    }
    let _ = store.add_doc(
        "WEB",
        None,
        "🚀",
        "Launch Runbook",
        "ops, dns, tls",
        "> [!WARNING] Blocker Before Cutover\n\
         > Resolve [[WEB-4]] (`HTTPS redirect loop`) and verify [[WEB-5]] before flipping DNS.\n\n\
         ## Cutover Steps\n\
         - [x] Provision TLS cert\n\
         - [ ] Fix nginx redirect rule in [[WEB-4]]\n\
         - [ ] Verify [[Site Architecture]] routes\n",
        ts + 200,
    );

    // READ Knowledgebase
    let _ = store.add_doc(
        "READ",
        None,
        "📚",
        "Distributed Systems Notes",
        "consensus, storage, wal",
        "> [!NOTE] Book Synthesis\n\
         > Companion vault note for [[READ-9]] and [[READ-10]].\n\n\
         ## Key Mental Models\n\
         - Write-ahead logs (WAL) give single-writer SQLite high read concurrency\n\
         - Idempotent retries beat distributed two-phase commit\n",
        ts + 300,
    );

    // MOVE Knowledgebase
    let _ = store.add_doc(
        "MOVE",
        None,
        "🏠",
        "Moving Master Plan",
        "home, logistics, checklist",
        "> [!NOTE] Apartment Move HQ\n\
         > Central hub linking [[MOVE-12]], [[MOVE-13]], and [[MOVE-14]].\n\n\
         ## Day-Of Checklist\n\
         - [x] Lease signed & keys verified\n\
         - [ ] Confirm crew arrival window ([[MOVE-12]])\n\
         - [ ] Essentials box stays in car, not moving truck\n",
        ts + 400,
    );

    // Starter Brainstorm Mindmaps per Space
    if let Ok(root) = store.add_mind_node("WEB", None, "Personal Website 2.0", "#3e63dd", None, ts) {
        let _ = store.add_mind_node("WEB", Some(root.id.clone()), "Case Studies Showcase", "#12a594", Some("WEB-3".into()), ts + 10);
        let _ = store.add_mind_node("WEB", Some(root.id.clone()), "Omarchy Dark Theme", "#8e4ec6", Some("WEB-8".into()), ts + 20);
        let _ = store.add_mind_node("WEB", Some(root.id.clone()), "Interactive RSS Garden", "#f76b15", Some("WEB-6".into()), ts + 30);
    }
    if let Ok(root) = store.add_mind_node("READ", None, "2026 Engineering Mastery", "#12a594", None, ts + 40) {
        let _ = store.add_mind_node("READ", Some(root.id.clone()), "Storage Engines & WAL", "#3e63dd", Some("READ-9".into()), ts + 50);
        let _ = store.add_mind_node("READ", Some(root.id.clone()), "Wayland Compositors", "#8e4ec6", Some("READ-11".into()), ts + 60);
    }
    if let Ok(root) = store.add_mind_node("MOVE", None, "Smooth Apartment Move", "#f76b15", None, ts + 70) {
        let _ = store.add_mind_node("MOVE", Some(root.id.clone()), "Movers & Elevator Slot", "#e5484d", Some("MOVE-12".into()), ts + 80);
        let _ = store.add_mind_node("MOVE", Some(root.id.clone()), "Kitchen & Fragiles", "#3e63dd", Some("MOVE-13".into()), ts + 90);
        let _ = store.add_mind_node("MOVE", Some(root.id.clone()), "Fiber ISP Cutover", "#12a594", Some("MOVE-14".into()), ts + 100);
    }
}
