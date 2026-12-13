"""Scene recipe and view-independent architectural shape checks."""
from dataclasses import replace
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, Camera, Scene, Solid, load_scene, render

ROOT=Path(__file__).resolve().parents[3]
SCENES=ROOT/'tools/ambition_editor/scenes'


def test_gallery_replaces_painted_structures_and_keeps_play_plane():
    old=load_scene(SCENES/'noodle_spring_gallery_refined.json')
    new=load_scene(SCENES/'noodle_spring_gallery_architecture.json')
    old_cards={c.id:c for c in old.cards}; new_cards={c.id:c for c in new.cards}
    solids={s.id:s for s in new.solids}
    structural=('far-ridge-','far-arch-','back-colonnade-','pillar-','far-fizz-')
    required={c.id for c in old.cards if c.id.startswith(structural)}|{'far-gateway','garden-spring','deep-grotto-2'}
    assert len(required)==15
    assert required<=solids.keys()
    assert not required&new_cards.keys()
    assert not any(c.id.startswith('lantern-') for c in new.cards)
    assert new_cards['scout-on-bridge']==old_cards['scout-on-bridge']
    for s in old.solids:
        assert solids[s.id]==s
    # All other cards preserve their original positions and appearance.
    for c in new.cards:
        if c.id in ('deep-grotto-0','deep-grotto-1'):
            assert c==replace(old_cards[c.id],pos=[c.pos[0],-150,-698])
        else:
            assert c==old_cards[c.id]


def test_gateway_opening_and_opposite_sides_visible():
    loader=Assets(ROOT,SCENES,'source')
    gate=Solid('gate','grand_gateway',(0,0,0),module='spatial_noodle_architecture',density=1)
    scene=Scene(Camera(target=(0,100),view_height=260),(),resolution=(360,260),
                background=('#202020','#202020'),fog_max=0,solids=(gate,))
    for yaw in (0,30,-30):
        s=replace(scene,camera=replace(scene.camera,yaw=yaw))
        result=render(s,loader)
        p,_=s.camera.project([(0,90,0)],s.resolution)
        x,y=np.rint(p[0]).astype(int)
        assert result.pick.getpixel((x,y))==(0,0,0)
        row=result.report['solids'][0]
        assert row['topmost_opaque_pixels']>1500
        visible={f['name'] for f in row['visible_faces']}
        if yaw>0: positive=visible
        if yaw<0: negative=visible
    assert positive!=negative
    assert any('/edge-' in n and n.startswith('gateway/') for n in positive-negative)
    assert any('/edge-' in n and n.startswith('gateway/') for n in negative-positive)
