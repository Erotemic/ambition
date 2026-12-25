#!/usr/bin/env python3
"""Every authored loading zone leads somewhere, and no area is a one-way trap.

The room graph is built from `LoadingZone` entities: each one with a
`target_room` + `target_zone` becomes ONE DIRECTED edge, plus the reverse when
it authors `bidirectional`. `RoomSet::try_from_parts` drops an edge whose target
names no room and prints `room graph warning: LoadingZone '<room>:<zone>'
targets unknown room '<id>'` to stderr -- a warning nobody reads during a
build, on a door that then goes nowhere.

MEASURED 2026-09-05 across the four shipped worlds: 72 areas, 150 directed
edges, 122 zones authoring `bidirectional`, zero dangling targets and zero
trapped areas. This check exists to keep that true.

⛔⛔ A ROOM IS AN `activeArea`, NOT A LEVEL, and reading the wrong key is how I
produced two confident false findings before this script existed. `LdtkLevel::
active_area` reads the level field **`activeArea`** (camelCase) and falls back to
the level identifier when it is absent or blank. Keying on the level identifier
invents areas that do not exist and reports their cross-area doors as dangling;
keying on `active_area` (snake_case) matches NOTHING and silently falls back to
identifiers everywhere, which looks identical. ⇒ The key is asserted below rather
than assumed.

⚠ FAILS ONLY ON A PRESENCE. Worlds are SYMLINKS into `game/ambition_map_assets`;
a checkout without that submodule has no worlds to judge, and this exits 3
("cannot check") rather than passing. A world that is present and broken is the
only thing that reddens it.

Exit 0 navigable, 1 a dangling target or a trapped area, 3 no worlds readable."""

from __future__ import annotations

import collections
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
WORLDS = REPO / "game/ambition_content/assets/worlds"

#: The level field naming the composed area a level belongs to.
#: ⛔ camelCase, and asserted against the source of truth below.
AREA_FIELD = "activeArea"


#: Where the Rust reads it, so the claim above can be CHECKED rather than trusted.
AREA_FIELD_SOURCE = REPO / "crates/ambition_platformer2d_ldtk/src/conversion/level_fields.rs"


def assert_area_field_matches_the_engine() -> None:
    """The engine and this script must name the SAME level field.

    ⛔⛔ WITHOUT THIS, THE DOC ABOVE IS EXACTLY THE KIND OF SENTENCE THIS REPO
    KEEPS CATCHING: a comment asserting a fact with nothing checking it. If
    `raw_active_area` is ever repointed, this script keeps reading `activeArea`,
    finds nothing, falls back to level identifiers for every level, and reports
    confident nonsense -- which is precisely the failure it was written after.
    """
    try:
        source = AREA_FIELD_SOURCE.read_text(encoding="utf-8")
    except OSError:
        return  # the crate is not here; the caller's exit-3 path covers it
    if f'field_string("{AREA_FIELD}")' not in source:
        raise SystemExit(
            f'⛔ {AREA_FIELD_SOURCE.relative_to(REPO)} no longer reads '
            f'`field_string("{AREA_FIELD}")`. This script would silently fall '
            "back to level identifiers and invent areas. Re-derive the key from "
            "`LdtkLevel::raw_active_area` and update AREA_FIELD."
        )


def field_text(value) -> str | None:
    """`ambition_platformer2d_ldtk::fields::field_text`'s rule, exactly: a string
    field is read trimmed and a blank one is absent. A reference the engine
    resolves after trimming must not be reported here as dangling."""
    if isinstance(value, str) and value.strip():
        return value.strip()
    return None


def area_of(level: dict) -> str:
    """The room a level belongs to — `LdtkLevel::active_area`'s rule, exactly."""
    for field in level.get("fieldInstances") or []:
        if field.get("__identifier") == AREA_FIELD:
            value = field.get("__value")
            if isinstance(value, str) and value.strip():
                return value.strip()
    return level.get("identifier") or "<unnamed level>"


#: The content pack's room-source declaration (read by the LDtk validator too).
ROOM_SOURCES = REPO / "game" / "ambition_content" / "assets" / "data" / "room_sources.ron"


def room_source_domains() -> tuple[str, ...]:
    """The address domains a room source owns, as `room_sources.ron` declares."""
    if not ROOM_SOURCES.is_file():
        return ()
    text = ROOM_SOURCES.read_text(encoding="utf-8")
    found = re.search(r"domains:\s*\[([^\]]*)\]", text)
    return tuple(re.findall(r'"([^"]+)"', found.group(1))) if found else ()


def room_source_templates() -> tuple[str, ...]:
    """The authored rooms a room source copies to its addresses
    (`room_sources.ron`). A template is never a place: no exit leads into
    one, and it authors no exit of its own (its source states them)."""
    if not ROOM_SOURCES.is_file():
        return ()
    text = ROOM_SOURCES.read_text(encoding="utf-8")
    found = re.search(r"templates:\s*\[([^\]]*)\]", text)
    return tuple(re.findall(r'"([^"]+)"', found.group(1))) if found else ()


def main() -> int:
    assert_area_field_matches_the_engine()
    worlds = sorted(WORLDS.glob("*.ldtk")) if WORLDS.is_dir() else []
    readable = []
    for world in worlds:
        try:
            readable.append((world, json.loads(world.read_text(encoding="utf-8", errors="replace"))))
        except (OSError, ValueError) as error:
            # ⚠ REPORTED, never skipped: a scanner that swallows a read error
            # reports its own failure as a clean result.
            print(f"⛔ {world.name} did not read as LDtk JSON: {error}", file=sys.stderr)
            return 1
    if not readable:
        print(
            "cannot check: no worlds under "
            f"{WORLDS.relative_to(REPO)} (they are symlinks into the "
            "`game/ambition_map_assets` submodule).\n"
            "  This is NOT a pass -- no door was examined.\n"
            "  ⇒ If the submodule directory is EMPTY, it is not checked out:\n"
            "       git submodule update --init game/ambition_map_assets\n"
            "  ⛔⛔ IF IT IS POPULATED, DO NOT RUN THAT COMMAND. It moves the\n"
            "  submodule to the recorded commit and ORPHANS anything that exists\n"
            "  only in that working copy -- and this submodule in particular is\n"
            "  under a standing maintainer hold (decision #62), so an agent must\n"
            "  not move it at all. Report the symptom instead:\n"
            "       git -C game/ambition_map_assets status --porcelain\n"
            "       git -C game/ambition_map_assets log origin/main..HEAD\n"
            "  ⚠ A worlds directory that is populated but unreadable is a\n"
            "  DIFFERENT fault from an uninitialised submodule and wants a\n"
            "  different answer; this message used to give one remedy for both.",
            file=sys.stderr,
        )
        return 3

    areas: set[str] = set()
    # Portal groups, keyed by link id when authored and by channel otherwise, so
    # the predicate check below can see whether any spans two areas.
    portal_groups: dict[str, set[str]] = collections.defaultdict(set)
    # ⭐ THE ARRIVAL SIDE, which the room check cannot see: a door may name a
    # room that exists and a ZONE in it that does not.
    zones_in_area: dict[str, set[str]] = collections.defaultdict(set)
    for _, document in readable:
        for level in document.get("levels") or []:
            area = area_of(level)
            areas.add(area)
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    if entity.get("__identifier") != "LoadingZone":
                        continue
                    fields = {
                        f.get("__identifier"): f.get("__value")
                        for f in entity.get("fieldInstances") or []
                    }
                    zones_in_area[area].add(fields.get("id") or entity.get("iid"))
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    if entity.get("__identifier") != "Portal":
                        continue
                    fields = {
                        f.get("__identifier"): f.get("__value")
                        for f in entity.get("fieldInstances") or []
                    }
                    link = next(
                        (v for k, v in fields.items() if "link" in k.lower() and v), None
                    )
                    colour = next(
                        (
                            v
                            for k, v in fields.items()
                            if ("color" in k.lower() or "channel" in k.lower()) and v
                        ),
                        None,
                    )
                    portal_groups[str(link or colour or entity.get("iid"))].add(area)

    edges: set[tuple[str, str]] = set()
    doors: list[tuple[str, str, str, str]] = []
    # Every way out of each zone, the reverse of a `bidirectional` door
    # included: the engine adds both (`RoomSet::try_from_parts`), and a zone
    # with two ways out goes by whichever it finds first.
    ways: dict[tuple[str, str], set[tuple[str, str]]] = collections.defaultdict(set)
    zones = both_ways = 0
    for _, document in readable:
        for level in document.get("levels") or []:
            room = area_of(level)
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    if entity.get("__identifier") != "LoadingZone":
                        continue
                    fields = {
                        f.get("__identifier"): f.get("__value")
                        for f in entity.get("fieldInstances") or []
                    }
                    target = field_text(fields.get("target_room"))
                    target_zone = field_text(fields.get("target_zone"))
                    if not target or not target_zone:
                        continue
                    zones += 1
                    zone_id = fields.get("id") or entity.get("iid")
                    doors.append((room, zone_id, target, target_zone))
                    edges.add((room, target))
                    ways[(room, zone_id)].add((target, target_zone))
                    if fields.get("bidirectional") is True:
                        both_ways += 1
                        edges.add((target, room))
                        ways[(target, target_zone)].add((room, zone_id))

    # ⛔ ANTI-VACUITY: a corpus that parsed but yielded no doors would print a
    # clean bill for a world with nothing in it.
    if not edges:
        print("⛔ no loading zones with a target were found; the check is vacuous", file=sys.stderr)
        return 1

    # ⛔⛔ THE PREDICATE IS "A DOOR IS A LoadingZone", AND THAT IS AN ASSUMPTION
    # WITH AN EXPIRY DATE. A PORTAL is also a way between places, and this check
    # does not model one. MEASURED 2026-09-05: all seven authored portal groups
    # stay INSIDE a single area, so the assumption is currently complete -- but
    # the day a portal pair spans two areas, this file's verdict is wrong in both
    # directions at once: an area whose only exit is that portal reads as a TRAP,
    # and a connection the player can actually use is missing from the graph.
    #
    # ⭐ So the assumption is ASSERTED rather than commented. A comment saying
    # "portals do not cross areas today" is a fact that rots silently; this fails
    # and says what to do about it.
    spanning = sorted(
        group
        for group, group_areas in portal_groups.items()
        if len(group_areas) > 1
    )
    if spanning:
        print(
            "FAIL: portal groups span more than one area: " + ", ".join(spanning)
            + "\n  This check models a door as a `LoadingZone` and does not know "
            "about portals.\n  A cross-area portal makes its verdict wrong BOTH "
            "ways: an area whose only exit is that portal reads as a trap, and a "
            "real connection is missing from the graph.\n  ⇒ Teach this check "
            "about portal pairs before trusting it again.",
            file=sys.stderr,
        )
        return 1

    outgoing: dict[str, set[str]] = collections.defaultdict(set)
    for source, target in edges:
        outgoing[source].add(target)
    entered = {target for _, target in edges}

    # A door may lead to an address a room source resolves at play time
    # (`assets/data/room_sources.ron`: Hylbert's Hotel, the shifting wing).
    # No world file lists those rooms; the game's own tests walk them.
    domains = room_source_domains()
    dangling = sorted(t for t in entered if t not in areas and not t.startswith(domains))
    # ⚠ Only for doors whose ROOM resolves -- a door into a nonexistent area has
    # no zone list to be missing from, and reporting it twice would make one
    # defect look like two.
    lost_arrivals = sorted(
        f"{room}/{zone} -> {target}/{target_zone}"
        for room, zone, target, target_zone in doors
        if target in areas and target_zone not in zones_in_area.get(target, set())
    )
    trapped = sorted(r for r in entered if r in areas and not outgoing.get(r))

    print(
        f"world graph: {len(areas)} areas, {len(edges)} directed edges from "
        f"{zones} zones ({both_ways} authoring `bidirectional`)"
    )
    if dangling:
        print(
            "FAIL: loading zones target rooms that are not an area in any world: "
            + ", ".join(dangling)
            + "\n  `RoomSet::from_parts` DROPS these edges with an stderr warning, "
            "so the door simply does nothing.",
            file=sys.stderr,
        )
    if trapped:
        print(
            "FAIL: areas you can enter and not leave: "
            + ", ".join(trapped)
            + "\n  Every door out of them is one-way. Author the return zone, or "
            "`bidirectional` on the way in.",
            file=sys.stderr,
        )
    if lost_arrivals:
        print(
            "FAIL: doors naming an arrival zone that does not exist in the target "
            "area:\n  "
            + "\n  ".join(lost_arrivals)
            + "\n  The room resolves and the ZONE does not, so the arrival has no "
            "place to put the body.\n  ⚠ What the host does with an unresolvable "
            "arrival is NOT established by this check -- only that the authoring "
            "is inconsistent.",
            file=sys.stderr,
        )
    # ⛔ The Hylbert's Hotel defect of 2026-12-10: the spectral door of a
    # TEMPLATE corridor was `bidirectional`, so the wing's way back led into
    # the template (a corridor whose ends go nowhere), not to the address.
    templates = set(room_source_templates())
    two_ways = sorted(
        f"{room}/{zone} -> " + " | ".join(f"{t}/{z}" for t, z in sorted(targets))
        for (room, zone), targets in ways.items()
        if len(targets) > 1
    )
    into_templates = sorted(
        f"{room}/{zone} -> {target}/{target_zone}"
        for (room, zone), targets in ways.items()
        for target, target_zone in targets
        if target in templates or room in templates
    )
    if two_ways:
        print(
            "FAIL: zones with more than one way out (a `bidirectional` door's "
            "reverse is one of them):\n  " + "\n  ".join(two_ways)
            + "\n  The engine takes whichever it finds first. Give each zone "
            "one target: drop `bidirectional` where the far side states its own.",
            file=sys.stderr,
        )
    if into_templates:
        print(
            "FAIL: links into or out of a room source's template "
            "(`room_sources.ron`):\n  " + "\n  ".join(into_templates)
            + "\n  A template is copied to its addresses; it is not a place. "
            "Lead to the address, and let the source state the template's exits.",
            file=sys.stderr,
        )
    if dangling or trapped or lost_arrivals or two_ways or into_templates:
        return 1
    print(
        "ok: every authored door leads to a real area with a real arrival zone, "
        "and no area is a trap"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
