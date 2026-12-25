"""Build the V12 mountain views and proposed collision from one source.

Coordinates are world units, X right and Y up. The collision proposal is
not an LDtk room. The rear and near layers do not take part in collision.
"""
import json
from math_foreground import foreground
from math import sqrt

from build_math_town_studies import card, OUT
from build_math_biome_studies import bank, tile, rooted as plant
from build_math_landscape_studies import land, rooted as mineral, save
from ambition_sprite2d_renderer.targets.props import math_mountain_layers as m

MODULE='math_mountain_layers'
RIDGE_PALETTE=(['#719dbd','#e2e5dc'],'#d0e0df',3100,.70)
GORGE_PALETTE=(['#7796b9','#e4dce1'],'#d5d6e2',2700,.66)


def mountain(c,id,kind,x,y,z,s=1,band='mountains',anchor=(.5,1),**kw):
    card(c,id,'math_mountain_'+kind,x,y,z,s,band,anchor,MODULE,**kw)


def terrain(c,id,kind,dx=0,dy=0,z=0,scale=1,band='play-terrain',**kw):
    a,b,t,d=m.bounds(m.TERRAIN[kind]);s=m.SCALE*scale;pad=m.PAD*s
    mountain(c,id,kind,dx+a*scale-pad,dy+t*scale+pad,z,s,band,(0,0),**kw)


def flat_bank(c,id,kind,x0,x1,y,z,scale=1,band='play-terrain'):
    # Each tile has the same solid body, 384 by 192 units before scaling.
    w,h=m.ART['math_mountain_'+kind].size;s=m.SCALE*scale;pad=m.PAD*s
    x=x0;i=0
    while x<x1:
        width=min(384*scale,x1-x)
        mountain(c,f'{id}-{i}',kind,x-pad,y+pad,z,s,band,(0,0),
                 clip_rect=[m.PAD/w,m.PAD/h,(m.PAD+width/s)/w,(h-m.PAD)/h]);x+=width;i+=1


def sky(c,mode):
    # Abstract forms float at multiple heights, independent of terrain.
    for i,(x,y,z,k,s) in enumerate(((-900,1450,-2700,'torus',2.6),(120,750,-1600,'mobius',1.2),
            (820,1800,-2800,'roots',2.1),(1550,1520,-1500,'icosahedron',1.65),
            (2350,2050,-2900,'trefoil',2.7),(3100,1480,-1850,'infinity',1.6),
            (3950,1750,-2400,'lattice',2.1),(4800,1000,-1300,'rose',1.2))):
        card(c,f'sky-{i}','float_'+k,x,y,z,s,'math-sky',(.5,.5),opacity=.83)
    for i,(x,y,z,k,s) in enumerate(((450,1150,-2600,'eigenspace',2.4),(2650,1800,-3200,'subspace_planes',2.8),
                                   (3800,950,-1200,'vector_field',1.5))):
        land(c,f'linear-{i}',k,x,y,z,s,'math-sky',(.5,.5),opacity=.73)
    for i,(x,y,z,s) in enumerate(((1050,1380,-1100,.9),(2850,1850,-2100,1.6),(-650,850,-1800,1.1))):
        mountain(c,f'pascal-{i}','pascal_crystal',x,y,z,s,'math-sky',(.5,.5),opacity=.83)
    for i,x in enumerate(range(-2100,6500,1250)):
        card(c,f'cloud-{i}','cloud_'+('ab'[i%2]),x,1350+(i%3)*230,-3500,2.8,'clouds',opacity=.72)
    # Broad, continuous support at the same depth as the function ranges.
    for j,(z,y,s,step) in enumerate(((-2800,-240,3.5,2300),(-1450,-210,2.65,1700))):
        bank(c,f'far-ground-{j}','woods',y,z,-4000,8500)
        for i,x in enumerate(range(-2800,7300,step)):
            mountain(c,f'far-{j}-{i}',f'far_{(i+j)%2}',x,y-m.PAD*s-1,z,s,'far-mountains')
    if mode=='gorge':
        # A rear range visible through the open ravine. It is not a wall.
        bank(c,'gorge-far-ground','woods',-100,-800,-1500,3400)
        for i,x in enumerate((-300,900,2100)):
            mineral(c,f'gorge-far-rock-{i}','fourier_range' if i%2 else 'gaussian_range',x,-100,-800,1.75,'rear-mountains')


def ridge():
    c=[];sky(c,'ridge')
    # A second, smaller mountain chain at a distinct world depth. Place
    # trees on its actual sampled surface, not at a shared arbitrary Y.
    for tier,(z,dx,dy,s) in enumerate(((-650,-960,-190,.82),(-330,1300,-135,.68))):
        for i in range(len(m.RIDGE_CHUNKS)):
            terrain(c,f'rear-{tier}-{i}',f'ridge_{i:02}',dx,dy,z,s,'rear-mountains')
        for i,index in enumerate((5,17,19,37,39,53,54,68,70,76)):
            a,b,y,_=m.RIDGE[index];x=dx+(a+b)/2*s;y=dy+y*s
            kind=('tree_a','tree_b','pythagoras_tree')[i%3]
            plant(c,f'rear-tree-{tier}-{i}',kind,x,y,z,.42 if tier==0 else .35,'rear-vegetation',paint=3)
    for i in range(len(m.RIDGE_CHUNKS)):
        terrain(c,f'ridge-{i}',f'ridge_{i:02}')
    end=m.RIDGE[-1][1]
    flat_bank(c,'west-approach','ridge_approach',-384,0,0,0)
    flat_bank(c,'east-approach','ridge_approach',end,end+384,0,0)
    # A deeper frontal cutaway extends below the proposed collision bounds.
    # This is visual rock only; the room boundary is still BOTTOM.
    for j in range(3):
        flat_bank(c,f'ridge-deep-{j}','ridge_approach',-384,end+384,m.BOTTOM-192*j,-12,band='deep-cutaway')
    # A close bank is lower than the route. Keep it away from the summit
    # path and put all ordinary vegetation on its own visible top.
    for i,(a,b,y) in enumerate(((-400,550,-85),(3450,4300,-90))):
        flat_bank(c,f'near-bank-{i}','ridge_approach',a,b,y,110,band='foreground-terrain')
        for j,x in enumerate(range(a+80,b-60,160)):
            plant(c,f'near-fern-{i}-{j}','fern_'+('ab'[j%2]),x,y,110,.44,'foreground',paint=3)
    # Grounded formations behind the main surface, on a separate terrace.
    for i,index in enumerate((17,19,37,39,53,54,68,70)):
        a,b,y,_=m.RIDGE[index];x=(a+b)/2
        # The little rear terrace has its own support face and is not a
        # playable shelf. Its top is just above the corresponding ridge.
        flat_bank(c,f'ledge-bank-{i}','ridge_approach',x-72,x+72,y-12,-75,band='rear-terraces')
        if i in (2,3,4,5):
            mineral(c,f'ledge-crystal-{i}','voronoi_'+('ab'[i%2]),x,y-12,-75,.32,'rear-minerals',paint=3)
        else:
            plant(c,f'ledge-fern-{i}','fern_'+('ab'[i%2]),x,y-12,-75,.42,'rear-vegetation',paint=3)
    # The saddle has an upper rock deck and a lower passage. Only the
    # upper deck is solid at the player depth. Its support is a rear card.
    terrain(c,'saddle-bridge-support','ridge_bridge_support',z=-48,band='rear-terraces')
    terrain(c,'saddle-bridge','ridge_bridge')
    # The near ridges have tall asymmetric feet. Their crests stay below
    # the route at the study camera positions.
    for i,(x,y,s,k) in enumerate(((340,320,1.4,'folded_buttress'),
                                   (1280,710,1.25,'cantor_buttress'),
                                   (1610,980,1.0,'folded_buttress'),
                                   (2520,790,1.1,'folded_buttress'),
                                   (3450,320,1.24,'cantor_buttress'))):
        foreground(c,f'v21-ridge-foot-{i}',k,x,y,190,s,(.5,0),
                   band='foreground-terrain',flip=bool(i%2))
    for i,(x,y,s) in enumerate(((590,740,1.3),(1390,1230,1.35),
                                 (2150,1330,1.35),(3000,830,1.2))):
        foreground(c,f'v21-ridge-rear-{i}','folded_buttress',x,y,-175,s,(.5,0),
                   band='rear-mountains',flip=bool(i%2))
    def feet(index):
        a,b,t,_=m.RIDGE[index]
        return ((a+b)/2,t)
    save('math_takagi_mountains_overview',c,(end/2,555,1800),feet(37),RIDGE_PALETTE,(1600,620))
    save('math_takagi_mountains_ascent',c,(830,570,650),feet(18),RIDGE_PALETTE)
    save('math_takagi_mountains_summit',c,(1850,1140,700),feet(38),RIDGE_PALETTE)
    save('math_takagi_mountains_saddle',c,(2290,1020,650),feet(47),RIDGE_PALETTE)
    save('math_takagi_mountains_bridge_upper',c,(2290,1020,530),(2296,1120),RIDGE_PALETTE)
    save('math_takagi_mountains_bridge_lower',c,(2290,1000,530),feet(47),RIDGE_PALETTE)


def gorge():
    c=[];sky(c,'gorge')
    # Tunnel rear walls are scenery. The actual passage is the empty
    # interval from Y=0 to Y=144 in the solid profile.
    for i,(a,b) in enumerate(((0,704),(1056,1824))):
        tile(c,f'tunnel-back-{i}','cave_mine',a-16,b+16,m.TUNNEL_CEILING+32,-65,'tunnel-interior',m.TUNNEL_CEILING+64)
    flat_bank(c,'gorge-floor','gorge_floor',m.GORGE_FLOOR[0],m.GORGE_FLOOR[1],0,0)
    for j in range(2):
        flat_bank(c,f'gorge-deep-{j}','gorge_floor',m.GORGE_FLOOR[0],m.GORGE_FLOOR[1],m.BOTTOM-192*j,-12,band='deep-cutaway')
    terrain(c,'left-wall','gorge_left');terrain(c,'right-wall','gorge_right')
    for name,rects in m.GORGE_MASSES.items():
        a,b,t,d=m.bounds(rects)
        mountain(c,'climb-'+name,'gorge_mass_'+name,a-m.PAD*m.SCALE,
                 t+m.PAD*m.SCALE,0,m.SCALE,'play-terrain',(0,0),paint=2)
    # Behind each rim, the second profile is a distinct depth layer.
    # Its plants use the exact heights of that profile. The offset makes
    # the shoulders visible beyond the playable wall, without hiding jumps.
    for j,(kind,rects,dx,dy) in enumerate((('gorge_left',m.LEFT_WALL,-230,-100),
                                            ('gorge_right',m.RIGHT_WALL,260,-100))):
        terrain(c,f'rear-shoulder-{j}',kind,dx,dy,-250,1,'rear-mountains')
        # The rear wall also has a supporting lower rock face at its depth.
        a,b,t,d=m.bounds(rects)
        flat_bank(c,f'rear-shoulder-base-{j}','gorge_floor',a+dx,b+dx,d+dy,-250,band='rear-terrain')
        for i,(a,b,y,_) in enumerate(rects):
            if i%2:continue
            x=(a+b)/2+dx
            if i%4==2:
                mineral(c,f'rim-rock-{j}-{i}','voronoi_a',x,y+dy,-250,.42,'rear-minerals',paint=3)
            else:
                plant(c,f'rim-tree-{j}-{i}','pythagoras_tree',x,y+dy,-250,.42,'rear-vegetation',paint=3)
    # A few rooted plants on the actual rim, behind the player plane.
    for j,(a,b,y) in enumerate(((512,704,1088),(1056,1360,1088))):
        flat_bank(c,f'rim-bank-{j}','gorge_floor',a,b,y-16,-70,band='rear-terraces')
        plant(c,f'rim-fern-{j}','fern_'+('ab'[j]),(a+b)/2,y-16,-70,.45,'rear-vegetation',paint=3)
    # At the gorge bottom, foliage is at a lower near depth, clear of the
    # tunnel mouths and the first jump. No actor is painted into the art.
    flat_bank(c,'gorge-near-bank','gorge_floor',735,1025,-80,105,band='foreground-terrain')
    for i,x in enumerate((790,960)):
        plant(c,f'gorge-near-fern-{i}','fern_'+('ab'[i%2]),x,-80,105,.38,'foreground',paint=3)
    # Near-plane tunnel rock hides the proposed seam in the passage.
    # This is an art study. No loading zone or solid is added.
    foreground(c,'west-tunnel-curtain','tunnel_screen',130,360,160,.90,
               band='transition-occluder')
    foreground(c,'west-tunnel-crown','crown',-50,400,160,1.0)
    foreground(c,'tunnel-low-bank','mineral_bank',560,45,145,.85)
    foreground(c,'east-tunnel-curtain','tunnel_screen',1450,360,160,.95,
               band='transition-occluder',flip=True)
    # Folded rock near each wall extends past several of the solid shelves.
    # Keep the central gap and the floor-level mask as separate features.
    foreground(c,'gorge-near-west','folded_buttress',390,1000,170,1.33,(.5,0))
    foreground(c,'gorge-near-east','folded_buttress',1370,1130,190,1.28,(.5,0),flip=True)
    foreground(c,'v21-gorge-left-rib','cantor_buttress',430,1040,-85,1.45,(.5,0),
               band='rear-mountains')
    foreground(c,'v21-gorge-right-rib','cantor_buttress',1420,1250,-85,1.52,(.5,0),
               band='rear-mountains',flip=True)
    foreground(c,'v21-gorge-west-crown','split_overhang',100,1260,185,1.10,(.5,0))
    foreground(c,'v21-gorge-east-crown','split_overhang',1910,1420,185,1.15,(.5,0),flip=True)
    # The same world-space cards remain fixed in all three camera positions.
    for label,x in (('approach',40),('covered',240),('emerge',440)):
        save(f'math_cantor_tunnel_mask_{label}',c,(x,95,460),(x,0),GORGE_PALETTE)
    save('math_cantor_gorge_overview',c,(912,560,1380),(812,560),GORGE_PALETTE,(1440,810))
    save('math_cantor_gorge_tunnel',c,(460,135,460),(440,0),GORGE_PALETTE)
    save('math_cantor_gorge_climb',c,(880,570,650),(812,560),GORGE_PALETTE)
    save('math_cantor_gorge_split',c,(880,610,530),(980,560),GORGE_PALETTE)
    save('math_cantor_gorge_foot',c,(880,200,530),(860,96),GORGE_PALETTE)
    save('math_cantor_gorge_rim',c,(920,1050,650),(1190,1088),GORGE_PALETTE)


def collision_proposal():
    # Rectangles are explicit collision inputs, not a pixel trace. The
    # movement calculation is a first-order estimate, not a simulation.
    end=m.RIDGE[-1][1]
    ridge=[(-384,0,0,m.BOTTOM),*m.RIDGE,(end,end+384,0,m.BOTTOM),*m.RIDGE_BRIDGE]
    gorge=[m.GORGE_FLOOR,*m.LEFT_WALL,*m.RIGHT_WALL,*m.LEDGES]
    for rect in (*ridge,*gorge):
        a,b,t,d=rect
        assert a<b and d<t and all(v%m.GRID==0 for v in rect),rect
    rise=max(abs(a-b) for a,b in zip(m.HEIGHTS,m.HEIGHTS[1:]))
    # A landing is the highest continuous part of one mass.
    def landing(name):
        rects=m.GORGE_MASSES[name]
        top=max(t for _,_,t,_ in rects)
        high=[r for r in rects if r[2]==top]
        return (min(r[0] for r in high),max(r[1] for r in high),top,min(r[3] for r in high))
    routes={}
    gravity,jump,speed=2250,630,270
    apex=jump**2/(2*gravity)
    for name,ids in m.GORGE_ROUTES.items():
        rim=m.LEFT_WALL[-1] if name=='west_branch' else m.RIGHT_WALL[0]
        walk=[(944,1056,0,m.BOTTOM),m.GORGE_MASSES['foot'][-1],
              *(landing(k) for k in ids),rim]
        steps=[]
        for a,b in zip(walk,walk[1:]):
            rise_y=b[2]-a[2]
            gap=max(b[0]-a[1],a[0]-b[1],0)
            assert 0<=rise_y<=64,(name,a,b)
            reach=speed*(jump+sqrt(jump**2-2*gravity*rise_y))/gravity
            assert gap<=reach,(name,a,b,gap,reach)
            steps.append(dict(rise=rise_y,edge_gap=gap,reach=round(reach,2)))
        routes[name]=dict(masses=list(ids),landings=walk,jumps=steps)
    clearance=min(d-y for a,b,t,d in m.RIDGE_BRIDGE for u,v,y,_ in m.RIDGE
                  if a<v and b>u)
    assert clearance>=64,clearance
    doc=dict(version=2,units='world units, X right, Y up',grid=m.GRID,
             rectangle_order=['left','right','top','bottom'],status='proposal; not runtime collision',
             takagi=dict(solids=ridge,walkable_ridge=m.RIDGE,max_rise=rise,summit=max(m.HEIGHTS),
                         upper_bridge=m.RIDGE_BRIDGE,minimum_lower_clearance=clearance),
             cantor=dict(solids=gorge,masses=m.GORGE_MASSES,routes=routes,
                         entrance_paths=dict(west=[(704,752,0,m.BOTTOM),m.GORGE_MASSES['foot'][0],landing('foot')],
                                             east=[(944,1056,0,m.BOTTOM),m.GORGE_MASSES['foot'][-1],landing('foot')]),
                         ordered_climb=routes['west_branch']['landings'],
                         exit_surface=m.RIGHT_WALL[0],exit_surfaces=[m.LEFT_WALL[-1],m.RIGHT_WALL[0]],
                         tunnel_clearance=m.TUNNEL_CEILING,
                         max_rise=max(j['rise'] for r in routes.values() for j in r['jumps']),
                         max_edge_gap=max(j['edge_gap'] for r in routes.values() for j in r['jumps'])),
             movement_estimate=dict(default_jump_apex=apex,
                 caveat='The jump check uses only rise and edge gap. It does not check actor extent, acceleration, collisions, overhead clearance, or runtime movement.'))
    (OUT.parent/'authoring'/'math_mountains_v12_collision.json').write_text(json.dumps(doc,indent=2)+'\n')


if __name__=='__main__':
    ridge();gorge();collision_proposal()
