use open_board_core::{
    Backlink, BoardStore, DocPage, HistoryEvent, ItemKind, Lane, MindNode, Prefs, Priority, Space,
    WorkItem,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarPage {
    Overview,
    Board,
    List,
    Knowledge,
    Mindmap,
    Modules,
    Copilot,
    Archive,
    Settings,
}

impl SidebarPage {
    pub const CONTENT_PAGES: [SidebarPage; 8] = [
        SidebarPage::Overview,
        SidebarPage::Board,
        SidebarPage::List,
        SidebarPage::Knowledge,
        SidebarPage::Mindmap,
        SidebarPage::Modules,
        SidebarPage::Copilot,
        SidebarPage::Archive,
    ];
    pub const ALL_PAGES: [SidebarPage; 9] = [
        SidebarPage::Overview,
        SidebarPage::Board,
        SidebarPage::List,
        SidebarPage::Knowledge,
        SidebarPage::Mindmap,
        SidebarPage::Modules,
        SidebarPage::Copilot,
        SidebarPage::Archive,
        SidebarPage::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Board => "board",
            Self::List => "list",
            Self::Knowledge => "knowledge",
            Self::Mindmap => "mindmap",
            Self::Modules => "modules",
            Self::Copilot => "copilot",
            Self::Archive => "archive",
            Self::Settings => "settings",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Board => "Board",
            Self::List => "List",
            Self::Knowledge => "Knowledgebase",
            Self::Mindmap => "Mindmap",
            Self::Modules => "Modules",
            Self::Copilot => "AI Copilot",
            Self::Archive => "Archive",
            Self::Settings => "Settings",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Overview => "view-grid-symbolic",
            Self::Board => "view-dual-symbolic",
            Self::List => "view-list-symbolic",
            Self::Knowledge => "accessories-dictionary-symbolic",
            Self::Mindmap => "network-workgroup-symbolic",
            Self::Modules => "folder-documents-symbolic",
            Self::Copilot => "starred-symbolic",
            Self::Archive => "folder-symbolic",
            Self::Settings => "emblem-system-symbolic",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL_PAGES.iter().copied().find(|p| p.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Details,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDir {
    Prev,
    Next,
    Done,
}

#[allow(dead_code)]
pub struct Stats {
    pub active: usize,
    pub by_lane: [usize; 4],
    pub archived: usize,
    pub done_pct: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MindmapMode {
    KnowledgeGraph,
    BrainstormTree,
}

struct State {
    store: BoardStore,
    prefs: Prefs,
    spaces: Vec<Space>,
    space_id: String,
    items: Vec<WorkItem>,
    docs: Vec<DocPage>,
    selected_doc_id: Option<String>,
    mind_nodes: Vec<MindNode>,
    selected_mind_id: Option<String>,
    mindmap_mode: MindmapMode,
    page: SidebarPage,
    selected_id: Option<String>,
    search_query: String,
    inspector_visible: bool,
    inspector_tab: InspectorTab,
    listeners: Vec<Box<dyn Fn()>>,
}

impl State {
    fn refresh(&mut self) {
        self.spaces = self.store.spaces().unwrap_or_default();
        self.items = self
            .store
            .items_for_space(&self.space_id, true)
            .unwrap_or_default();
        self.docs = self.store.docs_for_space(&self.space_id).unwrap_or_default();
        if self
            .selected_doc_id
            .as_ref()
            .is_none_or(|id| !self.docs.iter().any(|d| &d.id == id))
        {
            self.selected_doc_id = self.docs.first().map(|d| d.id.clone());
        }
        self.mind_nodes = self.store.mind_nodes_for_space(&self.space_id).unwrap_or_default();
        if self
            .selected_mind_id
            .as_ref()
            .is_none_or(|id| !self.mind_nodes.iter().any(|n| &n.id == id))
        {
            self.selected_mind_id = self.mind_nodes.first().map(|n| n.id.clone());
        }
    }
}

#[derive(Clone)]
pub struct AppModel {
    inner: Rc<RefCell<State>>,
}

impl AppModel {
    pub fn new(store: BoardStore, prefs: Prefs) -> Self {
        let spaces = store.spaces().unwrap_or_default();
        let space_id = spaces.first().map(|s| s.id.clone()).unwrap_or_else(|| "web".into());
        let items = store.items_for_space(&space_id, true).unwrap_or_default();
        let docs = store.docs_for_space(&space_id).unwrap_or_default();
        let selected_doc_id = docs.first().map(|d| d.id.clone());
        let mind_nodes = store.mind_nodes_for_space(&space_id).unwrap_or_default();
        let selected_mind_id = mind_nodes.first().map(|n| n.id.clone());
        let selected_id = items.iter().find(|i| !i.is_archived).map(|i| i.id.clone());
        Self {
            inner: Rc::new(RefCell::new(State {
                store,
                prefs,
                spaces,
                space_id,
                items,
                docs,
                selected_doc_id,
                mind_nodes,
                selected_mind_id,
                mindmap_mode: MindmapMode::KnowledgeGraph,
                page: SidebarPage::Board,
                selected_id,
                search_query: String::new(),
                inspector_visible: true,
                inspector_tab: InspectorTab::Details,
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
            // Listeners live as long as the window and are never removed.
            unsafe { (*cb_ptr)() };
        }
    }

    /// Runs a store mutation, reloads the Space, repairs the selection, and notifies once.
    fn mutate<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let out = {
            let mut s = self.inner.borrow_mut();
            let r = f(&mut s);
            s.refresh();
            r
        };
        self.ensure_valid_selection_silent();
        self.notify();
        out
    }

    // ----- Spaces & pages -----

    pub fn spaces(&self) -> Vec<Space> {
        self.inner.borrow().spaces.clone()
    }

    pub fn current_space(&self) -> Space {
        let s = self.inner.borrow();
        s.spaces
            .iter()
            .find(|sp| sp.id == s.space_id)
            .cloned()
            .unwrap_or_else(|| Space {
                id: s.space_id.clone(),
                prefix: s.space_id.to_uppercase(),
                name: s.space_id.clone(),
                accent: "#3e63dd".into(),
                next_seq: 1,
            })
    }

    pub fn set_space(&self, id: &str) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            if s.space_id == id || !s.spaces.iter().any(|sp| sp.id == id) {
                false
            } else {
                s.space_id = id.to_string();
                s.selected_id = None;
                s.refresh();
                true
            }
        };
        if changed {
            self.ensure_valid_selection_silent();
            self.notify();
        }
    }

    pub fn set_space_index(&self, idx: usize) {
        if let Some(sp) = self.spaces().get(idx) {
            self.set_space(&sp.id);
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
                if matches!(page, SidebarPage::Knowledge | SidebarPage::Mindmap) {
                    s.inspector_visible = false;
                }
                true
            }
        };
        if changed {
            self.ensure_valid_selection_silent();
            self.notify();
        }
    }

    // ----- Queries -----

    pub fn active_items(&self) -> Vec<WorkItem> {
        self.inner.borrow().items.iter().filter(|i| !i.is_archived).cloned().collect()
    }

    pub fn archived_items(&self) -> Vec<WorkItem> {
        self.inner.borrow().items.iter().filter(|i| i.is_archived).cloned().collect()
    }

    pub fn pinned_items(&self) -> Vec<WorkItem> {
        self.active_items().into_iter().filter(|i| i.is_pinned).collect()
    }

    pub fn visible_items(&self) -> Vec<WorkItem> {
        let (base, query) = {
            let s = self.inner.borrow();
            let base: Vec<WorkItem> = if s.page == SidebarPage::Archive {
                s.items.iter().filter(|i| i.is_archived).cloned().collect()
            } else {
                s.items.iter().filter(|i| !i.is_archived).cloned().collect()
            };
            (base, s.search_query.clone())
        };
        base.into_iter().filter(|i| i.matches_query(&query)).collect()
    }

    pub fn lane_items(&self, lane: Lane) -> Vec<WorkItem> {
        self.visible_items().into_iter().filter(|i| i.status == lane).collect()
    }

    /// (module name, total, done) for active items, alphabetically.
    pub fn modules(&self) -> Vec<(String, usize, usize)> {
        let mut map: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for it in self.active_items() {
            let name = if it.module.trim().is_empty() {
                "Unassigned".to_string()
            } else {
                it.module.trim().to_string()
            };
            let e = map.entry(name).or_default();
            e.0 += 1;
            if it.status == Lane::Done {
                e.1 += 1;
            }
        }
        map.into_iter().map(|(k, (t, d))| (k, t, d)).collect()
    }

    pub fn stats(&self) -> Stats {
        let active = self.active_items();
        let mut by_lane = [0usize; 4];
        for it in &active {
            let idx = Lane::ALL.iter().position(|l| *l == it.status).unwrap_or(0);
            by_lane[idx] += 1;
        }
        let done_pct = if active.is_empty() {
            0
        } else {
            ((by_lane[3] as f64 / active.len() as f64) * 100.0).round() as u32
        };
        Stats {
            active: active.len(),
            by_lane,
            archived: self.archived_items().len(),
            done_pct,
        }
    }

    pub fn recent_activity(&self, limit: usize) -> Vec<(String, HistoryEvent)> {
        let s = self.inner.borrow();
        s.store.recent_history(&s.space_id, limit).unwrap_or_default()
    }

    pub fn search_all(&self, query: &str, limit: usize) -> Vec<(Space, WorkItem)> {
        let s = self.inner.borrow();
        let hits = s.store.search(query).unwrap_or_default();
        hits.into_iter()
            .filter_map(|it| {
                s.spaces
                    .iter()
                    .find(|sp| sp.id == it.space_id)
                    .cloned()
                    .map(|sp| (sp, it))
            })
            .take(limit)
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

    // ----- Selection -----

    pub fn selection(&self) -> Option<WorkItem> {
        let sel_id = self.inner.borrow().selected_id.clone()?;
        self.visible_items().into_iter().find(|i| i.id == sel_id)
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

    pub fn open_item(&self, space_id: &str, item_id: &str) {
        {
            let mut s = self.inner.borrow_mut();
            s.space_id = space_id.to_string();
            s.search_query.clear();
            if matches!(s.page, SidebarPage::Settings | SidebarPage::Archive | SidebarPage::Overview) {
                s.page = SidebarPage::Board;
            }
            s.selected_id = Some(item_id.to_string());
            s.inspector_visible = true;
            s.refresh();
        }
        self.ensure_valid_selection_silent();
        self.notify();
    }

    pub fn history_for_selected(&self) -> Vec<HistoryEvent> {
        let Some(sel) = self.selection() else { return Vec::new() };
        self.inner.borrow().store.history_for_item(&sel.id).unwrap_or_default()
    }

    // ----- Mutations (actor = "user") -----

    pub fn add_item(&self, raw_title: &str) -> Option<WorkItem> {
        let added = self.mutate(|s| {
            if matches!(s.page, SidebarPage::Archive | SidebarPage::Settings | SidebarPage::Overview) {
                s.page = SidebarPage::Board;
            }
            s.search_query.clear();
            let space = s.space_id.clone();
            let item = s
                .store
                .add_item(&space, raw_title, Lane::Todo, ItemKind::Task, Priority::Medium, "", "", "", "user", now())
                .ok();
            if let Some(it) = &item {
                s.selected_id = Some(it.id.clone());
                s.inspector_visible = true;
            }
            item
        });
        added
    }

    pub fn move_selected(&self, dir: MoveDir) -> Option<WorkItem> {
        let sel = self.selection()?;
        let target = match dir {
            MoveDir::Prev => sel.status.prev(),
            MoveDir::Next => sel.status.next(),
            MoveDir::Done => Lane::Done,
        };
        self.mutate(|s| s.store.move_lane(&sel.id, target, "user", now()).ok().flatten())
    }

    fn update_selected(&self, summary: &str, f: impl FnOnce(&mut WorkItem) -> bool) -> Option<WorkItem> {
        let mut sel = self.selection()?;
        if !f(&mut sel) {
            return Some(sel);
        }
        self.mutate(|s| s.store.update_item(&sel, "user", summary, now()).ok())
    }

    pub fn set_selected_status(&self, lane: Lane) -> Option<WorkItem> {
        let sel = self.selection()?;
        if sel.status == lane {
            return Some(sel);
        }
        self.mutate(|s| s.store.move_lane(&sel.id, lane, "user", now()).ok().flatten())
    }

    pub fn set_selected_kind(&self, kind: ItemKind) -> Option<WorkItem> {
        self.update_selected(&format!("Set type to {}", kind.badge().to_lowercase()), |it| {
            let changed = it.kind != kind;
            it.kind = kind;
            changed
        })
    }

    pub fn set_selected_priority(&self, prio: Priority) -> Option<WorkItem> {
        self.update_selected(&format!("Set priority to {}", prio.id()), |it| {
            let changed = it.priority != prio;
            it.priority = prio;
            changed
        })
    }

    pub fn save_selected(&self, title: &str, module: &str, labels: &str, notes: &str) -> Option<WorkItem> {
        self.update_selected("Edited details", |it| {
            let clean = open_board_core::ItemTitle::clean(title);
            let changed = it.title != clean
                || it.module != module.trim()
                || it.labels != labels.trim()
                || it.notes != notes;
            it.title = clean;
            it.module = module.trim().to_string();
            it.labels = labels.trim().to_string();
            it.notes = notes.to_string();
            changed
        })
    }

    pub fn toggle_pin_selected(&self) -> Option<WorkItem> {
        let pinned = self.selection()?.is_pinned;
        let summary = if pinned { "Unpinned" } else { "Pinned" };
        self.update_selected(summary, |it| {
            it.is_pinned = !it.is_pinned;
            true
        })
    }

    pub fn toggle_archive_selected(&self) -> Option<WorkItem> {
        let sel = self.selection()?;
        let archive = !sel.is_archived;
        self.mutate(|s| s.store.set_archived(&sel.id, archive, "user", now()).ok().flatten())
    }

    pub fn restore(&self, id: &str) -> Option<WorkItem> {
        self.mutate(|s| s.store.set_archived(id, false, "user", now()).ok().flatten())
    }

    // ----- AI Copilot Mutations (actor = "ai") -----

    pub fn apply_ai_plan(&self, planned: &[open_board_core::PlannedItem]) -> Vec<WorkItem> {
        self.mutate(|s| {
            let space_id = s.space_id.clone();
            let mut created = Vec::new();
            let mut ts = now();
            for p in planned {
                ts += 1;
                if let Ok(it) = s.store.add_item(
                    &space_id,
                    &p.title,
                    p.status,
                    p.kind,
                    p.priority,
                    &p.module,
                    &p.labels,
                    &p.notes,
                    "ai",
                    ts,
                ) {
                    created.push(it);
                }
            }
            if let Some(first) = created.first() {
                s.selected_id = Some(first.id.clone());
                s.page = SidebarPage::Board;
            }
            created
        })
    }

    pub fn ai_expand_selected(&self) -> Option<WorkItem> {
        let mut sel = self.selection()?;
        let spec = open_board_core::expand_item(&sel);
        sel.priority = spec.suggested_priority;
        sel.module = spec.suggested_module;
        sel.labels = spec.suggested_labels;
        sel.notes = spec.markdown_notes;
        self.mutate(|s| {
            s.store
                .update_item(&sel, "ai", "AI expanded spec, checklist & triage", now())
                .ok()
        })
    }

    pub fn standup_report(&self) -> open_board_core::StandupReport {
        open_board_core::standup_radar(&self.current_space(), &self.active_items())
    }

    pub fn select_by_key(&self, key: &str) {
        let found = self
            .active_items()
            .into_iter()
            .find(|i| i.key.eq_ignore_ascii_case(key));
        if let Some(it) = found {
            self.open_item(&it.space_id, &it.id);
        }
    }

    pub fn set_inspector_visible(&self, visible: bool) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            let c = s.inspector_visible != visible;
            s.inspector_visible = visible;
            c
        };
        if changed {
            self.notify();
        }
    }

    // ----- Knowledgebase (Notion + Obsidian Wiki) -----

    pub fn docs(&self) -> Vec<DocPage> {
        let q = self.inner.borrow().search_query.clone();
        self.inner
            .borrow()
            .docs
            .iter()
            .filter(|d| d.matches_query(&q))
            .cloned()
            .collect()
    }

    pub fn selected_doc(&self) -> Option<DocPage> {
        let s = self.inner.borrow();
        let id = s.selected_doc_id.as_ref()?;
        s.docs.iter().find(|d| &d.id == id).cloned()
    }

    pub fn select_doc(&self, id: Option<String>) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            let c = s.selected_doc_id != id;
            s.selected_doc_id = id;
            c
        };
        if changed {
            self.notify();
        }
    }

    pub fn add_doc(&self, raw_title: &str, parent_id: Option<String>) -> Option<DocPage> {
        self.mutate(|s| {
            let space_id = s.space_id.clone();
            let doc = s
                .store
                .add_doc(
                    &space_id,
                    parent_id,
                    "📘",
                    raw_title,
                    "notes",
                    "> [!NOTE] Summary\n> Write notes or link tasks like [[WEB-1]].\n",
                    now(),
                )
                .ok();
            if let Some(d) = &doc {
                s.selected_doc_id = Some(d.id.clone());
                s.page = SidebarPage::Knowledge;
            }
            doc
        })
    }

    pub fn save_selected_doc(&self, icon: &str, title: &str, tags: &str, body: &str) -> Option<DocPage> {
        let mut doc = self.selected_doc()?;
        doc.icon = if icon.trim().is_empty() { "📘".into() } else { icon.trim().into() };
        doc.title = open_board_core::ItemTitle::clean(title);
        doc.slug = open_board_core::slugify(&doc.title);
        doc.tags = tags.trim().to_string();
        doc.body = body.to_string();
        doc.updated_at = now();
        self.mutate(|s| {
            let _ = s.store.upsert_doc(&doc);
            Some(doc)
        })
    }

    pub fn delete_selected_doc(&self) {
        let Some(doc) = self.selected_doc() else { return };
        self.mutate(|s| {
            let _ = s.store.delete_doc(&doc.id);
        });
    }

    pub fn ai_draft_selected_doc(&self) -> Option<DocPage> {
        let mut doc = self.selected_doc()?;
        let (_, drafted) = open_board_core::draft_doc(&self.current_space(), &doc.title, &self.active_items());
        doc.body = drafted;
        doc.updated_at = now();
        self.mutate(|s| {
            let _ = s.store.upsert_doc(&doc);
            Some(doc)
        })
    }

    pub fn backlinks_for_selected_doc(&self) -> Vec<Backlink> {
        let Some(doc) = self.selected_doc() else { return Vec::new() };
        self.inner.borrow().store.backlinks_for_doc(&doc).unwrap_or_default()
    }

    /// Resolves an Obsidian `[[WikiLink]]` target: opens matching `WorkItem` (`WEB-4`) or matching `DocPage`!
    pub fn follow_wikilink(&self, target: &str) -> bool {
        let found_task = self
            .inner
            .borrow()
            .store
            .find_by_key_or_id(target)
            .ok()
            .flatten();
        if let Some(task) = found_task {
            self.open_item(&task.space_id, &task.id);
            return true;
        }
        let found_doc = self.inner.borrow().store.find_doc(target).ok().flatten();
        if let Some(doc) = found_doc {
            {
                let mut s = self.inner.borrow_mut();
                s.space_id = doc.space_id.clone();
                s.page = SidebarPage::Knowledge;
                s.selected_doc_id = Some(doc.id.clone());
                s.refresh();
            }
            self.notify();
            return true;
        }
        false
    }

    pub fn search_docs_all(&self, query: &str, limit: usize) -> Vec<(Space, DocPage)> {
        let s = self.inner.borrow();
        let all = s.store.all_docs().unwrap_or_default();
        all.into_iter()
            .filter(|d| d.matches_query(query))
            .filter_map(|d| {
                s.spaces
                    .iter()
                    .find(|sp| sp.id == d.space_id)
                    .cloned()
                    .map(|sp| (sp, d))
            })
            .take(limit)
            .collect()
    }

    pub fn open_doc(&self, space_id: &str, doc_id: &str) {
        {
            let mut s = self.inner.borrow_mut();
            s.space_id = space_id.to_string();
            s.page = SidebarPage::Knowledge;
            s.selected_doc_id = Some(doc_id.to_string());
            s.refresh();
        }
        self.notify();
    }

    // ----- Mindmap & Knowledge Graph -----

    pub fn mind_nodes(&self) -> Vec<MindNode> {
        self.inner.borrow().mind_nodes.clone()
    }

    pub fn selected_mind_node(&self) -> Option<MindNode> {
        let s = self.inner.borrow();
        let id = s.selected_mind_id.as_ref()?;
        s.mind_nodes.iter().find(|n| &n.id == id).cloned()
    }

    pub fn select_mind_node(&self, id: Option<String>) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            let c = s.selected_mind_id != id;
            s.selected_mind_id = id;
            c
        };
        if changed {
            self.notify();
        }
    }

    pub fn mindmap_mode(&self) -> MindmapMode {
        self.inner.borrow().mindmap_mode
    }

    pub fn set_mindmap_mode(&self, mode: MindmapMode) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            let c = s.mindmap_mode != mode;
            s.mindmap_mode = mode;
            c
        };
        if changed {
            self.notify();
        }
    }

    pub fn add_mind_child(&self, label: &str) -> Option<MindNode> {
        let parent_id = self.selected_mind_node().map(|n| n.id);
        self.mutate(|s| {
            let space_id = s.space_id.clone();
            let node = s
                .store
                .add_mind_node(&space_id, parent_id, label, "#3e63dd", None, now())
                .ok();
            if let Some(n) = &node {
                s.selected_mind_id = Some(n.id.clone());
                s.mindmap_mode = MindmapMode::BrainstormTree;
            }
            node
        })
    }

    pub fn ai_branch_selected_mind_node(&self) -> Vec<MindNode> {
        let parent = self.selected_mind_node();
        let topic = parent
            .as_ref()
            .map(|n| n.label.clone())
            .unwrap_or_else(|| self.current_space().name);
        let parent_id = parent.map(|n| n.id);
        let (_, branches) = open_board_core::branch_mindmap(&topic);
        let palette = ["#3e63dd", "#12a594", "#8e4ec6", "#f76b15"];
        self.mutate(|s| {
            let space_id = s.space_id.clone();
            let mut added = Vec::new();
            let mut ts = now();
            for (idx, b) in branches.iter().enumerate() {
                ts += 1;
                if let Ok(n) = s.store.add_mind_node(
                    &space_id,
                    parent_id.clone(),
                    b,
                    palette[idx % palette.len()],
                    None,
                    ts,
                ) {
                    added.push(n);
                }
            }
            s.mindmap_mode = MindmapMode::BrainstormTree;
            added
        })
    }

    pub fn promote_selected_mind_node(&self) -> Option<WorkItem> {
        let node = self.selected_mind_node()?;
        self.mutate(|s| {
            let promoted = s.store.promote_mind_node_to_task(&node.id, "user", now()).ok().flatten();
            if let Some(it) = &promoted {
                s.selected_id = Some(it.id.clone());
            }
            promoted
        })
    }

    pub fn delete_selected_mind_node(&self) {
        let Some(node) = self.selected_mind_node() else { return };
        self.mutate(|s| {
            let _ = s.store.delete_mind_node(&node.id);
        });
    }

    // ----- Inspector -----

    pub fn inspector_visible(&self) -> bool {
        self.inner.borrow().inspector_visible
    }

    pub fn toggle_inspector(&self) {
        {
            let mut s = self.inner.borrow_mut();
            s.inspector_visible = !s.inspector_visible;
        }
        self.notify();
    }

    pub fn inspector_tab(&self) -> InspectorTab {
        self.inner.borrow().inspector_tab
    }

    pub fn set_inspector_tab(&self, tab: InspectorTab) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            let c = s.inspector_tab != tab;
            s.inspector_tab = tab;
            c
        };
        if changed {
            self.notify();
        }
    }

    // ----- Prefs -----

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
