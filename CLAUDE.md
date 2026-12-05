# OpenBoard

Native Linux desktop app built with Rust, GTK 4, Libadwaita, and SQLite (`BALA` stack).
`AGENTS.md` and `CLAUDE.md` are identical; keep them in sync.

## Commands

| Job | Command |
| --- | --- |
| Build and install to `~/.local/bin/open-board` + `.desktop` launcher entry | `./build.sh` (`--dev` debug, `--open` launch it) |
| Core unit tests (no GTK display needed) | `cargo test -p open-board-core` |
| In-app self-test on a seeded `/tmp` store | `./tools/selftest.sh` |
| Light & dark snapshots + layout probe JSONs | `./tools/snap.sh` (`--pages all,settings`, `--accent omarchy`, `--grid`) |
| 4 px grid lint & runtime layout check | `./tools/grid-lint.sh && ./tools/check-layout.sh` |
| Render `icon/AppIcon.svg` + review sheet | `./tools/make-icon.sh --review` |
| Portable release tarball + Arch/Omarchy PKGBUILD + Flatpak manifest | `./tools/publish.sh` |

## Agent & Test Rules

1. Never run snapshots or self-tests against the user's real data in `~/.local/share/open-board/`. Always set `APP_STORE=/tmp/...` (the scripts in `tools/` enforce this).
2. Every UI change must pass `./build.sh --dev`, `./tools/selftest.sh`, `./tools/snap.sh`, `./tools/grid-lint.sh`, and `./tools/check-layout.sh`, and you must inspect both light and dark PNGs before committing.
3. Spacing stays on the 4 px grid (`ui::space::Space`: `XS=4`, `SM=8`, `MD=12`, `LG=16`, `XL=24`, `XXL=36`, `SECTION=48`). Raw margins/paddings/spacings must be `0`, `1`, `2`, or multiples of `4`.
4. Never hard-code colors in views. Use Libadwaita semantic CSS variables (`@accent_bg_color`, `@accent_color`, `@card_bg_color`, `@window_bg_color`), fed by `ui::theme` (which supports system portals, live Omarchy `colors.toml` themes, and user-selected accents).
5. Every header button and menu action must have both a visible label/tooltip and a keyboard shortcut.
