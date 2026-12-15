"""V6 concept for the inhabited foundations and sky below Math Town.

A shared local coordinate system links the four cameras. These are editable
scenery studies, not LDtk room edits or a runtime toroidal topology.
"""
from build_math_town_studies import card, distant, foreground, save, tile_wall

SURFACE = ((0, 1010, 0), (1010, 2020, 96), (2020, 2960, 192))
VAULT_FLOOR = -328
SKY_FLOOR = -700
SHAFT = (1430, 1530)


def at_top(cards, id, target, x, y, z, scale=1, band='foundation', paint=0):
    # Most new modules have 16 logical units of transparent top padding.
    card(cards,id,target,x,y+16*scale,z,scale,band,(.5,0),paint=paint)


def bridge(cards,id,x,y,z,scale=1,band='proposed-deck'):
    at_top(cards,id,'sky_bridge',x,y,z,scale,band)


def lower_math_sky(cards):
    # Local study only: no assumed period or seam position. The final field
    # should use the same world-periodic placements as the town backdrop.
    fields=(
        (-3200,.67,((-1300,-740,'rose',2.4),(-300,-1550,'torus',2.8),(700,-1080,'roots',2.4),
                    (1100,-1900,'lattice',2.5),(2450,-650,'mobius',2.5),(3800,-1640,'icosahedron',2.8),
                    (4600,-2450,'trefoil',2.7),(5100,-970,'petersen',2.4),(2450,-2550,'infinity',2.9),
                    (400,-2640,'sigma',2.2),(5200,-2900,'rose',2.5))),
        (-1350,.87,((-250,-760,'trefoil',1.4),(430,-1390,'icosahedron',1.25),(1120,-820,'mobius',1.35),
                    (1670,-1510,'petersen',1.25),(2290,-1050,'roots',1.15),(3120,-710,'torus',1.5),
                    (3700,-1200,'rose',1.15),(4400,-1750,'lattice',1.35),(900,-2210,'infinity',1.45),
                    (2100,-2320,'torus',1.65),(3200,-2000,'mobius',1.35),(3850,-2600,'integral',1.1))),
        (-470,.93,((250,-550,'integral',.7),(800,-1080,'rose',.9),(1450,-1120,'torus',1.05),
                   (1900,-790,'sigma',.68),(3010,-1100,'icosahedron',.9),(3450,-1570,'trefoil',.95),
                   (1980,-1810,'lattice',1.05),(2900,-1760,'infinity',.8),(3500,-2200,'petersen',1.1),
                   (2450,-2590,'rose',.85))),
        # Near forms are on independent Z planes and kept outside the
        # central route; they are scenic, never collision platforms.
        (150,.83,((35,-850,'mobius',.85),(1260,-1540,'roots',.85),(3550,-1060,'integral',.65),
                  (1870,-2170,'icosahedron',.9),(3350,-2420,'sigma',.85),
                  (1740,-1270,'mobius',1.1),(1490,-2490,'rose',1.4),(3670,-1940,'torus',1.25))),
    )
    for j,(z,opacity,items) in enumerate(fields):
        for i,(x,y,kind,scale) in enumerate(items):
            card(cards,f'lower-math-{j}-{i}','float_'+kind,x,y,z,scale,
                 'math-sky-near' if z>0 else 'math-sky-far' if j==0 else 'math-sky-mid',
                 (.5,.5),opacity=opacity)


def low_sky(cards):
    lower_math_sky(cards)
    # Sparse floating terraces at multiple depths. The lower sky is open;
    # this is not an upside-down world or a drawing of a donut.
    for i,(x,y,z,s) in enumerate(((-520,-980,-1250,.9),(2450,-980,-1050,1.0),(3650,-1380,-1800,1.3))):
        bridge(cards,f'far-sky-deck-{i}',x,y,z,s,'sky-district')
        at_top(cards,f'far-sky-pier-{i}','hanging_pier',x,y-95*s,z,s*.8,'sky-district',-1)
        card(cards,f'far-sky-building-{i}',('civic_b','skyline_a','civic_a')[i],x,y-16*s,z,s*.8,'sky-district',paint=2)
    for i,(x,y,z,s) in enumerate(((-400,-590,-2200,2.0),(1350,-1080,-1800,2.2),(2600,-1350,-2700,2.5),(3400,-670,-2100,1.8))):
        card(cards,f'lower-cloud-{i}',f'cloud_{"ab"[i%2]}',x,y,z,s,'lower-sky',opacity=.85)
    for i,(x,y,z,s) in enumerate(((620,-940,-1100,1.05),(2220,-790,-1450,1.3))):
        card(cards,f'lower-polytope-{i}','sky_polytope',x,y,z,s,'lower-sky',opacity=.8)


def main():
    cards=[];distant(cards,base=100);low_sky(cards)
    # Upper terrace deck: only the shallow top and stepped extension are
    # solid here. The vault bays below are transparent apertures.
    for i,(a,b,y) in enumerate(SURFACE):
        tile_wall(cards,f'surface-{i}',a,y,b-a,y+12,0,'proposed-deck',paint=3)
    for name,x,y in (('cafe',520,0),('office',1500,96),('observatory',2530,192)):
        card(cards,name,'scale_'+name,x,y-16,0,1,'proposed-building',paint=4)
    for i,(x,y) in enumerate(((90,0),(950,0),(1950,96),(2900,192))):
        card(cards,f'upper-tree-{i}','fractal_tree',x,y-16,-48,.85,'rear-gardens',paint=3)
    # A shared floor datum throughout the foundation corridor. Alternating
    # enclosed bays, rear windows, and an open loggia admit sky and light.
    for i in range(5):
        x=296+592*i
        if i!=2:
            at_top(cards,f'vault-back-{i}','vault_back_open' if i in (1,4) else 'vault_back',x,-20,-70,1,'vault-interior')
            card(cards,f'proposed-door-{i}','vault_door',x,VAULT_FLOOR-16,-55,1,'proposed-doors',paint=5)
        else:
            # An open bay contains the vertical connection to the lower deck.
            card(cards,'loggia-tree','fractal_tree',x-170,VAULT_FLOOR-16,-70,.78,'vault-interior',paint=2)
        at_top(cards,f'vault-shell-{i}','vault_bay',x,-10,18,1,'vault-shell',10)
    # Floor break is deliberate: a shaft leads down to the suspended gallery.
    for i,(a,b) in enumerate(((0,SHAFT[0]),(SHAFT[1],2960))):
        tile_wall(cards,f'vault-floor-{i}',a,VAULT_FLOOR,b-a,38,0,'proposed-deck',paint=4)
    for i,x in enumerate((296,888,2072,2664)):
        at_top(cards,f'underside-pier-{i}','hanging_pier',x,VAULT_FLOOR-38,-24,1.1,'underside')
    at_top(cards,'gallery-shaft','shaft_ladder',1480,VAULT_FLOOR,0,1,'proposed-traversal',12)
    for i,x in enumerate((1100,1732,2364)):
        bridge(cards,f'lower-bridge-{i}',x,SKY_FLOOR,0)
        # Railings at the rear edge of the walking plane, not in front of Scout.
        card(cards,f'lower-rail-{i}','balustrade',x,SKY_FLOOR-14,-35,1.28,'gallery-rail',paint=2)
    for i,x in enumerate((1050,2220)):
        card(cards,f'lower-tree-{i}','fractal_tree',x,SKY_FLOOR-16,-40,.66,'gallery-planting',paint=4)
    # Sparse near cards below the walk lines. Do not fill the vault openings
    # with a continuous hedge. The lower bridge remains visibly open to sky.
    for i,x in enumerate((280,840,2050,2650)):
        card(cards,f'upper-planting-{i}','flower_hedge',x,(-10 if i<2 else 86 if i==2 else 182)-42,70,.6,'foreground',paint=1)
    # The near foundation has its own support rather than a floating
    # decorative platform. Keep the main gallery walk line unobstructed.
    at_top(cards,'near-pier','hanging_pier',2670,VAULT_FLOOR-38,100,1.08,'foreground',2)
    # A longer descent starts beyond the gallery, with separated platforms.
    # These are local scenery/route studies, not a commitment to seam length.
    for i,(x,y) in enumerate(((2730,-940),(2400,-1180),(2860,-1420))):
        bridge(cards,f'descent-deck-{i}',x,y,0,.78,'proposed-deck')
        card(cards,f'descent-rail-{i}','balustrade',x,y-14,-35,.95,'gallery-rail',paint=2)
        if i!=1:
            at_top(cards,f'descent-support-{i}','hanging_pier',x,y-95,-15,.65,'underside')
    for i,(x,y,z) in enumerate(((1450,-1230,-950),(3300,-1550,-1350),(1950,-1810,-2200))):
        card(cards,f'descent-cloud-{i}','cloud_b',x,y,z,2.2,'lower-sky',opacity=.9)
    card(cards,'descent-locus','locus',3200,-1120,-900,1.7,'lower-sky',opacity=.85)
    # Near cloud wisps frame the descent without covering its landing decks.
    for i,(x,y,s) in enumerate(((640,-1040,1.25),(3330,-1310,1.05),(1900,-1650,1.45))):
        card(cards,f'near-cloud-{i}','cloud_a',x,y,145,s,'foreground',opacity=.58)
    save('math_town_undercroft_overview',cards,(1470,-75,1750),(1170,VAULT_FLOOR))
    save('math_town_undercroft_corridor',cards,(890,-145,630),(790,VAULT_FLOOR))
    save('math_town_undercroft_shaft',cards,(1480,-430,790),(1370,VAULT_FLOOR))
    save('math_town_lower_sky_gallery',cards,(2000,-665,700),(1920,SKY_FLOOR))
    save('math_town_undercroft_surface',cards,(520,125,800),(440,0))
    save('math_town_sky_descent',cards,(2610,-1100,960),(2660,-940))
    # Extra camera studies of the open sky, not additional route geometry.
    save('math_town_deep_sky',cards,(2600,-2110,1250),(2600,-2020))
    save('math_town_upper_sky',cards,(1500,1040,1200),(1500,1000))


if __name__=='__main__':main()
