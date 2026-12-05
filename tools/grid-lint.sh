#!/usr/bin/env bash
# Flags spacing numbers off the 4 px grid in Rust and UI/Blueprint files.
# Allowed raw spacing/size numbers: 0, 1, 2, and multiples of 4.
# Token files (space.rs, theme.rs, grid.rs, tokens.rs) are skipped.
# Silence a deliberate exception on the same line with: // grid: ok <reason>
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${1:-$HERE/crates}"

python3 - "$TARGET_DIR" "$HERE" <<'PY'
import os, re, sys

target_dir, root_dir = sys.argv[1], sys.argv[2]
skip_files = {"space.rs", "theme.rs", "grid.rs", "tokens.rs"}

rs_call = re.compile(
    r"\b(?:set_margin_(?:start|end|top|bottom)|set_spacing|set_row_spacing|set_column_spacing|"
    r"set_width_request|set_height_request|set_default_width|set_default_height|"
    r"margin_(?:start|end|top|bottom)|spacing|row_spacing|column_spacing|"
    r"width_request|height_request|default_width|default_height|"
    r"Box::new\([^,]+,)\s*\(?\s*(-?\d+(?:\.\d+)?)\s*\)?"
)
ui_prop = re.compile(
    r"\b(?:margin-(?:start|end|top|bottom)|spacing|row-spacing|column-spacing|"
    r"width-request|height-request)\s*[:=]\s*\"?(-?\d+(?:\.\d+)?)\"?"
)

def allowed(num_str: str) -> bool:
    val = float(num_str)
    if val in (0.0, 1.0, 2.0):
        return True
    return val == int(val) and int(val) % 4 == 0

bad_lines = 0
for dirpath, dirnames, filenames in os.walk(target_dir):
    dirnames[:] = [d for d in dirnames if d not in ("target", ".git")]
    for fname in sorted(filenames):
        if fname in skip_files:
            continue
        if not fname.endswith((".rs", ".blp", ".ui")):
            continue
        full = os.path.join(dirpath, fname)
        with open(full, "r", encoding="utf-8") as fh:
            for lineno, line in enumerate(fh, 1):
                if "grid: ok" in line:
                    continue
                pattern = rs_call if fname.endswith(".rs") else ui_prop
                off = [m.group(1) for m in pattern.finditer(line) if not allowed(m.group(1))]
                if off:
                    bad_lines += 1
                    rel = os.path.relpath(full, root_dir)
                    print(f"{rel}:{lineno}: off grid ({', '.join(off)}): {line.strip()}")

if bad_lines:
    print(f"FAIL grid-lint: {bad_lines} lines off the 4 px grid")
    sys.exit(1)
print("PASS grid-lint")
PY
