//! Headless command line and stdio MCP server. Both run before GTK starts, so they work
//! over SSH, in CI, and from coding agents with no display. Every write is logged in the
//! item's History with the actor that made it ("cli" or "agent").

use crate::{app_paths, model::now, seed_data};
use open_board_core::{BoardStore, ItemKind, Lane, Priority, WorkItem, WorkspaceBundle};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

pub const COMMANDS: &[&str] = &[
    "status", "spaces", "items", "docs", "mindmap", "show", "search", "export", "import", "ai", "mcp",
];

pub fn is_cli(args: &[String]) -> bool {
    args.get(1).is_some_and(|a| COMMANDS.contains(&a.as_str()))
}

pub const USAGE: &str = "CLI (no display needed; add --json for machine output):
  status                               Counts per Space and lane
  spaces                               List Spaces and their key prefixes
  items list [--space WEB] [--status todo] [--archived] [--limit 50]
  items add --title TEXT [--space WEB] [--status todo] [--kind task|idea|bug]
            [--priority low|medium|high|urgent] [--module NAME] [--labels A,B] [--notes TEXT]
  items move KEY LANE                  LANE: backlog | todo | in-progress | done
  items update KEY [--title] [--kind] [--priority] [--module] [--labels] [--notes]
  items archive KEY | items restore KEY   Archive instead of delete; history is kept
  docs list [--space WEB]              List Notion/Obsidian Knowledgebase pages
  docs show SLUG_OR_TITLE              Read page with outgoing [[WikiLinks]] & Backlinks
  docs add --title TEXT [--space WEB] [--tags A,B] [--body MD] [--ai-draft]
  mindmap list [--space WEB]           List Mindmap nodes and task links
  mindmap add --label TEXT [--space WEB] [--parent ID]
  mindmap branch NODE_ID               AI Brainstorm 4 sub-branches under node
  mindmap promote NODE_ID              Promote mindmap node into a Kanban work item
  show KEY                             Item details with full History
  search WORDS...                      Out-of-order search across every Space
  export [FILE]                        Whole workspace as JSON (stdout when no FILE)
  import FILE [--replace]              Merge (default) or replace from JSON
  ai plan --goal TEXT [--space WEB]    AI Architect: decompose goal into structured board items
  ai expand KEY                        AI Subtask Expander: enrich item checklist & triage
  ai standup [--space WEB]             AI Standup & Bottleneck Radar brief
  mcp                                  Stdio MCP server (claude mcp add open-board -- open-board mcp)";

fn open_store() -> Result<BoardStore, String> {
    let store = BoardStore::open(app_paths::store_path()).map_err(|e| e.to_string())?;
    seed_data::seed_if_requested(&store);
    Ok(store)
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn positionals(args: &[String]) -> Vec<String> {
    let valued = [
        "--space", "--status", "--limit", "--title", "--kind", "--priority", "--module", "--labels", "--notes", "--goal",
        "--tags", "--body", "--label", "--parent",
    ];
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if valued.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if a.starts_with("--") {
            continue;
        }
        out.push(a.clone());
    }
    out
}

pub fn item_json(it: &WorkItem) -> Value {
    json!({
        "key": it.key,
        "id": it.id,
        "space": it.space_id,
        "title": it.title,
        "status": it.status.id(),
        "kind": it.kind.id(),
        "priority": it.priority.id(),
        "module": it.module,
        "labels": it.labels,
        "notes": it.notes,
        "pinned": it.is_pinned,
        "archived": it.is_archived,
        "updated_at": it.updated_at,
    })
}

fn item_line(it: &WorkItem) -> String {
    format!(
        "{:<8} {:<5} {:<12} {:<7} {}{}",
        it.key,
        it.kind.badge(),
        it.status.title(),
        it.priority.id(),
        it.title,
        if it.module.is_empty() { String::new() } else { format!("  [{}]", it.module) }
    )
}

fn not_found(key: &str) -> String {
    format!("no work item '{key}'. Run `open-board items list` to see keys")
}

// ----- Shared operations (used by both the CLI and MCP tools) -----

fn op_status(store: &BoardStore) -> Result<Value, String> {
    let spaces = store.spaces().map_err(|e| e.to_string())?;
    let all = store.all_items(true).map_err(|e| e.to_string())?;
    let mut per_space = Vec::new();
    for sp in &spaces {
        let items: Vec<&WorkItem> = all.iter().filter(|i| i.space_id == sp.id && !i.is_archived).collect();
        let lanes: serde_json::Map<String, Value> = Lane::ALL
            .iter()
            .map(|l| (l.id().to_string(), json!(items.iter().filter(|i| i.status == *l).count())))
            .collect();
        per_space.push(json!({"id": sp.id, "prefix": sp.prefix, "name": sp.name, "active": items.len(), "lanes": lanes}));
    }
    Ok(json!({
        "app": app_paths::APP_NAME,
        "version": env!("CARGO_PKG_VERSION"),
        "store": app_paths::store_path().display().to_string(),
        "projects": per_space,
        "items_total": all.len(),
        "active": all.iter().filter(|i| !i.is_archived).count(),
        "archived": all.iter().filter(|i| i.is_archived).count(),
    }))
}

fn op_spaces(store: &BoardStore) -> Result<Value, String> {
    let spaces = store.spaces().map_err(|e| e.to_string())?;
    Ok(json!(spaces
        .iter()
        .map(|s| json!({"id": s.id, "prefix": s.prefix, "name": s.name, "accent": s.accent}))
        .collect::<Vec<_>>()))
}

fn op_list(store: &BoardStore, space: Option<&str>, status: Option<&str>, archived: bool, limit: usize) -> Result<Value, String> {
    let lane = match status {
        Some(s) => Some(Lane::from_str(s).ok_or_else(|| format!("unknown status '{s}'. Use backlog, todo, in-progress, or done"))?),
        None => None,
    };
    let items = store.all_items(true).map_err(|e| e.to_string())?;
    let spaces = store.spaces().map_err(|e| e.to_string())?;
    let space_id = match space {
        Some(sp) => Some(
            spaces
                .iter()
                .find(|s| s.id.eq_ignore_ascii_case(sp) || s.prefix.eq_ignore_ascii_case(sp))
                .map(|s| s.id.clone())
                .ok_or_else(|| format!("unknown space '{sp}'. Run `open-board spaces`"))?,
        ),
        None => None,
    };
    let filtered: Vec<&WorkItem> = items
        .iter()
        .filter(|i| i.is_archived == archived)
        .filter(|i| space_id.as_ref().is_none_or(|s| &i.space_id == s))
        .filter(|i| lane.is_none_or(|l| i.status == l))
        .collect();
    Ok(json!({
        "total": filtered.len(),
        "items": filtered.iter().take(limit).map(|i| item_json(i)).collect::<Vec<_>>(),
    }))
}

#[allow(clippy::too_many_arguments)]
fn op_add(
    store: &BoardStore,
    space: &str,
    title: &str,
    status: Option<&str>,
    kind: Option<&str>,
    priority: Option<&str>,
    module: &str,
    labels: &str,
    notes: &str,
    actor: &str,
) -> Result<Value, String> {
    if title.trim().is_empty() {
        return Err("title is required (--title \"Fix the footer\")".into());
    }
    let lane = status.map(|s| Lane::from_str(s).ok_or(format!("unknown status '{s}'"))).transpose()?.unwrap_or(Lane::Todo);
    let kind = kind.map(|s| ItemKind::from_str(s).ok_or(format!("unknown kind '{s}'"))).transpose()?.unwrap_or(ItemKind::Task);
    let prio = priority.map(|s| Priority::from_str(s).ok_or(format!("unknown priority '{s}'"))).transpose()?.unwrap_or(Priority::Medium);
    let item = store
        .add_item(space, title, lane, kind, prio, module, labels, notes, actor, now())
        .map_err(|_| format!("unknown space '{space}'. Run `open-board spaces`"))?;
    Ok(item_json(&item))
}

fn op_move(store: &BoardStore, key: &str, lane: &str, actor: &str) -> Result<Value, String> {
    let lane = Lane::from_str(lane).ok_or_else(|| format!("unknown lane '{lane}'. Use backlog, todo, in-progress, or done"))?;
    let item = store.move_lane(key, lane, actor, now()).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
    Ok(item_json(&item))
}

#[allow(clippy::too_many_arguments)]
fn op_update(
    store: &BoardStore,
    key: &str,
    title: Option<&str>,
    kind: Option<&str>,
    priority: Option<&str>,
    module: Option<&str>,
    labels: Option<&str>,
    notes: Option<&str>,
    actor: &str,
) -> Result<Value, String> {
    let mut it = store.find_by_key_or_id(key).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
    let mut changed = Vec::new();
    if let Some(t) = title {
        it.title = t.to_string();
        changed.push("title");
    }
    if let Some(k) = kind {
        it.kind = ItemKind::from_str(k).ok_or(format!("unknown kind '{k}'"))?;
        changed.push("type");
    }
    if let Some(p) = priority {
        it.priority = Priority::from_str(p).ok_or(format!("unknown priority '{p}'"))?;
        changed.push("priority");
    }
    if let Some(m) = module {
        it.module = m.trim().to_string();
        changed.push("module");
    }
    if let Some(l) = labels {
        it.labels = l.trim().to_string();
        changed.push("labels");
    }
    if let Some(n) = notes {
        it.notes = n.to_string();
        changed.push("notes");
    }
    if changed.is_empty() {
        return Err("nothing to update. Pass --title, --kind, --priority, --module, --labels, or --notes".into());
    }
    let summary = format!("Edited {}", changed.join(", "));
    let saved = store.update_item(&it, actor, &summary, now()).map_err(|e| e.to_string())?;
    Ok(item_json(&saved))
}

fn op_archive(store: &BoardStore, key: &str, archived: bool, actor: &str) -> Result<Value, String> {
    let item = store.set_archived(key, archived, actor, now()).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
    Ok(item_json(&item))
}

fn op_show(store: &BoardStore, key: &str) -> Result<Value, String> {
    let item = store.find_by_key_or_id(key).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
    let history = store.history_for_item(&item.id).map_err(|e| e.to_string())?;
    let mut v = item_json(&item);
    v["history"] = json!(history
        .iter()
        .map(|h| json!({"actor": h.actor, "summary": h.summary, "at": h.created_at}))
        .collect::<Vec<_>>());
    Ok(v)
}

fn op_search(store: &BoardStore, query: &str, limit: usize) -> Result<Value, String> {
    let hits = store.search(query).map_err(|e| e.to_string())?;
    let docs = store.search_docs(query).map_err(|e| e.to_string())?;
    Ok(json!({
        "total": hits.len() + docs.len(),
        "items": hits.iter().take(limit).map(item_json).collect::<Vec<_>>(),
        "docs": docs.iter().take(limit).collect::<Vec<_>>(),
    }))
}

// ----- CLI -----

pub fn run(args: &[String]) -> i32 {
    let cmd = args[1].as_str();
    let rest: Vec<String> = args[2..].to_vec();
    let json_out = rest.iter().any(|a| a == "--json");

    if cmd == "mcp" {
        return match open_store() {
            Ok(store) => serve_mcp(store),
            Err(e) => {
                eprintln!("error: {e}");
                1
            }
        };
    }

    let store = match open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let pos = positionals(&rest);
    let limit = flag(&rest, "--limit").and_then(|l| l.parse().ok()).unwrap_or(50);

    let result: Result<(Value, String), String> = (|| match cmd {
        "status" => {
            let v = op_status(&store)?;
            let mut text = format!("{} · {} active, {} archived\n", app_paths::APP_NAME, v["active"], v["archived"]);
            for p in v["projects"].as_array().into_iter().flatten() {
                text.push_str(&format!(
                    "  {:<5} {:<20} backlog {}  todo {}  in progress {}  done {}\n",
                    p["prefix"].as_str().unwrap_or(""),
                    p["name"].as_str().unwrap_or(""),
                    p["lanes"]["backlog"], p["lanes"]["todo"], p["lanes"]["in-progress"], p["lanes"]["done"]
                ));
            }
            Ok((v, text))
        }
        "spaces" => {
            let v = op_spaces(&store)?;
            let text = v
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| format!("{:<5} {}\n", s["prefix"].as_str().unwrap_or(""), s["name"].as_str().unwrap_or("")))
                .collect();
            Ok((v, text))
        }
        "search" => {
            let q = pos.join(" ");
            let v = op_search(&store, &q, limit)?;
            let hits = store.search(&q).map_err(|e| e.to_string())?;
            let docs = store.search_docs(&q).map_err(|e| e.to_string())?;
            let mut text: String = hits.iter().take(limit).map(|i| item_line(i) + "\n").collect();
            for d in docs.iter().take(limit) {
                text.push_str(&format!("DOC     {} {:<20} [{}]\n", d.icon, d.title, d.slug));
            }
            Ok((v, text))
        }
        "show" => {
            let key = pos.first().ok_or("usage: open-board show KEY")?;
            let v = op_show(&store, key)?;
            let mut text = format!(
                "{} {} [{}] {}\nstatus {} · priority {} · module {} · labels {}\n\n{}\n\nHistory:\n",
                v["key"].as_str().unwrap_or(""),
                v["kind"].as_str().unwrap_or(""),
                v["status"].as_str().unwrap_or(""),
                v["title"].as_str().unwrap_or(""),
                v["status"].as_str().unwrap_or(""),
                v["priority"].as_str().unwrap_or(""),
                v["module"].as_str().unwrap_or("-"),
                v["labels"].as_str().unwrap_or("-"),
                v["notes"].as_str().unwrap_or("")
            );
            for h in v["history"].as_array().into_iter().flatten() {
                text.push_str(&format!("  {:<6} {}\n", h["actor"].as_str().unwrap_or(""), h["summary"].as_str().unwrap_or("")));
            }
            Ok((v, text))
        }
        "export" => {
            let bundle = store.export_bundle().map_err(|e| e.to_string())?;
            let body = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
            if let Some(path) = pos.first() {
                let tmp = format!("{path}.tmp");
                std::fs::write(&tmp, &body).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
                Ok((json!({"exported": path, "items": bundle.items.len()}), format!("exported {} items to {path}\n", bundle.items.len())))
            } else {
                Ok((serde_json::from_str(&body).unwrap_or(Value::Null), body + "\n"))
            }
        }
        "import" => {
            let path = pos.first().ok_or("usage: open-board import FILE [--replace]")?;
            let body = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            let bundle: WorkspaceBundle = serde_json::from_str(&body).map_err(|e| format!("{path} is not an OpenBoard export: {e}"))?;
            let replace = rest.iter().any(|a| a == "--replace");
            let mut store = store;
            store.import_bundle(&bundle, replace).map_err(|e| e.to_string())?;
            Ok((json!({"imported": bundle.items.len(), "replace": replace}), format!("imported {} items ({})\n", bundle.items.len(), if replace { "replace" } else { "merge" })))
        }
        "ai" => {
            let sub = pos.first().map(String::as_str).unwrap_or("standup");
            match sub {
                "plan" => {
                    let space = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let goal = flag(&rest, "--goal").unwrap_or_else(|| pos.iter().skip(1).cloned().collect::<Vec<_>>().join(" "));
                    if goal.trim().is_empty() {
                        return Err("usage: open-board ai plan --space WEB --goal \"Launch v1.0\"".into());
                    }
                    let (provider, planned) = open_board_core::plan_goal(&goal);
                    let mut created = Vec::new();
                    let mut ts = now();
                    for p in &planned {
                        ts += 1;
                        let it = store
                            .add_item(&space, &p.title, p.status, p.kind, p.priority, &p.module, &p.labels, &p.notes, "ai", ts)
                            .map_err(|e| e.to_string())?;
                        created.push(item_json(&it));
                    }
                    let txt = format!("AI Architect ({provider}) generated {} items in {space}\n", created.len());
                    Ok((json!({"provider": provider, "count": created.len(), "items": created}), txt))
                }
                "expand" => {
                    let key = pos.get(1).ok_or("usage: open-board ai expand KEY")?;
                    let mut it = store.find_by_key_or_id(key).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
                    let spec = open_board_core::expand_item(&it);
                    it.priority = spec.suggested_priority;
                    it.module = spec.suggested_module.clone();
                    it.labels = spec.suggested_labels.clone();
                    it.notes = spec.markdown_notes.clone();
                    let saved = store
                        .update_item(&it, "ai", "AI expanded spec, checklist & triage", now())
                        .map_err(|e| e.to_string())?;
                    Ok((json!({"provider": spec.provider, "item": item_json(&saved)}), format!("expanded {} via {}\n", saved.key, spec.provider)))
                }
                "standup" => {
                    let sp_arg = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let spaces = store.spaces().map_err(|e| e.to_string())?;
                    let sp = spaces
                        .into_iter()
                        .find(|s| s.id.eq_ignore_ascii_case(&sp_arg) || s.prefix.eq_ignore_ascii_case(&sp_arg))
                        .ok_or_else(|| format!("unknown space '{sp_arg}'"))?;
                    let active = store.items_for_space(&sp.id, false).map_err(|e| e.to_string())?;
                    let rep = open_board_core::standup_radar(&sp, &active);
                    let txt = format!("{}\nHealth: {}/100 · Next best: {}\n\n{}\n", rep.headline, rep.health_score, rep.next_best_reason, rep.markdown_brief);
                    Ok((serde_json::to_value(&rep).unwrap_or(Value::Null), txt))
                }
                other => Err(format!("unknown ai subcommand '{other}'. Use plan, expand, or standup")),
            }
        }
        "items" => {
            let sub = pos.first().map(String::as_str).unwrap_or("list");
            match sub {
                "list" => {
                    let v = op_list(&store, flag(&rest, "--space").as_deref(), flag(&rest, "--status").as_deref(), rest.iter().any(|a| a == "--archived"), limit)?;
                    let text: String = v["items"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|i| {
                            format!(
                                "{:<8} {:<5} {:<12} {:<7} {}\n",
                                i["key"].as_str().unwrap_or(""),
                                i["kind"].as_str().unwrap_or("").to_uppercase(),
                                i["status"].as_str().unwrap_or(""),
                                i["priority"].as_str().unwrap_or(""),
                                i["title"].as_str().unwrap_or("")
                            )
                        })
                        .collect();
                    Ok((v, text))
                }
                "add" => {
                    let space = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let title = flag(&rest, "--title").unwrap_or_default();
                    let v = op_add(
                        &store,
                        &space,
                        &title,
                        flag(&rest, "--status").as_deref(),
                        flag(&rest, "--kind").as_deref(),
                        flag(&rest, "--priority").as_deref(),
                        &flag(&rest, "--module").unwrap_or_default(),
                        &flag(&rest, "--labels").unwrap_or_default(),
                        &flag(&rest, "--notes").unwrap_or_default(),
                        "cli",
                    )?;
                    let text = format!("added {} {}\n", v["key"].as_str().unwrap_or(""), v["title"].as_str().unwrap_or(""));
                    Ok((v, text))
                }
                "move" => {
                    let key = pos.get(1).ok_or("usage: open-board items move KEY LANE")?;
                    let lane = pos.get(2).ok_or("usage: open-board items move KEY LANE")?;
                    let v = op_move(&store, key, lane, "cli")?;
                    let text = format!("moved {} to {}\n", v["key"].as_str().unwrap_or(""), v["status"].as_str().unwrap_or(""));
                    Ok((v, text))
                }
                "update" => {
                    let key = pos.get(1).ok_or("usage: open-board items update KEY --title ...")?;
                    let v = op_update(
                        &store,
                        key,
                        flag(&rest, "--title").as_deref(),
                        flag(&rest, "--kind").as_deref(),
                        flag(&rest, "--priority").as_deref(),
                        flag(&rest, "--module").as_deref(),
                        flag(&rest, "--labels").as_deref(),
                        flag(&rest, "--notes").as_deref(),
                        "cli",
                    )?;
                    let text = format!("updated {}\n", v["key"].as_str().unwrap_or(""));
                    Ok((v, text))
                }
                "archive" | "restore" => {
                    let key = pos.get(1).ok_or("usage: open-board items archive KEY")?;
                    let v = op_archive(&store, key, sub == "archive", "cli")?;
                    let text = format!("{}d {}\n", sub, v["key"].as_str().unwrap_or(""));
                    Ok((v, text))
                }
                other => Err(format!("unknown items command '{other}'. Use list, add, move, update, archive, or restore")),
            }
        }
        "docs" => {
            let sub = pos.first().map(String::as_str).unwrap_or("list");
            match sub {
                "list" => {
                    let sp_arg = flag(&rest, "--space");
                    let docs = match sp_arg {
                        Some(sp) => {
                            let spaces = store.spaces().map_err(|e| e.to_string())?;
                            let found = spaces
                                .into_iter()
                                .find(|s| s.id.eq_ignore_ascii_case(&sp) || s.prefix.eq_ignore_ascii_case(&sp))
                                .ok_or_else(|| format!("unknown space '{sp}'"))?;
                            store.docs_for_space(&found.id).map_err(|e| e.to_string())?
                        }
                        None => store.all_docs().map_err(|e| e.to_string())?,
                    };
                    let txt: String = docs
                        .iter()
                        .map(|d| format!("{} {:<26} [[{}]]  ({})\n", d.icon, d.title, d.slug, d.tags))
                        .collect();
                    Ok((serde_json::to_value(&docs).unwrap_or(Value::Null), txt))
                }
                "show" => {
                    let needle = pos.get(1).ok_or("usage: open-board docs show SLUG_OR_TITLE")?;
                    let doc = store.find_doc(needle).map_err(|e| e.to_string())?.ok_or_else(|| format!("no doc '{needle}'"))?;
                    let backlinks = store.backlinks_for_doc(&doc).map_err(|e| e.to_string())?;
                    let out = doc.outgoing_wikilinks();
                    let txt = format!(
                        "{} {} ([[{}]])\nWikiLinks: {:?}\nBacklinks: {}\n\n{}\n",
                        doc.icon, doc.title, doc.slug, out, backlinks.len(), doc.body
                    );
                    Ok((json!({"doc": doc, "outgoing_wikilinks": out, "backlinks": backlinks}), txt))
                }
                "add" => {
                    let space = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let title = flag(&rest, "--title").unwrap_or_default();
                    if title.trim().is_empty() {
                        return Err("usage: open-board docs add --title \"Architecture\" [--space WEB] [--ai-draft]".into());
                    }
                    let tags = flag(&rest, "--tags").unwrap_or_default();
                    let mut body = flag(&rest, "--body").unwrap_or_default();
                    if rest.iter().any(|a| a == "--ai-draft") || body.trim().is_empty() {
                        let spaces = store.spaces().map_err(|e| e.to_string())?;
                        if let Some(sp) = spaces.into_iter().find(|s| s.id.eq_ignore_ascii_case(&space) || s.prefix.eq_ignore_ascii_case(&space)) {
                            let active = store.items_for_space(&sp.id, false).unwrap_or_default();
                            let (_, drafted) = open_board_core::draft_doc(&sp, &title, &active);
                            body = drafted;
                        }
                    }
                    let doc = store.add_doc(&space, None, "📘", &title, &tags, &body, now()).map_err(|e| e.to_string())?;
                    let txt = format!("created doc {} [[{}]]\n", doc.title, doc.slug);
                    Ok((serde_json::to_value(&doc).unwrap_or(Value::Null), txt))
                }
                other => Err(format!("unknown docs command '{other}'. Use list, show, or add")),
            }
        }
        "mindmap" => {
            let sub = pos.first().map(String::as_str).unwrap_or("list");
            match sub {
                "list" => {
                    let sp = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let spaces = store.spaces().map_err(|e| e.to_string())?;
                    let found = spaces
                        .into_iter()
                        .find(|s| s.id.eq_ignore_ascii_case(&sp) || s.prefix.eq_ignore_ascii_case(&sp))
                        .ok_or_else(|| format!("unknown space '{sp}'"))?;
                    let nodes = store.mind_nodes_for_space(&found.id).map_err(|e| e.to_string())?;
                    let txt: String = nodes
                        .iter()
                        .map(|n| format!("{:<36} {} {:?}\n", n.id, n.label, n.linked_key))
                        .collect();
                    Ok((serde_json::to_value(&nodes).unwrap_or(Value::Null), txt))
                }
                "add" => {
                    let sp = flag(&rest, "--space").unwrap_or_else(|| "WEB".into());
                    let label = flag(&rest, "--label").unwrap_or_default();
                    if label.trim().is_empty() {
                        return Err("usage: open-board mindmap add --label \"Idea\" [--space WEB] [--parent ID]".into());
                    }
                    let node = store
                        .add_mind_node(&sp, flag(&rest, "--parent"), &label, "#3e63dd", None, now())
                        .map_err(|e| e.to_string())?;
                    let txt = format!("added mindmap node {} ({})\n", node.label, node.id);
                    Ok((serde_json::to_value(&node).unwrap_or(Value::Null), txt))
                }
                "branch" => {
                    let nid = pos.get(1).ok_or("usage: open-board mindmap branch NODE_ID")?;
                    let all = store.all_mind_nodes().map_err(|e| e.to_string())?;
                    let parent = all.into_iter().find(|n| n.id == *nid).ok_or_else(|| format!("no mindmap node '{nid}'"))?;
                    let (provider, branches) = open_board_core::branch_mindmap(&parent.label);
                    let mut created = Vec::new();
                    let mut ts = now();
                    for b in &branches {
                        ts += 1;
                        created.push(store.add_mind_node(&parent.space_id, Some(parent.id.clone()), b, "#12a594", None, ts).map_err(|e| e.to_string())?);
                    }
                    let txt = format!("AI branched {} child nodes via {provider}\n", created.len());
                    Ok((json!({"provider": provider, "nodes": created}), txt))
                }
                "promote" => {
                    let nid = pos.get(1).ok_or("usage: open-board mindmap promote NODE_ID")?;
                    let it = store.promote_mind_node_to_task(nid, "cli", now()).map_err(|e| e.to_string())?.ok_or_else(|| format!("no mindmap node '{nid}'"))?;
                    let txt = format!("promoted mindmap node -> {} ({})\n", it.key, it.title);
                    Ok((item_json(&it), txt))
                }
                other => Err(format!("unknown mindmap command '{other}'. Use list, add, branch, or promote")),
            }
        }
        other => Err(format!("unknown command '{other}'. Run `open-board --help`")),
    })();

    match result {
        Ok((v, text)) => {
            if json_out {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                print!("{text}");
            }
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

// ----- MCP (JSON-RPC 2.0 over stdio, newline delimited) -----

fn tool_defs() -> Value {
    let s = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    let str_ = json!({"type": "string"});
    json!([
        {"name": "list_spaces", "description": "List every Space (project) with its key prefix.", "inputSchema": s(json!({}), &[])},
        {"name": "board_status", "description": "Counts per Space and per lane.", "inputSchema": s(json!({}), &[])},
        {"name": "list_items", "description": "List work items. Filter by space prefix (WEB) and status (backlog, todo, in-progress, done).",
         "inputSchema": s(json!({"space": str_, "status": str_, "archived": {"type": "boolean"}, "limit": {"type": "integer"}}), &[])},
        {"name": "search_items", "description": "Out-of-order word search across all Spaces.", "inputSchema": s(json!({"query": str_}), &["query"])},
        {"name": "get_item", "description": "One work item by key (WEB-5) with its full History.", "inputSchema": s(json!({"key": str_}), &["key"])},
        {"name": "add_item", "description": "Create a work item. Returns its new key.",
         "inputSchema": s(json!({"space": str_, "title": str_, "status": str_, "kind": str_, "priority": str_, "module": str_, "labels": str_, "notes": str_}), &["space", "title"])},
        {"name": "move_item", "description": "Move a work item to another lane.", "inputSchema": s(json!({"key": str_, "status": str_}), &["key", "status"])},
        {"name": "update_item", "description": "Edit title, kind, priority, module, labels, or notes.",
         "inputSchema": s(json!({"key": str_, "title": str_, "kind": str_, "priority": str_, "module": str_, "labels": str_, "notes": str_}), &["key"])},
        {"name": "archive_item", "description": "Archive (never delete) a work item. History is kept; restore_item undoes it.", "inputSchema": s(json!({"key": str_}), &["key"])},
        {"name": "restore_item", "description": "Restore an archived work item.", "inputSchema": s(json!({"key": str_}), &["key"])},
        {"name": "ai_plan_goal", "description": "AI Architect: decompose a project goal into structured Kanban items in a Space.", "inputSchema": s(json!({"space": str_, "goal": str_}), &["space", "goal"])},
        {"name": "ai_expand_item", "description": "AI Subtask Expander: enrich a work item with a Markdown checklist, edge cases, and smart triage.", "inputSchema": s(json!({"key": str_}), &["key"])},
        {"name": "ai_standup_radar", "description": "AI Standup & Bottleneck Radar: health score, bottlenecks, next best action, and Markdown standup.", "inputSchema": s(json!({"space": str_}), &["space"])},
        {"name": "list_docs", "description": "List Notion/Obsidian Knowledgebase pages in a Space.", "inputSchema": s(json!({"space": str_}), &[])},
        {"name": "get_doc", "description": "Read a Knowledgebase page with outgoing [[WikiLinks]] and incoming Backlinks.", "inputSchema": s(json!({"slug_or_title": str_}), &["slug_or_title"])},
        {"name": "upsert_doc", "description": "Create or AI-draft a Knowledgebase page with [[WikiLinks]].", "inputSchema": s(json!({"space": str_, "title": str_, "tags": str_, "body": str_, "ai_draft": {"type": "boolean"}}), &["space", "title"])},
        {"name": "mindmap_branch", "description": "Create or AI-expand Mindmap brainstorm branches in a Space.", "inputSchema": s(json!({"space": str_, "topic": str_}), &["space", "topic"])}
    ])
}

fn call_tool(store: &BoardStore, name: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a.get(k).and_then(Value::as_str);
    let req = |k: &str| s(k).ok_or_else(|| format!("missing required argument '{k}'"));
    match name {
        "list_spaces" => op_spaces(store),
        "board_status" => op_status(store),
        "list_items" => op_list(
            store,
            s("space"),
            s("status"),
            a.get("archived").and_then(Value::as_bool).unwrap_or(false),
            a.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize,
        ),
        "search_items" => op_search(store, req("query")?, 50),
        "get_item" => op_show(store, req("key")?),
        "add_item" => op_add(
            store,
            req("space")?,
            req("title")?,
            s("status"),
            s("kind"),
            s("priority"),
            s("module").unwrap_or(""),
            s("labels").unwrap_or(""),
            s("notes").unwrap_or(""),
            "agent",
        ),
        "move_item" => op_move(store, req("key")?, req("status")?, "agent"),
        "update_item" => op_update(store, req("key")?, s("title"), s("kind"), s("priority"), s("module"), s("labels"), s("notes"), "agent"),
        "archive_item" => op_archive(store, req("key")?, true, "agent"),
        "restore_item" => op_archive(store, req("key")?, false, "agent"),
        "ai_plan_goal" => {
            let space = req("space")?;
            let goal = req("goal")?;
            let (provider, planned) = open_board_core::plan_goal(goal);
            let mut created = Vec::new();
            let mut ts = now();
            for p in &planned {
                ts += 1;
                let it = store
                    .add_item(space, &p.title, p.status, p.kind, p.priority, &p.module, &p.labels, &p.notes, "ai", ts)
                    .map_err(|e| e.to_string())?;
                created.push(item_json(&it));
            }
            Ok(json!({"provider": provider, "count": created.len(), "items": created}))
        }
        "ai_expand_item" => {
            let key = req("key")?;
            let mut it = store.find_by_key_or_id(key).map_err(|e| e.to_string())?.ok_or_else(|| not_found(key))?;
            let spec = open_board_core::expand_item(&it);
            it.priority = spec.suggested_priority;
            it.module = spec.suggested_module;
            it.labels = spec.suggested_labels;
            it.notes = spec.markdown_notes;
            let saved = store.update_item(&it, "ai", "AI expanded spec, checklist & triage", now()).map_err(|e| e.to_string())?;
            Ok(json!({"provider": spec.provider, "item": item_json(&saved)}))
        }
        "ai_standup_radar" => {
            let sp_arg = req("space")?;
            let spaces = store.spaces().map_err(|e| e.to_string())?;
            let sp = spaces
                .into_iter()
                .find(|s| s.id.eq_ignore_ascii_case(sp_arg) || s.prefix.eq_ignore_ascii_case(sp_arg))
                .ok_or_else(|| format!("unknown space '{sp_arg}'"))?;
            let active = store.items_for_space(&sp.id, false).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(open_board_core::standup_radar(&sp, &active)).unwrap_or(Value::Null))
        }
        "list_docs" => {
            let docs = match s("space") {
                Some(sp_arg) => {
                    let spaces = store.spaces().map_err(|e| e.to_string())?;
                    let sp = spaces
                        .into_iter()
                        .find(|x| x.id.eq_ignore_ascii_case(sp_arg) || x.prefix.eq_ignore_ascii_case(sp_arg))
                        .ok_or_else(|| format!("unknown space '{sp_arg}'"))?;
                    store.docs_for_space(&sp.id).map_err(|e| e.to_string())?
                }
                None => store.all_docs().map_err(|e| e.to_string())?,
            };
            Ok(serde_json::to_value(docs).unwrap_or(Value::Null))
        }
        "get_doc" => {
            let needle = req("slug_or_title")?;
            let doc = store.find_doc(needle).map_err(|e| e.to_string())?.ok_or_else(|| format!("no doc '{needle}'"))?;
            let backlinks = store.backlinks_for_doc(&doc).map_err(|e| e.to_string())?;
            Ok(json!({"doc": doc, "outgoing_wikilinks": doc.outgoing_wikilinks(), "backlinks": backlinks}))
        }
        "upsert_doc" => {
            let space = req("space")?;
            let title = req("title")?;
            let tags = s("tags").unwrap_or("wiki");
            let ai_flag = a.get("ai_draft").and_then(Value::as_bool).unwrap_or(false);
            let mut body = s("body").unwrap_or("").to_string();
            if ai_flag || body.trim().is_empty() {
                let spaces = store.spaces().map_err(|e| e.to_string())?;
                if let Some(sp) = spaces.into_iter().find(|x| x.id.eq_ignore_ascii_case(space) || x.prefix.eq_ignore_ascii_case(space)) {
                    let active = store.items_for_space(&sp.id, false).unwrap_or_default();
                    let (_, drafted) = open_board_core::draft_doc(&sp, title, &active);
                    body = drafted;
                }
            }
            let doc = store.add_doc(space, None, "📘", title, tags, &body, now()).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(doc).unwrap_or(Value::Null))
        }
        "mindmap_branch" => {
            let space = req("space")?;
            let topic = req("topic")?;
            let root = store.add_mind_node(space, None, topic, "#3e63dd", None, now()).map_err(|e| e.to_string())?;
            let (provider, branches) = open_board_core::branch_mindmap(topic);
            let mut children = Vec::new();
            let mut ts = now();
            for b in &branches {
                ts += 1;
                children.push(store.add_mind_node(space, Some(root.id.clone()), b, "#12a594", None, ts).map_err(|e| e.to_string())?);
            }
            Ok(json!({"provider": provider, "root": root, "children": children}))
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}

fn serve_mcp(store: BoardStore) -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(stdout, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}));
                let _ = stdout.flush();
                continue;
            }
        };
        let Some(id) = req.get("id").cloned() else {
            continue; // notifications need no reply
        };
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(json!({}));
        let response = match method {
            "initialize" => json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2024-11-05")),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "open-board", "version": env!("CARGO_PKG_VERSION")}
            }}),
            "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
            "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tool_defs()}}),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match call_tool(&store, name, &args) {
                    Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": {
                        "content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}],
                        "isError": false
                    }}),
                    Err(e) => json!({"jsonrpc": "2.0", "id": id, "result": {
                        "content": [{"type": "text", "text": e}],
                        "isError": true
                    }}),
                }
            }
            other => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("method not found: {other}")}}),
        };
        let _ = writeln!(stdout, "{response}");
        let _ = stdout.flush();
    }
    0
}
