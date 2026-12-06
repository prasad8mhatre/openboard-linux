//! Obsidian + Notion Knowledgebase (`DocPage`, `[[WikiLinks]]`, `Backlink`) and
//! Visual Mindmap / Knowledge Graph (`MindNode`, `GraphLayout`, radial & tree layout math).

use crate::{ItemTitle, Lane, Space, WorkItem};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocPage {
    pub id: String,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub slug: String,
    pub icon: String,
    pub title: String,
    pub tags: String,
    pub body: String,
    pub is_pinned: bool,
    pub updated_at: i64,
}

impl DocPage {
    pub fn new(space_id: &str, raw_title: &str, icon: &str, body: &str, now: i64) -> Self {
        let title = ItemTitle::clean(raw_title);
        Self {
            id: Uuid::new_v4().to_string(),
            space_id: space_id.to_string(),
            parent_id: None,
            slug: slugify(&title),
            icon: if icon.trim().is_empty() { "📘".into() } else { icon.trim().into() },
            title,
            tags: String::new(),
            body: body.to_string(),
            is_pinned: false,
            updated_at: now,
        }
    }

    pub fn outgoing_wikilinks(&self) -> Vec<String> {
        extract_wikilinks(&self.body)
    }

    pub fn matches_query(&self, query: &str) -> bool {
        let tokens: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).collect();
        if tokens.is_empty() {
            return true;
        }
        let hay = format!("{} {} {} {}", self.title, self.slug, self.tags, self.body).to_lowercase();
        tokens.iter().all(|t| hay.contains(t))
    }
}

pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() { "untitled".into() } else { trimmed }
}

/// Extracts `[[Target]]` and `[[Target|Alias]]` targets in appearance order without duplicates.
pub fn extract_wikilinks(markdown: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = markdown;
    while let Some(open) = rest.find("[[") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else { break };
        let inside = &after[..close];
        let target = inside.split('|').next().unwrap_or("").trim();
        if !target.is_empty()
            && !target.contains('\n')
            && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(target))
        {
            out.push(target.to_string());
        }
        rest = &after[close + 2..];
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backlink {
    /// `"doc"` or `"task"`.
    pub source_kind: String,
    pub source_id: String,
    pub source_label: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindNode {
    pub id: String,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub label: String,
    pub color: String,
    pub linked_key: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphNodeKind {
    SpaceRoot,
    ModuleHub,
    WikiHub,
    WorkItem(Lane),
    DocPage,
    MindIdea,
}

#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    pub sublabel: String,
    pub kind: GraphNodeKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl GraphNode {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        let hw = self.width * 0.5;
        let hh = self.height * 0.5;
        px >= self.x - hw && px <= self.x + hw && py >= self.y - hh && py <= self.y + hh
    }
}

#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub from_id: String,
    pub to_id: String,
    pub dashed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GraphLayout {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl GraphLayout {
    pub fn hit_test(&self, world_x: f64, world_y: f64) -> Option<&GraphNode> {
        self.nodes.iter().rev().find(|n| n.contains(world_x, world_y))
    }
}

/// Builds a crisp 3-column left-to-right Mindmap + Obsidian WikiLink cross-graph for a Space:
/// Column 0 (Root): Active Space
/// Column 1 (Branches): Modules + Knowledgebase Hub
/// Column 2 (Leaves): Active WorkItems + DocPages, with dashed cross-edges for `[[WikiLinks]]`!
pub fn layout_knowledge_graph(space: &Space, items: &[WorkItem], docs: &[DocPage]) -> GraphLayout {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    // Group items by module
    let mut by_mod: std::collections::BTreeMap<String, Vec<&WorkItem>> = std::collections::BTreeMap::new();
    for it in items.iter().filter(|i| !i.is_archived) {
        let m = if it.module.trim().is_empty() {
            "General".to_string()
        } else {
            it.module.trim().to_string()
        };
        by_mod.entry(m).or_default().push(it);
    }

    let mut leaf_cursor_y = 60.0_f64;
    let leaf_step_y = 64.0_f64;
    let mut branch_centers = Vec::new();

    // 1. Module branches & task leaves (right side of root)
    for (mod_idx, (mod_name, mod_items)) in by_mod.iter().enumerate() {
        let mod_id = format!("mod:{mod_idx}:{mod_name}");
        let start_y = leaf_cursor_y;
        for it in mod_items {
            let node_id = format!("task:{}", it.key);
            nodes.push(GraphNode {
                id: node_id.clone(),
                label: truncate(&it.title, 26),
                sublabel: format!("{} · {}", it.key, it.status.title()),
                kind: GraphNodeKind::WorkItem(it.status),
                x: 680.0,
                y: leaf_cursor_y,
                width: 224.0,
                height: 48.0,
            });
            edges.push(GraphEdge {
                from_id: mod_id.clone(),
                to_id: node_id,
                dashed: false,
            });
            leaf_cursor_y += leaf_step_y;
        }
        let end_y = (leaf_cursor_y - leaf_step_y).max(start_y);
        let mid_y = (start_y + end_y) * 0.5;
        branch_centers.push(mid_y);

        nodes.push(GraphNode {
            id: mod_id.clone(),
            label: mod_name.clone(),
            sublabel: format!("{} items", mod_items.len()),
            kind: GraphNodeKind::ModuleHub,
            x: 380.0,
            y: mid_y,
            width: 164.0,
            height: 44.0,
        });
        edges.push(GraphEdge {
            from_id: "root".into(),
            to_id: mod_id,
            dashed: false,
        });
        leaf_cursor_y += 20.0;
    }

    // 2. Knowledgebase branch & Wiki page leaves
    if !docs.is_empty() {
        let hub_id = "hub:docs".to_string();
        let start_y = leaf_cursor_y;
        for doc in docs {
            let doc_node_id = format!("doc:{}", doc.id);
            nodes.push(GraphNode {
                id: doc_node_id.clone(),
                label: truncate(&format!("{} {}", doc.icon, doc.title), 26),
                sublabel: format!("[[{}]]", doc.slug),
                kind: GraphNodeKind::DocPage,
                x: 680.0,
                y: leaf_cursor_y,
                width: 224.0,
                height: 48.0,
            });
            edges.push(GraphEdge {
                from_id: hub_id.clone(),
                to_id: doc_node_id.clone(),
                dashed: false,
            });

            // Add dashed Obsidian-style cross-links whenever a DocPage links to `[[WEB-4]]` or `[[Other Doc]]`!
            for target in doc.outgoing_wikilinks() {
                if let Some(matched_task) = items.iter().find(|i| i.key.eq_ignore_ascii_case(&target)) {
                    edges.push(GraphEdge {
                        from_id: doc_node_id.clone(),
                        to_id: format!("task:{}", matched_task.key),
                        dashed: true,
                    });
                } else if let Some(matched_doc) = docs.iter().find(|d| {
                    d.id != doc.id
                        && (d.title.eq_ignore_ascii_case(&target) || d.slug.eq_ignore_ascii_case(&slugify(&target)))
                }) {
                    edges.push(GraphEdge {
                        from_id: doc_node_id.clone(),
                        to_id: format!("doc:{}", matched_doc.id),
                        dashed: true,
                    });
                }
            }
            leaf_cursor_y += leaf_step_y;
        }
        let end_y = (leaf_cursor_y - leaf_step_y).max(start_y);
        let mid_y = (start_y + end_y) * 0.5;
        branch_centers.push(mid_y);

        nodes.push(GraphNode {
            id: hub_id.clone(),
            label: "📚 Knowledgebase".into(),
            sublabel: format!("{} pages", docs.len()),
            kind: GraphNodeKind::WikiHub,
            x: 380.0,
            y: mid_y,
            width: 176.0,
            height: 44.0,
        });
        edges.push(GraphEdge {
            from_id: "root".into(),
            to_id: hub_id,
            dashed: false,
        });
    }

    let root_y = if branch_centers.is_empty() {
        220.0
    } else {
        let first = branch_centers.first().copied().unwrap_or(220.0);
        let last = branch_centers.last().copied().unwrap_or(220.0);
        (first + last) * 0.5
    };

    nodes.push(GraphNode {
        id: "root".into(),
        label: space.name.clone(),
        sublabel: format!("Space · {}", space.prefix),
        kind: GraphNodeKind::SpaceRoot,
        x: 120.0,
        y: root_y,
        width: 184.0,
        height: 52.0,
    });

    GraphLayout { nodes, edges }
}

/// Layouts user-editable freeform Brainstorm Mindmap tree (`MindNode` hierarchy).
pub fn layout_brainstorm_tree(space: &Space, mind_nodes: &[MindNode]) -> GraphLayout {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    let roots: Vec<&MindNode> = mind_nodes
        .iter()
        .filter(|n| n.parent_id.is_none() || !mind_nodes.iter().any(|p| Some(&p.id) == n.parent_id.as_ref()))
        .collect();

    let mut cursor_y = 72.0_f64;

    fn place_subtree(
        node: &MindNode,
        all: &[MindNode],
        depth: usize,
        cursor_y: &mut f64,
        nodes: &mut Vec<GraphNode>,
        edges: &mut Vec<GraphEdge>,
    ) -> f64 {
        let children: Vec<&MindNode> = all
            .iter()
            .filter(|c| c.parent_id.as_deref() == Some(node.id.as_str()))
            .collect();
        let x = 140.0 + (depth as f64) * 260.0;
        let my_y = if children.is_empty() {
            let y = *cursor_y;
            *cursor_y += 68.0;
            y
        } else {
            let mut child_ys = Vec::new();
            for ch in children {
                let cy = place_subtree(ch, all, depth + 1, cursor_y, nodes, edges);
                edges.push(GraphEdge {
                    from_id: format!("mind:{}", node.id),
                    to_id: format!("mind:{}", ch.id),
                    dashed: false,
                });
                child_ys.push(cy);
            }
            let first = child_ys.first().copied().unwrap_or(100.0);
            let last = child_ys.last().copied().unwrap_or(100.0);
            (first + last) * 0.5
        };

        let sub = match &node.linked_key {
            Some(k) => format!("Linked -> {k}"),
            None if depth == 0 => "Root idea".to_string(),
            None => "Idea node".to_string(),
        };
        nodes.push(GraphNode {
            id: format!("mind:{}", node.id),
            label: truncate(&node.label, 26),
            sublabel: sub,
            kind: if depth == 0 { GraphNodeKind::SpaceRoot } else { GraphNodeKind::MindIdea },
            x,
            y: my_y,
            width: 204.0,
            height: 48.0,
        });
        my_y
    }

    if roots.is_empty() {
        nodes.push(GraphNode {
            id: "root".into(),
            label: format!("{} Mindmap", space.name),
            sublabel: "Click '+ Child' or '✨ AI Branch'".into(),
            kind: GraphNodeKind::SpaceRoot,
            x: 200.0,
            y: 200.0,
            width: 224.0,
            height: 52.0,
        });
    } else {
        for r in roots {
            place_subtree(r, mind_nodes, 0, &mut cursor_y, &mut nodes, &mut edges);
        }
    }

    GraphLayout { nodes, edges }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let slice: String = chars.into_iter().take(max_chars.saturating_sub(1)).collect();
        format!("{slice}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_obsidian_wikilinks_and_aliases_cleanly() {
        let md = "See [[Architecture ADR]] and [[WEB-4|Redirect bug]], plus [[Architecture ADR]] again.";
        let links = extract_wikilinks(md);
        assert_eq!(links, vec!["Architecture ADR", "WEB-4"]);
    }

    #[test]
    fn layouts_knowledge_graph_with_wikilink_cross_edges() {
        let sp = Space {
            id: "web".into(),
            prefix: "WEB".into(),
            name: "Personal Website".into(),
            accent: "#3e63dd".into(),
            next_seq: 2,
        };
        let item = WorkItem {
            id: "i1".into(),
            space_id: "web".into(),
            key: "WEB-1".into(),
            title: "Ship blog".into(),
            status: Lane::InProgress,
            kind: crate::ItemKind::Task,
            priority: crate::Priority::High,
            module: "Launch".into(),
            labels: "".into(),
            notes: "".into(),
            is_pinned: false,
            is_archived: false,
            created_at: 1,
            updated_at: 1,
        };
        let doc = DocPage::new("web", "Launch Playbook", "🚀", "Tracks [[WEB-1]] rollout.", 1);
        let graph = layout_knowledge_graph(&sp, &[item], &[doc]);
        assert!(graph.nodes.len() >= 4);
        // Verify dashed WikiLink cross-edge exists -> task:WEB-1
        assert!(graph.edges.iter().any(|e| e.dashed && e.to_id == "task:WEB-1"));
        // Verify hit testing finds a node at its center
        let first = &graph.nodes[0];
        assert_eq!(graph.hit_test(first.x, first.y).map(|n| &n.id), Some(&first.id));
    }
}
