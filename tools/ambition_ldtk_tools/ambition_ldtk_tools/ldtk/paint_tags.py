"""The tags of a layer definition that the game reads (`uiFilterTags`).

`editor`: its tiles are for the person who edits, and the game never draws them.
`back`: behind doors and ladders. `front`: in front of bodies.
"""

from __future__ import annotations

from typing import Any

EDITOR_ONLY = "editor"


def mark_editor_only(layer: dict[str, Any]) -> bool:
    """Keep the tiles of `layer` out of the game. True when that is new."""
    tags = layer.setdefault("uiFilterTags", [])
    if EDITOR_ONLY in tags:
        return False
    tags.append(EDITOR_ONLY)
    return True
