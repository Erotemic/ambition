"""V15 examples preserve flat cards and keep vegetation still."""
from dataclasses import replace
from pathlib import Path
import sys
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets,load_scene,render
ROOT=Path(__file__).resolve().parents[3]; SCENES=ROOT/'tools/ambition_editor/scenes'


def test_natural_cavern_is_flat_and_only_liquids_animate():
    scene=load_scene(SCENES/'noodle_natural_pasta_cavern.json')
    assert not scene.solids and len(scene.cards)==55
    assert len({c.pos[2] for c in scene.cards})>=40
    assert all('temple' not in c.target or c.module=='noodle_temple_terrain' for c in scene.cards)
    assert {c.target for c in scene.cards if c.module=='noodle_pasta_karst'}=={
        'noodle_karst_'+k for k in ('ribbon_vault','near_vault','sheet_shelf','sheet_overhang','macaroni_thicket','fusilli_spires','conch_bank','fettuccine_falls','vermicelli_falls')}
    assert all(c.module=='noodle_liquid_loops' for c in scene.cards if c.loop_frames)
    assert len([c for c in scene.cards if c.loop_frames])==9
    assert all(np.all(np.asarray(c.corners((100,100)))[:,2]==c.pos[2]) for c in scene.cards)
    for prefix in ('rear-water','pool'):
        by_id={c.id:c for c in scene.cards};cap=by_id[prefix+'-cap'];body=by_id[prefix+'-body']
        assert cap.pos[2]==body.pos[2] and cap.scale==body.scale and cap.repeat[0]==body.repeat[0]
        assert np.isclose(cap.pos[1],body.pos[1]+64*body.repeat[1]*body.scale)


def test_ornament_kit_used_in_flat_study():
    scene=load_scene(SCENES/'noodle_temple_ornament_study.json')
    assert not scene.solids
    assert {c.target for c in scene.cards if c.module=='noodle_pasta_karst'}=={
        'noodle_temple_ravioli_frieze','noodle_temple_rotelle_medallion','noodle_temple_farfalle_pilaster'}
    assert all(c.loop_frames is None for c in scene.cards)


def test_ornament_study_camera_independent():
    scene=replace(load_scene(SCENES/'noodle_temple_ornament_study.json'),resolution=(640,360))
    assets=Assets(ROOT,SCENES,'source',1)
    front=render(scene,assets);side=render(replace(scene,camera=replace(scene.camera,yaw=20,pitch=6)),assets)
    assert front.image.tobytes()!=side.image.tobytes()
    for v in (front,side):
        assert not v.report['solids']
        assert all(c['projected_opaque_pixels']>0 for c in v.report['cards'] if c['id'].startswith('study-'))
