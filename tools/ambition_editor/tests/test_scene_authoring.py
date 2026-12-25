"""Exercise the public authoring contract with real registered artwork."""
import copy
from pathlib import Path
import sys
import pytest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index import scene_authoring as sa

ROOT=Path(__file__).resolve().parents[3]


def test_discovery():
    r=sa.request(ROOT,{'action':'assets','query':'noodle water'})
    assert {'noodle_water_body','noodle_water_wave_cap'} <= {a['target'] for a in r['assets']}
    a=sa.asset(ROOT,'noodle_cistern_masonry_tile',exact=True)
    assert a['size']==[32,32] and a['defaults']['module']=='noodle_cistern_tiles'
    assert sa.asset(ROOT,'noodle_water_body')['idle_frames']==8
    assert sa.asset(ROOT,'noodly_cistern_plumbing')['size']==[1568,768]


def test_room_context_shows_platforms_in_study_coordinates():
    room = 'math_zeno_aqueduct'
    placement = sa.scenery_rows(ROOT)[room]
    project, level = sa._read_room(ROOT, 'math', room)
    placed = sa._room_overlay(project, level)
    draft = sa.request(ROOT, {'action': 'open', 'name': placement['recipe'],
                             'world': 'math', 'room': room})
    ox, oy = placement['origin']
    assert any(row['kind'] == 'OneWayPlatform' for row in placed)
    for in_room, in_study in zip(placed, draft['overlay'], strict=True):
        x, y, w, h = in_room['rect']
        assert in_study == {**in_room, 'rect': [x - ox, y + oy, w, h]}
    assert 'overlay' not in draft['document']


def test_edit_support_and_liquid():
    doc=sa.new(ROOT,'test_study',{})['document']
    r=sa.edit(ROOT,doc,[
        {'op':'tile_rect','id':'floor','target':'noodle_cistern_masonry_tile','pos':[-192,-128,0],'size':[384,64]},
        {'op':'place','id':'column','target':'noodle_sanctuary_rigatoni_column','pos':[-96,0,10],'scale':.5},
        {'op':'snap','id':'column','support':'floor'},
        {'op':'liquid','id':'pool','material':'water','pos':[80,-64,20],'size':[112,80]},
    ])
    doc=r['document'];c=sa.card_ids(doc)
    assert r['contacts'][0]['max_gap']==0
    assert c['column']['pos'][2]==0
    assert c['pool-cap']['loop_frames']==c['pool-body']['loop_frames']==8
    assert c['pool-body']['clip_rect'][3] < 1
    old=copy.deepcopy(doc)
    r2=sa.edit(ROOT,doc,[{'op':'set','id':'floor','changes':{'pos':[-172,-108,-30]}}])
    new=sa.card_ids(r2['document'])['column']
    assert new['pos'][0]==c['column']['pos'][0]+20 and new['pos'][1]==pytest.approx(c['column']['pos'][1]+20)
    assert new['pos'][2]==-30 and r2['contacts'][0]['max_gap']==0
    with pytest.raises(ValueError,match='cycle'):
        sa.edit(ROOT,doc,[{'op':'snap','id':'floor','support':'column'}])
    assert doc==old


def test_revision_guard(tmp_path,monkeypatch):
    monkeypatch.setattr(sa,'scene_path',lambda repo,name: tmp_path/(name+'.json'))
    path=tmp_path/'test_study.json';path.write_text('{}')
    with pytest.raises(sa.Conflict):
        sa.request(ROOT,{'action':'save','name':'test_study','revision':None,'document':{}})
    assert path.read_text()=='{}'


def test_cistern_contacts_and_animation():
    doc=sa.read(ROOT,'noodle_temple_cistern')['document']
    assert doc['supports']
    cards=sa.card_ids(doc)
    water=[c for c in cards.values() if c.get('target')=='noodle_cistern_water_body']
    assert len(water)==4 and all(c['loop_frames']==8 and 'clip_rect' in c for c in water)
    assert all('sway' not in c.get('target','') for c in cards.values())
    reports=sa.reflow(ROOT,doc,set())
    assert all(r['coverage']>=.98 and r['max_gap']<=.75 for r in reports)
