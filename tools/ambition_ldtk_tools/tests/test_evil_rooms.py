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


def test_each_castle_poster_hangs_on_a_plain_bay():
    # A poster with no wall behind it hangs in the air.
    rooms = ("castle_godwin_gatehouse", "castle_godwin_barracks", "castle_godwin_tower", "castle_godwin_great_hall")
    hung = 0
    for level in levels("evil"):
        if level["identifier"] not in rooms:
            continue
        props = [(fields(e)["kind"], e["px"], (e["width"], e["height"])) for e in entities(level) if e["__identifier"] == "Prop"]
        plain = [(px, size) for kind, px, size in props if "bay_plain" in kind]
        for kind, (x, y), (w, h) in props:
            if "poster" in kind:
                hung += 1
                assert any(bx <= x and x + w <= bx + bw and by <= y and y + h <= by + bh for (bx, by), (bw, bh) in plain), (level["identifier"], kind, x, y)
    assert hung >= 8


def test_the_bays_of_a_castle_room_touch():
    for level in levels("evil"):
        bays = sorted((e["px"][1], e["px"][0], e["width"], e["height"]) for e in entities(level)
                      if e["__identifier"] == "Prop" and "_bay_" in f'{fields(e)["kind"]}_' and fields(e)["kind"].startswith("castle_"))
        rows = {}
        for y, x, w, h in bays:
            rows.setdefault((y, h), []).append((x, w))
        for row in rows.values():
            assert row[0][0] == 0 and row[-1][0] + row[-1][1] == level["pxWid"], (level["identifier"], row)
            assert all(a[0] + a[1] == b[0] for a, b in zip(row, row[1:])), (level["identifier"], row)
        for (y, h), (below, _) in zip(sorted(rows), sorted(rows)[1:]):
            assert y + h == below, level["identifier"]


def placed(world: str) -> set[str]:
    return {who for level in levels(world) for e in entities(level) if (who := fields(e).get("character_id"))}


def catalog(who: str) -> str:
    return (ROOT / f"game/ambition_content/assets/data/characters/{who}.ron").read_text()


def test_each_dog_and_wolf_wears_booties():
    dogs = [who for who in placed("evil") if '"quadruped"' in catalog(who) and ('"dog"' in catalog(who) or '"wolf"' in catalog(who))]
    assert "npc_evil_spectral_wolf" in dogs and "npc_evil_attack_hound" in dogs
    assert [who for who in dogs if "_booties_spritesheet.ron" not in catalog(who)] == []


def test_the_people_wear_the_armband():
    recipes = ROOT / "tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/townsfolk"
    if not recipes.exists():
        pytest.skip("the sprite submodule is not here")
    made = {who: recipes / f'{who.removeprefix("npc_")}.chargen.yaml' for who in placed("evil")}
    bare = {who for who, recipe in made.items() if recipe.exists() and "sleeve_band_mark: castle_godwin" not in recipe.read_text()}
    # Quill is a prisoner of the castle.
    assert bare == {"npc_castle_quill"}


def test_the_crypt_gate_is_a_door_at_both_ends():
    zones = {fields(e).get("id"): (fields(e), e) for level in levels("evil") for e in entities(level) if e["__identifier"] == "LoadingZone"}
    for here, there in (("moor_crypt_stair", "crypt_up"), ("crypt_up", "moor_crypt_stair")):
        assert (zones[here][0]["activation"], zones[here][0]["target_zone"]) == ("Door", there)
