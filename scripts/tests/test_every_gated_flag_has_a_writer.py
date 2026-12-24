"""A flag nothing can ever set is a door that never opens.

⛔⛔ THIS IS THE ONE HOLE THE OTHER AUTHORED-CONDITION GUARDS LEAVE. The
repository already checks that a `gated_by` PREPARES against the composed
catalog, that a `condition("id", …)` names a PUBLISHED condition, and that a
planning doc does not cite a fabricated id. All three are about the CONDITION.
None of them looks at the FACT.

`world.flag_set` takes an author-typed flag NAME, and a misspelt one is invisible
to every existing check: it parses, the condition is published, the evaluation
succeeds — and it answers NO for the rest of the game, because nothing will ever
set a flag by that name. ⇒ A wall gated on it never opens; a dialogue branch
behind it is unreachable. Both look like content that was never written rather
than content that is broken.

⭐ WHAT COUNTS AS A WRITER IS DELIBERATELY LOOSE. A flag is "writable" if its
name appears anywhere in a `.yarn` `set_flag` call or as a string literal in any
`.rs` file. That does not prove anything ever sets it at runtime — a flag can be
named by a system that never runs. ⚠ The looseness is in the SAFE direction: it
under-reports rather than over-reports, and the failure it exists for is a
TYPO, where the misspelling appears in exactly one place in the whole repository.

⭐ Measured 2026-09-04 before the rule was written: four authored reads across
three distinct flags, every one of them written.

    bob_field_survey_received   yarn set_flag + quest.rs        (also the one LDtk gate)
    kernel_guide_demo_flag      yarn set_flag, set and cleared
    p1_stabilizer_received      quest.rs (see below)

So this lands green as a ratchet rather than as a repair.

⛔⛔ AND THE FIRST POISON OF THIS GUARD PASSED, WHICH WAS A FACT ABOUT THE
POISON. Misspelling `p1_stabilizer_received` "in kernel.yarn" left the test
green, and for a moment that read as a hole in the rule. The flag is not in
`kernel.yarn` — it is in `intro.yarn` — so the edit changed nothing and the
green was correct. ⇒ **A poison that did not land proves nothing, and it looks
exactly like a guard that does not work.** Confirm the breakage is present
before reading the verdict; `grep -c` on the edited file costs one line.
Repeated against the right file, it fails with
`p1_stabilizer_recieved  (read in intro.yarn)`.

⛔ 2026-10-02: THE `quest.rs` WRITER OF `p1_stabilizer_received` WAS A READER.
The literal was a quest step's `FlagSet` CONDITION, and the loose rule counted
it. When the quests moved to `data/quests.ron`, the literal left Rust and the
flag read as unwritable. Its real writer is in a world file: the `PickupSpawn`
in `drain_alley` with `kind: "flag:p1_stabilizer_received"` (a `StoryFlag`
pickup, `parse_pickup_kind`). So a `flag:` pickup kind now counts as a writer.

2026-10-12: A `Switch` IS A WRITER TOO. The bells of the Noodly Temple gate
three walls on `switch_noodly_bell_<n>_used`, the flag a press of a switch
sets for good. Its name is made from the id of the switch, so it is a literal
in no file, and the rule read it as a door that never opens. A `Switch` in a
world file with the id `<id>` now counts as the writer of `switch_<id>_used`.
A gate that misspells the id of its switch is still found: no switch has it.

Poison-verified three ways: a misspelt flag in a dialogue read, a misspelt flag
in an LDtk `gated_by`, and the floor with the read spelling removed.

2026-12-14: EVERY CONDITION LINE IS A READ. The reads were the dialogue's
`condition("world.flag_set", …)` and a bare `gated_by`. A condition LINE
(`world.flag_set <flag>`) in a `gated_by`, a cutscene, a script or any other
LDtk field was not read, and 22 of 121 read names were outside the check
(O1 in `docs/planning/engine/authored-gameplay-logic-and-orchestration.md`).
Widening it found two more writer roads, both now counted:
- a command line `world.set_flag <flag> true` anywhere in content, such as a
  `Switch`'s `on_activate` (`high_pass_gallery_open`, the winch);
- a script that writes flags from a template (`flag(`${family}${n}`)` in
  `monty_show.rhai`) writes each numbered name of every family prefix it
  names as a literal (`monty_car_` in its `PRIZES` table): `monty_car_1`.
LDtk field DEFINITIONS are not read: their doc text shows `world.flag_set X`.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from repo_walk import files_under  # noqa: E402

REPO = Path(__file__).resolve().parent.parent.parent
DIALOGUE = REPO / "game/ambition_content/assets/dialogue"
WORLDS = REPO / "game/ambition_content/assets/worlds"

# `condition("world.flag_set", "<flag>")` — the dialogue road.
YARN_READ = re.compile(r'world\.flag_set"\s*,\s*"([A-Za-z0-9_.]+)"')
# `<<set_flag "<flag>" true>>` — the dialogue road's writer.
YARN_WRITE = re.compile(r'(?:set_flag|clear_flag)"?\s+"([A-Za-z0-9_.]+)"')
# A cutscene's `SetFlag(id: "<flag>", on: true)` beat — the cutscene road's
# writer (`ambition_cutscene::CutsceneBeat::SetFlag`).
CUTSCENES = REPO / "game/ambition_content/assets/data/cutscenes"
CUTSCENE_WRITE = re.compile(r'SetFlag\(\s*id:\s*"([A-Za-z0-9_.]+)"\s*,\s*on:\s*true')
# A cutscene's `seen_flag`, set when it has played.
CUTSCENE_SEEN = re.compile(r'seen_flag:\s*Some\("([A-Za-z0-9_.]+)"\)')
# A command line `activity.end <activity> <result>` sets `<activity>.<result>`
# (`story::activity_fact`).
ACTIVITY_WRITE = re.compile(r'activity\.end\s+([A-Za-z0-9_.]+)\s+([A-Za-z0-9_]+)')
# Facts that Rust writes for an id from another table, by their first word.
# The content's own check states them with the writer of each.
STORY_LINKS = REPO / "game/ambition_content/src/story_links.rs"
FACT_FAMILIES = tuple(
    re.findall(r'^    "([a-z._]+)",', STORY_LINKS.read_text().split("const FACT_FAMILIES")[1].split("];")[0], re.M)
)
# A script's `story_command` request, `line: "world.set_flag <flag> true"` —
# the scripting road's writer (`cloud_sheep.rhai` sets `hobford_sheep_clouded`).
SCRIPTS = REPO / "game/ambition_content/rhai"
SCRIPT_WRITE = re.compile(r'world\.set_flag\s+([A-Za-z0-9_.]+)\s+true')
# A journey's `actor.travel_to <who> <room> <place> <brain> <fact>` sets
# `<fact>` when the traveller arrives (`drive_journeys` for a live one, the
# dormant `Step::Arrive` for one that is not); `-` names no fact. Any road can
# submit the command.
JOURNEY_WRITE = re.compile(r'actor\.travel_to\s+\S+\s+\S+\s+\S+\s+\S+\s+([A-Za-z0-9_.]+)')
# A condition line `world.flag_set <flag>`, in any content text.
LINE_READ = re.compile(r'world\.flag_set\s+([A-Za-z0-9_.]+)')
# A command line `world.set_flag <flag> true`, in any content text (a
# `Switch`'s `on_activate`, a cutscene `Command`, a script's request).
LINE_WRITE = re.compile(r'world\.set_flag\s+([A-Za-z0-9_.]+)\s+true')
# A script's flag written from a template, and the family prefixes it names.
TEMPLATE_WRITE = re.compile(r'(?:flag\(`|SetFlag\(id:\s*"|world\.set_flag\s+)[^`"\s]*\$\{')
FAMILY_PREFIX = re.compile(r'\b([a-z][a-z0-9]*(?:_[a-z0-9]+)*_)(?=[:"`$])')


def _content_texts() -> list[Path]:
    """The cutscene, script and dialogue sources (not the worlds)."""
    return [*files_under(DIALOGUE, ".yarn"), *sorted(CUTSCENES.rglob("*.ron")), *files_under(SCRIPTS, ".rhai")]


def _entity_strings(path: Path):
    """Every string value of every entity field in an LDtk world (not the
    field definitions, whose doc text shows example lines)."""
    world = json.loads(path.read_text(encoding="utf-8", errors="replace"))
    for level in world.get("levels", []):
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                for field in entity.get("fieldInstances", []):
                    value = field.get("__value")
                    for item in value if isinstance(value, list) else [value]:
                        if isinstance(item, str):
                            yield item


def _authored_reads() -> dict[str, list[str]]:
    """Every flag an authored gate or dialogue line asks about, and where."""
    reads: dict[str, list[str]] = {}
    for path in sorted(files_under(DIALOGUE, ".yarn")):
        text = path.read_text(encoding="utf-8", errors="replace")
        for flag in YARN_READ.findall(text):
            reads.setdefault(flag, []).append(path.name)
    for path in sorted(WORLDS.glob("*.ldtk")):
        try:
            world = json.loads(path.read_text(encoding="utf-8", errors="replace"))
        except json.JSONDecodeError as exc:  # a broken world is another test's finding
            raise AssertionError(f"{path.name} is not readable JSON: {exc}") from exc
        for level in world.get("levels", []):
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    for field in entity.get("fieldInstances", []):
                        if field.get("__identifier") != "gated_by":
                            continue
                        value = field.get("__value")
                        # ⚠ A BARE VALUE IS STILL A FLAG. `gated_by` is a
                        # condition LINE now, so `body.fits 32` is also legal
                        # here — only the bare form names a flag.
                        if isinstance(value, str) and value and " " not in value.strip():
                            reads.setdefault(value.strip(), []).append(path.name)
        for value in _entity_strings(path):
            for flag in LINE_READ.findall(value):
                reads.setdefault(flag, []).append(path.name)
    for path in _content_texts():
        for flag in LINE_READ.findall(path.read_text(encoding="utf-8", errors="replace")):
            reads.setdefault(flag, []).append(path.name)
    return reads


def _template_families() -> list[str]:
    """The family prefixes of the scripts that write flags from a template."""
    prefixes: list[str] = []
    for path in files_under(SCRIPTS, ".rhai"):
        text = path.read_text(encoding="utf-8", errors="replace")
        if TEMPLATE_WRITE.search(text):
            prefixes.extend(FAMILY_PREFIX.findall(text))
    return sorted(set(prefixes))


#: Flags a gate reads ON PURPOSE before any content writes them: a way the
#: design keeps shut until a later chapter opens it. Each names the planning
#: row that says so. A misspelling is not a reservation, so an entry here must
#: be the exact name the gate reads.
RESERVED: dict[str, str] = {
    "coverage.here": (
        "the demo scenes of a remote message (`story.ron`); a story scene names "
        "its own coverage, and `milestones.ron` lists the fact as not yet written"
    ),
    "hobford_eastern_pass_open": (
        "the rockfall on the eastern pass (`hobford_eastern_pass_rockfall`): "
        "docs/planning/game/level-1.md names 'the closed pass beyond' the "
        "raider camp; no chapter opens it yet (2026-12-18)"
    ),
}


def _written(flag: str, writable: set[str], families: list[str]) -> bool:
    return (
        flag in writable
        or flag in RESERVED
        or flag.startswith(FACT_FAMILIES)
        or any(re.fullmatch(re.escape(prefix) + r"\d+", flag) for prefix in families)
    )


def _writable() -> set[str]:
    names: set[str] = set()
    for path in sorted(files_under(DIALOGUE, ".yarn")):
        names.update(YARN_WRITE.findall(path.read_text(encoding="utf-8", errors="replace")))
    for path in sorted(CUTSCENES.rglob("*.ron")):
        text = path.read_text(encoding="utf-8", errors="replace")
        names.update(CUTSCENE_WRITE.findall(text))
        names.update(CUTSCENE_SEEN.findall(text))
    for path in sorted(files_under(SCRIPTS, ".rhai")):
        names.update(SCRIPT_WRITE.findall(path.read_text(encoding="utf-8", errors="replace")))
    for path in _content_texts():
        text = path.read_text(encoding="utf-8", errors="replace")
        names.update(JOURNEY_WRITE.findall(text))
        names.update(LINE_WRITE.findall(text))
        names.update(f"{activity}.{result}" for activity, result in ACTIVITY_WRITE.findall(text))
    for path in sorted(WORLDS.glob("*.ldtk")):
        for value in _entity_strings(path):
            names.update(LINE_WRITE.findall(value))
    # A `PickupSpawn` whose `kind` is `flag:<name>` sets that flag when it is
    # collected (`PickupKind::StoryFlag`).
    for path in sorted(WORLDS.glob("*.ldtk")):
        world = json.loads(path.read_text(encoding="utf-8", errors="replace"))
        for level in world.get("levels", []):
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    # A `Switch` with the id `<id>` sets `switch_<id>_used`
                    # when it is pressed, and nothing clears it
                    # (`switch_used_flag` in `ambition_platformer2d_interaction::switches`).
                    # The name is made of the id, so no file has it as a
                    # literal: the switch in the world is its writer.
                    if entity.get("__identifier") == "Switch":
                        for field in entity.get("fieldInstances", []):
                            value = field.get("__value")
                            if field.get("__identifier") == "id" and isinstance(value, str) and value.strip():
                                names.add(f"switch_{value.strip()}_used")
                        continue
                    # A `ChestSpawn`'s `reward` is a pickup kind too, granted
                    # when the chest is opened (`grant_pickup` in `chests.rs`).
                    field_name = {"PickupSpawn": "kind", "ChestSpawn": "reward"}.get(entity.get("__identifier"))
                    if field_name is None:
                        continue
                    for field in entity.get("fieldInstances", []):
                        value = field.get("__value")
                        if field.get("__identifier") == field_name and isinstance(value, str):
                            kind = value.strip()
                            if kind.startswith("flag:") and kind[len("flag:"):]:
                                names.add(kind[len("flag:"):])
    for root in ("crates", "game", "tests"):
        for path in files_under(REPO / root, ".rs"):
            text = path.read_text(encoding="utf-8", errors="replace")
            for literal in re.findall(r'"([a-z][a-z0-9_]{3,})"', text):
                names.add(literal)
    return names


def test_every_flag_an_authored_gate_reads_can_be_written() -> None:
    reads = _authored_reads()
    # ⛔ A FLOOR ABOVE THE LARGEST SINGLE SOURCE, not above zero: `kernel.yarn`
    # alone supplies two of the reads, so a floor of 1 would survive losing every
    # other file.
    assert len(reads) >= 3, (
        f"only {len(reads)} authored flag read(s) found across {DIALOGUE.name} and "
        f"{WORLDS.name} — the spellings this scans have changed, and an empty "
        f"walk cannot fail. Found: {sorted(reads)}"
    )
    writable = _writable()
    families = _template_families()
    unwritable = sorted(flag for flag in reads if not _written(flag, writable, families))
    assert not unwritable, (
        "authored content gates on flags that nothing in the repository can set, "
        "so those doors never open and those branches are unreachable — and a "
        "misspelt flag name looks exactly like this:\n  "
        + "\n  ".join(f"{flag}  (read in {', '.join(sorted(set(reads[flag])))})" for flag in unwritable)
    )
