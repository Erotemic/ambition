"""V11 composition: preserve the route, use independent flat cavern layers."""
from dataclasses import replace
from pathlib import Path
import sys
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets,load_scene,render
ROOT=Path(__file__).resolve().parents[3]; SCENES=ROOT/'tools/ambition_editor/scenes'


def test_cavern_recipe_preserves_lasagna_and_route():
    previous=load_scene(SCENES/'noodle_spring_gallery_lasagna_readability.json')
    scene=load_scene(SCENES/'noodle_spring_gallery_cavern.json')
    old={p.id:p for p in previous.cards};new={p.id:p for p in scene.cards}
    removed={'deep-wall','deep-ceiling','recess-shadow','near-ceiling','left-overhang','right-overhang','left-deep-buttress','right-deep-buttress','left-hanging-bough','right-hanging-bough'}
    assert old.keys()-new.keys()==removed
    assert not scene.solids and len(scene.cards)==84
    assert len({p.pos[2] for p in scene.cards})==59
    assert previous.camera==scene.camera and previous.card_lights==scene.card_lights
    for id,p in old.items():
        if id not in removed:
            if id.startswith('far-web-') or id=='rear-curtain':
                assert p==replace(new[id],opacity=p.opacity)
            else:
                assert p==new[id]
    for p in scene.cards:
        assert np.all(np.asarray(p.corners((100,100)))[:,2]==p.pos[2])
    assert new['cavern-deep-hollow'].pos[2]<new['cavern-deep-mantle'].pos[2]<new['cavern-mid-ceiling'].pos[2]<new['central-arch'].pos[2]<new['cavern-near-rim'].pos[2]


def test_all_new_assets_are_studied_and_opposing_views_render():
    gallery=load_scene(SCENES/'noodle_spring_gallery_cavern.json')
    study=load_scene(SCENES/'noodle_cavern_layer_study.json')
    assert {p.target for p in study.cards}=={p.target for p in gallery.cards if p.module=='noodle_cavern_layers'}
    assert not study.solids
    assets=Assets(ROOT,SCENES,'source',1)
    scene=replace(study,resolution=(640,360))
    views=[render(replace(scene,camera=replace(scene.camera,yaw=yaw)),assets) for yaw in (-22,22)]
    assert views[0].image.tobytes()!=views[1].image.tobytes()
    assert all(not v.report['solids'] for v in views)
    assert all(all(c['projected_opaque_pixels']>0 for c in v.report['cards']) for v in views)
    assert [c['source'] for c in views[0].report['cards']]==[c['source'] for c in views[1].report['cards']]
