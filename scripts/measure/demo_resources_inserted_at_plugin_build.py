#!/usr/bin/env python3
"""Which resources does a DEMO plugin insert into whatever app composes it?

⭐ THE QUESTION, and it was asked three times in one day on 2026-09-06 by three
different people finding three different bugs:

    99ab15e32  Smash was deleting another plugin's resources on the way out
    03e6f6638  a stock loss wipes the Limit
    0d6ace5a7  dying granted the Limit for a frame

Each was smash-plugin state reaching `ambition_app`, the aggregate game. ⇒ the
class is worth a census even though no single instance needed one.

⛔⛔ AND `run_if` CANNOT COVER THIS, WHICH IS THE POINT. A demo gates its SYSTEMS
by mode — smash binds `in_mode(SMASH_MODE)` to a `gate` and reuses it, mary_o
spells it inline eleven times — but `app.insert_resource(..)` inside
`Plugin::build` runs when the plugin is ADDED, and there is no run condition on a
plugin's build. So a resource inserted there exists in every composition that
includes the demo, for the whole process, whatever mode the player is in.

⭐⭐ AND THE OBVIOUS NARROWING RULE IS NOT THE RIGHT ONE, which the fighter lane
caught before it was written. "Inserted at build AND defined OUTSIDE the demo"
catches `PlayerManaRegen` and misses `SmashLimitFill` — smash defines that type
itself, and it caused two of the three bugs. ⇒ the property those two share is
that their READERS query a component the demo does not own (`BodyMana`), not that
the resource's type is foreign. That is a reachability question, which is exactly
the half this census does not answer; it is named here so the next person does not
implement the tidy rule and believe it covers the class.

⭐⭐ AND THE OBVIOUS NARROWING RULE IS NOT THE RIGHT ONE, which the fighter lane
caught before it was written. "Inserted at build AND defined OUTSIDE the demo"
catches `PlayerManaRegen` and MISSES `SmashLimitFill` -- smash defines that type
itself, and it caused two of the three bugs. ⇒ the property those two share is
that their READERS query a component the demo does not own (`BodyMana`), not that
the resource's own type is foreign. That is a reachability question, which is
exactly the half this census does not answer; it is named here so the next person
does not implement the tidy rule and believe it covers the class.

⚠ THIS REPORTS AND DOES NOT FAIL. Inserting a resource at build is often exactly
right: a demo's own tuning and its own select-screen state. (The engine's
`FeatureEcsWorldOverlay` was one until 2026-09-29, when it became a component
on each live room's root, which the session spawns.) What matters is
the SHARED ones — a type the demo does not define, that another system in the
aggregate app also reads.

⭐ THE NUMBER TO WATCH IS THE PER-DEMO COUNT, and the spread is the finding:
measured 2026-09-06, smash 14, mary_o 5, sanic 3, twintrack 2. Nearly three times
the next demo, and the three bugs above all came from that column.

⛔ A MEASUREMENT NOTE, because this file's own matcher was wrong twice. `fn build`
is written both `&mut App` and `&mut bevy::prelude::App` in this repo, and the
short spelling alone reported smash as ZERO — the demo with the most insertions
and every known instance of the bug. A census that under-matches reports the
cleanest possible answer about the dirtiest crate.
"""
from __future__ import annotations

import pathlib
import re
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from rust_source import rust_files  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
#: ⚠ Both spellings. See the docstring: the short one alone reported smash as 0.
BUILD = re.compile(r"fn build\(\s*&self,\s*app:\s*&mut\s*[\w:]*App\s*\)\s*\{")
INSERT = re.compile(r"(?:init_resource::<|insert_resource\()\s*([A-Za-z_][\w:]*)")
#: An INDEPENDENT witness that a crate is a Bevy plugin — deliberately not
#: `BUILD`, so a bug in the signature regex cannot cancel on both sides.
PLUGIN_IMPL = re.compile(r"impl\s+(?:[\w:]+\s*)?Plugin\s+for\b")
MIN_DEMOS = 3
#: ⭐⭐ A CEILING, BECAUSE A FLOOR IS BLIND TO THE DIRECTION THAT GETS WORSE.
#: The membership floor catches a demo DISAPPEARING from the sweep. It is
#: structurally blind to a demo ADDING an overwriting insert of a foreign type --
#: the very shape behind Jon's `99ab15e32`, the `PlayerManaRegen` bug and the
#: `SmashLimitFill` one. A new one would print in the report and still exit 0.
#: ⚠ A COUNT AND NEVER AN ALLOWLIST OF NAMES. A name list is an amnesty: the way
#: to silence a real one becomes adding a row, and the diff reads as housekeeping.
#: A ceiling can only be raised deliberately, with a reason, in a commit.
#: ⚠ None today: AP104 moved the last one, Smash's `RespawnInterval`, onto the
#: seats its match builds.
#: (Formulation from the fighter lane, which hit the same blindness the same day:
#: a floor catches a mechanic being REMOVED and cannot see a plain one ADDED.)
MAX_OVERWRITING_FOREIGN_INSERTS = 0


def is_overwriting_foreign_insert(call: str, name: str, mine: set[str]) -> bool:
    """Whether `call` overwrites a resource of a type the demo does not define.

    ⭐ `insert_resource` OVERWRITES; `init_resource` is a no-op when the
    resource is already present. On a type the demo does NOT define, that
    difference is Jon's `99ab15e32` ("Smash was deleting another plugin's
    resources on the way out") arriving from the other direction.
    ⚠ Lowercase names are VARIABLES or calls, not types
    (`insert_resource(goal_pole())`) — counting them as foreign types was this
    arm's first false positive.
    """
    return call.startswith("insert_resource") and name not in mine and name[:1].isupper()


def body_of(src: str, start: int) -> str:
    """The `{ .. }` block opening at `start`, brace-balanced."""
    depth, i = 0, start
    while i < len(src):
        if src[i] == "{":
            depth += 1
        elif src[i] == "}":
            depth -= 1
            if depth == 0:
                return src[start:i]
        i += 1
    return src[start:]


def own_types(demo: pathlib.Path) -> set[str]:
    #: Type names this demo defines, so a FOREIGN one can be told apart.
    names: set[str] = set()
    for path in rust_files(demo):
        names |= set(
            re.findall(
                r"(?:pub )?struct (\w+)",
                path.read_text(encoding="utf-8", errors="replace"),
            )
        )
    return names


def inserted_at_build() -> dict[str, list[tuple[str, str]]]:
    found: dict[str, list[tuple[str, str]]] = {}
    for demo in sorted(REPO.glob("game/ambition_demo_*/src")):
        crate = demo.parent.name
        mine = own_types(demo)
        for path in sorted(rust_files(demo)):
            src = path.read_text(encoding="utf-8", errors="replace")
            for match in BUILD.finditer(src):
                body = body_of(src, match.end() - 1)
                found.setdefault(crate, [])  # scanned, even if it inserts nothing
                for hit in INSERT.finditer(body):
                    name = hit.group(1).split("::")[-1]
                    overwrites = is_overwriting_foreign_insert(hit.group(0), name, mine)
                    label = name + ("  ⚠ OVERWRITING insert of a foreign type" if overwrites else "")
                    found.setdefault(crate, []).append((path.name, label))
    return found


def main() -> int:
    found = inserted_at_build()
    # ⛔⛔ A COUNT FLOOR WITH A MARGIN OF ONE COULD NOT CATCH THIS FILE'S OWN BUG.
    # `MIN_DEMOS = 3` against FOUR demos passes when exactly one drops out — and
    # exactly one dropping out is what happened: matching only `&mut App` and not
    # `&mut bevy::prelude::App` lost `ambition_demo_smash`, the demo with the most
    # insertions and every known instance of the leak. 4 → 3 would have been GREEN.
    # ⭐ So assert MEMBERSHIP, derived rather than listed: every demo crate that
    # HAS a `Plugin::build` must appear. A new demo joins the expectation by
    # existing, and a matcher that stops seeing one is named.
    # ⛔⛔ DERIVED FROM A DIFFERENT SIGNAL THAN `BUILD`, AND THE FIRST VERSION WAS
    # NOT. It used `BUILD` on both sides, so poisoning the matcher removed a demo
    # from the FINDINGS and from the EXPECTATION together and the check stayed
    # GREEN — a membership assertion whose subject is its own filter's output,
    # which is the trap this repo already has a name for. `impl Plugin for` is an
    # independent witness: it does not move when the signature regex does.
    expected = {
        demo.parent.name
        for demo in REPO.glob("game/ambition_demo_*/src")
        # ⚠ SPELLING-TOLERANT, because `impl Plugin for` alone misses
        # `ambition_demo_smash`, which writes `impl bevy::prelude::Plugin for` —
        # the SAME qualified-vs-short blindness that hid smash from `BUILD`, hit a
        # second time while writing the check meant to catch the first.
        if any(PLUGIN_IMPL.search(f.read_text(encoding="utf-8", errors="replace"))
               for f in rust_files(demo))
    }
    missing = sorted(expected - set(found))
    if missing or len(found) < MIN_DEMOS:
        print(
            f"FAIL: {len(found)} demo(s) matched; {sorted(found)}.\n"
            + (f"  MISSING, though they do define a `Plugin::build`: {missing}\n"
               if missing else "")
            + "  The sweep is broken, not the tree — check the `fn build` "
            "spellings this repo uses\n  (`&mut App` and `&mut bevy::prelude::App` "
            "both occur).",
            file=sys.stderr,
        )
        return 1
    overwriting = [
        f"{crate}/{name}"
        for crate, hits in found.items()
        for _f, name in hits
        if "OVERWRITING" in name
    ]
    if len(overwriting) > MAX_OVERWRITING_FOREIGN_INSERTS:
        print(
            f"FAIL: {len(overwriting)} overwriting insert(s) of a foreign type at "
            f"plugin build, ceiling {MAX_OVERWRITING_FOREIGN_INSERTS}:\n    "
            + "\n    ".join(sorted(overwriting))
            + "\n  `insert_resource` REPLACES whatever another plugin put there, and a"
            "\n  plugin's `build` cannot be gated by `run_if` -- this is the shape behind"
            "\n  three separate bugs on 2026-09-06.\n"
            "  ⇒ Route-scope it (declare on arrival, give the prior value back on"
            " leaving),\n  or use `init_resource` if the demo only needs it to EXIST."
            "\n  ⚠ Raising this ceiling is a decision: say why in the commit.",
            file=sys.stderr,
        )
        return 1

    total = sum(len(v) for v in found.values())
    print(f"resources inserted at demo PLUGIN BUILD: {total} across {len(found)} demos")
    for crate, hits in sorted(found.items(), key=lambda kv: -len(kv[1])):
        # ⭐ ZERO IS PRINTED, NOT OMITTED. `ambition_demo_pocket` defines a
        # `Plugin::build` and inserts NOTHING in it — which is the shape the other
        # demos are being measured against, and a reader who sees four rows
        # concludes there are four demos. It was invisible until the membership
        # check below replaced a count floor.
        print(f"  {crate}: {len(hits)}")
        for name, ty in hits:
            print(f"      {name}: {ty}")
    print(
        "\n⇒ Reported, not enforced. `run_if` cannot gate a plugin's BUILD, so each of\n"
        "  these exists in every composition that includes the demo, for the whole\n"
        "  process. That is often right; the ones to look at are types the demo does\n"
        "  not define, which another system in the aggregate app also reads."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
