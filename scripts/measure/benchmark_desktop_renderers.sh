#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--help" ]]; then
    printf 'Usage: %s [WIDTHxHEIGHT]\n' "$0"
    printf 'Build and time 2D and side-on 2.5D in the Hall of Characters and Math Town Street.\n'
    exit 0
fi

size="${1:-1280x720}"
if [[ $# -gt 1 || ! "$size" =~ ^[1-9][0-9]*x[1-9][0-9]*$ ]]; then
    printf 'Usage: %s [WIDTHxHEIGHT]\n' "$0" >&2
    exit 2
fi

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
scripts/setup/target_bindmount.sh --status

profiles="$PWD/dev/ambition_dev_measurements/profiles"
mkdir -p "$profiles"
out=$(mktemp -d "$profiles/desktop-renderers-$(date -u +%Y%m%dT%H%M%SZ).XXXXXX")
printf 'Benchmark output in %s\n' "$out"
revision=$(git rev-parse HEAD)
git status --short --untracked-files=no > "$out/worktree.txt"

capture_bin="$PWD/target/profiling/capture_scene"
CARGO_INCREMENTAL=0 cargo build --profile profiling -p ambition_app_tools --features game --bin capture_scene
export AMBITION_QUALITY_PROFILE=medium
unset AMBITION_PROFILE_CENSUS AMBITION_CARD_VIEW

start_tick=600
end_tick=1200
for room in hall_of_characters math_town_street; do
    for renderer in plane side-on; do
        stem="$out/$room-$renderer"
        printf 'Capturing %s in %s at %s\n' "$room" "$renderer" "$size"
        if ! "$capture_bin" "$room" player "$stem.png" "$size" \
            --renderer "$renderer" --measure-from "$start_tick" --at-tick "$end_tick" \
            --art-snapshot > "$stem.log" 2>&1; then
            tail -n 25 "$stem.log" >&2
            printf 'Capture failed. Read %s\n' "$stem.log" >&2
            exit 1
        fi
    done
done

python3 - "$out" "$size" "$start_tick" "$end_tick" "$revision" <<'PY' | tee "$out/summary.md"
import json
import math
import statistics
import sys
from pathlib import Path

output, size, start_tick, end_tick, commit = sys.argv[1:]
output = Path(output)
start_tick, end_tick = int(start_tick), int(end_tick)


def read_timing(room, renderer):
    stem = f"{room}-{renderer}"
    snapshot = json.loads((output / f"{stem}.0000.art.json").read_text())
    active = [view for view in snapshot["gameplay_outputs"] if view["active"]]
    expected = "plane" if renderer == "plane" else "card"
    if [view["renderer"] for view in active] != [expected] or snapshot["tick"] != end_tick:
        raise SystemExit(f"Unexpected gameplay output or tick in {stem}")
    path = output / f"{stem}.frame-ms.json"
    run = json.loads(path.read_text())
    times = sorted(run["samples_ms"])
    if (
        (run["start_tick"], run["end_tick"]) != (start_tick, end_tick)
        or len(times) != end_tick - start_tick
        or any(not math.isfinite(sample) or sample <= 0 for sample in times)
    ):
        raise SystemExit(f"Invalid frame timing in {path}")
    return (
        1000 / statistics.mean(times),
        statistics.median(times),
        times[math.ceil(0.95 * len(times)) - 1],
    )


print("# Desktop renderer comparison\n")
print(f"Medium, {size}, offscreen GPU, profiling build without Tracy, commit `{commit}`.")
print(f"Timing covers simulation ticks {start_tick} through {end_tick}.\n")
print("| Room | 2D FPS | Side-on 2.5D FPS | FPS change | 2D p50 / p95 (ms) | Side-on p50 / p95 (ms) |")
print("| --- | ---: | ---: | ---: | ---: | ---: |")
for room, label in (("hall_of_characters", "Hall of Characters"), ("math_town_street", "Math Town Street")):
    plane_fps, plane_p50, plane_p95 = read_timing(room, "plane")
    card_fps, card_p50, card_p95 = read_timing(room, "side-on")
    change = 100 * (card_fps / plane_fps - 1)
    print(
        f"| {label} | {plane_fps:.1f} | {card_fps:.1f} | {change:+.1f}% | "
        f"{plane_p50:.1f} / {plane_p95:.1f} | {card_p50:.1f} / {card_p95:.1f} |"
    )

print("\n## GPU adapters\n")
for log in sorted(output.glob("*.log")):
    for line in log.read_text(errors="replace").splitlines():
        if "AdapterInfo" in line:
            adapter = line.split("AdapterInfo", 1)[1].strip()
            break
        if " adapter (" in line and "visual quality seeded" in line:
            adapter = line.split(" for a ", 1)[1].split(";", 1)[0]
            break
    else:
        adapter = "See capture log"
    print(f"- {log.stem}: {adapter}")
PY

printf '\nResults in %s/summary.md\n' "$out"
