"""Which LDtk levels a generator owns, and whether someone edited them.

A generator (a `make_specs.py`) writes area specs and applies them with
`area create --replace-existing`, which builds the whole level again. An edit
made in the LDtk editor inside that level is lost. This module keeps a record
beside each world, `<world>.generated.json`, so that does not happen in
silence:

- After a generator applies its rooms, it records a fingerprint of each level
  as it left it (`record`). `district_kit.make_rooms` does this.
- Before `area create` replaces a level, it compares the level with its
  record (`check`). A level that changed since the record was edited by hand
  (or by a tool other than its generator), and `area create` refuses to
  replace it.
- An author who takes a level over marks it LDtk-owned (`adopt`). Its
  generator then skips it, and the LDtk file is the truth for it.

The fingerprint leaves out what an edit cannot lose: the level's place in the
world (the LDtk editor owns placement, see `area create --keep-position`),
uids, iids and the tiles LDtk derives from IntGrid values.

Usage:

    python -m ambition_ldtk_tools level ownership status --ldtk <world>
    python -m ambition_ldtk_tools level ownership adopt <level>... --ldtk <world>
    python -m ambition_ldtk_tools level ownership release <level>... --ldtk <world>
    python -m ambition_ldtk_tools level ownership survey <spec>... --ldtk <world> [--settle]

`survey` answers, for a world no generator has recorded yet, which of its
levels a generator still makes: it applies the specs, in order, to a copy of
the world and compares each level it made with the live one. A level that
matches can be recorded as generated; one that differs was edited after its
generator ran, and recording it would discard that edit at the next apply.
It replays `area create` alone, not what a generator does to its rooms after
(painting ladders, adding entities), so it calls such a room changed:
`python -m ambition_ldtk_tools.generator_survey` runs the whole generator.
`--settle` acts on the answer: each reproduced level is recorded as
generated, and each that differs is adopted (LDtk-owned).
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

SCHEMA = "ambition.ldtk_generated_record.v1"


def record_path(ldtk: Path) -> Path:
    """The record of `ldtk`. It sits beside the real file (a world under
    `game/*/assets/worlds/` is a symlink into the map submodule)."""
    real = Path(ldtk).resolve()
    return real.with_name(real.stem + ".generated.json")


def load(ldtk: Path, path: Path | None = None) -> dict:
    path = path or record_path(ldtk)
    if not path.exists():
        return {"schema": SCHEMA, "generated": {}, "ldtk_owned": [], "generators": {}}
    data = json.loads(path.read_text())
    if data.get("schema") != SCHEMA:
        raise SystemExit(f"{path}: unknown schema {data.get('schema')!r}")
    data.setdefault("generated", {})
    data.setdefault("ldtk_owned", [])
    data.setdefault("generators", {})
    return data


def save(ldtk: Path, data: dict, path: Path | None = None) -> None:
    data["ldtk_owned"] = sorted(set(data["ldtk_owned"]))
    data["generated"] = dict(sorted(data["generated"].items()))
    data["generators"] = dict(sorted(data.get("generators", {}).items()))
    if not data["generators"]:
        del data["generators"]
    (path or record_path(ldtk)).write_text(json.dumps(data, indent=2) + "\n")


def _plain(value):
    """`value` with every whole float as an int, so that 64 and 64.0 (which
    the editor and the tools can write for one number) are equal."""
    if isinstance(value, float) and value.is_integer():
        return int(value)
    if isinstance(value, list):
        return [_plain(v) for v in value]
    if isinstance(value, dict):
        return {k: _plain(v) for k, v in value.items()}
    return value


#: Editor-only fields: the editor's picture of an entity (`entity_pictures`),
#: which the game does not read and a regeneration does not lose.
EDITOR_ONLY_FIELDS = {"picture"}


def _fields(instances, defaults: dict | None = None) -> list:
    """The fields that say something: with `defaults` (definition uid ->
    default), one holding its definition's default is left out, as absent."""
    return sorted([f.get("__identifier"), _plain(f.get("__value"))] for f in instances or []
                  if f.get("__identifier") not in EDITOR_ONLY_FIELDS
                  and not (defaults is not None and f.get("defUid") in defaults
                           and _plain(f.get("__value")) == defaults[f.get("defUid")]))


def defaults_of(project: dict) -> dict:
    """Each field definition's default, by uid: what the LDtk editor writes
    into every instance that lacks the field when it saves."""
    out = {}
    defs = project.get("defs") or {}
    for fdef in [*(f for e in defs.get("entities") or [] for f in e.get("fieldDefs") or []), *(defs.get("levelFields") or [])]:
        override = fdef.get("defaultOverride")
        if isinstance(override, dict) and override.get("params"):
            value = override["params"][0]
        elif fdef.get("isArray"):
            value = []
        elif "Bool" in str(fdef.get("__type")):
            value = False
        else:
            value = None
        out[fdef["uid"]] = _plain(value)
    return out


#: Layers added to the projects after levels were recorded. An empty one is
#: what the project adds to each level when it gets the layer, not an edit,
#: and it is left out of the hash, so each record made before stays true.
LATER_LAYERS = {"Structure"}

#: Editor-organization layers: their entities are hashed as the layer they
#: came from, so moving them there is not an edit (labels moved to their own
#: hideable layer on 2026-12-18; `area_authoring.ensure_label_layer`).
HASHED_AS = {"AmbitionLabels": "Ambition"}


def _recipe_owned(field: dict) -> bool:
    """A room field its Scene Composer recipe owns, not its generator: the
    backdrop `scenery apply` names (`scenery_<room>`). A regeneration carries
    it (`area_authoring.carry_scenery_cards`), so it is not a hand edit."""
    return field.get("__identifier") == "backdrop" and str(field.get("__value") or "").startswith("scenery_")


def matches(recorded: str | None, level: dict, defaults: dict | None = None) -> bool:
    """Whether `level` is the room its generator recorded. A record made
    before the recipe-owned fields left the hash (2026-12-18) hashed them.
    With `defaults` (`defaults_of`), a field the LDtk editor filled in with
    its definition's default on save is not an edit."""
    if recorded is None:
        return False
    variants = [fingerprint(level), fingerprint(level, recipe_fields=True)]
    if defaults is not None:
        variants += [fingerprint(level, defaults=defaults), fingerprint(level, recipe_fields=True, defaults=defaults)]
    return recorded in variants


def fingerprint(level: dict, recipe_fields: bool = False, defaults: dict | None = None,
                skip_empty_layers: bool = False) -> str:
    """A hash of what an edit inside `level` can change, and a regeneration
    of it can lose. `recipe_fields`: hash the recipe-owned room fields too
    (the hash records were made with until 2026-12-18)."""
    layers = []
    moved: dict[str, list] = {}
    for layer in level.get("layerInstances") or []:
        if layer.get("__identifier") in HASHED_AS:
            moved.setdefault(HASHED_AS[layer["__identifier"]], []).extend(layer.get("entityInstances") or [])
    for layer in level.get("layerInstances") or []:
        if layer.get("__identifier") in HASHED_AS:
            continue
        if ((skip_empty_layers or layer.get("__identifier") in LATER_LAYERS) and not any(layer.get("intGridCsv") or [])
                and not layer.get("entityInstances") and not layer.get("gridTiles")):
            continue
        entities = sorted(
            [
                e.get("__identifier"),
                _plain(e.get("px")),
                _plain(e.get("width")),
                _plain(e.get("height")),
                _fields(e.get("fieldInstances"), defaults),
            ]
            for e in [*(layer.get("entityInstances") or []), *moved.get(layer.get("__identifier"), [])]
            # A regeneration carries the room's scenery cards over
            # (`area_authoring.carry_scenery_cards`): no edit of them is lost.
            if e.get("__identifier") != "SceneryCard"
        )
        tiles = sorted([_plain(t.get("px")), _plain(t.get("src")), t.get("f"), t.get("t")] for t in layer.get("gridTiles") or [])
        layers.append([layer.get("__identifier"), layer.get("intGridCsv") or [], tiles, entities])
    layers.sort(key=lambda row: str(row[0]))
    room_fields = [f for f in level.get("fieldInstances") or [] if recipe_fields or not _recipe_owned(f)]
    body = [_plain(level.get("pxWid")), _plain(level.get("pxHei")), _fields(room_fields, defaults), layers]
    return hashlib.sha256(json.dumps(body, sort_keys=True, separators=(",", ":")).encode()).hexdigest()[:16]


_LEVELS: dict = {}


def _parsed(ldtk: Path) -> tuple[dict, dict]:
    """The world's levels by identifier and its field defaults, parsed once per file version."""
    st = Path(ldtk).stat()
    key = (str(Path(ldtk).resolve()), st.st_mtime_ns, st.st_size)
    if key not in _LEVELS:
        _LEVELS.clear()
        project = json.loads(Path(ldtk).read_text())
        _LEVELS[key] = ({level["identifier"]: level for level in project.get("levels", [])}, defaults_of(project))
    return _LEVELS[key]


def _levels(ldtk: Path) -> dict:
    """The world's levels by identifier, parsed once per file version."""
    return _parsed(ldtk)[0]


def record(ldtk: Path, level_ids, generator: str | dict | None = None) -> None:
    """Record each of `level_ids` as its generator leaves it now.

    `generator`: the script that made them (repo-relative), or a map from
    level to script. `level regenerate` runs it.

    A room's recorded overrides (`room_overrides`) are applied first: they
    are part of what its generator makes, so a regeneration keeps them."""
    from . import room_overrides

    for line in room_overrides.apply_to_world(ldtk, level_ids):
        print(line)
    data = load(ldtk)
    levels = _levels(ldtk)
    for level_id in level_ids:
        if level_id in levels:
            data["generated"][level_id] = fingerprint(levels[level_id])
            made_by = generator.get(level_id) if isinstance(generator, dict) else generator
            if made_by:
                data["generators"][level_id] = made_by
    save(ldtk, data)


GENERATORS_DIR = Path("game/ambition_map_assets/ambition_content/generators")


def spec_generator(spec_text: str) -> str | None:
    """The script named by a spec's `Written by PATH` header."""
    import re

    found = re.search(r"Written by (\S+\.py)", spec_text[:400])
    return found.group(1) if found else None


def generator_for(ldtk: Path, level_id: str) -> str | None:
    """The script that makes `level_id`: as recorded, else the one district
    generator whose sources name it."""
    from ambition_ldtk_tools.ldtk.paths import _repo_root

    recorded = load(ldtk)["generators"].get(level_id)
    if recorded:
        # Older records name the script from the map repository's content
        # directory (`generators/frontier/make_specs.py`).
        root = _repo_root()
        if not (root / recorded).exists() and (root / GENERATORS_DIR.parent / recorded).exists():
            return str(GENERATORS_DIR.parent / recorded)
        return recorded

    import re

    root = _repo_root()
    # A generator names each room it makes once, as a constant
    # (`MINE = "math_mobius_mine"`) or as the district-prefixed id it spells.
    named = re.compile(rf'^\s*[A-Za-z_]\w*\s*=\s*"{re.escape(level_id)}"', re.M)
    dirs = {
        path.parent
        for path in (root / GENERATORS_DIR).glob("*/*.py")
        if named.search(path.read_text(errors="replace"))
    }
    scripts = [d / "make_specs.py" for d in dirs if (d / "make_specs.py").exists()]
    if len(scripts) != 1:
        prefixed = [d / "make_specs.py" for d in (root / GENERATORS_DIR).iterdir()
                    if level_id.startswith(d.name + "_") and (d / "make_specs.py").exists()]
        scripts = scripts if len(prefixed) != 1 else prefixed
    if len(scripts) == 1:
        return str(scripts[0].relative_to(root))
    return None


def owner(ldtk: Path, level_id: str) -> tuple[str, str | None]:
    """`(status, generator)` of one level; status as `status` reports it."""
    data = load(ldtk)
    if level_id in data["ldtk_owned"]:
        return "ldtk-owned", None
    if level_id not in data["generated"]:
        return "unrecorded", generator_for(ldtk, level_id)
    level = _levels(ldtk).get(level_id)
    same = level is not None and matches(data["generated"][level_id], level, _parsed(ldtk)[1])
    return ("generated" if same else "HAND-EDITED"), generator_for(ldtk, level_id)


def owner_in(ldtk: Path, level: dict, project: dict) -> tuple[str, str | None]:
    """`owner` for a level already in memory (a writer's kept parse): the
    world file is not read again."""
    data = load(ldtk)
    level_id = level["identifier"]
    if level_id in data["ldtk_owned"]:
        return "ldtk-owned", None
    if level_id not in data["generated"]:
        return "unrecorded", generator_for(ldtk, level_id)
    same = matches(data["generated"][level_id], level, defaults_of(project))
    return ("generated" if same else "HAND-EDITED"), generator_for(ldtk, level_id)


def describe_owner(ldtk: Path, level_id: str) -> str:
    """One line: who owns the level and where a change to it belongs."""
    status, generator = owner(ldtk, level_id)
    if status == "ldtk-owned":
        return "owner: LDtk (the .ldtk file is the truth; edit it with the entity/intgrid commands or the LDtk editor)"
    if status == "unrecorded":
        if generator:
            return (f"owner: generator {generator}, unrecorded (its next run replaces this level without "
                    f"checking for LDtk edits; change the script, then `level regenerate {level_id}`)")
        return "owner: LDtk (no generator makes this level; edit it with the entity/intgrid commands or the LDtk editor)"
    by = generator or "its generator"
    state = "in sync with" if status == "generated" else "HAND-EDITED since the last run of"
    return f"owner: generator {by} ({state} it; change the script, then `level regenerate {level_id}`)"


def edit_note(ldtk: Path, level_id: str | None) -> str | None:
    """What an author editing `level_id` directly should know, or None."""
    if not level_id:
        return None
    status, generator = owner(ldtk, level_id)
    if status == "ldtk-owned" or not generator and status == "unrecorded":
        return None
    by = generator or "its generator"
    return (
        f"note: {level_id} is made by {by}. This edit is lost at its next regeneration "
        f"(which refuses while the level differs from its record). To keep it, either move it into the script "
        f"and run `level regenerate {level_id}`, or `level ownership adopt {level_id}` to own the room in LDtk."
    )


def check(ldtk: Path, level: dict) -> str | None:
    """Why `area create` may not replace `level` in `ldtk`, or None."""
    data = load(ldtk)
    level_id = level.get("identifier")
    if level_id in data["ldtk_owned"]:
        return (
            f"level {level_id!r} is LDtk-owned ({record_path(ldtk).name}): the LDtk file is its truth. "
            f"Edit it in LDtk, or `level ownership release {level_id}` to give it back to its generator."
        )
    was = data["generated"].get(level_id)
    if was is not None and not matches(was, level, _parsed(ldtk)[1]):
        return (
            f"level {level_id!r} changed since its generator last wrote it: an edit in LDtk would be lost. "
            f"Keep the edit with `level ownership adopt {level_id}` (the generator then skips the level) "
            f"or move it into the generator; `--overwrite-hand-edits` discards it."
        )
    return None


def status(ldtk: Path) -> list[tuple[str, str]]:
    """Each level of `ldtk` and its owner: `generated`, `HAND-EDITED`,
    `ldtk-owned` or `unrecorded` (no generator has recorded it)."""
    data = load(ldtk)
    rows = []
    for level_id, level in _levels(ldtk).items():
        if level_id in data["ldtk_owned"]:
            rows.append((level_id, "ldtk-owned"))
        elif level_id not in data["generated"]:
            rows.append((level_id, "unrecorded"))
        elif matches(data["generated"][level_id], level, _parsed(ldtk)[1]):
            rows.append((level_id, "generated"))
        else:
            rows.append((level_id, "HAND-EDITED"))
    return rows


def _create(spec: Path, world: Path, package_root: Path):
    import subprocess
    import sys

    return subprocess.run(
        [sys.executable, "-m", "ambition_ldtk_tools", "area", "create", str(spec), "--ldtk", str(world),
         "--replace-existing", "--keep-position"],
        cwd=package_root, capture_output=True, text=True,
    )


def survey(ldtk: Path, specs: list[Path]) -> list[tuple[str, str]]:
    """Each level the `specs` make, and whether the live `ldtk` holds it as
    they make it: `reproduced`, `DIFFERS`, `absent` (not in the live
    world) or `REFUSED` (`area create` will not make it in this world now). The live world is not written."""
    import shutil
    import tempfile

    from ambition_ldtk_tools import ron_parse

    live = _levels(ldtk)
    package_root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory() as scratch:
        copy = Path(scratch) / Path(ldtk).resolve().name
        shutil.copyfile(Path(ldtk).resolve(), copy)
        made, refused = [], []
        for n, spec in enumerate(specs):
            text = Path(spec).read_text()
            level_id = str(ron_parse.load(text)["level_id"])
            # A link into another world file places its door in that file,
            # which the copy does not hold: make the level without it.
            local = Path(scratch) / f"{n}_{Path(spec).name}"
            local.write_text(text)
            done = _create(local, copy, package_root)
            out = done.stdout + done.stderr
            if done.returncode != 0 and "connect_to target_room" in out and "not found" in out:
                import re

                local.write_text(re.sub(r"connect_to: \[.*?\n    \],", "connect_to: [],", text, flags=re.S))
                done = _create(local, copy, package_root)
                out = done.stdout + done.stderr
            if done.returncode != 0 and "wrote new level" not in out and "replaced level" not in out:
                # The spec cannot be made in this world any more (a door it
                # places collides with what the world holds now).
                refused.append(level_id)
                continue
            made.append(level_id)
        after = _levels(copy)
    rows = [(level_id, "REFUSED") for level_id in refused]
    for level_id in made:
        if level_id not in live:
            rows.append((level_id, "absent"))
        elif fingerprint(live[level_id]) == fingerprint(after[level_id]):
            rows.append((level_id, "reproduced"))
        else:
            rows.append((level_id, "DIFFERS"))
    return rows


def editor_neutral(level: dict, defaults: dict) -> str:
    """`level`'s fingerprint with what an LDtk editor save adds and nothing
    authors left out: fields at their definition's default, and empty layers."""
    return fingerprint(level, defaults=defaults, skip_empty_layers=True)


def absorb_editor_save(ldtk: Path, base: dict) -> tuple[list[str], list[str]]:
    """Re-record each HAND-EDITED level of `ldtk` whose difference from `base`
    (the world as it was before an LDtk editor save, when the level matched its
    record) is only what the save added. Returns (absorbed, still edited)."""
    data = load(ldtk)
    levels, defaults = _parsed(ldtk)
    base_levels = {lv["identifier"]: lv for lv in base.get("levels") or []}
    base_defaults = defaults_of(base)
    absorbed, edited = [], []
    for level_id, level in levels.items():
        recorded = data["generated"].get(level_id)
        if level_id in data["ldtk_owned"] or recorded is None or matches(recorded, level, defaults):
            continue
        was = base_levels.get(level_id)
        if (was is not None and matches(recorded, was, base_defaults)
                and editor_neutral(was, base_defaults) == editor_neutral(level, defaults)):
            data["generated"][level_id] = fingerprint(level)
            absorbed.append(level_id)
        else:
            edited.append(level_id)
    save(ldtk, data)
    return absorbed, edited


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("action", choices=["status", "adopt", "release", "survey", "absorb-editor-save"])
    parser.add_argument("--base", default="HEAD", help="absorb-editor-save: the git revision of the world before the save")
    parser.add_argument("levels", nargs="*")
    parser.add_argument("--ldtk", type=Path, required=True)
    parser.add_argument("--settle", action="store_true", help="survey: record what is reproduced, adopt what differs")
    args = parser.parse_args(argv)
    if args.action == "status":
        rows = status(args.ldtk)
        for level_id, owner in rows:
            print(f"{owner:12} {level_id}")
        edited = [level_id for level_id, owner in rows if owner == "HAND-EDITED"]
        print(f"{len(rows)} level(s); {len(edited)} hand-edited since their generator wrote them")
        return 1 if edited else 0
    if args.action == "absorb-editor-save":
        import subprocess

        real = args.ldtk.resolve()
        done = subprocess.run(["git", "-C", str(real.parent), "show", f"{args.base}:./{real.name}"], capture_output=True, text=True)
        if done.returncode:
            raise SystemExit(f"cannot read {real.name} at {args.base}: {done.stderr.strip()}")
        absorbed, edited = absorb_editor_save(args.ldtk, json.loads(done.stdout))
        print(f"absorbed {len(absorbed)} level(s) whose only change is what the LDtk editor's save adds "
              f"(defaults written out, empty layers); still edited: {', '.join(edited) or 'none'}")
        if edited:
            print("  keep their edits as overrides: `level overrides capture <level>`")
        return 0
    if args.action == "survey":
        if not args.levels:
            parser.error("survey needs the generator's area specs, in the order it applies them")
        rows = survey(args.ldtk, [Path(spec) for spec in args.levels])
        for level_id, verdict in rows:
            print(f"{verdict:12} {level_id}")
        differs = [level_id for level_id, verdict in rows if verdict != "reproduced"]
        print(f"{len(rows)} level(s); {len(differs)} not as the specs make them")
        if args.settle:
            record(args.ldtk, [level_id for level_id, verdict in rows if verdict == "reproduced"])
            data = load(args.ldtk)
            data["ldtk_owned"] = [*data["ldtk_owned"], *(level_id for level_id, verdict in rows if verdict in ("DIFFERS", "REFUSED"))]
            for level_id in data["ldtk_owned"]:
                data["generated"].pop(level_id, None)
            save(args.ldtk, data)
            print(f"settled: recorded {len(rows) - len(differs)}, adopted {len(differs)} ({record_path(args.ldtk)})")
            return 0
        return 1 if differs else 0
    if not args.levels:
        parser.error(f"{args.action} needs at least one level")
    data = load(args.ldtk)
    known = _levels(args.ldtk)
    missing = [level_id for level_id in args.levels if level_id not in known]
    if missing:
        raise SystemExit(f"{args.ldtk} has no level {', '.join(missing)}")
    if args.action == "adopt":
        data["ldtk_owned"] = [*data["ldtk_owned"], *args.levels]
        # The LDtk file is now the truth: a fingerprint of what the generator
        # once wrote would be a second one.
        for level_id in args.levels:
            data["generated"].pop(level_id, None)
    else:
        data["ldtk_owned"] = [level_id for level_id in data["ldtk_owned"] if level_id not in args.levels]
        # The generator's next apply writes the level again; until then there is
        # no fingerprint of its own to compare with.
        for level_id in args.levels:
            data["generated"].pop(level_id, None)
    save(args.ldtk, data)
    print(f"{args.action}: {', '.join(args.levels)} ({record_path(args.ldtk)})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
