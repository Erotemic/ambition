"""The parts the gate districts' room generators share.

`pirate_port/make_specs.py` and `ninja_village/make_specs.py` write each room
of their district as an `area create` spec and, with `--apply`, make the rooms
in the district's own world file. This module writes the spec text (one
entity a line) and runs the tool.

The robot's numbers (`platformer_defaults.ron`, measured in the game): a jump
rises 83 px, a jump and a double jump 139 px, a run is 270 px/s, the body is
30 x 48. A step up of 64 px or less is one jump.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

from ambition_ldtk_tools.ldtk.paths import default_worlds_dir  # noqa: E402

WORLDS = default_worlds_dir()
SANDBOX_LDTK = WORLDS / "sandbox.ldtk"
HALL_OF_BOSSES_LDTK = WORLDS / "hall_of_bosses.ldtk"
HUB_ROOM = "central_hub_complex"
WALL = 16


def _value(v) -> str:
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, float):
        return f"{v:.1f}" if v == int(v) else repr(v)
    if isinstance(v, int):
        return str(v)
    return '"' + str(v).replace('"', '\\"') + '"'


def entity(etype, x, y, w, h, **fields) -> str:
    field_text = ", ".join(f"{k}: {_value(v)}" for k, v in fields.items())
    return f'( type: "{etype}", px: [{round(x)}, {round(y)}], size: [{round(w)}, {round(h)}], fields: ( {field_text} ) ),'


def _exact(y):
    """A top between two rows of cells stays a surface of its own, with no
    colour: the art draws it. As cells it rounded up, and a body stood as much
    as 14 over the picture."""
    return {"color": "#00000000"} if y % 16 else {}


def solid(name, x, y, w, h):
    return entity("Solid", x, y, w, h, name=name, **_exact(y))


def ledge(name, x, y, w, *, drawn=True):
    """A one-way platform whose top is at `y`. `drawn=False`: the art of the
    room draws it, and it is clear."""
    return entity("OneWayPlatform", x, y, w, 16, name=name, **({} if not drawn else _exact(y)), **({} if drawn else {"color": "#00000000"}))


def breakable_wall(id, x, y, w, h, look="", hp=3, name=None, **feedback):
    """A solid wall that breaks after `hp` hits and stays broken in the save
    (`respawn: Persistent`). `id` keys the save: it must be unique in the
    world file and stay the same each time the room is made. `look` is the
    prop sheet that draws it; empty draws the generic breakable sprite."""
    return entity("BreakablePlatform", x, y, w, h, id=id, name=name or id.replace("_", " "),
                  max_hp=float(hp), respawn="Persistent", collision="Solid", trigger="OnHit", look=look, **feedback)


def breakable_prop(id, look, x, floor, w, h, **policy):
    """Place a breakable prop on the floor."""
    return entity("Prop", x, floor - h, w, h, id=id, kind=look, breakable=True, **policy)


def door(zone, name, x, floor, to_room, to_zone, bidirectional=True):
    """A door standing on `floor`, its left at `x`."""
    return entity("LoadingZone", x, floor - 96, 48, 96, id=zone, name=name, activation="Door",
                  target_room=to_room, target_zone=to_zone, bidirectional=bidirectional)


def pad(zone, name, x, floor):
    """An arrival pad: a zone that a way in names and that leads nowhere."""
    return entity("LoadingZone", x, floor - 96, 48, 96, id=zone, name=name, activation="Door",
                  target_room="", target_zone="", bidirectional=False)


def edge(zone, name, x, floor, to_room, to_zone, h=96, *, open_from=None):
    """Use open_from for a continuous crossing from that height to the floor."""
    top = floor - h if open_from is None else open_from
    fields = {} if open_from is None else {"presentation": "Continuous"}
    return entity("LoadingZone", x, top, WALL, floor - top, id=zone, name=name, activation="EdgeExit",
                  target_room=to_room, target_zone=to_zone, bidirectional=True, **fields)


def start(rid, x, floor):
    return entity("PlayerStart", x - 14, floor - 46, 28, 46, name=f"{rid}_spawn")


def resident(character, dialogue, x, floor, brain="stand_still", w=32, h=64, present_when=None, id=None, facing=None, patrol_radius=None):
    """A resident who stands at `x` on `floor` and talks: `dialogue` is the
    Yarn node. With `present_when` (a world-flag condition, such as
    `world.flag_set a and not world.flag_set b`), the resident is in the room
    only while it is true. `id` is for a scene that names this one body among
    others of its character. `facing` ("Left" or "Right", the default) is where
    the resident looks when nothing else turns them."""
    fields = {key: value for key, value in (("present_when", present_when), ("id", id), ("facing", facing)) if value}
    if patrol_radius is not None:
        fields["patrol_radius"] = patrol_radius
    return entity("NpcSpawn", x - w // 2, floor - h, w, h, character_id=character, prompt="Talk",
                  dialogue_id=dialogue, brain_override=brain, **fields)


def sign(name, x, y, text, w=360):
    """A line of writing with its middle over `x`."""
    return entity("DebugLabel", x - w // 2, y, w, 24, name=name, text=text, category="Custom")


def prop(name, kind, x, y, w, h, **fields):
    return entity("Prop", x, y, w, h, name=name, kind=kind, **fields)


def supports(x, y, w, h, rails=True, clip=False):
    """The posts, braces and railings of the walks in the box: `area create`
    derives them from the room's cells onto its Structure layer
    (`ambition_ldtk_tools.area.structure.derive_supports`). It is not an
    entity: a built structure is cells, not a prop. With `clip`, only the
    part of a walk in the box is built (a deck that runs on into a roof)."""
    clipped = ", clip: true" if clip else ""
    return f'( type: "Supports", px: [{round(x)}, {round(y)}], size: [{round(w)}, {round(h)}], fields: ( rails: {str(rails).lower()}{clipped} ) ),'


def water(wid, x, y, w, h):
    return entity("WaterVolume", x, y, w, h, id=wid, name=wid.replace("_", " "))


def paint_text(paints) -> str:
    """The spec lines that paint IntGrid cells as part of making the room:
    each of `paints` is `(layer, value, (x, y), (w, h))`, value a number or
    the layer's value name. Paint here, not after `area create`, and the room
    made alone (`level regenerate`) is whole."""
    if not paints:
        return ""
    rows = ",\n        ".join(
        f'(layer: "{layer}", value: {_value(value)}, px: [{round(x)}, {round(y)}], size: [{round(w)}, {round(h)}])'
        for layer, value, (x, y), (w, h) in paints
    )
    return f"\n    intgrid: (paint: [\n        {rows},\n    ]),"


#: The box of a corbel (`shelf_corbels.py`), and how far it goes up behind the
#: ledge.
CORBEL_W, CORBEL_H, CORBEL_UP = 20, 27, 7


def _bare_ledges(entities, only=None):
    """The ledges that nothing holds, as (x, y, w, h), and the room's solids: no
    solid touches the ledge, no prop comes to it from below or from the side,
    and no `supports` box has it."""
    import re

    boxes = [(m[1], *(int(m[i]) for i in range(2, 6)), line)
             for line in entities for m in [re.search(r'type: "(\w+)", px: \[(-?\d+), (-?\d+)\], size: \[(\d+), (\d+)\]', line)] if m]

    def holds(kind, x, y, w, h, ledge_box):
        lx, ly, lw, lh = ledge_box
        if not (x < lx + lw + 4 and lx - 4 < x + w and y < ly + lh + 4 and ly - 4 < y + h):
            return False
        if kind in ("Solid", "Supports"):
            return True
        behind = x <= lx + 4 and x + w >= lx + lw - 4 and y <= ly - 20 and y + h >= ly + 40
        return kind == "Prop" and not behind and y + h > ly + lh + 8

    bare = []
    for kind, x, y, w, h, line in boxes:
        name = re.search(r'name: "([^"]*)"', line)
        if kind != "OneWayPlatform" or only is not None and (not name or name[1] not in only):
            continue
        # The room's art draws a clear one, and what holds it.
        if '"#00000000"' in line:
            continue
        if not any(holds(k, *box, (x, y, w, h)) for k, *box, other in boxes if other is not line):
            bare.append((x, y, w, h))
    return bare, [box[1:5] for box in boxes if box[0] == "Solid"]


def held(entities, look, *, only=None):
    """`entities`, with two corbels of `look` ("oak", "stone" or "steel") under
    each ledge that nothing holds. Use it for a room with a wall behind its
    ledges. `only`: the names of the ledges to look at."""
    out = []
    for x, y, w, _h in _bare_ledges(entities, only)[0]:
        inset = 10 if w < 160 else 22
        out += [prop(f"corbel {at} {y}", f"shelf_corbel_{look}", at, y + CORBEL_UP, CORBEL_W, CORBEL_H, draw="Structure")
                for at in (x + inset, x + w - inset - CORBEL_W)]
    return [*out, *entities]


def posted(entities, *, only=None):
    """`entities`, with posts (`supports`) from each ledge that nothing holds
    down to the ground under it: for a room with no wall behind its ledges."""
    bare, solids = _bare_ledges(entities, only)
    out = []
    for x, y, w, h in bare:
        grounds = [sy for sx, sy, sw, _sh in solids if sy > y + h and sx < x + w and x < sx + sw]
        if grounds:
            out.append(supports(x, y, w, min(grounds) - y, rails=False))
    return [*entities, *out]


def _without_superseded(rid, entities):
    """`entities` less the decorative props that the room's spatial scenery
    replaces (`ambition_ldtk_tools.scenery`, the `replaces` of its row)."""
    import re

    from ambition_ldtk_tools.scenery import superseded_kinds

    kinds = superseded_kinds(rid)
    if not kinds:
        return list(entities)

    def superseded(line):
        if not line.lstrip().startswith('( type: "Prop"') or "breakable: true" in line:
            return False
        match = re.search(r'kind: "([^"]+)"', line)
        return bool(match) and match.group(1) in kinds

    return [line for line in entities if not superseded(line)]


def room(rid, entities, *, at, size, biome, music, bg, title=None, generator, zoom=None, extra="", dangerous=False,
         parallax_theme=None, backdrop=None, paint=(), area=None, camera=None, view_lift=0):
    """The spec text of a room: its camera and title are added here.

    `area`: the room that this level is a part of, when several levels make
    one room (their `activeArea`). One level of the area states its look and
    music; the others give None for `biome` and `music`.

    `camera`: more fields of the level's `CameraZone`.

    `paint`: the room's IntGrid cells, as `paint_text` takes them.

    `dangerous`: the room is out of town, where an NPC on the player's side
    joins the player's fights (`RoomMetadata::dangerous`).

    `view_lift`: how far over the body the camera looks (world px), so a
    street shows less of the ground under it.

    Set `parallax_theme` when the room uses a different terrain theme from
    its biome.

    `backdrop`: the recipe of `room_themes.json` that stands behind the room,
    when it is not that of the theme. An indoor room whose windows are openings
    names what is outside here, and keeps its indoor theme.
    """
    world_x, world_y = at
    w, h = size
    entities = _without_superseded(rid, entities)
    cam = {**({"zoom": zoom} if zoom else {}), **(camera or {})}
    if view_lift:
        cam["target_offset_y"] = -view_lift
    looks = "".join(f'\n    {key}: "{value}",' for key, value in (
        ("biome", biome), ("parallax_theme", parallax_theme or biome), ("backdrop", backdrop), ("music_track", music)) if value)
    danger = "\n    dangerous: true," if dangerous else ""
    body = list(entities) + [entity("CameraZone", 0, 0, w, h, id=f"{rid}_camera", name=f"{rid}_camera", mode="Default", **cam)]
    if title:
        body.append(sign(f"{rid}_title", w // 2, 40, title, min(900, w - 140)))
    text = "\n        ".join(body)
    return f"""// Written by {generator}. Change the script, not this file.
(
    id: "{area or rid}",
    level_id: "{rid}",
    world_x: {world_x},
    world_y: {world_y},
    px_wid: {w},
    px_hei: {h},
    fill_collision: "empty",
    bg_color: "{bg}",{looks}{danger}{extra}{paint_text(paint)}
    entities: [
        {text}
    ],
    connect_to: [],
)
"""


#: The rooms `make_rooms` made in this run, by the real path of their world.
_MADE: dict[Path, set[str]] = {}


def run(*args) -> tuple[int, str]:
    done = subprocess.run([sys.executable, "-m", "ambition_ldtk_tools", *args], cwd=TOOLS, capture_output=True, text=True)
    print(done.stdout + done.stderr)
    # A generator paints and adds entities into its rooms after it makes them.
    # That is still the generator's work, so its record follows it; otherwise
    # the next run would take the generator's own steps for a hand edit.
    for arg in args:
        if str(arg).endswith(".ldtk") and (world := Path(arg).resolve()) in _MADE:
            from ambition_ldtk_tools import generated_record

            generated_record.record(world, _MADE[world])
    return done.returncode, done.stdout + done.stderr


def ensure_world(world: Path, uid_offset: int) -> int:
    """Scaffold the world file when it is not there yet."""
    if not world.exists():
        code, _ = run("world", "init", str(world), "--source", str(SANDBOX_LDTK), "--uid-offset", str(uid_offset))
        if code:
            return code
    return 0


def _let_the_art_draw_ledges(world: Path) -> int:
    """Give the surfaces of `world` the field that says so (`_exact`)."""
    for surface in ("Solid", "OneWayPlatform"):
        code, out = run("def", "update-entity", surface, str(world), "--add-field", "color:String:", "--in-place")
        if code and "already" not in out:
            return code
    return 0


def selected_rooms(argv=None) -> set[str] | None:
    """The rooms a generator run is limited to: `--rooms=a,b` on its command
    line (every district generator takes it, through `make_rooms`), or None
    for all of them."""
    for arg in sys.argv[1:] if argv is None else argv:
        if arg.startswith("--rooms="):
            return {room for room in arg.split("=", 1)[1].split(",") if room}
    return None


def make_rooms(world: Path, specs: list[Path], keep_position: bool = False, overwrite_hand_edits: bool = False,
               rooms: set[str] | None = None) -> int:
    """Make each room again from its spec. Each room's doors name the other
    rooms, so the world is whole only after the last one: until then it is
    enough that each was written. `keep_position`: a room that exists stays
    where the LDtk editor has it (`area create --keep-position`).

    `rooms` (default: the run's `--rooms=`) limits the run to those rooms; the
    others are left as they are. The generator's later steps still run, and
    they are written to be repeated (a guarded entity add, a paint), so the
    rooms made come out whole: `level regenerate` is this.

    A room edited in LDtk since this generator last wrote it is not replaced
    (`ambition_ldtk_tools.generated_record`): `area create` refuses, and the
    run stops before it writes another room. A room that is LDtk-owned is
    skipped. After the last room, each room is recorded as it is now: only
    then are the doors of the later rooms in it."""
    from ambition_ldtk_tools import generated_record
    from ambition_ldtk_tools import ron_parse

    keep = ["--keep-position"] if keep_position else []
    if overwrite_hand_edits or "--overwrite-hand-edits" in sys.argv[1:]:
        keep.append("--overwrite-hand-edits")
        overwrite_hand_edits = True
    owned = set(generated_record.load(world)["ldtk_owned"])
    made = []
    texts = {path: path.read_text() for path in specs}
    level_ids = {path: str(ron_parse.load(texts[path])["level_id"]) for path in specs}
    rooms = selected_rooms() if rooms is None else rooms
    if rooms is not None:
        specs = [path for path in specs if level_ids[path] in rooms]
        if not specs:
            # The rooms asked for are another world's (a generator may make
            # rooms in several), or none of this generator's.
            return 0
    now = dict(generated_record.status(world)) if world.exists() and not overwrite_hand_edits else {}
    edited = [level_ids[path] for path in specs if now.get(level_ids[path]) == "HAND-EDITED"]
    if edited:
        print(f"refused: edited in LDtk since the generator wrote them: {', '.join(edited)}", file=sys.stderr)
        print("  keep an edit: `python -m ambition_ldtk_tools level ownership adopt <level> --ldtk <world>`", file=sys.stderr)
        print("  discard it: run the generator with --overwrite-hand-edits", file=sys.stderr)
        return 1
    if any("#00000000" in texts[path] for path in specs):
        if code := _let_the_art_draw_ledges(world):
            return code
    for path in specs:
        if level_ids[path] in owned:
            print(f"skip {level_ids[path]}: LDtk-owned ({generated_record.record_path(world).name})")
            continue
        # Each room is written without the world's repair and validation;
        # the world is repaired and validated once, after the last room (each
        # took about 15 s of a room's 17, so a 48-room run spent 12 minutes
        # checking worlds that were about to change again).
        code, out = run("area", "create", str(path), "--ldtk", str(world), "--replace-existing", "--no-repair", *keep)
        if code != 0 and "wrote new level" not in out and "replaced level" not in out:
            return code
        made.append(level_ids[path])
    if made:
        code, _ = run("repair", str(world), "--in-place")
        if code != 0:
            return code
        code, _ = run("validate", str(world))
        if code != 0:
            return code
    _MADE.setdefault(world.resolve(), set()).update(made)
    generated_record.record(world, made, {level_ids[p]: generated_record.spec_generator(texts[p]) for p in specs})
    return 0


def add_entities(yaml_text: str, ldtk: Path, scratch: Path, *, unless: str | None = None) -> int:
    """`entity add` of `yaml_text` into `ldtk`, unless `unless` is already in
    the file (an id the yaml adds)."""
    if unless and unless in ldtk.read_text():
        return 0
    scratch.write_text(yaml_text)
    code, _ = run("entity", "add", str(scratch), "--ldtk", str(ldtk), "--in-place")
    scratch.unlink()
    return code


def paint(world: Path, room_id: str, layer: str, value: int, x: int, y: int, w: int, h: int) -> int:
    """Paint cells after `make_rooms`. Prefer `room(..., paint=...)`, which
    makes the cells part of the room's spec; a step here is still run again
    by every run, `--rooms=` ones included."""
    code, _ = run("intgrid", "paint", "--ldtk", str(world), "--level", room_id, "--layer", layer,
                  "--value", str(value), "--px", f"{x},{y}", "--size", f"{w},{h}", "--no-repair")
    return code
