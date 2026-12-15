#!/usr/bin/env python3
"""Review the actual Mallory probability VFX sources without Rust or publication.

No physics: the seed is shown at its authored center, and the split marks
are finite transients. The field and ward are visual lifecycle prototypes.
"""
from pathlib import Path
import argparse
import sys

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--renderer',type=Path,default=ROOT/'tools/ambition_sprite2d_renderer')
    ap.add_argument('--out',type=Path,default=Path('mallory_probability_review.png'))
    ap.add_argument('--form',choices=('malice','heart','both'),default='both')
    ap.add_argument('--kind',choices=('board','travel','held','gather','release','impact','split','field_open','field_loop','field_close','ward_loop','redirect'),default='board')
    ap.add_argument('--tier',type=int,choices=range(1,6),default=5)
    ap.add_argument('--background',default='#1b1523',help='Pillow color or hex')
    ap.add_argument('--zoom',type=int,choices=(1,2,3),default=2)
    ap.add_argument('--speed',type=float,default=1.,help='GIF playback speed (positive)')
    ap.add_argument('--anchors',action='store_true',help='Draw the fixed art origin, not a collision volume')
    args=ap.parse_args()
    if args.speed<=0:ap.error('--speed must be positive')
    if args.kind=='board' and args.out.suffix.lower()!='.png':ap.error('board output must be PNG')
    if args.kind!='board' and args.out.suffix.lower() not in ('.png','.gif'):ap.error('use .png or .gif')
    sys.path.insert(0,str(args.renderer))
    from PIL import Image, ImageDraw, ImageFont, ImageColor
    from ambition_sprite2d_renderer.targets.projectiles import mallory_attractor_seed as shots
    from ambition_sprite2d_renderer.targets.props import mallory_probability_vfx as fx
    bg=ImageColor.getrgb(args.background)
    text='#eee8e6' if sum(bg)<385 else '#292331'
    dim='#b9aebd' if sum(bg)<385 else '#655b6a'
    fonts={k:ImageFont.truetype('DejaVuSans'+('-Bold' if k in (20,24) else '')+'.ttf',k) for k in (13,15,20,24)}
    forms=shots.FORMS if args.form=='both' else (args.form,)
    names={'malice':'MALICE','heart':'HEART OF GOLD'}
    palette={'malice':'#fa8293','heart':'#ffcd65'}
    Z=args.zoom
    cell=144*Z+12; top=84; row_h=144*Z+46
    def info(form,kind,tier):
        module=shots if kind in ('travel','held') else fx
        row=f'{form}_{kind}_tier{tier}' if kind in ('travel','held') else f'mallory_{form}_{kind}'
        _,n,ms=next(r for r in module.ROWS if r[0]==row)
        return module,row,n,ms
    def panel(im,form,kind,tier,i,x,y,label=True):
        module,row,n,ms=info(form,kind,tier)
        sprite=module.render_frame(row,min(i,n-1),n)
        sprite=sprite.resize((sprite.width*Z,sprite.height*Z),Image.Resampling.LANCZOS)
        x0=x+(cell-sprite.width)//2;y0=y+(144*Z-sprite.height)//2
        im.alpha_composite(sprite,(x0,y0));d=ImageDraw.Draw(im)
        if args.anchors:
            xx=x0+round(module.ORIGIN[0]*Z);yy=y0+round(module.ORIGIN[1]*Z)
            d.line((xx-6,yy,xx+6,yy),fill='#71b2c4',width=1);d.line((xx,yy-6,xx,yy+6),fill='#71b2c4',width=1)
        if label:
            title=f'Tier {tier} / {kind}' if kind in ('travel','held') else kind.replace('_',' ').title()
            d.text((x+8,y+144*Z+6),title,font=fonts[15],fill=text)
    def start(w,h,title,subtitle):
        im=Image.new('RGBA',(w,h),(*bg,255));d=ImageDraw.Draw(im)
        d.text((14,9),title,font=fonts[24],fill=text)
        d.text((15,42),subtitle,font=fonts[13],fill=dim)
        return im
    args.out.parent.mkdir(parents=True,exist_ok=True)
    if args.kind=='board':
        # Fixed scale across all effects and tiers: no alpha-bound resizing.
        entries=[('travel',1),('travel',3),('travel',5),('gather',5),('release',5),('impact',5),('split',5),('field_loop',5),('ward_loop',5),('redirect',5)]
        cols=5; groups=(len(entries)+cols-1)//cols
        im=start(cols*cell+24,top+len(forms)*(groups*row_h+26), 'MALLORY / PROBABILITY VFX', 'Procedural art at fixed logical scale. Origins are not hitboxes; mechanics are not simulated.')
        d=ImageDraw.Draw(im)
        for f,form in enumerate(forms):
            y=top+f*(groups*row_h+26)
            d.text((14,y-18),names[form],font=fonts[20],fill=palette[form])
            for j,(kind,tier) in enumerate(entries):
                _,_,n,_=info(form,kind,tier)
                p=.30 if kind in ('impact','release','split','redirect') else .66 if kind=='gather' else .25
                panel(im,form,kind,tier,round((n-1)*p),12+(j%cols)*cell,y+8+(j//cols)*row_h)
        im.convert('RGB').save(args.out)
    else:
        module,row,n,ms=info(forms[0],args.kind,args.tier)
        def frame(i):
            im=start(len(forms)*cell+24,top+row_h+8,'MALLORY / '+args.kind.replace('_',' ').upper(),f'Frame {i+1}/{n} | authored cadence {ms} ms | art only')
            d=ImageDraw.Draw(im)
            for j,form in enumerate(forms):
                x=12+j*cell
                d.text((x+8,top-18),names[form],font=fonts[20],fill=palette[form])
                panel(im,form,args.kind,args.tier,i,x,top+8)
            return im.convert('RGB')
        if args.out.suffix.lower()=='.gif':
            frames=[frame(i) for i in range(n)]
            frames[0].save(args.out,save_all=True,append_images=frames[1:],duration=max(10,round(ms/args.speed)),loop=0,disposal=2,optimize=True)
        else:frame(round((n-1)*.3)).save(args.out)
    print(args.out)

if __name__=='__main__':main()
