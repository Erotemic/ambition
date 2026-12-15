"""V11 source studies: Zeno's existing room and two proposed Math biomes.

Run from the Ambition root with the sprite renderer Python environment.
All plants and terrestrial rocks have matching depth-local ground. New sky
forms are static abstract objects, not actors or gameplay collision.
"""
import json
from random import Random

from build_math_town_studies import card, scout, OUT, MAP
from build_math_biome_studies import bank, tile, rooted as biome_rooted, room_props
from ambition_sprite2d_renderer.targets.props import math_zeno_props, math_landscape_layers as art


def land(c,id,kind,x,y,z,s=1,band='landscape',anchor=(.5,1),**kw):
    card(c,id,'math_landscape_'+kind,x,y,z,s,band,anchor,'math_landscape_layers',**kw)


def rooted(c,id,kind,x,y,z,s=1,band='landscape',**kw):
    land(c,id,kind,x,y-16*s-1,z,s,band,**kw)


def save(name,c,camera,scout_at,palette,resolution=(1440,810)):
    cc=list(c);scout(cc,*scout_at)
    bg,fog,dist,maximum=palette
    doc=dict(version=1,resolution=list(resolution),background=bg,fog_color=fog,fog_distance=dist,fog_max=maximum,
             camera=dict(target=list(camera[:2]),view_height=camera[2],fov=22,yaw=0,pitch=0),cards=cc)
    (OUT/f'{name}.json').write_text(json.dumps(doc,indent=2)+'\n')


ZENO=(['#6eaccb','#d8e9d9'],'#c4ddd9',2700,.70)
SURREAL=(['#739ab9','#e4d8c3'],'#d9d4ce',2700,.65)
AFFINE=(['#779ebc','#d6e0d5'],'#c9d7d9',2700,.66)


def sky(c,mode):
    # Abstract objects float; clouds are separate cards at a deeper Z.
    for i,x in enumerate(range(-1800,5200,1400)):
        card(c,f'cloud-{i}','cloud_'+('ab'[i%2]),x,820+i%2*160,-3300,2.5,'clouds',opacity=.82)
    items=((80,820,-1800,'torus',1.7),(650,1190,-2700,'roots',1.75),(1910,840,-1300,'mobius',1.4),
           (2600,1020,-2100,'icosahedron',1.9),(3600,760,-1800,'infinity',1.5))
    for i,(x,y,z,k,s) in enumerate(items):
        card(c,f'float-{i}','float_'+k,x,y,z,s,'math-sky',(.5,.5),opacity=.85)
    if mode=='affine':
        for i,(x,y,z,k,s) in enumerate(((-650,730,-2400,'subspace_planes',2.8),(980,820,-950,'eigenspace',1.35),
                (1500,1120,-2000,'vector_field',2.5),(2500,780,-1100,'subspace_planes',1.5),
                (3200,1200,-2400,'eigenspace',2.4))):
            land(c,f'linear-sky-{i}',k,x,y,z,s,'math-sky',(.5,.5),opacity=.85)
    elif mode=='zeno':
        land(c,'distant-eigenspace','eigenspace',1320,1250,-2600,1.9,'math-sky',(.5,.5),opacity=.73)


def far_ranges(c,mode):
    # Broad ground bands connect the landforms at their own depth.
    for tier,(z,y,s,step) in enumerate(((-2450,-90,2.2,1850),(-1380,-85,1.55,1250))):
        bank(c,f'far-bank-{tier}','woods',y,z,-3000,6200)
        for i,x in enumerate(range(-1600,5400,step)):
            k=('gaussian_range','fourier_range')[(i+tier)%2]
            if mode=='affine' and tier==1:k='affine_cliff_'+('ab'[i%2])
            rooted(c,f'far-range-{tier}-{i}',k,x,y,z,s,'function-mountains',opacity=.98)


def zeno(level):
    c=[];sky(c,'zeno');far_ranges(c,'zeno')
    # The existing deck and reservoir retain their exact room coordinates.
    # At rear depths, a higher shoreline and a second branch of the waterway
    # are decorative landscape, not another traversable bridge.
    for tier,(z,y,s) in enumerate(((-760,48,1.15),(-390,18,.88))):
        bank(c,f'zeno-rear-bank-{tier}','woods',y,z,-1700,4600)
        for i,x in enumerate(range(-700,4000,570)):
            k='voronoi_'+('ab'[(i+tier)%2]) if i%3 else 'dyadic_cliff'
            rooted(c,f'zeno-rock-{tier}-{i}',k,x,y,z,s,'shore-landforms')
        for i,x in enumerate(range(-300,3800,390)):
            rooted(c,f'zeno-reed-{tier}-{i}','reeds_'+('ab'[i%2]),x,y,z,s*.83,'shore-vegetation')
    # A distant converging arcade echoes the main aqueduct, founded on a
    # continuous rear terrace. The west end is toward the limit.
    bank(c,'rear-arcade-bank','woods',-25,-1020,1100,4500)
    rooted(c,'rear-arcade','converging_aqueduct',2720,-25,-1020,1.75,'rear-architecture')
    # Reuse the actual authored room art. Water and existing structures are
    # not changed; the preview does not create new doors or bake NPCs.
    room_props(c,level,math_zeno_props,832)
    tile(c,'zeno-bed','soil_woods',0,3200,0,0,'ground',64)
    for i in range(4):
        tile(c,f'zeno-cutaway-{i}','cutaway_woods',0,3200,-64-i*148,-5,'land-cutaway',148)
    # A close dry valley bank, never across the reservoir's water volume.
    tile(c,'zeno-near-bank','soil_woods',1940,3400,-54,110,'foreground-terrain',130)
    for i,x in enumerate(range(2040,3350,300)):
        rooted(c,f'zeno-near-reeds-{i}','reeds_'+('ab'[i%2]),x,-54,110,.48,'foreground')
    save('math_zeno_aqueduct_overview',c,(1600,420,1390),(2700,272),ZENO,(1600,650))
    save('math_zeno_aqueduct_deck',c,(2480,440,670),(2530,272),ZENO)
    save('math_zeno_aqueduct_valley',c,(2660,165,650),(2620,0),ZENO)
    save('math_zeno_reservoir_layered',c,(480,380,670),(370,232),ZENO)


def surreal():
    c=[];sky(c,'surreal');far_ranges(c,'surreal');rng=Random(776)
    for tier,(z,y,s,step) in enumerate(((-810,-45,1.25,550),(-340,-28,.94,420),(-135,-16,.70,370))):
        bank(c,f'surreal-bank-{tier}','woods',y,z,-1600,4000)
        for i,x in enumerate(range(-700,3400,step)):
            kind=('hackenbush_game','hackenbush_positive','hackenbush_negative')[(i+tier)%3]
            rooted(c,f'hackenbush-{tier}-{i}',kind,x+rng.uniform(-38,38),y,z,s*rng.uniform(.88,1.12),'surreal-grove')
        for i,x in enumerate(range(-450,3300,700)):
            rooted(c,f'surreal-rock-{tier}-{i}','voronoi_'+('ab'[i%2]),x,y,z,s*.64,'surreal-landforms',paint=-1)
    tile(c,'surreal-walk','soil_woods',-300,3200,0,0,'ground',64)
    tile(c,'surreal-cutaway','cutaway_woods',-300,3200,-64,-5,'land-cutaway',140)
    tile(c,'surreal-near-bank','soil_woods',-300,3200,-70,105,'foreground-terrain',130)
    for i,x in enumerate(range(-100,3100,420)):
        rooted(c,f'surreal-near-{i}',('hackenbush_positive','hackenbush_negative')[i%2],x,-70,105,.27,'foreground')
    for i,x in enumerate((150,1010,1830,2750)):
        biome_rooted(c,f'fern-{i}','fern_'+('ab'[i%2]),x,-70,105,.38,'foreground')
    save('math_surreal_grove_study',c,(820,210,680),(790,0),SURREAL)


def affine():
    c=[];sky(c,'affine');far_ranges(c,'affine')
    for tier,(z,y,s) in enumerate(((-740,-35,1.25),(-290,-22,.9))):
        bank(c,f'affine-bank-{tier}','woods',y,z,-1600,4200)
        for i,x in enumerate(range(-500,3600,760)):
            rooted(c,f'affine-cliff-{tier}-{i}','affine_cliff_'+('ab'[(i+tier)%2]),x,y,z,s,'affine-landforms')
        for i,x in enumerate(range(-300,3400,630)):
            rooted(c,f'affine-rock-{tier}-{i}','voronoi_'+('ab'[i%2]),x,y,z,s*.57,'affine-minerals')
    tile(c,'affine-walk','soil_woods',-300,3200,0,0,'ground',64)
    tile(c,'affine-cutaway','cutaway_woods',-300,3200,-64,-5,'land-cutaway',150)
    tile(c,'affine-near-bank','soil_woods',-300,3200,-70,105,'foreground-terrain',130)
    for i,x in enumerate(range(-100,3200,470)):
        rooted(c,f'affine-near-rock-{i}','voronoi_'+('ab'[i%2]),x,-70,105,.32,'foreground')
    for i,x in enumerate(range(130,3200,550)):
        biome_rooted(c,f'affine-fern-{i}','fern_'+('ab'[i%2]),x,-70,105,.32,'foreground')
    save('math_affine_escarpments_study',c,(850,310,800),(810,0),AFFINE)


def main():
    levels={l['identifier']:l for l in json.loads(MAP.read_text())['levels']}
    zeno(levels['math_zeno_aqueduct']);surreal();affine()


if __name__=='__main__':main()
