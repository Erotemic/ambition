#!/usr/bin/env python3
"""How big is every authored strike volume, read straight off the content files?

⭐⭐ THIS COSTS MILLISECONDS AND USED TO COST AN APP BOOT. The extents census
behind `D-STRIKE-GENEROSITY` was computed from a `moveset_takes` recording —
build the engine, boot a headless app, drive a match, parse JSON. Since the move
tables became content (fast-iteration I2 step 5) the same numbers are in
`game/ambition_content/assets/data/movesets/*.ron`, so re-running the census
after a tuning edit is a file read.

⛔ IT IS THE AUTHORED VOLUME, NOT THE RESOLVED ONE, AND THE DIFFERENCE MATTERS
FOR EXACTLY ONE THING. A sprite-manifest fighter's drawn hitbox is inflated by
its spec's `hitbox.inflate` in FRAME space, which this file knows nothing about.
⇒ Read this as "what the move table asks for", which is the number a content
edit changes, and NOT as "what the player's box is" for manifest-road fighters.

⚠ AND IT SAYS NOTHING ABOUT THE BODY. The ratio that decides whether a swing
feels like it connects is strike-area-over-BODY-area, and a body's extents come
from its sprite, not from its move table. `scripts/measure/measure_strike_area_over_body.py`
is the instrument for that and still needs a recording; this one answers the
cheaper half — "which authored boxes are small in absolute terms, and where".

    python3 scripts/measure/measure_authored_strike_extents.py
    python3 scripts/measure/measure_authored_strike_extents.py --verb attack_forward
"""
from __future__ import annotations

import argparse
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "lib"))
from ron_text import Ron  # noqa: E402

MOVESETS = pathlib.Path(__file__).resolve().parent.parent.parent / (
    "game/ambition_content/assets/data/movesets"
)

#: What each entity takes, `[(from, move)]`, filled by [`read_tables`].
TAKEN: dict[str, list[tuple[str, str]]] = {}


def authored(path: pathlib.Path) -> list[tuple[str, dict]]:
    """`(entity, its contracts)`, in file order. An entity borrows and binds
    verbs for itself, so a file with several entities is several tables."""
    return [(e["id"], e["contracts"]) for e in Ron(path.read_text()).parse()["entities"]]


def boxes(value) -> list[tuple[float, float]]:
    """Every `half_extents` in one window, however its shape is spelled."""
    if isinstance(value, list):
        return [box for item in value for box in boxes(item)]
    if not isinstance(value, dict):
        return []
    own = [tuple(map(float, value["half_extents"]))] if "half_extents" in value else []
    return own + [box for key, item in value.items() if key != "half_extents" for box in boxes(item)]


def moves_of(path: pathlib.Path, entity: str, contracts: dict) -> dict[tuple[str, str], dict]:
    """`(entity, move) -> the authored move`: the ones this entity states itself.

    ⛔ KEYED BY THE FULL PATH TO THE RECORD. A move id is unique WITHIN its
    entity, and a repeat there is a bug, not a merge: summing it is what
    produced a doubled count once, so it is refused where it happens.
    """
    found: dict[tuple[str, str], dict] = {}
    for move in (contracts.get("moveset") or {}).get("moves", []):
        key = (entity, move["id"])
        if key in found:
            raise SystemExit(f"{path.name}: `{move['id']}` appears twice under `{entity}`")
        found[key] = move
    return found


def active_windows(move: dict) -> list[dict]:
    return [w for w in move.get("windows", []) if w["tag"] == "Active"]


def read_tables(paths, *measures) -> dict[str, tuple]:
    """`entity -> (verbs, records, ..., None)` for the files, borrows and takes
    resolved. Each of `measures` maps one authored move to what a census counts,
    and fills one `records` map keyed by `(entity, move)`."""
    tables: dict[str, tuple] = {}
    TAKEN.clear()
    for path in paths:
        for entity, contracts in authored(path):
            if entity in tables:
                raise SystemExit(f"{path.name}: `{entity}` is authored twice")
            moves = moves_of(path, entity, contracts)
            borrow = contracts.get("borrows")
            TAKEN[entity] = [(t["from"], m) for t in contracts.get("takes", []) for m in t["moves"]]
            tables[entity] = (
                dict((contracts.get("moveset") or {}).get("verbs", {})),
                *({key: measure(move) for key, move in moves.items()} for measure in measures),
                borrow and (borrow["archetype"], borrow["prefixes"]),
            )
    resolve_borrows(tables)
    return tables


def volumes_of(move: dict) -> list[tuple[float, float]]:
    return [box for window in active_windows(move) for box in boxes(window)]


def clock_of(move: dict) -> list[tuple[float, float]]:
    return [(w["start_s"], w["end_s"]) for w in active_windows(move)]


def borrowed(
    stem: str,
    owner: str,
    borrow: tuple[str, list[str]],
    a_verbs: dict[str, str],
    verbs: dict[str, str],
    a_records: dict,
    records: dict,
) -> tuple[dict[str, str], dict]:
    """One borrower's verbs and `(entity, move)` records, rebuilt as the engine does.

    The archetype's records are renamed into `owner`'s name
    (`MovesetContract::under_own_name`), the file's own records replace them by
    id, and a verb the file rebinds drops the move it displaced when no verb
    still binds it (`MovesetContract::overlaid_with`). Every census that reads
    the move files resolves a borrow here, so there is one copy of the rule.
    """
    archetype, prefixes = borrow
    ordered = sorted(prefixes, key=len, reverse=True)

    def renamed(move_id: str) -> str:
        # No prefixes: the borrower wears the table under the archetype's ids.
        if not prefixes:
            return move_id
        for prefix in ordered:
            if move_id.startswith(prefix):
                return owner + move_id[len(prefix):]
        raise SystemExit(f"{stem}.ron: `{move_id}` carries none of {prefixes}")

    whole_verbs = {verb: renamed(move) for verb, move in a_verbs.items()}
    whole = {(owner, renamed(m)): r for (e, m), r in a_records.items() if e == archetype}
    whole.update(records)
    for verb, move in verbs.items():
        displaced = whole_verbs.get(verb)
        whole_verbs[verb] = move
        if displaced and displaced != move and displaced not in whole_verbs.values():
            whole.pop((owner, displaced), None)
    return whole_verbs, whole


def resolve_borrows(tables: dict[str, tuple]) -> None:
    """Rebuild each borrower's whole table in place, as the engine does.

    `tables` is `entity -> (verbs, records, ..., borrow)`. Each `records` is a
    map keyed by `(entity, move)`; a census passes the ones it measures.
    """
    done: set[str] = set()

    def resolve(entity: str, below: tuple[str, ...]) -> None:
        if entity in done:
            return
        if entity in below:
            raise SystemExit(f"`{entity}` borrows its own table, through {list(below)}")
        verbs, *records, borrow = tables[entity]
        if borrow is not None:
            if borrow[0] not in tables:
                raise SystemExit(f"`{entity}` borrows `{borrow[0]}`, whose table no file authors")
            resolve(borrow[0], (*below, entity))
            a_verbs, *a_records, _ = tables[borrow[0]]
            whole = [
                borrowed(entity, entity, borrow, a_verbs, verbs, theirs, own)
                for theirs, own in zip(a_records, records)
            ]
            tables[entity] = (whole[0][0], *(w[1] for w in whole), None)
        done.add(entity)

    for entity in tables:
        resolve(entity, ())
    for entity in tables:
        for source, name in TAKEN.get(entity, []):
            for own, theirs in zip(tables[entity][1:-1], tables.get(source, ((),) * 9)[1:-1]):
                if (source, name) not in theirs:
                    raise SystemExit(f"`{entity}` takes `{name}` of `{source}`, which no file authors")
                own.setdefault((entity, name), theirs[(source, name)])


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--verb", default=None, help="report this verb only")
    ap.add_argument(
        "--clock",
        action="store_true",
        help="report the ACTIVE duration instead of the volume (seconds and frames at 60)",
    )
    args = ap.parse_args()

    files = sorted(MOVESETS.glob("*.ron"))
    if not files:
        print(f"no move tables under {MOVESETS} — nothing to census")
        return 2

    rows: list[tuple[str, str, str, float, float, float]] = []
    clock_rows: list[tuple[str, str, str, float, int]] = []
    tables = read_tables(files, volumes_of, clock_of)
    # ⛔ THE FLOOR. A mis-parse yields an empty map and a clean, empty report,
    # which is this repository's most repeated instrument failure.
    unread = sorted(entity for entity, table in tables.items() if not table[1])
    if unread:
        print(f"no move parsed for {unread} — the reader is broken")
        return 2
    for entity, (verbs, volumes, clocks, _) in sorted(tables.items()):
        for verb, move in sorted(verbs.items()):
            if args.verb and verb != args.verb:
                continue
            for (hx, hy) in volumes.get((entity, move), []):
                rows.append((entity, verb, move, hx, hy, 4.0 * hx * hy))
            windows = clocks.get((entity, move), [])
            if windows:
                live = sum(e - s for s, e in windows)
                clock_rows.append((entity, verb, move, live, len(windows)))
    if args.clock:
        # ⛔ THE CLOCK'S OWN FLOOR. A buffering bug yields zero windows and a
        # clean empty table, which reads exactly like a verb nobody authors.
        if not clock_rows:
            print("no Active WINDOWS matched — the clock reader is broken")
            return 2
        clock_rows.sort(key=lambda r: r[3])
        print(
            f"{'table':<46} {'verb':<20} {'move':<30} {'active_s':>9}"
            f"{'frames60':>10}{'windows':>9}"
        )
        for table, verb, move, live, n in clock_rows:
            print(
                f"{table:<46} {verb:<20} {move:<30} {live:>9.3f}"
                f"{live * 60.0:>10.1f}{n:>9}"
            )
        lo, hi = clock_rows[0][3], clock_rows[-1][3]
        print(
            f"\n{len(clock_rows)} move(s) with Active windows across {len(tables)} "
            f"table(s); live {lo:.3f}s ({lo * 60:.1f}f) to {hi:.3f}s ({hi * 60:.1f}f)"
        )
        return 0

    if not rows:
        print("no Active volumes matched — nothing to report")
        return 2

    # ⛔ ONE ROW PER VOLUME, AND THE COUNT SAYS SO. A multihit authors several
    # Active volumes in one move, so a reader comparing "the performer's 1512"
    # against "carl's 560" is comparing one box against one box — not a move
    # against a move. The `n` column is how many that move authors.
    per_move: dict[tuple[str, str], int] = {}
    for table, _verb, move, _hx, _hy, _area in rows:
        per_move[(table, move)] = per_move.get((table, move), 0) + 1
    rows.sort(key=lambda r: r[5])
    print(
        f"{'table':<46} {'verb':<20} {'move':<30} {'half_x':>7} {'half_y':>7}"
        f"{'area':>10}{'n':>4}"
    )
    for table, verb, move, hx, hy, area in rows:
        print(
            f"{table:<46} {verb:<20} {move:<30} {hx:>7.1f} {hy:>7.1f} {area:>9.0f}"
            f"{per_move[(table, move)]:>4}"
        )
    print(f"\n{len(rows)} authored Active volume(s) across {len(tables)} table(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
