#!/usr/bin/env bash
# Validates every *-layout.json written by snapshot mode against the 6 BALA 4 px grid rules:
#   1. Starts on a whole physical pixel
#   2. Starts a multiple of 4 px from its area's leading X edge
#   3. Stays inside its area's horizontal inset on both sides
#   4. Shares one leading X edge with other probes on the same (area, edge)
#   5. Sits a multiple of 4 px below the probe above it on the same (area, edge)
#   6. Never overlaps another probe in the same area
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHECKOUT="$(basename "$HERE")"
DEFAULT_DIR="${TMPDIR:-/tmp}/open-board-shots-${CHECKOUT}"

python3 - "$DEFAULT_DIR" "$@" <<'PY'
import glob, json, math, os, sys

default_dir = sys.argv[1]
args = sys.argv[2:]
if args:
    files = []
    for a in args:
        if os.path.isdir(a):
            files.extend(sorted(glob.glob(os.path.join(a, "*-layout.json"))))
        else:
            files.extend(sorted(glob.glob(a)) or [a])
else:
    files = sorted(glob.glob(os.path.join(default_dir, "*-layout.json")))

if not files:
    print(f"no layout files in {default_dir} (run ./tools/snap.sh first)")
    sys.exit(1)

def on_grid(val: float, tol: float) -> bool:
    rem = abs(val) % 4.0
    return rem < tol or (4.0 - rem) < tol

failed = 0
for path in files:
    with open(path, "r", encoding="utf-8") as fh:
        data = json.load(fh)
    scale = float(data.get("scale") or 1.0)
    tol = max(0.5, 1.0 / scale) + 0.02
    areas = {a["name"]: a for a in data.get("areas", [])}
    probes = data.get("probes", [])
    errors = []

    for p in probes:
        px, py = p["x"] * scale, p["y"] * scale
        if abs(px - round(px)) > 0.05 or abs(py - round(py)) > 0.05:
            errors.append(f"{p['name']} sits between physical pixels: x={p['x']:.2f}, y={p['y']:.2f} at scale {scale}")
        area = areas.get(p["area"])
        if not area:
            errors.append(f"{p['name']} references area '{p['area']}', which is not mapped")
            continue
        dx = p["x"] - area["x"]
        if not on_grid(dx, tol):
            errors.append(f"{p['name']} starts {dx:.2f} px into {area['name']} (not a multiple of 4)")
        inset = area["inset"]
        if p["x"] < area["x"] + inset - tol or (p["x"] + p["width"]) > (area["x"] + area["width"] - inset + tol):
            errors.append(f"{p['name']} exceeds the {inset:.0f} px inset of {area['name']}")

    by_edge = {}
    for p in probes:
        if p.get("edge"):
            by_edge.setdefault((p["area"], p["edge"]), []).append(p)

    for (area_name, edge_name), group in by_edge.items():
        xs = sorted({round(p["x"], 1) for p in group})
        if len(xs) > 1:
            detail = ", ".join(f"{p['name']} {p['x']:.1f}" for p in group)
            errors.append(f"edge {area_name}/{edge_name} has {len(xs)} leading edges: {detail}")
        ordered = sorted(group, key=lambda item: item["y"])
        for i in range(1, len(ordered)):
            prev, curr = ordered[i - 1], ordered[i]
            gap = curr["y"] - (prev["y"] + prev["height"])
            if not on_grid(gap, tol):
                errors.append(f"gap {gap:.2f} px between {prev['name']} and {curr['name']} (not a multiple of 4)")

    by_area = {}
    for p in probes:
        by_area.setdefault(p["area"], []).append(p)

    for area_name, group in by_area.items():
        for i in range(len(group)):
            for j in range(i + 1, len(group)):
                a, b = group[i], group[j]
                if (
                    a["x"] + tol < b["x"] + b["width"]
                    and b["x"] + tol < a["x"] + a["width"]
                    and a["y"] + tol < b["y"] + b["height"]
                    and b["y"] + tol < a["y"] + a["height"]
                ):
                    errors.append(f"{a['name']} overlaps {b['name']} in {area_name}")

    name = os.path.basename(path)
    if errors:
        failed += 1
        print(f"FAIL {name}")
        for err in errors:
            print(f"  - {err}")
    else:
        print(f"PASS {name}: {len(probes)} probes in {len(areas)} areas")

sys.exit(1 if failed else 0)
PY
