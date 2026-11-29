#!/usr/bin/env python3
"""Write each music score's own record of where it came from.

    python3 scripts/regen/music_provenance.py --check
    python3 scripts/regen/music_provenance.py --fill [--dry-run]
    python3 scripts/regen/music_provenance.py --stamp <cue> --by 'Claude Opus 5.5' [--recomposed]

A score carries two lines under its ``id:`` (the music renderer's
``dev/score_record.py`` says what they mean): ``created``, when it was
first committed and by which model, and ``composed``, when the composition
it is now was made and by which model. Git records every tweak; these two
lines keep the answers that matter with the score, for a checkout that does
not have the whole history.

``--check``   exit 1 naming each committed active score that lacks either line.
``--fill``    write the missing lines from Git (``tools/ambition_editor/asset_index/score_history.py``),
              and move ``composed`` up to a newer rework that Git shows (an
              archived ``<cue>_vN``, or a commit named "Recompose ..."). A
              score whose first commit is an epoch import, with no design
              history store to look past it, is named and left alone.
``--stamp``   write the lines by hand for a score before its commit: ``created``
              (if it has none) and ``composed`` (always with ``--recomposed``),
              dated now, ``basis: stated``.
"""

from __future__ import annotations

import argparse
import datetime
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "tools" / "ambition_music_renderer"
SCORES = TOOL / "scores" / "active"
sys.path.insert(0, str(TOOL / "dev"))
sys.path.insert(0, str(ROOT / "tools" / "ambition_editor"))

import score_record  # noqa: E402

#: The repository each history segment is.
REPOSITORY = {"A0": "ambition", "R0": "ambition_music_renderer", "R1": "ambition_music_renderer"}


def _record(text: str, key: str) -> dict | None:
    import yaml  # noqa: PLC0415

    line = score_record.record_line(text, key)
    if not line:
        return None
    value = yaml.safe_load(line).get(key)
    return value if isinstance(value, dict) else None


def _line(key: str, row: dict) -> str:
    return score_record.format_record(key, row["date"], row["who"] or "unknown", row["basis"] or "unknown",
                                      f"{REPOSITORY.get(row['segment'], row['segment'])}@{row['sha']}")


def committed_scores() -> list[Path]:
    done = subprocess.run(["git", "-C", str(TOOL), "ls-files", "--", "scores/active/*" + ".music.yaml"],
                          capture_output=True, text=True, check=True)
    return [TOOL / line for line in done.stdout.split()]


def check() -> int:
    missing = []
    for path in committed_scores():
        text = path.read_text()
        lacking = [key for key in score_record.KEYS if not score_record.record_line(text, key)]
        if lacking:
            missing.append(f"{path.relative_to(ROOT)}: no {' or '.join(lacking)}")
    for row in missing:
        print(row)
    if missing:
        print(f"{len(missing)} score(s) lack their records: run python3 scripts/regen/music_provenance.py --fill")
    return int(bool(missing))


def fill(dry_run: bool) -> int:
    from asset_index import score_history  # noqa: PLC0415

    history = score_history.collect(ROOT, TOOL)
    changed, unknown = [], []
    for path in sorted(SCORES.glob("*.music.yaml")):
        cue = path.name[: -len(".music.yaml")]
        text = original = path.read_text()
        rows = history.get(cue) or {}
        origin, composition = rows.get("origin"), rows.get("composition")
        if not score_record.record_line(text, "created"):
            if origin and origin["kind"] == "added":
                text = score_record.stamp(text, _line("created", origin))
            else:
                unknown.append(cue)
        if composition and composition["kind"] in {"added", "recomposed"}:
            recorded = _record(text, "composed")
            newer = recorded and composition["kind"] == "recomposed" and str(recorded.get("at", "")) < composition["date"] \
                and not str(recorded.get("commit", "")).endswith("@" + composition["sha"])
            if recorded is None or newer:
                text = score_record.stamp(text, _line("composed", composition))
        if text != original:
            changed.append(cue)
            if not dry_run:
                path.write_text(text)
    print(f"{'would write' if dry_run else 'wrote'} {len(changed)} score(s)" + (f": {', '.join(changed)}" if changed else ""))
    if unknown:
        print(f"{len(unknown)} score(s) have no first commit in the history at hand (an epoch import, or not committed): "
              f"{', '.join(unknown)}. Run on a checkout with the design history store, or --stamp a new score.")
    return 0


def stamp(cue: str, by: str, recomposed: bool) -> int:
    path = SCORES / f"{cue}.music.yaml"
    text = path.read_text()
    now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    if not score_record.record_line(text, "created"):
        text = score_record.stamp(text, score_record.format_record("created", now, by, "stated", ""))
    if recomposed or not score_record.record_line(text, "composed"):
        text = score_record.stamp(text, score_record.format_record("composed", now, by, "stated", ""))
    path.write_text(text)
    print(f"stamped {path.relative_to(ROOT)}")
    return 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="exit 1 if a committed active score lacks its records")
    mode.add_argument("--fill", action="store_true", help="write missing records from Git")
    mode.add_argument("--stamp", metavar="CUE", help="write a score's records by hand, dated now")
    parser.add_argument("--by", help="the model that wrote the score (with --stamp)")
    parser.add_argument("--recomposed", action="store_true", help="with --stamp: the score is a new composition")
    parser.add_argument("--dry-run", action="store_true", help="with --fill: write nothing")
    args = parser.parse_args(argv)
    if args.check:
        return check()
    if args.fill:
        return fill(args.dry_run)
    if not args.by:
        parser.error("--stamp needs --by MODEL")
    return stamp(args.stamp, args.by, args.recomposed)


if __name__ == "__main__":
    sys.exit(main())
