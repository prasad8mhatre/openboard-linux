use open_board_core::{Item, ItemStore, Prefs};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarPage {
    All,
    Starred,
    Settings,
}

impl SidebarPage {
    pub const CONTENT_PAGES: [SidebarPage; 2] = [SidebarPage::All, SidebarPage::Starred];
    pub const ALL_PAGES: [SidebarPage; 3] = [SidebarPage::All, SidebarPage::Starred, SidebarPage::Settings];

    pub fn id(self) -> &'static str {
        match self {
            SidebarPage::All => "all",
            SidebarPage::Starred => "starred",
            SidebarPage::Settings => "settings",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SidebarPage::All => "All items",
            SidebarPage::Starred => "Starred",
            SidebarPage::Settings => "Settings",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            SidebarPage::All => "view-list-symbolic",
            SidebarPage::Starred => "starred-symbolic",
            SidebarPage::Settings => "emblem-system-symbolic",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "all" => Some(Self::All),
            "starred" => Some(Self::Starred),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

struct State {
    store: ItemStore,
    prefs: Prefs,
    items: Vec<Item>,
    page: SidebarPage,
    selected_id: Option<String>,
    search_query: String,
    listeners: Vec<Box<dyn Fn()>>,
}

#[derive(Clone)]
pub struct AppModel {
    inner: Rc<RefCell<State>>,
}

impl AppModel {
    pub fn new(store: ItemStore, prefs: Prefs) -> Self {
        let items = store.all().unwrap_or_default();
        let selected_id = items.first().map(|i| i.id.clone());
        Self {
            inner: Rc::new(RefCell::new(State {
                store,
                prefs,
                items,
                page: SidebarPage::All,
                selected_id,
                search_query: String::new(),
                listeners: Vec::new(),
            })),
        }
    }

    pub fn subscribe(&self, listener: impl Fn() + 'static) {
        self.inner.borrow_mut().listeners.push(Box::new(listener));
    }

    fn notify(&self) {
        let count = self.inner.borrow().listeners.len();
        for idx in 0..count {
            let cb_ptr = {
                let borrow = self.inner.borrow();
                &*borrow.listeners[idx] as *const dyn Fn()
            };
            // Listeners live for the lifetime of the window and are never removed.
            unsafe { (*cb_ptr)() };
        }
    }

    pub fn page(&self) -> SidebarPage {
        self.inner.borrow().page
    }

    pub fn set_page(&self, page: SidebarPage) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            if s.page == page {
                false
            } else {
                s.page = page;
                true
            }
        };
        if changed {
            self.ensure_valid_selection_silent();
            self.notify();
        }
    }

    pub fn items(&self) -> Vec<Item> {
        self.inner.borrow().items.clone()
    }

    pub fn visible_items(&self) -> Vec<Item> {
        let s = self.inner.borrow();
        let q = s.search_query.trim().to_lowercase();
        s.items
            .iter()
            .filter(|i| match s.page {
                SidebarPage::Starred => i.is_starred,
                _ => true,
            })
            .filter(|i| {
                q.is_empty()
                    || i.title.to_lowercase().contains(&q)
                    || i.notes.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    pub fn set_search_query(&self, query: &str) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            if s.search_query == query {
                false
            } else {
                s.search_query = query.to_string();
                true
            }
        };
        if changed {
            self.ensure_valid_selection_silent();
            self.notify();
        }
    }

    pub fn selection(&self) -> Option<Item> {
        let visible = self.visible_items();
        let sel_id = self.inner.borrow().selected_id.clone()?;
        visible.into_iter().find(|i| i.id == sel_id)
    }

    pub fn select(&self, id: Option<String>) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            if s.selected_id == id {
                false
            } else {
                s.selected_id = id;
                true
            }
        };
        if changed {
            self.notify();
        }
    }

    pub fn add_item(&self, raw_title: &str) -> Item {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let mut item = Item::new(raw_title, now);
        {
            let mut s = self.inner.borrow_mut();
            if s.page == SidebarPage::Starred {
                item.is_starred = true;
            }
            let _ = s.store.upsert(&item);
            s.items = s.store.all().unwrap_or_default();
            s.selected_id = Some(item.id.clone());
        }
        self.notify();
        item
    }

    pub fn set_starred(&self, id: &str, starred: bool) {
        let updated = {
            let mut s = self.inner.borrow_mut();
            if let Some(existing) = s.items.iter_mut().find(|i| i.id == id) {
                existing.is_starred = starred;
                let clone = existing.clone();
                let _ = s.store.upsert(&clone);
                true
            } else {
                false
            }
        };
        if updated {
            self.ensure_valid_selection_silent();
            self.notify();
        }
    }

    pub fn update_item(&self, id: &str, raw_title: &str, notes: &str) {
        let updated = {
            let mut s = self.inner.borrow_mut();
            if let Some(existing) = s.items.iter_mut().find(|i| i.id == id) {
                let clean = open_board_core::ItemTitle::clean(raw_title);
                if existing.title == clean && existing.notes == notes {
                    return;
                }
                existing.title = clean;
                existing.notes = notes.to_string();
                let clone = existing.clone();
                let _ = s.store.upsert(&clone);
                true
            } else {
                false
            }
        };
        if updated {
            self.notify();
        }
    }

    pub fn delete_item(&self, id: &str) {
        let visible_before = self.visible_items();
        let next_sel = visible_before
            .iter()
            .position(|i| i.id == id)
            .and_then(|idx| {
                visible_before
                    .get(idx + 1)
                    .or_else(|| idx.checked_sub(1).and_then(|p| visible_before.get(p)))
                    .map(|i| i.id.clone())
            });
        {
            let mut s = self.inner.borrow_mut();
            let _ = s.store.delete(id);
            s.items = s.store.all().unwrap_or_default();
            if s.selected_id.as_deref() == Some(id) {
                s.selected_id = next_sel;
            }
        }
        self.ensure_valid_selection_silent();
        self.notify();
    }

    pub fn prefs(&self) -> Prefs {
        self.inner.borrow().prefs.clone()
    }

    pub fn set_prefs(&self, prefs: Prefs) {
        {
            let mut s = self.inner.borrow_mut();
            if s.prefs == prefs {
                return;
            }
            let _ = prefs.save(crate::app_paths::prefs_path());
            s.prefs = prefs.clone();
        }
        crate::ui::theme::apply(&prefs.theme_mode, &prefs.accent);
        self.notify();
    }

    fn ensure_valid_selection_silent(&self) {
        let visible = self.visible_items();
        let mut s = self.inner.borrow_mut();
        let valid = s
            .selected_id
            .as_ref()
            .is_some_and(|id| visible.iter().any(|i| &i.id == id));
        if !valid {
            s.selected_id = visible.first().map(|i| i.id.clone());
        }
    }
}
