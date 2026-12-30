"""The review picture of the parts viewer compares whole shapes correctly."""
import sys
from pathlib import Path

import pytest

pytest.importorskip("PIL")
from PIL import Image, ImageDraw  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "dev"))
import cast_parts  # noqa: E402


def test_a_reference_loses_its_background_and_keeps_its_white_parts(tmp_path):
    sheet = Image.new("RGB", (60, 80), (220, 225, 238))
    draw = ImageDraw.Draw(sheet)
    draw.rectangle((0, 0, 3, 3), fill="black")  # A label touches the corner.
    draw.rectangle((10, 10, 50, 70), fill="purple")
    draw.rectangle((15, 15, 20, 20), fill="white")
    draw.rectangle((25, 30, 35, 50), fill=(220, 225, 238))  # The gap between an arm and the body.
    sheet.save(tmp_path / "sheet.png")
    alpha = cast_parts._cut_out(str(tmp_path / "sheet.png")).getchannel("A")
    assert [alpha.getpixel(at) for at in ((55, 40), (12, 12), (17, 17), (30, 40))] == [0, 255, 255, 0]


def test_the_overlay_tells_missing_from_extra():
    old, new = Image.new("RGBA", (20, 10)), Image.new("RGBA", (20, 10))
    old.paste((9, 9, 9, 255), (0, 0, 12, 10))
    new.paste((9, 9, 9, 255), (8, 0, 20, 10))
    result = cast_parts.overlay(old, new)
    red, both, blue = (result.getpixel((x, 5)) for x in (2, 10, 18))
    assert red[0] > 200 and blue[2] > 200 and max(both[:3]) < 40
