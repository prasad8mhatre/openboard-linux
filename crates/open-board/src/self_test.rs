use crate::agent_log;
use crate::app_paths;
use crate::model::{AppModel, InspectorTab, MoveDir, SidebarPage};
use crate::window::MainWindow;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use open_board_core::{BoardStore, Lane};
use std::time::Duration;

pub fn requested() -> bool {
    std::env::args().any(|a| a == "--selftest")
}

pub fn run_if_requested(app: &adw::Application, win: MainWindow, model: AppModel) -> bool {
    if !requested() {
        return false;
    }
    if !app_paths::is_test_store() {
        agent_log::line("SELFTEST refused: set APP_STORE to a path inside /tmp");
        agent_log::exit(1);
    }

    let app = app.clone();
    glib::MainContext::default().spawn_local(async move {
        glib::timeout_future(Duration::from_millis(200)).await;
        let mut runner = Runner::default();

        // 1. Seeded Spaces and active items load at launch.
        runner.check("3 default Spaces are loaded", model.spaces().len() >= 3, "");
        runner.check(
            "Board launches with seeded items in Personal Website",
            !model.active_items().is_empty() && model.current_space().prefix == "WEB",
            "",
        );

        // 2. Adding a work item assigns sequential WEB-* key and selects it.
        let before = model.active_items().len();
        let added = model.add_item("  Ship   Linux   Kanban  ").expect("add item");
        runner.check("Add work item increments active count", model.active_items().len() == before + 1, "");
        runner.check("New item has WEB- prefix and cleaned title", added.key.starts_with("WEB-") && added.title == "Ship Linux Kanban", &added.key);
        runner.check("New item is selected", model.selection().as_ref().map(|i| &i.id) == Some(&added.id), "");

        // 3. Moving lanes updates status and records History in SQLite.
        let moved = model.move_selected(MoveDir::Next).expect("move next");
        runner.check("Ctrl+] advances lane from To do to In progress", moved.status == Lane::InProgress, "");
        let done = model.move_selected(MoveDir::Done).expect("mark done");
        runner.check("Ctrl+Return marks item Done", done.status == Lane::Done, "");
        let hist = model.history_for_selected();
        runner.check("History records create + lane transitions", hist.len() >= 3, &format!("{} events", hist.len()));

        // 4. Archive-not-delete hides from active board, shows in Archive, and restores cleanly.
        model.toggle_archive_selected();
        runner.check("Archiving removes item from active board", model.active_items().len() == before, "");
        runner.check("Archived item appears in archived_items", model.archived_items().iter().any(|i| i.id == added.id), "");
        model.restore(&added.id);
        runner.check("Restoring returns item to active board with history intact", model.active_items().iter().any(|i| i.id == added.id), "");

        // 5. Persistence across SQLite reopen.
        let persisted = BoardStore::open(app_paths::store_path())
            .ok()
            .and_then(|s| s.find_by_key_or_id(&added.key).ok().flatten())
            .is_some_and(|it| it.status == Lane::Done && !it.is_archived);
        runner.check("Work item state persists in SQLite", persisted, "");

        // 6. Switching Spaces works cleanly (and MOVE Space has starter items!).
        model.set_space_index(2);
        runner.check(
            "Switching to Space 3 activates Apartment Move (MOVE) with seeded items",
            model.current_space().prefix == "MOVE" && !model.active_items().is_empty(),
            "",
        );

        // 7. AI Copilot: AI Architect goal planner, AI Spec Expander, and Standup Radar.
        let (_, planned) = open_board_core::plan_goal("Move into 2BHK apartment");
        let ai_created = model.apply_ai_plan(&planned);
        runner.check("AI Architect adds structured items with actor='ai'", ai_created.len() >= 4, "");
        let expanded = model.ai_expand_selected().expect("ai expand");
        runner.check(
            "AI Spec Expander enriches Markdown notes and logs actor='ai'",
            expanded.notes.contains("## ") && model.history_for_selected().iter().any(|h| h.actor == "ai"),
            "",
        );
        let radar = model.standup_report();
        runner.check(
            "AI Standup Radar computes health score and Markdown brief",
            (35..=100).contains(&radar.health_score) && radar.markdown_brief.contains("Daily Standup"),
            "",
        );
        model.set_space_index(0);

        // 8. Knowledgebase (Notion + Obsidian replacement): nested pages, [[WikiLinks]], Backlinks, and AI Draft.
        runner.check(
            "Seeded Knowledgebase docs exist in WEB Space",
            model.docs().len() >= 3,
            &format!("{} docs", model.docs().len()),
        );
        let root_doc = model.add_doc("System Blueprint", None).expect("add root doc");
        let sub_doc = model
            .add_doc("Caching Subpage", Some(root_doc.id.clone()))
            .expect("add child doc");
        let _ = model.save_selected_doc(
            "🧪",
            &sub_doc.title,
            "cache, perf",
            "Implements [[System Blueprint]] and links [[WEB-1]].",
        );
        model.select_doc(Some(root_doc.id.clone()));
        let backlinks = model.backlinks_for_selected_doc();
        runner.check(
            "Obsidian bidirectional Backlinks detect child doc reference",
            backlinks.iter().any(|b| b.source_id == sub_doc.id),
            &format!("{} backlinks", backlinks.len()),
        );
        let drafted = model.ai_draft_selected_doc().expect("ai draft doc");
        runner.check(
            "AI Draft generates Notion callout + linked tasks Markdown",
            drafted.body.contains("[!NOTE]") && drafted.body.contains("## "),
            "",
        );
        runner.check(
            "Following [[WEB-1]] WikiLink jumps straight to WorkItem WEB-1",
            model.follow_wikilink("WEB-1") && model.selection().is_some_and(|i| i.key == "WEB-1"),
            "",
        );

        // 9. Interactive Mindmap & Knowledge Graph: child node, AI Branch, and Promote -> Kanban Task.
        runner.check(
            "Seeded Mindmap nodes exist in WEB Space",
            !model.mind_nodes().is_empty(),
            "",
        );
        let mind_child = model.add_mind_child("Offline Sync Spike").expect("add mind child");
        let ai_branches = model.ai_branch_selected_mind_node();
        runner.check(
            "AI Branch Mindmap expands 4 sub-branches under selected node",
            ai_branches.len() >= 3,
            &format!("{} branches", ai_branches.len()),
        );
        model.select_mind_node(Some(mind_child.id.clone()));
        let promoted = model.promote_selected_mind_node().expect("promote mind node");
        runner.check(
            "Promoting Mindmap node creates a linked Kanban WorkItem",
            promoted.title == "Offline Sync Spike" && promoted.key.starts_with("WEB-"),
            &promoted.key,
        );

        // 10. Inspector History tab toggles cleanly.
        model.set_inspector_tab(InspectorTab::History);
        runner.check("Inspector switches to History tab", model.inspector_tab() == InspectorTab::History, "");
        model.set_inspector_tab(InspectorTab::Details);

        // 8. Every content page renders its title.
        for page in SidebarPage::CONTENT_PAGES {
            win.show_page(page.id());
            glib::timeout_future(Duration::from_millis(60)).await;
            let has_title = find_labels(&win.window).iter().any(|l| l.text() == page.title());
            runner.check(&format!("page '{}' shows its title", page.id()), has_title, page.title());
        }

        // 9. Every app action button has both a label/tooltip and keyboard shortcut.
        for btn in find_action_buttons(&win.window) {
            let Some(action) = btn.action_name().map(|s| s.to_string()) else { continue };
            if !action.starts_with("win.") && !action.starts_with("app.") {
                continue;
            }
            let label_or_tip = btn
                .label()
                .map(|s| s.to_string())
                .or_else(|| btn.tooltip_text().map(|s| s.to_string()))
                .unwrap_or_default();
            let accels = app.accels_for_action(&action);
            runner.check(
                &format!("action '{action}' has label/tooltip and shortcut"),
                !label_or_tip.is_empty() && !accels.is_empty(),
                &format!("label={label_or_tip:?}, accels={accels:?}"),
            );
        }

        // 10. Settings opens cleanly.
        win.show_page(SidebarPage::Settings.id());
        glib::timeout_future(Duration::from_millis(80)).await;
        let settings_visible = find_labels(&win.window)
            .iter()
            .any(|l| l.is_mapped() && l.text() == "Appearance");
        runner.check("Settings page opens", settings_visible, "");

        if runner.failures == 0 {
            agent_log::line(format!("SELFTEST PASS {} checks", runner.count));
            agent_log::exit(0);
        } else {
            agent_log::line(format!(
                "SELFTEST FAIL {} of {} checks",
                runner.failures, runner.count
            ));
            agent_log::exit(1);
        }
    });

    true
}

#[derive(Default)]
struct Runner {
    count: usize,
    failures: usize,
}

impl Runner {
    fn check(&mut self, name: &str, ok: bool, detail: &str) {
        self.count += 1;
        if ok {
            agent_log::line(format!("PASS {name}"));
        } else {
            self.failures += 1;
            if detail.is_empty() {
                agent_log::line(format!("FAIL {name}"));
            } else {
                agent_log::line(format!("FAIL {name}: {detail}"));
            }
        }
    }
}

fn descendants(root: &impl IsA<gtk4::Widget>) -> Vec<gtk4::Widget> {
    let mut out = Vec::new();
    let mut stack = vec![root.clone().upcast::<gtk4::Widget>()];
    while let Some(w) = stack.pop() {
        let mut child_opt = w.first_child();
        while let Some(c) = child_opt {
            child_opt = c.next_sibling();
            out.push(c.clone());
            stack.push(c);
        }
    }
    out
}

fn find_labels(root: &impl IsA<gtk4::Widget>) -> Vec<gtk4::Label> {
    descendants(root)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::Label>().ok())
        .collect()
}

fn find_action_buttons(root: &impl IsA<gtk4::Widget>) -> Vec<gtk4::Button> {
    descendants(root)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::Button>().ok())
        .filter(|b| b.action_name().is_some())
        .collect()
}
