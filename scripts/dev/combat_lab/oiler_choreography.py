#!/usr/bin/env python3
"""Actual Oiler rig frames and authored VFX, staged at evaluated sockets.

No native motion/collision simulation. Move events come from the RON move
file; the demonstration only stages the currently unbound projectile and
hand effects. Existing remote attacks retain the authored world offsets.
"""
from __future__ import annotations
import argparse
from functools import lru_cache
from pathlib import Path
import math
import sys

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--renderer',type=Path,default=ROOT/'tools/ambition_sprite2d_renderer')
    ap.add_argument('--out-dir',type=Path,default=Path('oiler-choreography'))
    ap.add_argument('--kind',choices=('euler','pressure','governor','cog','transform','all'),default='all')
    ap.add_argument('--left',action='store_true')
    ap.add_argument('--background',default='#25272d')
    ap.add_argument('--hold-ms',type=int,default=400)
    ap.add_argument('--fps',type=int,default=16)
    ap.add_argument('--board-only',action='store_true')
    a=ap.parse_args()
    if not 0<=a.hold_ms<=800 or not 8<=a.fps<=30:ap.error('hold 0..800 ms; fps 8..30')
    sys.path[:0]=[str(a.renderer),str(a.renderer/'scripts')]
    from PIL import Image,ImageDraw,ImageFont,ImageOps
    from ambition_sprite2d_renderer.targets.characters import oiler,oiler_buff
    from ambition_sprite2d_renderer.targets.props import oiler_cast_vfx as cast,oiler_vfx as remote
    from ambition_sprite2d_renderer.targets.projectiles import oiler_cog as cog
    from oiler_caster_motion import moves,_event
    from oiler_adapter import Sheet,calibration
    font=ImageFont.truetype('DejaVuSans.ttf',13);title=ImageFont.truetype('DejaVuSans-Bold.ttf',20)
    kinds=('euler','pressure','governor','cog','transform') if a.kind=='all' else (a.kind,)
    source={'euler':'smash_forward','pressure':'special_side','governor':'smash_up','cog':'special'}
    labels={'euler':"Euler's Identity",'pressure':'Pressure Burst','governor':'Flyball Governor','cog':'Cog Toss','transform':'Max Power'}
    sign=-1 if a.left else 1; W,H=660,350; anchor=185 if sign>0 else W-185; floor=303
    # All shots in the storyboard use one fixed world-to-screen scale.
    z=2.5; hold=a.hold_ms/1000.; a.out_dir.mkdir(parents=True,exist_ok=True)

    @lru_cache(maxsize=128)
    def fx_frame(module,row,i,n):
        return module._draw_frame(row,i,n) if module is remote else module.render_frame(row,i,n)

    def put(im,sprite,xy,scale=1.,flip=False):
        if flip:sprite=ImageOps.mirror(sprite)
        if scale!=1.:sprite=sprite.resize((max(1,round(sprite.width*scale)),max(1,round(sprite.height*scale))),Image.Resampling.LANCZOS)
        im.alpha_composite(sprite,(round(xy[0]-sprite.width/2),round(xy[1]-sprite.height/2)))

    @lru_cache(maxsize=100)
    def body(target,row,i,n):
        actual=row+('~mirrored' if a.left else '')
        return target._render_frame(actual,i,n)

    def rig_state(row,i,n):
        filename,clip=oiler.CLIP_SOURCE[row]
        if a.left:filename=oiler.LEFT_SIDE_OF[filename]
        doc=oiler._load_doc(filename)
        t,lift=doc.frame_sample(clip,i,n,padding=(0,oiler.PAINT_PADDING_TOP,0,0))
        sample=doc.sample(clip,t);world,_=doc.solve(clip,t,sampled_channels=sample,
            channel_overrides=doc.lowered(clip,t,lift,sampled_channels=sample) if lift else None)
        # Use the center of the palm rather than the wrist or a guessed screen
        # coordinate. Mirroring occurs only after the left-side rig is solved.
        coords=[]
        for side in ('near','far'):
            b=world[side+'_arm_hand'];ang=math.radians(b.angle)
            x=b.origin[0]+.53*b.length*math.cos(ang)
            y=b.origin[1]+.53*b.length*math.sin(ang)
            x*=doc.frame['render_scale'];y=(y+oiler.PAINT_PADDING_TOP)*doc.frame['render_scale']
            if a.left:x=oiler.FRAME_SIZE[0]-x
            coords.append((x,y))
        return coords

    def row_pose(im,kind,t):
        row=source[kind];move=moves()[row];duration=move['duration_s'];elapsed=t
        if kind=='pressure':
            hold_at=move['move_charge']['hold_at_s']
            elapsed=hold_at if hold_at<=t<hold_at+hold else t-hold if t>=hold_at+hold else t
        n=next(n for r,n,ms in oiler.BASE_ROWS if r==row)
        i=max(0,min(n-1,int(elapsed/duration*n)))
        (ox,oy),ppu,gy=calibration(Sheet(oiler),65.8,a.left);s=z/ppu
        image=body(oiler,row,i,n);x=anchor-ox*s;y=floor-gy*s
        im.alpha_composite(image.resize((round(image.width*s),round(image.height*s)),Image.Resampling.LANCZOS),(round(x),round(y)))
        near,far=rig_state(row,i,n);near=(x+near[0]*s,y+near[1]*s);far=(x+far[0]*s,y+far[1]*s)
        return move,elapsed,near,far,(anchor,floor+(oy-gy)*s)

    def effect(im,module,row,age,center,scale,loop=False,progress=None):
        n,ms=next((n,ms) for r,n,ms in module.ROWS if r==row)
        i=int(age*1000/ms) if progress is None else round(progress*(n-1))
        if loop:i%=n
        if not 0<=i<n:return
        put(im,fx_frame(module,row,i,n),center,scale,a.left)

    def scene(kind,t):
        im=Image.new('RGBA',(W,H),a.background);d=ImageDraw.Draw(im)
        d.line((0,floor,W,floor),fill='#77756e');d.text((12,10),labels[kind],font=title,fill='#ffddae')
        d.text((12,34),'Staged presentation / authored rig + FX',font=font,fill='#bcbfc5')
        if kind=='transform':
            n=next(n for r,n,ms in oiler_buff.BASE_ROWS if r=='transform');i=min(n-1,int(t/1.35*n))
            (ox,oy),ppu,gy=calibration(Sheet(oiler_buff),88.,a.left);s=z/ppu
            image=body(oiler_buff,'transform',i,n)
            im.alpha_composite(image.resize((round(image.width*s),round(image.height*s)),Image.Resampling.LANCZOS),(round(W/2-ox*s),round(floor-gy*s)))
        else:
            m,e,near,far,origin=row_pose(im,kind,t)
            mid=((near[0]+far[0])/2,(near[1]+far[1])/2)
            def local(row,age,point,k,loop=False,progress=None):effect(im,cast,row,age,point,k,loop,progress)
            def event(key,at,scale=1.,center=None):
                start=_event(m,'Vfx',key);age=e-start
                if age>=0:
                    point=center or (origin[0]+sign*at[0]*z,origin[1]+at[1]*z)
                    effect(im,remote,key,age,point,z*.73*scale)
            if kind=='euler':
                end=_event(m,'Vfx','unit_circle_burst')
                if e<end:
                    p=min(.75,e/end*.75);n=next(n for r,n,ms in cast.ROWS if r=='euler_trace');p=round(p*(n-1))/(n-1);theta=cast.trace_angle(p)
                    k=.83;center=(near[0]-sign*26*k*math.cos(theta),near[1]-26*k*math.sin(theta))
                    local('euler_trace',e,center,k,progress=p)
                event('unit_circle_rotation',(80,-10));event('unit_circle_burst',(80,-10),1.1)
            elif kind=='pressure':
                vent=_event(m,'Vfx','pressure_vent');release=_event(m,'Vfx','steam_burst')
                if e<vent:local('pressure_gather',t,near,.85,True)
                event('tolerance_brackets',(124,-14));event('pressure_vent',(24,-12),.9);event('steam_burst',(110,-14),1.4)
            elif kind=='governor':
                release=_event(m,'Vfx','stabilizer_lock')
                if e<release:local('governor_gather',t,mid,.88,True)
                event('governor_spin',(0,-56),.9);event('stabilizer_lock',(0,-60),.9)
            elif kind=='cog':
                launch=_event(m,'Effect','smash.seeker');speed=400.
                # Staged flight begins at the authored launch offset, not the
                # held palm; actual gameplay module chooses velocity/target.
                if e<launch:effect(im,cog,'held',e,near,z*.60,True)
                else:
                    age=e-launch;impact=.33
                    point=(origin[0]+sign*(24+speed*min(age,impact))*z,origin[1]-14*z)
                    if age<impact:effect(im,cog,'travel',age,point,z*.60,True)
                    else:local('cog_impact',age-impact,point,.9)
        d=ImageDraw.Draw(im);d.text((12,H-27),f'{t:.2f} s',font=font,fill='#d0d0ce')
        return im.convert('RGB')

    # Staged key beats; use actual release event times from the move file.
    beats={
        'euler':[.04,.17,.31,.40,.69],
        'pressure':[.06,.10+hold*.5,.36+hold,.44+hold,.78+hold],
        'governor':[.04,.15,.27,.36,.67],
        'cog':[.08,.19,.25+.04,.25+.21,.25+.39],
        'transform':[.16,.32,.46,.65,1.23],
    }
    totals={'euler':1.0,'pressure':1.12+hold,'governor':.95,'cog':1.03,'transform':1.44}
    for kind in kinds:
        samples=[scene(kind,t) for t in beats[kind]]
        board=Image.new('RGB',(W*len(samples),H),a.background)
        for j,s in enumerate(samples):board.paste(s,(j*W,0))
        board.save(a.out_dir/f'{kind}.png')
        if not a.board_only:
            frames=[scene(kind,j/a.fps) for j in range(round(totals[kind]*a.fps)+1)]
            frames[0].save(a.out_dir/f'{kind}.gif',save_all=True,append_images=frames[1:],duration=round(1000/a.fps),loop=0,disposal=2)
        print(kind,'rendered',flush=True)


if __name__=='__main__':main()
