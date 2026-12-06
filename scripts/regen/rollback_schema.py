#!/usr/bin/env python3
"""Record the rollback schema baselines from the live registry.

A rollback row added, removed or renamed changes three recorded files. None of
them is edited by hand:

1. `game/ambition_app/tests/rollback_schema_baseline.txt`, the readable dump.
   Written by app_it's `the_rollback_schema_matches_its_recorded_baseline`
   under `AMBITION_BLESS=1` (a Cargo build of `app_it`).
2. The peer slice in `scripts/baselines/rollback-schema-baseline.json`, read
   from that dump. Refused while a custom checksum's projection changed under
   an unchanged row at the same version: the fingerprint cannot see that
   change, so it needs `GGRS_ROLLBACK_SCHEMA_VERSION` bumped first.
3. The encoded types in the same JSON, read from the source.

A row change needs no version bump: the peer fingerprint hashes every row
(`RollbackRegistry::mechanical_dump`). Bump the version only when encoded bytes
change (`scripts/measure/rollback_codec_shape.py` says so) or when step 2
refuses.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO))

from scripts.checks import check_absence_contracts as contracts  # noqa: E402


def record_dump(jobs: int) -> None:
    """Write the readable dump from the live registry."""
    command = [
        "cargo", "test", "-j", str(jobs), "-q", "-p", "ambition_app",
        "--features", "rl_sim", "--test", "app_it", "--",
        "rollback_schema_baseline::the_rollback_schema_matches_its_recorded_baseline",
        "--exact",
    ]
    env = dict(os.environ, AMBITION_BLESS="1", RUST_TEST_THREADS="1")
    subprocess.run(command, cwd=REPO, env=env, check=True)


def freeze(root: Path) -> list[str]:
    """Re-freeze the JSON baseline; return the projection moves that refuse it."""
    moves, _stale = contracts.peer_checksum_schema_violations(root)
    if moves:
        return moves
    path = root / contracts.ROLLBACK_SCHEMA_BASELINE
    baseline = json.loads(path.read_text())
    version, rows = contracts.peer_checksum_schema(root)
    baseline["peer_checksum_schema"] = {"version": version, "rows": rows}
    baseline["encoded_types"] = contracts.rollback_schema_usage(root)["encoded_types"]
    path.write_text(json.dumps(baseline, indent=2, ensure_ascii=False) + "\n")
    return []


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--no-cargo", action="store_true", help="keep the recorded dump; re-freeze the JSON from it")
    parser.add_argument("--jobs", type=int, default=6, help="Cargo build jobs (default 6)")
    args = parser.parse_args()

    if not args.no_cargo:
        record_dump(args.jobs)
    contracts.rollback_schema_usage.cache_clear()
    moves = freeze(REPO)
    if moves:
        print("refused: a projection moved under an unchanged schema version", file=sys.stderr)
        for move in moves:
            print(f"  {move}", file=sys.stderr)
        print(
            "Bump GGRS_ROLLBACK_SCHEMA_VERSION in "
            "crates/ambition_platformer2d_runtime/src/rollback/registry.rs with a "
            "version-log line, then run this again.",
            file=sys.stderr,
        )
        return 1
    subprocess.run(
        ["git", "diff", "--stat", "--", contracts.ROLLBACK_SCHEMA_DUMP, contracts.ROLLBACK_SCHEMA_BASELINE],
        cwd=REPO,
        check=False,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
