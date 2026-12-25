"""A room places a prop by the density that its published sheet states."""
import sys
from pathlib import Path

import pytest

SPECS = Path(__file__).resolve().parents[1] / "specs"


def _sheet(anchors):
    return ('[(\n    target: "x",\n    frame_width: 400,\n    frame_height: 200,\n'
            '    body_metrics: Some((body_pixel_bbox: Some((x: 40, y: 20, w: 320, h: 160)))),\n    rows: [\n'
            '    (\n        animation: "idle",\n        frame_count: 1,\n        rects: [\n'
            f'            (x: 1, y: 1, w: 320, h: 160, page: 0, anchors: {{{anchors}}}),\n        ],\n    ),\n    ],\n)]\n')


@pytest.mark.parametrize("anchors, px", [
    ('"foot": (x: 200.0, y: 200.0), "unit": (x: 4.0, y: 4.0)', 4),
    ('"foot": (x: 200.0, y: 200.0)', 2),
])
def test_a_piece_uses_the_density_of_its_sheet(tmp_path, monkeypatch, anchors, px):
    monkeypatch.syspath_prepend(str(SPECS))
    import district_scenery
    from ambition_ldtk_tools.edit import look

    path = tmp_path / "x_spritesheet.ron"
    path.write_text(_sheet(anchors))
    monkeypatch.setattr(look, "published_sheet", lambda *_: path)
    placed = {}
    monkeypatch.setattr(district_scenery, "prop", lambda name, kind, x, y, w, h, **_: placed.update(box=(x, y, w, h)))
    district_scenery.piece("x", 100, 50)
    assert placed["box"] == (100 + 40 / px, 50 + 20 / px, 320 / px, 160 / px)
