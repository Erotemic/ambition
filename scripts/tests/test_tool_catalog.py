"""Command discovery follows intent and checks current source paths."""
import importlib.util
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from lib.tool_catalog import commands, inventory

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('catalog_query', ROOT / 'scripts/agent_query.py')
query = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = query
spec.loader.exec_module(query)


@pytest.mark.parametrize(('intent', 'expected'), [
    ('screenshot', 'capture_scene'), ('deterministic capture', 'capture_scene'),
    ('tune a move', 'moveset'), ('edit an LDtk room', 'ldtk'),
    ('inspect published assets', 'assets'), ('inspect ECS systems', 'ecs'),
    ('exploded view of a character', 'cast_parts'), ('clothing layers', 'cast_parts'),
    ('inspect character parts', 'cast_parts'), ('silhouette against the reference sheet', 'cast_parts'), ('compare characters side by side', 'cast_lineup'),
])
def test_intent_routes_to_owner(intent, expected):
    matches = query.ranked(commands(ROOT), intent, ('title', 'id', 'inputs', 'outputs'), 'title', 1)
    assert matches[0][1]['id'] == expected


def test_missing_source_remains_visible_without_claiming_availability(tmp_path):
    (tmp_path / 'scripts').mkdir()
    descriptor = tmp_path / 'scripts/commands.json'
    descriptor.write_text(json.dumps({'commands': [{'id': 'missing', 'requires': ['absent.py']}]}))
    assert commands(tmp_path)[0]['availability'] == 'missing source: absent.py'
    (tmp_path / 'absent.py').write_text('')
    assert commands(tmp_path)[0]['availability'].startswith('source present')
    descriptor.unlink()
    assert commands(tmp_path) == []


def test_inventory_reports_path_risks(tmp_path):
    (tmp_path / 'scripts').mkdir()
    (tmp_path / 'scripts/leaf.py').write_text('root = Path(__file__).parents[1]')
    report = inventory(tmp_path)
    assert report['scripts'] == [{'path': 'scripts/leaf.py', 'status': 'internal', 'path_risks': ['__file__']}]
    assert not report['consumer_scan_available']


def test_a_release_binary_is_reused_when_debug_is_absent(tmp_path):
    (tmp_path / 'scripts').mkdir()
    (tmp_path / 'scripts/commands.json').write_text(json.dumps({'commands': [{
        'id': 'capture', 'binary': 'capture_scene', 'requires': [],
        'command': 'target/debug/capture_scene room player /tmp/scene.png',
        'help': 'target/debug/capture_scene --help',
    }]}))
    binary = tmp_path / 'target/release/capture_scene'
    binary.parent.mkdir(parents=True)
    binary.write_bytes(b'')
    command = commands(tmp_path)[0]
    assert command['command'].startswith('target/release/capture_scene ')
    assert command['help'] == 'target/release/capture_scene --help'
    assert 'may be stale' in command['availability']
