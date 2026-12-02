#!/usr/bin/env python3
"""Rig Packet 8: measure the rigged-sprite realization on a hardware GPU.

Run this on a machine with a hardware GPU, from the repository root:

    python3 scripts/measure/rig_packet8_gpu_bench.py

It builds `rigged_sprite_bench` (`crates/ambition_render/examples/`) with the
`profiling` profile and runs the matrix that the Packet 8 decision needs:

* the ECS mode, with 1, 10, 50 and 100 actors;
* direct parts and composed bodies with one view, two views, and a small
  target. The composed run uses the game's request for a body image.

Each render run waits for the GPU at the end of every frame, so the frame time
includes the GPU work, not only the CPU that submits it.

The output is a directory `target/rig_packet8/<host>_<UTC time>/` with the raw
log of each run, `report.json`, and `report.md`. The report includes page
readiness, source draws, finishing texels, and texture bytes by realization.

⛔ The script stops if the render adapter is a software rasterizer (llvmpipe,
lavapipe, SwiftShader, WARP), because that is the measurement this machine
already has. Use `--allow-software` only to test the script itself.

Only the Python standard library is used. Requirements: `cargo` on the PATH and
the published sprite assets in the checkout (run `scripts/regen/sprites.sh` if
the bench says a sheet or a flipbook is missing).
"""

from __future__ import annotations

import argparse
import datetime as _dt
import json
import os
import platform
import re
import shutil
import socket
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXAMPLE = "rigged_sprite_bench"
PACKAGE = "ambition_render"
PROFILE = "profiling"

#: The adapter names of software rasterizers. A run on one of them repeats the
#: measurement that Packet 8 already has.
SOFTWARE_ADAPTERS = re.compile(r"llvmpipe|lavapipe|softpipe|swiftshader|microsoft basic render|warp", re.I)

ROW = re.compile(
    r"\[rigged_sprite_bench\] actors=(?P<actors>\d+) path=(?P<path>baked|direct|composed) "
    r"entities=(?P<entities>\d+) visible_sprites=(?P<visible>\d+)"
    r"(?: extracted_sprites=(?P<extracted>\d+) sprite_batches=(?P<batches>\d+))?"
    r" update_us median=(?P<median>[\d.]+) p95=(?P<p95>[\d.]+)"
)
ADAPTER = re.compile(r"\[rigged_sprite_bench\] adapter name=(?P<name>.*?) backend=(?P<backend>\S+) device_type=(?P<device_type>\S+)")
PAGES = re.compile(
    r"\[rigged_sprite_bench\] actors=(\d+) path=(\w+) frames=(\d+) ready_ms=([\d.]+)"
    r" baked_bytes=(\d+) part_bytes=(\d+) PageWork \{ ([^}]*) \}"
)
GPU_SPAN = re.compile(r"\[rigged_sprite_bench\] actors=(\d+) path=(\w+) gpu_span=(\S+) ms=([\d.]+)")


def run(cmd: list[str], log: Path, env: dict[str, str]) -> str:
    """Run `cmd` in the repository; write its output to `log`; stop on failure."""
    print("$", " ".join(cmd), flush=True)
    proc = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, env=env)
    log.write_text(proc.stdout + "\n--- stderr ---\n" + proc.stderr)
    if proc.returncode != 0:
        tail = "\n".join((proc.stdout + proc.stderr).splitlines()[-30:])
        sys.exit(f"command failed ({proc.returncode}); the log is {log}\n{tail}")
    return proc.stdout


def parse(stdout: str) -> tuple[list[dict], dict | None]:
    pages = {}
    for actors, path, frames, ready, baked, parts, work in PAGES.findall(stdout):
        stats = {key: int(value) for key, value in re.findall(r"(\w+): (\d+)", work)}
        pages[int(actors), path] = dict(stats, frames=int(frames), ready_ms=float(ready),
                                        baked_bytes=int(baked), part_bytes=int(parts))
    gpu_spans: dict[tuple[int, str], dict[str, float]] = {}
    for actors, path, span, ms in GPU_SPAN.findall(stdout):
        gpu_spans.setdefault((int(actors), path), {})[span] = float(ms)
    rows = []
    for match in ROW.finditer(stdout):
        row = {key: match.group(key) for key in ("actors", "path", "entities", "visible", "extracted", "batches", "median", "p95")}
        for key in ("actors", "entities", "visible", "extracted", "batches"):
            row[key] = int(row[key]) if row[key] is not None else None
        for key in ("median", "p95"):
            row[key] = float(row[key])
        if info := pages.get((row["actors"], row["path"])):
            row["pages"] = info
            row["gpu_spans_ms"] = gpu_spans.get((row["actors"], row["path"]), {})
        rows.append(row)
    adapter = ADAPTER.search(stdout)
    return rows, (adapter.groupdict() if adapter else None)


def machine() -> dict:
    info = {
        "host": socket.gethostname(),
        "platform": platform.platform(),
        "python": platform.python_version(),
        "cpu": platform.processor() or platform.machine(),
    }
    try:
        info["git_rev"] = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=REPO, capture_output=True, text=True, check=True
        ).stdout.strip()
        info["git_dirty"] = bool(
            subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=REPO, capture_output=True, text=True).stdout.strip()
        )
    except (OSError, subprocess.CalledProcessError):
        info["git_rev"] = "unknown"
    if shutil.which("nvidia-smi"):
        smi = subprocess.run(["nvidia-smi", "--query-gpu=name,driver_version", "--format=csv,noheader"], capture_output=True, text=True)
        info["nvidia_smi"] = smi.stdout.strip()
    return info


def selected_generation(library: Path) -> str | None:
    store = json.loads(library.read_text()).get("publication")
    if store is None:
        return None
    selection = library.parent / store / "published.json"
    return json.loads(selection.read_text())["generation"] if selection.is_file() else None


def table(rows: list[dict], render: bool) -> list[str]:
    if render:
        lines = [
            "| Actors | Path | Frame median (ms) | p95 (ms) | Extracted sprites | Sprite batches |",
            "|---:|---|---:|---:|---:|---:|",
        ]
    else:
        lines = [
            "| Actors | Path | Update median (µs) | Entities | Visible sprites |",
            "|---:|---|---:|---:|---:|",
        ]
    for row in rows:
        prefix = f"| {row['actors']} | {row['path']}"
        if render:
            lines.append(f"{prefix} | {row['median'] / 1000:.2f} | {row['p95'] / 1000:.2f} "
                         f"| {row['extracted']} | {row['batches']} |")
        else:
            lines.append(f"{prefix} | {row['median']:.1f} | {row['entities']} | {row['visible']} |")
    if render:
        lines += [
            "",
            "| Actors | Path | Part and sheet readiness (ms) | Source draws/frame | Finish texels/frame | Part bytes | Baked bytes | Composed bytes |",
            "|---:|---|---:|---:|---:|---:|---:|---:|",
        ]
        for row in rows:
            p = row["pages"]
            lines.append(f"| {row['actors']} | {row['path']} | {p['ready_ms']:.1f} | {p['source_parts'] / p['frames']:.1f} "
                         f"| {p['finish_texels'] / p['frames']:.0f} | {p['part_bytes']} | {p['baked_bytes']} | {p['target_bytes']} |")
        timings = [(row, span, ms) for row in rows for span, ms in sorted(row["gpu_spans_ms"].items())]
        if timings:
            lines += ["", "| Actors | Path | GPU span | Mean (ms) |", "|---:|---|---|---:|"]
            for row, span, ms in timings:
                lines.append(f"| {row['actors']} | {row['path']} | `{span}` | {ms:.3f} |")
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--frames", type=int, default=600, help="measured frames per render run (default 600)")
    parser.add_argument("--ecs-frames", type=int, default=3000, help="measured frames per ECS run (default 3000)")
    parser.add_argument("--actors", default="1,10,50,100", help="actor counts (default 1,10,50,100)")
    parser.add_argument("--target", default="pirate_admiral", help="the character with a part flipbook")
    parser.add_argument("--baked", action="store_true", help="include a full baked sheet when the target publishes one")
    parser.add_argument("--out", type=Path, default=None, help="output directory")
    parser.add_argument("--library", type=Path, default=os.environ.get(
        "AMBITION_CONTENT_LIBRARY", "game/ambition_content_library/library.json"))
    parser.add_argument("--profile", default=PROFILE, help="Cargo profile (default profiling)")
    parser.add_argument("--warmup", type=int, help="override warmup frames")
    parser.add_argument("--allow-software", action="store_true", help="run on a software rasterizer (tests the script only)")
    args = parser.parse_args()

    if not shutil.which("cargo"):
        sys.exit("cargo is not on the PATH")
    stamp = _dt.datetime.now(_dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out = args.out or REPO / "target" / "rig_packet8" / f"{socket.gethostname()}_{stamp}"
    out.mkdir(parents=True, exist_ok=True)

    env = os.environ | {
        "AMBITION_CONTENT_LIBRARY": str(REPO / args.library),
        "AMBITION_PART_PRESENTATION": "direct",
    }
    library = Path(env["AMBITION_CONTENT_LIBRARY"])
    generation = selected_generation(library)
    base = ["cargo", "run", "--quiet", "-p", PACKAGE, "--example", EXAMPLE, "--profile", args.profile, "--"]
    common = ["--target", args.target, "--actors", args.actors]
    if args.baked:
        common.append("--baked")
    if args.warmup is not None:
        common += ["--warmup", str(args.warmup)]
    print("building the bench (the first build takes several minutes)...", flush=True)
    run(["cargo", "build", "-p", PACKAGE, "--example", EXAMPLE, "--profile", args.profile], out / "build.log", env)

    runs = [
        ("ecs", [*common, "--frames", str(args.ecs_frames)], False),
        ("render_1_view", [*common, "--frames", str(args.frames), "--render", "--views", "1"], True),
        ("render_2_views", [*common, "--frames", str(args.frames), "--render", "--views", "2"], True),
        ("render_1_view_tiny", [*common, "--frames", str(args.frames), "--render", "--views", "1", "--tiny"], True),
    ]
    results: dict[str, dict] = {}
    adapter = None
    for name, extra, render in runs:
        stdout = run([*base, *extra], out / f"{name}.log", env)
        rows, run_adapter = parse(stdout)
        if render:
            if run_adapter is None:
                sys.exit(f"{name}: the bench printed no adapter line; the log is {out / (name + '.log')}")
            adapter = adapter or run_adapter
            software = SOFTWARE_ADAPTERS.search(run_adapter["name"]) or run_adapter["device_type"] == "Cpu"
            if software and not args.allow_software:
                sys.exit(
                    f"the render adapter is a software rasterizer ({run_adapter['name']}); this run would repeat the "
                    "measurement Packet 8 already has. Run on a hardware GPU, or pass --allow-software to test the script."
                )
        if not rows:
            sys.exit(f"{name}: no result rows were parsed; the log is {out / (name + '.log')}")
        if render and any("pages" not in row for row in rows):
            sys.exit(f"{name}: missing page counters; the log is {out / (name + '.log')}")
        if render and not any(row["path"] == "composed" and row["pages"]["target_bytes"] for row in rows):
            sys.exit(f"{name}: the composed path retained no target; the log is {out / (name + '.log')}")
        results[name] = {"args": extra, "render": render, "rows": rows}

    if selected_generation(library) != generation:
        sys.exit("The selected publication changed during the benchmark. The raw logs are in " + str(out))
    report = {"machine": machine(), "adapter": adapter, "target": args.target,
              "profile": args.profile, "library": str(library), "generation": generation, "runs": results}
    (out / "report.json").write_text(json.dumps(report, indent=2))

    lines = [
        f"# Rig Packet 8 — {report['machine']['host']}",
        "",
        f"- Adapter: {adapter['name']} ({adapter['backend']}, {adapter['device_type']})" if adapter else "- Adapter: unknown",
        f"- Platform: {report['machine']['platform']}; CPU: {report['machine']['cpu']}",
        f"- Revision: {report['machine'].get('git_rev')}{' (dirty)' if report['machine'].get('git_dirty') else ''}",
        f"- Cargo profile: {args.profile}; publication: {generation or 'unrecorded'}",
        f"- Target: `{args.target}`; render frames: {args.frames}; ECS frames: {args.ecs_frames}",
        "- Frame times include the main update and the wait for GPU work.",
        "- GPU spans use adapter timestamp queries when available.",
        "- Texture bytes are image sizes. Device and driver allocations are outside this count.",
        "",
    ]
    titles = {
        "ecs": "ECS only (no renderer)",
        "render_1_view": "Renderer, 1 view, 1280 × 720",
        "render_2_views": "Renderer, 2 views",
        "render_1_view_tiny": "Renderer, 1 view, tiny target (almost no fill)",
    }
    for name, result in results.items():
        lines += [f"## {titles[name]}", "", *table(result["rows"], result["render"]), ""]
    (out / "report.md").write_text("\n".join(lines))
    print("\n".join(lines))
    print(f"\nwrote {out / 'report.md'} and {out / 'report.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
