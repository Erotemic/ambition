"""A world's `SceneryCard`s live beside it, in `<world>.scenery.json`, not in the LDtk file.

Cards are a product of Scene Composer recipes (`scenery apply`) and of room
generators: thousands of them, which made the LDtk editor unusable for hand
editing. The world file holds the rooms; this file holds their cards, in the
form `scenery apply` computes them:

    {"schema": "ambition.room_scenery.v1",
     "rooms": {"<level identifier>": [{"iid", "px": [x, y], "size": [w, h], "fields": {...}}, ...]}}

`load_project` attaches the cards to their rooms in memory, as `SceneryCard`
entities on the `Ambition` layer, so every tool reads a room as before;
`write_project` takes them out again and writes this file. The game's loader
(`ambition_platformer2d_ldtk::scenery_file`) attaches them the same way, so one
converter still reads a card. Edit cards through Scene Composer and `scenery
apply`, never by hand: this file is generated.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

SCHEMA = "ambition.room_scenery.v1"
IDENTIFIER = "SceneryCard"
LAYER = "Ambition"
#: Set on a project whose cards `attach` put back: its rooms' card lists are
#: then whole, and a write replaces the file's rooms with them.
ATTACHED = "__ambition_scenery_attached"


def path_for(world: Path) -> Path:
    """`fantasy.ldtk` -> `fantasy.scenery.json`, beside the world's real file:
    a world reached through a link (`game/ambition_content/assets/worlds/`)
    keeps its cards in the map repository with it."""
    world = world.resolve()
    return world.with_name(world.stem + ".scenery.json")


def read(world: Path) -> dict[str, list[dict]]:
    path = path_for(world)
    if not path.is_file():
        return {}
    doc = json.loads(path.read_text())
    if doc.get("schema") != SCHEMA:
        raise SystemExit(f"{path}: schema {doc.get('schema')!r}, expected {SCHEMA!r}")
    return doc.get("rooms") or {}


def write(world: Path, rooms: dict[str, list[dict]], path: Path | None = None) -> None:
    """Write the world's card file (or `path`, a staged copy of it)."""
    path = path or path_for(world)
    rooms = {room: sorted(cards, key=lambda card: card["iid"]) for room, cards in sorted(rooms.items()) if cards}
    if not rooms:
        path.unlink(missing_ok=True)
        return
    # One card per line: a recipe edit is a readable diff, and the file stays
    # a fraction of the LDtk form's size.
    lines = [f'{{"schema": "{SCHEMA}",', ' "note": "Generated: Scene Composer recipes via `scenery apply`, and room generators. Do not edit.",', ' "rooms": {']
    for r, (room, cards) in enumerate(rooms.items()):
        lines.append(f"  {json.dumps(room)}: [")
        for c, card in enumerate(cards):
            comma = "," if c + 1 < len(cards) else ""
            lines.append("   " + json.dumps(card, sort_keys=True, separators=(",", ":")) + comma)
        lines.append("  ]" + ("," if r + 1 < len(rooms) else ""))
    lines.append(" }}")
    text = "\n".join(lines) + "\n"
    if not path.is_file() or path.read_text() != text:
        path.write_text(text)


def compact(entity: dict) -> dict:
    """A `SceneryCard` entity as this file holds it."""
    return {"iid": entity.get("iid"), "px": list(entity["px"]),
            "size": [entity.get("width"), entity.get("height")],
            "fields": {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []
                       if f.get("__value") is not None}}


def entity(card: dict) -> dict:
    """A card as an in-memory `SceneryCard` entity: what the readers of a
    room look at. Never written to a world: `detach` takes it out first."""
    return {"__identifier": IDENTIFIER, "iid": card["iid"], "px": list(card["px"]),
            "width": card["size"][0], "height": card["size"][1], "__pivot": [0, 0],
            "fieldInstances": [{"__identifier": name, "__value": value} for name, value in card["fields"].items()]}


def _ambition_layer(level: dict) -> dict | None:
    layers = [li for li in level.get("layerInstances") or [] if li.get("__type") == "Entities"]
    return next((li for li in layers if li.get("__identifier") == LAYER), layers[0] if layers else None)


def attach(project: dict[str, Any], world: Path) -> None:
    """Put the world's cards back in their rooms, in memory."""
    rooms = read(world)
    for level in project.get("levels") or []:
        cards = rooms.get(level.get("identifier"))
        layer = _ambition_layer(level) if cards else None
        if layer is not None:
            layer.setdefault("entityInstances", []).extend(entity(card) for card in cards)
    project[ATTACHED] = True


def detach(project: dict[str, Any], world: Path):
    """Take every card out of `project` and write the world's card file. A
    project read by `load_project` replaces the file's rooms; one read some
    other way adds its cards to the file. Returns `restore()`, which puts the
    project back as it was: a caller keeps using it after the write."""
    attached = bool(project.pop(ATTACHED, False))
    held = [(layer, layer.get("entityInstances")) for level in project.get("levels") or []
            for layer in level.get("layerInstances") or [] if "entityInstances" in layer]
    rooms = {} if attached else read(world)
    for level in project.get("levels") or []:
        cards = []
        for layer in level.get("layerInstances") or []:
            instances = layer.get("entityInstances") or []
            kept = [e for e in instances if e.get("__identifier") != IDENTIFIER]
            if len(kept) != len(instances):
                cards += [compact(e) for e in instances if e.get("__identifier") == IDENTIFIER]
                layer["entityInstances"] = kept
        if cards or attached:
            rooms[level["identifier"]] = cards
    if attached:
        names = {level["identifier"] for level in project.get("levels") or []}
        rooms = {room: cards for room, cards in rooms.items() if room in names}
    write(world, rooms)

    def restore() -> None:
        for layer, instances in held:
            layer["entityInstances"] = instances
        if attached:
            project[ATTACHED] = True
    return restore
