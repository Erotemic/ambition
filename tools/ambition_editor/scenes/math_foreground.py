"""Place static near and intermediate Math Dimension scenery cards."""
from build_math_town_studies import card

def foreground(cards, id, kind, x, y, z, scale=1, anchor=(0,0),
               band='foreground-rock', **kwargs):
    card(cards,id,'math_foreground_'+kind,x,y,z,scale,band,anchor,
         'math_foreground_layers',**kwargs)
