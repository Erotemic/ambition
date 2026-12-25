"""The second natural cavern retains the play-plane and liquid contracts."""
from dataclasses import replace
from pathlib import Path
import sys
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets,load_scene,render
ROOT=Path(__file__).resolve().parents[3];SCENES=ROOT/'tools/ambition_editor/scenes'


def test_cavern_revisions_preserve_play_plane_and_animation():
    old=load_scene(SCENES/'noodle_natural_pasta_cavern.json')
    new=load_scene(SCENES/'noodle_natural_pasta_cavern_tangles.json')
    assert not new.solids
    assert all(np.all(np.asarray(c.corners((100,100)))[:,2]==c.pos[2]) for c in new.cards)
    by_id={c.id:c for c in new.cards}
    for c in old.cards:
        if c.loop_frames or c.band=='play-plane' or c.id=='scout-on-ledge':
            assert by_id[c.id]==c
    assert [c for c in new.cards if c.loop_frames]==[c for c in old.cards if c.loop_frames]
    assert all(c.module=='noodle_liquid_loops' for c in new.cards if c.loop_frames)


def test_study_projection_keeps_static_art_visible_from_both_sides():
    s=replace(load_scene(SCENES/'noodle_pasta_tangle_study.json'),resolution=(640,360))
    a=Assets(ROOT,SCENES,'source',1)
    for yaw in (-18,18):
        r=render(replace(s,camera=replace(s.camera,yaw=yaw,pitch=5)),a)
        assert not r.report['solids']
        assert all(c['projected_opaque_pixels']>0 for c in r.report['cards'])
