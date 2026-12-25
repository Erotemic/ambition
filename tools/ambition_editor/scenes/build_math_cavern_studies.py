"""Asymmetric cavern study; polygons are proposed solids, not runtime collision."""
import json
from build_math_mountain_studies import card, save, flat_bank, OUT
from build_math_landscape_studies import land
from math_foreground import foreground
from ambition_sprite2d_renderer.targets.props import math_highland_layers as art
PALETTE=(['#172737','#344355'],'#354658',1100,.76)

def build():
    c=[]; polygons=[]
    def form(id,k,x,y,z=0,s=1,band='play-terrain',solid=True,opacity=1):
        shape=art.CHAMBERS[k];a,b,t,d=art.bounds(shape); scale=art.SCALE*s; pad=art.PAD*scale
        card(c,id,'math_highland_'+k,x+a*s-pad,y+t*s+pad,z,scale,band,(0,0),'math_highland_layers',opacity=opacity)
        if solid: polygons.append([[x+u*s,y+v*s] for u,v in shape])
    # One continuous rear elevation, no repeated floor tiles or seams.
    card(c,'continuous-rock','math_highland_cavern_back',-1900,1700,-380,3.8,'deep-rock',(0,0),'math_highland_layers')
    # Broad lower basin, rising eastern branch, and offset upper chamber.
    for id,k,x,y,s in [('west-basin','basin',-1152,-240,1),('east-ramp','ramp',-384,-176,1),('east-basin','basin',128,-48,1),('upper-basin','basin',-640,480,1),('upper-east','ramp',128,544,1),('west-roof','arch_roof',-1152,320,1),('east-roof','arch_roof',128,1104,1),('upper-roof','arch_roof',-640,1120,1),('west-wall','wall',-1344,320,1),('east-wall','wall',896,432,1)]:
        form(id,k,x,y,s=s)
    for i,(x,y) in enumerate(((720,128),(480,208),(240,288),(0,368),(-240,416),(-920,64),(-760,144),(-600,224),(-440,304))):
        form(f'spur-{i}','spur',x,y,s=.75)
    # Mineral bases are placed on the actual local terrain profile.
    for i,(x,y) in enumerate(((-960,-272),(-660,-240),(280,-80),(660,-48),(-440,448),(520,672))):
        card(c,f'crystal-{i}','math_highland_'+('cubic','octahedral')[i%2],x,y-17*.85,-2,.85,'rear-minerals',(.5,1),'math_highland_layers')
    # Attach the upper vault to a continuous ceiling mass; no floating roof.
    form('ceiling-cap','arch_roof',-640,1360,s=1,band='play-terrain')
    form('ceiling-cap-east','arch_roof',128,1360,s=1,band='play-terrain')
    for i,(x,y,s) in enumerate(((-1500,700,1.4),(1000,850,1.4),(-1200,-320,1.1))):
        form(f'near-{i}','wall',x,y,100,s,'foreground-rock',False,.85)
    # Intermediate geology and opaque near-plane transition masks.
    for i,(x,y) in enumerate(((-1450,1050),(650,1100),(-350,550))):
        card(c,f'mid-rib-{i}','math_highland_near_pillar',x,y,-160,2.1,'mid-rock',(0,0),'math_highland_layers',opacity=.65)
    for i,(k,x,y,z,scale) in enumerate((('near_pillar',-1450,480,125,2.0),('near_pillar',1050,750,125,2.0),('near_crystals',-1050,-235,95,1.25),('near_crystals',350,-260,95,1.5),('near_vault',-950,570,115,1.4),('near_vault',500,1120,115,1.5))):
        card(c,f'v18-near-{i}','math_highland_'+k,x,y,z,scale,'transition-occluder' if k=='near_pillar' else 'foreground-rock',(0,0),'math_highland_layers')
    # A deep arch frames the lower gallery and a second arch frames the
    # shaft. The dark aperture is open to the back wall. These are rear cards.
    foreground(c,'v21-rear-gallery-arch','fault_arch',-740,520,-95,1.38,(.5,0),
               band='mid-rock')
    foreground(c,'v21-rear-shaft-arch','fault_arch',510,1090,-95,1.35,(.5,0),
               band='mid-rock',flip=True)
    foreground(c,'v21-rear-shaft-rib','folded_buttress',150,820,-62,1.08,(.5,0),
               band='mid-rock')
    # Rear faults give the chamber a second enclosing surface.
    for i,(x,y,s) in enumerate(((-1560,800,2.4),(-470,700,2.2),(120,1100,3.1),(940,1350,3.5))):
        foreground(c,f'rear-fault-{i}','fault_screen',x,y,-115,s,
                   band='mid-rock',opacity=.50,flip=bool(i%2))
    # Each bank includes its own support rock. Keep the center of the route clear.
    foreground(c,'gallery-left-bank','mineral_bank',-1390,-95,150,1.00)
    foreground(c,'gallery-right-bank','mineral_bank',-450,-80,165,.95)
    foreground(c,'gallery-hanging-crown','split_overhang',-1180,460,165,1.05,(.5,0))
    foreground(c,'shaft-hanging-crown','split_overhang',720,1150,175,1.15,(.5,0),flip=True)
    foreground(c,'v21-gallery-near-arch','fault_arch',-1020,565,215,1.30,(.5,0))
    foreground(c,'v21-shaft-foot','folded_buttress',900,80,205,1.35,(.5,0))
    foreground(c,'shaft-right-fault','fault_screen',1100,780,185,1.35,
               band='transition-occluder',flip=True)
    foreground(c,'shaft-left-bank','mineral_bank',-150,170,140,.72)
    save('math_recursive_cavern_overview',c,(-160,360,1600),(-900,-272),PALETTE)
    save('math_recursive_cavern_gallery',c,(-760,-30,540),(-900,-272),PALETTE)
    save('math_recursive_cavern_shaft',c,(400,350,650),(520,208),PALETTE)
    (OUT.parent/'authoring'/'math_cavern_v14_collision.json').write_text(json.dumps(dict(status='proposal only',coordinate_order=['x','y'],solids=polygons),indent=2)+'\n')
if __name__=='__main__': build()
