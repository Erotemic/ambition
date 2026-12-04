#!/usr/bin/env python3
"""A cargo test runner that runs the unit tests of the named crates only.

    cargo test --workspace --lib --config 'target.<triple>.runner=["python3", "<this>", "a,b"]'

`./run_tests.sh --changed` builds the unit tests of the whole workspace, as
the full run does, and runs those of the crates the change selected. Naming
the crates to cargo instead (`-p`, or `--workspace --exclude`) changes which
features cargo unifies, and each new set of crates compiled the shared
dependencies again: 2.5 min for two crates on a warm tree (2026-12-04).

Cargo calls the runner with the test binary and its arguments. A binary whose
crate is not named prints what an empty libtest run prints, so the per-test
ledger reads it as a binary that ran no tests. `RUSTC_BOOTSTRAP` is set for
the binary as `run_tests.LIBTEST_TIMES` sets it, for `--report-time`.
"""
from __future__ import annotations

import os
import sys

EMPTY_RUN = ("\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; "
             "0 filtered out; finished in 0.00s\n")


def crate_of(binary: str) -> str:
    """`target/debug/deps/ambition_render-1f2e3d` is `ambition_render`."""
    return os.path.basename(binary).rsplit("-", 1)[0]


def main(argv: list[str]) -> int:
    crates, binary, *args = argv
    if crate_of(binary) in set(crates.split(",")):
        os.execve(binary, [binary, *args], {**os.environ, "RUSTC_BOOTSTRAP": "1"})
    print(EMPTY_RUN)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
