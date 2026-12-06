use crate::{
    HistoryEvent, ItemKind, ItemTitle, Lane, Priority, Space, WorkItem, WorkspaceBundle,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use uuid::Uuid;

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS spaces (
        id TEXT PRIMARY KEY NOT NULL,
        prefix TEXT NOT NULL UNIQUE,
        name TEXT NOT NULL,
        accent TEXT NOT NULL,
        next_seq INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE IF NOT EXISTS work_items (
        id TEXT PRIMARY KEY NOT NULL,
        space_id TEXT NOT NULL REFERENCES spaces(id),
        key TEXT NOT NULL UNIQUE,
        title TEXT NOT NULL,
        status TEXT NOT NULL,
        kind TEXT NOT NULL,
        priority TEXT NOT NULL,
        module TEXT NOT NULL DEFAULT '',
        labels TEXT NOT NULL DEFAULT '',
        notes TEXT NOT NULL DEFAULT '',
        is_pinned INTEGER NOT NULL DEFAULT 0,
        is_archived INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_work_items_space ON work_items(space_id, is_archived, updated_at DESC);
    CREATE TABLE IF NOT EXISTS item_history (
        id TEXT PRIMARY KEY NOT NULL,
        item_id TEXT NOT NULL REFERENCES work_items(id),
        actor TEXT NOT NULL,
        summary TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_history_item ON item_history(item_id, created_at DESC);",
];

pub struct BoardStore {
    conn: Connection,
}

impl BoardStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, rusqlite::Error> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut store = Self { conn };
        store.migrate()?;
        store.ensure_default_spaces()?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<(), rusqlite::Error> {
        let current: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (idx, sql) in MIGRATIONS.iter().enumerate().skip(current.max(0) as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (idx + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    fn ensure_default_spaces(&self) -> Result<(), rusqlite::Error> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM spaces", [], |r| r.get(0))?;
        if n > 0 {
            return Ok(());
        }
        let defaults = [
            ("web", "WEB", "Personal Website", "#3e63dd"),
            ("read", "READ", "Reading List", "#12a594"),
            ("move", "MOVE", "Apartment Move", "#f76b15"),
        ];
        for (id, prefix, name, accent) in defaults {
            self.conn.execute(
                "INSERT INTO spaces (id, prefix, name, accent, next_seq) VALUES (?1, ?2, ?3, ?4, 1)",
                params![id, prefix, name, accent],
            )?;
        }
        Ok(())
    }

    pub fn spaces(&self) -> Result<Vec<Space>, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, prefix, name, accent, next_seq FROM spaces ORDER BY rowid ASC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Space {
                id: r.get(0)?,
                prefix: r.get(1)?,
                name: r.get(2)?,
                accent: r.get(3)?,
                next_seq: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn create_space(&self, prefix: &str, name: &str, accent: &str) -> Result<Space, rusqlite::Error> {
        let clean_prefix: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_uppercase();
        let clean_prefix = if clean_prefix.is_empty() {
            "PRJ".to_string()
        } else {
            clean_prefix
        };
        let id = clean_prefix.to_lowercase();
        let space = Space {
            id: id.clone(),
            prefix: clean_prefix.clone(),
            name: ItemTitle::clean(name),
            accent: accent.to_string(),
            next_seq: 1,
        };
        self.conn.execute(
            "INSERT INTO spaces (id, prefix, name, accent, next_seq) VALUES (?1, ?2, ?3, ?4, 1)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, accent = excluded.accent",
            params![space.id, space.prefix, space.name, space.accent],
        )?;
        Ok(space)
    }

    pub fn items_for_space(&self, space_id: &str, include_archived: bool) -> Result<Vec<WorkItem>, rusqlite::Error> {
        let sql = if include_archived {
            "SELECT id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at
             FROM work_items WHERE space_id = ?1 ORDER BY is_pinned DESC, updated_at DESC, rowid DESC"
        } else {
            "SELECT id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at
             FROM work_items WHERE space_id = ?1 AND is_archived = 0 ORDER BY is_pinned DESC, updated_at DESC, rowid DESC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![space_id], Self::map_item)?;
        rows.collect()
    }

    pub fn all_items(&self, include_archived: bool) -> Result<Vec<WorkItem>, rusqlite::Error> {
        let sql = if include_archived {
            "SELECT id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at
             FROM work_items ORDER BY updated_at DESC, rowid DESC"
        } else {
            "SELECT id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at
             FROM work_items WHERE is_archived = 0 ORDER BY updated_at DESC, rowid DESC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], Self::map_item)?;
        rows.collect()
    }

    pub fn find_by_key_or_id(&self, key_or_id: &str) -> Result<Option<WorkItem>, rusqlite::Error> {
        let needle = key_or_id.trim();
        let upper = needle.to_uppercase();
        self.conn
            .query_row(
                "SELECT id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at
                 FROM work_items WHERE key = ?1 OR id = ?2 LIMIT 1",
                params![upper, needle],
                Self::map_item,
            )
            .optional()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_item(
        &self,
        space_id_or_prefix: &str,
        raw_title: &str,
        status: Lane,
        kind: ItemKind,
        priority: Priority,
        module: &str,
        labels: &str,
        notes: &str,
        actor: &str,
        now: i64,
    ) -> Result<WorkItem, rusqlite::Error> {
        let (space_id, prefix, seq): (String, String, i64) = self.conn.query_row(
            "SELECT id, prefix, next_seq FROM spaces WHERE id = ?1 OR UPPER(prefix) = UPPER(?1) LIMIT 1",
            params![space_id_or_prefix],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;

        self.conn.execute(
            "UPDATE spaces SET next_seq = ?1 WHERE id = ?2",
            params![seq + 1, space_id],
        )?;

        let key = format!("{prefix}-{seq}");
        let item = WorkItem {
            id: Uuid::new_v4().to_string(),
            space_id,
            key: key.clone(),
            title: ItemTitle::clean(raw_title),
            status,
            kind,
            priority,
            module: module.trim().to_string(),
            labels: labels.trim().to_string(),
            notes: notes.to_string(),
            is_pinned: false,
            is_archived: false,
            created_at: now,
            updated_at: now,
        };
        self.insert_or_replace_item(&item)?;
        self.log_history(
            &item.id,
            actor,
            &format!("Created {} in {}", item.key, item.status.title()),
            now,
        )?;
        Ok(item)
    }

    pub fn update_item(
        &self,
        updated: &WorkItem,
        actor: &str,
        summary: &str,
        now: i64,
    ) -> Result<WorkItem, rusqlite::Error> {
        let mut next = updated.clone();
        next.title = ItemTitle::clean(&next.title);
        next.updated_at = now;
        self.insert_or_replace_item(&next)?;
        self.log_history(&next.id, actor, summary, now)?;
        Ok(next)
    }

    pub fn move_lane(
        &self,
        key_or_id: &str,
        target: Lane,
        actor: &str,
        now: i64,
    ) -> Result<Option<WorkItem>, rusqlite::Error> {
        let Some(mut item) = self.find_by_key_or_id(key_or_id)? else {
            return Ok(None);
        };
        let from = item.status;
        if from == target {
            return Ok(Some(item));
        }
        item.status = target;
        let msg = format!("Moved {} -> {}", from.title(), target.title());
        let saved = self.update_item(&item, actor, &msg, now)?;
        Ok(Some(saved))
    }

    /// OpenBoard archives instead of permanently deleting so history is never lost.
    pub fn set_archived(
        &self,
        key_or_id: &str,
        archived: bool,
        actor: &str,
        now: i64,
    ) -> Result<Option<WorkItem>, rusqlite::Error> {
        let Some(mut item) = self.find_by_key_or_id(key_or_id)? else {
            return Ok(None);
        };
        if item.is_archived == archived {
            return Ok(Some(item));
        }
        item.is_archived = archived;
        let msg = if archived {
            format!("Archived {}", item.key)
        } else {
            format!("Restored {} to {}", item.key, item.status.title())
        };
        let saved = self.update_item(&item, actor, &msg, now)?;
        Ok(Some(saved))
    }

    pub fn history_for_item(&self, item_id: &str) -> Result<Vec<HistoryEvent>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, actor, summary, created_at
             FROM item_history WHERE item_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map(params![item_id], |r| {
            Ok(HistoryEvent {
                id: r.get(0)?,
                item_id: r.get(1)?,
                actor: r.get(2)?,
                summary: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    /// Latest history events across every item in a Space, newest first, paired with the item key.
    pub fn recent_history(&self, space_id: &str, limit: usize) -> Result<Vec<(String, HistoryEvent)>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT w.key, h.id, h.item_id, h.actor, h.summary, h.created_at
             FROM item_history h JOIN work_items w ON w.id = h.item_id
             WHERE w.space_id = ?1
             ORDER BY h.created_at DESC, h.rowid DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![space_id, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                HistoryEvent {
                    id: r.get(1)?,
                    item_id: r.get(2)?,
                    actor: r.get(3)?,
                    summary: r.get(4)?,
                    created_at: r.get(5)?,
                },
            ))
        })?;
        rows.collect()
    }

    pub fn search(&self, query: &str) -> Result<Vec<WorkItem>, rusqlite::Error> {
        let all = self.all_items(false)?;
        Ok(all.into_iter().filter(|i| i.matches_query(query)).collect())
    }

    pub fn count(&self) -> Result<usize, rusqlite::Error> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM work_items", [], |r| r.get(0))?;
        Ok(n as usize)
    }

    pub fn export_bundle(&self) -> Result<WorkspaceBundle, rusqlite::Error> {
        let spaces = self.spaces()?;
        let items = self.all_items(true)?;
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, actor, summary, created_at FROM item_history ORDER BY created_at ASC",
        )?;
        let history = stmt
            .query_map([], |r| {
                Ok(HistoryEvent {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    actor: r.get(2)?,
                    summary: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(WorkspaceBundle {
            version: 1,
            spaces,
            items,
            history,
        })
    }

    pub fn import_bundle(&mut self, bundle: &WorkspaceBundle, replace: bool) -> Result<(), rusqlite::Error> {
        let tx = self.conn.transaction()?;
        if replace {
            tx.execute_batch("DELETE FROM item_history; DELETE FROM work_items; DELETE FROM spaces;")?;
        }
        for s in &bundle.spaces {
            tx.execute(
                "INSERT INTO spaces (id, prefix, name, accent, next_seq) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, accent=excluded.accent, next_seq=MAX(spaces.next_seq, excluded.next_seq)",
                params![s.id, s.prefix, s.name, s.accent, s.next_seq],
            )?;
        }
        for item in &bundle.items {
            tx.execute(
                "INSERT INTO work_items (id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                   title=excluded.title, status=excluded.status, kind=excluded.kind, priority=excluded.priority,
                   module=excluded.module, labels=excluded.labels, notes=excluded.notes,
                   is_pinned=excluded.is_pinned, is_archived=excluded.is_archived, updated_at=excluded.updated_at",
                params![
                    item.id,
                    item.space_id,
                    item.key,
                    item.title,
                    item.status.id(),
                    item.kind.id(),
                    item.priority.id(),
                    item.module,
                    item.labels,
                    item.notes,
                    i64::from(item.is_pinned),
                    i64::from(item.is_archived),
                    item.created_at,
                    item.updated_at,
                ],
            )?;
        }
        for h in &bundle.history {
            tx.execute(
                "INSERT OR IGNORE INTO item_history (id, item_id, actor, summary, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![h.id, h.item_id, h.actor, h.summary, h.created_at],
            )?;
        }
        tx.commit()
    }

    fn insert_or_replace_item(&self, item: &WorkItem) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO work_items (id, space_id, key, title, status, kind, priority, module, labels, notes, is_pinned, is_archived, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                 title = excluded.title,
                 status = excluded.status,
                 kind = excluded.kind,
                 priority = excluded.priority,
                 module = excluded.module,
                 labels = excluded.labels,
                 notes = excluded.notes,
                 is_pinned = excluded.is_pinned,
                 is_archived = excluded.is_archived,
                 updated_at = excluded.updated_at",
            params![
                item.id,
                item.space_id,
                item.key,
                item.title,
                item.status.id(),
                item.kind.id(),
                item.priority.id(),
                item.module,
                item.labels,
                item.notes,
                i64::from(item.is_pinned),
                i64::from(item.is_archived),
                item.created_at,
                item.updated_at,
            ],
        )?;
        Ok(())
    }

    fn log_history(&self, item_id: &str, actor: &str, summary: &str, now: i64) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO item_history (id, item_id, actor, summary, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![Uuid::new_v4().to_string(), item_id, actor, summary, now],
        )?;
        Ok(())
    }

    fn map_item(r: &rusqlite::Row<'_>) -> Result<WorkItem, rusqlite::Error> {
        let status_s: String = r.get(4)?;
        let kind_s: String = r.get(5)?;
        let prio_s: String = r.get(6)?;
        Ok(WorkItem {
            id: r.get(0)?,
            space_id: r.get(1)?,
            key: r.get(2)?,
            title: r.get(3)?,
            status: Lane::from_str(&status_s).unwrap_or(Lane::Todo),
            kind: ItemKind::from_str(&kind_s).unwrap_or(ItemKind::Task),
            priority: Priority::from_str(&prio_s).unwrap_or(Priority::Medium),
            module: r.get(7)?,
            labels: r.get(8)?,
            notes: r.get(9)?,
            is_pinned: r.get::<_, i64>(10)? != 0,
            is_archived: r.get::<_, i64>(11)? != 0,
            created_at: r.get(12)?,
            updated_at: r.get(13)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("openboard-core-test-{}.db", Uuid::new_v4()))
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    #[test]
    fn sequential_keys_history_archive_and_json_roundtrip() {
        let p1 = temp_db();
        let p2 = temp_db();

        let store = BoardStore::open(&p1).unwrap();
        assert_eq!(store.spaces().unwrap().len(), 3);

        let w1 = store
            .add_item(
                "WEB",
                "  Dark mode for the blog ",
                Lane::Todo,
                ItemKind::Task,
                Priority::High,
                "Blog",
                "Design",
                "```css\n:root { color-scheme: dark; }\n```",
                "user",
                100,
            )
            .unwrap();
        assert_eq!(w1.key, "WEB-1");
        assert_eq!(w1.title, "Dark mode for the blog");

        let w2 = store
            .add_item(
                "WEB",
                "Fix HTTPS redirect loop",
                Lane::InProgress,
                ItemKind::Bug,
                Priority::Urgent,
                "Launch",
                "Bug",
                "",
                "agent",
                200,
            )
            .unwrap();
        assert_eq!(w2.key, "WEB-2");

        let moved = store
            .move_lane("WEB-1", Lane::InProgress, "agent", 300)
            .unwrap()
            .unwrap();
        assert_eq!(moved.status, Lane::InProgress);

        let hist = store.history_for_item(&w1.id).unwrap();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].actor, "agent");
        assert!(hist[0].summary.contains("Moved To do -> In progress"));

        // Archive-not-delete hides item from active board while keeping history
        store.set_archived("WEB-2", true, "user", 400).unwrap();
        assert_eq!(store.items_for_space("web", false).unwrap().len(), 1);
        assert_eq!(store.items_for_space("web", true).unwrap().len(), 2);

        // Export and import into a second database
        let bundle = store.export_bundle().unwrap();
        let mut store2 = BoardStore::open(&p2).unwrap();
        store2.import_bundle(&bundle, true).unwrap();
        assert_eq!(store2.find_by_key_or_id("WEB-1").unwrap().unwrap().status, Lane::InProgress);
        assert_eq!(store2.history_for_item(&w1.id).unwrap().len(), 2);

        cleanup(&p1);
        cleanup(&p2);
    }
}
