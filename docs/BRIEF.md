# OpenBoard

A fast, local-first single-person project manager for Linux with Spaces, a 4-lane Kanban board, Markdown notes, per-item audit history, and a built-in CLI + MCP server for coding agents.

## Replaces
Heavy cloud trackers (Jira, Linear, Notion, Trello) when managing personal projects offline with zero accounts and zero telemetry.

## Main jobs
1. Organize work into independent **Spaces** (`Personal Website` `WEB`, `Reading List` `READ`, `Apartment Move` `MOVE`) with sequential keys (`WEB-1`, `WEB-2`).
2. Move work items (`Task`, `Idea`, `Bug`) across **Kanban** (`Backlog`, `To Do`, `In Progress`, `Done`) or **List** views, grouped into **Modules** (`Launch`, `Portfolio`, `Blog`) with priorities, labels, and Markdown notes.
3. Inspect full chronological **History** per item, **archive** instead of deleting (with one-click restore), jump anywhere with the **Command Bar** (`Ctrl+K`), and let agents drive the board via `open-board` CLI and `open-board mcp`.

## Data
- `Space` (`id`, `prefix`, `name`, `accent`, `next_seq`) in SQLite (`open-board-core`).
- `WorkItem` (`id`, `space_id`, `key`, `title`, `status`, `kind`, `priority`, `module`, `labels`, `notes`, `is_pinned`, `is_archived`, `created_at`, `updated_at`) in SQLite WAL mode.
- `HistoryEvent` (`id`, `item_id`, `actor`, `summary`, `created_at`) in SQLite.
- Portable JSON workspace snapshot for export/import.

## Shape
`AdwApplicationWindow` with Space-aware left sidebar, multi-view center workspace (`Overview`, `Board`, `List`, `Modules`, `Archive`, `Settings`), collapsible right Task Inspector (`Details | History`), `Ctrl+K` Command Bar dialog, and built-in CLI + stdio MCP server.

## System hooks
Local SQLite (`~/.local/share/open-board/open-board.db`), XDG FileChooser portal for JSON export/import, live Omarchy `colors.toml` theme + Hyprland corner rounding sync, stdio MCP server.

## Look
Crisp native Libadwaita + live Omarchy palette, Space accent badges, signal-priority pills, monospace item keys (`WEB-5`) and Markdown code notes, strict 4 px layout grid.

## Not in version one
- Multi-user cloud accounts or WebSocket sync
- Paid tiers or telemetry
