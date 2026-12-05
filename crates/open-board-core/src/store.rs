use crate::Item;
use rusqlite::{Connection, params};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS items (
        id TEXT PRIMARY KEY NOT NULL,
        title TEXT NOT NULL,
        notes TEXT NOT NULL DEFAULT '',
        is_starred INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_items_created_at ON items(created_at DESC);",
];

/// Single-writer SQLite store in WAL mode with `PRAGMA user_version` migrations.
pub struct ItemStore {
    conn: Connection,
}

impl ItemStore {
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

    pub fn all(&self) -> Result<Vec<Item>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, notes, is_starred, created_at
             FROM items
             ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Item {
                id: row.get(0)?,
                title: row.get(1)?,
                notes: row.get(2)?,
                is_starred: row.get::<_, i64>(3)? != 0,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn upsert(&self, item: &Item) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO items (id, title, notes, is_starred, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                 title = excluded.title,
                 notes = excluded.notes,
                 is_starred = excluded.is_starred",
            params![
                item.id,
                item.title,
                item.notes,
                i64::from(item.is_starred),
                item.created_at
            ],
        )?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<(), rusqlite::Error> {
        self.conn
            .execute("DELETE FROM items WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn count(&self) -> Result<usize, rusqlite::Error> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?;
        Ok(n as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn temp_db_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("bala-core-test-{}.db", Uuid::new_v4()))
    }

    fn cleanup_db(path: &Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    #[test]
    fn roundtrips_items_and_persists_across_reopen() {
        let path = temp_db_path();
        {
            let store = ItemStore::open(&path).expect("open store");
            assert_eq!(store.count().unwrap(), 0);
            let mut first = Item::new("  First   item ", 100);
            store.upsert(&first).unwrap();
            first.is_starred = true;
            first.notes = "Saved in WAL mode".to_string();
            store.upsert(&first).unwrap();

            let second = Item::new("Second item", 200);
            store.upsert(&second).unwrap();
        }
        {
            let reopened = ItemStore::open(&path).expect("reopen store");
            let items = reopened.all().unwrap();
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].title, "Second item");
            assert_eq!(items[1].title, "First item");
            assert!(items[1].is_starred);
            assert_eq!(items[1].notes, "Saved in WAL mode");

            reopened.delete(&items[0].id).unwrap();
            assert_eq!(reopened.count().unwrap(), 1);
        }
        cleanup_db(&path);
    }
}
