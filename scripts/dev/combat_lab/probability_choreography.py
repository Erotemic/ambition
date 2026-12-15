#!/usr/bin/env python3
"""Review actual Mallory rig poses together with the probability art.

Event storyboard, NOT a simulation. The hand origins come from the evaluated
rig; the flight, branch, interception and field event times are staged.
"""
from __future__ import annotations
import argparse
from functools import lru_cache
from importlib import import_module
import math
from pathlib import Path
import sys
import tempfile

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--renderer',type=Path,default=ROOT/'tools/ambition_sprite2d_renderer')
    ap.add_argument('--out-dir',type=Path,default=Path('mallory-technique-review'))
    ap.add_argument('--form',choices=('malice','heart','both'),default='both')
    ap.add_argument('--kind',choices=('seed','split','ward','field','all'),default='all')
    ap.add_argument('--tier',type=int,choices=range(1,6),default=5)
    ap.add_argument('--hold-ms',type=int,default=550)
    ap.add_argument('--left',action='store_true')
    ap.add_argument('--no-aura',action='store_true')
    ap.add_argument('--miss',action='store_true',help='Ward: probe bypasses the staged window; no redirect')
    ap.add_argument('--background',default='#1b1523')
    ap.add_argument('--fps',type=int,choices=(8,10,12,15,20,24,30),default=12)
    ap.add_argument('--speed',type=float,default=.75)
    ap.add_argument('--board-only',action='store_true')
    args=ap.parse_args()
    if not 0<=args.hold_ms<=800:ap.error('hold must be 0..800 ms')
    if args.speed<=0:ap.error('speed must be positive')
    if args.kind=='split' and args.tier<4:ap.error('proposed branch is tier 4/5 only')
    sys.path.insert(0,str(args.renderer))
    from PIL import Image,ImageColor,ImageDraw,ImageFont,ImageOps
    from ambition_sprite2d_renderer.authoring.rigdoc import RigDocument
    from ambition_sprite2d_renderer.authoring.fx_motion import Effect
    from ambition_sprite2d_renderer.targets.characters import _mallory_probability_motion as motion
    from ambition_sprite2d_renderer.targets.projectiles import mallory_attractor_seed as shots
    from ambition_sprite2d_renderer.targets.props import mallory_probability_vfx as fx

    forms=('malice','heart') if args.form=='both' else (args.form,)
    kinds=('seed','split','ward','field') if args.kind=='all' else (args.kind,)
    kinds=tuple(k for k in kinds if k!='split' or args.tier>=4)
    names={'malice':'MALICE','heart':'HEART OF GOLD'}
    colors={'malice':'#ff8195','heart':'#ffce70'}
    bg=ImageColor.getrgb(args.background);light=sum(bg)>385
    text='#292230' if light else '#f4eae5';dim='#655b69' if light else '#c5b8cb'
    fonts={n:ImageFont.truetype('DejaVuSans'+('-Bold' if n in (17,23) else '')+'.ttf',n) for n in (12,14,17,23)}
    W,H=620,270;ground=237;actor_h=180.;sign=-1 if args.left else 1
    anchor=135 if sign>0 else W-135
    hold=args.hold_ms/1000;hold_at=16/60;launch=19/60+hold
    branch=launch+.20;impact=launch+.72;intercept=20/60+.075;field_open=20/60
    # Display-scale flight, not a proposed native velocity constant.
    velocity=325.
    fx_rows={r:(n,ms) for r,n,ms in fx.ROWS};shot_rows={r:(n,ms) for r,n,ms in shots.ROWS}
    row_for={'seed':motion.ROWS[0],'split':motion.ROWS[0],'ward':motion.ROWS[2],'field':motion.ROWS[3]}
    needed={row_for[k] for k in kinds}
    if 'seed' in kinds or 'split' in kinds:needed.add(motion.ROWS[1])

    @lru_cache(maxsize=64)
    def art(module,row,i,n):return module.render_frame(row,i,n)

    def paste(im,a,center,scale=1.,angle=0.,direction=sign):
        if direction<0:a=ImageOps.mirror(a)
        if scale!=1.:a=a.resize((round(a.width*scale),round(a.height*scale)),Image.Resampling.LANCZOS)
        if angle:a=a.rotate(angle,resample=Image.Resampling.BICUBIC,expand=True)
        im.alpha_composite(a,(round(center[0]-a.width/2),round(center[1]-a.height/2)))

    def detached(im,form,kind,age,center,scale=1.):
        if age<0:return
        r=f'mallory_{form}_{kind}';n,ms=fx_rows[r];i=int(age*1000/ms)
        if fx.SPECS[r]['loop']:i%=n
        elif i>=n:return
        paste(im,art(fx,r,i,n),center,scale)

    def travel(im,form,tier,age,center,angle=0.):
        r=f'{form}_travel_tier{tier}';n,ms=shot_rows[r]
        paste(im,art(shots,r,int(max(age,0)*1000/ms)%n,n),center,1.10,angle)

    def held(im,form,t,middle):
        q=max(0.,min(1.,(t-.08)/max(.05,launch-.08)))
        radius=(3.+(shots.RADII[args.tier-1]-3.)*q)*.92
        e=Effect(shots.FRAME_SIZE,scale=3)
        shots.held_seed(e,shots.ORIGIN,radius,math.tau*t*1.8,form,alpha=min(1.,q*5),orbit_count=1+int(3*q))
        paste(im,e.finish(),middle,1.10)

    def probe(im,p):
        # Review-only opposing cyan projectile; not a new registered asset.
        e=Effect((64,64),scale=3);e.glow((32,32),15,(113,215,244),.65)
        e.glint((32,32),8,(239,254,255),1.,aspect=.7);paste(im,e.finish(),p)

    def prepare(form,root):
        target=import_module('ambition_sprite2d_renderer.targets.characters.'+('mallory_malice' if form=='malice' else 'mallory_heart_of_gold'))
        files=target.write(root/form,clips_by_view={'side':needed})
        doc=RigDocument.load((files.mirrored_rigs if args.left else files.rigs)['side'])
        if args.no_aura:
            for key in ('malice:chaos_aura','heart_of_gold:aura'):
                if key in doc.features:doc.features[key]=False
        q=actor_h/(target.character_spec().body.height_cm*doc.data['chargen']['px_per_cm'])
        print(f'{form}: native side rig prepared',flush=True)
        return doc,q

    def state(doc,q,kind,t):
        cast=52/60 if kind in ('seed','split') else 57/60
        if kind in ('seed','split') and hold_at<=t<hold_at+hold:
            name=motion.ROWS[1];phase=((t-hold_at)/.60)%1.
        else:
            elapsed=t-hold if kind in ('seed','split') and t>=hold_at+hold else t
            name=row_for[kind];phase=max(0.,min(1.,elapsed/cast))
        f=doc.frame;lift=doc.plant_offsets(name,[phase])[0]
        sample=doc.sample(name,phase)
        solved=doc.solve(name,phase,sampled_channels=sample,
            channel_overrides=doc.lowered(name,phase,lift,sampled_channels=sample) if lift else None)
        def position(key):
            x,y=solved[0][key].origin
            return anchor+sign*(x-f['center_x'])*q,ground+(y-f['ground_y'])*q
        near,far=position('near_grip'),position('far_grip')
        middle=((near[0]+far[0])/2+sign*6,(near[1]+far[1])/2)
        muzzle=(max((near[0],far[0]),key=lambda x:sign*x)+sign*12,middle[1])
        palm=max((near,far),key=lambda p:sign*p[0])
        ward=(palm[0]-sign*23,palm[1])
        return name,phase,solved,middle,muzzle,ward

    @lru_cache(maxsize=80)
    def actor(doc,q,name,phase):
        # Use the identical lowering and rig solve as the anchor evaluation.
        lift=doc.plant_offsets(name,[phase])[0]
        a=doc.render_planted(name,phase,lift)
        if args.left:a=ImageOps.mirror(a)
        ratio=q/int(doc.frame.get('render_scale',1))
        return a.resize((round(a.width*ratio),round(a.height*ratio)),Image.Resampling.LANCZOS)

    def panel(form,doc,q,kind,t):
        im=Image.new('RGBA',(W,H),(*bg,255));d=ImageDraw.Draw(im)
        d.line((12,ground+1,W-12,ground+1),fill='#9d95a1' if light else '#514656')
        name,phase,_,middle,muzzle,ward=state(doc,q,kind,t)
        f=doc.frame;cx=f['width']-f['center_x'] if args.left else f['center_x']
        im.alpha_composite(actor(doc,q,name,phase),(round(anchor-cx*q),round(ground-f['ground_y']*q)))
        if kind in ('seed','split'):
            if t<launch:
                if t>.08:held(im,form,t,middle)
                stage='GATHER' if t<hold_at else 'HOLD / CHARGE' if t<hold_at+hold else 'AIM'
            else:
                birth=state(doc,q,kind,launch)[4];age=t-launch
                detached(im,form,'release',age,birth,.85)
                if kind=='seed' or t<branch:
                    p=(birth[0]+sign*velocity*min(age,.72),birth[1])
                    if t<impact:travel(im,form,args.tier,age,p)
                    else:detached(im,form,'impact',t-impact,p,.9)
                    stage='RELEASE' if age<.10 else 'FLIGHT' if t<impact else 'STAGED IMPACT'
                else:
                    origin=(birth[0]+sign*velocity*.20,birth[1]);a=t-branch
                    detached(im,form,'split',a,origin,.82)
                    for s in (-1,1):
                        run=min(a,impact-branch);spread=math.radians(18)
                        p=(origin[0]+sign*velocity*math.cos(spread)*run,origin[1]+s*velocity*math.sin(spread)*run)
                        if t<impact:travel(im,form,max(1,args.tier-2),a,p,angle=-s*sign*18)
                        else:detached(im,form,'impact',t-impact,p,.65)
                    stage='BIFURCATION' if a<.15 else 'TWO BRANCHES' if t<impact else 'STAGED IMPACTS'
        elif kind=='ward':
            opening=20/60;closing=29/60
            at=state(doc,q,kind,intercept)[5];point=(at[0]+sign*40,at[1])
            if opening<=t<=closing:detached(im,form,'ward_loop',t-opening,ward,1.55)
            y=point[1]-(95 if args.miss else 0)
            if t<intercept or args.miss:probe(im,(point[0]+sign*velocity*(intercept-t),y))
            else:
                detached(im,form,'redirect',t-intercept,point,1.05)
                probe(im,(point[0]+sign*velocity*1.16*(t-intercept),y))
            stage='PREPARE' if t<opening else 'WARD / NO CONTACT' if args.miss and t<=closing else 'WARD OPEN' if t<intercept else 'REDIRECT' if not args.miss and t<intercept+.30 else 'RECOVERY'
        else:
            origin=(anchor+sign*155,ground-62);a=t-field_open
            if a>=0:
                if a<.50:detached(im,form,'field_open',a,origin,1.24)
                elif a<1.20:detached(im,form,'field_loop',a-.50,origin,1.24)
                else:detached(im,form,'field_close',a-1.20,origin,1.24)
            stage='PREPARE' if a<0 else 'FIELD OPEN' if a<.50 else 'FIELD SUSTAIN' if a<1.20 else 'FIELD RETIRE'
        d=ImageDraw.Draw(im);d.text((12,7),names[form],font=fonts[17],fill=colors[form] if not light else text)
        d.text((12,29),stage,font=fonts[14],fill=dim);d.text((W-100,9),f'{t:.2f} s',font=fonts[14],fill=dim)
        return im.convert('RGB')

    def header(w,h,kind,suffix):
        im=Image.new('RGB',(w,h),bg);d=ImageDraw.Draw(im)
        d.text((12,5),'MALLORY / '+kind.upper()+' '+suffix,font=fonts[23],fill=text)
        d.text((12,32),'Staged visual review; not collision, damage, or native flight simulation.',font=fonts[12],fill=dim)
        return im

    args.out_dir.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='mallory-probability-') as tmp:
        prepared={form:prepare(form,Path(tmp)) for form in forms}
        for kind in kinds:
            duration=impact+.44 if kind in ('seed','split') else 1.35 if kind=='ward' else 2.10
            beats=([hold_at+hold*.78,launch+.035,launch+.28,impact-.035,impact+.14] if kind in ('seed','split') else
                [.16,intercept-.025,intercept+.025,intercept+.19,.95] if kind=='ward' else
                [.20,field_open+.25,field_open+.76,field_open+1.10,field_open+1.42])
            cw,ch=372,162
            board=header(cw*len(beats),52+len(forms)*ch,kind,'KEY BEATS')
            for i,form in enumerate(forms):
                for j,t in enumerate(beats):
                    board.paste(panel(form,*prepared[form],kind,t).resize((cw,ch),Image.Resampling.LANCZOS),(j*cw,52+i*ch))
            board.save(args.out_dir/f'{kind}.png');print(args.out_dir/f'{kind}.png',flush=True)
            if args.board_only:continue
            exact={launch,impact} if kind=='seed' else {launch,branch,impact} if kind=='split' else {intercept} if kind=='ward' else {field_open,field_open+.60,field_open+1.20}
            times=sorted({min(duration,i/args.fps) for i in range(math.ceil(duration*args.fps)+1)}|exact)
            frames=[]
            for i,t in enumerate(times):
                im=header(W,52+len(forms)*H,kind,'CHOREOGRAPHY')
                for j,form in enumerate(forms):im.paste(panel(form,*prepared[form],kind,t),(0,52+j*H))
                frames.append(im)
            delays=[max(10,round((b-a)*1000/args.speed)) for a,b in zip(times,times[1:])]+[round(400/args.speed)]
            path=args.out_dir/f'{kind}.gif';frames[0].save(path,save_all=True,append_images=frames[1:],duration=delays,loop=0,disposal=2,optimize=True)
            print(path,flush=True)

if __name__=='__main__':main()
