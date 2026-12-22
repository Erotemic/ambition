"""The checks that keep a room's art from lying about its play.

`play_cover.covers` (a prop drawn over the cast over a feature),
`scenery.front_over_play` (a card in front over a feature) and
`scenery.false_ground` (near ground drawn as a ledge where the room has no
walk). The art is a stub: `crowns` gives each card's opaque span per column.
"""

from ambition_ldtk_tools import play_cover, scenery


def level(entities=(), cells=None, width=20, height=10, grid=16):
    """A room `width` x `height` cells: a floor in its last row, and
    `cells` ((cx, cy) -> value) painted over it."""
    csv = [0] * (width * height)
    for cx in range(width):
        csv[(height - 1) * width + cx] = 1
    for (cx, cy), value in (cells or {}).items():
        csv[cy * width + cx] = value
    return {
        "identifier": "room", "pxWid": width * grid, "pxHei": height * grid,
        "layerInstances": [
            {"__identifier": "Collision", "__type": "IntGrid", "__gridSize": grid, "__cWid": width,
             "__cHei": height, "intGridCsv": csv, "entityInstances": []},
            {"__identifier": "Ambition", "__type": "Entities", "entityInstances": list(entities)},
        ],
    }


def entity(identifier, x, y, w, h, **fields):
    return {"__identifier": identifier, "iid": f"{identifier}-{x}-{y}", "px": [x, y], "width": w, "height": h,
            "fieldInstances": [{"__identifier": k, "__value": v} for k, v in fields.items()]}


def card(cid, x, y, w, h, depth, **fields):
    return {"type": "SceneryCard", "px": [x, y], "size": [w, h],
            "fields": {"id": cid, "kind": cid, "depth": depth, "plane": "xy", **fields}}


def solid(_art):
    """Opaque top to bottom in every column."""
    return [(0.0, 1.0)] * 8


def test_an_enclosure_over_a_pickup_covers_it_and_one_beside_it_does_not():
    pickup = entity("PickupSpawn", 40, 100, 20, 20, name="a coin")
    over = entity("Prop", 30, 90, 60, 40, kind="curtain", name="over", draw="Enclosure")
    beside = entity("Prop", 200, 90, 60, 40, kind="curtain", name="beside", draw="Enclosure")
    found = play_cover.covers(level([pickup, over, beside]), {}, set(), 0.5)
    assert [(what.split()[0], prop.split()[1]) for what, prop, _ in found] == [("PickupSpawn", "'over'")]


def test_a_prop_whose_sheet_is_over_the_cast_covers_hazard_cells():
    room = level([entity("Prop", 0, 120, 64, 24, kind="vault", draw="Structure")], cells={(1, 8): 5, (2, 8): 5})
    found = play_cover.covers(room, {}, {"vault"}, 0.5)
    assert len(found) == 1 and found[0][0].startswith("hazard cells")
    # Scenery behind the cast covers nothing: the renderer draws features over it.
    assert play_cover.covers(room, {}, set(), 0.5) == []


def test_the_over_cast_kinds_are_read_from_the_sheet_table():
    text = '"a": (),\n"b": (over: Cast),\n"c": (scale: 2.0, over: Cast),\n"d": (over: BackdropBodies),'
    assert play_cover.over_cast_kinds(text) == {"b", "c"}


def test_an_edge_exit_is_not_a_feature_and_a_door_is():
    assert not play_cover.is_feature(entity("LoadingZone", 0, 0, 16, 96, activation="EdgeExit"))
    assert play_cover.is_feature(entity("LoadingZone", 0, 0, 32, 64, activation="Interact"))


def test_a_front_card_over_a_hazard_hides_it_and_a_card_behind_does_not():
    room = level([entity("DamageVolume", 40, 128, 32, 16, name="pin")])
    front = card("bank", 0, 120, 100, 30, 40.0)
    back = card("wall", 0, 120, 100, 30, -40.0)
    assert [cid for cid, _ in scenery.front_over_play([front, back], room, solid)] == ["bank"]


def test_near_ground_rising_in_the_open_is_false_ground_and_ground_on_a_walk_is_not():
    # The floor's top is at y 144 (row 9).
    room = level(cells={(cx, 5): 2 for cx in range(12, 18)})  # a one-way shelf at y 80
    walks, columns = scenery.walk_tops(room), scenery.open_columns(room)
    ledge = card("mound", 0, 90, 96, 80, -40.0, skirt=100.0)  # crest 90, 54 over the floor
    shelf = card("shelf-art", 192, 80, 96, 80, -40.0, skirt=100.0)  # crest on the shelf's walk
    deep = card("far-hill", 0, 90, 96, 80, -400.0, skirt=100.0)  # far behind: background
    found = [cid for cid, _ in scenery.false_ground([ledge, shelf, deep], columns, walks, solid)]
    assert found == ["mound"]


def test_a_pillar_is_not_false_ground():
    room = level()
    pillar = card("column", 0, 20, 32, 140, -15.0, skirt=100.0)  # taller than wide
    assert scenery.false_ground([pillar], scenery.open_columns(room), scenery.walk_tops(room), solid) == []


def test_a_hanging_mass_cut_flat_at_its_top_is_crowned_up_past_every_view():
    ceiling = card("vault", 0, 100, 400, 200, -300.0)
    mesa = card("mesa", 0, 300, 400, 200, -300.0)
    near = card("vault", 0, 100, 400, 200, 40.0)  # in front: not crowned
    entities = [ceiling, mesa, near]
    heads = lambda art: (0.05, 0.1)  # every frame is cut flat at its top
    feet = lambda art: 0.98 if art["target"] == "mesa" else None  # the mesa has a cut foot too
    added = scenery.crown_the_cut(entities, (800, 600), heads, feet)
    assert added == ["vault~crown"]
    copy = entities[-1]
    (_, y), (_, tall) = copy["px"], copy["size"]
    clip = [float(v) for v in copy["fields"]["clip"].split(",")]
    band_top, band_bottom = y + clip[1] * tall, y + clip[3] * tall
    cut = 100 + 0.05 * 200
    # The band reaches up past a view's height (grown by depth) above the
    # room's top, and down over the card's own band, so no seam shows.
    assert band_top <= -scenery.COVER_VIEW[1]
    assert cut < band_bottom <= cut + 0.05 * 200 + 1e-6
    assert copy["fields"]["depth"] < ceiling["fields"]["depth"] and copy.get("_hung")


def test_the_view_draws_a_card_where_the_head_on_eye_puts_it_and_counts_the_holes():
    from PIL import Image

    from ambition_ldtk_tools import scenery_view

    room = level(width=40, height=22)  # 640 x 352, a floor in its last row
    solid_frame = Image.new("RGBA", (8, 8), (0, 200, 0, 255))
    read = lambda kind, frame: solid_frame
    # A backdrop over the left half of the room, at the play plane: no parallax.
    half = card("half", 0, 0, 320, 352, 0.0)
    picture = scenery_view.render([half], None, (320, 176), 352, read)
    assert picture.getpixel((round(100 * scenery_view.PIXELS), 50))[:3] == (0, 200, 0)
    assert picture.getpixel((round(500 * scenery_view.PIXELS), 50))[:3] == scenery_view.MAGENTA[:3]
    share = scenery_view.hole_share(picture, room, (320, 176), 352)
    assert 0.4 < share < 0.6
    # Far behind, the same card shrinks toward the view's centre.
    deep = card("half", 0, 0, 320, 352, -2000.0)
    picture = scenery_view.render([deep], None, (320, 176), 352, read)
    assert picture.getpixel((round(100 * scenery_view.PIXELS), 50))[:3] == scenery_view.MAGENTA[:3]
