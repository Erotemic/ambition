"""Composition regression: only lasagna model references change."""
from dataclasses import replace
from pathlib import Path
import sys
import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, Camera, Scene, Solid, load_scene, render
ROOT=Path(__file__).resolve().parents[3]
SCENES=ROOT/'tools/ambition_editor/scenes'


def test_gallery_changes_only_lasagna_representation():
    old=load_scene(SCENES/'noodle_spring_gallery_architecture.json')
    new=load_scene(SCENES/'noodle_spring_gallery_lasagna.json')
    assert new.cards==old.cards and new.camera==old.camera
    assert len(new.solids)==len(old.solids)
    changed=0
    for a,b in zip(old.solids,new.solids):
        if a.model=='lasagna_landing':
            assert b==replace(a,module='spatial_noodle_lasagna')
            changed+=1
        else: assert a==b
    assert changed==5


def test_stairs_from_opposing_views():
    loader=Assets(ROOT,SCENES,'source')
    solid=Solid('stairs','lasagna_staircase',(0,0,0),module='spatial_noodle_lasagna',density=1)
    scene=Scene(Camera(target=(0,15),view_height=190,pitch=18),(),resolution=(360,220),
                background=('#202020','#202020'),fog_max=0,solids=(solid,))
    seen=[]
    for yaw in (-30,30):
        result=render(replace(scene,camera=replace(scene.camera,yaw=yaw)),loader)
        row=result.report['solids'][0]
        assert row['topmost_opaque_pixels']>3000
        visible={f['name'] for f in row['visible_faces']}
        assert any(n.startswith('tread-') for n in visible)
        seen.append(visible)
    assert any('/left/' in n for n in seen[0]-seen[1])
    assert any('/right/' in n for n in seen[1]-seen[0])
