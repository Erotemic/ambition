from dataclasses import replace
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets,load_scene,render
ROOT=Path(__file__).resolve().parents[3];SCENES=ROOT/'tools/ambition_editor/scenes'
sys.path.insert(0,str(ROOT/'tools/ambition_sprite2d_renderer'))
from ambition_sprite2d_renderer.targets.props import noodle_ambient_loops as art


def test_ambient_gallery_changes_only_animated_targets():
    a=load_scene(SCENES/'noodle_spring_gallery_fizz.json');b=load_scene(SCENES/'noodle_spring_gallery_ambient.json')
    assert len(a.cards)==len(b.cards)==87 and not b.solids
    assert a.camera==b.camera and a.card_lights==b.card_lights
    assert sum(c.loop_frames is not None for c in b.cards)==26
    changed=0
    for old,new in zip(a.cards,b.cards):
        if old==new:continue
        changed+=1
        assert new==replace(old,target=new.target,module=new.module,frame=new.frame,loop_frames=new.loop_frames,frame_ms=new.frame_ms)
        assert new.module=='noodle_ambient_loops' and new.frame_ms==art.SPECS[new.target].frame_ms
    assert changed==15


def test_material_study_has_fixed_positions_and_common_loop():
    scene=replace(load_scene(SCENES/'noodle_ambient_material_study.json'),resolution=(560,300))
    loader=Assets(ROOT,SCENES,'source',1)
    a=render(scene,loader);b=render(scene,loader,time_ms=480);c=render(scene,loader,time_ms=1920)
    assert a.image.tobytes()!=b.image.tobytes() and a.image.tobytes()==c.image.tobytes()
    assert a.depth.tobytes()==c.depth.tobytes() and a.pick.tobytes()==c.pick.tobytes()
    assert all(x['screen_quad']==y['screen_quad'] for x,y in zip(a.report['cards'],b.report['cards']))
