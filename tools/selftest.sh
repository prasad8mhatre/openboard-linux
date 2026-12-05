#!/usr/bin/env bash
# Runs the in-app --selftest on a fresh seeded /tmp SQLite store.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
CHECKOUT="$(basename "$REPO_DIR")"
# shellcheck source=common.sh
source "$SCRIPT_DIR/common.sh"

STORE="${TMPDIR:-/tmp}/${APP_SLUG}-selftest-${CHECKOUT}.db"
remove_store "$STORE"

export APP_STORE="$STORE"
export APP_SEED="1"

code=0
invoke_app --selftest || code=$?
remove_store "$STORE"
exit "$code"
