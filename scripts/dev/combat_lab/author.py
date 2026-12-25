#!/usr/bin/env python3
"""Source-backed, headless move review. One native rig per form and batch.

The displayed volumes are body-local approximations, not a physics simulation.
Native and move-duration clocks are selectable. Draft anchor offsets are for
art review only; the renderer and authored moves remain the source of truth.
"""
from __future__ import annotations
import argparse, io, json, math, tempfile
from functools import partial, lru_cache
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageOps
from lab import Lab, HERE

DEFAULT_MOVES=('npc_fia_jab','npc_fia_smash_forward','npc_fia_air_neutral','npc_fia_haymaker')

def prepare_batch(lab, form, ids, left):
    from ambition_sprite2d_renderer.chargen.body import build
    from ambition_sprite2d_renderer.chargen.spec import check
    from ambition_sprite2d_renderer.chargen.rig import write_character
    from ambition_sprite2d_renderer.chargen.sheets import row_demand
    fia=lab.fia
    rows=list(dict.fromkeys(lab.resolve(form,m) for m in ids));rows=[r for r in rows if r]
    if not rows:return None
    spec=fia.load_spec(form);lib=fia.motion_library(form,build(check(spec)))
    demand=row_demand(rows,lib,tuple(fia.VIEW_BY_KEY),keep_idle=False)
    with fia.using_art(form):
        files=write_character(spec,lab.scratch/form/'batch',clips=partial(fia.fia_clips,library=lib,target=form),library=lib,clips_by_view=demand,include_mirror=left or any(any(fl for _,fl in lib[r].facing_cycle) for r in rows))
    return fia.FiaPoseSheet(files.rigs,rows,files.mirrored_rigs,target=form)

def times_for(move):
    active=[w for w in move['windows'] if w['tag']=='Active']
    start=active[0]['start'] if active else next((e['at'] for e in move['events'] if e['kind']=='Vfx'),move['duration']*.4)
    end=active[-1]['end'] if active else min(move['duration'],start+80)
    return [('Ready',0.),('Load',start*.7),('Release',start+.01),('Active',(start+end)/2),('Follow',end+.01),('Recover',end+(move['duration']-end)*.65)]

def anchors(sheet,row,actual,i,n,left):
    from ambition_sprite2d_renderer.chargen.combat_turn import view_at
    from ambition_sprite2d_renderer.chargen.sheets import facing_at
    mirrored=actual!=row;docs=sheet.mirrored_docs if mirrored else sheet.docs
    other=sheet.docs if mirrored else (sheet.mirrored_docs or sheet.docs)
    default=sheet.views[row];base=docs[default];t=base.frame_time(row,i,n)
    facing=facing_at(base.clips[row],t);flip=left
    if facing is not None:
        key,fl=facing;doc=(other if fl else docs)[key];flip=left ^ fl
    else:
        key=view_at(base.clips[row],t,default,[k for k,d in docs.items() if row in d.clips]);doc=docs[key]
    t,lift=doc.frame_sample(row,i,n);s=doc.sample(row,t)
    overrides=doc.lowered(row,t,lift,sampled_channels=s) if lift else None
    solved,_=doc.solve(row,t,channel_overrides=overrides,sampled_channels=s)
    factor=doc.frame.get('render_scale',1);w=sheet.frame_size()[0];out={}
    for name in ('near_arm_hand','far_arm_hand','near_grip','far_grip','near_leg_foot','far_leg_foot','head','pelvis','torso'):
        if name in solved:
            x,y=solved[name].origin;x*=factor;y*=factor;out[name]=[w-x if flip else x,y]
    return out

class Review:
    def __init__(self,lab,sheet,form,move,a,draft):
        self.lab=lab;self.sheet=sheet;self.form=form;self.move=move;self.a=a
        self.row=lab.resolve(form,move['id']);self.cues=draft.get('drafts',{}).get(move['id'],move['cues'])
        w,h=sheet.frame_size();b=lab.fia._void_body_box((w,h)) if hasattr(lab.fia,'_void_body_box') else (142*w/384,267*h/512,224*w/384,497*h/512)
        ox=(b[0]+b[2])/2;oy=(b[1]+b[3])/2;cal=draft.get('calibration',{})
        self.ox=(w-ox if a.left else ox)+cal.get('originX',0);self.oy=oy+cal.get('originY',0);self.unit=(b[3]-b[1])/64.3;self.ground=b[3]
        self.z=3.5;self.x=260;self.y=175;self.size=(520,350);self.font=ImageFont.truetype('DejaVuSans.ttf',13);self.bold=ImageFont.truetype('DejaVuSans-Bold.ttf',15)
    @lru_cache(maxsize=64)
    def body(self,actual,i,n):
        fn=self.sheet.body_frame if self.a.no_aura else self.sheet.render_frame
        im=fn(actual,i,n)
        return ImageOps.mirror(im) if self.a.left and actual==self.row else im
    def sample(self,t,label=''):
        a=self.a;actual=self.row+'~mirrored' if a.left and self.row+'~mirrored' in {r for r,_,_ in self.sheet.rows()} else self.row
        n,ms=next((n,ms) for r,n,ms in self.sheet.rows() if r==actual)
        i=max(0,min(n-1,int(t/ms if a.clock=='native' else t/self.move['duration']*n)))
        im=Image.new('RGBA',self.size,'#41454b');d=ImageDraw.Draw(im);z,x,y=self.z,self.x,self.y;sgn=-1 if a.left else 1;factor=z/self.unit
        for j in range(-8,9):d.line((x+j*10*z,0,x+j*10*z,self.size[1]),fill='#4b5056')
        for j in range(-5,6):d.line((0,y+j*10*z,self.size[0],y+j*10*z),fill='#4b5056')
        floor=y+(self.ground-self.oy)*factor;d.line((0,floor,self.size[0],floor),fill='#999b9d')
        body=self.body(actual,i,n);im.alpha_composite(body.resize((round(body.width*factor),round(body.height*factor)),Image.Resampling.LANCZOS),(round(x-self.ox*factor),round(y-self.oy*factor)))
        points=anchors(self.sheet,self.row,actual,i,n,a.left)
        if not a.no_fx:
            for c in self.cues:
                key=c['effect'];row=key.split('/')[-1]
                if a.left and c['type']=='strike' and row in ('rise','fall'):key=key.rsplit('/',1)[0]+'/'+('fall' if row=='rise' else 'rise')
                f=self.lab.effect_rows.get(key)
                if not f or t<c['start']:continue
                if c['type']=='strike' and c.get('end',0)>c['start']:
                    k=max(1,f['frames']-1);fi=min(k-1,int((t-c['start'])/(c['end']-c['start'])*k)) if t<c['end'] else int(k-1+(t-c['end'])/f['ms'])
                else:fi=int((t-c['start'])/f['ms'])
                if not 0<=fi<f['frames']:continue
                fx=Image.open(io.BytesIO(self.lab.fx(key,fi))).convert('RGBA').resize((max(1,round(c['w']*c['scale']*z)),max(1,round(c['h']*c['scale']*z))),Image.Resampling.LANCZOS)
                if a.left and c['type']!='strike':fx=ImageOps.mirror(fx)
                angle=(180-c['angle'] if c['type']=='strike' else -c['angle']) if a.left else c['angle'];fx=fx.rotate(-angle,expand=True,resample=Image.Resampling.BICUBIC)
                ax=x+sgn*c['x']*z;ay=y+c['y']*z
                if c.get('anchor') in points:
                    bx,by=points[c['anchor']];ax=x+(bx-self.ox)*factor+sgn*c['x']*z;ay=y+(by-self.oy)*factor+c['y']*z
                im.alpha_composite(fx,(round(ax-fx.width/2),round(ay-fx.height/2)))
        wins=[w for w in self.move['windows'] if w['start']<=t<w['end']];d=ImageDraw.Draw(im)
        if a.boxes:
            for win in wins:
                for v in win['volumes']:
                    xx=x+sgn*v['x']*z;yy=y+v['y']*z;hw=v['w']*z/2;hh=v['h']*z/2
                    (d.ellipse if v['shape']=='Circle' else d.rectangle)((xx-hw,yy-hh,xx+hw,yy+hh),outline='#ff9583',width=2)
        if a.anchors:
            for name,(bx,by) in points.items():
                if name not in ('near_grip','far_grip','near_leg_foot','far_leg_foot'):continue
                px=x+(bx-self.ox)*factor;py=y+(by-self.oy)*factor;color='#ffcd78' if name.startswith('near') else '#9de0dd';d.ellipse((px-3,py-3,px+3,py+3),fill=color)
        d.rectangle((0,0,self.size[0],27),fill='#202327');d.text((10,5),f'{label} {t:.1f} ms | {self.row} {i+1}/{n}',font=self.bold,fill='white')
        d.rectangle((0,self.size[1]-21,self.size[0],self.size[1]),fill='#202327');d.text((10,self.size[1]-18),f'{a.clock} clock | '+(' + '.join(w['tag'] for w in wins if w['tag']!='Cancelable') or 'tail'),font=self.font,fill='#ddd')
        return im.convert('RGB'),{'time_ms':round(t,3),'frame':i,'frames':n,'frame_ms':ms,'row':self.row,'anchor_world':{name:[round((bx-self.ox)/self.unit,3),round((by-self.oy)/self.unit,3)] for name,(bx,by) in points.items()}}

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--root',type=Path,default=HERE.parents[2]);ap.add_argument('--renderer',type=Path);ap.add_argument('--moves',type=Path)
    ap.add_argument('--form',default='fia_void');ap.add_argument('--move',nargs='+',default=list(DEFAULT_MOVES));ap.add_argument('--out',type=Path,required=True);ap.add_argument('--clock',choices=('native','fit'),default='native');ap.add_argument('--left',action='store_true');ap.add_argument('--no-aura',action='store_true');ap.add_argument('--no-fx',action='store_true');ap.add_argument('--boxes',action='store_true');ap.add_argument('--anchors',action='store_true');ap.add_argument('--draft',type=Path);ap.add_argument('--gif',action='store_true');ap.add_argument('--fps',type=int,default=30);ap.add_argument('--times',type=float,nargs='+');a=ap.parse_args();root=a.root.resolve()
    if not 1<=a.fps<=60:ap.error('--fps must be 1..60')
    draft=json.loads(a.draft.read_text()) if a.draft else {};a.out.mkdir(parents=True,exist_ok=True)
    if draft and draft.get('schema')!='ambition-combat-lab-draft-v1':ap.error('Unsupported draft schema')
    with tempfile.TemporaryDirectory(prefix='combat-author-') as tmp:
        lab=Lab(root,(a.renderer or root/'tools/ambition_sprite2d_renderer').resolve(),(a.moves or root/'game/ambition_content/assets/data/movesets/fia.ron').resolve(),'npc_fia',Path(tmp));ids=list(lab.move_by_id) if a.move==['all'] else a.move
        sheet=prepare_batch(lab,a.form,ids,a.left);report={'form':a.form,'clock':a.clock,'source':lab.source,'moves':{}}
        for mid in ids:
            move=lab.move_by_id[mid];r=lab.resolve(a.form,mid)
            if not r:print(mid,'MISSING CLIP',flush=True);report['moves'][mid]={'missing':True};continue
            review=Review(lab,sheet,a.form,move,a,draft);ts=[('Sample',t) for t in a.times] if a.times else times_for(move);samples=[review.sample(t,label) for label,t in ts];cols=min(3,len(samples));rows=math.ceil(len(samples)/cols);w,h=review.size
            board=Image.new('RGB',(cols*w,rows*h+40),'#202327');d=ImageDraw.Draw(board);d.text((12,10),f'{move["name"]} / {lab.forms[a.form]} | {a.clock} clock',font=review.bold,fill='white')
            for j,(im,_) in enumerate(samples):board.paste(im,((j%cols)*w,40+(j//cols)*h))
            board.save(a.out/(mid+'.png'));report['moves'][mid]={'row':r,'samples':[s for _,s in samples]}
            if a.gif:
                end=max([move['duration']]+[max(c['start'],c.get('end',c['start']))+lab.effect_rows[c['effect']]['frames']*lab.effect_rows[c['effect']]['ms'] for c in review.cues if c['effect'] in lab.effect_rows]);step=1000/a.fps;frames=[review.sample(i*step)[0] for i in range(math.ceil((end+80)/step)+1)];frames[0].save(a.out/(mid+'.gif'),save_all=True,append_images=frames[1:],duration=round(2*step),loop=0,disposal=2,optimize=True)
            print('Reviewed',mid,flush=True);(a.out/'report.json').write_text(json.dumps(report,indent=2)+'\n')
        (a.out/'report.json').write_text(json.dumps(report,indent=2)+'\n')
if __name__=='__main__':main()
