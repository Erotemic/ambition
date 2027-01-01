"""The text on a sign, which is another entity than the sign.

The words of a board are `DebugLabel`s whose middle is inside the box of the
board: the game paints them by that rule. So the text belongs to the smallest
prop that holds it, and moves with that prop. A wall behind a sign does not take
the words of the sign.
"""

from __future__ import annotations

#: A prop no larger than this is a sign: its text is copied and removed with it.
#: A larger one is a building or a wall, and what is written there stays.
SIGN_AREA = 400 * 240


def _fields(entity: dict) -> dict:
    return {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}


def holders(level: dict) -> dict[str, str]:
    """The prop that each text of a level is on, by iid. Free text is not here."""
    entities = [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []]
    props = sorted((e for e in entities if e["__identifier"] == "Prop"), key=lambda e: e["width"] * e["height"])
    out = {}
    for label in entities:
        if label["__identifier"] != "DebugLabel" or not _fields(label).get("text"):
            continue
        x, y = label["px"][0] + label["width"] / 2, label["px"][1] + label["height"] / 2
        on = next((p for p in props if p["px"][0] <= x <= p["px"][0] + p["width"]
                   and p["px"][1] <= y <= p["px"][1] + p["height"]), None)
        if on:
            out[label["iid"]] = on["iid"]
    return out


def expand(level: dict, ops: list[dict], lines: list[str]) -> list[dict]:
    """Add to the move, the copy and the removal of a prop those of its text."""
    kinds = ("move_prop", "copy_prop", "remove_prop")
    if not any(op["op"] in kinds for op in ops):
        return ops
    entities = {e["iid"]: e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []}
    texts: dict[str, list[str]] = {}
    for label, prop in holders(level).items():
        texts.setdefault(prop, []).append(label)
    out = []
    for op in ops:
        out.append(op)
        prop = entities.get(op.get("iid")) if op["op"] in kinds else None
        if prop is None or op["iid"] not in texts:
            continue
        if op["op"] != "move_prop" and prop["width"] * prop["height"] > SIGN_AREA:
            continue
        for label in texts[op["iid"]]:
            # One that the author moves or removes alone keeps that edit.
            if op["op"] != "copy_prop" and any(o.get("iid") == label and o["op"] in ("move_prop", "remove_prop") for o in ops):
                continue
            lines.append(f"{label}: the text of {op['iid']}, goes with it")
            out.append({"op": "move_prop", "iid": label, "with": op["iid"]} if op["op"] == "move_prop" else {**op, "iid": label})
    return out
