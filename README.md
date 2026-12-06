<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/board-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/board-light.png">
  <img alt="OpenBoard for Linux" src="docs/assets/board-light.png" width="900">
</picture>

# OpenBoard for Linux

**Local-first, AI-supercharged native Linux workspace** replacing **Linear/OpenBoard** (Kanban), **Notion** (nested Wiki & callout blocks), and **Obsidian** (`[[WikiLinks]]`, Backlinks & Knowledge Graph / Mindmap) in one **3.3 MB** Rust + GTK 4 + Libadwaita app. Built end-to-end with [**BALA (Build Any Linux App)**](https://github.com/prasad8mhatre/bala).

Inspired by [OpenBoard](https://igorsyrbu.github.io/openboard/). Zero accounts. Zero cloud telemetry.

</div>

## ✨ Local-First AI Copilot

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/copilot-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/copilot-light.png">
  <img alt="OpenBoard AI Copilot" src="docs/assets/copilot-light.png" width="900">
</picture>
</div>

Auto-detects local **Ollama** (`127.0.0.1:11434`) and **LM Studio** (`127.0.0.1:1234/v1`) models when running, and includes a zero-latency **Built-in Offline AI Engine** so every AI feature works 100% offline with zero setup:

1. **✨ AI Architect (`Ctrl+Shift+G`)**: Type any project goal (*"Move into a 2BHK apartment in 3 weeks"*, *"Ship v1.0 Rust CLI & docs"*) and generate structured Kanban items with `TASK`/`IDEA`/`BUG` types, priorities, modules, labels, and Markdown checklists (`actor = "ai"` in History).
2. **✨ AI Subtask & Spec Expander (`Ctrl+Shift+E`)**: One click inside the Task Inspector expands any card into an actionable Markdown execution checklist + edge cases and auto-triages Priority, Module, and Labels.
3. **✨ AI Standup & Bottleneck Radar (`AI Copilot` view)**: Computes a live **Space Health Score (`0–100`)**, flags Urgent/WIP bottlenecks, highlights the **#1 Next Best Action** with one-click focus, and generates a copy-ready Markdown daily standup brief.
4. **✨ AI Wiki Writer (`Ctrl+Shift+D`) & AI Mindmap Brancher (`Ctrl+Shift+B`)**: Draft structured Notion/Obsidian pages linked to your Space's active tasks, or expand any Mindmap node into 4 brainstorm sub-branches in one click.

## 📚 Knowledgebase & 🧠 Mindmap (Replacing Notion + Obsidian)

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/knowledge-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/knowledge-light.png">
  <img alt="OpenBoard Knowledgebase" src="docs/assets/knowledge-light.png" width="900">
</picture>
<br><br>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/mindmap-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/mindmap-light.png">
  <img alt="OpenBoard Mindmap & Knowledge Graph" src="docs/assets/mindmap-light.png" width="900">
</picture>
</div>

- **Notion-Style Knowledgebase**: Nested sub-pages (`+ Page`, `+ Sub`), quick-insert block bar (`+Note`, `+H2`, `+Task`, `+Link`), and live `Split | Read | Edit` modes rendering Callout cards (`> [!NOTE]` / `> [!WARNING]`), headings, checklists, and code blocks.
- **Obsidian Bidirectional `[[WikiLinks]]` & Backlinks**: Link Wiki pages to each other (`[[Site Architecture]]`) **or directly to Kanban tasks (`[[WEB-4]]`)** — clicking a link jumps straight to that page or opens the task in the Inspector, and every page automatically lists incoming Backlinks from both Docs and Tasks!
- **Interactive Cairo Mindmap & Knowledge Graph**: Toggle between **Knowledge Graph** (Space -> Modules + Wiki -> WorkItems + Docs with dashed purple `[[WikiLink]]` cross-arcs) and **Brainstorm Mindmap** (`+ Node`, `✨ AI` branch expansion, drag-to-pan, zoom, and **1-click `→ Task` promotion** onto the Kanban Board!).

## Fluid Tiling-WM Responsiveness (Hyprland / Sway / GNOME)

- **`AdwBreakpoint` (`<= 780sp`)**: Automatically collapses the Space sidebar into a drawer and surfaces a header toggle button (`F9`).
- **`AdwOverlaySplitView` (`<= 1140sp`)**: Turns the right-hand Task Inspector into a slide-over drawer so narrow half-screen and quarter-screen tiles never clip controls.
- **`GtkFlowBox` metrics & scrollable Kanban**: Adapts seamlessly from `360 px` narrow splits up to ultrawide monitors.

## Core Features

- **Spaces**: Independent workspaces (`WEB` Personal Website, `READ` Reading List, `MOVE` Apartment Move) with sequential keys (`WEB-1`, `WEB-2`, ...) and `Ctrl+1..3` switching.
- **8 Views**: `Overview`, 4-lane `Board` (`Backlog`, `To do`, `In progress`, `Done`), `List`, `Knowledgebase` (Notion + Obsidian Wiki), `Mindmap` (Graph + Brainstorm canvas), `Modules`, `AI Copilot`, and `Archive` (**archive-not-delete** with one-click restore).
- **Task Inspector (`Ctrl+O`)**: `Details | History` tabs with per-item chronological audit history (`user`, `cli`, `agent`, `ai`).
- **Command Bar (`Ctrl+K`)**: Instant out-of-order multi-word search across every Space's Tasks **and** Knowledgebase Docs.
- **17-Tool Agent CLI & MCP Server**: `open-board status|spaces|items|docs|mindmap|ai|export|import` and `open-board mcp`.

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Shift+G` | ✨ AI Architect (goal-to-board generator) |
| `Ctrl+Shift+E` | ✨ AI Subtask & Spec Expander |
| `Ctrl+Shift+D` | ✨ AI Draft Notion/Obsidian Knowledgebase page |
| `Ctrl+Shift+B` | ✨ AI Brainstorm 4 Mindmap sub-branches |
| `Ctrl+K` | Global Command Bar (Tasks + Knowledgebase Docs) |
| `Ctrl+N` | Add work item |
| `Ctrl+O` | Toggle Task Inspector (`Details` / `History`) |
| `F9` | Toggle Space sidebar drawer |
| `Ctrl+[` / `Ctrl+]` | Move selected item left / right Kanban lane |
| `Ctrl+Enter` | Mark selected item Done |
| `Ctrl+D` | Pin / unpin selected item |
| `Ctrl+Shift+A` | Archive or restore selected item |
| `Ctrl+1` / `2` / `3` | Switch Spaces |
| `Ctrl+,` | Open Settings |
| `F1` / `Ctrl+?` | Show shortcuts |
| `Ctrl+Q` | Quit |

## Agent CLI & MCP

```bash
open-board status --json
open-board docs list --space WEB --json
open-board docs show site-architecture --space WEB --json
open-board mindmap list --space WEB --json
open-board ai plan --space MOVE --goal "Move into 2BHK apartment in 3 weeks" --json
open-board ai expand MOVE-12 --json
open-board ai standup --space WEB

# Register as an MCP server (17 tools across Kanban, Knowledgebase, Mindmap & AI)
claude mcp add open-board -- open-board mcp
```

## License

[MIT](LICENSE)
