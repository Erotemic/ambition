"""The air of a world: what a study has in its play layer is no route of the room."""
import json

import pytest

from ambition_ldtk_tools.scenery import resolve

AIR = {"depth": 420, "haze": 0.4, "least": 0.3, "color": "#f0c4bc", "leave": ["ledge-plants"]}


class Sizes:
    def __call__(self, target):
        return (100, 50)

    def role(self, target):
        return {"mesa": "terrain", "cactus": "foreground"}.get(target, "middle")


@pytest.fixture
def cards(tmp_path):
    study = [("mesa", 0, 0), ("ladder", 0, 0), ("cactus", 0, 0), ("ridge", 0, -600), ("ledge", 0, -600)]
    (tmp_path / "study.json").write_text(json.dumps({"cards": [
        {"id": target, "target": target, "pos": [100, y, z], "tint": "#808080",
         "band": "ledge-plants" if target == "ledge" else "land"} for target, y, z in study]}))

    def of(**row):
        found, left_out = resolve({"room": "r", "recipe": "study", "origin": [0, 0], "recede_play_plane": 40, **row}, Sizes(), tmp_path)
        return {e["fields"]["id"]: e["fields"] for e in found}, {cid for cid, _ in left_out}
    return of


def test_land_goes_back_into_the_air_and_man_made_pieces_go(cards):
    fields, left_out = cards(air=AIR)
    assert left_out == {"ladder", "ledge"}
    assert (fields["mesa"]["depth"], fields["mesa"]["haze"], fields["mesa"]["haze_color"]) == (-420.0, 0.4, "#f0c4bc")
    assert fields["ridge"]["haze"] >= 0.3
    assert fields["cactus"]["depth"] == -40.0, "a plant stands just behind the play"


def test_a_room_can_keep_a_piece_and_a_world_without_air_is_as_it_was(cards):
    assert "ladder" in cards(air=AIR, include_ids=["ladder"])[0]
    fields, left_out = cards()
    assert not left_out
    assert {f["depth"] for cid, f in fields.items() if cid in ("mesa", "ladder", "cactus")} == {-40.0}


def test_a_second_recipe_in_a_world_without_air(cards):
    fields, _ = cards(extra_recipes=[{"recipe": "study", "origin": [900, 0], "id": "again"}])
    assert "mesa" in fields
