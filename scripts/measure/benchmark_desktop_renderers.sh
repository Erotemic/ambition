#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'Usage: %s [WIDTHxHEIGHT] [START_TICK:END_TICK]\n' "$0"
    printf 'Time 2D, orthographic, and perspective in the same scenes.\n'
    printf 'Set AMBITION_CAPTURE_SCENE to use an existing capture executable.\n'
}

if [[ "${1:-}" == "--help" ]]; then
    usage
    exit 0
fi

size="${1:-1280x720}"
ticks="${2:-600:1200}"
if [[ $# -gt 2 || ! "$size" =~ ^[1-9][0-9]*x[1-9][0-9]*$ || ! "$ticks" =~ ^[1-9][0-9]*:[1-9][0-9]*$ ]]; then
    usage >&2
    exit 2
fi
start_tick=${ticks%:*}
end_tick=${ticks#*:}
if (( start_tick >= end_tick )); then
    usage >&2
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

if [[ -n "${AMBITION_CAPTURE_SCENE:-}" ]]; then
    capture_bin=$(realpath -- "$AMBITION_CAPTURE_SCENE")
    build_label="prebuilt executable"
else
    capture_bin="$PWD/target/profiling/capture_scene"
    CARGO_INCREMENTAL=0 cargo build --profile profiling -p ambition_app_tools --features game --bin capture_scene
    build_label="profiling build without Tracy"
fi
export AMBITION_QUALITY_PROFILE=medium
unset AMBITION_CARD_VIEW

for room in hall_of_characters math_town_street portal_scale_lab math_fractal_woods; do
    focus=player
    scene_options=()
    case "$room" in
        portal_scale_lab)
            focus=255,418
            scene_options=(--camera-zoom duel --player-at 220,486@22)
            ;;
        math_fractal_woods)
            scene_options=(--camera-zoom duel --split 1150,560@22)
            ;;
    esac
    for renderer in plane orthographic perspective; do
        stem="$out/$room-$renderer"
        printf 'Capturing %s in %s at %s\n' "$room" "$renderer" "$size"
        if ! "$capture_bin" "$room" "$focus" "$stem.png" "$size" "${scene_options[@]}" \
            --renderer "$renderer" --measure-from "$start_tick" --at-tick "$end_tick" \
            --art-snapshot > "$stem.log" 2>&1; then
            tail -n 25 "$stem.log" >&2
            printf 'Capture failed. Read %s\n' "$stem.log" >&2
            exit 1
        fi
    done
done

python3 - "$out" "$size" "$start_tick" "$end_tick" "$revision" "$build_label" "${AMBITION_PROFILE_CENSUS:-unset}" <<'PY' | tee "$out/summary.md"
import json
import math
import statistics
import sys
from pathlib import Path

output, size, start_tick, end_tick, commit, build, census = sys.argv[1:]
output = Path(output)
start_tick, end_tick = int(start_tick), int(end_tick)


def read_timing(room, renderer):
    stem = f"{room}-{renderer}"
    snapshot = json.loads((output / f"{stem}.0000.art.json").read_text())
    active = [view for view in snapshot["gameplay_outputs"] if view["active"]]
    renderer_kind = "plane" if renderer == "plane" else "card"
    projection = "perspective" if renderer == "perspective" else "orthographic"
    expected_count = 2 if room == "math_fractal_woods" else 1
    if (
        [(view["renderer"], view["projection"]["kind"]) for view in active]
        != [(renderer_kind, projection)] * expected_count
        or snapshot["visual_quality"] != "medium"
        or snapshot["tick"] != end_tick
    ):
        raise SystemExit(f"Unexpected gameplay output, quality, or tick in {stem}")
    if room == "portal_scale_lab":
        portals = [
            view for view in snapshot["portal_outputs"]
            if view["active"] and view["renderer"] == renderer_kind
        ]
        if len(portals) != 1:
            raise SystemExit(f"Expected one active portal output in {stem}")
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
        (snapshot["views"], sorted(view["viewport_size"] for view in active)),
        1000 / statistics.mean(times),
        statistics.median(times),
        times[math.ceil(0.95 * len(times)) - 1],
    )


print("# Desktop renderer comparison\n")
print(f"Medium, {size}, offscreen rendering, {build}, source checkout `{commit}`.")
print(f"AMBITION_PROFILE_CENSUS is {census}.")
print(f"Timing covers simulation ticks {start_tick} through {end_tick}.\n")
print("| Scene | Renderer | FPS | p50 (ms) | p95 (ms) |")
print("| --- | --- | ---: | ---: | ---: |")
for room, label in (
    ("hall_of_characters", "Hall of Characters"),
    ("math_town_street", "Math Town Street"),
    ("portal_scale_lab", "Portal Scale Lab"),
    ("math_fractal_woods", "Fractal Woods, two views"),
):
    expected_framing = None
    for renderer in ("plane", "orthographic", "perspective"):
        framing, fps, median, p95 = read_timing(room, renderer)
        if expected_framing is None:
            expected_framing = framing
        elif framing != expected_framing:
            raise SystemExit(f"Gameplay framing differs from the 2D run in {room}-{renderer}")
        print(f"| {label} | {renderer} | {fps:.1f} | {median:.1f} | {p95:.1f} |")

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
