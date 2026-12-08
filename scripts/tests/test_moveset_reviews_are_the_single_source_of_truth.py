"""Check historical moveset attribution, not design protection.

The legacy manifest names record whether a moveset file quotes Jon. They
are not a list of protected moves. The current design constraints are in
section 1 of the reviews page; historical suggestions and unprotected
moves are open to redesign. Keep the two sets accurate when adding or
editing a moveset file.
"""

import pathlib
import re

REPO = pathlib.Path(__file__).resolve().parents[2]
PAGE = REPO / "docs/planning/demos/moveset-reviews.md"
MOVESETS = REPO / "game/ambition_content/src"
# The moves of most fighters are content, and their prose moved with them.
MOVE_FILES = REPO / "game/ambition_content/assets/data/movesets"

MAINTAINER = re.compile(r"\bJon\b")


def _manifest(text, key):
    match = re.search(rf"<!--\s*{key}:\s*(.*?)\s*-->", text)
    assert match, f"the reviews page carries no `{key}` manifest comment"
    return {slug.strip() for slug in match.group(1).split(",") if slug.strip()}


def _fighters():
    """slug -> whether its move file or its moveset tests quote the maintainer."""
    found = {}
    for path in sorted(MOVESETS.glob("*_moveset.rs")) + sorted(MOVE_FILES.glob("*.ron")):
        slug = path.name[: -len("_moveset.rs")] if path.suffix == ".rs" else path.stem
        found[slug] = found.get(slug, False) or bool(MAINTAINER.search(path.read_text()))
    return found


def test_the_reviews_page_agrees_with_the_code_about_whose_moves_these_are():
    assert PAGE.exists(), f"the reviews page is gone: {PAGE}"
    text = PAGE.read_text()
    reviewed = _manifest(text, "reviewed-fighters")
    free = _manifest(text, "free-fighters")

    fighters = _fighters()
    assert fighters, "no `*_moveset.rs` files found — the guard is scanning nothing"

    overlap = reviewed & free
    assert not overlap, (
        "these fighters are listed in BOTH attribution categories, so the "
        f"page contradicts itself: {sorted(overlap)}"
    )

    in_code = set(fighters)
    listed = reviewed | free
    assert listed == in_code, (
        "the reviews page and the roster disagree about which fighters exist.\n"
        f"  on the page, not in code: {sorted(listed - in_code)}\n"
        f"  in code, not on the page: {sorted(in_code - listed)}\n"
        "⇒ A new fighter must be classified as reviewed or free — defaulting to "
        "neither leaves the attribution record incomplete."
    )

    # Check the legacy free-fighters attribution set.
    wrongly_free = sorted(slug for slug in free if fighters[slug])
    assert not wrongly_free, (
        f"these fighters are listed as having no quoted maintainer input but their moveset files "
        f"quote the maintainer: {wrongly_free}.\n"
        "⇒ Move them to the historical reviewed set. This does not protect a move."
    )

    # Check the other attribution direction.
    wrongly_reviewed = sorted(slug for slug in reviewed if not fighters[slug])
    assert not wrongly_reviewed, (
        f"these fighters are listed as REVIEWED but their moveset files carry no "
        f"maintainer input at all: {wrongly_reviewed}.\n"
        "⇒ Move them to the historical free set; do not misattribute design work."
    )

    # ⛔ ANTI-VACUITY. Two empty manifests satisfy every assertion above, and so
    # does a roster nobody has spoken about.
    assert len(reviewed) >= 5 and len(free) >= 1, (
        f"the manifest lists {len(reviewed)} reviewed and {len(free)} free "
        "fighters, which is too few for this guard to be checking anything"
    )
