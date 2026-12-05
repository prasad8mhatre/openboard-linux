#!/usr/bin/env bash
# Shared runner for BALA verification tools: runs the installed app offscreen via
# gtk4-broadwayd by default (no focus stealing, works headless in CI/SSH), enforces
# a hard timeout so agents never hang, and prints APP_LOG.

APP_NAME="OpenBoard"
APP_SLUG="open-board"
APP_EXE="${APP_EXE:-$HOME/.local/bin/$APP_SLUG}"

remove_store() {
  local db="$1"
  rm -f "$db" "${db}-wal" "${db}-shm" "${db}.settings.json"
}

invoke_app() {
  local timeout_sec="${APP_TIMEOUT_SEC:-90}"
  if [[ ! -x "$APP_EXE" ]]; then
    echo "not installed: $APP_EXE (run ./build.sh first)" >&2
    return 1
  fi

  local log_file="${TMPDIR:-/tmp}/${APP_SLUG}-run-$$.log"
  rm -f "$log_file"

  local broadway_pid=""
  local run_env=("APP_LOG=$log_file" "NO_AT_BRIDGE=1")

  # Use the live Wayland/X11 display when available so GSK renders real GPU/Cairo frames;
  # fall back to an ephemeral gtk4-broadwayd server in headless SSH / CI environments.
  if [[ -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ]] && command -v gtk4-broadwayd >/dev/null 2>&1; then
    local disp=$(( ($$ % 400) + 50 ))
    local port=$(( 19000 + disp ))
    gtk4-broadwayd --address=127.0.0.1 --port="$port" ":${disp}" >/dev/null 2>&1 &
    broadway_pid=$!
    sleep 0.15
    run_env+=("GDK_BACKEND=broadway" "BROADWAY_DISPLAY=:${disp}" "GSK_RENDERER=cairo")
  fi

  local code=0
  env "${run_env[@]}" timeout "${timeout_sec}s" "$APP_EXE" "$@" >/dev/null 2>&1 || code=$?

  if [[ -n "$broadway_pid" ]]; then
    kill "$broadway_pid" >/dev/null 2>&1 || true
    wait "$broadway_pid" 2>/dev/null || true
  fi

  if [[ -f "$log_file" ]]; then
    cat "$log_file"
    rm -f "$log_file"
  fi

  if [[ "$code" -eq 124 ]]; then
    echo "TIMEOUT after ${timeout_sec}s"
    return 1
  fi
  if [[ "$code" -ne 0 && "$code" -ne 1 ]]; then
    echo "CRASH exit code $code"
  fi
  return "$code"
}
