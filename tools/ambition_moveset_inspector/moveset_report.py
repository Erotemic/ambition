#!/usr/bin/env python3
"""Turn a recorded take into numbers an agent can act on — and diff two of them.

⭐⭐ THE QUESTION THIS ANSWERS. A take is 150 ticks of geometry; nobody, human or
model, reads that to learn how far a move reaches or when it first connects. This
derives the measurements from what the RUNTIME published and writes them beside a
short causal summary, so "how many pixels past the body does this attack reach"
is a field rather than an afternoon in the Rust source.

⛔⛔ TWO KINDS OF CLAIM, NEVER MERGED. `contact_ticks` comes from the runtime's
own hit-once memory: it is what the game says CONNECTED. `overlap_ticks` is this
script measuring rectangles: it is where a strike and a hurtbox were in the same
place. They differ whenever the victim was intangible, shielded, on the same
team, or already struck by that strike — and a report that reported one number
would be wrong in exactly the cases somebody is investigating.

    python3 tools/ambition_moveset_inspector/moveset_report.py --takes data/takes/takes.json \\
        --character npc_pirate_admiral --verb special_up --out /tmp/inspection

    python3 tools/ambition_moveset_inspector/moveset_report.py --takes new.json --against old.json \\
        --character npc_pirate_admiral --verb special_up
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

# ⛔ THE TICK RATE IS THE BUNDLE'S, NOT A CONSTANT HERE. A report that hardcoded
# 60 would silently mis-state every duration the day the sim rate changed.
DEFAULT_SIM_HZ = 60.0


def _role(row: dict, take: dict) -> str:
    """What this row IS, with the fallback an older take needs."""
    role = row.get("role")
    if role:
        return role
    owned = row.get("subject_owned")
    if owned is True:
        return "subject_owned"
    if owned is False:
        return "other"
    seat = row.get("seat")
    if seat is not None:
        return "subject" if seat == take.get("seat", 0) else "target"
    return "other"


def _body(frame: dict, take: dict, role: str) -> dict | None:
    for body in frame.get("bodies") or []:
        if _role(body, take) == role:
            return body
    return None


def _bounds(volume: dict) -> tuple[float, float, float, float]:
    """The volume's axis-aligned bounds — the broad phase the engine itself uses.

    ⛔ IT IS THE BOX, NOT THE SHAPE. Reach measured off the box overstates a
    sweeping arc; every field derived from this says `_aabb` or is documented as
    a broad-phase answer.
    """
    (x, y), (hx, hy) = volume["pos"], volume["half"]
    return (x - hx, y - hy, x + hx, y + hy)


def _overlaps(a: dict, b: dict) -> bool:
    """Do the two volumes' BOUNDS strictly overlap?

    ⛔⛔ STRICT, BECAUSE THE RUNTIME IS. `CombatVolume::intersects` says it in
    its own doc — *"box-vs-box preserves the strict platformer contract
    (edge-touching is NOT an overlap)"* — and its broad phase is
    `bounds().strict_intersects(..)`. This used `<=`, so two boxes whose edges
    met exactly counted as overlapping here and as a miss in the game. A
    measurement that disagrees with the thing it measures is worse than no
    measurement: it disagrees SILENTLY, in the direction of claiming contact.

    ⚠ STILL ONLY THE BROAD PHASE. Agreeing about tangency does not make this the
    runtime's answer for a circle, an OBB or a convex shape — see `_bounds`, and
    every field derived from this is named `aabb_`.
    """
    ax0, ay0, ax1, ay1 = _bounds(a)
    bx0, by0, bx1, by1 = _bounds(b)
    return ax0 < bx1 and bx0 < ax1 and ay0 < by1 and by0 < ay1


def measure(take: dict, sim_hz: float = DEFAULT_SIM_HZ) -> dict:
    """Every metric this take supports, from what the runtime published."""
    frames = take.get("frames") or []
    tick_s = 1.0 / sim_hz if sim_hz else 0.0

    phases: dict[str, list[int]] = {}
    active_ticks: list[int] = []
    overlap_ticks: list[int] = []
    aabb_overlap_ticks: list[int] = []
    aabb_overlap_available = False
    # Which road answered the overlap question — see `target_overlap_source`.
    overlap_sources: set[str] = set()
    contact_ticks: list[int] = []
    contacts: list[dict] = []
    spawns: list[dict] = []
    reach = 0.0
    reach_tick = None
    extents = {"x_min": None, "x_max": None, "y_min": None, "y_max": None}
    subject_path: list[tuple[int, float, float]] = []
    target_path: list[tuple[int, float, float]] = []
    seen_spawns: set[str] = set()

    for tick, frame in enumerate(frames):
        subject = _body(frame, take, "subject")
        target = _body(frame, take, "target")
        if subject:
            subject_path.append((tick, subject["pos"][0], subject["pos"][1]))
            state = subject.get("move_state") or {}
            phase = state.get("phase")
            if phase:
                phases.setdefault(phase, []).append(tick)
        if target:
            target_path.append((tick, target["pos"][0], target["pos"][1]))

        mine = [h for h in frame.get("hitboxes") or [] if _role(h, take) == "subject_owned"]
        if mine:
            active_ticks.append(tick)
        origin = subject["pos"] if subject else None
        for volume in mine:
            x0, y0, x1, y1 = _bounds(volume)
            extents["x_min"] = x0 if extents["x_min"] is None else min(extents["x_min"], x0)
            extents["x_max"] = x1 if extents["x_max"] is None else max(extents["x_max"], x1)
            extents["y_min"] = y0 if extents["y_min"] is None else min(extents["y_min"], y0)
            extents["y_max"] = y1 if extents["y_max"] is None else max(extents["y_max"], y1)
            if origin:
                # ⭐ REACH IS FROM THE BODY ORIGIN, and it is signed by FACING so
                # a back air and a forward air do not read the same. The far edge
                # in the attack's own direction is the number a designer means by
                # "how far does this hit".
                far = max(abs(x0 - origin[0]), abs(x1 - origin[0]))
                if far > reach:
                    reach, reach_tick = far, tick

        # GEOMETRY: where a strike and a hurtbox were in the same place.
        #
        # ⭐⭐ THE ENGINE'S OWN ANSWER WHEN THE RECORDING CARRIES ONE. A strike
        # row's `overlaps` is computed in Rust with `CombatVolume::intersects` —
        # the call gameplay resolves hits with — so a circle, an OBB or a convex
        # shape is exact and two boxes whose edges touch are a MISS.
        #
        # ⛔ THE FALLBACK IS BOUNDS, and it is a different question. A take from
        # before `overlaps` existed can only be measured that way, and for a
        # non-AABB volume the bounds can overlap while the SHAPES miss — which is
        # why every field derived from it is named `aabb_`.
        # ⚠ AND ONLY WHEN THE TARGET HAS AN ID TO MATCH. `overlaps` names victims
        # by `SimId`, which is `None` for a body that has none — so with a
        # nameless target a `None` entry would match ANY nameless body. A
        # recording that cannot identify its own target falls back to geometry
        # rather than answering about somebody else.
        target_id = (target or {}).get("id")
        hurt = (target or {}).get("hurtboxes") or []
        if mine and target is not None:
            aabb_overlap_available = True
        if mine and hurt and any(_overlaps(v, h) for v in mine for h in hurt):
            aabb_overlap_ticks.append(tick)
        exact = [row.get("overlaps") for row in mine if "overlaps" in row]
        if exact and target_id is not None:
            overlap_sources.add("runtime_exact")
            if any(target_id in (victims or []) for victims in exact):
                overlap_ticks.append(tick)
        else:
            if mine:
                overlap_sources.add("aabb_fallback")
            if tick in aabb_overlap_ticks:
                overlap_ticks.append(tick)

        # THE RUNTIME'S OWN ANSWER: what actually connected.
        for row in frame.get("contacts") or []:
            if row.get("owner_role") != "subject_owned":
                continue
            key = (row.get("strike"), row.get("victim"))
            if key in {(c["strike"], c["victim"]) for c in contacts}:
                continue
            contacts.append(
                {
                    "tick": tick,
                    "time_s": round(tick * tick_s, 4),
                    "strike": row.get("strike"),
                    "victim": row.get("victim"),
                    "victim_role": row.get("victim_role"),
                }
            )
            contact_ticks.append(tick)

        for shot in frame.get("projectiles") or []:
            if _role(shot, take) != "subject_owned":
                continue
            key = shot.get("id") or f"anon@{tick}"
            if key in seen_spawns:
                continue
            seen_spawns.add(key)
            spawns.append(
                {"tick": tick, "id": shot.get("id"), "pos": shot.get("pos"), "kind": "projectile"}
            )

        # ⭐⭐ A SUMMON IS A BODY, NOT A SHOT, and it is the thing people open
        # this view to watch. The pirate's shark carries no seat and no worn
        # character; what makes it the subject's is the ownership the recording
        # already resolved.
        for body in frame.get("bodies") or []:
            if _role(body, take) != "subject_owned":
                continue
            key = body.get("id") or f"anon-body@{tick}"
            if key in seen_spawns:
                continue
            seen_spawns.add(key)
            spawns.append(
                {"tick": tick, "id": body.get("id"), "pos": body.get("pos"), "kind": "summon"}
            )

    def _window(name: str) -> dict | None:
        ticks = phases.get(name)
        if not ticks:
            return None
        return {"first_tick": ticks[0], "last_tick": ticks[-1], "ticks": len(ticks)}

    def _runs(ticks: list[int]) -> list[dict]:
        if not ticks:
            return []
        out: list[dict] = []
        start = previous = ticks[0]
        for tick in ticks[1:]:
            if tick != previous + 1:
                out.append(
                    {"first_tick": start, "last_tick": previous, "ticks": previous - start + 1}
                )
                start = tick
            previous = tick
        out.append({"first_tick": start, "last_tick": previous, "ticks": previous - start + 1})
        return out

    def _gaps(runs: list[dict]) -> list[dict]:
        return [
            {
                "first_tick": left["last_tick"] + 1,
                "last_tick": right["first_tick"] - 1,
                "ticks": right["first_tick"] - left["last_tick"] - 1,
            }
            for left, right in zip(runs, runs[1:])
            if right["first_tick"] > left["last_tick"] + 1
        ]

    def _travel(path: list[tuple[int, float, float]], lo: int | None, hi: int | None) -> float | None:
        if lo is None or hi is None:
            return None
        span = [(x, y) for tick, x, y in path if lo <= tick <= hi]
        if len(span) < 2:
            return 0.0
        return round(sum(
            ((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5
            for a, b in zip(span, span[1:])
        ), 3)

    first_active = active_ticks[0] if active_ticks else None
    first_contact = contact_ticks[0] if contact_ticks else None
    active_runs = _runs(active_ticks)

    # ⭐ WHAT THE CONTACT DID TO THE TARGET, from the target's own published
    # velocity. Not a knockback formula re-run here — the number the runtime
    # actually gave the body.
    launch = None
    if first_contact is not None:
        after = [f for f in frames[first_contact : first_contact + 12]]
        speeds = []
        for frame in after:
            target = _body(frame, take, "target")
            if target and target.get("velocity"):
                vx, vy = target["velocity"]
                speeds.append((vx * vx + vy * vy) ** 0.5)
        if speeds:
            launch = round(max(speeds), 3)

    return {
        "frames": len(frames),
        "sim_hz": sim_hz,
        "consequence_chain": _chain(take, frames, contacts, tick_s),
        "move_chain": _move_chain(take, frames, contacts, tick_s),
        "startup": _window("Startup"),
        "active": _window("Active"),
        "recovery": _window("Recovery"),
        "invuln": _window("Invuln"),
        "armor": _window("Armor"),
        # A volume was live, which is not the same as the authored Active window
        # — a move may author several, and a window may author none.
        "first_active_tick": first_active,
        "live_volume_ticks": len(active_ticks),
        "live_volume_windows": active_runs,
        "live_volume_gaps": _gaps(active_runs),
        "max_live_volumes": max(
            (len([h for h in (f.get("hitboxes") or []) if _role(h, take) == "subject_owned"])
             for f in frames),
            default=0,
        ),
        "aabb_reach_bound_px": round(reach, 3) if active_ticks else None,
        "max_reach_tick": reach_tick,
        "attack_extents": {k: (round(v, 3) if v is not None else None) for k, v in extents.items()},
        # ⛔⛔ NOT NAMED `aabb_` ANY MORE, AND THAT WAS A REAL LIE. These counted
        # the engine's EXACT `CombatVolume::intersects` answer whenever the take
        # carried one, while calling themselves an AABB measurement — the
        # committed regression test asserted `aabb_overlap_ticks == 0` for a
        # recording whose BOXES overlap, which is the field denying its own name.
        # `target_overlap_source` says which road produced the number so a reader
        # never has to guess, and `aabb_reach_bound_px` above keeps its name
        # because it really is a bounds measurement.
        "target_overlap_ticks": len(overlap_ticks),
        "first_target_overlap_tick": overlap_ticks[0] if overlap_ticks else None,
        "target_overlap_source": (
            "mixed"
            if len(overlap_sources) > 1
            else next(iter(overlap_sources), None)
        ),
        # Independently preserve the broad-phase question. It is useful when it
        # disagrees with exact runtime geometry, but it must never masquerade as
        # that geometry again.
        "aabb_overlap_ticks": len(aabb_overlap_ticks),
        "first_aabb_overlap_tick": aabb_overlap_ticks[0] if aabb_overlap_ticks else None,
        "aabb_overlap_source": "runtime_shape_bounds" if aabb_overlap_available else None,
        # THE RUNTIME'S ANSWER.
        "contacts": contacts,
        "first_contact_tick": first_contact,
        "last_contact_tick": contact_ticks[-1] if contact_ticks else None,
        "target_launch_speed": launch,
        "subject_travel_before_active": _travel(subject_path, 0, first_active),
        "subject_travel_during_active": _travel(
            subject_path, first_active, active_ticks[-1] if active_ticks else None
        ),
        "target_displacement_after_contact": _travel(
            target_path, first_contact, len(frames) - 1
        ),
        "spawns": spawns,
    }


def provenance(take: dict, source: Path | None, bundle: dict | None) -> dict:
    """Enough to tell a current answer from a stale one.

    ⛔⛔ AN ARTIFACT THAT CANNOT BE DATED IS ONE THAT LOOKS CURRENT FOREVER. A
    report derived from a recording made before a tuning change reads exactly
    like one made after it, and the numbers are what somebody balances a fighter
    with. Every field here is a fact about WHERE THIS CAME FROM, not about the
    move.
    """
    import datetime

    recorded = None
    if source is not None and source.exists():
        recorded = (
            datetime.datetime.fromtimestamp(source.stat().st_mtime)
            .replace(microsecond=0)
            .isoformat()
        )
    return {
        "source_take": str(source) if source else None,
        "source_take_recorded": recorded,
        # The schemas of everything this passed through. A reader that finds an
        # unknown one must say so rather than guess.
        "take_schema": (bundle or {}).get("schema"),
        "observation_schema": (bundle or {}).get("observation_schema"),
        "report_schema": "ambition.moveset_report.v1",
        # What the take itself says it recorded, so a resolved move that changed
        # id is visible rather than silently compared against another move.
        "resolved_move": take.get("intended_move"),
        "verb": take.get("verb"),
    }


def _move_chain(take: dict, frames: list, contacts: list, tick_s: float) -> dict | None:
    """A → B, as HARD FACTS rather than a verdict.

    ⭐⭐ THE PLAN'S OWN RULE: "prefer reporting hard facts rather than prematurely
    classifying every sequence as a true combo." Whether B is guaranteed depends
    on a ruleset (DI, teching, escape options) this observatory does not model,
    so it reports when B was REQUESTED, when the engine ACCEPTED it, when its
    geometry went live, when the target's hitstun ended, and whether B reached —
    and lets the reader draw the conclusion.

    `None` when the take played fewer than two moves, which is every ordinary
    single-move recording.
    """
    # ⛔⛔ A MOVE THAT REPEATS IS A SECOND ENTRY. Comparing against the last
    # RECORDED id misses `jab → jab`: between the two the subject plays nothing,
    # and the previous recorded id is still `jab`, so the second press vanishes
    # — which is exactly the chain a jab combo is made of. The comparison is
    # against the PREVIOUS TICK, including its absence.
    order: list[tuple[str, int]] = []
    previous: tuple[str, int | None] | None = None
    for tick, frame in enumerate(frames):
        subject = _body(frame, take, "subject")
        state = (subject or {}).get("move_state") or {}
        move = state.get("id")
        # ⭐ THE INSTANCE, WHEN THE RECORDING CARRIES ONE. A self-cancel replaces
        # `jab` with a fresh `jab` in ONE update, so an id comparison sees one
        # continuous move and the second press vanishes. `None` is a take from
        # before the engine published it, where the id is all there is.
        key = (move, state.get("instance")) if move else None
        if move and key != previous:
            order.append((move, tick))
        previous = key
    requested = take.get("chain") or {}
    if len(order) < 2 and not requested:
        return None
    if not order:
        return None
    (first, first_tick) = order[0]
    # ⛔⛔ "THE ENGINE NEVER PLAYED IT" IS AN ANSWER, NOT A MISSING SECTION. A
    # chained press can land inside the first move's recovery and be refused, and
    # a report that simply omitted the chain would leave a reader thinking the
    # probe had not run. Measured on the admiral: a jab requested on tick 8, with
    # the first jab still playing until 17, produced no second jab at all.
    second, second_tick = order[1] if len(order) > 1 else (None, None)

    def ticks_of(_move: str, start: int) -> list[int]:
        """The ticks of ONE INSTANCE: from its first tick until the subject
        stops playing THAT USE.

        ⛔⛔ NOT "every tick with this id", and until 2026-08-31 that is what this
        was whenever the two uses were adjacent. Walking until the ID changes
        gives ONE window spanning a gapless `jab → jab`, so the first use's
        contact was credited to the second — which is exactly what this comment
        already claimed it avoided. It avoided it only when an idle tick
        separated them.

        ⭐ SCOPED BY INSTANCE where the recording carries one; a take from before
        the engine published it falls back to the id, with the old hole and no
        pretence otherwise.
        """
        def state_at(tick: int) -> dict:
            subject = _body(frames[tick], take, "subject")
            return (subject or {}).get("move_state") or {}

        instance = state_at(start).get("instance")
        window = []
        for tick in range(start, len(frames)):
            state = state_at(tick)
            playing = state.get("id")
            if playing is None or (window and playing != _move):
                break
            if instance is not None and state.get("instance") != instance:
                break
            if playing == _move:
                window.append(tick)
        return window

    def live_ticks(move: str, start: int) -> list[int]:
        window = set(ticks_of(move, start))
        return [
            tick
            for tick in window
            if any(
                _role(h, take) == "subject_owned" for h in (frames[tick].get("hitboxes") or [])
            )
        ]

    def contact_ticks(move: str, start: int) -> list[int]:
        window = set(ticks_of(move, start))
        return [c["tick"] for c in contacts if c["tick"] in window]

    def reaches(move: str, start: int) -> bool:
        for tick in live_ticks(move, start):
            target = _body(frames[tick], take, "target")
            hurt = (target or {}).get("hurtboxes") or []
            mine = [
                h for h in (frames[tick].get("hitboxes") or [])
                if _role(h, take) == "subject_owned"
            ]
            if any(_overlaps(v, h) for v in mine for h in hurt):
                return True
        return False

    a_contact = contact_ticks(first, first_tick)
    # When the target's reduced-authority window ran out. A B that lands after
    # this is a fresh engagement, not a follow-up — the distinction the reader
    # is here for.
    hitstun_ends = None
    if a_contact:
        for tick in range(a_contact[0], len(frames)):
            target = _body(frames[tick], take, "target")
            if target and not (target.get("hitstun_s") or 0.0) > 0.0 and tick > a_contact[0]:
                hitstun_ends = tick
                break

    b_live = live_ticks(second, second_tick) if second else []
    b_contact = contact_ticks(second, second_tick) if second else []
    return {
        "first": {
            "move": first,
            "first_tick": first_tick,
            "first_contact_tick": a_contact[0] if a_contact else None,
        },
        "second": {
            # What was ASKED for, and what CAME OUT. A press is a request; if
            # the engine played something else, both names are here.
            "requested_verb": requested.get("verb"),
            "move": second,
            "requested_tick": requested.get("at"),
            # When the engine let it start — the fact a cancel window decides,
            # and the one nobody can read off an authored table. `None` means it
            # never started.
            "accepted_tick": second_tick,
            "accepted": second is not None,
            "first_live_tick": b_live[0] if b_live else None,
            "first_contact_tick": b_contact[0] if b_contact else None,
            # ⛔ REACH IS GEOMETRY; the contact beside it is the runtime's.
            "aabb_bounds_reached_target": reaches(second, second_tick) if second else False,
        },
        "target_hitstun_ended_tick": hitstun_ends,
        "gap_ticks": (second_tick - a_contact[0]) if (a_contact and second_tick) else None,
        "gap_s": (
            round((second_tick - a_contact[0]) * tick_s, 4) if (a_contact and second_tick) else None
        ),
        # ⛔ NOT A COMBO VERDICT. Whether the target could have escaped depends on
        # a ruleset this observatory does not model.
        "second_started_within_hitstun": (
            hitstun_ends is not None and second_tick is not None and second_tick <= hitstun_ends
        ),
    }


def _chain(take: dict, frames: list, contacts: list, tick_s: float) -> list:
    """What each contact DID, tick by tick, from the victim's own published state.

    ⭐⭐ THE QUESTION IS CAUSAL, NOT POSITIONAL. "The target ended up over there"
    is not an answer; "on tick 3 it took 4 damage, gained 0.088s of hitstun and
    left at (44.6, -32.2)" is. Every number here is one the runtime published
    about the victim, differenced across the contact rather than recomputed from
    a knockback formula — a second implementation of the launch rule would be
    exactly the kind of thing this whole program exists to remove.

    ⛔ IT REPORTS WHAT CHANGED, NOT WHY. The resolution vocabulary — ignored,
    blocked, armored, wallet-shielded, damaged — lives in
    `ambition_damage::BodyHitResolved` behind the `causal` feature, and a report
    that guessed at it from a damage delta would be inventing the one fact the
    engine already announces.
    """
    if not contacts:
        return []

    def victim_at(tick: int, victim_id: str | None, victim_role: str | None) -> dict | None:
        """The victim's row on a tick, by identity — and by ROLE when the
        recording carries no identity for it.

        ⛔ THE FALLBACK IS THE CONTACT'S OWN ROLE, not "the target". A contact
        names whom it struck; assuming the target would attribute a hit on a
        summon to the fighter standing behind it.
        """
        if tick < 0 or tick >= len(frames):
            return None
        bodies = frames[tick].get("bodies") or []
        if victim_id:
            for body in bodies:
                if body.get("id") == victim_id:
                    return body
        if victim_role:
            for body in bodies:
                if _role(body, take) == victim_role:
                    return body
        return None

    chain = []
    for contact in contacts:
        tick = contact["tick"]
        before = victim_at(tick - 1, contact.get("victim"), contact.get("victim_role"))
        at = victim_at(tick, contact.get("victim"), contact.get("victim_role"))
        if at is None:
            continue
        steps = []

        def delta(name: str, key: str, digits: int = 3):
            was = (before or {}).get(key)
            now = at.get(key)
            if now is None or was is None or was == now:
                return
            steps.append(
                {
                    "tick": tick,
                    "what": name,
                    "before": round(was, digits) if isinstance(was, float) else was,
                    "after": round(now, digits) if isinstance(now, float) else now,
                }
            )

        delta("damage taken", "damage_taken")
        delta("hitstun", "hitstun_s")
        delta("hitlag", "hitlag_s")
        if before and before.get("velocity") != at.get("velocity"):
            steps.append(
                {
                    "tick": tick,
                    "what": "velocity",
                    "before": [round(v, 1) for v in (before.get("velocity") or [])],
                    "after": [round(v, 1) for v in (at.get("velocity") or [])],
                }
            )
        # Where the victim ended up, once the freeze it bought has run out.
        settled = victim_at(
            min(tick + 12, len(frames) - 1), contact.get("victim"), contact.get("victim_role")
        )
        if settled and at.get("pos") and settled.get("pos"):
            moved = (
                (settled["pos"][0] - at["pos"][0]) ** 2 + (settled["pos"][1] - at["pos"][1]) ** 2
            ) ** 0.5
            steps.append(
                {
                    "tick": min(tick + 12, len(frames) - 1),
                    "what": "displacement over the next 12 ticks",
                    "before": 0.0,
                    "after": round(moved, 3),
                }
            )
        chain.append(
            {
                "tick": tick,
                "time_s": round(tick * tick_s, 4),
                "strike": contact.get("strike"),
                "victim": contact.get("victim"),
                "victim_role": contact.get("victim_role"),
                # ⭐ THE ENGINE'S OWN WORD FOR WHAT IT DECIDED, when the
                # recording was made by a build carrying the inspector.
                "resolution": _resolution(take, frames, tick, at),
                "steps": steps,
            }
        )
    return chain


def _causal_available(take: dict) -> bool | None:
    """Did this recording's build carry the causal recorder?

    ⭐ THREE ANSWERS, NOT TWO. `True`/`False` come from the take's own
    `capabilities.causal_resolution`; `None` is a take recorded before that field
    existed, where an empty `causal` array genuinely cannot be read either way.
    Guessing on its behalf is what this function exists to stop.
    """
    capabilities = take.get("capabilities")
    if not isinstance(capabilities, dict):
        return None
    value = capabilities.get("causal_resolution")
    return value if isinstance(value, bool) else None


def _resolution(take: dict, frames: list, tick: int, victim: dict | None) -> dict | None:
    """WHY the hit resolved as it did, from the causal log — never inferred.

    ⛔⛔ A DAMAGE DELTA CANNOT TELL `Blocked` FROM `Ignored` FROM A ZERO-DAMAGE
    WINDBOX. The resolver announces its own decision on `BodyHitResolved`, the
    monolith turns it into a `damage` fact, and this reads that. `None` means the
    recording was made by a build without the `causal` feature — which is an
    ABSENCE OF EVIDENCE, and the summary says so rather than filling it in.

    ⛔⛔ A SEATED FIGHTER'S SUBJECT IS ITS SEAT, NOT ITS `SimId`. `body_subject`
    prefers `SubjectKey::Seat` for any body a participant drives and falls back
    to `Sim` only for the rest — so matching on the id alone finds nothing for
    exactly the two bodies an inspection scenario is about, and every resolution
    reads as "this build has no inspector".
    """
    facts = take.get("causal")
    if not facts or victim is None:
        return None
    if tick < 0 or tick >= len(frames):
        return None
    sim_tick = frames[tick].get("sim_tick")
    if sim_tick is None:
        return None
    seat = victim.get("seat")
    victim_id = victim.get("id")
    # ⛔⛔ AND A `SimId` CARRIES A KIND PREFIX THE CAUSAL SUBJECT DOES NOT.
    # `SimId::placement(id)` prints `placement:npc_pirate_admiral#seat1`;
    # `body_subject` keys on `ActorIdentity::id`, which is the bare
    # `npc_pirate_admiral#seat1`. Comparing the two whole strings never matches,
    # and the report reads as "this build has no inspector" for a recording full
    # of facts.
    bare = victim_id.split(":", 1)[-1] if victim_id else None
    for fact in facts:
        if fact.get("sim_tick") != sim_tick or fact.get("domain") != "damage":
            continue
        subject = fact.get("subject") or ""
        named = subject.removeprefix("sim:")
        names_this_body = (
            (seat is not None and (fact.get("participant") == seat or subject == f"seat:{seat}"))
            or (victim_id is not None and named in (victim_id, bare))
        )
        # A recording whose facts name nobody at all is still evidence about the
        # tick; one that names SOMEBODY ELSE is not.
        if subject and not names_this_body:
            continue
        return {
            "kind": fact.get("kind"),
            "summary": fact.get("summary"),
            "fields": fact.get("fields") or {},
        }
    return None


def report(
    take: dict,
    sim_hz: float = DEFAULT_SIM_HZ,
    source: Path | None = None,
    bundle: dict | None = None,
) -> dict:
    """One scenario's machine-readable authority."""
    return {
        "schema": "ambition.moveset_report.v2",
        "provenance": provenance(take, source, bundle),
        "scenario": {
            "subject": take.get("subject") or take.get("character"),
            "subject_id": take.get("subject_id"),
            "target": take.get("target"),
            "target_id": take.get("target_id"),
            # ⛔ THE PREMISE. The same move against a live opponent and against a
            # passive one are two measurements, and every number below depends on
            # which this was.
            "target_behavior": take.get("target_behavior"),
            "target_guard": take.get("target_guard"),
            "target_press": take.get("target_press"),
            "hold_policy": take.get("hold_policy") or "move_exercise_default",
            "verb": take.get("verb"),
            "label": take.get("label"),
            # ⛔⛔ THE SPACING AND THE CHAIN ARE PART OF THE SCENARIO, and leaving
            # them out made `compare()` call two DIFFERENT experiments the same
            # one. Reproduced 2026-08-31: takes at 40px and 80px requested
            # spacing returned `comparable = True`, so a reader diffing them read
            # "the move's reach changed" out of "I stood somewhere else".
            #
            # ⚠ `requested_spacing`, not `spacing_at_press`. The REQUEST is what
            # makes two recordings the same experiment; what the bodies actually
            # reached is a MEASUREMENT and belongs with the others, or a rig that
            # settled a pixel differently would declare every pair incomparable.
            "requested_spacing": take.get("requested_spacing"),
            "requested_target_offset": take.get("requested_target_offset"),
            # A chained A→B take and a single-move take of A are not the same
            # scenario even when every other field matches.
            "chain": take.get("chain"),
        },
        # ⛔ WHAT THE RECORDING COULD SEE, carried so a reader never has to
        # guess which kind of "nothing" an empty `causal` array is. `None` is a
        # take written before the recorder declared itself.
        "capabilities": {"causal_resolution": _causal_available(take)},
        "activation": {
            "intended_move": take.get("intended_move"),
            "observed_moves": take.get("moves_seen"),
            "reached_intended_move": take.get("reached_intended_move"),
            "outcome": take.get("outcome"),
            "prepared": take.get("prepared"),
        },
        "measurements": measure(take, sim_hz),
    }


def _fmt(value) -> str:
    if value is None:
        return "—"
    if isinstance(value, float):
        return f"{value:g}"
    return str(value)


def summary(doc: dict) -> str:
    """The same facts, as a short causal read for a person or a model."""
    scenario, activation, m = doc["scenario"], doc["activation"], doc["measurements"]
    lines = [
        f"# {scenario['subject']} · {scenario.get('label') or scenario['verb']}",
        "",
        f"- subject: `{scenario['subject']}` ({_fmt(scenario.get('subject_id'))})",
        f"- target: `{_fmt(scenario.get('target'))}` "
        f"({_fmt(scenario.get('target_id'))}), behaving `{_fmt(scenario.get('target_behavior'))}`",
        f"- drove `{scenario['verb']}` → intended `{_fmt(activation['intended_move'])}`, "
        f"engine played {activation.get('observed_moves')} "
        f"({'reached' if activation.get('reached_intended_move') else 'DID NOT REACH'})",
        "",
        "## Timing",
        "",
    ]
    for name in ("startup", "active", "recovery"):
        window = m.get(name)
        lines.append(
            f"- {name}: {_fmt(window and window['ticks'])} ticks"
            + (f" (first at {window['first_tick']})" if window else "")
        )
    lines += [
        f"- first live volume: tick {_fmt(m['first_active_tick'])}"
        f" · live for {m['live_volume_ticks']} tick(s), up to {m['max_live_volumes']} at once",
        "",
        "## Reach",
        "",
        f"- max reach from body origin: {_fmt(m['aabb_reach_bound_px'])} px"
        f" (tick {_fmt(m['max_reach_tick'])})",
        f"- attack extents: x {_fmt(m['attack_extents']['x_min'])}…"
        f"{_fmt(m['attack_extents']['x_max'])}, y {_fmt(m['attack_extents']['y_min'])}…"
        f"{_fmt(m['attack_extents']['y_max'])}",
        f"- subject travel before the first live volume: {_fmt(m['subject_travel_before_active'])} px",
        f"- subject travel while live: {_fmt(m['subject_travel_during_active'])} px",
        "",
        "## Contact",
        "",
        # ⛔⛔ THE TWO CLAIMS, SIDE BY SIDE AND NAMED. Geometry says where things
        # were; the runtime says what connected. Reporting one as the other is
        # how a tool starts lying confidently.
        f"- geometric overlap with the target: {m['target_overlap_ticks']} tick(s)"
        f" (first at {_fmt(m['first_target_overlap_tick'])})"
        + {
            "runtime_exact": " — EXACT, the engine's own `CombatVolume::intersects`",
            "aabb_fallback": " — MEASURED FROM BOXES (this take predates the"
            " engine publishing exact overlap; a non-AABB volume can read as an"
            " overlap here while the SHAPES miss)",
            "mixed": " — MIXED SOURCES across ticks; read `target_overlap_source`",
        }.get(m.get("target_overlap_source"), ""),
        f"- AABB broad-phase overlap: {m['aabb_overlap_ticks']} tick(s)"
        f" (first at {_fmt(m['first_aabb_overlap_tick'])})"
        " — bounds of the runtime shapes, reported independently",
        f"- runtime-resolved contacts: {len(m['contacts'])}"
        f" (first at {_fmt(m['first_contact_tick'])}) — THE ENGINE'S OWN ANSWER",
    ]
    if m["target_overlap_ticks"] and not m["contacts"]:
        lines.append(
            "- ⚠ the strike and the target's hurtbox overlapped and the runtime "
            "resolved NO hit: intangibility, team, shield, or a strike that had "
            "already spent its hit on this body."
        )
    lines += [
        f"- target launch speed after first contact: {_fmt(m['target_launch_speed'])}",
        f"- target displacement after contact: {_fmt(m['target_displacement_after_contact'])} px",
    ]
    chain = m.get("move_chain")
    if chain:
        lines += ["", "## Move chain", ""]
        second = chain["second"]
        lines.append(
            f"- A `{chain['first']['move']}` first contact: tick "
            f"{_fmt(chain['first']['first_contact_tick'])}"
        )
        if not second["accepted"]:
            lines += [
                f"- B `{_fmt(second['requested_verb'])}` was requested on tick "
                f"{_fmt(second['requested_tick'])} and the engine NEVER PLAYED IT",
                "  — the press landed where no move could start: inside A's own "
                "playback, a spent recovery, or a posture gate. Sweep "
                "`--chain-at` to find the window.",
            ]
        else:
            lines += [
                f"- B `{second['move']}` requested at {_fmt(second['requested_tick'])}, "
                f"ACCEPTED at {_fmt(second['accepted_tick'])}"
                f" ({_fmt(chain['gap_ticks'])} ticks / {_fmt(chain['gap_s'])}s after A connected)",
                f"- B first live volume: tick {_fmt(second['first_live_tick'])}"
                f" · first contact: tick {_fmt(second['first_contact_tick'])}",
                f"- B geometry reached the target: "
                f"{'yes' if second['aabb_bounds_reached_target'] else 'no'}",
                f"- target hitstun ended: tick {_fmt(chain['target_hitstun_ended_tick'])}"
                f" — B started "
                f"{'INSIDE' if chain['second_started_within_hitstun'] else 'AFTER'} it",
            ]
            if second["requested_tick"] is not None and second["accepted_tick"] is not None:
                held = second["accepted_tick"] - second["requested_tick"]
                if held > 0:
                    lines.append(
                        f"  — the press was BUFFERED for {held} tick(s) before the "
                        f"engine started it; the request is not the acceptance."
                    )
            if second["aabb_bounds_reached_target"] and second["first_contact_tick"] is None:
                lines.append(
                    "  — ⚠ B's box overlapped the target's and the runtime "
                    "resolved NO hit. The overlap is a broad-phase AABB test; "
                    "the exact shapes may not have met, or a rule refused it."
                )
        lines.append(
            "- ⚠ these are FACTS, not a combo verdict. Whether the target could "
            "have escaped depends on a ruleset this report does not model."
        )
    if m.get("consequence_chain"):
        lines += ["", "## What each contact did", ""]
        for link in m["consequence_chain"]:
            lines.append(
                f"- tick {link['tick']} ({link['time_s']}s): `{_fmt(link['strike'])}` "
                f"→ `{_fmt(link['victim'])}` ({_fmt(link['victim_role'])})"
            )
            if link.get("resolution"):
                resolution = link["resolution"]
                lines.append(
                    f"    - the engine RESOLVED it as: {resolution['summary']}"
                    + (f" ({resolution['fields']})" if resolution.get("fields") else "")
                )
            for step in link["steps"]:
                lines.append(
                    f"    - {step['what']}: {_fmt(step['before'])} → {_fmt(step['after'])}"
                )
        if not any(link.get("resolution") for link in m["consequence_chain"]):
            # ⛔⛔ TWO DIFFERENT ABSENCES, and this said only one of them. An
            # empty `causal` array reads the same whether the recorder was never
            # BUILT or ran and MATCHED NOTHING, and the two want opposite next
            # actions: re-record with the feature, or go look at why the join
            # missed. The take declares which in `capabilities`.
            # ⚠ a take written before that field existed says neither, so the
            # message stays honest about not knowing.
            available = doc.get("capabilities", {}).get("causal_resolution")
            if available is False:
                lines.append(
                    "- ⚠ WHAT changed, not WHY. ignored / blocked / armored / "
                    "wallet-shielded / damaged is the runtime's own vocabulary; "
                    "it travels on `BodyHitResolved` and this recording was made "
                    "by a build WITHOUT the `causal` feature. Re-record with "
                    "`--features causal` to get it."
                )
            elif available is True:
                lines.append(
                    "- ⚠ WHAT changed, not WHY — and the recorder WAS present. "
                    "This build carries the causal inspector and it matched no "
                    "resolution for these hits, so the gap is in the JOIN (seat "
                    "vs `SimId`, or the tick) rather than in the build. "
                    "Re-recording will not help."
                )
            else:
                lines.append(
                    "- ⚠ WHAT changed, not WHY, and this take does not say "
                    "which kind of nothing it means: it predates the "
                    "`capabilities.causal_resolution` field, so the empty "
                    "`causal` array could be a build without the feature OR a "
                    "recorder that matched nothing. Re-record to find out."
                )
    if m["spawns"]:
        lines += ["", "## Spawns", ""]
        for spawn in m["spawns"]:
            lines.append(f"- tick {spawn['tick']}: {spawn['kind']} `{_fmt(spawn['id'])}` at {spawn['pos']}")
    return "\n".join(lines) + "\n"


# ── before/after ────────────────────────────────────────────────────────────

# The fields a change is usually ABOUT. A diff over every key would bury the
# three numbers somebody changed a move to move.
COMPARED = [
    ("startup", lambda m: (m.get("startup") or {}).get("ticks")),
    ("active", lambda m: (m.get("active") or {}).get("ticks")),
    ("recovery", lambda m: (m.get("recovery") or {}).get("ticks")),
    ("first live volume", lambda m: m.get("first_active_tick")),
    ("live ticks", lambda m: m.get("live_volume_ticks")),
    ("aabb reach bound px", lambda m: m.get("aabb_reach_bound_px")),
    ("first contact", lambda m: m.get("first_contact_tick")),
    ("contacts", lambda m: len(m.get("contacts") or [])),
    ("target overlap ticks", lambda m: m.get("target_overlap_ticks")),
    ("target overlap source", lambda m: m.get("target_overlap_source")),
    ("aabb overlap ticks", lambda m: m.get("aabb_overlap_ticks")),
    ("launch speed", lambda m: m.get("target_launch_speed")),
    ("travel before active", lambda m: m.get("subject_travel_before_active")),
]


def compare(before: dict, after: dict) -> dict:
    """What changed between two reports of the same scenario."""
    rows = []
    for name, get in COMPARED:
        was, now = get(before["measurements"]), get(after["measurements"])
        if was == now:
            continue
        delta = None
        if isinstance(was, (int, float)) and isinstance(now, (int, float)):
            delta = round(now - was, 3)
        rows.append({"metric": name, "before": was, "after": now, "delta": delta})
    return {
        "schema": "ambition.moveset_report_diff.v1",
        # ⛔ COMPARING TWO DIFFERENT SCENARIOS IS NOT A DIFF OF A CHANGE. Naming
        # both makes a mismatched pair visible instead of persuasive.
        "before_scenario": before["scenario"],
        "after_scenario": after["scenario"],
        "comparable": before["scenario"] == after["scenario"],
        "changes": rows,
    }


def compare_text(diff: dict) -> str:
    if not diff["comparable"]:
        head = (
            "⚠ these two reports are NOT the same scenario — the comparison below "
            "mixes a change in the move with a change in what it was measured against.\n\n"
        )
    else:
        head = ""
    if not diff["changes"]:
        return head + "no measured difference\n"
    width = max(len(row["metric"]) for row in diff["changes"])
    lines = [
        f"{row['metric']:<{width}}  {_fmt(row['before'])} → {_fmt(row['after'])}"
        + (f"  ({row['delta']:+g})" if isinstance(row["delta"], (int, float)) else "")
        for row in diff["changes"]
    ]
    return head + "\n".join(lines) + "\n"


def _load_matches(path: Path, character: str | None, verb: str | None) -> tuple[list, float, dict]:
    doc = json.loads(path.read_text(encoding="utf8"))
    takes = doc.get("takes", doc) if isinstance(doc, dict) else doc
    sim_hz = doc.get("sim_hz", DEFAULT_SIM_HZ) if isinstance(doc, dict) else DEFAULT_SIM_HZ
    matches = [
        t
        for t in takes
        if (character is None or t.get("character") == character)
        and (verb is None or t.get("verb") == verb)
    ]
    if not matches:
        raise SystemExit(
            f"no take in {path} matches character={character!r} verb={verb!r}; "
            f"it holds {sorted({t.get('character') for t in takes})}"
        )
    return matches, sim_hz, doc if isinstance(doc, dict) else {}


def _load(path: Path, character: str | None, verb: str | None) -> tuple[dict, float, dict]:
    matches, sim_hz, doc = _load_matches(path, character, verb)
    return matches[0], sim_hz, doc


def coverage_atlas(takes: list, sim_hz: float) -> tuple[list, str]:
    """Map initial target positions to the observed results of one move."""
    scenarios = {
        (take["character"], take["target"], take["verb"], take["target_behavior"],
         tuple(take.get("target_guard") or ()), tuple(take.get("target_press") or ()))
        for take in takes
    }
    if len(scenarios) != 1 or any(take.get("chain") for take in takes):
        raise ValueError("select one subject, target, behavior, and unchained move")

    cells = []
    for take in takes:
        offset = take.get("requested_target_offset")
        if offset is None:
            raise ValueError("record target positions with moveset_takes --target-offsets")
        metrics = measure(take, sim_hz)
        receptions = [
            {"tick": tick, **hit}
            for tick, frame in enumerate(take["frames"])
            for hit in frame.get("target_receptions", [])
        ]
        subject_id = take.get("subject_id")
        capture = next((
            {"tick": tick, "guarding": body.get("guarding")}
            for tick, frame in enumerate(take["frames"])
            for body in frame.get("bodies", [])
            if subject_id and body.get("role") == "target" and body.get("held_by") == subject_id
        ), None)
        if take.get("target_placement") != "placed":
            result = "Invalid placement"
        elif not take.get("reached_intended_move"):
            result = "Move unavailable" if take.get("outcome") == "unbound" else "Press failed"
        elif capture:
            result = "Capture"
        elif receptions:
            result = ", ".join(dict.fromkeys(hit["decision"] for hit in receptions))
        elif take.get("intended_authors_offense") is False:
            result = "No attack authored"
        elif take.get("reach", {}).get("contacted_target"):
            result = "Contact"
        elif metrics["target_overlap_ticks"]:
            result = "Overlap only"
        else:
            result = "Miss"
        cells.append({
            "requested_offset": offset,
            "offset_at_press": take.get("target_offset_at_press"),
            "placement": take.get("target_placement"),
            "result": result,
            "moves": take.get("moves_seen"),
            "active_windows": metrics["live_volume_windows"],
            "closest_bounds_gap_px": take.get("reach", {}).get("closest_bounds_gap_px"),
            "receptions": receptions,
            "capture": capture,
            "consequences": [
                contact for contact in metrics["consequence_chain"]
                if contact["victim_role"] == "target"
            ],
        })

    grid: dict = {}
    for cell in cells:
        at = tuple(cell["requested_offset"])
        grid.setdefault(at, set()).add(cell["result"])
    forward = sorted({x for x, _ in grid})
    down = sorted({y for _, y in grid})
    subject, target, verb, behavior, guard, press = scenarios.pop()
    if guard:
        behavior = f"{behavior} on ticks {guard[0]}–{guard[1] - 1}"
    if press:
        behavior = f"{behavior} {press[0]} on tick {press[1]}"
    rows = [
        f"# {subject} {verb} against {target} ({behavior})",
        "",
        "Offsets are in pixels. Columns run forward from the attacker. Rows run down.",
        "",
        "| Down / forward | " + " | ".join(f"{x:g}" for x in forward) + " |",
        "| --- |" + " --- |" * len(forward),
    ]
    for y in down:
        results = [" / ".join(sorted(grid.get((x, y), ()))) for x in forward]
        rows.append(f"| {y:g} | " + " | ".join(results) + " |")
    return cells, "\n".join(rows) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--takes", required=True, type=Path, help="a moveset_takes takes.json")
    parser.add_argument("--character", help="subject catalog id")
    parser.add_argument("--verb", help="repertoire verb")
    parser.add_argument("--out", type=Path, help="directory for report.json + summary.md")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--against", type=Path, help="a second takes.json to compare this one against"
    )
    modes.add_argument("--coverage", action="store_true", help="map the results of target offsets")
    args = parser.parse_args()

    if args.coverage:
        matches, sim_hz, bundle = _load_matches(args.takes, args.character, args.verb)
        try:
            cells, text = coverage_atlas(matches, sim_hz)
        except ValueError as error:
            parser.error(str(error))
        if args.out:
            args.out.mkdir(parents=True, exist_ok=True)
            atlas = {
                "provenance": provenance(matches[0], args.takes, bundle),
                "sim_hz": sim_hz,
                "target": matches[0]["target"],
                "target_behavior": matches[0]["target_behavior"],
                "target_guard": matches[0].get("target_guard"),
                "target_press": matches[0].get("target_press"),
                "cells": cells,
            }
            (args.out / "coverage.json").write_text(json.dumps(atlas, indent=2), encoding="utf8")
            (args.out / "coverage.md").write_text(text, encoding="utf8")
        print(text)
        return 0

    take, sim_hz, bundle = _load(args.takes, args.character, args.verb)
    doc = report(take, sim_hz, args.takes, bundle)

    if args.against:
        other, other_hz, other_bundle = _load(args.against, args.character, args.verb)
        diff = compare(report(other, other_hz, args.against, other_bundle), doc)
        print(compare_text(diff))
        if args.out:
            args.out.mkdir(parents=True, exist_ok=True)
            (args.out / "diff.json").write_text(json.dumps(diff, indent=2), encoding="utf8")
            print(f"file://{(args.out / 'diff.json').resolve()}")
        return 0

    text = summary(doc)
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
        (args.out / "report.json").write_text(json.dumps(doc, indent=2), encoding="utf8")
        (args.out / "summary.md").write_text(text, encoding="utf8")
        # ⭐ THE PER-TICK TRACE, one JSON object per line. `report.json` is the
        # authority and `summary.md` is the read; this is what a question the
        # report did not anticipate is answered from, without loading a 5MB
        # recording of the whole grid.
        with (args.out / "trace.jsonl").open("w", encoding="utf8") as trace:
            for tick, frame in enumerate(take.get("frames") or []):
                trace.write(json.dumps({"tick": tick, **frame}) + "\n")
        # The filmstrip, from the one tool that draws one.
        try:
            sheet = _filmstrip(take)
        except Exception as error:  # noqa: BLE001 - a missing picture is not a failed report
            print(f"(no filmstrip: {error})")
        else:
            (args.out / "filmstrip.svg").write_text(sheet, encoding="utf8")
        print(text)
        print(f"file://{(args.out / 'report.json').resolve()}")
        print(f"file://{args.out.resolve()}")
    else:
        print(text)
    return 0


def _filmstrip(take: dict) -> str:
    """The key-frame sheet, from `render_take_diagnostic`.

    ⛔ NOT A SECOND DRAWING. One tool draws a diagnostic sheet; this bundles the
    one it draws.
    """
    import importlib.util
    import sys

    if "render_take_diagnostic" not in sys.modules:
        spec = importlib.util.spec_from_file_location(
            "render_take_diagnostic", Path(__file__).resolve().parent / "render_take_diagnostic.py"
        )
        module = importlib.util.module_from_spec(spec)
        sys.modules["render_take_diagnostic"] = module
        spec.loader.exec_module(module)
    return sys.modules["render_take_diagnostic"].sheet(take)


if __name__ == "__main__":
    raise SystemExit(main())
