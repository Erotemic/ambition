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
    assert sum(c.loop_frames is not None for c in b.cards)==14
    changed=0
    for old,new in zip(a.cards,b.cards):
        if old==new:continue
        changed+=1
        assert new==replace(old,target=new.target,module=new.module,frame=new.frame,loop_frames=new.loop_frames,frame_ms=new.frame_ms)
        assert new.module=='noodle_ambient_loops' and new.frame_ms==art.SPECS[new.target].frame_ms
    assert changed==3
    assert not any(c.target.startswith("noodle_sway_") for c in b.cards)
    for old,new in zip(a.cards,b.cards):
        if old.module in {"noodle_flat_scenery", "noodle_cavern_layers"}:
            assert old==new and new.loop_frames is None


def test_material_study_has_fixed_positions_and_common_loop():
    scene=replace(load_scene(SCENES/'noodle_ambient_material_study.json'),resolution=(560,300))
    loader=Assets(ROOT,SCENES,'source',1)
    a=render(scene,loader);b=render(scene,loader,time_ms=480);c=render(scene,loader,time_ms=1920)
    assert a.image.tobytes()!=b.image.tobytes() and a.image.tobytes()==c.image.tobytes()
    assert a.depth.tobytes()==c.depth.tobytes() and a.pick.tobytes()==c.pick.tobytes()
    assert all(x['screen_quad']==y['screen_quad'] for x,y in zip(a.report['cards'],b.report['cards']))


def test_legacy_sway_published_preview_is_static(tmp_path,monkeypatch):
    """Previously authored recipes can request any old frame index safely."""
    import pytest
    from PIL import Image
    from asset_index.paths import publication_store
    from asset_index.scene_preview import Card
    monkeypatch.delenv('AMBITION_ART_STORE',raising=False)
    name='noodle_sway_willow_broad'
    store=publication_store(tmp_path)
    atlas=tmp_path/f'{name}_spritesheet.png'
    manifest=tmp_path/f'{name}_spritesheet.ron'
    Image.new('RGBA',(12,16),(100,180,50,255)).save(atlas)
    manifest.write_text(f'(frame_width: 12, frame_height: 16, image: "{atlas.name}", '
                        'rows: [(animation: "idle", frame_count: 1, duration_ms: 240, '
                        'rects: [(x: 0, y: 0, w: 12, h: 16)])])')
    key=store.accept(f'target:{name}',{
        f'sprites/full/{p.name}':(p,'runtime','full') for p in (atlas,manifest)},None)
    store.publish({f'target:{name}':key},store.selected())
    loader=Assets(tmp_path,tmp_path,'published')
    c=Card('old-placement',(0,0,0),target=name,module='noodle_ambient_loops',loop_frames=8,frame_ms=240)
    assert loader(c).image.tobytes()==loader(replace(c,frame=7)).image.tobytes()
    # Do not suppress arbitrary bad frame requests on other asset classes.
    with pytest.raises(ValueError,match='missing'):
        loader.read_target(name,None,'props','idle',7)
