#!/usr/bin/env bash
# Captures light and dark PNG snapshots + layout probe JSONs for every page on a fresh seeded /tmp store.
# Usage: ./tools/snap.sh [--pages all,settings] [--accent omarchy|green|teal] [--grid] [--live]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
CHECKOUT="$(basename "$REPO_DIR")"
# shellcheck source=common.sh
source "$SCRIPT_DIR/common.sh"

PAGES=""
ACCENT=""
GRID=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --pages|-p) PAGES="$2"; shift 2 ;;
    --accent|-a) ACCENT="$2"; shift 2 ;;
    --grid|-g) GRID=1; shift ;;
    --live) export APP_LIVE_DISPLAY=1; shift ;;
    *) echo "Unknown argument: $1" >&2; exit 1 ;;
  esac
done

STORE="${TMPDIR:-/tmp}/${APP_SLUG}-test-${CHECKOUT}.db"
SHOTS="${TMPDIR:-/tmp}/${APP_SLUG}-shots-${CHECKOUT}"

remove_store "$STORE"
rm -rf "$SHOTS"

export APP_STORE="$STORE"
export APP_SEED="1"
export APP_SNAPSHOT="$SHOTS"
[[ -n "$PAGES" ]] && export APP_SNAPSHOT_PAGES="$PAGES"
[[ -n "$ACCENT" ]] && export APP_ACCENT="$ACCENT"
[[ "$GRID" -eq 1 ]] && export APP_GRID="1"

code=0
invoke_app || code=$?
remove_store "$STORE"
exit "$code"
