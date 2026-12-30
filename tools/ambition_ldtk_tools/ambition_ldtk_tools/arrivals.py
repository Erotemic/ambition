"""Plan both halves of a move to Mara Town before dress writes either room."""

import json
import re
import subprocess

from . import generated_record, room_overrides

TOWN = "mara_town"


def _fields(entity):
    return {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}


def _entities(level):
    for layer in level.get("layerInstances") or []:
        yield from layer.get("entityInstances") or []


def _references(repo, levels, entity, keys):
    # An LDtk reference can use the iid. Scripts use the authored id.
    pattern = r"(?<![\w-])(?:" + "|".join(map(re.escape, keys)) + r")(?![\w-])"
    for level in levels:
        for other in _entities(level):
            if other is entity:
                continue
            fields = _fields(other)
            if re.search(pattern, json.dumps(fields, ensure_ascii=False)):
                yield f"{other['__identifier']} {fields.get('id') or other['iid']}"
    content = repo / "game/ambition_content"
    roots = [content / p for p in ("rhai", "assets/data", "assets/dialogue")]
    paths = [str(p.relative_to(repo)) for p in roots if p.is_dir()]
    if paths:
        result = subprocess.run(["rg", "-l", "-P", "-g", "*.ron", "-g", "*.rhai", "-g", "*.yarn", "-g", "!**/characters/**",
                                 "--", pattern, *paths], cwd=repo, capture_output=True, text=True)
        if result.returncode > 1:
            raise SystemExit(result.stderr.strip())
        yield from sorted(result.stdout.splitlines())


def _place(town, size):
    entities = list(_entities(town))
    mark = next((e for e in entities if _fields(e).get("name") == "mara_arrivals"), None)
    if not mark:
        raise SystemExit("Mara Town has no mara_arrivals mark")
    start, y = mark["px"]
    floor = y + 1
    # The buildings form the back of the street. Keep residents, exits and earlier arrivals clear.
    taken = []
    for e in entities:
        fields = _fields(e)
        if e["__identifier"] not in ("NpcSpawn", "LoadingZone", "Prop", "SceneryCard"):
            continue
        if fields.get("kind", "").startswith("mara_house"):
            continue
        x, top = e["px"]
        if top < floor and top + e["height"] > floor - size[1]:
            taken.append((x, x + e["width"]))
    for x in range(start, town["pxWid"], 48):
        left = x - size[0] // 2
        right = left + size[0]
        if left < start - 24 or right > town["pxWid"] - 48 or size[1] > floor:
            continue
        if all(right <= a or left >= b for a, b in taken):
            return [x, floor]
    raise SystemExit("There is no free place of this size on the Mara Town arrivals row")


def plan(repo, project, levels, town, rows, op):
    key = op.get("id")
    if not isinstance(key, str) or not key or op.get("mode") not in ("move", "copy"):
        raise SystemExit("Give an object id and choose move or copy")
    matches = [(level, e) for level in levels for e in _entities(level)
               if key in (e["iid"], _fields(e).get("id"))]
    if len(matches) != 1:
        raise SystemExit(f"Cannot identify a single source for {key}")
    level, entity = matches[0]
    name, kind = level["identifier"], entity["__identifier"]
    if name == TOWN or kind not in ("Prop", "NpcSpawn", "SceneryCard"):
        raise SystemExit(f"Cannot send {kind} from {name} to Mara Town")
    fields = room_overrides._plain_fields(entity, generated_record.defaults_of(project))
    keys = {key, entity["iid"]}
    if fields.get("id"):
        keys.add(fields["id"])
    if kind == "NpcSpawn" and fields.get("character_id"):
        keys.add(fields["character_id"])
    used = list(_references(repo, project["levels"], entity, keys))
    used.extend(f"{k}={fields[k]}" for k in ("present_when", "arrives_in", "path_id", "dialogue_id")
                if fields.get(k))
    if fields.get("brain_override") not in (None, "", "stand_still"):
        used.append("brain_override=" + str(fields["brain_override"]))
    if used:
        raise SystemExit(f"{key} is used by " + ", ".join(used))
    remove = []
    if op["mode"] == "move":
        if kind == "SceneryCard":
            recipe = next((r["recipe"] for r in rows if r["room"] == name), None)
            shared = [r["room"] for r in rows if r["recipe"] == recipe and r["room"] != name]
            if not recipe or shared:
                raise SystemExit(f"{key} belongs to " + (", ".join(shared) or "the room generator"))
            remove.append({"op": "remove_card", "id": fields["id"]})
        else:
            remove.append({"op": "remove_prop", "iid": entity["iid"]})
    size = [entity["width"], entity["height"]]
    foot = _place(town, size)
    if kind == "SceneryCard" and fields.get("box"):
        # The game reads the exact box in preference to the rounded LDtk box.
        _, _, width, height = map(float, fields["box"].split(","))
        fields["box"] = f"{foot[0] - width / 2},{foot[1] - height},{width},{height}"
    if fields.get("id"):
        base = "mara_" + fields["id"]
        ids = {_fields(e).get("id") for e in _entities(town)}
        fields["id"] = base
        n = 1
        while fields["id"] in ids:
            n += 1
            fields["id"] = f"{base}_{n}"
    return remove, {"op": "add_prop", "entity": {"type": kind, "size": size, "foot": foot, "fields": fields}}
