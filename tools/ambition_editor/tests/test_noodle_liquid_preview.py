"""Time sampling and repeats in the flat gallery, independent of runtime."""
from dataclasses import replace
from pathlib import Path
import sys
import pytest
from PIL import Image
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets,Card,Camera,Frame,Scene,load_scene,render
ROOT=Path(__file__).resolve().parents[3];SCENES=ROOT/'tools/ambition_editor/scenes'


def test_preview_phase_and_repeat_geometry():
    card=Card('sample',(0,0,0),target='animated',repeat=(3,2),loop_frames=8,frame=2,frame_ms=120)
    scene=Scene(Camera(view_height=100,projection='orthographic'),(card,),resolution=(100,100))
    def loader(c):return Frame(Image.new('RGBA',(10,8),(30*c.frame,80,100,255)),str(c.frame),(10,8))
    a=render(scene,loader);b=render(scene,loader,time_ms=120);c=render(scene,loader,time_ms=960)
    assert a.image.tobytes()!=b.image.tobytes() and a.image.tobytes()==c.image.tobytes()
    assert a.pick.tobytes()==b.pick.tobytes() and a.depth.tobytes()==b.depth.tobytes()
    row,=b.report['cards'];assert row['frame']==3 and row['frame_size']==[30,16] and row['repeat']==[3,2]
    assert row['screen_quad']==a.report['cards'][0]['screen_quad']
    with pytest.raises(ValueError):replace(card,repeat=(0,1))
    with pytest.raises(ValueError):replace(card,frame=8)
    with pytest.raises(ValueError):render(scene,loader,time_ms=-1)


def test_gallery_preserves_dry_cards_and_waterline():
    old=load_scene(SCENES/'noodle_spring_gallery_cavern.json');new=load_scene(SCENES/'noodle_spring_gallery_fizz.json')
    a={c.id:c for c in old.cards};b={c.id:c for c in new.cards}
    changed={'rear-water','front-water','front-shoreline-foam','distant-bubbles','near-bubbles','foam-left','foam-right','foam-central'}
    for key in a.keys()-changed:assert a[key]==b[key]
    assert old.camera==new.camera and old.card_lights==new.card_lights and not new.solids
    assert len(new.cards)==87 and sum(c.loop_frames is not None for c in new.cards)==11
    for prefix,h in (('front-water',160),('rear-water',240)):
        original=a[prefix];cap=b[prefix+'-cap'];body=b[prefix+'-body'];foam=b[prefix+'-foam']
        assert cap.pos==foam.pos and cap.repeat==foam.repeat and cap.frame==foam.frame
        assert cap.pos[2]==body.pos[2]==original.pos[2]
        assert cap.pos[1]+(32-18)*cap.scale==pytest.approx(original.pos[1]+(h-18)*original.scale)
        assert body.pos[1]+64*body.repeat[1]*body.scale==pytest.approx(cap.pos[1])
        assert cap.repeat[0]*128==640


def test_source_study_repaints_exact_frames_and_wraps():
    scene=load_scene(SCENES/'noodle_soda_loop_study.json');scene=replace(scene,resolution=(480,270))
    assets=Assets(ROOT,SCENES,'source',2)
    a=render(scene,assets);b=render(scene,assets,time_ms=360);c=render(scene,assets,time_ms=960)
    assert a.image.tobytes()!=b.image.tobytes() and a.image.tobytes()==c.image.tobytes()
    assert a.pick.tobytes()==c.pick.tobytes()
    assert all(r['raster_size']==[2*n for n in r['frame_size']] for r in b.report['cards'])
    assert all(r['screen_quad']==s['screen_quad'] for r,s in zip(a.report['cards'],b.report['cards']))
