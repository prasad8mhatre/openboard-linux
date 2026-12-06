//! Local-first AI Copilot engine for OpenBoard:
//! 1. **AI Architect (`plan_goal`)**: Decomposes a natural-language project goal into structured
//!    `PlannedItem` cards with `ItemKind`, `Priority`, `Lane`, `module`, `labels`, and Markdown notes.
//! 2. **AI Subtask & Spec Expander (`expand_item`)**: Generates a concrete Markdown implementation
//!    checklist, edge cases, and acceptance criteria for any `WorkItem`, plus smart triage suggestions.
//! 3. **AI Standup & Bottleneck Radar (`standup_radar`)**: Analyzes a Space's active board to surface
//!    stuck high-priority bottlenecks, recommend the #1 Next Best Action, and draft a copy-ready
//!    Markdown daily standup brief.
//!
//! Provider chain (100% local-first by default):
//! - Local **Ollama** (`OLLAMA_HOST` or `http://127.0.0.1:11434`) when running
//! - Local **LM Studio** (`LM_STUDIO_URL` or `http://127.0.0.1:1234/v1`) when running
//! - Built-in **Instant Offline Heuristic Planner** (< 1 ms, zero network, deterministic & testable)

use crate::{ItemKind, Lane, Priority, Space, WorkItem};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedItem {
    pub title: String,
    pub kind: ItemKind,
    pub priority: Priority,
    pub status: Lane,
    pub module: String,
    pub labels: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandedSpec {
    pub provider: String,
    pub suggested_priority: Priority,
    pub suggested_module: String,
    pub suggested_labels: String,
    pub markdown_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandupReport {
    pub provider: String,
    pub headline: String,
    pub health_score: u32,
    pub next_best_key: Option<String>,
    pub next_best_reason: String,
    pub bottlenecks: Vec<String>,
    pub markdown_brief: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiBackend {
    Ollama { url: String, model: String },
    LmStudio { url: String, model: String },
    OfflineSmartEngine,
}

impl AiBackend {
    pub fn label(&self) -> String {
        match self {
            Self::Ollama { model, .. } => format!("Ollama ({model})"),
            Self::LmStudio { model, .. } => format!("LM Studio ({model})"),
            Self::OfflineSmartEngine => "Built-in Local AI Engine (Offline)".to_string(),
        }
    }
}

/// Probes localhost Ollama and LM Studio with a 300 ms timeout; never blocks or fails offline.
pub fn detect_backend() -> AiBackend {
    if std::env::var("OPENBOARD_FORCE_OFFLINE_AI").as_deref() == Ok("1") {
        return AiBackend::OfflineSmartEngine;
    }

    let ollama_base = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://127.0.0.1:11434".to_string());
    if let Some(body) = curl_get(&format!("{ollama_base}/api/tags"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&body)
        && let Some(model) = v["models"]
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str())
                    .find(|n| !n.to_lowercase().contains("embed"))
            })
    {
        return AiBackend::Ollama {
            url: ollama_base,
            model: model.to_string(),
        };
    }

    let lms_base = std::env::var("LM_STUDIO_URL").unwrap_or_else(|_| "http://127.0.0.1:1234/v1".to_string());
    if let Some(body) = curl_get(&format!("{lms_base}/models"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&body)
        && let Some(model) = v["data"]
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str())
                    .find(|n| !n.to_lowercase().contains("embed"))
            })
    {
        return AiBackend::LmStudio {
            url: lms_base,
            model: model.to_string(),
        };
    }

    AiBackend::OfflineSmartEngine
}

fn curl_get(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--connect-timeout", "0.25", "--max-time", "0.6", url])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_post_json(url: &str, payload: &serde_json::Value) -> Option<String> {
    let body = serde_json::to_string(payload).ok()?;
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "0.4",
            "--max-time",
            "18",
            "-H",
            "Content-Type: application/json",
            "-d",
            &body,
            url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn ask_local_llm(backend: &AiBackend, prompt: &str) -> Option<String> {
    match backend {
        AiBackend::Ollama { url, model } => {
            let resp = curl_post_json(
                &format!("{url}/api/generate"),
                &serde_json::json!({
                    "model": model,
                    "prompt": prompt,
                    "stream": false,
                    "options": { "temperature": 0.3 }
                }),
            )?;
            let v: serde_json::Value = serde_json::from_str(&resp).ok()?;
            v["response"].as_str().map(ToString::to_string)
        }
        AiBackend::LmStudio { url, model } => {
            let resp = curl_post_json(
                &format!("{url}/chat/completions"),
                &serde_json::json!({
                    "model": model,
                    "messages": [{"role": "user", "content": prompt}],
                    "temperature": 0.3
                }),
            )?;
            let v: serde_json::Value = serde_json::from_str(&resp).ok()?;
            v["choices"][0]["message"]["content"].as_str().map(ToString::to_string)
        }
        AiBackend::OfflineSmartEngine => None,
    }
}

/// WOW Feature 1: Decompose a high-level goal into 5 actionable, domain-tailored Kanban items.
pub fn plan_goal(goal: &str) -> (String, Vec<PlannedItem>) {
    let clean_goal = crate::ItemTitle::clean(goal);
    let backend = detect_backend();

    if let Some(raw) = ask_local_llm(
        &backend,
        &format!(
            "Break this project goal into 5 concise software/personal tasks as a JSON array of objects \
             with keys title, kind (task|idea|bug), priority (low|medium|high|urgent), status (backlog|todo|in-progress), \
             module, labels, notes. Goal: {clean_goal}. Output ONLY valid JSON array."
        ),
    ) && let Some(parsed) = extract_json_plan(&raw)
        && !parsed.is_empty()
    {
        return (backend.label(), parsed);
    }

    (backend.label(), heuristic_plan_goal(&clean_goal))
}

fn extract_json_plan(raw: &str) -> Option<Vec<PlannedItem>> {
    let start = raw.find('[')?;
    let end = raw.rfind(']')?;
    let slice = &raw[start..=end];
    let arr: Vec<serde_json::Value> = serde_json::from_str(slice).ok()?;
    let mut out = Vec::new();
    for v in arr.into_iter().take(7) {
        let title = v["title"].as_str()?.trim();
        if title.is_empty() {
            continue;
        }
        out.push(PlannedItem {
            title: title.to_string(),
            kind: v["kind"].as_str().and_then(ItemKind::from_str).unwrap_or(ItemKind::Task),
            priority: v["priority"].as_str().and_then(Priority::from_str).unwrap_or(Priority::Medium),
            status: v["status"].as_str().and_then(Lane::from_str).unwrap_or(Lane::Todo),
            module: v["module"].as_str().unwrap_or("Core").to_string(),
            labels: v["labels"].as_str().unwrap_or("AI Plan").to_string(),
            notes: v["notes"].as_str().unwrap_or("").to_string(),
        });
    }
    Some(out)
}

fn heuristic_plan_goal(goal: &str) -> Vec<PlannedItem> {
    let lower = goal.to_lowercase();
    if lower.contains("move") || lower.contains("apartment") || lower.contains("house") {
        vec![
            PlannedItem {
                title: format!("Confirm moving date & book movers for {goal}"),
                kind: ItemKind::Task,
                priority: Priority::Urgent,
                status: Lane::InProgress,
                module: "Logistics".into(),
                labels: "Timeline, Admin".into(),
                notes: "- [ ] Compare 3 local mover quotes\n- [ ] Reserve elevator & loading window\n- [ ] Confirm insurance coverage".into(),
            },
            PlannedItem {
                title: "Declutter & box non-essential rooms first".into(),
                kind: ItemKind::Task,
                priority: Priority::High,
                status: Lane::Todo,
                module: "Packing".into(),
                labels: "Home".into(),
                notes: "- [ ] Label boxes by target room + priority\n- [ ] Photograph electronics wiring before unplugging".into(),
            },
            PlannedItem {
                title: "Transfer fiber internet, electricity, and address records".into(),
                kind: ItemKind::Task,
                priority: Priority::High,
                status: Lane::Todo,
                module: "Utilities".into(),
                labels: "Admin".into(),
                notes: "- [ ] Schedule ISP install 2 days before move-in\n- [ ] Update bank & postal forwarding".into(),
            },
            PlannedItem {
                title: "Pack 48-hour essentials duffel & tool kit".into(),
                kind: ItemKind::Idea,
                priority: Priority::Medium,
                status: Lane::Backlog,
                module: "Packing".into(),
                labels: "Day-One".into(),
                notes: "- [ ] Chargers, hex keys, box cutter, bedding, kettle".into(),
            },
            PlannedItem {
                title: "Walkthrough inspection & meter photos at handover".into(),
                kind: ItemKind::Task,
                priority: Priority::Medium,
                status: Lane::Backlog,
                module: "Logistics".into(),
                labels: "Checklist".into(),
                notes: "- [ ] Photograph water/electric meters\n- [ ] Test smoke detectors & keys".into(),
            },
        ]
    } else if lower.contains("read") || lower.contains("book") || lower.contains("study") || lower.contains("learn") {
        vec![
            PlannedItem {
                title: format!("Map syllabus & top 3 primary sources for: {goal}"),
                kind: ItemKind::Task,
                priority: Priority::High,
                status: Lane::InProgress,
                module: "Curriculum".into(),
                labels: "Research".into(),
                notes: "- [ ] Pick 1 foundational book and 2 hands-on papers\n- [ ] Block 45-min daily deep-focus slot".into(),
            },
            PlannedItem {
                title: "Set up Zettelkasten summary notes & spaced flashcards".into(),
                kind: ItemKind::Task,
                priority: Priority::Medium,
                status: Lane::Todo,
                module: "Retention".into(),
                labels: "Notes".into(),
                notes: "- [ ] Summarize each chapter in 5 bullet points of own words".into(),
            },
            PlannedItem {
                title: "Build a miniature proof-of-concept project applying concepts".into(),
                kind: ItemKind::Idea,
                priority: Priority::High,
                status: Lane::Todo,
                module: "Practice".into(),
                labels: "Hands-On".into(),
                notes: "- [ ] Implement core algorithm from scratch\n- [ ] Write unit test benchmarks".into(),
            },
            PlannedItem {
                title: "Publish synthesis post teaching what worked".into(),
                kind: ItemKind::Task,
                priority: Priority::Low,
                status: Lane::Backlog,
                module: "Synthesis".into(),
                labels: "Writing".into(),
                notes: "- [ ] Draft diagrams & key takeaways".into(),
            },
        ]
    } else {
        // Software / product / general engineering blueprint tailored to `goal`
        vec![
            PlannedItem {
                title: format!("Define scope & architecture brief for: {goal}"),
                kind: ItemKind::Task,
                priority: Priority::High,
                status: Lane::InProgress,
                module: "Architecture".into(),
                labels: "Spec, AI Plan".into(),
                notes: format!("## Goal\n{goal}\n\n## Checklist\n- [ ] Lock v1 acceptance criteria\n- [ ] Identify non-goals & edge cases\n- [ ] Sketch data schema"),
            },
            PlannedItem {
                title: format!("Implement core domain logic & unit tests ({goal})"),
                kind: ItemKind::Task,
                priority: Priority::Urgent,
                status: Lane::Todo,
                module: "Core".into(),
                labels: "Rust, Tests".into(),
                notes: "- [ ] Pure domain types with zero UI coupling\n- [ ] Table-driven unit tests covering failure paths".into(),
            },
            PlannedItem {
                title: "Build responsive UI surface & keyboard shortcuts".into(),
                kind: ItemKind::Task,
                priority: Priority::High,
                status: Lane::Todo,
                module: "Interface".into(),
                labels: "UX, Responsive".into(),
                notes: "- [ ] Verify narrow tiled width (640 px) and wide desktop\n- [ ] Bind keyboard accelerators + tooltips".into(),
            },
            PlannedItem {
                title: "Audit failure states, latency, and edge-case bugs".into(),
                kind: ItemKind::Bug,
                priority: Priority::Medium,
                status: Lane::Backlog,
                module: "Quality".into(),
                labels: "QA".into(),
                notes: "- [ ] Empty state & offline resilience\n- [ ] Verify < 50 ms interaction response".into(),
            },
            PlannedItem {
                title: "Package release build & write quickstart changelog".into(),
                kind: ItemKind::Idea,
                priority: Priority::Medium,
                status: Lane::Backlog,
                module: "Launch".into(),
                labels: "Release".into(),
                notes: "- [ ] Run full self-test & layout probe\n- [ ] Tag release artifact".into(),
            },
        ]
    }
}

/// WOW Feature 2: Expand a single WorkItem into a structured Markdown spec + smart triage.
pub fn expand_item(item: &WorkItem) -> ExpandedSpec {
    let backend = detect_backend();
    let lower = item.title.to_lowercase();

    let suggested_priority = if lower.contains("crash")
        || lower.contains("security")
        || lower.contains("urgent")
        || lower.contains("loop")
        || lower.contains("fix")
    {
        Priority::Urgent
    } else if lower.contains("ship") || lower.contains("launch") || lower.contains("core") || lower.contains("book") {
        Priority::High
    } else {
        item.priority
    };

    let suggested_module = if !item.module.trim().is_empty() {
        item.module.clone()
    } else if lower.contains("test") || lower.contains("fix") || lower.contains("bug") {
        "Quality".to_string()
    } else if lower.contains("dark") || lower.contains("ui") || lower.contains("page") || lower.contains("design") {
        "Design".to_string()
    } else {
        "Core".to_string()
    };

    let suggested_labels = if !item.labels.trim().is_empty() {
        item.labels.clone()
    } else {
        match item.kind {
            ItemKind::Bug => "Bug, Triage".to_string(),
            ItemKind::Idea => "RFC, Exploration".to_string(),
            ItemKind::Task => "Actionable".to_string(),
        }
    };

    let llm_notes = ask_local_llm(
        &backend,
        &format!(
            "Write a concise Markdown implementation checklist (4 checkboxes) and 2 edge cases for task '{}' ({}). No preamble.",
            item.title, item.key
        ),
    );

    let generated_section = llm_notes.unwrap_or_else(|| match item.kind {
        ItemKind::Bug => format!(
            "## Root-cause & fix plan ({})\n\
             - [ ] Write a minimal deterministic reproduction test for **{}**\n\
             - [ ] Isolate state transition causing the regression\n\
             - [ ] Apply fix and verify zero side effects on adjacent flows\n\
             - [ ] Re-run `--selftest` and light/dark snapshots\n\n\
             ### Edge cases\n\
             - Concurrent / repeated trigger before completion\n\
             - Empty or malformed persisted input",
            item.key, item.title
        ),
        ItemKind::Idea => format!(
            "## Discovery & prototype plan ({})\n\
             - [ ] Define the 1-sentence user outcome for **{}**\n\
             - [ ] Build smallest vertical slice behind keyboard shortcut\n\
             - [ ] Measure UX clarity at narrow and wide window widths\n\n\
             ### Open questions\n\
             - What can we cut so v1 ships in one sitting?",
            item.key, item.title
        ),
        ItemKind::Task => format!(
            "## Execution checklist ({})\n\
             - [ ] Confirm inputs and expected output for **{}**\n\
             - [ ] Implement core step and persist state atomically\n\
             - [ ] Verify keyboard navigation, tooltips, and error copy\n\
             - [ ] Mark Done (`Ctrl+Enter`) once verified\n\n\
             ### Acceptance check\n\
             - Works offline with zero layout clipping at half-screen width",
            item.key, item.title
        ),
    });

    let markdown_notes = if item.notes.trim().is_empty() {
        generated_section
    } else if item.notes.contains("## ") {
        item.notes.clone()
    } else {
        format!("{}\n\n{}", item.notes.trim(), generated_section)
    };

    ExpandedSpec {
        provider: backend.label(),
        suggested_priority,
        suggested_module,
        suggested_labels,
        markdown_notes,
    }
}

/// WOW Feature 3: Analyze a Space's board to generate a Standup Brief, Health Score, and Next Best Action.
pub fn standup_radar(space: &Space, active: &[WorkItem]) -> StandupReport {
    let backend = detect_backend();
    let total = active.len();
    let backlog: Vec<&WorkItem> = active.iter().filter(|i| i.status == Lane::Backlog).collect();
    let todo: Vec<&WorkItem> = active.iter().filter(|i| i.status == Lane::Todo).collect();
    let in_prog: Vec<&WorkItem> = active.iter().filter(|i| i.status == Lane::InProgress).collect();
    let done: Vec<&WorkItem> = active.iter().filter(|i| i.status == Lane::Done).collect();

    let mut bottlenecks = Vec::new();
    if in_prog.len() > 3 {
        bottlenecks.push(format!(
            "WIP overload: {} items in progress simultaneously (finish 1-2 before starting new work).",
            in_prog.len()
        ));
    }
    for it in active {
        if matches!(it.priority, Priority::Urgent | Priority::High) && it.status == Lane::Backlog {
            bottlenecks.push(format!(
                "{} ({}) is {} priority but still sitting in Backlog.",
                it.key,
                it.title,
                it.priority.id()
            ));
        }
        if it.kind == ItemKind::Bug && it.status != Lane::Done {
            bottlenecks.push(format!("Open bug {} — {} ({}).", it.key, it.title, it.status.title()));
        }
    }

    // Pick #1 Next Best Action: Urgent/High in-progress first, then Urgent/High todo, else first todo/backlog.
    let mut candidates: Vec<&WorkItem> = active.iter().filter(|i| i.status != Lane::Done).collect();
    candidates.sort_by_key(|it| {
        let lane_rank = match it.status {
            Lane::InProgress => 0,
            Lane::Todo => 1,
            Lane::Backlog => 2,
            Lane::Done => 3,
        };
        let prio_rank = match it.priority {
            Priority::Urgent => 0,
            Priority::High => 1,
            Priority::Medium => 2,
            Priority::Low => 3,
        };
        let bug_boost = if it.kind == ItemKind::Bug { 0 } else { 1 };
        (lane_rank, prio_rank, bug_boost)
    });

    let (next_best_key, next_best_reason) = if let Some(top) = candidates.first() {
        (
            Some(top.key.clone()),
            format!(
                "{} — {} ({}, {} priority in {})",
                top.key,
                top.title,
                top.kind.badge(),
                top.priority.id(),
                top.status.title()
            ),
        )
    } else if total == 0 {
        (None, "Board is empty — launch AI Architect (Ctrl+Shift+G) to generate a plan!".into())
    } else {
        (None, "Every active item in this Space is Done!".into())
    };

    let done_ratio = if total == 0 { 100 } else { ((done.len() * 100) / total) as u32 };
    let wip_penalty = if in_prog.len() > 3 { 15 } else { 0 };
    let bug_penalty = (bottlenecks.len().min(3) * 6) as u32;
    let health_score = (75 + done_ratio / 4).saturating_sub(wip_penalty + bug_penalty).clamp(35, 100);

    let headline = if total == 0 {
        format!("{} is ready for your first goal.", space.name)
    } else {
        format!(
            "{}: {}/{} done ({}%), {} in progress, {} queued",
            space.name,
            done.len(),
            total,
            (done.len() * 100) / total,
            in_prog.len(),
            todo.len() + backlog.len()
        )
    };

    let mut md = format!("### Daily Standup — {} (`{}`)\n\n", space.name, space.prefix);
    md.push_str("**Completed**\n");
    if done.is_empty() {
        md.push_str("- _(none yet)_\n");
    } else {
        for it in done.iter().take(5) {
            md.push_str(&format!("- [x] `{}` {}\n", it.key, it.title));
        }
    }
    md.push_str("\n**In Progress Today**\n");
    if in_prog.is_empty() && todo.is_empty() {
        md.push_str("- _(clear board)_\n");
    } else {
        for it in in_prog.iter().chain(todo.iter().take(2)) {
            md.push_str(&format!("- [ ] `{}` {} _({})_\n", it.key, it.title, it.priority.id()));
        }
    }
    if !bottlenecks.is_empty() {
        md.push_str("\n**Risks & Bottlenecks**\n");
        for b in bottlenecks.iter().take(4) {
            md.push_str(&format!("- ⚠️ {b}\n"));
        }
    }

    StandupReport {
        provider: backend.label(),
        headline,
        health_score,
        next_best_key,
        next_best_reason,
        bottlenecks,
        markdown_brief: md,
    }
}

/// WOW Feature 4: Draft a rich Notion/Obsidian-style Knowledgebase page with `[[WikiLinks]]` to active tasks.
pub fn draft_doc(space: &Space, title: &str, active_items: &[WorkItem]) -> (String, String) {
    let backend = detect_backend();
    let clean_title = crate::ItemTitle::clean(title);
    let task_keys: Vec<String> = active_items
        .iter()
        .take(5)
        .map(|i| format!("- [[{}]] — {} _({})_", i.key, i.title, i.status.title()))
        .collect();
    let links_block = if task_keys.is_empty() {
        "- _(Add work items on the Board to link them via `[[KEY]]`)_".to_string()
    } else {
        task_keys.join("\n")
    };

    if let Some(llm_md) = ask_local_llm(
        &backend,
        &format!(
            "Write a concise Notion/Obsidian Markdown knowledgebase page titled '{clean_title}' for project '{}'. \
             Include a `> [!NOTE]` callout, 3 section headings, a checklist, and preserve these WikiLinks:\n{links_block}",
            space.name
        ),
    ) && !llm_md.trim().is_empty()
    {
        return (backend.label(), llm_md);
    }

    let md = format!(
        "> [!NOTE] Overview\n\
         > Living specification and decision log for **{clean_title}** inside `{}` ({}).\n\n\
         ## Context & Goals\n\
         - Establish one single source of truth connecting long-form thinking with actionable Kanban execution.\n\
         - Keep every decision local-first in SQLite with bidirectional `[[WikiLinks]]`.\n\n\
         ## Linked Work Items\n\
         {links_block}\n\n\
         ## Architecture & Key Decisions\n\
         1. **Simplicity first**: ship vertical slices verified by automated checks.\n\
         2. **Offline resilience**: zero cloud lock-in; portable Markdown & JSON export.\n\n\
         ## Action Checklist\n\
         - [x] Create knowledgebase page `{clean_title}`\n\
         - [ ] Review linked tasks on the Mindmap & Graph view\n\
         - [ ] Record final retrospective notes before release\n",
        space.prefix, space.name
    );
    (backend.label(), md)
}

/// WOW Feature 5: Expand any Mindmap node into 4 concrete brainstorm sub-branches.
pub fn branch_mindmap(topic: &str) -> (String, Vec<String>) {
    let backend = detect_backend();
    let clean = crate::ItemTitle::clean(topic);
    if let Some(raw) = ask_local_llm(
        &backend,
        &format!(
            "Give exactly 4 short mindmap sub-branches (max 5 words each, one per line, no numbering) for: {clean}"
        ),
    ) {
        let lines: Vec<String> = raw
            .lines()
            .map(|l| l.trim().trim_start_matches(['-', '*', '•', '1', '2', '3', '4', '.', ' ']).trim().to_string())
            .filter(|l| !l.is_empty() && l.len() <= 48)
            .take(4)
            .collect();
        if lines.len() >= 3 {
            return (backend.label(), lines);
        }
    }

    let lower = clean.to_lowercase();
    let branches = if lower.contains("move") || lower.contains("apartment") {
        vec![
            "Movers & Truck Booking".into(),
            "Room-by-Room Packing".into(),
            "Utilities & Fiber Transfer".into(),
            "Handover Inspection".into(),
        ]
    } else if lower.contains("read") || lower.contains("book") || lower.contains("study") {
        vec![
            "Core Concepts & Mental Models".into(),
            "Key Quotes & Takeaways".into(),
            "Hands-on Experiments".into(),
            "Follow-up Reading".into(),
        ]
    } else {
        vec![
            format!("User Workflow ({clean})"),
            "Architecture & Data Model".into(),
            "Edge Cases & Risks".into(),
            "Launch & Verification".into(),
        ]
    };
    (backend.label(), branches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_ai_architect_generates_structured_plan() {
        // Force offline heuristic so unit test never touches network sockets
        let items = heuristic_plan_goal("Move into new 2BHK apartment");
        assert!(items.len() >= 4);
        assert!(items.iter().any(|i| i.priority == Priority::Urgent));
        assert!(items.iter().all(|i| !i.title.is_empty() && !i.notes.is_empty()));
    }

    #[test]
    fn expand_and_standup_radar_spot_urgent_bugs() {
        let space = Space {
            id: "web".into(),
            prefix: "WEB".into(),
            name: "Personal Website".into(),
            accent: "#3e63dd".into(),
            next_seq: 3,
        };
        let bug = WorkItem {
            id: "1".into(),
            space_id: "web".into(),
            key: "WEB-1".into(),
            title: "Fix HTTPS redirect loop".into(),
            status: Lane::InProgress,
            kind: ItemKind::Bug,
            priority: Priority::High,
            module: "".into(),
            labels: "".into(),
            notes: "".into(),
            is_pinned: false,
            is_archived: false,
            created_at: 10,
            updated_at: 10,
        };
        let spec = expand_item(&bug);
        assert_eq!(spec.suggested_priority, Priority::Urgent);
        assert_eq!(spec.suggested_module, "Quality");
        assert!(spec.markdown_notes.contains("WEB-1"));

        let report = standup_radar(&space, &[bug]);
        assert_eq!(report.next_best_key.as_deref(), Some("WEB-1"));
        assert!(!report.bottlenecks.is_empty());
        assert!(report.markdown_brief.contains("WEB-1"));
    }
}
