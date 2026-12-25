"""Sprite triage checks on synthetic frames."""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import triage


def _frame(w=120, h=80):
    return np.zeros((h, w, 4), dtype=np.uint8)


def _block(frame, x, y, w, h, colour=(200, 60, 40)):
    frame[y:y + h, x:x + w, :3] = colour
    frame[y:y + h, x:x + w, 3] = 255
    return frame


def _row(name, rgba, frames=1):
    return {"target": name, "animated_frames": frames, **triage.measure(rgba),
            "signature": triage._signature(rgba).tolist()}


def test_separate_shapes_are_counted_and_specks_are_not():
    frame = _frame(400, 120)
    for x in (10, 150, 290):
        _block(frame, x, 20, 90, 80)
    frame[5, 5, 3] = 255  # a speck under 2% of the shape
    row = triage.measure(frame)
    assert row["islands"] == 3
    flags = triage.flag({"target": "market_racks", "animated_frames": 1, **row},
                        dupes={}, words=set(), low={"edge_density": 0.0, "colours_per_sqrt_area": 0.0}, frames={})
    assert "composite" in flags and "giant_texture" not in flags


def test_a_mirrored_copy_is_a_duplicate_and_a_recolour_is_a_variant():
    left = _block(_block(_frame(), 10, 10, 60, 60), 70, 50, 40, 20, (30, 30, 200))
    mirrored = left[:, ::-1].copy()
    recoloured = left.copy()
    recoloured[..., :3] = 255 - recoloured[..., :3]
    rows = [_row("chair_left", left), _row("chair_right", mirrored), _row("chair_teal", recoloured)]
    dupes = triage.duplicates(rows)
    frames = {r["target"]: 1 for r in rows}
    low = {"edge_density": 0.0, "colours_per_sqrt_area": 0.0}
    flags = triage.flag(rows[0], dupes=dupes, words=set(), low=low, frames=frames)
    assert flags["duplicate"] == "mirrored version of chair_right"
    teal = triage.flag(rows[2], dupes=dupes, words=set(), low=low, frames=frames)
    assert "duplicate" not in teal and "variant" in teal


def test_animated_states_with_one_first_frame_are_not_copies():
    frame = _block(_frame(), 10, 10, 60, 60)
    rows = [_row("fan_on", frame, frames=6), _row("fan_off", frame.copy(), frames=1)]
    dupes = triage.duplicates(rows)
    flags = triage.flag(rows[1], dupes=dupes, words=set(), low={"edge_density": 0.0, "colours_per_sqrt_area": 0.0},
                        frames={"fan_on": 6, "fan_off": 1})
    assert "duplicate" not in flags and "variant" in flags


def test_a_prop_named_after_a_character_ends_with_its_name():
    characters = triage.character_names(["fell_sheep", "authority_baggage"], props={"barrow_crate"})
    assert triage.living("hill_fell_sheep_grazing", characters) == "fell_sheep"
    assert triage.living("authority_baggage_cart", characters) is None
