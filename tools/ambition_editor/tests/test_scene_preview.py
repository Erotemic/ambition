"""Local geometric contracts for the offline scene renderer."""
from dataclasses import replace
from pathlib import Path
import json
import sys

import numpy as np
import pytest
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, Camera, Card, Frame, Scene, load_scene, render, write, main

ROOT = Path(__file__).resolve().parents[3]


def solid(card):
    return Frame(Image.new('RGBA', (20, 20), card.target), 'test')


def scene(*cards, camera=None):
    return Scene(camera or Camera(view_height=100), cards, resolution=(100, 100),
                 background=('#000000', '#000000'), fog_max=0)


def card(id, target, z=0, **kw):
    return Card(id=id, target=target, pos=(0, 0, z), anchor=(.5, .5), **kw)


def decode(result, xy=(50, 50)):
    r, g, b = result.pick.getpixel(xy)
    return r + 256*g + 65536*b


def test_play_plane_scale_and_y_axis():
    c = Camera(view_height=100, fov=22)
    points, depth = c.project([(0,0,0), (10,10,0), (-10,-10,0)], (200,100))
    assert np.allclose(points, [(100,50),(110,40),(90,60)])
    assert np.allclose(depth, c.distance)


def test_depth_changes_perspective_not_orthographic():
    c = Camera(view_height=100)
    def width(camera,z):
        p,_ = camera.project([(-10,0,z),(10,0,z)], (100,100))
        return p[1,0]-p[0,0]
    assert width(c,50) > width(c,0) > width(c,-50)
    ortho = replace(c, projection='orthographic')
    assert width(ortho,50) == pytest.approx(width(ortho,-50))


def test_orbit_moves_separate_depths_relative_to_each_other():
    c=Camera(view_height=100,yaw=20,pitch=10)
    points,_=c.project([(0,0,-40),(0,0,0),(0,0,40)],(100,100))
    assert points[0,0]>points[1,0]>points[2,0]
    assert points[0,1]<points[1,1]<points[2,1]


def test_occlusion_and_same_plane_paint():
    near=card('near','red',10,paint=-100)
    rear=card('rear','blue',-10,paint=100)
    result=render(scene(near,rear),solid)
    assert result.image.getpixel((50,50))==(255,0,0,255)
    assert decode(result)==1  # original scene index, not draw-order index
    same_plane=render(scene(replace(near,pos=(0,0,0)),replace(rear,pos=(0,0,0))),solid)
    assert same_plane.image.getpixel((50,50))==(0,0,255,255)
    assert decode(same_plane)==2


def test_transparent_hole_and_partial_alpha():
    cards=(card('rear','blue',-5),card('front','red',5))
    def load(c):
        im=solid(c).image
        if c.id=='front':
            ImageDraw.Draw(im).rectangle((6,6,13,13), fill=(255,0,0,0))
        return Frame(im,'test')
    result=render(scene(*cards),load)
    assert result.image.getpixel((50,50))==(0,0,255,255)
    assert decode(result)==1
    assert decode(result,(43,50))==2
    assert result.report['cards'][0]['topmost_opaque_pixels']>0
    blended=render(scene(cards[0],replace(cards[1],opacity=.25)),solid)
    red,_,blue,_=blended.image.getpixel((50,50))
    assert 60<=red<=66 and 189<=blue<=195
    assert decode(blended)==1


def test_anchor_and_flip():
    c=Card(id='offcenter',target='red',pos=(1,2,3),scale=2,anchor=(.25,.75))
    assert c.corners((20,10))==[(-9,17,3),(31,17,3),(31,-3,3),(-9,-3,3)]
    assert replace(c,flip=True).corners((20,10))[0]==(-29,17,3)


@pytest.mark.parametrize('projection',['orthographic','perspective'])
def test_perpendicular_card_depth(projection):
    front=card('front','red',scale=2)
    side=card('side','blue',scale=2,plane='zy')
    assert side.corners((20,20))==[(0,20,-20),(0,20,20),(0,-20,20),(0,-20,-20)]
    floor=replace(side,plane='xz')
    assert floor.corners((20,20))==[(-20,0,-20),(20,0,-20),(20,0,20),(-20,0,20)]
    camera=Camera(view_height=100,yaw=30,projection=projection)
    result=render(scene(front,side,camera=camera),solid)
    assert decode(result,(44,50))==2
    assert decode(result,(56,50))==1
    straight=replace(camera,yaw=0,projection='orthographic')
    assert render(scene(front,side,camera=straight),solid).report['cards'][1]['projected_opaque_pixels']==0


def test_inverse_warp_keeps_quadrants_and_clips():
    im=Image.new('RGBA',(20,20),'red')
    ImageDraw.Draw(im).rectangle((10,0,19,19),fill='blue')
    c=card('card','unused',scale=2)
    result=render(scene(c),lambda _:Frame(im,'test'))
    assert result.image.getpixel((40,50))==(255,0,0,255)
    assert result.image.getpixel((60,50))==(0,0,255,255)
    partly=render(scene(replace(c,pos=(-48,0,0)), camera=Camera(view_height=100,yaw=12,pitch=5)),lambda _:Frame(im,'test'))
    assert partly.report['cards'][0]['projected_opaque_pixels']>0
    off=render(scene(replace(c,pos=(-200,0,0))),lambda _:Frame(im,'test'))
    assert off.report['cards'][0]['projected_opaque_pixels']==0


def test_filter_pick_ids_and_errors():
    s=scene(card('a','red',band='front'),card('b','blue',band='back'))
    assert decode(render(s,solid,hide=['b']))==1
    assert decode(render(s,solid,only=['b']))==2
    assert decode(render(s,solid,bands=['back']))==2
    with pytest.raises(ValueError,match='Unknown card ID'):
        render(s,solid,only=['missing'])
    with pytest.raises(ValueError,match='Duplicate card ID'):
        scene(s.cards[0],s.cards[0])
    with pytest.raises(ValueError,match='near plane'):
        render(scene(card('too-close','red',z=s.camera.distance)),solid)


def test_render_write_and_scene_cli(tmp_path):
    Image.new('RGBA',(16,16),'gold').save(tmp_path/'sprite.png')
    recipe=tmp_path/'scene.json'
    recipe.write_text(json.dumps({'version':1,'camera':{'view_height':100},'resolution':[100,100],
                                  'cards':[{'id':'image','image':'sprite.png','pos':[0,0,0],'anchor':[.5,.5]}]}))
    assert main([str(recipe),'--assets','source','--out',str(tmp_path/'out'),'--repo',str(ROOT)])==0
    assert {p.name for p in (tmp_path/'out').iterdir()}=={'scene.png','depth.png','pick.png','report.json'}
    r=json.loads((tmp_path/'out/report.json').read_text())
    assert r['cards'][0]['source'].endswith('sprite.png')
    assert Image.open(tmp_path/'out/scene.png').getpixel((50,50))==(255,215,0,255)


def test_published_trimmed_frame_uses_logical_coordinates(tmp_path, monkeypatch):
    # Use the real immutable publication store, with a synthetic sprite bundle.
    monkeypatch.delenv('AMBITION_ART_STORE',raising=False)
    sys.path.insert(0,str(ROOT/'tools/ambition_sprite2d_renderer'))
    from ambition_sprite2d_renderer.publication_store import Store
    from asset_index.paths import publication_store
    store=publication_store(tmp_path)
    assert isinstance(store,Store)
    atlas=tmp_path/'trimmed_spritesheet.png'
    manifest=tmp_path/'trimmed_spritesheet.ron'
    Image.new('RGBA',(5,6),(12,34,56,255)).save(atlas)
    manifest.write_text('(frame_width: 20, frame_height: 18, image: "trimmed_spritesheet.png", '
                        'rows: [(animation: "idle", frame_count: 1, duration_ms: 400, '
                        'rects: [(x: 0, y: 0, w: 5, h: 6, off: (7, 8))])])')
    key=store.accept('target:trimmed',{
        f'sprites/full/{p.name}':(p,'runtime','full') for p in (atlas,manifest)},None)
    store.publish({'target:trimmed':key},store.selected())
    loader=Assets(tmp_path,tmp_path,'published')
    frame=loader(card('item','trimmed'))
    assert frame.image.size==(20,18)
    assert frame.image.getbbox()==(7,8,12,14)
    assert frame.image.getpixel((7,8))==(12,34,56,255)
    assert key in frame.provenance
    with pytest.raises(ValueError,match='no selected publication'):
        loader(card('missing','not-published'))


def test_scene_recipe_is_readable():
    recipe=ROOT/'tools/ambition_editor/scenes/noodle_spring_gallery.json'
    s=load_scene(recipe)
    assert len(s.cards)==62
    assert len({c.pos[2] for c in s.cards})>=15
    assert {c.id for c in s.cards}>={'bridge-rear','bridge-middle','bridge-front','scout-on-bridge'}


def spatial_types():
    sys.path.insert(0, str(ROOT/'tools/ambition_sprite2d_renderer'))
    from ambition_sprite2d_renderer.authoring.spatial_prop import Surface, SpatialProp, cuboid
    from asset_index.scene_preview import Solid
    return Surface, SpatialProp, cuboid, Solid


@pytest.mark.parametrize('projection',['orthographic','perspective'])
def test_crossing_surface_uses_per_pixel_depth(projection):
    Surface, SpatialProp, _, Solid = spatial_types()
    face = Surface('crossing', ((-20,20,-10),(20,20,10),(20,-20,10),(-20,-20,-10)),
                   Image.new('RGBA',(20,20),'blue'))
    model = SpatialProp('crossing',(face,))
    s = replace(scene(card('actor','red',scale=2),camera=Camera(view_height=100,projection=projection)),
                solids=(Solid('sloped','crossing',(0,0,0)),))
    result = render(s,solid,load_model=lambda _:model)
    # One surface crosses the card. No whole-object draw order can pass this.
    assert decode(result,(38,50))==1
    assert decode(result,(62,50))==2
    assert result.image.getpixel((38,50))==(255,0,0,255)
    assert result.image.getpixel((62,50))[2]>0
    assert result.report['solids'][0]['topmost_opaque_pixels']>0
    assert result.report['camera_depth_range'][1]>result.report['camera_depth_range'][0]


def test_translucent_surface_blends_with_card_and_preserves_pick():
    Surface, SpatialProp, _, Solid = spatial_types()
    face = Surface('panel', ((-15,15,10),(15,15,10),(15,-15,10),(-15,-15,10)),
                   Image.new('RGBA',(20,20),(0,0,255,64)))
    s = replace(scene(card('actor','red')),solids=(Solid('panel','panel',(0,0,0)),))
    result = render(s,solid,load_model=lambda _:SpatialProp('panel',(face,)))
    r,g,b,a = result.image.getpixel((50,50))
    assert 190<=r<=192 and g==0 and 40<=b<=64 and a==255
    assert decode(result)==1


def test_opposite_camera_angles_expose_opposite_cube_faces():
    _, SpatialProp, cuboid, Solid = spatial_types()
    model = SpatialProp('box',cuboid('box',(-15,-15,-15),(15,15,15),
                                   lambda *_:Image.new('RGBA',(2,2),'white')))
    s = replace(scene(camera=Camera(view_height=100,yaw=28,pitch=15)),
                solids=(Solid('box','box',(0,0,0)),))
    names = lambda result: {f['name'] for f in result.report['solids'][0]['visible_faces']}
    right = names(render(s,solid,load_model=lambda _:model))
    left = names(render(replace(s,camera=replace(s.camera,yaw=-28)),solid,load_model=lambda _:model))
    assert right=={'box/front','box/right','box/top'}
    assert left=={'box/front','box/left','box/top'}


def test_spatial_recipe_and_model_source(tmp_path):
    _, _, _, Solid = spatial_types()
    recipe=ROOT/'tools/ambition_editor/scenes/noodle_spring_gallery_spatial.json'
    s=load_scene(recipe)
    assert len(s.solids)==5 and len(s.cards)==53
    assert 'spatial-bridge' in {p.id for p in s.solids}
    loader=Assets(ROOT,recipe.parent,'source')
    model=loader.model(Solid('bridge','spaghetti_bridge',(0,0,0),density=1))
    assert model.name=='spaghetti_bridge'
    sample=replace(scene(),solids=(Solid('stairs','lasagna_staircase',(0,-5,0),scale=.2,density=1),))
    result=render(sample,loader)
    write(result,tmp_path)
    report=json.loads((tmp_path/'report.json').read_text())
    assert report['solids'][0]['model']=='lasagna_staircase'
    assert report['solids'][0]['topmost_opaque_pixels']>0
    assert decode(render(sample,loader,hide=['stairs']))==0


def test_solid_validation_and_duplicate_ids():
    _, _, _, Solid = spatial_types()
    with pytest.raises(ValueError,match='texture density'):
        Solid('bad','box',(0,0,0),density=0)
    with pytest.raises(ValueError,match='Duplicate card ID'):
        replace(scene(card('same','red')),solids=(Solid('same','box',(0,0,0)),))


@pytest.mark.parametrize('projection',['orthographic','perspective'])
def test_triangles_cross_actor_with_true_depth(projection):
    _, SpatialProp, _, Solid = spatial_types()
    from ambition_sprite2d_renderer.authoring.spatial_prop import Triangle
    tex=Image.new('RGBA',(2,2),'blue')
    a,b,c,d=((-20,20,-10),(20,20,10),(20,-20,10),(-20,-20,-10))
    model=SpatialProp('crossing',(Triangle('one',(a,b,c),tex),Triangle('two',(a,c,d),tex)))
    s=replace(scene(card('actor','red',scale=2),camera=Camera(view_height=100,projection=projection)),
              solids=(Solid('sloped','crossing',(0,0,0)),))
    r=render(s,solid,load_model=lambda _:model)
    assert decode(r,(38,50))==1
    assert decode(r,(62,50))==2


def test_shared_triangle_edge_does_not_double_blend():
    _, SpatialProp, _, Solid=spatial_types()
    from ambition_sprite2d_renderer.authoring.spatial_prop import Triangle
    tex=Image.new('RGBA',(2,2),(255,255,255,128))
    a,b,c,d=((-10,10,0),(10,10,0),(10,-10,0),(-10,-10,0))
    model=SpatialProp('panel',(Triangle('one',(a,b,c),tex),Triangle('two',(a,c,d),tex)))
    s=replace(scene(camera=Camera(view_height=100,projection='orthographic')),
              solids=(Solid('panel','panel',(0,0,0)),))
    r=render(s,solid,load_model=lambda _:model)
    # Pixel centers along the shared diagonal have exactly one contribution.
    assert r.image.getpixel((49,49))==r.image.getpixel((48,49))
    assert 80<r.image.getpixel((49,49))[0]<130
    assert decode(r,(49,49))==1


def test_opaque_depth_fast_path_preserves_alpha_and_paint_ties():
    # Equal depth partial alpha blends only if its paint follows the opaque face.
    cards=(card('back','blue',0,paint=0),card('cover','red',0,paint=1),
           card('overlay','green',0,paint=2),card('far','white',-1,paint=10))
    def load(c):
        rgba={'back':(0,0,255,128),'cover':(255,0,0,255),
              'overlay':(0,255,0,128),'far':(255,255,255,128)}[c.id]
        return Frame(Image.new('RGBA',(20,20),rgba),'test')
    result=render(scene(*cards),load)
    assert result.image.getpixel((50,50))==(127,128,0,255)
    assert decode(result)==3


def test_refined_gallery_replaces_painted_foreground():
    s=load_scene(ROOT/'tools/ambition_editor/scenes/noodle_spring_gallery_refined.json')
    assert {c.model for c in s.solids}>={'pasta_arch','soda_lake','hanging_noodles_left','hanging_noodles_right'}
    assert 'near-curtain' not in {c.id for c in s.cards}
    assert 'scout-on-bridge' in {c.id for c in s.cards}


def test_card_light_is_local_and_does_not_change_pick_or_depth():
    from asset_index.scene_preview import CardLight, _appearance
    a=card('gray','gray',0,scale=2)
    base=scene(a)
    lit=replace(base,card_ambient=(.5,.5,.5),
                card_lights=(CardLight((-12,0,0),18,'#ffc080',.7),))
    im=Image.new('RGBA',(20,20),(180,180,180,255))
    painted,_=_appearance(im,lit,a,0)
    assert painted.getpixel((4,10))[0]>painted.getpixel((17,10))[0]
    assert painted.getpixel((4,10))[0]>painted.getpixel((4,10))[2]
    assert painted.getchannel('A').tobytes()==im.getchannel('A').tobytes()
    turned=replace(lit,camera=replace(lit.camera,yaw=25,pitch=10))
    assert _appearance(im,turned,a,0)[0].tobytes()==painted.tobytes()
    far=replace(a,pos=(0,0,-30))
    assert _appearance(im,lit,far,-30)[0].getpixel((4,10))==(90,90,90,255)
    f=lambda _:Frame(im,'test')
    original=render(base,f); result=render(lit,f)
    assert original.pick.tobytes()==result.pick.tobytes()
    assert original.depth.tobytes()==result.depth.tobytes()
    assert original.image.tobytes()!=result.image.tobytes()


def test_light_validation_and_legacy_defaults():
    from asset_index.scene_preview import CardLight
    with pytest.raises(ValueError): CardLight((0,0,0),0)
    with pytest.raises(ValueError): CardLight((0,0,float('nan')),10)
    with pytest.raises(ValueError): CardLight((0,0,0),10,strength=-.1)
    with pytest.raises(ValueError): replace(scene(),card_ambient=(1,2,1))
    assert scene().card_lights==() and scene().card_ambient==(1.,1.,1.)


def test_dense_frame_keeps_logical_corners_and_world_light():
    from asset_index.scene_preview import CardLight, _appearance
    a=card('gray','gray',0)
    s=replace(scene(a),card_ambient=(.6,.7,.8),card_lights=(CardLight((0,0,0),30),))
    im=Image.new('RGBA',(20,20),(150,150,150,255))
    dense=im.resize((40,40))
    low=render(s,lambda _:Frame(im,'base'))
    high=render(s,lambda _:Frame(dense,'dense',(20,20)))
    assert low.report['cards'][0]['screen_quad']==high.report['cards'][0]['screen_quad']
    assert high.report['cards'][0]['frame_size']==[20,20]
    assert high.report['cards'][0]['raster_size']==[40,40]
    assert low.pick.tobytes()==high.pick.tobytes()
    lo,_=_appearance(im,s,a,0); hi,_=_appearance(dense,s,a,0,logical_size=(20,20))
    delta=np.abs(np.asarray(lo,dtype=int)-np.asarray(hi.resize((20,20),Image.Resampling.BOX),dtype=int))
    assert delta.max()<=1
