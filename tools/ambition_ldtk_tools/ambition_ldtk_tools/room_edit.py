"""One agent command: a batch of room edits, checked and applied together.

    room edit --level R --ops BATCH.json [--render OUT/] [--dry-run] [--force]

`BATCH.json` is a list of `dress` operations (see `dressing`): props,
entities, cells, cards, the backdrop row, edge annotations. In one call:

1. every edit is prepared in a staging copy and written to its owner (the
   world, the overrides a generator keeps, the room's recipe and the rooms it
   dresses, the backdrop file);
2. the edited world is validated, and only the issues the edit introduced are
   printed: the world's own issues are a baseline recorded once per version of
   the world file (`.agent/dressing/baselines/`);
3. `OUT/` (default `.agent/dressing/edits/R/`) receives `before.png`,
   `after.png`, `diff.json` (the semantic diff of the world) and
   `report.json`, on a dry run too;
4. the batch is applied as one revision (`dress undo --room R` takes it back),
   unless `--dry-run`, or the edit introduced a validation error (`--force`
   applies it anyway).

The JSON report (stdout with `--format json`) names the edits, the files and
why each changed, the new issues, the cue and edge checks, and the revision.
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import json
import shutil
from pathlib import Path

from . import areas, dressing, scenery_shapes
from .ldtk.locate import find_world

BASELINES = dressing.STATE / "baselines"


def _issues(path: Path, candidate: Path | None = None) -> list[dict]:
    """The issues of world `path`, or of `candidate` (a staged copy of it)
    judged where `path` is, so its links to other worlds resolve."""
    from .validate import validate_project_issues

    project = json.loads((candidate or path).read_text())
    return [{"severity": i.severity, "code": i.code, "message": i.message, "level": i.level}
            for i in validate_project_issues(project, path.resolve())]


def baseline(world: Path) -> list[dict]:
    """The world's issues as its file holds it now, recorded once per version."""
    digest = hashlib.sha256(world.resolve().read_bytes()).hexdigest()[:16]
    path = BASELINES / f"{world.stem}-{digest}.json"
    if path.is_file():
        return json.loads(path.read_text())
    issues = _issues(world)
    path.parent.mkdir(parents=True, exist_ok=True)
    for old in path.parent.glob(f"{world.stem}-*.json"):
        old.unlink()
    path.write_text(json.dumps(issues) + "\n")
    return issues


def new_issues(before: list[dict], after: list[dict]) -> list[dict]:
    seen: dict[tuple, int] = {}
    for issue in before:
        key = (issue["code"], issue["message"])
        seen[key] = seen.get(key, 0) + 1
    out = []
    for issue in after:
        key = (issue["code"], issue["message"])
        if seen.get(key):
            seen[key] -= 1
        else:
            out.append(issue)
    return out


def edit(room: str, ops: list[dict], out: Path, *, dry_run: bool = False, force: bool = False) -> dict:
    from .edit.semantic_diff import compare

    room, ops = areas.one_level(room, ops, dressing._table()[1])
    world = find_world(room)
    report = dressing.prepare(room, ops)
    stage = report["stage"]
    staged_world = stage.files.get(world.resolve())
    try:
        found = new_issues(baseline(world), _issues(world, staged_world)) if staged_world and staged_world.is_file() else []
        diff = []
        if staged_world and staged_world.is_file():
            changes = compare(json.loads(world.read_text()), json.loads(staged_world.read_text())).changes
            diff = [{k: v for k, v in dataclasses.asdict(c).items() if k != "data"} for c in changes]
        out.mkdir(parents=True, exist_ok=True)
        touched = set(report["touched_props"]) | {iid for iid, c in dressing._cards(report["after"]).items()
                                                   if str(c["fields"].get("id", "")).split("@")[0] in report["touched_cards"]}
        result = {
            "room": room, "edits": report["lines"], "files": report["files"], "changes": report["changes"],
            "new_issues": found, "diff": diff,
            "cue_check": [c for c in dressing.cue_check(report["after"], also=set(report["touched_props"]), shapes=scenery_shapes.Shapes()) if c["covered"]],
            "footing": dressing.footing(report["after"], set(report["touched_props"])),
            "renders": {"before": str(dressing.picture(report["before"], out / "before.png", touched)),
                        "after": str(dressing.picture(report["after"], out / "after.png", touched)),
                        "diff": str(out / "diff.json")},
        }
        (out / "diff.json").write_text(json.dumps(diff, indent=1, default=str) + "\n")
        errors = [i for i in found if i["severity"] == "error"]
        if dry_run or (errors and not force):
            result["applied"] = False
            result["why_not"] = "dry run" if dry_run else f"the edit introduces {len(errors)} validation error(s); --force applies it"
        else:
            result["revision"] = dressing.apply(report)
            result["applied"] = True
    finally:
        shutil.rmtree(stage.root, ignore_errors=True)
    (out / "report.json").write_text(json.dumps(result, indent=1, default=str) + "\n")
    return result


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="ambition_ldtk_tools room edit", description=__doc__.splitlines()[0],
                                 epilog=__doc__.split("\n\n", 1)[1] + "\n" + dressing.operations_help(),
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--level", required=True)
    ap.add_argument("--ops", required=True, help="a JSON file's path, or the JSON itself: one operation or a list of them")
    ap.add_argument("--render", type=Path, help="where before.png, after.png, diff.json and report.json go")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--force", action="store_true", help="apply even when the edit introduces validation errors")
    ap.add_argument("--format", choices=["text", "json"], default="text")
    args = ap.parse_args(argv)
    out = args.render or dressing.STATE / "edits" / args.level
    result = edit(args.level, dressing.load_ops(args.ops), out, dry_run=args.dry_run, force=args.force)
    if args.format == "json":
        print(json.dumps(result, indent=1, default=str))
    else:
        print(f"{args.level}: " + (f"APPLIED revision {result['revision']}" if result["applied"] else f"not applied ({result['why_not']})"))
        for line in result["edits"]:
            print(f"  edit: {line}")
        for f in result["files"]:
            print(f"  file: {f['file']} ({f['why']})")
        print(f"  diff: {len(result['diff'])} authored change(s) -> {result['renders']['diff']}")
        print(f"  new issues: {len(result['new_issues'])}")
        for issue in result["new_issues"]:
            print(f"    {issue['severity']} {issue['code']}: {issue['message']}")
        for c in result["cue_check"]:
            print(f"  covered by foreground: {c['cue']} {int(c['covered'] * 100)}% by {c['by']}")
        for f in result["footing"]:
            print(f"  footing: {f['kind']} {f['entity']} stands on {f['stands_on']}" + (" (IN THE AIR)" if f["in_the_air"] else ""))
        print(f"  renders: {result['renders']['before']} {result['renders']['after']}")
    return 0 if result["applied"] or args.dry_run else 1
