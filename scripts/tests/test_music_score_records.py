"""Each committed music score carries its own `created:` and `composed:`
records (the music renderer's `dev/score_record.py`), and a composer that
writes the score again keeps them."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def test_every_committed_score_records_its_creation_and_composition(capsys):
    provenance = _load("music_provenance", ROOT / "scripts/regen/music_provenance.py")
    assert provenance.committed_scores(), "the premise: the music renderer has committed active scores"
    assert provenance.check() == 0, capsys.readouterr().out


def test_a_composer_writing_its_score_again_keeps_the_records(tmp_path):
    record = _load("score_record", ROOT / "tools/ambition_music_renderer/dev/score_record.py")
    path = tmp_path / "cue.music.yaml"
    path.write_text("schema: ambition.musicir.v3\nid: cue\n"
                    "created: {at: '2026-01-01T00:00:00+00:00', by: 'GPT', basis: unsigned, commit: 'r@1'}\n"
                    "composed: {at: '2026-02-01T00:00:00+00:00', by: 'Claude Opus 5.5', basis: declared, commit: 'r@2'}\n"
                    "title: Old\n")
    record.write_score(path, "schema: ambition.musicir.v3\nid: cue\ntitle: New\n")
    assert path.read_text() == ("schema: ambition.musicir.v3\nid: cue\n"
                                "created: {at: '2026-01-01T00:00:00+00:00', by: 'GPT', basis: unsigned, commit: 'r@1'}\n"
                                "composed: {at: '2026-02-01T00:00:00+00:00', by: 'Claude Opus 5.5', basis: declared, commit: 'r@2'}\n"
                                "title: New\n")
    # A score that states a new composition keeps that one, and its creation.
    record.write_score(path, "schema: ambition.musicir.v3\nid: cue\n"
                       "composed: {at: '2026-03-01T00:00:00+00:00', by: 'GPT-6', basis: stated, commit: ''}\ntitle: Newer\n")
    text = path.read_text()
    assert "by: 'GPT-6'" in text and "by: 'Claude Opus 5.5'" not in text and "commit: 'r@1'" in text
