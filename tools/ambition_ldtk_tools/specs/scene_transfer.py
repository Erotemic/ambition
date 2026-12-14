"""Carry authored scenery placement from a Scene Composer recipe into room
authoring data.

The `hobford_*_layered.json` recipes in `tools/ambition_editor/scenes/` are
camera crops of one authored scene (see `hobford_layered.md` beside them).
Every decorative card carries a room-space position, a depth plane (Z, where 0
is the play plane and positive is toward the camera) and a scale. This module
turns those cards into `Prop` spec lines for a room generator, so the authored
depth becomes the `scenery_depth` field the card renderer reads
(`SpatialSceneryDepth` in `ambition_render`): the prop is placed on its own
physical depth plane in the 2.5D perspective renderer.

The coordinate mapping is the one the Scene Composer studies use:

* Scene X is room X.
* Scene Y counts up from the lower street while room Y counts down, so
  `room_y = valley_floor - scene_y`, where `valley_floor` is the room Y of the
  lower street (the scene's Y = 0).
* Scene Z is the card's depth plane and is carried unchanged.

The props are non-interactive decoration on their own depth planes. They are
never grounded on the room's collision surfaces and grow no interaction, so
distant scenery does not become walking or climbing space.

A card is skipped, and reported, when its band is in `skip_bands`, its category
is not `props`, or its target has no resolvable size. A skipped card is a
warning, not a refusal (ADR 0040): the rest still transfer.
"""
from __future__ import annotations

import json
from pathlib import Path

#: Bands that duplicate room content the generator already authors (the
#: architecture, fixtures and doors), or that belong to the parallax sky rather
#: than a depth plane inside the room.
DEFAULT_SKIP_BANDS = frozenset({
    "room-architecture", "room-fixtures", "room-doors",
    "play-ground", "play-plane", "sky",
})


def composer_size_fn(repo: Path):
    """Return a `size_fn(target) -> (w, h) | None` that reads the Scene
    Composer's asset registry — the same implementation the composer CLI and
    browser share (`asset_index.scene_authoring`) — so a transferred card keeps
    the dimensions its author composed. `repo` is the repository root."""
    repo = Path(repo)

    def size(target: str):
        try:
            import sys
            editor = repo / "tools" / "ambition_editor"
            if str(editor) not in sys.path:
                sys.path.insert(0, str(editor))
            from asset_index import scene_authoring as registry
            size = registry.asset(repo, target).get("size")
            return tuple(size) if size else None
        except Exception:
            return None

    return size


def recipe_scenery(recipe_path, *, valley_floor, size_fn,
                   skip_bands=DEFAULT_SKIP_BANDS, bounds=None, name_prefix=""):
    """`Prop` spec lines for a Scene Composer recipe's decorative scenery.

    `valley_floor` is the room Y of the lower street (the scene's Y = 0).
    `size_fn(target) -> (w, h) | None` resolves each target's natural size.
    `skip_bands` names the bands to leave to the room (or the parallax sky).
    `bounds`, when given, is the room's `(width, height)` in room-local pixels.
    A card whose whole rect does not fit inside `[0, width] x [0, height]` is
    skipped and reported. The room's authoring hygiene rejects any entity
    outside the level bounds, and a backdrop plane wider or taller than the
    room is scene material rather than an object-like room prop, so only the
    cards that compose the room's interior are carried.

    Returns `(lines, skipped)`: `lines` are `Prop` spec strings ready for a
    room's entity list; `skipped` is a list of `(card_id, reason)` pairs.
    """
    from district_kit import prop

    doc = json.loads(Path(recipe_path).read_text())
    lines, skipped = [], []
    for card in doc.get("cards", []):
        cid = card.get("id", "?")
        if card.get("category") != "props":
            continue  # characters and other non-scenery are not room props
        if card.get("band") in skip_bands:
            continue
        pos = card.get("pos")
        if not pos or len(pos) < 3:
            skipped.append((cid, "no position"))
            continue
        scene_x, scene_y, depth = pos[0], pos[1], pos[2]
        size = size_fn(card["target"])
        if not size:
            skipped.append((cid, f"{card['target']}: no resolvable size"))
            continue
        scale = card.get("scale", 1.0)
        w, h = size[0] * scale, size[1] * scale
        # The anchor is a normalized point of the untrimmed frame (v=0 top,
        # v=1 bottom) placed at the scene position. Scene Y counts up, room Y
        # down, so the card's room-space top edge is `valley_floor - scene_y`
        # minus the anchor's height above the card's bottom: `anchor_y * h`.
        anchor = card.get("anchor", [0.5, 1.0])
        anchor_x, anchor_y = anchor[0], anchor[1]
        room_x = scene_x - anchor_x * w
        room_y = valley_floor - scene_y - anchor_y * h
        if bounds is not None:
            # Match the authoring-hygiene bounds check: integer px and size
            # (`district_kit.entity` rounds them), whole rect inside the level.
            bw, bh = bounds
            px, py, pw, ph = round(room_x), round(room_y), round(w), round(h)
            if px < 0 or py < 0 or px + pw > bw or py + ph > bh:
                skipped.append((cid, f"rect {pw}x{ph} at ({px},{py}) outside room {bw}x{bh}"))
                continue
        lines.append(prop(f"{name_prefix}{cid}", card["target"],
                          room_x, room_y, w, h, scenery_depth=float(depth)))
    return lines, skipped