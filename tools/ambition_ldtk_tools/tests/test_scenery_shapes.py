"""The table of the shapes of the scenery pictures."""

from __future__ import annotations

import numpy as np
import pytest

from ambition_ldtk_tools import scenery_shapes


def _filled(row, name, shape):
    cw, ch = row["cell"]
    h, w = shape
    out = np.zeros(shape, int)
    for x0, y0, x1, y1 in row[name]:
        out[round(y0 * ch * h):round(y1 * ch * h), round(x0 * cw * w):round(x1 * cw * w)] += 1
    return out


@pytest.mark.parametrize("shape", [(300, 500), (96, 96), (41, 700)])
def test_the_cover_holds_all_art_and_the_core_only_solid_art(shape):
    y, x = np.mgrid[:shape[0], :shape[1]]
    away = np.hypot((x / shape[1] - 0.45) * 2.4, (y / shape[0] - 0.5) * 2.2)
    alpha = np.where(away < 0.8, 255, np.where(away < 0.9, 90, 0)).astype(np.uint8)
    row = scenery_shapes.shape_of(alpha)
    cover, core = _filled(row, "cover", shape), _filled(row, "core", shape)
    assert cover.max() == 1 and core.max() <= 1, "no two rectangles overlap"
    assert (cover[alpha > 0] == 1).all()
    assert (alpha[core > 0] == 255).all()
    assert cover.mean() < 0.95


def test_a_table_keeps_the_row_of_a_picture_that_is_not_here(tmp_path):
    class Art:
        def read_target(self, *_):
            raise FileNotFoundError

    shapes = scenery_shapes.Shapes(Art(), tmp_path / "shapes.json")
    shapes.pictures = {"hill": {"0": {"cell": [0.5, 0.5], "cover": [[0, 0, 1, 2]], "core": []}}}
    assert shapes.update([("hill", 0)]) == ([], [("hill", 0)])
    shapes.write()
    again = scenery_shapes.Shapes(path=tmp_path / "shapes.json")
    assert again.cover_of("hill", 0) == 0.5 and again.cover_of("cloud", 0) == 1.0
