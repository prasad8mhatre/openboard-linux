use crate::agent_log;
use crate::app_paths;
use crate::model::{AppModel, SidebarPage};
use crate::window::MainWindow;
use open_board_core::ItemStore;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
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

        // 1. Launch page shows stored items immediately.
        let expected_initial = model
            .items()
            .iter()
            .filter(|i| model.page() != SidebarPage::Starred || i.is_starred)
            .count();
        runner.check(
            "the first page shows stored items at launch",
            model.visible_items().len() == expected_initial,
            &format!("{} shown, {} expected", model.visible_items().len(), expected_initial),
        );

        // 2. Adding an item cleans its title, selects it, and saves to SQLite.
        win.show_page(SidebarPage::All.id());
        let before = model.items().len();
        let added = model.add_item("  Buy   oat   milk  ");
        runner.check("New item adds one item", model.items().len() == before + 1, "");
        runner.check(
            "the new item becomes selected",
            model.selection().as_ref().map(|i| &i.id) == Some(&added.id),
            "",
        );
        runner.check(
            "item titles are cleaned",
            added.title == "Buy oat milk",
            &added.title,
        );

        // 3. Starring persists across SQLite reopen.
        model.set_starred(&added.id, true);
        let persisted = ItemStore::open(app_paths::store_path())
            .ok()
            .and_then(|s| s.all().ok())
            .is_some_and(|all| all.iter().any(|i| i.id == added.id && i.is_starred));
        runner.check("starring is saved to SQLite", persisted, "");

        // 4. Adding from Starred auto-stars and shows on Starred.
        win.show_page(SidebarPage::Starred.id());
        glib::timeout_future(Duration::from_millis(60)).await;
        let starred_item = model.add_item("Starred directly");
        runner.check(
            "New item on Starred is starred and visible",
            starred_item.is_starred && model.visible_items().iter().any(|i| i.id == starred_item.id),
            "",
        );

        // 5. Deleting removes items cleanly.
        model.delete_item(&starred_item.id);
        model.delete_item(&added.id);
        runner.check("deleting removes the test items", model.items().len() == before, "");

        // 6. Every content page renders its title label in the widget tree.
        for page in SidebarPage::CONTENT_PAGES {
            win.show_page(page.id());
            glib::timeout_future(Duration::from_millis(60)).await;
            let has_title = find_labels(&win.window).iter().any(|l| l.text() == page.title());
            runner.check(
                &format!("page '{}' shows its title", page.id()),
                has_title,
                page.title(),
            );
        }

        // 7. Every app action button in the window has both a tooltip/label and a registered shortcut.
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
                &format!("action '{action}' has a label/tooltip and keyboard shortcut"),
                !label_or_tip.is_empty() && !accels.is_empty(),
                &format!("label={label_or_tip:?}, accels={accels:?}"),
            );
        }

        // 8. Settings opens and renders its heading.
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
