"""A post under a sloped walk meets the walk: it does not stand over it."""
from ambition_ldtk_tools.area.structure import GRID, WALK_THICKNESS, chain_post_tops, chain_y

WALKS = (
    [(1464, 352), (1472, 352), (1496, 366), (1592, 444), (1632, 472), (1656, 480), (1672, 480)],
    [(0, 100), (400, 300)],
    [(0, 320), (320, 0)],
)


def test_a_post_meets_its_slope():
    for points in WALKS:
        posts = chain_post_tops(points)
        assert posts
        for x, top in posts:
            ends = [y for e in (x + 1, x + GRID - 1) if (y := chain_y(points, e)) is not None]
            slope = max(ends) - min(ends)
            assert max(ends) - top <= max(slope, GRID / 2) + 1, (points, x, top)
            assert top - min(ends) <= WALK_THICKNESS + slope / 2 + 1, (points, x, top)


def test_two_segments_share_the_post_at_their_joint():
    for points in WALKS:
        xs = [x for x, _ in chain_post_tops(points)]
        assert all(b - a > 2 * GRID for a, b in zip(xs, xs[1:]))
