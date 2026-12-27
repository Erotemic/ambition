"""What each room of the Evil dimension keeps, in the maps that ship."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
WORLDS = ROOT / "game/ambition_map_assets/ambition_content/worlds"


def levels(world: str) -> list[dict]:
    path = WORLDS / f"{world}.ldtk"
    if not path.exists():
        pytest.skip("the map submodule is not here")
    return json.loads(path.read_text())["levels"]


def fields(of: dict) -> dict:
    return {f["__identifier"]: f["__value"] for f in of["fieldInstances"]}


def entities(level: dict):
    for layer in level["layerInstances"]:
        yield from layer["entityInstances"]


def songs(world: str) -> set[str]:
    return {fields(level).get("music_track") for level in levels(world)}


def test_no_room_plays_a_song_of_the_fantasy_dimension():
    # Hobford's tune is a happy one. The dark one belongs to both dimensions.
    assert songs("evil") & songs("fantasy") <= {"vault_in_the_dark"}
