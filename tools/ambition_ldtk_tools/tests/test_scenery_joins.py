"""A room carries its neighbour's scenery across their shared edge."""
from ambition_ldtk_tools.scenery import _side_offset, ground_tops, join_neighbour, shared_edges


def zone(zid, px, target_room, target_zone, size=(16, 96)):
    fields = {"id": zid, "activation": "EdgeExit", "target_room": target_room, "target_zone": target_zone}
    return {"__identifier": "LoadingZone", "px": list(px), "width": size[0], "height": size[1],
            "fieldInstances": [{"__identifier": k, "__value": v} for k, v in fields.items()]}


def level(name, x, y, w, h, *zones, csv=None):
    layer = {"__identifier": "Collision", "__type": "IntGrid", "__gridSize": 16, "__cWid": w // 16, "__cHei": h // 16,
             "intGridCsv": csv or [0] * (w // 16 * (h // 16)), "entityInstances": list(zones)}
    return {"identifier": name, "worldX": x, "worldY": y, "pxWid": w, "pxHei": h, "layerInstances": [layer]}


WEST = level("west", 0, 100, 320, 160, zone("out", (304, 0), "east", "in"))
EAST = level("east", 320, 0, 640, 320, zone("in", (0, 100), "west", "out"))


def card(cid, x, y=0, w=100, h=50, depth=-10.0):
    return {"px": [x, y], "size": [w, h], "fields": {"id": cid, "depth": depth}}


def test_a_shared_edge_is_found_once_at_its_place_in_the_world():
    assert shared_edges({"levels": [WEST, EAST]}) == [{"left": "west", "right": "east", "x": 320, "floor": 196}]
    apart = level("east", 400, 0, 640, 320, zone("in", (0, 100), "west", "out"))
    assert shared_edges({"levels": [WEST, apart]}) == []


def test_the_neighbours_cards_keep_their_place_in_the_world():
    offset = _side_offset(EAST, WEST)
    assert offset == (-320, 100, -1)
    own = [card("near", 40), card("far", 400)]
    left_out = join_neighbour(own, [card("lake", 260, 20), card("hill", 600, 20)], offset, 200, "west", (640, 320))
    assert [cid for cid, _ in left_out] == ["near"]
    # The lake stood at world (260, 120): here that is (-60, 120).
    assert [(e["fields"]["id"], e["px"]) for e in own] == [("far", [400, 0]), ("west/lake", [-60, 120])]


def test_the_ground_followed_is_its_surface_not_the_mine_under_it():
    # Three columns of four cells: solid over a mine, a deck over a valley, a rise.
    csv = [0, 0, 1,
           1, 2, 1,
           0, 0, 1,
           1, 1, 1]
    assert ground_tops(level("hill", 0, 0, 48, 64, csv=csv), 16) == [16.0, 48.0, 0.0]


def test_a_join_can_keep_the_rooms_own_distance():
    own = [card("near", 40), card("range", 40, depth=-1500.0)]
    join_neighbour(own, [card("tree", 260), card("sky", 260, depth=-1500.0)], _side_offset(EAST, WEST), 200, "west",
                   (640, 320), keep_behind=-1000)
    assert [e["fields"]["id"] for e in own] == ["range", "west/tree"]


def test_a_join_can_take_one_level_of_a_two_level_room():
    own = [card("high", 40, 10), card("low", 40, 260)]
    join_neighbour(own, [card("crown", 260, -90), card("root", 260, 160)], _side_offset(EAST, WEST), 200, "west",
                   (640, 320), below=150)
    assert [e["fields"]["id"] for e in own] == ["high", "west/root"]


def test_a_room_over_another_carries_its_landscape_and_can_keep_a_card():
    ridge, yard = level("ridge", 0, 0, 640, 160), level("yard", 320, 160, 320, 160)
    offset = _side_offset(ridge, yard)
    assert offset == (320, 160, 1)
    assert _side_offset(yard, ridge) == (-320, -160, -1)
    own = [card("hill", 100), card("cliff", 500), card("wall", 500)]
    join_neighbour(own, [card("falls", 60, 20)], offset, 300, "yard", (640, 160), keep_ids=("wall",))
    assert [(e["fields"]["id"], e["px"]) for e in own] == [("hill", [100, 0]), ("wall", [500, 0]), ("yard/falls", [380, 180])]
