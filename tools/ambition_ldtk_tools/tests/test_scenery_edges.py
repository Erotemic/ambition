"""A picture's straight cut is measured, seen when it shows, and closed."""
import json

import pytest

pytest.importorskip("numpy")
from PIL import Image, ImageDraw  # noqa: E402

from ambition_ldtk_tools import scenery_edges as edges  # noqa: E402

GREEN, GREY = (40, 160, 40, 255), (90, 90, 90, 255)


def hill(cut_left=True, cut_right=True, colour=GREEN):
    """A hill 200x100: a crown sloping to sheer sides, or to its foot."""
    image = Image.new("RGBA", (200, 100))
    left, right = (60 if cut_left else 100), (60 if cut_right else 100)
    ImageDraw.Draw(image).polygon([(0, 99), (0, left), (100, 0), (199, right), (199, 99)], fill=colour)
    return image


ART = {"hill": hill(), "slope": hill(False, False), "wall": Image.new("RGBA", (200, 100), GREY)}


def read(kind, frame=0):
    return ART[kind]


def cuts_of(finished=lambda kind: False):
    return edges.Cuts(read, is_finished=finished)


def card(cid, kind="hill", x=540, y=300, w=400, h=200, depth=-50.0, **more):
    return {"px": [x, y], "size": [w, h], "fields": {"id": cid, "kind": kind, "depth": depth, **more}}


def room(solid=()):
    cells = [0] * (92 * 50)
    for column, row in solid:
        cells[row * 92 + column] = 1
    return {"pxWid": 1472, "pxHei": 800, "layerInstances": [
        {"__identifier": "Collision", "__type": "IntGrid", "__gridSize": 16, "__cWid": 92, "intGridCsv": cells}]}


def shown(cards, level=None, cuts=None):
    return {(e["id"], e["side"]) for e in edges.exposed(cards, level or room(), read, cuts or cuts_of())}


def test_only_a_straight_side_is_a_cut():
    assert {side for side, *_ in edges.side_cuts(ART["hill"])} == {"left", "right"}
    assert edges.side_cuts(ART["slope"]) == []


def test_a_cut_shows_until_something_nearer_covers_it():
    assert shown([card("h")]) == {("h", "left"), ("h", "right")}
    # The room's ground over the left side, a nearer card over the right.
    rock = room([(c, r) for c in range(25, 45) for r in range(10, 40)])
    front = card("front", "wall", x=850, y=200, w=300, h=400, depth=-10.0)
    assert shown([card("h"), front], rock, cuts_of(lambda kind: kind == "wall")) == set()


def test_a_neighbour_of_the_same_look_is_no_edge():
    # Behind the cut stands the same colour: the eye sees one mass.
    assert ("h", "left") not in shown([card("back", x=200, w=1000, h=500, y=100, depth=-60.0), card("h")])


def test_a_straight_shape_is_noted_once_for_every_room(tmp_path):
    names = tmp_path / "art_edges.json"
    names.write_text(json.dumps({"finished": {"wa*": "a wall", "tablet": "stone"}}))
    is_finished = edges.finished(names)
    assert (is_finished("wall"), is_finished("tablet"), is_finished("hill")) == (True, True, False)
    assert shown([card("w", "wall")]) and not shown([card("w", "wall")], cuts=cuts_of(is_finished))


@pytest.mark.parametrize("flip", [False, True])
def test_a_mirror_closes_the_cut_and_moves_it_on(flip):
    cards = [card("h", flip_x=flip)]
    assert edges.carry_on(cards, {"h": {"left": 2, "lap": 4}}, cuts_of()) == []
    assert [c["fields"]["id"] for c in cards] == ["h", "h~left1", "h~left2"]
    assert [bool(c["fields"].get("flip_x")) for c in cards] == [flip, not flip, flip]
    assert {pair for pair in shown(cards) if pair[0] in ("h", "h~left1")} == {("h", "right")}


def test_carry_on_reports_a_side_that_is_not_cut():
    assert edges.carry_on([card("s", "slope")], {"s": {"left": 1}, "gone": {"right": 1}}, cuts_of()) == ["s left", "gone right"]


def test_a_skirt_shows_its_sides_under_any_picture():
    """The slope has no cut of its own; the row it stands on, carried down, does."""
    bare = card("s", "slope", h=100)
    assert shown([bare]) == set()
    assert shown([card("s", "slope", h=100, skirt=300.0, foot=0.98)]) == {("s", "skirt left"), ("s", "skirt right")}


def test_the_ground_hides_a_cut_behind_the_play_and_not_one_before_it():
    rock = room([(c, r) for c in range(92) for r in range(10, 50)])
    assert shown([card("h", depth=-50.0)], rock) == set()
    assert shown([card("h", depth=40.0)], rock) == {("h", "left"), ("h", "right")}


def test_a_part_of_a_room_is_a_room_of_its_own():
    from ambition_ldtk_tools import scenery

    grid = [0] * 24
    grid[2 * 6 + 3] = 1
    level = {"identifier": "r", "worldX": 100, "worldY": 200, "pxWid": 96, "pxHei": 64, "layerInstances": [
        {"__identifier": "Collision", "__gridSize": 16, "__cWid": 6, "__cHei": 4, "intGridCsv": grid, "entityInstances": []},
        {"__identifier": "Ambition", "__gridSize": 16, "__cWid": 6, "__cHei": 4, "entityInstances": [
            {"px": [50, 40], "width": 16, "height": 16}, {"px": [0, 0], "width": 16, "height": 16}]}]}
    part = scenery.cut_level(level, (32, 16, 64, 48))
    assert (part["worldX"], part["worldY"], part["pxWid"], part["pxHei"]) == (132, 216, 64, 48)
    collision, things = part["layerInstances"]
    assert (collision["__cWid"], collision["__cHei"]) == (4, 3)
    assert [n for n, v in enumerate(collision["intGridCsv"]) if v] == [1 * 4 + 1]
    assert [e["px"] for e in things["entityInstances"]] == [[18, 24]]
