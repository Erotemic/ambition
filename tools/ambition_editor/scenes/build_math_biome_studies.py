"""V10 grounded Math Dimension biome studies. Existing room geometry remains authoritative.

Outdoor scenes use the actual district prop frames and collision floor breaks.
Cave scenes are proposals for splitting the old opaque room-wide artwork into
independent depth layers, not replacement room maps or gameplay changes.
"""
import json
from pathlib import Path
from random import Random

from build_math_town_studies import card, scout, OUT, MAP
from ambition_sprite2d_renderer.targets.props import math_biome_layers as art
from ambition_sprite2d_renderer.targets.props import math_woods_props, math_meadow_props
from ambition_sprite2d_renderer.targets.characters import rabbit

MODULE='math_biome_layers'


def biome(cards,id,kind,x,y,z,scale=1,band='rear-biome',anchor=(.5,1),**kw):
    card(cards,id,'math_biome_'+kind,x,y,z,scale,band,anchor,MODULE,**kw)


def rooted(cards,id,kind,x,y,z,scale=1,band='rear-biome',**kw):
    # Sink the foot one unit into its matching terrain to avoid a raster hairline.
    biome(cards,id,kind,x,y-16*scale-1,z,scale,band,**kw)


def tile(cards,id,kind,x0,x1,y,z,band,depth=None,scale=1):
    w,h=art.ART['math_biome_'+kind].size
    maxw=(w-32)*scale; x=x0; i=0
    while x<x1-.01:
        ww=min(maxw,x1-x); hh=min(h-32,depth/scale if depth is not None else h-32)
        biome(cards,f'{id}-{i}',kind,x-16*scale,y+16*scale,z,scale,band,(0,0),
              clip_rect=[16/w,16/h,(16+ww/scale)/w,(16+hh)/h]);x+=ww;i+=1


def bank(cards,id,theme,y,z,x0=-1800,x1=4500):
    """Continuous support at the same depth and elevation as its plants."""
    tile(cards,id,'grass_'+theme,x0,x1,y,z,'rear-terrain',300,1.5)


def foreground_bank(cards,theme,y,z,intervals):
    for i,(a,b) in enumerate(intervals):
        tile(cards,f'near-bank-{i}','soil_'+theme,a,b,y,z,'foreground-terrain',130)


def rabbits(cards,level):
    """Actor preview cards derived from real LDtk spawn markers."""
    for layer in level['layerInstances']:
        for e in layer.get('entityInstances',[]):
            if e['__identifier']!='NpcSpawn':continue
            f={a['__identifier']:a['__value'] for a in e['fieldInstances']}
            if f.get('character_id')!='rabbit':continue
            x,y=e['px']; w,h=e['width'],e['height']
            cards.append(dict(id=e['iid'],target='rabbit',module='rabbit',category='characters',
                              pos=[x+w/2,704-y-h,0],scale=20/(rabbit.BODY_BOX[3]-rabbit.BODY_BOX[1]),
                              anchor=[.5,rabbit.GROUND/rabbit.FRAME_SIZE[1]],band='play-plane',paint=51))


def sky(cards,theme):
    # Sparse familiar Math Town objects establish a continuous dimension.
    items=((120,610,-2300,'roots',1.7),(980,740,-1800,'mobius',1.6),
           (1750,610,-2100,'rose',1.5),(2520,750,-1700,'torus',1.7),
           (3300,480,-2500,'icosahedron',1.8),(-700,530,-1900,'infinity',1.6))
    for i,(x,y,z,k,s) in enumerate(items):
        card(cards,f'sky-form-{i}','float_'+k,x,y,z,s,'sky-math',(.5,.5),opacity=.76)
    for i,x in enumerate(range(-1000,4400,1200)):
        card(cards,f'cloud-{i}','cloud_'+('ab'[i%2]),x,620+i%2*120,-2700,2.3,'sky',opacity=.76)
    for i,x in enumerate(range(-1500,4700,1500)):
        card(cards,f'function-range-{i}','integral_ridge_'+('ab'[i%2]),x,-100,-2100,2.1,'far-landforms',opacity=.85)
    for i,x in enumerate(range(-1000,4400,1100)):
        rooted(cards,f'hill-{i}','hill_'+('ab'[(i+(theme=='meadow'))%2]),x,-95,-1300,1.45,'far-landforms')


def room_props(cards,level,module,origin,skip=()):
    """Place existing art in its authored room frame, not a guessed body box."""
    for layer in level['layerInstances']:
        for e in layer.get('entityInstances',[]):
            if e['__identifier']!='Prop':continue
            f={a['__identifier']:a['__value'] for a in e['fieldInstances']}; k=f.get('kind')
            if k in skip or k not in module.PIECES:continue
            x0,y0,x1,y1=module.PIECES[k].frame
            # Current LDtk frames share the room-coordinate authoring datum.
            # Preserve the original 2 px/unit logical frame, even at reduced
            # preview raster density. Actual prop entities are unchanged.
            card(cards,'room-'+f['name'],k,x0,origin-y0,0,.5,'room-props',(0,0),module.__name__.split('.')[-1],paint=5)


def save(name,cards,camera,scout_at,theme):
    cc=list(cards);scout(cc,*scout_at)
    bg,fog,dist,maximum={
        'woods':(['#81b0c4','#d7e5d0'],'#c4d9ce',1800,.70),
        'meadow':(['#80b5db','#e9e7bf'],'#d9e3cf',2200,.65),
        'roots':(['#283b3e','#42564f'],'#4c625d',1600,.48),
        'mine':(['#263444','#414e5e'],'#506477',1600,.46),
    }[theme]
    doc=dict(version=1,resolution=[1440,810],background=bg,fog_color=fog,fog_distance=dist,fog_max=maximum,
             camera=dict(target=list(camera[:2]),view_height=camera[2],fov=22,yaw=0,pitch=0),cards=cc)
    (OUT/f'{name}.json').write_text(json.dumps(doc,indent=2)+'\n')


def woods(level):
    c=[];sky(c,'woods');rng=Random(904)
    # Distant continuous forest, with a more open clearing at the great tree.
    for tier,(z,base,s,step) in enumerate(((-950,-75,1.6,480),(-470,-70,1.16,340),(-165,-30,.85,350))):
        bank(c,f'woods-bank-{tier}','woods',base,z)
        for i,x in enumerate(range(-650,3450,step)):
            if tier==2 and 360<x<1010:continue
            kind=('tree_a','tree_b','tree_c','pythagoras_tree')[(i+2*tier)%4]
            rooted(c,f'woods-tree-{tier}-{i}',kind,x+rng.uniform(-55,55),base,z,s*rng.uniform(.88,1.14),'forest-depth',opacity=.95)
    for i,(x,s) in enumerate(((70,.85),(1150,.9),(2050,1.0),(2660,.9))):
        rooted(c,f'fern-rear-{i}','fern_'+('ab'[i%2]),x,-30,-165,s,'understory')
    for i,(x,s) in enumerate(((1450,1.7),(2750,1.6),(-230,1.3))):
        rooted(c,f'woods-gasket-{i}','gasket_rock',x,-70,-470,s,'forest-depth')
    # The actual great tree and curiosities retain their original traversal
    # positions. The old far tree strips are replaced only in this preview.
    room_props(c,level,math_woods_props,704,skip=('woods_far_west','woods_far_east'))
    for i,(a,b) in enumerate(((0,800),(864,2288),(2352,2560))):
        tile(c,f'woods-floor-{i}','soil_woods',a,b,0,0,'ground',64)
        tile(c,f'woods-cutaway-{i}','cutaway_woods',a,b,-64,-5,'land-cutaway',148)
    # The shafts are open in collision; their rear walls give the holes depth.
    for i,(a,b,k) in enumerate(((800,864,'cave_earth'),(2288,2352,'cave_mine'))):
        tile(c,f'shaft-back-{i}',k,a-8,b+8,0,-45,'shaft-back',230)
    foreground_bank(c,'woods',-65,105,((-450,690),(970,2180),(2460,3000)))
    for i,x in enumerate(range(-120,2750,270)):
        # The nearest vegetation is deliberately below the walk line; only
        # its upper fronds frame the bottom edge. Keep the two shafts clear.
        if any(abs(x-h)<150 for h in (832,2320)):continue
        rooted(c,f'fern-near-{i}','fern_'+('ab'[i%2]),x,-65,105,.45,'foreground')
    for i,x in enumerate((60,1280,1870,2520)):
        rooted(c,f'koch-near-{i}','koch_hedge',x,-65,105,.45,'foreground')
    save('math_fractal_woods_layered',c,(730,255,720),(650,0),'woods')
    save('math_fractal_woods_east_layered',c,(1780,200,650),(1650,0),'woods')


def meadow(level):
    c=[];sky(c,'meadow')
    bank(c,'meadow-terrace-bank','meadow',-42,-760)
    for i,x in enumerate(range(-800,3700,780)):
        rooted(c,f'fib-hill-{i}','fib_terraces',x,-42,-760,1.12,'sequence-fields')
    bank(c,'meadow-far-bank','meadow',-25,-340)
    for i,x in enumerate(range(-400,3000,350)):
        rooted(c,f'flower-far-{i}','flowers_'+('ab'[i%2]),x,-25,-340,.85,'flower-fields')
    bank(c,'meadow-rear-bank','meadow',-15,-160)
    for i,(x,s) in enumerate(((20,.9),(780,.75),(1550,.85),(2420,.9))):
        rooted(c,f'flower-rear-{i}','flowers_'+('ab'[i%2]),x,-15,-160,s,'flower-fields')
    # Plant-shaped rosettes do not float; the sunflower heads carry the idea.
    room_props(c,level,math_meadow_props,704)
    rabbits(c,level)
    tile(c,'meadow-floor','soil_meadow',0,2400,0,0,'ground',64)
    tile(c,'meadow-cutaway','cutaway_meadow',0,2400,-64,-5,'land-cutaway',148)
    foreground_bank(c,'meadow',-65,90,((-450,2850),))
    for i,x in enumerate(range(-100,2700,320)):
        rooted(c,f'flower-near-{i}','flowers_'+('ab'[i%2]),x,-65,90,.40,'foreground')
    save('math_fibonacci_meadow_layered',c,(660,190,620),(650,0),'meadow')
    save('math_fibonacci_meadow_east_layered',c,(1710,205,660),(1660,0),'meadow')


def cave_base(theme,shaft):
    c=[]; wall='cave_earth' if theme=='roots' else 'cave_mine'; edge='rock_edge_a' if theme=='roots' else 'rock_edge_b'
    # The map's floor and ceiling are y=576 and y=64. Separate deep walls
    # from the two edges; the shaft remains a gap in the ceiling silhouette.
    # Overlap distant wall panels so the rear surface remains continuous.
    biome(c,'deep-cave-wall',wall,800,270,-650,3.4,'cavern-back',(.5,.5))
    # Two separate dark rock ledges create a near rim and an interior cavity.
    # The rear wall is continuous, without vertical panel seams.
    # Ground and ceiling stand-ins. Ceiling is a soil-like flat strip, with
    # no pretend floor tops or solid cards over the real climbable shaft.
    tile(c,'cave-floor',edge,0,1600,0,0,'ground',64)
    for i,(a,b) in enumerate(((0,shaft[0]),(shaft[1],1600))):
        tile(c,f'cave-ceiling-{i}',edge,a,b,576,0,'ground',64)
    return c


def roots():
    c=cave_base('roots',(208,272))
    # Roots attach to a ceiling ledge at their own Z; minerals to a floor.
    for tier,(z,s) in enumerate(((-270,1.15),(-80,1.0),(80,.65))):
        for i,(a,b) in enumerate(((-300,208),(272,1900))):
            tile(c,f'root-ceiling-{tier}-{i}','rock_edge_a',a,b,576,z,'cave-support',64)
        for i,x in enumerate((40,520,1030,1540)):
            if tier==2 and i==0:continue
            biome(c,f'roots-{tier}-{i}','root_'+('ab'[(i+tier)%2]),x,512+24*s,z,s,'foreground-roots' if z>0 else 'root-depth',(.5,0))
    for z in (-270,-80):
        tile(c,f'root-floor-{z}','rock_edge_a',-300,1900,0,z,'cave-support',64)
    for i,(x,z,s) in enumerate(((430,-270,.8),(930,-80,1.0),(1450,-80,.9),(1170,-270,.8))):
        rooted(c,f'root-crystals-{i}','crystal_a' if i%2==0 else 'crystal_b',x,0,z,s,'cave-minerals')
    for i,(x,z,s) in enumerate(((650,-270,.9),(1350,-270,.65))):
        rooted(c,f'root-gasket-{i}','gasket_crystal',x,0,z,s,'cave-minerals')
    save('math_fractal_roots_layered_study',c,(805,245,640),(750,0),'roots')


def mine():
    c=cave_base('mine',(96,160))
    tile(c,'mine-rear-floor','rock_edge_b',-300,1900,0,-240,'cave-support',64)
    for i,(x,s) in enumerate(((250,.9),(660,1.0),(1050,.9),(1450,1.0))):
        rooted(c,f'mine-crystal-{i}','crystal_'+('ab'[i%2]),x,0,-240,s,'cave-minerals')
    for i,x in enumerate((330,630,930,1230)):
        biome(c,f'mine-frame-{i}','mine_frame',x,528,-18,1,'mine-structure',(.5,0))
    biome(c,'half-twist-track','mine_rails',0,576,0,1,'mine-structure',(0,0),paint=5)
    # A projected Möbius ribbon and torus deep in the rock; decorative only.
    for i,(x,y,k) in enumerate(((520,310,'mobius'),(1050,300,'torus'))):
        card(c,f'mine-form-{i}','float_'+k,x,y,-170,.9,'cave-math',(.5,.5),opacity=.63)
    save('math_mobius_mine_layered_study',c,(1050,250,640),(1100,0),'mine')


def main():
    levels={l['identifier']:l for l in json.loads(MAP.read_text())['levels']}
    woods(levels['math_fractal_woods']);meadow(levels['math_fibonacci_meadow']);roots();mine()


if __name__=='__main__':main()
