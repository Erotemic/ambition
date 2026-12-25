"""Rebuild the Math Town V4 source-mode compositions from current room art.

Run from the repo root with the sprite renderer's Python environment. The
existing room entities remain the authority for all playable architecture.
"""
from functools import lru_cache
import json
from pathlib import Path
import sys

REPO=Path(__file__).resolve().parents[3]
sys.path.insert(0,str(REPO/'tools/ambition_sprite2d_renderer'))
from ambition_sprite2d_renderer.targets.props import math_town_facades, math_town_terraces, math_hotel_exterior, math_town_layers
from ambition_sprite2d_renderer.core.measure import visible_bbox

OUT=Path(__file__).parent
MAP=REPO/'game/ambition_map_assets/ambition_content/worlds/math.ldtk'
MODULES=(math_town_facades,math_town_terraces,math_hotel_exterior)
MODULE_BY_KIND={k:m for m in MODULES for k in m.SCENE_ASSETS}

@lru_cache(None)
def body(kind):
    m=MODULE_BY_KIND[kind]
    image,size=m.source_frame(kind,'idle',0)
    return visible_bbox(image),size


def card(cards,id,target,x,y,z,scale=1,band='scenery',anchor=(.5,1),module='math_town_layers',paint=0,**kw):
    if module=='math_town_layers': target='math_layer_'+target
    cards.append(dict(id=id,target=target,module=module,category='props',pos=[round(x,3),round(y,3),z],scale=scale,anchor=list(anchor),band=band,paint=paint,**kw))


def tile_wall(cards,id,x,y,width,height,z,band,variant='retaining_plain',scale=1,paint=0):
    # The art's exact rectangular face is [12,16]--[648,328].
    # Crop the final card in logical coordinates; never distort a stone course.
    maxw,maxh=636*scale,312*scale
    yy=0; row=0
    while yy<height-.01:
        hh=min(maxh,height-yy); xx=0; col=0
        while xx<width-.01:
            ww=min(maxw,width-xx)
            card(cards,f'{id}-{row}-{col}',variant,x+xx-12*scale,y-yy+16*scale,z,scale,band,(0,0),paint=paint,
                 clip_rect=[12/660,16/340,(12+ww/scale)/660,(16+hh/scale)/340])
            xx+=ww;col+=1
        yy+=hh;row+=1


def upper_math_sky(cards,base=0,offset=0):
    """Independent objects in the upper sky, not town fixtures.

    Use three separated world-depth bands, and vary the scale of repeated
    forms. Keep near cards above the walk line and out of door apertures.
    """
    fields=(
        (-3400,.67,((-2300,1200,'torus',2.6),(-1250,650,'lattice',2.1),(-300,1360,'roots',2.3),
                    (700,930,'mobius',2.1),(1150,1760,'icosahedron',2.4),(2870,1580,'rose',1.9),
                    (4200,1860,'trefoil',2.7),(4600,850,'infinity',2.0),(5600,1450,'petersen',2.2))),
        (-1650,.87,((-680,620,'icosahedron',1.25),(140,1020,'integral',1.0),(860,710,'roots',1.05),
                    (1510,1210,'torus',1.45),(2190,780,'trefoil',1.15),(3100,1010,'lattice',1.3),
                    (3770,620,'mobius',1.2),(4350,1100,'sigma',1.0))),
        (-550,.92,((-250,500,'rose',.85),(440,850,'petersen',.75),(1330,790,'infinity',.85),
                   (2050,1040,'icosahedron',.8),(2910,650,'integral',.65),(3480,1030,'torus',.9))),
        (150,.82,((420,1550,'mobius',1.25),(2510,1550,'sigma',.95),(3980,1680,'roots',1.2))),
    )
    for j,(z,opacity,items) in enumerate(fields):
        for i,(x,y,kind,scale) in enumerate(items):
            card(cards,f'upper-math-{j}-{i}','float_'+kind,x+offset,y+base,z,scale,
                 'math-sky-near' if z>0 else 'math-sky-far' if j==0 else 'math-sky-mid',(.5,.5),opacity=opacity)


def distant(cards,base=0,offset=0,district="street"):
    upper_math_sky(cards,base,offset)
    for i,x in enumerate(range(-3200,8200,2500)):
        card(cards,f'cloud-{i}',f'cloud_{"ab"[i%2]}',x+offset,base+1420+(i%3)*150,-3900,2.8,'sky',opacity=.72)
    for i,x in enumerate(range(-3500,8200,3300)):
        card(cards,f'far-ridge-{i}',f'integral_ridge_{"ab"[i%2]}',x+offset,base-160,-2900-i%2*80,3.8,'mountains',opacity=.96)
    for i,x in enumerate(range(-2300,6500,2000)):
        card(cards,f'far-hill-{i}',f'hill_{"ab"[i%2]}',x+offset,base-210,-1700-i%2*90,2.6,'hills')
    # A sparse suspended geometric locus. It is a sky object by design,
    # not a terrestrial landform or an assertion about the global topology.
    card(cards,'sky-locus','locus',2500+offset,base+930,-2300,2.1,'sky',opacity=.83)
    # Three city elevations. Each row has a continuous support wall at its
    # own depth; roof silhouettes and terraces remain independent cards.
    for tier,(z,foot,s,x0,n) in enumerate(((-1480,base+160,1.55,-2200,7),(-920,base+25,1.35,-1400,6),(-480,base-115,1.05,-700,7))):
        for i in range(n):
            x=x0+i*750*s+offset
            y=foot+(i%3-1)*30
            tile_wall(cards,f'rear-wall-{tier}-{i}',x-390*s,y,755*s,230*s,z,'rear-terraces',scale=s,paint=0)
            kind = f'civic_{"ab"[(i+tier)%2]}' if (i+2*tier)%4==1 else f'skyline_{"ab"[(i+tier)%2]}'
            # Leave breaks in the near skyline for the larger mathematical
            # buildings. A conventional house is not needed in every bay.
            if tier != 2 or i%3 == 0:
                card(cards,f'rear-houses-{tier}-{i}',kind,x,y-16*s,z,s,'rear-city',paint=2)
            if i%2==0:
                card(cards,f'rear-trees-{tier}-{i}','cypress_grove',x+300*s,y-15*s,z,s*.9,'rear-gardens',paint=3)
    # Distinct civic buildings on a rear terrace. The foundation walls are
    # separate cards and their apertures show the deeper layers through them.
    layouts = {
        'street': [('annular_archive',760,210,1.20),('hyperbolic_tower',1550,130,1.15),
                   ('sierpinski_college',2380,390,1.14),('spiral_conservatory',3150,520,1.12)],
        'commons': [('sierpinski_college',560,150,1.05),('annular_archive',1420,80,.92),
                    ('hyperbolic_tower',-140,60,.90)],
        'gardens': [('spiral_conservatory',390,50,.92),('hyperbolic_tower',1580,100,.88)],
    }
    for i,(kind,x,y,s) in enumerate(layouts[district]):
        z=-420-i%2*70
        # Foot of the visible frame is 13--16 units above its bottom.
        width={'annular_archive':420,'hyperbolic_tower':250,'sierpinski_college':620,
               'spiral_conservatory':460}[kind]*s
        tile_wall(cards,f'landmark-support-{i}',x-width/2,y,width,max(180,y-base+150),z,'landmark-terrace',scale=1.2,paint=0)
        card(cards,f'landmark-{kind}-{i}',kind,x,y-16*s,z,s,'landmark',paint=4)
    for i,x in enumerate(range(-500,3900,720)):
        # Arcades sit on the same continuous lower rear wall. Their actual
        # openings expose the city behind them.
        card(cards,f'rear-arcade-{i}','arcade',x+offset,base-155,-300,1,'rear-arcades')


def foreground(cards,segments):
    # Scenic coping and planting are below the local walk height. Keep the
    # nearer banks below the floor even under perspective magnification.
    for j,(x0,x1,y) in enumerate(segments):
        for i,x in enumerate(range(x0+260,x1-240,540)):
            tile_wall(cards,f'near-wall-{j}-{i}',x-250,y-78,520,235,72,'foreground',variant='retaining_mosaic',scale=.85)
            card(cards,f'near-hedge-{j}-{i}','flower_hedge' if i%2 else 'garden_hedge',x,y-94,72,.86,'foreground',paint=1)
            if i%2==1:
                card(cards,f'near-rail-{j}-{i}','balustrade',x,y-122,125,.92,'foreground',paint=2)


def room_props(cards,level,origin):
    for layer in level['layerInstances']:
        for e in layer.get('entityInstances',[]):
            f={a['__identifier']:a['__value'] for a in e['fieldInstances']}
            x,y=e['px']; kind=f.get('kind'); name=f.get('name')
            if e['__identifier']=='Prop' and kind in MODULE_BY_KIND:
                (bx,by,bx1,by1),size=body(kind)
                # Source frames are the same 2x logical frames used by the
                # generator. Recover frame origin from the measured body box.
                if abs((bx1-bx)/2-e['width'])>2 or abs((by1-by)/2-e['height'])>2:
                    raise ValueError(f'Body box drift: {name}: {kind} {(bx,by,bx1,by1)} vs {(e["width"],e["height"])}')
                fx=x-bx/2; fy=y-by/2
                paint=1 if kind.startswith('math_aqueduct_span') else 4
                if 'cliff_home' in kind: paint=5
                card(cards,name,kind,fx,origin-fy,0,.5,'room-architecture',(0,0),MODULE_BY_KIND[kind].__name__.split('.')[-1],paint=paint)
            elif e['__identifier']=='LoadingZone' and f.get('activation')=='Door' and f.get('target_room'):
                # Visual stand-ins only for actual enterable doors.
                w,h=e['width'],e['height']; s=h/86
                card(cards,f['id'],'entry_door',x+w/2,origin-y-h-10*s,0,s,'room-doors',paint=8)


def scout(cards,x,y):
    cards.append(dict(id='scout',target='player_robot_v3',module='player_robot_v3',category='characters',pos=[x,y,0],anchor=[.5,.6796875],scale=.55,band='play-plane',paint=50))


def save(name,cards,camera,scout_at):
    cc=list(cards);scout(cc,*scout_at)
    doc=dict(version=1,resolution=[1440,810],background=['#76a9d6','#e1e9e9'],fog_color='#d9e4e8',fog_distance=2200,fog_max=.65,camera=dict(target=list(camera[:2]),view_height=camera[2],fov=22,yaw=0,pitch=0),cards=cc)
    (OUT/f'{name}.json').write_text(json.dumps(doc,indent=2)+'\n')


def main():
    levels={l['identifier']:l for l in json.loads(MAP.read_text())['levels']}
    c=[];distant(c)
    # Exact street / terrace collision elevations, no new traversal.
    tile_wall(c,'street-ground',0,0,3200,210,0,'ground',paint=0)
    for j,(x,w,y,h) in enumerate(((1760,1440,256,160),(2400,800,496,240),(2880,320,720,224))):
        tile_wall(c,f'cliff-{j}',x,y,w,h,0,'ground',paint=0)
    room_props(c,levels['math_town_street'],1280)
    foreground(c,[(0,1760,0)])
    # Upper terrace ornament belongs to the retaining face, not a near
    # card that could occlude the lower passage or the switchback stair.
    card(c,'terrace-planting','flower_hedge',2080,256-60,0,.84,'terrace-ornament',paint=2)
    save('math_town_euclid_street_layered',c,(1020,210,620),(1000,0))
    save('math_town_civic_skyline_study',c,(1070,400,1000),(1000,0))
    save('math_town_terraces_layered',c,(2260,365,740),(2170,256))
    save('math_town_summit_layered',c,(2680,690,560),(2800,496))
    # Commons is a separate room with its own floor datum and rear garden.
    c=[];distant(c,base=-180,offset=-400,district="commons")
    tile_wall(c,'commons-ground',0,0,1792,230,0,'ground',variant='retaining_mosaic')
    room_props(c,levels['math_tessellation_commons'],560)
    for i,x in enumerate((250,820,1380)):
        card(c,f'commons-hedge-{i}','garden_hedge',x,-14,-38,.9,'garden-border')
    foreground(c,[(0,1792,0)])
    save('math_town_tessellation_commons_layered',c,(850,260,720),(1090,0))
    # Counting Gardens is an existing room on the high road to Fractal Woods.
    # Match the collision ledges exactly, leaving the existing upper walkway.
    c=[];distant(c,base=-220,offset=-500,district="gardens")
    tile_wall(c,'gardens-ground',0,0,1920,220,0,'ground',variant='retaining_mosaic')
    for i,(x,w,y) in enumerate(((256,224,48),(528,256,96),(848,256,144),(1184,368,96))):
        tile_wall(c,f'garden-terrace-{i}',x,y,w,y,0,'ground',variant='retaining_mosaic')
    room_props(c,levels['math_counting_gardens'],560)
    # The graph stands in a rear garden bed, not on the traversal plane.
    # Its frame bottom has 16 px transparent padding below the bed.
    card(c,'hackenbush-garden','hackenbush',975,144-16,-52,1.05,'garden-border',paint=5)
    for i,(x,y) in enumerate(((390,48),(665,96),(1350,96))):
        card(c,f'garden-hedge-{i}','flower_hedge',x,y-14,-52,.46,'garden-border',paint=1)
    foreground(c,[(0,1920,0)])
    save('math_town_counting_gardens_layered',c,(960,240,760),(700,96))
    save('math_town_hackenbush_study',c,(965,280,440),(700,96))

if __name__=='__main__': main()
