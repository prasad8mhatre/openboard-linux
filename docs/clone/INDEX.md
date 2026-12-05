# OpenBoard Screen Index (`clone`)

Reference target: https://igorsyrbu.github.io/openboard/ (`igorsyrbu/openboard`)

## Captured Surfaces & Functional Mapping

| ID | Reference Surface | Controls & Data Shown | Linux / Libadwaita + Omarchy Adaptation |
| --- | --- | --- | --- |
| `01-spaces-sidebar` | Left Space Sidebar | Space switcher (`Personal Website`, `Reading List`, `Apartment Move` via `Ctrl+1..3`), Search (`Ctrl+K`), Views (`Overview`, `Board`, `List`, `Modules`, `Archive`, `Settings`), Pinned items | `AdwNavigationSplitView` sidebar with Space switcher dropdown/pills, navigation rows, and `Ctrl+1..3` accelerators |
| `02-kanban-board` | 4-Lane Kanban Board | Columns `Backlog`, `To Do`, `In Progress`, `Done` with count pills; cards showing `WEB-5` key, Type (`Task`, `Idea`, `Bug`), Priority (`Low`..`Urgent`), Module (`Launch`, `Portfolio`, `Blog`), and Labels; `Ctrl+[` / `Ctrl+]` lane moves & `Ctrl+Return` Done | Horizontal 4-column `gtk4::Box` on the 4 px grid (`Space::MD` column spacing), `.bala-card` lane containers, clickable work-item cards, and `Add work item` CTA (`Ctrl+N`) |
| `03-task-panel` | Right Inspector Drawer (`Ctrl+O`) | `Details \| History` segmented switcher; editable Title, `Status`, `Type`, `Priority`, `Module`, `Labels`, `Pin`, `Archive` button, Markdown `Notes`, and chronological `History` audit feed | Collapsible right inspector card (`Ctrl+O`) with `Details` & `History` stack views |
| `04-overview-modules` | Overview & Modules Progress | Total items, active count, completion %, per-module (`Launch`, `Portfolio`, `Blog`) progress bars and counts | `Overview` & `Modules` pages using `gtk4::ProgressBar` and `.bala-card` metric tiles |
| `05-command-bar` | Global Command Bar (`Ctrl+K`) | Out-of-order multi-word search across all Spaces, keys (`WEB-5`), modules, and quick actions | `adw::Dialog` command palette (`Ctrl+K`) searching across all Spaces and switching straight to any work item |
| `06-archive-safety` | Archive (Not Delete) & JSON Portability | Archived items leave the board while retaining full edit history; one-click `Restore`; JSON export/import | `Archive` sidebar view with `Restore` button + `open-board export` / `import` |
| `07-agent-cli-mcp` | `openboard` CLI & MCP Server | Agents inspect and mutate items by key (`WEB-5`), logging actor `"agent"` in `History` | Built-in `open-board` CLI (`status`, `spaces`, `items`, `export`, `import`) + `open-board mcp` stdio JSON-RPC 2.0 server |
