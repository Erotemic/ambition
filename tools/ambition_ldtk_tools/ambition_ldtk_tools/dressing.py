"""Dress a room: one preview-and-apply operation for props, cards and backdrop.

    dress preview --room R --ops OPS.json [--out DIR]   what the edit changes, checks, before/after pictures
    dress apply   --room R --ops OPS.json [--out DIR]   the same, then write every changed file together
    dress undo    --room R                              restore the files of the room's last revision
    dress show    --room R                              the room's current revision and history

The web editor and agents send the same operations (`OPS.json` is a list;
positions, offsets and rects are room pixels, y down, from the room's top-left,
also when the room is an area of several levels (`areas`);
a card edit changes the room's recipe and so re-dresses every room it dresses):

    {"op": "move_prop", "iid": "Prop-107574", "dx": 32, "dy": 0}       (or "px": [x, y]; "snap_to_floor": true
                                                                         rests it on the first floor under it, and
                                                                         "keep" only when it stands on one now;
                                                                         "size": [w, h] resizes it, a camera zone)
    (a prop or entity is named by its "iid" from `room show`, or by "kind", "name" or
    "id" when exactly one entity in the room has it: {"op": "remove_prop", "kind": "well"},
    {"op": "move_prop", "id": "east_farm_to_gorge", "dy": -64})
        (a move of a MovingPlatform or a KinematicPath takes its route, its riders and its picture along)
    {"op": "set_prop", "iid": "Prop-107574", "fields": {"name": "well_2"}}  (the entity's own fields)
    {"op": "remove_prop", "iid": "Prop-107574"}
    {"op": "add_prop", "entity": {"type": "Prop", "px": [x, y], "size": [w, h], "fields": {"kind": "..."}}}
                                                                         (or "foot": [x, y] for px; no "size": the usual
                                                                          size of its kind or character in the world)
    {"op": "move_exit", "id": "east_farm_to_gorge", "dy": -64}        (an exit and its pair in the room it leads
                                                                         to, together: along the seam only)
    {"op": "refit"}                  (resolve the scenery of the edited levels)
    {"op": "paint", "layer": "Collision", "value": 1, "rect": [x, y, w, h]}   (0 erases)
    {"op": "set_room", "fields": {"music_track": "doves_of_the_commons", "darkness": 25}}  (the room's own fields)
    {"op": "move_local_card", "id": "cloud-0@1", "dx": 40, "dy": 0}  (one copy in this room)
    {"op": "move_card", "id": "cloud-0", "dx": 40, "dy": 0, "dz": -100} (room units; dz toward the camera)
    {"op": "set_card", "id": "cloud-0", "changes": {"scale": 2.0}}      (any Scene Composer `set` field)
    {"op": "add_card", "id": "bush-9", "target": "fantasy_bush", "room_px": [x, y], "z": 0}   (a new card of the recipe;
     `kind` is accepted for `target`, and without `id` it is named `<art>-<n>`)
    {"op": "copy_card", "id": "bush-9", "new_id": "bush-10", "dx": 40}   (as `move_card` counts; its size, mirror and
     tint too, and its offset in this room)
    {"op": "move_point", "iid": "KinematicPath-3", "index": 1, "dx": 64}   (one point of the route of a platform)
    {"op": "add_point", "iid": "KinematicPath-3", "after": 1, "dx": 64, "dy": 0}   (a new point of a path, from the point before it)
    {"op": "drop_point", "iid": "KinematicPath-3", "index": 1}
    `"local": true` on `add_card` and `copy_card`: a card of this room alone, where it is put, and not of the recipe
    {"op": "copy_prop", "iid": "Prop-12", "dx": 40, "dy": 0}   (all its fields but `id`)
    {"op": "remove_card", "id": "bush-9"}                                 (from the recipe: every room it dresses)
    {"op": "hide_card", "id": "bush-9"}     (this room only: its row's `exclude_ids`; the recipe is untouched;
     "at": [x, y], its middle, says which one in a room of several levels)
    {"op": "show_card", "id": "bush-9"}     (undo a hide_card)
    {"op": "backdrop", "sky_depth": 2600, "sky_center_y": 200}           (the room's backdrop row)
    {"op": "annotate", "kind": "fantasy_grave_niche", "why": "masonry niche"}   (its straight edges are its own shape, not a cut)

Each edit goes to its owner (`room_owners`): a prop, entity or cell to the
room's LDtk world, and, when a generator owns the room, also to its overrides
(`room_overrides`), which its regeneration keeps; a
card to the room's Scene Composer recipe, the backdrop to its
`room_scenery.json` row, an annotation to `art_edges.json`. A recipe
edit re-dresses every room the recipe dresses (the report names them), so no
room is left stale. Every output is prepared in a staging copy first; the
report lists each file that would change and why; `apply` writes them only
when all were prepared, keeps the old bytes for `undo`, and records the
revision.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import re
import shutil
import sys
import time
from contextlib import ExitStack
from pathlib import Path

from . import areas, room_model, scenery, scenery_edges, scenery_view
from .ldtk import io, scenery_file
from .ldtk.locate import find_world
from .ldtk.paths import default_worlds_dir
from .ldtk.transaction import edit_lock

def load_ops(value) -> list[dict]:
    """`--ops`: a JSON file's path, or the JSON itself; one operation or a list."""
    text = str(value).strip()
    if not text.startswith(("[", "{")):
        path = Path(text)
        if not path.is_file():
            raise SystemExit(f"--ops {text!r}: no such file; give a JSON file's path or the JSON itself")
        text = path.read_text()
    try:
        ops = json.loads(text)
    except json.JSONDecodeError as error:
        raise SystemExit(f"--ops is not valid JSON ({error.msg} at line {error.lineno}, column {error.colno}): "
                         f"give one operation object or a list of them, and nothing else") from None
    ops = [ops] if isinstance(ops, dict) else ops
    if not isinstance(ops, list) or not all(isinstance(op, dict) and "op" in op for op in ops):
        raise SystemExit('--ops holds operations: objects with an "op" key (see the list in --help)')
    return ops


def resolve_targets(level: dict, ops: list[dict]) -> list[dict]:
    """Give each prop or entity operation that names its target by `kind` or
    `name` (and no `iid`) the iid of the one entity that answers to it."""
    entities = [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []
                if e.get("__identifier") != "SceneryCard"]
    out = []
    for op in ops:
        if op.get("op") in ("move_prop", "move_point", "add_point", "drop_point", "copy_prop", "set_prop", "remove_prop", "move_exit") and op.get("iid") and not any(
                e["iid"] == op["iid"] for e in entities):
            # Not an iid of this room: perhaps the entity's `id` field (the id
            # the game knows a placement by), a kind or a name.
            by_id = [e for e in entities if any(fi.get("__identifier") == "id" and fi.get("__value") == op["iid"]
                                                for fi in e.get("fieldInstances") or [])]
            if len(by_id) == 1:
                op = {**op, "iid": by_id[0]["iid"]}
            else:
                op = {**{k: v for k, v in op.items() if k != "iid"}, "kind": op["iid"]}
        if op.get("op") in ("move_prop", "move_point", "add_point", "drop_point", "copy_prop", "set_prop", "remove_prop", "move_exit") and not op.get("iid"):
            want = {k: op[k] for k in ("kind", "name", "id") if k in op}
            if not want:
                raise SystemExit(f"{op['op']} needs `iid`, or `kind`, `name` or `id` naming one entity")
            def fields(e):
                return {fi["__identifier"]: fi.get("__value") for fi in e.get("fieldInstances") or []}

            def answers(e, k, v):
                f = fields(e)
                # A name is the entity's `name` field or its `id` (a door's,
                # an exit's: the id the game knows it by).
                return (f.get(k) == v or (k == "kind" and e["__identifier"] == v)
                        or (k in ("name", "id") and v in (f.get("name"), f.get("id"))))
            hits = [e for e in entities if all(answers(e, k, v) for k, v in want.items())]
            if len(hits) != 1:
                names = sorted({str(fields(e).get("kind") or e["__identifier"]) for e in entities})[:40]
                raise SystemExit(f"{op['op']} {want}: {len(hits)} entities match; give its iid (`room show`). Kinds here: {', '.join(names)}")
            op = {**{k: v for k, v in op.items() if k not in want}, "iid": hits[0]["iid"]}
        out.append(op)
    return out


def operations_help() -> str:
    """The operation list of this module's docstring: what `--help` of every
    command that takes operations prints."""
    text = __doc__.split("The web editor and agents send the same operations", 1)[1]
    return "Operations" + text.split("\n\nEach edit goes", 1)[0]


REPO = Path(__file__).resolve().parents[3]
STATE = REPO / ".agent" / "dressing"
ANNOTATIONS = scenery_edges.ART_EDGES
#: Gameplay cues a foreground card must not cover.
CUES = {"LoadingZone", "NpcSpawn", "ChestSpawn", "Switch", "PickupSpawn", "GroundItem", "ShrineSpawn",
        "LockWall", "BossSpawn", "EnemySpawn", "PlayerStart"}
#: The gameplay view the cue check samples (room units; the audit's measured height).
VIEW_HEIGHT = 368.0
VIEW_ASPECT = 16 / 9
LENS_EYE = VIEW_HEIGHT / (2 * 0.19438030913771848)  # tan(11 degrees)
COVERED = 0.6


def _rel(path: Path) -> str:
    return str(path.resolve().relative_to(REPO))


class Stage:
    """Copies of the files an edit touches, edited in place of the real ones."""

    def __init__(self):
        self.root = STATE / "stage" / f"{time.time_ns()}-{os.getpid()}"
        self.inputs = {}
        self.files: dict[Path, Path] = {}  # real -> staged
        self.before: dict[Path, bytes | None] = {}  # real -> what it held when it was taken

    def watch(self, path):
        path = path.resolve()
        if path not in self.inputs:
            self.inputs[path] = _version(path)

    def revision(self):
        return hashlib.sha256(repr(sorted(self.inputs.items())).encode()).hexdigest()

    def take(self, real: Path) -> Path:
        self.watch(real)
        real = real.resolve()
        if real not in self.files:
            staged = self.root / _rel(real)
            staged.parent.mkdir(parents=True, exist_ok=True)
            self.before[real] = real.read_bytes() if real.is_file() else None
            if self.before[real] is not None:
                staged.write_bytes(self.before[real])
                shutil.copystat(real, staged)
            self.files[real] = staged
        return self.files[real]

    def now(self, real: Path) -> Path:
        """Where `real` is as this edit has it: its staged copy, or itself."""
        return self.files.get(real.resolve(), real)

    def refuse_a_changed_file(self, reals) -> None:
        """An LDtk save or another edit that landed since a file was taken is
        not in the staged copy: writing the copy would drop it."""
        late = [_rel(real) for real in reals if (real.read_bytes() if real.is_file() else None) != self.before[real]]
        late.extend(str(path) for path, stamp in self.inputs.items() if _version(path) != stamp)
        if late:
            raise SystemExit(f"nothing was written: {', '.join(late)} changed while this edit was prepared; make the edit again")

    def changed(self) -> list[tuple[Path, Path]]:
        out = []
        for real, staged in self.files.items():
            old = self.before[real]
            new = staged.read_bytes() if staged.is_file() else None
            if old != new:
                out.append((real, staged))
        return out


def _table() -> tuple[dict, list[dict]]:
    doc = json.loads(scenery.TABLE.read_text())
    return doc, doc["rooms"]


def _level(project: dict, room: str) -> dict:
    return next(level for level in project["levels"] if level["identifier"] == room)


def _cards(level: dict) -> dict[str, dict]:
    return {e["iid"]: scenery_file.compact(e) for li in level.get("layerInstances") or []
            for e in li.get("entityInstances") or [] if e.get("__identifier") == "SceneryCard"}


def _props(level: dict) -> dict[str, dict]:
    return {e["iid"]: {"kind": e["__identifier"], "px": list(e["px"])} for li in level.get("layerInstances") or []
            for e in li.get("entityInstances") or [] if e.get("__identifier") != "SceneryCard"}


_ART: dict = {}


def _art() -> dict:
    """The published art's measures (`scenery.readers`), built once per
    process: a long-lived editor process re-dresses room after room without
    measuring the art again."""
    if not _ART:
        _ART.update(scenery.readers())
    return _ART


def _write_table(path: Path, doc: dict) -> None:
    """Write `room_scenery.json`. A room that did not change keeps its text, so
    the difference of an edit is the edit."""
    text = path.read_text()
    old = json.loads(text)
    decoder = json.JSONDecoder()
    at = text.index("[", re.search(r'^ "rooms":', text, re.M).end()) + 1
    head, spans = text[:at], []
    for _ in old["rooms"]:
        start = re.compile(r"[\s,]*").match(text, at).end()
        _, at = decoder.raw_decode(text, start)
        spans.append((start, at))
    if {k: v for k, v in old.items() if k != "rooms"} != {k: v for k, v in doc.items() if k != "rooms"} or len(old["rooms"]) != len(doc["rooms"]):
        raise SystemExit("An edit of a room changes only its own row")
    out = [text[a:b] if was == now else json.dumps(now, indent=1, ensure_ascii=False, allow_nan=False).replace("\n", "\n  ")
           for (a, b), was, now in zip(spans, old["rooms"], doc["rooms"])]
    gap = text[len(head):spans[0][0]]
    path.write_text(head + gap + ("," + gap).join(out) + text[at:])


def _move_copies(row, level, entities, moves, stage):
    """Account for the displacement from the fit before adding a manual offset."""
    old = {c["fields"]["id"]: c for c in _cards(level).values()}
    resolved = {e["fields"]["id"]: e for e in entities}
    path = stage.take(scenery.TABLE)
    doc = json.loads(path.read_text())
    target = next(r for r in doc["rooms"] if r["room"] == row["room"])
    offsets = target.setdefault("card_offsets", {})
    for key, move in moves.items():
        if key not in old or key not in resolved:
            raise SystemExit(f"{row['room']}: card {key!r} is missing from the saved or fitted room. Review the fit first.")
        saved, now = old[key], resolved[key]
        box = saved["fields"].get("box")
        xy = [float(v) for v in box.split(",")[:2]] if box else saved["px"]
        before = [*xy, saved["fields"].get("depth", 0)]
        fitted = [*now["px"], now["fields"].get("depth", 0)]
        shift = [round(a + float(move.get(axis, 0)) - b, 3) for a, b, axis in zip(before, fitted, ("dx", "dy", "dz"))]
        scenery.shift_card(now, shift)
        total = [round(a + b, 3) for a, b in zip(offsets.get(key, [0, 0, 0]), shift)]
        if any(total):
            offsets[key] = total
        else:
            offsets.pop(key, None)
    if not offsets:
        target.pop("card_offsets")
    if target.get("card_offsets") != row.get("card_offsets"):
        _write_table(path, doc)


def redress(row: dict, project: dict, scenes: Path, recipes: dict, *, moves=None, stage=None, own_sky=False) -> str:
    """`scenery apply` for one room, on an already loaded project, with the
    recipe read from `scenes`; updates `recipes` (the backdrop file's rows),
    but not with `own_sky`: the sky then stays as it is."""
    level = _level(project, row["room"])
    room_size = (level["pxWid"], level["pxHei"])
    row, entities, _left_out = scenery.compose(row, project, _art(), scenes=scenes)
    if moves:
        _move_copies(row, level, entities, moves, stage)
    note = scenery.apply(row, entities, project)
    recipe = scenery.backdrop_recipe(row, entities, room_size)
    if own_sky:
        return note + _keep_sky(row, entities, recipe, recipes.get(scenery.backdrop_name(row)), stage)
    recipes.pop(scenery.backdrop_name(row), None)
    if recipe:
        recipes[scenery.backdrop_name(row)] = recipe
    return note


def _keep_sky(row: dict, entities: list[dict], recipe, saved, stage) -> str:
    """The sky of a room is a file of the content library, in another repository
    than the room, and its depth comes from the deepest card. An edit of the room
    alone keeps the sky: where the depth would change, the row states the depth
    that the room has. Returns what is left to say."""
    if recipe == saved:
        return ""
    sky = ((saved or {}).get("spatial") or {}).get("sky") or {}
    wanted = ((recipe or {}).get("spatial") or {}).get("sky")
    depth = sky.get("depth")
    if not wanted or depth is None or {**recipe, "spatial": 0} != {**saved, "spatial": 0}:
        return f"; its sky is out of date: scripts/regen/scenery.sh apply --room {row['room']}"
    deepest = max([0.0] + [-float(e["fields"]["depth"]) for e in entities])
    if deepest >= depth:
        raise SystemExit(f"{row['room']}: a card at depth {deepest:g} is behind the sky, which is at {depth:g}. Keep it nearer.")
    if stage is None:
        return ""
    path = stage.take(scenery.TABLE)
    doc = json.loads(path.read_text())
    target = next(r for r in doc["rooms"] if r["room"] == row["room"])
    if "backdrop" in target and target["backdrop"].get("sky_depth") != depth:
        target["backdrop"]["sky_depth"] = depth
        _write_table(path, doc)
    return ""


def _write_backdrops(path: Path, recipes: dict, order: list[str]) -> None:
    lines = ['{', '  "backdrops": {']
    items = [(name, recipes[name]) for name in order if name in recipes]
    for n, (name, recipe) in enumerate(items):
        lines.append(f'    "{name}": ' + json.dumps(recipe) + ("," if n + 1 < len(items) else ""))
    lines += ['  }', '}']
    path.write_text("\n".join(lines) + "\n")


#: Edits of a card that only this room has.
LOCAL_OPS = {"add_card", "copy_card", "move_card", "set_card", "remove_card", "hide_card"}


def _stage_own_cards(room: str, level: dict, ops: list[dict], stage: "Stage", lines: list[str], touched: set[str]) -> list[dict]:
    """Stage the edits of the cards that this room has alone (`own_cards` of
    its row). Returns the other operations.

    `add_card` and `copy_card` with `"local": true` make one. The recipe and
    the other rooms that it dresses do not change. A copy is of the card as it
    stands in the room, so it looks the same."""
    rows = json.loads(stage.now(scenery.TABLE).read_text())["rooms"]
    row = next((r for r in rows if r["room"] == room), None)
    own = {card["fields"]["id"] for card in (row or {}).get("own_cards", ())}

    def is_own(op):
        return op["op"] in LOCAL_OPS and (bool(op.get("local")) or str(op.get("id")) in own)

    local = [op for op in ops if is_own(op)]
    if not local:
        return ops
    if row is None:
        raise SystemExit(f"{room} has no scenery recipe, so it takes no cards. Add a prop.")
    path = stage.take(scenery.TABLE)
    doc = json.loads(path.read_text())
    target = next(r for r in doc["rooms"] if r["room"] == room)
    cards = target.setdefault("own_cards", [])
    placed = {card["fields"]["id"]: card for card in _cards(level).values()}
    for op in local:
        name = str(op["id"])
        new = name if op["op"] == "add_card" else str(op.get("new_id") or "")
        if op["op"] in ("add_card", "copy_card") and (not new or "@" in new or new in placed or any(c["fields"]["id"] == new for c in cards)):
            raise SystemExit(f"{op['op']}: {room} needs an ID that it does not have, without `@`, not {new!r}")
        if op["op"] == "add_card":
            size = op.get("size") or _art()["sizes"](op["target"])
            if not size:
                raise SystemExit(f"{op['target']} has no size in the composer registry. Add it as a prop.")
            x, y = op["room_px"]
            cards.append({"px": [round(x - size[0] / 2, 3), round(y - size[1], 3)], "size": [round(v, 3) for v in size],
                          "fields": {"id": new, "kind": op["target"], "plane": "xy", "depth": round(float(op.get("z", 0)), 3), "paint": 0,
                                     **(op.get("fields") or {})}})
            lines.append(f"card {new}: added to {room} alone")
        elif op["op"] == "copy_card":
            card = placed.get(name)
            if card is None:
                raise SystemExit(f"{room} has no card {name!r}")
            fields = dict(card["fields"], id=new)
            box = fields.pop("box", None)
            box = [float(v) for v in box.split(",")] if box else [*card["px"], *card["size"]]
            entity = {"px": box[:2], "size": box[2:], "fields": fields}
            scenery.shift_card(entity, [float(op.get(key, 0)) for key in ("dx", "dy", "dz")])
            cards.append(entity)
            lines.append(f"card {new}: a copy of {name} in {room} alone")
        elif op["op"] in ("remove_card", "hide_card"):
            cards[:] = [card for card in cards if card["fields"]["id"] != name]
            target.get("card_offsets", {}).pop(name, None)
            lines.append(f"card {name}: removed from {room}, which alone had it")
        elif op["op"] == "move_card":
            scenery.shift_card(next(c for c in cards if c["fields"]["id"] == name), [float(op.get(key, 0)) for key in ("dx", "dy", "dz")])
            lines.append(f"card {name}: moved in {room}")
        else:
            raise SystemExit(f"{name} is a card of {room} alone. Remove it and add another.")
        touched.add(new or name)
    for key in ("own_cards", "card_offsets"):
        if not target.get(key, True):
            del target[key]
    _write_table(path, doc)
    return [op for op in ops if not is_own(op)]


def _stage_recipe_ops(room: str, row: dict | None, rows: list[dict], ops: list[dict], card_ops: list[dict],
                      stage: "Stage", lines: list[str], touched_cards: set[str], cards_here: set[str]) -> tuple[list[dict], Path]:
    """Stage the recipe, backdrop-row and annotation edits of `ops`; return the
    rooms to re-dress (every room the recipe dresses) and the staged scenes."""
    # The recipe: one Scene Composer edit for every card op.
    rooms_to_dress: list[dict] = []
    scenes = stage.root / "scenes"
    if card_ops or any(op["op"] in ROW_OPS for op in ops):
        if row is None:
            raise SystemExit(f"{room} has no Scene Composer recipe row: its cards are its generator's")
        scenes.mkdir(parents=True, exist_ok=True)
        for r in rows:
            if r["recipe"] == row["recipe"]:
                rooms_to_dress.append(r)
        recipe_real = scenery.SCENES / f"{row['recipe']}.json"
        recipe_staged = stage.take(recipe_real)
        shutil.copy2(recipe_staged, scenes / recipe_real.name)
    if card_ops:
        editor = REPO / "tools" / "ambition_editor"
        if str(editor) not in sys.path:
            sys.path.insert(0, str(editor))
        from asset_index import scene_authoring

        doc = json.loads(recipe_staged.read_text())
        by_id = {c["id"]: c for c in doc.get("cards") or []}
        translated = []
        for op in card_ops:
            if op["op"] == "add_card":
                # `kind` is accepted for `target` (the art), as props name
                # theirs; a card with no `id` gets the next free `<art>-<n>`.
                op = dict(op)
                if "target" not in op and "kind" in op:
                    op["target"] = op.pop("kind")
                for need in ("target", "room_px"):
                    if need not in op:
                        raise SystemExit(f"add_card needs `{need}`: {json.dumps(op)}")
                if not op.get("id"):
                    n = 1
                    while f"{op['target']}-{n}" in by_id:
                        n += 1
                    op["id"] = f"{op['target']}-{n}"
                    by_id[op["id"]] = {}
            elif "id" not in op:
                raise SystemExit(f"{op['op']} needs the card's `id`: {json.dumps(op)}")
            card_id = str(op["id"]).split("@")[0]
            if op["op"] == "add_card":
                # `room_px`: where in the room, at the recipe's room plane.
                ox, oy = row.get("origin") or (0, 0)
                x, y = op["room_px"]
                pos = [x - ox, oy - y, float(op.get("z", 0))]
                translated.append({"op": "place", "id": card_id, "target": op["target"], "pos": pos,
                                   **{k: v for k, v in (op.get("changes") or {}).items()}})
                lines.append(f"card {card_id}: added ({op['target']}) at room {op['room_px']} in recipe {row['recipe']}")
                touched_cards.add(card_id)
                continue
            if card_id not in by_id:
                raise SystemExit(f"recipe {row['recipe']} has no card {card_id!r}")
            if op["op"] == "copy_card":
                new = str(op.get("new_id") or "")
                if not new or new in by_id or "@" in new:
                    raise SystemExit(f"copy_card needs a `new_id` that recipe {row['recipe']} does not have, not {new!r}")
                card = by_id[new] = copy.deepcopy(by_id[card_id])
                x, y, z = card["pos"]
                card.update(id=new, pos=[x + float(op.get("dx", 0)), y - float(op.get("dy", 0)), z + float(op.get("dz", 0))])
                # `place` finds what comes from the art again.
                translated.append({"op": "place", **{k: v for k, v in card.items() if k not in ("module", "category", "image")}})
                offset = (row.get("card_offsets") or {}).get(str(op["id"]))
                if offset:
                    staged_table = stage.take(scenery.TABLE)
                    table = json.loads(staged_table.read_text())
                    target = next(r for r in table["rooms"] if r["room"] == room)
                    target["card_offsets"][new] = offset
                    staged_table.write_text(json.dumps(table, indent=1, ensure_ascii=False) + "\n")
                    row["card_offsets"][new] = offset
                lines.append(f"card {new}: a copy of {card_id} in recipe {row['recipe']}")
                touched_cards.add(new)
                continue
            if op["op"] == "remove_card":
                translated.append({"op": "remove", "id": card_id})
                lines.append(f"card {card_id}: removed from recipe {row['recipe']}")
            elif op["op"] == "move_card":
                x, y, z = by_id[card_id]["pos"]
                pos = [x + float(op.get("dx", 0)), y - float(op.get("dy", 0)), z + float(op.get("dz", 0))]
                translated.append({"op": "set", "id": card_id, "changes": {"pos": pos}})
                lines.append(f"card {card_id}: moved dx={op.get('dx', 0)} dy={op.get('dy', 0)} dz={op.get('dz', 0)} in recipe {row['recipe']}")
            else:
                translated.append({"op": "set", "id": card_id, "changes": op["changes"]})
            touched_cards.add(card_id)
        doc = scene_authoring.edit(REPO, doc, translated)["document"]
        recipe_staged.write_text(json.dumps(doc, indent=2, allow_nan=False) + "\n")
        shutil.copy2(recipe_staged, scenes / recipe_real.name)
        reach = len(rooms_to_dress)
        lines.append(f"recipe {row['recipe']}: {len(translated)} card edit(s)"
                     + (f"; the recipe dresses {reach} rooms, all re-dressed: {', '.join(r['room'] for r in rooms_to_dress)}" if reach > 1 else ""))

    for op in ops:
        if op["op"] in ("hide_card", "show_card"):
            # A card this room alone goes without: its row's `exclude_ids`.
            # The recipe dresses other rooms, which keep the card.
            card_id = str(op["id"]).split("@")[0]
            staged_table = stage.take(scenery.TABLE)
            doc = json.loads(staged_table.read_text())
            target = next(r for r in doc["rooms"] if r["room"] == room)
            key = "exclude_ids"
            if card_id not in {c["id"] for c in json.loads(recipe_staged.read_text()).get("cards") or []}:
                key = "hidden_cards"
                if card_id not in cards_here and card_id not in target.get(key, ()):
                    raise SystemExit(f"{room} has no card {card_id!r}")
            hidden = list(target.get(key) or [])
            if op["op"] == "hide_card" and card_id not in hidden:
                hidden.append(card_id)
            elif op["op"] == "show_card" and card_id in hidden:
                hidden.remove(card_id)
            if hidden:
                target[key] = hidden
            else:
                target.pop(key, None)
            _write_table(staged_table, doc)
            rows_by_room = {r["room"]: r for r in doc["rooms"]}
            # Only this room is re-dressed unless a recipe edit reaches more.
            rooms_to_dress = [rows_by_room[r["room"]] for r in rooms_to_dress] if card_ops else [target]
            row = target
            touched_cards.add(card_id)
            lines.append(f"card {card_id}: {'hidden in' if op['op'] == 'hide_card' else 'shown again in'} {room} only "
                         f"(row {key}; recipe {row['recipe']} unchanged)")
        elif op["op"] == "backdrop":
            staged_table = stage.take(scenery.TABLE)
            doc = json.loads(staged_table.read_text())
            target = next(r for r in doc["rooms"] if r["room"] == room)
            if "haze_scale" in op:
                scale = float(op["haze_scale"])
                if not 0 <= scale <= 4:
                    raise SystemExit("Use a haze scale from 0 to 4")
                target["haze_scale"] = scale
            backdrop = target.get("backdrop", {})
            for key in ("sky_depth", "sky_center_y", "base"):
                if key in op:
                    target.setdefault("backdrop", backdrop)[key] = op[key]
            _write_table(staged_table, doc)
            row = target
            rows_by_room = {r["room"]: r for r in doc["rooms"]}
            rooms_to_dress = [rows_by_room[r["room"]] for r in rooms_to_dress] if card_ops else [target]
            lines.append(f"backdrop row {room}: " + ", ".join(f"{k}={op[k]}" for k in ("sky_depth", "sky_center_y", "base", "haze_scale") if k in op))
        elif op["op"] == "annotate":
            staged = stage.take(ANNOTATIONS)
            doc = json.loads(staged.read_text())
            doc["finished"][op["kind"]] = op["why"]
            doc["finished"] = dict(sorted(doc["finished"].items()))
            staged.write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n")
            lines.append(f"annotation {op['kind']}: {op['why']}")

    return rooms_to_dress, scenes


def _stage_content(stage, ops, lines):
    """Keep the selected conversation, routine or waves in the room revision."""
    layout = []
    for op in ops:
        if op["op"] != "edit_content":
            layout.append(op)
            continue
        editor = Path(__file__).resolve().parents[3] / "tools/ambition_editor"
        if str(editor) not in sys.path:
            sys.path.insert(0, str(editor))
        from asset_index.room_content import stage_edits
        try:
            lines.append(stage_edits(REPO, stage, op))
        except (KeyError, TypeError, ValueError) as error:
            raise SystemExit(f"Content edit failed. {error}") from None
    return layout


def _version(path):
    try:
        st = path.stat()
        return st.st_mtime_ns, st.st_size, st.st_ino
    except FileNotFoundError:
        return None


def _scene_inputs(stage, row, rows):
    """Include the recipes of adjacent compositions and extra layers."""
    def visit(value):
        if isinstance(value, dict):
            if value.get("recipe"):
                stage.watch(scenery.SCENES / f"{value['recipe']}.json")
            for child in value.values():
                visit(child)
        elif isinstance(value, list):
            for child in value:
                visit(child)
    visit(row)
    for area in [row, *row.get("areas", [])]:
        for join in area.get("joins", []):
            visit(next((r for r in rows if r["room"] == join["room"]), {}))


def _fit_state(level, recipes, row):
    return {
        "card": {c["fields"]["id"]: c for c in _cards(level).values()},
        "backdrop": {"recipe": recipes.get(scenery.backdrop_name(row))},
        "field": {f["__identifier"]: f.get("__value") for f in level.get("fieldInstances") or []},
        "entity": _props(level),
    }


def _fit_delta(old, new):
    changes = []
    for kind, before in old.items():
        after = new[kind]
        for key in sorted(before.keys() | after.keys()):
            if key not in before:
                changes.append(f"+ {kind} {key}")
            elif key not in after:
                changes.append(f"- {kind} {key}")
            elif before[key] != after[key]:
                detail = ""
                if kind == "card":
                    a, b = before[key], after[key]
                    names = [k for k in a.keys() | b.keys() if k != "fields" and a.get(k) != b.get(k)]
                    names.extend(k for k in a["fields"].keys() | b["fields"].keys() if a["fields"].get(k) != b["fields"].get(k))
                    detail = " " + ", ".join(sorted(names))
                changes.append(f"~ {kind} {key}{detail}")
    return changes


def prepare(room: str, ops: list[dict]) -> dict:
    """Keep a private candidate for the CLI pictures and optional publication."""
    with LOCK:
        return _plan(room, ops, pictures=True)


def editor_revision(room, stage=None):
    """Identify the room sources that supplied a selection and the head of Undo."""
    from . import generated_record, room_overrides
    inputs = Stage()
    world = areas.world_of(room).resolve()
    for path in (world, scenery_file.path_for(world), room_overrides.path_for(world),
                 generated_record.record_path(world), scenery.TABLE, scenery.BACKDROPS,
                 _history(room) / "current"):
        inputs.watch(path)
    levels = {lv["identifier"] for lv in areas.levels_in(room_model.project(world), room)}
    rows = _table()[1]
    for row in rows:
        if row["room"] in levels:
            _scene_inputs(inputs, row, rows)
    if stage is not None:
        stage.inputs.update(inputs.inputs)
    return inputs.revision()


def _check_source(room, source, stage=None):
    if source and source != editor_revision(room, stage):
        raise SystemExit("Another program changed the map. It is read again, and your changes stay. Look at the room, then save again.")


def review(room, ops):
    with LOCK:
        report = _plan(room, ops, review=True)
        stage = report["stage"]
        try:
            stage.refuse_a_changed_file(stage.files)
            return dict(room=room, base=stage.revision(), edits=report["lines"], fit=report["fit"],
                        concerns=report["concerns"], files=[_rel(real) for real, _ in stage.changed()])
        finally:
            shutil.rmtree(stage.root, ignore_errors=True)


def _pair_in(project: dict, area: str, op: dict) -> tuple[str, dict]:
    """The level of `area` that has the pair of an exit, and its move there."""
    levels = areas.levels_in(project, area)
    if not levels:
        raise SystemExit(f"move_exit: no room {area!r} holds its pair")
    # An exit stays in its level: it moves along the seam of the room.
    for level in levels:
        try:
            [named] = resolve_targets(level, [op])
        except SystemExit:
            continue
        return level["identifier"], named
    raise SystemExit(f"move_exit: {area} has no zone {op.get('id')!r}")


def _expand_exits(level: dict, room: str, ops: list[dict], lines: list[str]) -> tuple[list[dict], list[tuple[str, dict]]]:
    """An exit moves with its pair: each `move_exit` becomes a `move_prop` of
    this room's zone, along its seam only (a left or right exit moves up and
    down), and a `move_prop` of the pair's zone in the room it names. Both
    `prepare` and `fast_apply` (the editors' path) expand them here."""
    pairs: list[tuple[str, dict]] = []
    expanded = []
    for op in ops:
        if op["op"] != "move_exit":
            expanded.append(op)
            continue
        zone = next((e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []
                     if e["iid"] == op["iid"]), None)
        if zone is None or zone.get("__identifier") != "LoadingZone":
            raise SystemExit(f"move_exit: {op['iid']} is not a LoadingZone of {room}")
        fields = {f["__identifier"]: f.get("__value") for f in zone.get("fieldInstances") or []}
        vertical_seam = zone["height"] > zone["width"]
        dx, dy = (0, int(op.get("dy", 0))) if vertical_seam else (int(op.get("dx", 0)), 0)
        expanded.append({"op": "move_prop", "iid": op["iid"], "dx": dx, "dy": dy})
        if fields.get("target_room") and fields.get("target_zone"):
            pairs.append((fields["target_room"], {"op": "move_prop", "id": fields["target_zone"], "dx": dx, "dy": dy}))
        else:
            lines.append(f"move_exit {op['iid']}: it names no pair; moved alone")
    return expanded, pairs


SOUND_SOURCE = dict(identifier="SoundSource", width=24, height=24, color="#45C6BD",
                    docs="A loop at the center of the box. Distances use room pixels.",
                    fields=[dict(name="cue", type="String"), dict(name="full", type="Float", default=96.0),
                            dict(name="silent", type="Float", default=640.0), dict(name="gain", type="Float", default=1.0)])


def _sound_source(project, fields):
    from .edit.defs import build_entity_def
    from .ldtk.query import find_entity_def
    import math

    if not isinstance(fields.get("cue"), str) or not fields["cue"].strip():
        raise SystemExit("SoundSource needs a cue")
    full, silent, gain = (fields.get(k, default) for k, default in (("full", 96), ("silent", 640), ("gain", 1)))
    if (not all(type(v) in (int, float) and math.isfinite(v) for v in (full, silent, gain))
            or not 0 <= full < silent <= 3.4e38 or not 0 <= gain <= 1):
        raise SystemExit("SoundSource needs 0 <= full < silent and gain from 0 to 1")
    if not find_entity_def(project, "SoundSource"):
        project["defs"]["entities"].append(build_entity_def(SOUND_SOURCE, project))


LAYOUT_OPS = {"move_prop", "copy_prop", "set_prop", "remove_prop", "add_prop", "paint", "set_room"}
CARD_OPS = {"move_card", "copy_card", "set_card", "add_card", "remove_card"}
#: Edits of the room's own `room_scenery.json` row.
ROW_OPS = {"backdrop", "hide_card", "show_card"}


def _usual_size(project: dict, entity: dict) -> list[int]:
    """The size to give a new entity that names none: the size most
    placements of its kind (a prop's `kind`, a character's `character_id`)
    have in the world, else a body's size for a character, else 32 x 32."""
    fields = entity.get("fields") or {}
    key = ("kind", fields.get("kind")) if fields.get("kind") else (("character_id", fields.get("character_id"))
                                                                   if fields.get("character_id") else None)
    sizes: dict[tuple, int] = {}
    if key:
        for level in project.get("levels") or []:
            for layer in level.get("layerInstances") or []:
                for e in layer.get("entityInstances") or []:
                    if e.get("__identifier") != entity.get("type"):
                        continue
                    if any(f.get("__identifier") == key[0] and f.get("__value") == key[1] for f in e.get("fieldInstances") or []):
                        size = (e.get("width"), e.get("height"))
                        sizes[size] = sizes.get(size, 0) + 1
    if sizes:
        return list(max(sizes, key=sizes.get))
    if entity.get("type") == "Prop" and fields.get("kind"):
        # The first of its kind in this world: as large as it is drawn.
        natural = _art()["sizes"](fields["kind"])
        if natural:
            return [round(v) for v in natural]
    return [32, 48] if entity.get("type") == "NpcSpawn" else [32, 32]


def size_of_new(room: str, sort: str, what: str) -> dict:
    """The size that `what` takes when an editor adds it to `room`: `{"size":
    [w, h]}`, or `{"why": ...}` when the room cannot have it."""
    from . import areas

    with LOCK:
        project = _working(areas.world_of(room))[0]
        if sort == "card":
            levels = {level["identifier"] for level in areas.levels_in(project, room)}
            if not any(row["room"] in levels and row.get("recipe") for row in json.loads(scenery.TABLE.read_text())["rooms"]):
                return {"why": f"{room} has no Scene Composer recipe, so it takes no cards. Add a prop."}
            size = _art()["sizes"](what)
            return {"size": list(size)} if size else {"why": f"{what} has no size in the composer registry. Add it as a prop."}
        kind, field = ("NpcSpawn", "character_id") if sort == "character" else ("Prop", "kind")
        return {"size": _usual_size(project, {"type": kind, "fields": {field: what}})}


def _doors_inside(level: dict, at: list[int], w: int, h: int, slack: int = 8) -> list[dict]:
    """The Door zones of `level` wholly inside the box at `at`, `w` by `h`
    (within `slack` px): a building's doors, which move when it moves."""
    x0, y0, x1, y1 = at[0] - slack, at[1] - slack, at[0] + w + slack, at[1] + h + slack
    doors = []
    for layer in level.get("layerInstances") or []:
        for e in layer.get("entityInstances") or []:
            if e["__identifier"] != "LoadingZone":
                continue
            fields = {f["__identifier"]: f.get("__value") for f in e.get("fieldInstances") or []}
            if fields.get("activation") == "Door" and x0 <= e["px"][0] and e["px"][0] + e["width"] <= x1 \
                    and y0 <= e["px"][1] and e["px"][1] + e["height"] <= y1:
                doors.append(e)
    return doors


def _layout(room: str, world: Path, project: dict, ops: list[dict], stage: Stage, touched: set[str]) -> list[str]:
    """Props, entities and cells: edited in the world, and, in a room its
    generator owns, recorded as overrides the generator keeps
    (`room_overrides`), with the room's record moved to the result so the
    edit does not read as a hand edit."""
    from . import generated_record, platform_routes, room_overrides
    from .edit.entity_edit import move_entity

    level = _level(project, room)
    status, generator = generated_record.owner_in(world, level, project)
    keeps = status == "generated" and bool(generator)
    overrides = room_overrides.load(world, stage.now(room_overrides.path_for(world))).get(room, [])
    lines: list[str] = []
    moved: dict[str, tuple[int, int]] = {}
    # A room's own fields: one override per field.
    ops = [single for op in ops for single in (
        [{"op": "set_room_field", "name": k, "value": v} for k, v in (op.get("fields") or {}).items()]
        if op["op"] == "set_room" else [op])]
    for op in ops:
        kind = op["op"]
        if kind == "copy_prop":
            hit = room_overrides.find(level, {"iid": op["iid"]})
            if hit is None:
                raise SystemExit(f"{room} has no entity {op['iid']!r}; list them with `room owners --level {room}`")
            source = hit[1]
            fields = {f["__identifier"]: copy.deepcopy(f["__value"]) for f in source["fieldInstances"]
                      if f["__identifier"] != "id" and f.get("__value") is not None}
            fields.update(platform_routes.shifted_fields(source["__identifier"], fields, int(op.get("dx", 0)), int(op.get("dy", 0))))
            kind, op = "add_prop", {"op": "add_prop", "entity": {
                "type": source["__identifier"], "size": [source["width"], source["height"]],
                "px": [source["px"][0] + int(op.get("dx", 0)), source["px"][1] + int(op.get("dy", 0))],
                "fields": fields}}
        if kind == "set_room_field":
            edit = {"op": "field", "name": op["name"], "value": op["value"]}
        elif kind == "paint":
            from .edit.intgrid import find_intgrid_layer, value_names
            layer_id = op.get("layer", "Collision")
            layer = find_intgrid_layer(level, layer_id)
            values = value_names(project, layer_id)
            value = op["value"]
            if type(value) is not int or not values or (value != 0 and value not in values):
                raise SystemExit(f"{room}: invalid {layer_id} value {value!r}. Defined values: {values}, 0 erases")
            if any(layer.get(f"__pxTotalOffset{axis}", layer.get(f"pxOffset{axis}", 0)) for axis in "XY"):
                raise SystemExit(f"{room}: {layer_id} has an offset. Edit it in LDtk.")
            if op.get("layer_iid", layer.get("iid")) != layer.get("iid"):
                raise SystemExit(f"{room}: select {layer_id} again. Its layer IID changed.")
            edit = {"op": "cells", "layer": layer_id, "value": value, "rect": [int(v) for v in op["rect"]]}
        elif kind == "add_prop":
            entity = dict(op["entity"])
            if entity.get("type") == "SoundSource":
                _sound_source(project, entity.get("fields", {}))
                entity.setdefault("size", [SOUND_SOURCE["width"], SOUND_SOURCE["height"]])
            room_model.validate_instance(project, entity["type"], entity.get("fields", {}), entity.get("size"))
            if "size" not in entity:
                entity["size"] = _usual_size(project, entity)
            # `foot`: where its feet go (the middle of its bottom edge), for an
            # editor that places a thing whose size it does not know.
            foot = entity.pop("foot", None)
            if foot is not None:
                entity["px"] = [int(foot[0]) - int(entity["size"][0]) // 2, int(foot[1]) - int(entity["size"][1])]
            edit = {"op": "add", "iid": op.get("iid"), "entity": entity}  # the iid the world gives it
        else:
            hit = room_overrides.find(level, {"iid": op["iid"]})
            if hit is None:
                raise SystemExit(f"{room} has no entity {op['iid']!r}; list them with `room owners --level {room}`")
            _, entity = hit
            at = list(entity["px"])
            base = {"iid": op["iid"], "kind": entity["__identifier"]}
            if kind == "move_prop":
                if op.get("with"):
                    # By what the sign moved, its fit to the floor included.
                    op = {**op, **dict(zip(("dx", "dy"), moved.get(op["with"], (0, 0))))}
                px = op.get("px") or [at[0] + int(op.get("dx", 0)), at[1] + int(op.get("dy", 0))]
                item = {"target": {"iid": op["iid"]}, "px": [int(px[0]), int(px[1])]}
                if op.get("size"):
                    room_model.validate_instance(project, entity["__identifier"], {}, op["size"], entity)
                    item["size"] = [int(v) for v in op["size"]]
                if op.get("snap_to_floor"):
                    # Rest it on the floor under where it was put, never on
                    # one far from it (a span over a gap finds a ledge above).
                    from .area_authoring import snap_entity_to_surface

                    def floor_at(x, top):
                        try:
                            return snap_entity_to_surface(project, room, int(x), entity["width"], entity["height"],
                                                          prefer_y=int(top) + entity["height"])[1]
                        except SystemExit:
                            return None
                    y = floor_at(*px)
                    was = floor_at(*at)
                    if op["snap_to_floor"] == "keep" and (was is None or abs(was - at[1]) > 4):
                        pass  # A shelf or a cloud: it did not stand on a floor.
                    elif y is not None and abs(y - int(px[1])) <= max(32, entity["height"]):
                        item["snap_to_floor"] = {"prefer_y": int(px[1]) + entity["height"]}
                    else:
                        lines.append(f"{op['iid']}: no floor under it within its height of y={int(px[1])}; left where it was put")
                lines.append(move_entity(project, level, item))
                edit = {"op": "move", **base, "from": at, "to": list(entity["px"])}
                if op.get("size"):
                    edit["size"] = item["size"]
                # A building's doors go with it: each Door zone inside the
                # prop's box moves by what the prop moved (snap included).
                shift = moved[op["iid"]] = (entity["px"][0] - at[0], entity["px"][1] - at[1])
                if entity["__identifier"] == "Prop" and shift != (0, 0):
                    targeted = {o.get("iid") for o in ops}
                    for door in _doors_inside(level, at, entity["width"], entity["height"]):
                        if door["iid"] in targeted:
                            continue
                        was = list(door["px"])
                        move_entity(project, level, {"target": {"iid": door["iid"]}, "px": [was[0] + shift[0], was[1] + shift[1]]})
                        lines.append(f"{door['iid']}: a door of {op['iid']}, moved with it to {door['px']}")
                        touched.add(door["iid"])
                        if keeps:
                            overrides = room_overrides.note(overrides, {"op": "move", "iid": door["iid"], "kind": "LoadingZone",
                                                                        "from": was, "to": list(door["px"])})
            elif kind == "set_prop":
                room_model.validate_instance(project, entity["__identifier"], op["fields"])
                if entity["__identifier"] == "SoundSource":
                    previous = {f["__identifier"]: f.get("__value") for f in entity["fieldInstances"]}
                    _sound_source(project, {**previous, **op["fields"]})
                edit = {"op": "set", **base, "at": at, "fields": dict(op["fields"])}
            else:
                if op.get("check_links"):
                    key = next((f.get("__value") for f in entity["fieldInstances"] if f["__identifier"] == "id"), None)
                    links = room_model.inbound(world, entity["iid"], key, stage)
                    if links:
                        raise SystemExit("Resolve these references first: " + ", ".join(links))
                edit = {"op": "remove", **base, "at": at}
        if kind != "move_prop":
            changed, orphans = room_overrides.apply_level(project, level, [edit])
            if kind == "set_room_field" and not changed:
                changed = [f"{room}: room field {op['name']} already {op['value']!r}"]
                orphans = []
            if orphans:
                raise SystemExit(f"{room}: {kind} found nothing to change")
            lines.extend(changed)
        if edit.get("iid"):
            touched.add(edit["iid"])
        if keeps:
            overrides = room_overrides.note(overrides, edit)
    if keeps:
        staged = stage.take(room_overrides.path_for(world))
        rooms = room_overrides.load(world, staged)
        rooms[room] = overrides
        room_overrides.save(world, rooms, staged)
        record = stage.take(generated_record.record_path(world))
        data = generated_record.load(world, record)
        data["generated"][room] = generated_record.fingerprint(level)
        generated_record.save(world, data, record)
        lines.append(f"{room} is made by {generator}: the edit is recorded as an override its regeneration keeps")
    elif status == "HAND-EDITED":
        lines.append(f"{room} was edited in LDtk since {generator} wrote it, so regeneration stays blocked; "
                     f"`level overrides capture {room}` turns those edits into overrides")
    else:
        lines.append(f"{room} is authored in LDtk ({status}): the world file is its only source")
    return lines


def _why(real: Path) -> str:
    name = real.name
    if name.endswith(".overrides.json"):
        return "the room's overrides (edits its generator keeps)"
    if name.endswith(".generated.json"):
        return "the generator record (the room as its generator and overrides leave it)"
    if name.endswith(".scenery.json"):
        return "the world's card file (cards re-made)"
    if name.endswith(".ldtk"):
        return "the world (props, room fields, superseded props)"
    if real == scenery.BACKDROPS.resolve():
        return "backdrop recipes (content library)"
    if real == scenery.TABLE.resolve():
        return "the room's scenery row"
    if real == ANNOTATIONS.resolve():
        return "edge annotations"
    return "the Scene Composer recipe"


def _changes(before: dict, after: dict) -> dict:
    cb, ca = _cards(before), _cards(after)
    pb, pa = _props(before), _props(after)
    return {
        "cards_added": sorted(set(ca) - set(cb)), "cards_removed": sorted(set(cb) - set(ca)),
        "cards_changed": sorted(k for k in set(ca) & set(cb) if ca[k] != cb[k]),
        "entities_moved": sorted(k for k in set(pa) & set(pb) if pa[k] != pb[k]),
        "entities_added": sorted(set(pa) - set(pb)), "entities_removed": sorted(set(pb) - set(pa)),
    }


# -- checks -------------------------------------------------------------------


def cue_check(level: dict, frames=None, also: set[str] = frozenset(), shapes=None) -> list[dict]:
    """Gameplay cues a foreground card covers as the camera follows a player past them.

    Foreground cards (depth > 0, toward the camera) are magnified about the
    camera centre by D / (D - z), D the eye distance of the gameplay view. A
    grid of points over a cue (a door, a person, a chest) is traced to the
    foreground card in front of each point, and the card's art there is read
    from its published frame (repeat, mirror and clip applied): the cue is
    covered when opaque art hides at least `COVERED` of the points. Without
    `frames`, only the solid rectangles of its picture count (`shapes`, a
    `scenery_shapes.Shapes`), and a card with none is reported as unchecked. `also`: more entities to check by iid (the props
    an edit touched: one hidden behind a card is a check too)."""
    import numpy as np

    from .editor_pictures import _card_image

    W, H = level["pxWid"], level["pxHei"]
    fore, unknown = [], []
    for e in (e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []):
        if e.get("__identifier") != "SceneryCard":
            continue
        f = {fi["__identifier"]: fi.get("__value") for fi in e.get("fieldInstances") or []}
        z = float(f.get("depth") or 0)
        if z <= 0 or (f.get("plane") or "xy") != "xy":
            continue
        x, y, w, h = (float(v) for v in str(f["box"]).split(",")) if f.get("box") else (*e["px"], e["width"], e["height"])
        alpha = None
        if frames is not None:
            try:
                alpha = np.asarray(_card_image(frames(f["kind"], int(f.get("frame") or 0)), f).getchannel("A")) >= 200
            except (ValueError, KeyError, OSError):
                alpha = None
        if alpha is None:
            cores = shapes.core_of(f["kind"], int(f.get("frame") or 0)) if shapes else []
            if not cores:
                unknown.append(f.get("id"))
                continue
            alpha = np.zeros((64, 64), bool)
            for u0, v0, u1, v1 in cores:
                alpha[int(v0 * 64):max(int(v0 * 64) + 1, int(v1 * 64)), int(u0 * 64):max(int(u0 * 64) + 1, int(u1 * 64))] = True
        fore.append((x, y, w, h, z, alpha, f.get("id")))
    cues = [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []
            if e.get("__identifier") in CUES or e.get("iid") in also]
    view_w = VIEW_HEIGHT * VIEW_ASPECT

    def clamp(v, lo, hi):
        return min(max(v, lo), max(lo, hi))

    found = []
    for cue in cues:
        cx0, cy0 = cue["px"]
        cx1, cy1 = cx0 + cue["width"], cy0 + cue["height"]
        gx, gy = np.meshgrid(np.linspace(cx0, cx1, 8, endpoint=False) + (cx1 - cx0) / 16,
                             np.linspace(cy0, cy1, 8, endpoint=False) + (cy1 - cy0) / 16)
        worst, by, at = 0.0, None, None
        # The follow camera as a player walks past the cue: centred at the
        # cue's height, from a third of a view before it to a third after.
        mid_x, mid_y = (cx0 + cx1) / 2, (cy0 + cy1) / 2
        camy = clamp(mid_y, VIEW_HEIGHT / 2, H - VIEW_HEIGHT / 2)
        for camx in (clamp(mid_x + d, view_w / 2, W - view_w / 2) for d in np.linspace(-view_w / 3, view_w / 3, 5)):
            hidden = np.zeros(gx.shape, bool)
            names = []
            for x, y, w, h, z, alpha, cid in fore:
                k = LENS_EYE / (LENS_EYE - z) if z < LENS_EYE else 50.0
                # The card point drawn where the cue point is.
                qx, qy = camx + (gx - camx) / k, camy + (gy - camy) / k
                u, v = (qx - x) / w, (qy - y) / h
                inside = (u >= 0) & (u < 1) & (v >= 0) & (v < 1)
                if not inside.any():
                    continue
                ah, aw = alpha.shape
                opaque = np.zeros(gx.shape, bool)
                opaque[inside] = alpha[(v[inside] * ah).astype(int), (u[inside] * aw).astype(int)]
                if opaque.any():
                    hidden |= opaque
                    names.append(cid)
            share = float(hidden.mean())
            if share > worst:
                worst, by, at = share, names, (round(float(camx)), round(float(camy)))
        if worst >= COVERED:
            found.append({"cue": f"{cue['__identifier']} {cue['iid']}", "covered": round(worst, 2), "by": by, "camera": at})
    if unknown:
        found.append({"cue": "(unchecked)", "covered": None, "by": sorted({u for u in unknown if u}), "camera": None})
    return found


#: Entities that do not stand on anything: zones, marks, lights, water.
NOT_STANDING = {"LoadingZone", "CameraZone", "DebugLabel", "LightSource", "SoundSource", "WaterVolume", "EncounterTrigger",
                "SceneryCard", "SurfaceChain"}


def footing(level: dict, iids) -> list[dict]:
    """What each of `iids` stands on: the Collision cells right under its
    bottom edge. A prop meant to stand that has nothing under it stands in
    the air; a wall-hung one is expected to (the report says, it does not judge)."""
    layer = next((li for li in level.get("layerInstances") or [] if li.get("__identifier") == "Collision"), None)
    out = []
    if layer is None:
        return out
    g, cw, ch = layer["__gridSize"], layer["__cWid"], layer["__cHei"]
    csv = layer.get("intGridCsv") or []
    for e in (e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []):
        if e.get("iid") not in iids or e.get("__identifier") in NOT_STANDING:
            continue
        x, y = e["px"]
        row = (y + e["height"]) // g
        cols = range(max(0, x // g), min(cw, (x + e["width"] + g - 1) // g))
        under = [csv[row * cw + c] for c in cols] if 0 <= row < ch else []
        solid = sum(1 for v in under if v)
        out.append({"entity": e["iid"], "kind": e["__identifier"],
                    "stands_on": f"{solid}/{len(under)} cells" if under else "the room's bottom edge",
                    "in_the_air": bool(under) and solid == 0})
    return out


def concerns(before: list[dict], after: list[dict], touched: set[str]) -> list[str]:
    """What an edit makes hard to see or leaves in the air, in words: only what
    was right before the edit, or is new."""
    from .scenery_shapes import Shapes

    def name(level, iid):
        entity = next((e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or [] if e["iid"] == iid), None)
        fields = {f["__identifier"]: f.get("__value") for f in (entity or {}).get("fieldInstances") or []}
        return next((str(fields[k]) for k in ("name", "character_id", "kind", "id") if fields.get(k)), iid)

    shapes, out = Shapes(), []
    for level in after:
        old = next((lv for lv in before if lv["identifier"] == level["identifier"]), None)
        if old is None or old is level:
            continue
        try:
            hidden = [c for c in cue_check(level, also=touched, shapes=shapes) if c["covered"]]
        except ImportError:  # a plain Python, without numpy: the edit is right without this look
            hidden = []
        known = {c["cue"] for c in cue_check(old, also=touched, shapes=shapes) if c["covered"]} if hidden else set()
        for cue in hidden:
            if cue["cue"] not in known:
                kind, iid = cue["cue"].split(" ", 1)
                out.append(f"{kind} {name(level, iid)} is behind {', '.join(cue['by'][:3])} when a player goes past ({round(cue['covered'] * 100)}%)")
        stood = {row["entity"]: row["in_the_air"] for row in footing(old, touched)}
        for row in footing(level, touched):
            # A new lamp or a picture on a wall hangs by right: only a body needs a floor.
            needs = row["kind"] in {"NpcSpawn", "EnemySpawn", "ChestSpawn", "ShrineSpawn"}
            if row["in_the_air"] and not stood.get(row["entity"], not needs):
                out.append(f"{name(level, row['entity'])} has no floor under it")
    return out


def left_behind(before: list[dict], after: list[dict]) -> list[str]:
    """Each gameplay id that an edit took away, and the files that still name it."""
    def ids(levels):
        return {e["iid"]: f.get("__value") for level in levels for li in level.get("layerInstances") or []
                for e in li.get("entityInstances") or [] for f in e.get("fieldInstances") or []
                if f["__identifier"] == "id" and f.get("__value")}

    now, out = ids(after), []
    for iid, old in ids(before).items():
        if now.get(iid) != old and old not in now.values():
            named = room_model.mentions(old)
            if named:
                more = f" and {len(named) - 4} more" if len(named) > 4 else ""
                out.append(f"{old} is still named in {', '.join(named[:4])}{more}")
    return out


def edge_check(world_file: Path, room: str, touched: dict[str, str], annotations_file: Path = ANNOTATIONS) -> list[dict]:
    """Whether a straight cut of a card an edit touched (`touched`: card iid
    -> kind) shows in play, from the staged world (`scenery_edges`)."""
    if not touched:
        return []
    from .ldtk.io import load_project
    from .ldtk.scenery_file import read as read_cards

    art = _art()
    read = scenery_view.frames(art["crowns"]._assets)
    cuts = scenery_edges.Cuts(read, art["heads"], art["feet"], scenery_edges.finished(annotations_file))
    cards = read_cards(world_file).get(room) or []
    named = {c["iid"]: c["fields"]["id"] for c in cards}
    shown: dict[str, list[str]] = {}
    for e in scenery_edges.exposed(cards, scenery._level(load_project(world_file), room), read, cuts):
        shown.setdefault(e["id"], []).append(f"{e['side']} cut shows, {e['length']:.0f} units, from {e['share']:.0%} of views")
    return [{"card": iid, "kind": kind, "verdict": "not placed" if iid not in named
             else "EXPOSED: " + "; ".join(shown[named[iid]]) if named[iid] in shown else "no cut shows"}
            for iid, kind in sorted(touched.items())]


def picture(level: dict, out: Path, highlight: set[str]) -> Path:
    """The room's look (backdrop and cards, as `editor_pictures rooms`), with
    its props' pictures and the touched objects outlined."""
    from PIL import ImageDraw

    from .editor_pictures import Backdrops, Frames, room_picture

    image = room_picture(level, Backdrops(), Frames(), []) if (level.get("fieldInstances") is not None) else None
    if image is None:
        return out
    from PIL import Image

    from .editor_pictures import art_dir

    scale = image.width / level["pxWid"]
    atlas_path = art_dir(default_worlds_dir()) / "entity_pictures.png"
    atlas = Image.open(atlas_path).convert("RGBA") if atlas_path.is_file() else None
    image = image.convert("RGBA")
    draw = ImageDraw.Draw(image)
    for e in (e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []):
        if e.get("__identifier") == "SceneryCard":
            if e["iid"] in highlight:
                x, y = e["px"]
                draw.rectangle((x * scale, y * scale, (x + e["width"]) * scale, (y + e["height"]) * scale), outline=(255, 160, 0), width=3)
            continue
        x, y = e["px"]
        box = (x * scale, y * scale, (x + e["width"]) * scale, (y + e["height"]) * scale)
        rect = next((f.get("__value") for f in e.get("fieldInstances") or [] if f["__identifier"] == "picture" and f.get("__value")), None)
        if atlas is not None and rect and box[2] - box[0] >= 2 and box[3] - box[1] >= 2:
            tile = atlas.crop((rect["x"], rect["y"], rect["x"] + rect["w"], rect["y"] + rect["h"]))
            k = min((box[2] - box[0]) / tile.width, (box[3] - box[1]) / tile.height)
            tile = tile.resize((max(1, round(tile.width * k)), max(1, round(tile.height * k))))
            image.alpha_composite(tile, (round((box[0] + box[2] - tile.width) / 2), round(box[3] - tile.height)))
        hit = e["iid"] in highlight
        if hit or not rect:
            draw.rectangle(box, outline=(255, 40, 40) if hit else (255, 255, 255), width=3 if hit else 1)
    image = image.convert("RGB")
    out.parent.mkdir(parents=True, exist_ok=True)
    image.save(out)
    return out


# -- apply / undo -------------------------------------------------------------


def capture(room: str, out: Path, revision: str) -> dict:
    """The room as the game draws it now, from the files this revision wrote:
    `capture_scene` through the real render stack (software Vulkan when there
    is no GPU)."""
    import subprocess

    roots = [Path(os.environ["CARGO_TARGET_DIR"])] if os.environ.get("CARGO_TARGET_DIR") else []
    roots += [REPO / "target", *sorted((Path.home() / ".cache" / "ambition-targets").glob("ambition--*"))]
    built = [p for root in roots for p in (root / "debug" / "capture_scene", root / "release" / "capture_scene") if p.is_file()]
    binary = max(built, key=lambda p: p.stat().st_mtime) if built else None  # the newest build
    if binary is None:
        return {"error": "capture_scene is not built: cargo build -p ambition_app_tools --features game --bin capture_scene"}
    env = dict(os.environ)
    if not Path("/dev/dri").exists() and Path("/usr/share/vulkan/icd.d/lvp_icd.json").is_file():
        env.setdefault("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/lvp_icd.json")
    done = subprocess.run([str(binary), room, "player", str(out), "1280x720", "--warmup", "20"], cwd=REPO, env=env,
                          capture_output=True, text=True, timeout=900)
    return {"picture": str(out), "revision": revision, "ok": done.returncode == 0 and out.is_file(),
            **({"error": done.stderr.strip().splitlines()[-1:]} if done.returncode else {})}


def _history(room: str) -> Path:
    return STATE / "history" / room


def _current(history):
    pointer = history / "current"
    return pointer.read_text().strip() if pointer.is_file() else ""


def _digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else None


def _restore(history, revision, *, interrupted=False, force=False):
    """Finish a restore even if the previous process stopped between two files."""
    keep = history / revision
    manifest = json.loads((keep / "manifest.json").read_text())
    changed = []
    restore = []
    with ExitStack() as locks:
        for real in sorted(REPO / item["file"] for item in manifest["files"]):
            locks.enter_context(edit_lock(real))
        for item in manifest["files"]:
            real = REPO / item["file"]
            saved = keep / "before" / item["file"]
            now = _digest(real)
            if item["existed"] and not saved.is_file():
                raise SystemExit(f"Missing recovery copy for {real}")
            if interrupted and now == _digest(saved):
                continue
            if "after" not in item or now != item["after"]:
                changed.append(item["file"])
            restore.append((real, saved))
        if changed and not force:
            raise SystemExit(f"{manifest['room']}: revision {revision} cannot be undone: {', '.join(changed)} changed since it "
                             f"was written, and restoring it would undo that change too")
        marker = history / "restoring"
        if not marker.exists():
            marker.write_text(revision)
        for real, saved in restore:
            if saved.exists():
                temp = keep / "restore"
                shutil.copyfile(saved, temp)
                os.replace(temp, real)
            else:
                real.unlink(missing_ok=True)
        pointer = keep / "current"
        pointer.write_text(manifest.get("previous", "") + "\n")
        os.replace(pointer, history / "current")
        (history / "writing").unlink(missing_ok=True)
        marker.unlink()
        keep.rename(history / f"undone-{revision}")


def recover(room):
    """A current pointer confirms the last replacement of the batch."""
    history = _history(room)
    with LOCK, edit_lock(history):
        for action in ("restoring", "writing"):
            marker = history / action
            if not marker.is_file():
                continue
            revision = marker.read_text().strip()
            if action == "writing" and revision == _current(history):
                marker.unlink()
            else:
                _restore(history, revision, interrupted=True)
            return revision
    return None


def apply(report: dict) -> str:
    stage: Stage = report["stage"]
    changed = stage.changed()
    history = _history(report["room"])
    with LOCK, edit_lock(history), ExitStack() as locks:
        if any((history / name).exists() for name in ("writing", "restoring")):
            raise SystemExit("A save was interrupted. Reopen this room to recover it.")
        previous = _current(history)
        report["written"] = [str(real) for real, _ in changed]
        if not changed:
            shutil.rmtree(stage.root, ignore_errors=True)
            return previous
        for path in sorted(stage.files):
            locks.enter_context(edit_lock(path))
        stage.refuse_a_changed_file(stage.files)
        revision = f"{time.strftime('%Y%m%dT%H%M%S')}.{time.time_ns()}"
        keep = history / revision
        manifest = []
        for real, staged in changed:
            saved = keep / "before" / _rel(real)
            saved.parent.mkdir(parents=True, exist_ok=True)
            if real.is_file():
                shutil.copy2(real, saved)
            manifest.append({"file": _rel(real), "existed": real.is_file(), "after": _digest(staged)})
        (keep / "manifest.json").write_text(json.dumps({"revision": revision, "room": report["room"], "lines": report["lines"],
                                                        "previous": previous, "files": manifest}, indent=1) + "\n")
        marker = history / "writing"
        marker.write_text(revision)
        try:
            for real, staged in changed:
                if staged.is_file():
                    os.replace(staged, real)
                else:
                    real.unlink(missing_ok=True)
            pointer = keep / "current"
            pointer.write_text(revision + "\n")
            os.replace(pointer, history / "current")
        except OSError:
            locks.close()
            _restore(history, revision, interrupted=True)
            raise
        marker.unlink()
    shutil.rmtree(stage.root, ignore_errors=True)
    return revision


def undo(room: str, force: bool = False, *, source=None) -> str:
    history = _history(room)
    if recovered := recover(room):
        return recovered
    with LOCK, edit_lock(history):
        _check_source(room, source)
        current = _current(history)
        if not current:
            raise SystemExit(f"{room} has no dressing revision to undo")
        _restore(history, current, force=force)
        return current


def show(room: str) -> dict:
    history = _history(room)
    current = (history / "current").read_text().strip() if (history / "current").is_file() else ""
    revisions = sorted(p.name for p in history.iterdir() if p.is_dir()) if history.is_dir() else []
    world = areas.world_of(room)
    models = [room_model.room(world, level["identifier"]) for level in areas.levels_in(room_model.project(world), room)]
    return {"room": room, "revision": current or "(none: as authored before any dressing edit)", "history": revisions,
            "cards": sum(len(model["layers"]["cards"]) for model in models),
            "entities": sum(len(model["layers"]["entities"]) + len(model["layers"]["labels"]) for model in models),
            "owner": models[0]["owner"], "overrides": sum(len(model["overrides"]) for model in models)}


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="dress", description=__doc__.splitlines()[0])
    parser.add_argument("action", choices=["preview", "review", "apply", "undo", "show"])
    parser.add_argument("--source", help="The revision from the room palette")
    parser.add_argument("--base", help="The input revision from review")
    parser.add_argument("--room", required=True)
    parser.add_argument("--ops", help="a JSON file's path, or the JSON itself: one operation or a list")
    parser.add_argument("--out", type=Path, help="where to write before.png, after.png and report.json")
    parser.add_argument("--format", choices=["text", "json"], default="text")
    parser.add_argument("--capture", action="store_true",
                        help="after apply, photograph the room in the real game (capture_scene) as game.png")
    args = parser.parse_args(argv)
    if args.action == "undo":
        print(f"{args.room}: undid revision {undo(args.room, source=args.source)}")
        return 0
    if args.action == "show":
        print(json.dumps(show(args.room), indent=1))
        return 0
    if not args.ops:
        raise SystemExit("--ops names a JSON list of operations")
    ops = load_ops(args.ops)
    if args.action == "review":
        print(json.dumps(review(args.room, ops)))
        return 0
    if args.action == "apply" and not args.capture and (args.source or args.base or
        any(op["op"] in ("edit_content","send_to_mara") for op in ops)
        or len(areas.levels_in(room_model.project(areas.world_of(args.room)), args.room)) > 1
    ):
        # The script and the server publish through the same writer.
        print(json.dumps(fast_apply(args.room, ops, base=args.base, source=args.source), indent=1))
        return 0
    args.room, ops = areas.one_level(args.room, ops, _table()[1])
    report = prepare(args.room, ops)
    out = args.out or (STATE / "previews" / args.room)
    from .editor_pictures import Frames

    frames = Frames()
    touched_card_kinds = {iid: c["fields"].get("kind") for iid, c in _cards(report["after"]).items()
                          if str(c["fields"].get("id", "")).split("@")[0] in report["touched_cards"]}
    touched = set(report["touched_props"]) | set(touched_card_kinds)
    staged_world = next((staged for real, staged in report["stage"].files.items() if real.suffix == ".ldtk"
                         and real == find_world(args.room).resolve()), find_world(args.room))
    result = {
        "room": args.room, "edits": report["lines"], "files": report["files"], "changes": report["changes"],
        "cue_check": {"before": cue_check(report["before"], frames, set(report["touched_props"])),
                      "after": cue_check(report["after"], frames, set(report["touched_props"]))},
        "footing": footing(report["after"], set(report["touched_props"])),
        "edge_check": edge_check(staged_world, args.room, touched_card_kinds,
                                 annotations_file=report["stage"].files.get(ANNOTATIONS.resolve(), ANNOTATIONS)),
        "pictures": {"before": str(picture(report["before"], out / "before.png", touched)),
                     "after": str(picture(report["after"], out / "after.png", touched))},
    }
    if args.action == "apply":
        if args.base and args.base != report["stage"].revision():
            raise SystemExit("The source changed. Preview the edit again.")
        result["revision"] = apply(report)
        result["applied"] = True
        if args.capture:
            result["game_picture"] = capture(args.room, out / "game.png", result["revision"])
    else:
        shutil.rmtree(report["stage"].root, ignore_errors=True)
        result["applied"] = False
    (out / "report.json").write_text(json.dumps(result, indent=1) + "\n")
    if args.format == "json":
        print(json.dumps(result, indent=1))
    else:
        print(f"{args.room}: {'APPLIED revision ' + result['revision'] if result['applied'] else 'preview (nothing written)'}")
        for line in result["edits"]:
            print(f"  edit: {line}")
        for f in result["files"]:
            print(f"  file: {f['file']}  ({f['why']})")
        ch = result["changes"]
        print("  room: " + ", ".join(f"{k.replace('_', ' ')} {len(v)}" for k, v in ch.items() if v) or "  room: no change")
        covered = [c for c in result["cue_check"]["after"] if c["covered"] is not None]
        new_cues = [c for c in covered if c["cue"] not in {b["cue"] for b in result["cue_check"]["before"]}]
        print(f"  cues covered by foreground: {len(covered)} ({len(new_cues)} new)")
        for c in new_cues:
            print(f"    NEW: {c['cue']} {int(c['covered'] * 100)}% covered by {c['by']} at camera {c['camera']}")
        for c in result["cue_check"]["after"]:
            if c["covered"] is None:
                print(f"    unchecked: foreground cards with no opaque core: {', '.join(c['by'][:6])}{' …' if len(c['by']) > 6 else ''}")
        for e in result["edge_check"]:
            print(f"  edges: {e['card']} ({e['kind']}): {e['verdict']}")
        for f in result["footing"]:
            print(f"  footing: {f['kind']} {f['entity']} stands on {f['stands_on']}" + (" (IN THE AIR)" if f["in_the_air"] else ""))
        if result.get("game_picture"):
            g = result["game_picture"]
            print(f"  game: {g.get('picture')} shows revision {g.get('revision')}" if g.get("ok") else f"  game: capture failed {g.get('error')}")
        print(f"  pictures: {result['pictures']['before']} / {result['pictures']['after']}")
    return 0


# -- the fast path: one room's layout edit, in a long-lived process ------------

import threading

#: One edit or warm-up at a time over the kept worlds (a server thread warms
#: them while another applies a drag).
LOCK = threading.RLock()
_WORKING: dict[str, tuple[tuple, dict, str]] = {}  # real world path -> (stamp, project, text)
_WORLD_OF: dict[str, Path] = {}  # room -> its world file


def _all(read, levels: list[dict]) -> dict:
    """What `read` finds in each of `levels`, by iid."""
    return {iid: found for level in levels for iid, found in read(level).items()}


def _prop_changes(pb: dict, pa: dict) -> dict:
    return {"entities_moved": sorted(k for k in set(pa) & set(pb) if pa[k] != pb[k]),
            "entities_added": sorted(set(pa) - set(pb)), "entities_removed": sorted(set(pb) - set(pa))}


def _stamp(path: Path) -> tuple:
    return room_model._stamp(path)


def _working(world: Path) -> tuple[dict, str]:
    """The world parsed once and kept while its file is unchanged: a process
    that applies edit after edit (the editor server) pays the parse once."""
    real = world.resolve()
    held = _WORKING.get(str(real))
    if held is None or held[0] != _stamp(real):
        text = real.read_text()
        held = (_stamp(real), io.load_project(world), text)
        _WORKING[str(real)] = held
    return held[1], held[2]


def fast_apply(room: str, ops: list[dict], *, base=None, source=None) -> dict:
    """Publish the same candidate that the editor can inspect."""
    with LOCK:
        t0 = time.time()
        report = _plan(room, ops, source=source)
        stage = report["stage"]
        try:
            if base and base != stage.revision():
                raise SystemExit("The source changed. Preview the edit again.")
            revision = apply(report)
        finally:
            shutil.rmtree(stage.root, ignore_errors=True)
        for real in report["worlds"]:
            kept = report["edited"][real][0]
            _WORKING[str(real)] = (_stamp(real), kept, real.read_text())
            room_model.adopt(real, kept)
        return {"room": room, "applied": True, "revision": revision, "edits": report["lines"],
                "changes": report["changes"], "touched": sorted(set(report["touched_props"] + report["touched_cards"])),
                "files": report["files"], "concerns": report["concerns"], "seconds": round(time.time() - t0, 3)}


def _plan(room, ops, *, pictures=False, review=False, source=None):
    """Prepare a private copy of each affected level. Readers keep the saved version."""
    recover(room)
    world = _WORLD_OF.get(room)
    if world is None or not world.exists():
        world = _WORLD_OF[room] = areas.world_of(room)
    ops = load_ops(ops) if not isinstance(ops, list) else ops
    stage = Stage()
    from . import generated_record, platform_routes, room_overrides, sign_text
    _check_source(room, source, stage)
    stage.watch(scenery.TABLE)
    definition_counts = {}
    private = set()
    edited: dict[Path, tuple[dict, str]] = {}  # real world -> the parse this edit changes, and its text

    def held(path: Path) -> dict:
        """The parse of a world. The stage has the file first, so a save that
        lands from here on is seen (`refuse_a_changed_file`)."""
        real = path.resolve()
        if real not in edited:
            stage.take(real)
            for dep in (scenery_file.path_for(real), room_overrides.path_for(real), generated_record.record_path(real)):
                stage.watch(dep)
            original, text = _working(path)
            edited[real] = ({**original, "levels": list(original["levels"]), "defs": copy.deepcopy(original.get("defs", {}))}, text)
            definition_counts[real] = len(edited[real][0].get("defs", {}).get("entities", []))
        return edited[real][0]

    def writable(path, name):
        project = held(path)
        if (path.resolve(), name) not in private:
            index = next(i for i, level in enumerate(project["levels"]) if level["identifier"] == name)
            project["levels"][index] = copy.deepcopy(project["levels"][index])
            private.add((path.resolve(), name))
        return project

    lines: list[str] = []
    touched_props: set[str] = set()
    touched_cards: set[str] = set()
    worlds: dict[Path, list[str]] = {}  # real world -> rooms to write
    try:
        fit = {}
        refit = any(o["op"] == "refit" for o in ops)
        pending = any(o["op"] == "refit" and o.get("pending") for o in ops)
        all_ops = ops
        ops = _stage_content(stage, [o for o in ops if o["op"] != "refit"], lines)
        project = held(world)
        levels = areas.levels_in(project, room)
        before_level, before_levels = levels[0], list(levels)
        before_props, before_cards = _all(_props, levels), _all(_cards, levels)
        _table_doc, rows = _table()
        local_moves = {}
        to_dress: list[str] = []
        pairs: list[tuple[str, dict]] = []
        layouts: list[tuple[str, list[dict]]] = []
        transfers = [op for op in ops if op["op"] == "send_to_mara"]
        sent_card = False
        if transfers:
            from . import arrivals

            if len(ops) != 1:
                raise SystemExit("Send one selection to Mara Town at a time")
            destination = areas.world_of(arrivals.TOWN)
            target = writable(destination, arrivals.TOWN)
            town = _level(target, arrivals.TOWN)
            ops, add = arrivals.plan(REPO, project, levels, town, rows, transfers[0])
            worlds.setdefault(destination.resolve(), []).append(arrivals.TOWN)
            sent_card = add["entity"]["type"] == "SceneryCard"
            lines.extend(_layout(arrivals.TOWN, destination, target, [add], stage, touched_props))
        # Every name and place is resolved on the room as it is, then each level is edited.
        for name, level_ops in areas.by_level(room, levels, ops, rows).items():
            level = _level(project, name)
            asked = level_ops
            level_ops = _stage_own_cards(name, level, level_ops, stage, lines, touched_cards)
            if len(level_ops) < len(asked):
                to_dress.append(name)
                rows = json.loads(stage.now(scenery.TABLE).read_text())["rooms"]
            row = next((r for r in rows if r["room"] == name), None)
            moves = {op["id"]: op for op in level_ops if op["op"] == "move_local_card"}
            if moves:
                if row is None:
                    raise SystemExit(f"{name}: no scenery recipe. Edit cards in the room generator.")
                local_moves[name] = moves
                to_dress.append(name)
                touched_cards.update(moves)
                lines.append(f"{name}: move local copies {', '.join(moves)}")
            card_ops = [op for op in level_ops if op["op"] in CARD_OPS]
            dressed, scenes = _stage_recipe_ops(name, row, rows, level_ops, card_ops, stage, lines, touched_cards,
                                                {c["fields"]["id"].split("@")[0] for c in _cards(level).values()})
            to_dress += [r["room"] for r in dressed if r["room"] not in to_dress]
            if scenery.TABLE.resolve() in stage.files:
                rows = json.loads(stage.now(scenery.TABLE).read_text())["rooms"]
            level_ops, its_pairs = _expand_exits(level, name, level_ops, lines)
            pairs += its_pairs
            level_ops = sign_text.expand(level, platform_routes.expand(level, level_ops, lines), lines)
            layouts.append((name, [op for op in level_ops if op["op"] in LAYOUT_OPS]))
        if refit:
            # Of the review and of the save, so that both have one revision.
            stage.watch(scenery.BACKDROPS)
            names = {name for name, _ in layouts} or {lv["identifier"] for lv in levels}
            to_dress.extend(name for name in names if name not in to_dress)
            for name in sorted(names):
                if not any(r["room"] == name for r in rows):
                    owner = room_model.room(world, name)["owner"]
                    lines.append(f"{name}: no scenery binding. Source: {owner['generator'] or owner['status']}")
        rooms_to_dress = [r for r in rows if r["room"] in to_dress]
        # A local refit reads the original scenes. A recipe edit also needs any joined scenes.
        scenes = scenery.SCENES
        for r in rooms_to_dress:
            _scene_inputs(stage, r, rows)
        if any(path.parent == scenery.SCENES.resolve() for path in stage.files):
            scenes = stage.root / "scenes"
            for path in stage.inputs:
                if path.parent == scenery.SCENES.resolve():
                    shutil.copy2(stage.now(path), scenes / path.name)
        if pending:
            if local_moves or any(o["op"] in CARD_OPS | ROW_OPS for o in ops):
                raise SystemExit("A card edit needs the scenery write.")
            rooms_to_dress = []
            if not any(o.get("pending") == "unaffected" for o in all_ops):
                lines.append("Scenery refit pending")
        # Only an edit of a shared recipe writes outside the maps' repository.
        own_sky = (not any(real.parent == scenery.SCENES.resolve() for real, _ in stage.changed())
                   and not any(op["op"] == "backdrop" and {"base", "sky_depth", "sky_center_y"} & set(op) for op in all_ops))
        if rooms_to_dress:
            if own_sky:
                stage.watch(scenery.BACKDROPS)
                recipes = json.loads(scenery.BACKDROPS.read_text())["backdrops"]
            else:
                staged_backdrops = stage.take(scenery.BACKDROPS)
                recipes = json.loads(staged_backdrops.read_text())["backdrops"]
            for r in rooms_to_dress:
                name = r["room"]
                other = world if name in {l["identifier"] for l in levels} else default_worlds_dir() / r["world"]
                original = held(other)
                lv = _level(original, name)
                if generated_record.owner_in(other, lv, original)[0] == "HAND-EDITED":
                    raise SystemExit(f"{name} has hand edits. Check level ownership before a refit.")
                if review:
                    old = _fit_state(lv, recipes, r)
                    baseline = {**original, "levels": [copy.deepcopy(l) if l is lv else l for l in original["levels"]]}
                    before_recipes = dict(recipes)
                    old_row = next(v for v in _table_doc["rooms"] if v["room"] == name)
                    redress(old_row, baseline, scenery.SCENES, before_recipes, own_sky=own_sky)
                    fit[name] = (old, _fit_state(_level(baseline, name), before_recipes, old_row))
                writable(other, name)
        for name, layout_ops in layouts:
            if layout_ops:
                # Named before the edit: when it fails halfway, the kept parse goes.
                worlds.setdefault(world.resolve(), []).append(name)
                lines.extend(_layout(name, world, writable(world, name), layout_ops, stage, touched_props))
        for area, pair_op in pairs:
            other_world = _WORLD_OF.get(area)
            if other_world is None or not other_world.exists():
                other_world = _WORLD_OF[area] = areas.world_of(area)
            other_project = held(other_world)
            other, pair_op = _pair_in(other_project, area, pair_op)
            lines.append(f"move_exit: its pair {pair_op['iid']} in {other} moves with it")
            worlds.setdefault(other_world.resolve(), []).append(other)
            lines.extend(_layout(other, other_world, writable(other_world, other), [pair_op], stage, touched_props))
        if rooms_to_dress:
            for r in rooms_to_dress:
                name = r["room"]
                other = world if name in {l["identifier"] for l in levels} else default_worlds_dir() / r["world"]
                worlds.setdefault(other.resolve(), []).append(name)
                target = writable(other, name)
                lines.append(redress(r, target, scenes, recipes, moves=local_moves.get(name), stage=stage, own_sky=own_sky))
                if review:
                    old, before = fit[name]
                    after = _fit_state(_level(target, name), recipes, r)
                    # What the author edits is not scenery that changes because of it.
                    edits = {f"{sign} entity {iid}" for sign in "+-~" for iid in touched_props}
                    fit[name] = dict(drift=_fit_delta(old, before), write=_fit_delta(old, after),
                                     effect=[change for change in _fit_delta(before, after) if change not in edits])
            if not own_sky:
                _write_backdrops(staged_backdrops, recipes, [scenery.backdrop_name(r) for r in rows])
        for real, room_ids in worlds.items():
            kept, text = edited[real]
            if definition_counts[real] != len(kept.get("defs", {}).get("entities", [])):
                stage.take(scenery_file.path_for(real))
                io.write_project(stage.take(real), kept)
            else:
                io.write_levels(stage.take(real), kept, sorted(set(room_ids)), text)
            if rooms_to_dress or (sent_card and arrivals.TOWN in room_ids):
                staged_cards = stage.take(scenery_file.path_for(real))
                cards = scenery_file.read(real)
                for room_id in set(room_ids):
                    cards[room_id] = list(_cards(_level(kept, room_id)).values())
                scenery_file.write(real, cards, staged_cards)
        levels = areas.levels_in(project, room)
        changes = _prop_changes(before_props, _all(_props, levels))
        after_cards = _all(_cards, levels)
        changes.update(cards_added=sorted(set(after_cards) - set(before_cards)),
                       cards_removed=sorted(set(before_cards) - set(after_cards)),
                       cards_changed=sorted(k for k in set(after_cards) & set(before_cards) if after_cards[k] != before_cards[k]))
        report = dict(room=room, world=world.name, stage=stage, lines=lines, worlds=worlds, edited=edited,
                      files=[{"file": _rel(real), "why": _why(real)} for real, _ in stage.changed()],
                      concerns=concerns(before_levels, levels, touched_props) + left_behind(before_levels, levels),
                      changes=changes, fit=fit, touched_cards=sorted(touched_cards), touched_props=sorted(touched_props))
        if pictures:
            report.update(before=before_level, after=levels[0])
        return report
    except BaseException:
        for real in edited:
            _WORKING.pop(str(real), None)
        shutil.rmtree(stage.root, ignore_errors=True)
        raise


# Last: a command must find every name of this module.
if __name__ == "__main__":
    raise SystemExit(main())
