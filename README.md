<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/board-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/board-light.png">
  <img alt="OpenBoard for Linux" src="docs/assets/board-light.png" width="900">
</picture>

# OpenBoard for Linux

**Local-first native Linux project manager** built end-to-end with [**BALA (Build Any Linux App)**](https://github.com/prasad8mhatre/bala) — Rust 2024, GTK 4, Libadwaita, SQLite WAL, live Omarchy theme sync, and a built-in CLI + stdio MCP server for coding agents.

Inspired by [OpenBoard](https://igorsyrbu.github.io/openboard/). Zero accounts. Zero cloud sync. Zero telemetry.

</div>

## Features

- **Spaces**: Independent local workspaces (`WEB` Personal Website, `READ` Reading List, `MOVE` Apartment Move) with sequential keys (`WEB-1`, `WEB-2`, ...) and `Ctrl+1..3` switching.
- **5 Views**: `Overview` (metrics & audit feed), 4-lane `Board` (`Backlog`, `To do`, `In progress`, `Done`), `List`, `Modules` (progress bars), and `Archive` (**archive-not-delete** with one-click restore).
- **Task Inspector (`Ctrl+O`)**: Collapsible `Details | History` drawer with inline Status, Type (`TASK`, `IDEA`, `BUG`), Priority bars, Module, Labels, Markdown Notes, and a chronological per-item audit trail.
- **Command Bar (`Ctrl+K`)**: Instant out-of-order multi-word search across every Space.
- **Agent CLI & MCP Server**: Headless `open-board` CLI (`status`, `spaces`, `items`, `show`, `search`, `export`, `import`) and `open-board mcp` (10 JSON-RPC 2.0 tools) that record `actor = "agent"` in item History.
- **Live Omarchy & Freedesktop Theme Sync**: Follows system light/dark or `~/.local/state/omarchy/current/theme/colors.toml` + Hyprland corner rounding live via GIO events (zero polling).

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open global Command Bar |
| `Ctrl+N` | Add work item |
| `Ctrl+O` | Toggle Task Inspector (`Details` / `History`) |
| `Ctrl+[` / `Ctrl+]` | Move selected item left / right Kanban lane |
| `Ctrl+Enter` | Mark selected item Done |
| `Ctrl+D` | Pin / unpin selected item |
| `Ctrl+Shift+A` | Archive or restore selected item |
| `Ctrl+1` / `2` / `3` | Switch Spaces |
| `Ctrl+,` | Open Settings |
| `F1` / `Ctrl+?` | Show shortcuts |
| `Ctrl+Q` | Quit |

## Build & Verify (BALA Pipeline)

```bash
cargo test -p open-board-core
./build.sh --open
./tools/selftest.sh
./tools/snap.sh --accent omarchy
./tools/grid-lint.sh && ./tools/check-layout.sh
./tools/publish.sh
```

## Agent CLI & MCP

```bash
open-board status --json
open-board items add --space WEB --title "Ship v0.2" --kind task --priority high --module Launch --json
open-board items move WEB-10 done --json
open-board show WEB-10

# Register as an MCP server (Claude Code / Codex / Antigravity)
claude mcp add open-board -- open-board mcp
```

## License

[MIT](LICENSE)
