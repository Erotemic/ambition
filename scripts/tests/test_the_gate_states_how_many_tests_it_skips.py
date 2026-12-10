"""The coverage footer's gated-test COUNT must not rot.

`run_tests.py`'s footer has always said the default plan does not cover "tests
behind `#[cfg(feature = ...)]`". That is true and gives no magnitude, and the
magnitude is the whole point: measured 2026-09-03 it is 783 tests across 29
crates, which makes it the largest omission the footer names. A reader who meets
the qualitative caveat reads past it; one who meets a number does not.

The footer asks the scanner for the number at each run (`gated_test_count`),
so it cannot drift from the tool it sends you to. These tests hold that the
footer states a number at all and says why nothing runs those tests.

⚠ The scanner's own count is approximate and says so (it over-counts default-on
features and under-counts transitively gated modules).
"""

from __future__ import annotations

import importlib.util
import re
import subprocess
import sys
from pathlib import Path

import pytest

REPO = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip()
)
GATE = REPO / "scripts/run_tests.py"


def load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def footer() -> str:
    gate = load(GATE, "gate_under_test")
    return gate.coverage_notice(exhaustive=False, filtered=False)


def test_the_footer_states_a_number_at_all(footer):
    """⛔ THE PREMISE. If the footer stops naming a count, the assertions below
    would have nothing to compare and could pass by matching nothing."""
    assert re.search(r"\b\d{2,}\s+tests\s+across\s+\d+\s+crates", footer), (
        "the footer no longer states the gated-test magnitude:\n" + footer
    )


def test_the_footer_says_where_the_union_job_lives(footer):
    """Naming the count without naming WHY nothing runs it leaves the reader to
    guess that some other job might cover it."""
    assert "everything" in footer and "union" in footer.lower()


def test_the_exhaustive_plan_does_not_carry_the_warning(footer):
    """The omission is real only for the non-exhaustive plan; printing it after
    a run that DID execute the union job would be false."""
    gate = load(GATE, "gate_under_test")
    assert "tests across" not in gate.coverage_notice(exhaustive=True, filtered=False)


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-q"]))
