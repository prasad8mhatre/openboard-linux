use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Cleans user-entered item titles: trims outer whitespace, collapses repeated
/// spaces, and supplies `"Untitled"` when empty.
pub struct ItemTitle;

impl ItemTitle {
    pub fn clean(raw: &str) -> String {
        let collapsed: Vec<&str> = raw.split_whitespace().collect();
        if collapsed.is_empty() {
            "Untitled".to_string()
        } else {
            collapsed.join(" ")
        }
    }
}

/// Core domain record stored in SQLite. No GTK types live here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub is_starred: bool,
    pub created_at: i64,
}

impl Item {
    pub fn new(raw_title: &str, now_epoch_secs: i64) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: ItemTitle::clean(raw_title),
            notes: String::new(),
            is_starred: false,
            created_at: now_epoch_secs,
        }
    }

    pub fn short_id(&self) -> &str {
        self.id.get(..8).unwrap_or(&self.id)
    }
}

/// Screen readers (Orca / AT-SPI) should read human text, never a Rust struct debug string.
impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_starred {
            write!(f, "{} (Starred)", self.title)
        } else {
            write!(f, "{}", self.title)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_titles_table() {
        let cases = [
            ("  Buy   milk  ", "Buy milk"),
            ("", "Untitled"),
            ("   \t\n  ", "Untitled"),
            ("Ship BALA on Omarchy", "Ship BALA on Omarchy"),
        ];
        for (input, expected) in cases {
            assert_eq!(ItemTitle::clean(input), expected, "input={input:?}");
        }
    }

    #[test]
    fn display_is_human_readable_for_screen_readers() {
        let mut item = Item::new("Review PR", 1_700_000_000);
        assert_eq!(item.to_string(), "Review PR");
        item.is_starred = true;
        assert_eq!(item.to_string(), "Review PR (Starred)");
    }
}
