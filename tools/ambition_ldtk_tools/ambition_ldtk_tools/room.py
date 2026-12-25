#!/usr/bin/env python3
"""Room-level inspection, rendering, and debug bundling helpers.

This module is a thin CLI adapter. Inspection, rendering, and bundle writing
live under ``ambition_ldtk_tools.room_support``.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

# Rooms are read through the one room model (cards included, cached).
from ambition_ldtk_tools.room_model import project as load_project
from ambition_ldtk_tools.room_support.bundle import write_bundle
from ambition_ldtk_tools.room_support.inspect import DEFAULT_LDTK, REPO_ROOT, format_summary_text, room_summary
from ambition_ldtk_tools.room_support.relationships import (
    file_link,
    format_report_text,
    relationship_report,
    write_report,
)
from ambition_ldtk_tools.room_support.render import render_room_png, render_room_svg


def _world(args: argparse.Namespace) -> Path:
    from ambition_ldtk_tools.ldtk.locate import resolve_ldtk

    if args.ldtk is None and not getattr(args, "level", None):
        return DEFAULT_LDTK
    args.ldtk = resolve_ldtk(args.ldtk, args.level)
    return args.ldtk


def _cmd_describe(args: argparse.Namespace) -> int:
    from ambition_ldtk_tools.generated_record import describe_owner, owner

    project = load_project(_world(args))
    summary = room_summary(project, args.level)
    status, generator = owner(args.ldtk, args.level)
    summary["owner"] = {"status": status, "generator": generator}
    if args.format == "json":
        print(json.dumps(summary, indent=2, sort_keys=True))
    else:
        print(describe_owner(args.ldtk, args.level))
        print(format_summary_text(summary, include_entities=args.entities), end="")
    return 0


def _cmd_view(args: argparse.Namespace) -> int:
    from ambition_ldtk_tools.edit.set_field import find_level
    from ambition_ldtk_tools.room_support.geometry import Rect, RoomGeometry
    from ambition_ldtk_tools.room_support.view import render

    project = load_project(_world(args))
    level = find_level(project, args.level)
    geo = RoomGeometry.of(project, level)
    if args.around:
        e = geo.find(args.around)
        pad = args.pad
        rect = e.reach.grow(pad)
    elif args.rect:
        x, y, w, h = args.rect
        rect = Rect(x, y, x + w, y + h)
    else:
        rect = Rect(0, 0, geo.width, geo.height)
    rect = Rect(max(0, rect.x0), max(0, rect.y0), min(geo.width, rect.x1), min(geo.height, rect.y1))
    cell = args.cell or geo.grid
    if (rect.w // cell) > args.max_cols:
        cell = -(-rect.w // args.max_cols)
    print(render(geo, rect, cell, show_backdrops=args.backdrops), end="")
    return 0


def _cmd_render(args: argparse.Namespace) -> int:
    project = load_project(_world(args))
    out = args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    suffix = out.suffix.lower()
    if suffix == ".png":
        render_room_png(project, args.level, out, max_width=args.max_width)
    elif suffix == ".svg" or not suffix:
        if not suffix:
            out = out.with_suffix(".svg")
        out.write_text(render_room_svg(project, args.level, max_width=args.max_width))
    else:
        raise SystemExit("room render --out must end in .svg or .png")
    print(f"wrote {out}")
    return 0


def _cmd_bundle_debug(args: argparse.Namespace) -> int:
    project = load_project(_world(args))
    write_bundle(
        project=project,
        ldtk=args.ldtk,
        level_id=args.level,
        out=args.out,
        repo_root=args.repo_root,
        render_format=args.render_format,
        include_debug=not args.no_debug,
        run_validate=args.validate,
    )
    print(f"wrote {args.out}")
    return 0


def _cmd_relationships(args: argparse.Namespace) -> int:
    project = load_project(_world(args))
    report = relationship_report(project, args.level)
    world = args.ldtk.stem if args.level is None else f"{args.ldtk.stem} / {args.level}"
    if args.format == "json":
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        # A whole world is hundreds of rows; a level is a readable handful.
        detail = args.detail or args.level is not None
        print(format_report_text(report, world=world, detail=detail), end="")
    if args.out is not None:
        write_report(report, args.out, world=world)
        # A script that writes an artifact ends its stdout with a clickable
        # link to the artifact AND its directory (pattern: git_debloat.py).
        print(f"\nwrote {args.out}")
        print(f"  artifact:  {file_link(args.out)}")
        print(f"  directory: {file_link(args.out.parent)}")
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--ldtk",
        type=Path,
        default=None,
        help="world file (default: the one holding --level)",
    )
    sub = parser.add_subparsers(dest="action", required=True)

    describe = sub.add_parser("describe", help="Print a structured room summary")
    describe.add_argument("--level", required=True, help="level identifier")
    describe.add_argument("--format", choices=["text", "json"], default="text")
    describe.add_argument("--entities", action="store_true", help="include every entity row")
    describe.set_defaults(func=_cmd_describe)

    view = sub.add_parser(
        "view",
        help="Text picture of a level region: terrain glyphs and lettered entity boxes",
        description=__import__("ambition_ldtk_tools.room_support.view", fromlist=["x"]).__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    view.add_argument("--level", required=True, help="level identifier")
    view.add_argument("--rect", type=int, nargs=4, metavar=("X", "Y", "W", "H"), help="region in level px (default: whole level)")
    view.add_argument("--around", metavar="IID", help="frame this entity (its sweep when it moves) plus --pad")
    view.add_argument("--pad", type=int, default=96, help="margin around --around, px (default 96)")
    view.add_argument("--cell", type=int, help="px per character (default: the level grid)")
    view.add_argument("--max-cols", type=int, default=120, help="widen --cell to fit (default 120)")
    view.add_argument("--backdrops", action="store_true", help="also draw boxes that cover the whole view")
    view.set_defaults(func=_cmd_view)

    render = sub.add_parser("render", help="Render room geometry/entities to SVG or PNG")
    render.add_argument("--level", required=True, help="level identifier")
    render.add_argument("--out", required=True, type=Path, help="output .svg or .png")
    render.add_argument("--max-width", type=int, default=1400, help="maximum rendered pixel width")
    render.set_defaults(func=_cmd_render)

    bundle = sub.add_parser("bundle-debug", help="Create a chat-sandbox friendly room debug tarball")
    bundle.add_argument("--level", required=True, help="level identifier")
    bundle.add_argument("--out", required=True, type=Path, help="output .tar.gz")
    bundle.add_argument("--repo-root", type=Path, default=REPO_ROOT)
    bundle.add_argument("--render-format", choices=["svg", "png"], default="svg")
    bundle.add_argument("--no-debug", action="store_true", help="do not include debug_traces JSON files")
    bundle.add_argument("--validate", action="store_true", help="include validate command output")
    bundle.set_defaults(func=_cmd_bundle_debug)

    rel = sub.add_parser(
        "relationships",
        help="Print the authored relationship graph (what points at what)",
    )
    rel.add_argument("--level", help="level identifier (default: every level)")
    rel.add_argument("--format", choices=["text", "json"], default="text")
    rel.add_argument("--detail", action="store_true", help="print every row, not just the tally")
    rel.add_argument("--out", type=Path, help="also write the report to a file")
    rel.set_defaults(func=_cmd_relationships)
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
