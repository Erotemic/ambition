#!/usr/bin/env python3
"""Inspect and paint a level's IntGrid cells (Collision, Climbable, Water, ...).

    intgrid summarize --level L [--layer Collision]
    intgrid query     --level L --px X,Y --size W,H [--layer Climbable]
    intgrid paint     --level L --px X,Y --size W,H --value Ladder --layer Climbable
    intgrid erase     --level L --px X,Y --size W,H [--layer Collision]

A rect covers every cell it overlaps. `--value` is a number or the value's
name from the world's own layer definition (`Solid`, `OneWayUp`, `Ladder`,
`MurkyWater`, ...). `--level` finds the world file. `paint` and `erase` write
it unless you pass `--dry-run` or `--output PATH`, and print the semantic diff.

In a generator-made room, paint in the room's spec (`intgrid: (paint: [...])`)
so that regenerating the room keeps the cells.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Iterable

from ambition_ldtk_tools.area_authoring import load_project
from ambition_ldtk_tools.edit.set_field import find_level


def value_names(project: dict, layer_id: str) -> dict[int, str]:
    """`{value: name}` of an IntGrid layer, from the world's layer definition."""
    for layer_def in project.get("defs", {}).get("layers", []):
        if layer_def.get("identifier") == layer_id:
            return {int(v["value"]): str(v.get("identifier") or f"value{v['value']}") for v in layer_def.get("intGridValues", [])}
    return {}


def find_intgrid_layer(level: dict, layer_id: str) -> dict:
    for li in level.get("layerInstances", []):
        if li.get("__identifier") == layer_id and li.get("__type") == "IntGrid":
            return li
    raise SystemExit(
        f"level '{level['identifier']}' has no IntGrid layer '{layer_id}'. Its IntGrid layers: "
        + ", ".join(li.get("__identifier", "?") for li in level.get("layerInstances", []) if li.get("__type") == "IntGrid")
    )


def overlap_cells(layer: dict, px: int, py: int, w: int, h: int) -> Iterable[tuple[int, int]]:
    """Each `(cx, cy)` of `layer` that the pixel rect overlaps."""
    grid = int(layer["__gridSize"])
    c_wid = int(layer["__cWid"])
    c_hei = int(layer["__cHei"])
    for cy in range(max(0, py // grid), min(c_hei, (py + h + grid - 1) // grid)):
        for cx in range(max(0, px // grid), min(c_wid, (px + w + grid - 1) // grid)):
            yield cx, cy


_iter_overlap_cells = overlap_cells


def paint_rect(layer: dict, px: int, py: int, w: int, h: int, value: int) -> tuple[int, int]:
    """Set every cell the rect overlaps to `value` (0 erases).

    Returns `(changed, overwrote)`: cells that changed, and how many of those
    held another non-zero value. `area create` (spec `paint`) and
    `intgrid paint` both paint through this."""
    c_wid = int(layer["__cWid"])
    csv = layer.setdefault("intGridCsv", [])
    changed = overwrote = 0
    for cx, cy in overlap_cells(layer, px, py, w, h):
        idx = cy * c_wid + cx
        if csv[idx] != value:
            overwrote += bool(csv[idx] and value)
            csv[idx] = value
            changed += 1
    return changed, overwrote



def one_way_rows(project: dict, layer_id: str, layer: dict, py: int, h: int, value: int) -> list[int]:
    """The top y of each grid row that painting `value` over `py..py+h`
    covers, when `value` is a one-way value; `[]` otherwise.

    A one-way rect off the grid covers two rows: a 16 px rect at y=456 on a
    16 px grid paints the rows at 448 and 464 (the Backstage generator).
    The import merges equal runs into one one-way block, so bodies land on
    the top row, 8 px above the rect, and a per-cell tile pass draws a deck
    on each row."""
    if not value_names(project, layer_id).get(value, "").lower().startswith("oneway"):
        return []
    grid = int(layer["__gridSize"])
    return [cy * grid for cy in range(max(0, py // grid), min(int(layer["__cHei"]), (py + h + grid - 1) // grid))]


def describe_one_way_paint(level_id: str, rows: list[int], py: int, h: int) -> str | None:
    """What an author is told of a one-way paint: where bodies land on it,
    and a warning when the rect covers more than one row."""
    if not rows:
        return None
    if len(rows) == 1:
        return f"  {level_id}: one-way walk surface at y={rows[0]}"
    covered = ", ".join(f"y={y}" for y in rows)
    return (
        f"  warning: {level_id}: a one-way rect at y={py}..{py + h} covers {len(rows)} grid rows ({covered}); "
        f"bodies land at y={rows[0]}, and a tile pass draws a deck on each row. "
        "Put the rect on one grid row"
    )


def parse_value(project: dict, layer_id: str, raw: str) -> int:
    if str(raw).lstrip("-").isdigit():
        return int(raw)
    names = value_names(project, layer_id)
    for value, name in names.items():
        if name.lower() == str(raw).lower():
            return value
    raise SystemExit(f"{layer_id} has no value {raw!r}; its values: " + ", ".join(f"{v}={n}" for v, n in sorted(names.items())))


def _parse_pair(raw: list[str], label: str) -> tuple[int, int]:
    parts = [p for token in raw for p in token.replace(",", " ").split()]
    if len(parts) != 2:
        raise SystemExit(f"--{label} expects X,Y (or X Y); got {' '.join(raw)!r}")
    return int(parts[0]), int(parts[1])


def _open(args):
    from ambition_ldtk_tools.ldtk.locate import resolve_ldtk

    args.ldtk = resolve_ldtk(args.ldtk, args.level)
    project = load_project(args.ldtk)
    level = find_level(project, args.level)
    return project, level, find_intgrid_layer(level, args.layer)


def _cmd_summarize(args: argparse.Namespace) -> int:
    project, _, layer = _open(args)
    grid, c_wid, c_hei = int(layer["__gridSize"]), int(layer["__cWid"]), int(layer["__cHei"])
    csv = layer.get("intGridCsv") or []
    if len(csv) != c_wid * c_hei:
        raise SystemExit(f"intGridCsv length {len(csv)} != cWid*cHei={c_wid * c_hei}")
    counts: dict[int, int] = {}
    bboxes: dict[int, tuple[int, int, int, int]] = {}
    for idx, v in enumerate(csv):
        if not v:
            continue
        cx, cy = idx % c_wid, idx // c_wid
        counts[v] = counts.get(v, 0) + 1
        bx0, by0, bx1, by1 = bboxes.get(v, (cx, cy, cx, cy))
        bboxes[v] = (min(bx0, cx), min(by0, cy), max(bx1, cx), max(by1, cy))
    print(f"# {args.layer} in '{args.level}': {c_wid}×{c_hei} cells (gridSize={grid}, room {c_wid * grid}×{c_hei * grid}px)")
    if not counts:
        print("  (no non-zero cells)")
    names = value_names(project, args.layer)
    for v in sorted(counts):
        bx0, by0, bx1, by1 = bboxes[v]
        print(
            f"  value={v} ({names.get(v, f'value{v}')}): {counts[v]:>4} cells, "
            f"bbox px x={bx0 * grid}..{(bx1 + 1) * grid} y={by0 * grid}..{(by1 + 1) * grid}"
        )
    return 0


def _cmd_query(args: argparse.Namespace) -> int:
    """Read-only: the IntGrid values in a px/size rect."""
    px, size = _parse_pair(args.px, "px"), _parse_pair(args.size, "size")
    project, _, layer = _open(args)
    c_wid = int(layer["__cWid"])
    csv = layer.get("intGridCsv") or []
    names = value_names(project, args.layer)
    by_value: dict[int, list[tuple[int, int]]] = {}
    for cx, cy in overlap_cells(layer, px[0], px[1], size[0], size[1]):
        by_value.setdefault(csv[cy * c_wid + cx], []).append((cx, cy))
    total = sum(len(cells) for cells in by_value.values())
    print(f"# {args.layer} in '{args.level}' x={px[0]}..{px[0] + size[0]} y={px[1]}..{px[1] + size[1]}: {total} cell(s)")
    if total == 0:
        print("  (rect is outside the layer's cell grid)")
    for v in sorted(by_value):
        cells = by_value[v]
        shown = cells if args.verbose else cells[:6]
        listing = ", ".join(f"({cx},{cy})" for cx, cy in shown) + ("" if len(shown) == len(cells) else f", +{len(cells) - 6} more")
        print(f"  value={v} ({'empty' if v == 0 else names.get(v, f'value{v}')}): {len(cells):>4} cell(s)  cells={listing}")
    return 0


def _cmd_paint(args: argparse.Namespace) -> int:
    from ambition_ldtk_tools.edit.postprocess import finish_prepared_edit
    from ambition_ldtk_tools.generated_record import edit_note
    from ambition_ldtk_tools.ldtk.locate import resolve_ldtk
    from ambition_ldtk_tools.ldtk.transaction import LdtkTransaction

    px, size = _parse_pair(args.px, "px"), _parse_pair(args.size, "size")
    args.ldtk = resolve_ldtk(args.ldtk, args.level)
    tx = LdtkTransaction(args.ldtk, dry_run=args.dry_run, in_place=args.output is None, output=args.output)
    level = find_level(tx.project, args.level)
    layer = find_intgrid_layer(level, args.layer)
    value = 0 if args.action == "erase" else parse_value(tx.project, args.layer, args.value)
    changed, overwrote = paint_rect(layer, px[0], px[1], size[0], size[1], value)
    surface = describe_one_way_paint(args.level, one_way_rows(tx.project, args.layer, layer, px[1], size[1], value), px[1], size[1])
    name = "empty" if value == 0 else value_names(tx.project, args.layer).get(value, f"value{value}")
    print(
        f"intgrid {args.action}: {args.level} {args.layer} x={px[0]}..{px[0] + size[0]} y={px[1]}..{px[1] + size[1]} "
        f"-> {value} ({name}): {changed} cell(s) changed, {overwrote} overwrote another value"
    )
    if surface:
        print(surface)
    note = edit_note(args.ldtk, args.level)
    code = finish_prepared_edit(tx, validate=not args.no_repair, schema=None)
    if note and changed:
        print(note)
    return code


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        prog="ambition_ldtk_tools intgrid", description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1], formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    sub = parser.add_subparsers(dest="action", required=True)
    for action, helptext, func in [
        ("summarize", "per-value cell counts and bounds", _cmd_summarize),
        ("query", "read-only: the values in a px/size rect", _cmd_query),
        ("paint", "set the cells a rect overlaps to --value", _cmd_paint),
        ("erase", "zero the cells a rect overlaps", _cmd_paint),
    ]:
        p = sub.add_parser(action, help=helptext)
        p.add_argument("--level", required=True, help="the room (level identifier)")
        p.add_argument("--layer", default="Collision", help="IntGrid layer (default Collision)")
        p.add_argument("--ldtk", type=Path, default=None, help="world file; default: the one holding --level")
        if action != "summarize":
            p.add_argument("--px", required=True, nargs="+", help="top-left X,Y of the rect")
            p.add_argument("--size", required=True, nargs="+", help="W,H of the rect")
            p.add_argument("--verbose", action="store_true", help="list every cell")
        if action == "paint":
            p.add_argument("--value", required=True, help="value number or name (Solid, OneWayUp, Ladder, ...)")
        if action in {"paint", "erase"}:
            p.add_argument("--output", type=Path, default=None, help="write the edited world here instead")
            p.add_argument("--dry-run", action="store_true", help="print the change, write nothing")
            p.add_argument("--in-place", action="store_true", help=argparse.SUPPRESS)
            p.add_argument("--no-validate", "--no-repair", dest="no_repair", action="store_true",
                           help="skip validation (generators that validate once at the end)")
        p.set_defaults(func=func)
    args = parser.parse_args(sys.argv[1:] if argv is None else argv)
    return args.func(args) or 0


if __name__ == "__main__":
    raise SystemExit(main())
