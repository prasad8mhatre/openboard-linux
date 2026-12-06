use serde::{Deserialize, Serialize};
use std::fmt;

pub struct ItemTitle;

impl ItemTitle {
    pub fn clean(raw: &str) -> String {
        let collapsed: Vec<&str> = raw.split_whitespace().collect();
        if collapsed.is_empty() {
            "Untitled work item".to_string()
        } else {
            collapsed.join(" ")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Space {
    pub id: String,
    pub prefix: String,
    pub name: String,
    pub accent: String,
    pub next_seq: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lane {
    Backlog,
    Todo,
    InProgress,
    Done,
}

impl Lane {
    pub const ALL: [Lane; 4] = [Lane::Backlog, Lane::Todo, Lane::InProgress, Lane::Done];

    pub fn id(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::InProgress => "in-progress",
            Self::Done => "done",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Backlog => "Backlog",
            Self::Todo => "To do",
            Self::InProgress => "In progress",
            Self::Done => "Done",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "backlog" => Some(Self::Backlog),
            "todo" | "to do" | "to_do" => Some(Self::Todo),
            "in-progress" | "in_progress" | "in progress" | "doing" => Some(Self::InProgress),
            "done" | "complete" => Some(Self::Done),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Backlog => Self::Todo,
            Self::Todo => Self::InProgress,
            Self::InProgress | Self::Done => Self::Done,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Backlog | Self::Todo => Self::Backlog,
            Self::InProgress => Self::Todo,
            Self::Done => Self::InProgress,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Task,
    Idea,
    Bug,
}

impl ItemKind {
    pub const ALL: [ItemKind; 3] = [ItemKind::Task, ItemKind::Idea, ItemKind::Bug];

    pub fn id(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Idea => "idea",
            Self::Bug => "bug",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Task => "TASK",
            Self::Idea => "IDEA",
            Self::Bug => "BUG",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "task" => Some(Self::Task),
            "idea" => Some(Self::Idea),
            "bug" => Some(Self::Bug),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::Low, Priority::Medium, Priority::High, Priority::Urgent];

    pub fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn bars(self) -> &'static str {
        match self {
            Self::Low => "▂   Low",
            Self::Medium => "▂▄  Med",
            Self::High => "▂▄▆ High",
            Self::Urgent => "▂▄▆█ Urg",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "urgent" | "urg" => Some(Self::Urgent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkItem {
    pub id: String,
    pub space_id: String,
    pub key: String,
    pub title: String,
    pub status: Lane,
    pub kind: ItemKind,
    pub priority: Priority,
    pub module: String,
    pub labels: String,
    pub notes: String,
    pub is_pinned: bool,
    pub is_archived: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl WorkItem {
    /// Out-of-order multi-word search across key, title, module, labels, and notes.
    pub fn matches_query(&self, query: &str) -> bool {
        let tokens: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {} {} {} {} {}",
            self.key,
            self.title,
            self.module,
            self.labels,
            self.notes,
            self.kind.id(),
            self.status.id()
        )
        .to_lowercase();
        tokens.iter().all(|tok| haystack.contains(tok))
    }
}

impl fmt::Display for WorkItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] {} ({})",
            self.key,
            self.kind.badge(),
            self.title,
            self.status.title()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEvent {
    pub id: String,
    pub item_id: String,
    pub actor: String,
    pub summary: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceBundle {
    pub version: u32,
    pub spaces: Vec<Space>,
    pub items: Vec<WorkItem>,
    pub history: Vec<HistoryEvent>,
    #[serde(default)]
    pub docs: Vec<crate::DocPage>,
    #[serde(default)]
    pub mind_nodes: Vec<crate::MindNode>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lane_progression_clamps_cleanly() {
        assert_eq!(Lane::Backlog.next(), Lane::Todo);
        assert_eq!(Lane::Todo.next(), Lane::InProgress);
        assert_eq!(Lane::InProgress.next(), Lane::Done);
        assert_eq!(Lane::Done.next(), Lane::Done);
        assert_eq!(Lane::Done.prev(), Lane::InProgress);
        assert_eq!(Lane::Backlog.prev(), Lane::Backlog);
    }

    #[test]
    fn out_of_order_multi_word_search_matches() {
        let item = WorkItem {
            id: "1".into(),
            space_id: "web".into(),
            key: "WEB-5".into(),
            title: "Dark mode for the blog".into(),
            status: Lane::InProgress,
            kind: ItemKind::Task,
            priority: Priority::High,
            module: "Launch".into(),
            labels: "Design, Content".into(),
            notes: "Support live Omarchy colors.toml".into(),
            is_pinned: true,
            is_archived: false,
            created_at: 10,
            updated_at: 10,
        };
        assert!(item.matches_query("blog dark web-5"));
        assert!(item.matches_query("omarchy launch design"));
        assert!(!item.matches_query("blog missingtoken"));
        assert_eq!(item.to_string(), "WEB-5 [TASK] Dark mode for the blog (In progress)");
    }
}
