"""The preferred Noodle scene gets depth from independent XY cards only."""
from dataclasses import replace
from pathlib import Path
import sys
import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, load_scene, render
ROOT=Path(__file__).resolve().parents[3]
SCENES=ROOT/'tools/ambition_editor/scenes'


def test_gallery_is_only_planar_cards():
    scene=load_scene(SCENES/'noodle_spring_gallery_flat.json')
    assert not scene.solids
    assert len({p.pos[2] for p in scene.cards})>12
    cards={c.id:c for c in scene.cards}
    peers=[cards['bridge-'+role] for role in ('rear','middle','front')]
    assert len({tuple(p.pos[:2]) for p in peers})==len({p.scale for p in peers})==1
    assert peers[0].pos[2]<cards['scout-on-bridge'].pos[2]<peers[2].pos[2]
    assert abs(peers[1].pos[1]+(154-111)*peers[1].scale-cards['scout-on-bridge'].pos[1])<1e-6
    for p in scene.cards:
        corners=np.asarray(p.corners((100,100)))
        assert np.all(corners[:,2]==p.pos[2])


def test_opposing_views_use_same_art():
    scene=load_scene(SCENES/'noodle_flat_elevation_study.json')
    assert not scene.solids
    assets=Assets(ROOT,SCENES,'source')
    scene=replace(scene,resolution=(480,270))
    views=[render(replace(scene,camera=replace(scene.camera,yaw=yaw)),assets) for yaw in (-22,22)]
    for v in views:
        assert not v.report['solids']
        assert all(c['projected_opaque_pixels']>0 for c in v.report['cards'])
    assert [c['source'] for c in views[0].report['cards']]==[c['source'] for c in views[1].report['cards']]
    assert views[0].image.tobytes()!=views[1].image.tobytes()


def test_polished_gallery_preserves_play_plane_and_is_flat():
    old=load_scene(SCENES/'noodle_spring_gallery_flat.json')
    scene=load_scene(SCENES/'noodle_spring_gallery_polished.json')
    assert not scene.solids
    a={p.id:p for p in old.cards}; b={p.id:p for p in scene.cards}
    for id in ('scout-on-bridge','bridge-rear','bridge-middle','bridge-front'):
        assert a[id]==b[id]
    assert len(scene.cards)==64
    assert len({p.pos[2] for p in scene.cards})>=len({p.pos[2] for p in old.cards})
    for p in scene.cards:
        assert all(v[2]==p.pos[2] for v in p.corners((100,100)))
    for id in ('root-fringe-left','root-fringe-right','left-tangle','right-tangle'):
        assert b[id].pos[2]>b['scout-on-bridge'].pos[2]
        assert tuple(b[id].anchor)==(.5,0)


def test_lantern_gallery_uses_only_cards_and_preserves_route():
    old=load_scene(SCENES/'noodle_spring_gallery_polished.json')
    new=load_scene(SCENES/'noodle_spring_gallery_lanterns.json')
    a={p.id:p for p in old.cards}; b={p.id:p for p in new.cards}
    assert not new.solids and len(new.cards)==70
    assert len(new.card_lights)==2
    for id in ('scout-on-bridge','bridge-rear','bridge-middle','bridge-front'):
        assert a[id]==b[id]
    for light,side in zip(new.card_lights,(-1,1)):
        lamp=b[f'lantern-{side}']
        assert light.pos[0]==lamp.pos[0] and light.pos[2]==lamp.pos[2]
        assert lamp.pos[1]<light.pos[1]<lamp.pos[1]+100*lamp.scale
    for p in new.cards:
        assert all(v[2]==p.pos[2] for v in p.corners((100,100)))


def test_shoreline_gallery_preserves_route_and_water_registration():
    old=load_scene(SCENES/'noodle_spring_gallery_lanterns.json')
    scene=load_scene(SCENES/'noodle_spring_gallery_shoreline.json')
    assert not scene.solids and len(scene.cards)==77
    a={p.id:p for p in old.cards}; b={p.id:p for p in scene.cards}
    for id in ('scout-on-bridge','bridge-rear','bridge-middle','bridge-front'):
        assert a[id]==b[id]
    assert old.card_lights==scene.card_lights
    for id,p in a.items():
        if id.startswith(('rear-land','landing-')):
            assert p==b[id]
    water,foam=b['front-water'],b['front-shoreline-foam']
    assert water.pos==foam.pos and water.scale==foam.scale
    assert water.anchor==foam.anchor and water.flip==foam.flip
    assert foam.paint>water.paint
    assert np.array_equal(water.corners((640,160)),foam.corners((640,160)))
    for p in scene.cards:
        assert all(v[2]==p.pos[2] for v in p.corners((100,100)))


def test_lasagna_material_revision_preserves_exact_geometry():
    old=load_scene(SCENES/'noodle_spring_gallery_shoreline.json')
    scene=load_scene(SCENES/'noodle_spring_gallery_lasagna_readability.json')
    assert not scene.solids and len(scene.cards)==len(old.cards)==77
    assert scene.camera==old.camera and scene.card_lights==old.card_lights
    for a,b in zip(old.cards,scene.cards):
        # Only lasagna card tints are allowed to change. Everything else,
        # including depth, scale, target, logical anchor, orientation, is fixed.
        assert a==replace(b,tint=a.tint)
        if 'lasagna' not in a.target:
            assert a==b
