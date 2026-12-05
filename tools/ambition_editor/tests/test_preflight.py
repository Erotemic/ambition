"""A scenario resolves authored references before any generated files exist."""
from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import threading
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import build, page, preflight, server


def unit(name, files=None, state='missing', **fields):
    return {'id': 'target:' + name, 'root': 'sprites/full', 'required': files or [name + '_spritesheet.ron'],
            'status': {'state': state}, 'repair': './scripts/regen/sprites.sh --target ' + name, **fields}


def fixture():
    definitions = {row['id']: row for row in [
        unit('painter'), unit('new_painter'), unit('gate', ['ring_spritesheet.ron', 'portal_spritesheet.ron']),
        unit('palette'), unit('jar'), unit('unused'), unit('exotic', semantic_effects=['sonic_boom'])]}
    for prefix in ('theme', 'skin'):
        definitions[prefix + ':paint'] = {'id': prefix + ':paint', 'root': 'scenery', 'required': [prefix + '.png'],
                                         'status': {'state': 'missing'}, 'repair': 'publish paint'}
    spec = {'placements': [{'schema': {'Npc': {'character_id': 'the_painter'}}}],
            'props': [{'id': 'ring', 'kind': 'the_ring'}],
            'moving_platforms': [{'visual': 'palette'}],
            'lock_walls': [{'look': 'jar'}],
            'metadata': {'biome': 'paint', 'visual_profile': {'parallax_theme': 'paint'}}}
    prepared = {'fingerprint': 'pack', 'characters': [
        {'id': cid, 'catalog': {'manifest': f'sprites/full/{target}_spritesheet.ron'}, 'sheet_target': target}
        for cid, target in [('the_painter', 'painter'), ('another_painter', 'new_painter')]],
        'scope': {'rooms': {'plaza': {'world': 'world.paint_ldtk', 'source': 'paint.ldtk', 'spec': spec, 'theme': 'paint'}},
                  'props': {'the_ring': 'ring', 'palette': 'palette', 'jar': 'jar'}}}
    return prepared, {'units': definitions}


def test_an_empty_store_resolves_a_world_and_a_shared_producer_from_authored_references():
    prepared, products = fixture()
    result = preflight.prepare(prepared, products, worlds=['paint'])
    assert result['complete'], result['diagnostics']
    assert set(result['missing']) == {'target:painter', 'target:gate', 'target:palette', 'target:jar', 'theme:paint', 'skin:paint'}
    assert result['rooms'] == ['plaza']
    assert result['characters'] == ['the_painter']
    assert result['units']['target:gate']['reasons'][0]['logical_path'] == 'sprites/full/ring_spritesheet.ron'
    assert not result['ready']
    prepared['scope']['rooms']['plaza']['spec']['placements'][0]['schema']['Npc']['character_id'] = 'another_painter'
    changed = preflight.prepare(prepared, products, worlds=['paint.ldtk'])
    assert 'target:new_painter' in changed['missing'] and 'target:painter' not in changed['units']
    assert changed['scope_fingerprint'] != result['scope_fingerprint']


def test_semantic_effect_lookup_does_not_need_a_published_sheet():
    prepared, products = fixture()
    result = preflight.prepare(prepared, products, effects=['sonic_boom'])
    assert result['complete']
    assert result['missing'] == ['target:exotic']


def test_headless_and_capture_plans_keep_gameplay_metadata_separate():
    prepared, products = fixture()
    products['units']['target:painter']['gameplay_targets'] = ['painter_body']
    products['units']['target:painter_body'] = unit('painter_body', ['painter_body_rig.ron'], tiers=['full'])
    simulation = preflight.prepare(prepared, products, characters=['the_painter'], purpose='headless')
    capture = preflight.prepare(prepared, products, characters=['the_painter'], purpose='capture')
    assert simulation['missing'] == ['target:painter_body']
    assert set(capture['missing']) == {'target:painter', 'target:painter_body'}
    assert not simulation['units']['target:painter']['required']


def test_missing_generation_keeps_stale_and_partial_products(tmp_path, monkeypatch):
    prepared, products = fixture()
    products['units']['target:painter']['status']['state'] = 'stale'
    products['units']['target:gate']['status']['state'] = 'partial'
    result = preflight.prepare(prepared, products, worlds=['paint'])
    context = preflight.Context.resolve(tmp_path, python=sys.executable)
    result['context'] = context.describe()
    calls = []
    def run(argv, *, env, **kwargs):
        assert env['AMBITION_CONTENT_LIBRARY'] == str(context.manifest)
        assert env['AMBITION_SPRITE_PYTHON'] == context.python
        calls.append(argv)
        if '--target' in argv:
            units = {'target:palette': {'outcome': 'reused', 'selected_after': 'palette'},
                     'target:jar': {'outcome': 'built', 'accepted_bundle': 'jar', 'selected_after': 'jar'}}
            outcome = dict(producer='sprites', error=None, units=units)
            status = 0
        else:
            units = {'theme:paint': {'outcome': 'built', 'accepted_bundle': 'paint'},
                     'skin:paint': {'outcome': 'failed'}}
            outcome = dict(producer='scenery', error='Skin draw failed', units=units, selection=None)
            status = 1
        return preflight.subprocess.CompletedProcess(argv, status, json.dumps(
            dict(outcome, schema=1, requested=list(units), mode='only-missing')))
    monkeypatch.setattr(preflight.subprocess, 'run', run)
    monkeypatch.setattr(preflight, 'collect', lambda *_args, **_selection: result)
    repaired = preflight.prepare_scope(context, repair=True, worlds=['paint'])
    sprites, scenery = repaired['repairs']
    assert not repaired['repair_ok']
    assert sprites['receipt']['units']['target:palette']['outcome'] == 'reused'
    assert sprites['receipt']['units']['target:jar']['selected_after'] == 'jar'
    assert scenery['returncode'] == 1 and scenery['error'] == 'Skin draw failed'
    assert scenery['receipt']['units']['theme:paint']['accepted_bundle'] == 'paint'
    assert scenery['receipt']['selection'] is None
    assert result['stale'] == ['target:painter'] and result['partial'] == ['target:gate']
    assert len(calls) == 2
    assert all('--missing-only' in command and '--json' in command for command in calls)
    assert 'painter' not in calls[0] and 'gate' not in calls[0]


def test_a_crashed_producer_stays_unconfirmed_if_availability_changes(tmp_path, monkeypatch):
    context = preflight.Context.resolve(tmp_path, python=sys.executable)
    before = {'complete': True, 'ready': False, 'context': context.describe(), 'missing': ['target:painter']}
    after = dict(before, ready=True, missing=[])
    plans = iter([before, after])
    monkeypatch.setattr(preflight, 'collect', lambda *_args, **_selection: next(plans))
    monkeypatch.setattr(preflight.subprocess, 'run', lambda argv, **_: preflight.subprocess.CompletedProcess(argv, -9, ''))
    report = preflight.prepare_scope(context, repair=True, rooms=['plaza'])
    assert report['ready'] and not report['repair_ok']
    assert report['repairs'][0]['returncode'] == -9
    assert report['repairs'][0]['receipt'] is None
    assert 'Outcome unconfirmed' in report['repairs'][0]['error']


def test_a_plan_lists_all_unresolved_references_and_refuses_generation(tmp_path):
    prepared, products = fixture()
    result = preflight.prepare(prepared, products, rooms=['absent'], characters=['unknown'], effects=['no_such_effect'])
    assert {row['code'] for row in result['diagnostics']} == {'unknown-room', 'unknown-character', 'unknown-effect'}
    with pytest.raises(ValueError, match='diagnostics'):
        preflight.generate_missing(preflight.Context.resolve(tmp_path, python=sys.executable), result)


def test_a_headless_plan_reports_optional_visual_gaps_without_requiring_them():
    prepared, products = fixture()
    del products['units']['target:painter']
    result = preflight.prepare(prepared, products, characters=['the_painter'], purpose='headless')
    assert result['ready'] and result['complete']
    assert result['diagnostics'][0]['severity'] == 'warning'
    assert not result['missing']


def test_a_semantic_product_query_does_not_compile_unrelated_game_content(tmp_path, monkeypatch):
    _, products = fixture()
    monkeypatch.setattr(preflight.sources, 'products', lambda *args, **kwargs: products)
    result = preflight.collect(preflight.Context.resolve(tmp_path, python=sys.executable), effects=['sonic_boom'])
    assert result['complete'] and result['missing'] == ['target:exotic']


def test_availability_reads_only_the_required_units(tmp_path, monkeypatch):
    prepared, products = fixture()
    products['units']['target:painter']['gameplay_targets'] = ['painter_body']
    products['units']['target:painter_body'] = unit('painter_body', ['painter_body_rig.ron'])
    for row in products['units'].values():
        row['status']['state'] = 'not-checked'
    monkeypatch.setattr(preflight, 'content', lambda *args: prepared)
    def owner(repo, python, *, catalog=False, requested=None, env=None):
        if catalog:
            return products
        assert requested == ['target:painter_body']
        return {'units': {'target:painter_body': unit('painter_body', ['painter_body_rig.ron'], state='stale')},
                'publication': {'files': {'sprites/full/painter_spritesheet.ron': {}}}}
    monkeypatch.setattr(preflight.sources, 'products', owner)
    context = preflight.Context.resolve(tmp_path, python=sys.executable)
    result = preflight.collect(context, characters=['the_painter'], purpose='headless')
    assert result['ready']
    assert result['units']['target:painter']['availability'] == 'not-checked'
    assert not result['units']['target:painter']['required']


def test_cli_and_http_use_the_selected_pack_and_refuse_an_old_context(tmp_path, monkeypatch, capsys):
    renderer_dir = tmp_path / 'tools' / 'ambition_sprite2d_renderer'
    renderer_dir.mkdir(parents=True)
    regen = tmp_path / 'scripts' / 'regen'
    regen.mkdir(parents=True)
    sprite_command = regen / 'sprites.sh'
    sprite_command.write_text('#!/bin/sh\nexec "$AMBITION_SPRITE_PYTHON" "$@"\n')
    sprite_command.chmod(0o755)
    monkeypatch.setattr(build, 'repo_root', lambda: tmp_path)
    contexts = []
    reports = []
    repairs = []
    for suffix, character, product in [('a', 'the_painter', 'painter'), ('b', 'another_painter', 'new_painter')]:
        prepared, products = fixture()
        pack = tmp_path / f'pack-{suffix}'
        pack.mkdir()
        room = prepared['scope']['rooms']['plaza']
        room['spec'] = {'placements': [{'character_id': character}]}
        del room['theme']
        (pack / 'scope.json').write_text(json.dumps(prepared))
        manifest = tmp_path / f'library-{suffix}.json'
        manifest.write_text(json.dumps({'id': f'library-{suffix}', 'products': products}))
        content_tool = tmp_path / f'inspect-{suffix}'
        renderer_tool = tmp_path / f'render-{suffix}'
        content_tool.write_text(f'''#!{sys.executable}
import json, os, sys
from pathlib import Path
report = json.loads((Path(sys.argv[1]) / 'scope.json').read_text())
report['fingerprint'] = Path(sys.argv[0]).name + ':' + Path(os.environ['AMBITION_CONTENT_LIBRARY']).name
print(json.dumps(report))
''')
        renderer_tool.write_text(f'''#!{sys.executable}
import json, os, sys
from pathlib import Path
manifest = Path(os.environ['AMBITION_CONTENT_LIBRARY'])
products = json.loads(manifest.read_text())['products']
if sys.argv[1] == '--missing-only':
    assert sys.argv[2:4] == ['--json', '--target']
    uid = 'target:' + sys.argv[4]
    assert uid == 'target:{product}'
    key = Path(sys.argv[0]).name + ':' + manifest.name
    row = dict(outcome='reused', reused_bundle=key, selected_after=key, accepted_bundle=None)
    print(json.dumps(dict(schema=1, producer='sprites', mode='only-missing', requested=[uid], units={{uid: row}})))
    raise SystemExit(0)
products['publication'] = {{'generation': Path(sys.argv[0]).name}}
print(json.dumps(products))
''')
        content_tool.chmod(0o755)
        renderer_tool.chmod(0o755)
        context = preflight.Context.resolve(tmp_path, profile=str(pack), manifest=manifest,
                                            binary=content_tool, python=str(renderer_tool))
        contexts.append(context)
        command = ['preflight', '--room', 'plaza', '--json', '--profile', str(pack),
                   '--library', str(manifest), '--content-binary', str(content_tool), '--renderer-python', str(renderer_tool)]
        assert build.main(command) == 0
        result = json.loads(capsys.readouterr().out)
        assert result['missing'] == [f'target:{product}']
        assert result['library'] == f'library-{suffix}'
        assert result['content_fingerprint'] == f'inspect-{suffix}:library-{suffix}.json'
        assert result['publication'] == f'render-{suffix}'
        assert result['context'] == context.describe()
        reports.append(result)
        assert build.main(command + ['--generate-missing']) == 0
        repaired = json.loads(capsys.readouterr().out)
        assert repaired['repairs'][0]['receipt']['units'][f'target:{product}']['reused_bundle'] == f'render-{suffix}:library-{suffix}.json'
        repairs.append(repaired)
    assert 'AMBITION_CONTENT_LIBRARY' not in os.environ

    out = tmp_path / 'index'
    out.mkdir()
    page.copy(out, contexts[0].describe())
    old_page = (out / 'preflight.html').read_text()
    assert contexts[0].describe()['id'] in old_page
    for context, report, repaired in zip(contexts, reports, repairs):
        with ThreadingHTTPServer(('127.0.0.1', 0), server.make_handler(tmp_path, {}, preflight_context=context)) as http:
            thread = threading.Thread(target=http.serve_forever)
            thread.start()
            try:
                url = f'http://127.0.0.1:{http.server_port}/api/asset-preflight'
                def request(context_id, *, repair=False):
                    data = json.dumps({'context_id': context_id, 'rooms': ['plaza'], 'generate_missing': repair}).encode()
                    return urlopen(Request(url, data=data, headers={'Content-Type': 'application/json'}), timeout=5)

                with request(context.describe()['id']) as response:
                    assert json.load(response) == report
                with request(context.describe()['id'], repair=True) as response:
                    assert json.load(response) == repaired
                if context != contexts[0]:
                    with pytest.raises(HTTPError) as stale:
                        request(contexts[0].describe()['id'], repair=True)
                    assert stale.value.code == 409
            finally:
                http.shutdown()
                thread.join()


def test_a_new_required_member_of_an_existing_bundle_is_partial():
    prepared, products = fixture()
    prepared['characters'][0]['catalog']['manifest'] = 'sprites/full/new_output_spritesheet.ron'
    products['units']['target:gate']['required'].append('new_output_spritesheet.ron')
    products['units']['target:gate']['status']['state'] = 'stale'
    products['publication'] = {'files': {'sprites/full/ring_spritesheet.ron': {}}}
    result = preflight.prepare(prepared, products, characters=['the_painter'])
    assert result['complete'] and not result['ready']
    assert result['partial'] == ['target:gate']
    assert not result['missing']
    assert result['units']['target:gate']['missing_paths'] == ['sprites/full/new_output_spritesheet.ron']
    products['publication']['files']['sprites/full/new_output_spritesheet.ron'] = {}
    assert preflight.prepare(prepared, products, characters=['the_painter'])['ready']


def test_an_effect_missing_from_an_accepted_sheet_is_partial():
    prepared, products = fixture()
    effect = products['units']['target:exotic']
    effect.update(semantic_effects=['old_effect', 'sonic_boom'], accepted_effects=['old_effect'])
    effect['status']['state'] = 'stale'
    old = preflight.prepare(prepared, products, effects=['old_effect'])
    new = preflight.prepare(prepared, products, effects=['sonic_boom'])
    assert old['ready']
    assert new['partial'] == ['target:exotic'] and not new['missing']
    assert new['units']['target:exotic']['missing_effects'] == ['sonic_boom']


def test_composed_backdrop_requires_the_actual_layer_producers():
    prepared, products = fixture()
    room = prepared['scope']['rooms']['plaza']
    room['backdrop'] = 'shrine_recipe'
    room['background_sources'] = ['scenery/theme.png', 'scenery/bamboo.png']
    products['units']['theme:bamboo'] = {
        'id': 'theme:bamboo', 'root': 'scenery', 'required': ['bamboo.png'],
        'status': {'state': 'missing'}, 'repair': 'publish bamboo'}
    result = preflight.prepare(prepared, products, rooms=['plaza'])
    assert result['complete'], result['diagnostics']
    assert {'theme:paint', 'theme:bamboo', 'skin:paint'} <= set(result['missing'])
    assert 'theme:shrine_recipe' not in result['units']
    room['background_sources'].append('scenery/missing.png')
    result = preflight.prepare(prepared, products, rooms=['plaza'])
    assert not result['complete']
    assert any(d['code'] == 'unresolved-product' and d['subject'] == 'scenery/missing.png'
               for d in result['diagnostics'])
