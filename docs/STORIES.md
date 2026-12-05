## M1 Core Workspace, Kanban Board & Audit History

### S-001 Spaces, sequential keys (WEB-1), Kanban statuses, and History store
As the user, creating or updating work items assigns sequential Space keys (`WEB-1`), tracks `Status`, `Kind`, `Priority`, `Module`, and `Labels`, and records an immutable `HistoryEvent`.
Acceptance:
- [unit] `BoardStore` creates Spaces, generates monotonic `WEB-1`, `WEB-2` keys, logs `HistoryEvent` rows on create/move/edit/archive/restore, and supports out-of-order multi-word global search.
- [unit] JSON export and import round-trip Spaces, WorkItems, and History cleanly.
Status: todo

### S-002 Kanban Board, Overview, List, Modules, Archive, and Task Inspector UI
As the user, I can switch Spaces (`Ctrl+1..3`), view `Overview`, 4-lane `Board`, `List`, `Modules`, and `Archive`, move items across lanes (`Ctrl+[` / `Ctrl+]` / `Ctrl+Return`), inspect `Details | History` (`Ctrl+O`), and search globally (`Ctrl+K`).
Acceptance:
- [self] Switching Spaces, adding an item, advancing lanes (`Backlog -> To Do -> In Progress -> Done`), archiving, restoring from `Archive`, and toggling `History` all pass in `--selftest`, and every action button carries a label/tooltip and shortcut.
- [snap] `overview`, `board`, `list`, `modules`, `archive`, and `settings` render cleanly in `light`, `dark`, and `--accent omarchy` and pass `grid-lint.sh` and `check-layout.sh`.
Status: todo

## M2 Agent CLI, MCP Server & Release Distribution

### S-003 Built-in CLI and stdio MCP server with actor="agent" audit trail
As a developer or AI agent, I can run `open-board status --json`, `open-board items list/add/move/archive`, and `open-board mcp` to read and mutate projects with every agent change logged in `History`.
Acceptance:
- [unit] Agent mutations record `actor = "agent"` in `item_history`.
- [self] `open-board mcp` answers `initialize`, `tools/list`, and `tools/call` (`list_spaces`, `list_items`, `add_item`, `move_item`, `archive_item`, `search_items`) over stdio JSON-RPC 2.0.
Status: todo
