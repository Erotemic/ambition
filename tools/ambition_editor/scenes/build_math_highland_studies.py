"""V13 highland compositions and polygon collision proposals; no runtime edits."""
import json
from math_foreground import foreground
from build_math_mountain_studies import sky, flat_bank, plant, mineral, card, save, RIDGE_PALETTE, GORGE_PALETTE, OUT
from ambition_sprite2d_renderer.targets.props import math_highland_layers as h

solids={}
def rock(c, id, kind,x,y,z=0,s=1):
    shape=h.SHAPES[kind];a,b,t,d=h.bounds(shape);pad=h.PAD*h.SCALE*s
    card(c,id,'math_highland_'+kind,x+a*s-pad,y+t*s+pad,z,h.SCALE*s,'play-terrain' if z==0 else 'depth-terrain',(0,0),'math_highland_layers')
    if z==0: solids[id]=[[x+u*s,y+v*s] for u,v in shape]

def island():
    c=[];sky(c,'ridge');solids.clear()
    # Two branching routes, with broad junctions and short edge gaps.
    route=[(0,0,'island_c'),(352,64,'island_a'),(640,128,'island_b'),(864,192,'island_c'),(1216,256,'island_a'),(1504,320,'island_c'),(1856,384,'island_a'),(2144,448,'island_c')]
    for i,(x,y,k) in enumerate(route): rock(c,f'main-{i}',k,x,y)
    for i,(x,y,k) in enumerate([(352,384,'island_b'),(576,448,'island_c'),(928,512,'island_a'),(1216,576,'island_b'),(1440,640,'island_c')]):rock(c,f'upper-{i}',k,x,y)
    for j,(z,dx,dy,s) in enumerate([(-1500,-240,440,1.4),(-850,160,-340,.8),(130,-160,-550,.85)]):
        for i,(x,y,k) in enumerate(route[::2]):
            xx=x+dx;yy=y+dy;rock(c,f'depth-{j}-{i}',k,xx,yy,z,s)
            plant(c,f'fern-{j}-{i}','fern_a',xx+90*s,yy,z,.38*s,'vegetation',paint=3)
    for i,(x,y) in enumerate(((-100,-300),(1500,-380),(2400,200))):
        rock(c,f'near-island-{i}','island_c',x,y,180,1.8)
    # Deep roots extend behind selected islands. The root is a separate
    # elevation. Its top stays inside the projected body of the island.
    for i in (0,2,3,5,7):
        x,y,k=route[i]
        a,b,_,_=h.bounds(h.SHAPES[k])
        root_kind={'island_a':'pendant_root','island_b':'pendant_root_mauve',
                   'island_c':'pendant_root_jade'}[k]
        foreground(c,f'v21-island-root-{i}',root_kind,x+(a+b)/2,y-45,-35,
                   .82 if i%2 else .72,(.5,0),band='depth-terrain',flip=bool(i%2))
    # Large suspended folded rock is independent of the crossing route.
    foreground(c,'v21-island-near-fold','split_overhang',360,830,175,1.10,(.5,0))
    foreground(c,'v21-island-lower-rib','folded_buttress',1540,-80,210,.90,(.5,0))
    # Suspended mathematical plates can float. Their dark surfaces are not ledges.
    foreground(c,'cantor-near-west','cantor_screen',180,730,220,1.45)
    foreground(c,'cantor-near-east','cantor_screen',1720,770,240,1.4,flip=True)
    foreground(c,'cantor-low-fold','affine_screen',1180,40,175,.95)
    save('math_cantor_archipelago_overview',c,(1200,210,1050),(1000,192),GORGE_PALETTE,(1440,720))
    save('math_cantor_archipelago_crossing',c,(1040,235,580),(1000,192),GORGE_PALETTE)
    return dict(solids=solids.copy(),note='Polygon proposals; upper route requires alternate access or movement ability tuning.')

def affine():
    c=[];sky(c,'ridge');solids.clear()
    route=[(0,0,'affine_a'),(352,64,'affine_b'),(640,128,'affine_a'),(992,192,'affine_b'),(1280,256,'affine_a'),(1632,320,'affine_b'),(1920,384,'affine_a')]
    for i,(x,y,k) in enumerate(route):rock(c,f'cliff-{i}',k,x,y)
    for i,(x,y,k) in enumerate([(320,-192,'island_c'),(672,-128,'island_a'),(960,-64,'island_c'),(1312,0,'island_a'),(1600,64,'island_c')]):rock(c,f'lower-{i}',k,x,y)
    for j,(z,dx,dy,s) in enumerate([(-1500,-240,400,1.3),(-850,220,-350,.8),(130,-150,-550,.9)]):
        for i,(x,y,k) in enumerate(route[::2]):
            xx=x+dx;yy=y+dy;rock(c,f'rear-{j}-{i}',k,xx,yy,z,s)
            mineral(c,f'rock-{j}-{i}','voronoi_a',xx+120*s,yy,z,.32*s,'minerals')
    for i,(x,y) in enumerate(((-150,-250),(1750,-400),(2500,120))):
        rock(c,f'near-cliff-{i}','affine_a',x,y,180,1.7)
    # Sheared, pendent rock extends behind selected solid cliff profiles.
    for i in (0,2,4,6):
        x,y,k=route[i]
        foreground(c,f'v21-affine-root-{i}','pendant_root',x+105,y-85,-46,
                   1.15,(.5,0),band='depth-terrain',flip=bool((i//2)%2))
    # The near folds reach across several terrain levels outside Scout's route.
    foreground(c,'affine-near-west','split_overhang',505,520,210,1.2,(.5,0))
    foreground(c,'affine-near-east','split_overhang',1460,650,240,1.1,(.5,0),flip=True)
    foreground(c,'v21-affine-lower-fold','folded_buttress',740,-165,185,1.0,(.5,0))
    foreground(c,'affine-low-bank','mineral_bank',1200,-20,140,1.05)
    save('math_affine_highlands_overview',c,(1100,150,1050),(1400,256),RIDGE_PALETTE,(1440,720))
    save('math_affine_highlands_overhang',c,(1000,80,620),(1100,192),RIDGE_PALETTE)
    return dict(solids=solids.copy())

if __name__=='__main__':
    doc={'status':'proposal; not runtime collision','coordinates':'world XY, y up','archipelago':island(),'affine':affine()}
    (OUT.parent/'authoring'/'math_highlands_v13_collision.json').write_text(json.dumps(doc,indent=2)+'\n')
