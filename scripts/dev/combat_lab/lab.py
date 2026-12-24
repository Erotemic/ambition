#!/usr/bin/env python3
"""Local sprite/FX review workbench. No game process, Rust, or remote services.

The clock comes from the authored move file. Geometry is an explicitly labelled
body-local preview, not a reimplementation of the simulation. Draft controls
never edit the moveset or sprite source.
"""
from __future__ import annotations

import argparse
from copy import deepcopy
from functools import lru_cache
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib import import_module
import io
import json
import math
from pathlib import Path
import re
import sys
import tempfile
import threading
from urllib.parse import parse_qs, urlsplit

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "lib"))
from content_tables import catalog_text  # noqa: E402

# RON subset used by the authored move files: structs, tuples, arrays, maps,
# strings, numbers, named enum variants, Some/None, and nested comments. Fail
# explicitly on unsupported syntax instead of guessing at strike windows.
TOKEN = re.compile(r'\s+|//[^\n]*|/\*|"(?:\\.|[^"\\])*"|[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?|r#[A-Za-z_][A-Za-z_0-9]*|[A-Za-z_][A-Za-z_0-9]*|[()\[\]{},:]')


def lex(text):
    pos = 0
    out = []
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise ValueError(f'Unsupported RON syntax at {pos}: {text[pos:pos+50]!r}')
        s = m.group(); pos = m.end()
        if s == '/*':
            depth = 1
            while depth:
                n = re.search(r'/\*|\*/', text[pos:])
                if not n:
                    raise ValueError('Unterminated RON block comment')
                depth += 1 if n.group() == '/*' else -1
                pos += n.end()
        elif not s.isspace() and not s.startswith('//'):
            out.append(s)
    return out


class Ron:
    def __init__(self, text):
        self.tokens = lex(text); self.i = 0

    def peek(self, ahead=0):
        i = self.i + ahead
        return self.tokens[i] if i < len(self.tokens) else None

    def take(self, expected=None):
        s = self.peek()
        if s is None or (expected is not None and s != expected):
            raise ValueError(f'Expected {expected!r}, got {s!r} at token {self.i}')
        self.i += 1
        return s

    def group(self, close, fields=False):
        out = {} if fields else []
        while self.peek() != close:
            if fields:
                k = self.take(); self.take(':')
                if k.startswith('"'):
                    k = json.loads(k)
                if k in out:
                    raise ValueError(f'Duplicate RON field: {k}')
                out[k] = self.value()
            else:
                out.append(self.value())
            if self.peek() != close:
                self.take(',')
        self.take(close)
        return out

    def value(self):
        s = self.take()
        if s == '(':
            return self.group(')', self.peek(1) == ':')
        if s == '[':
            return self.group(']')
        if s == '{':
            return self.group('}', True)
        if s.startswith('"'):
            return json.loads(s)
        if s[0] in '-+.0123456789':
            return float(s) if any(c in s for c in '.eE') else int(s)
        if s.startswith('r#'):
            return s[2:]
        if s in ('true', 'false', 'None'):
            return {'true': True, 'false': False, 'None': None}[s]
        if self.peek() == '(':
            self.take('(')
            value = self.group(')', self.peek(1) == ':')
            if s == 'Some':
                if not isinstance(value, list) or len(value) != 1:
                    raise ValueError('Malformed Some(...)')
                return value[0]
            return {'variant': s, 'value': value}
        return s

    def parse(self):
        value = self.value()
        if self.peek() is not None:
            raise ValueError(f'Trailing RON tokens at {self.i}')
        return value


def _resolved_moves(root, entity, *, borrow=False):
    entries={e['id']:e['contracts'] for e in root['entities']}
    if entity not in entries:raise ValueError(f'No entity {entity!r} in move file')
    entry=entries[entity]; spec=entry.get('moveset')
    if not spec:raise ValueError(f'{entity} has no local moveset')
    inherited=entry.get('borrows') if borrow else None
    if not inherited:return spec['moves']
    # The current Mallory file uses one direct archetype, same-file sources,
    # renamed move IDs, own moves replacing same IDs, and damage overrides
    # on ordinary hit volumes. Fail rather than guess about broader schemas.
    source=entries[inherited['archetype']]
    if source.get('borrows') or source.get('takes') or entry.get('takes') or spec.get('verbs'):
        raise ValueError(f'{entity}: unsupported borrowed preview contract')
    prefixes=sorted(inherited['prefixes'],key=len,reverse=True)
    if not prefixes:raise ValueError(f'{entity}: no borrow prefixes')
    def renamed(id):
        for prefix in prefixes:
            if id.startswith(prefix):return entity+id[len(prefix):]
        raise ValueError(f'{entity}: unsupported inherited move id {id}')
    moves={}
    for m in deepcopy(source['moveset']['moves']):
        m['id']=renamed(m['id']);moves[m['id']]=m
    for m in deepcopy(spec['moves']):moves[m['id']]=m
    for id,damage in inherited.get('damage',{}).items():
        slots=[v for w in moves[id].get('windows',[]) for v in w.get('volumes',[]) if v.get('damage',0)>0]
        if len(slots)!=len(damage):raise ValueError(f'{id}: unsupported preview damage slots')
        for v,n in zip(slots,damage):v['damage']=n
    return list(moves.values())


def move_list(path, entity, *, strike_sheet='fia_strike_fx', special_sheet='void_combat_fx', worn=None, borrow=False):
    root = Ron(path.read_text(encoding='utf8')).parse()
    source_moves=_resolved_moves(root,entity,borrow=borrow)
    result = []
    for move in source_moves:
        duration = float(move['duration_s'])*1000
        clip = move['clip']
        windows = []
        cues = []
        warnings = []
        for wi, w in enumerate(move.get('windows', [])):
            tag = w['tag']; tag = tag.get('variant', '?') if isinstance(tag, dict) else tag
            start, end = w['start_s']*1000, w['end_s']*1000
            volumes = []
            for vi, v in enumerate(w.get('volumes', [])):
                sh = v['shape']; kind = sh['variant']; shape = sh['value']
                if kind not in ('Rect','Circle') or not isinstance(shape, dict):
                    warnings.append(f'Window {wi+1}: {kind} geometry is not drawn.')
                    continue
                x, y = shape['offset']
                half = shape['half_extents'] if kind == 'Rect' else [shape['radius']]*2
                volume = {'shape':kind,'x':x,'y':y,'w':2*half[0],'h':2*half[1],
                          'geometry':v.get('geometry','Authored'), 'damage':v.get('damage'), 'vfx':v.get('vfx')}
                volumes.append(volume)
                if volume['geometry'] == 'Sprite':
                    warnings.append('Sprite-derived collision: displayed shape is the authored fallback, not the resolved per-frame volume.')
                if v.get('vfx'):
                    effect = v['vfx']
                    row = {'slash_poke':'poke','slash_rise':'rise','slash_fall':'fall'}.get(effect)
                    if effect == 'slash_arc':
                        names = [clip['clip'], *clip.get('fallbacks',[])[:1]]
                        row = 'up' if any(c in ('attack_up','air_up') for c in names) else 'down' if any(c in ('attack_down','air_down') for c in names) else 'side'
                    if row is None:
                        warnings.append(f'Unmapped strike VFX: {effect}')
                    else:
                        # The runtime fits its oriented swing bounds, which may
                        # differ from this authored rect. Keep the approximation
                        # explicit and let the artist calibrate it in the lab.
                        angle = math.degrees(math.atan2(y,x)) if x or y else 0.
                        # Projection of the declared rectangular extent onto the
                        # preview swing axis. Not the runtime polygon resolver.
                        co, si = abs(math.cos(math.radians(angle))), abs(math.sin(math.radians(angle)))
                        width = volume['w']*co+volume['h']*si
                        height = volume['w']*si+volume['h']*co
                        if kind == 'Circle': width=height=volume['w']
                        cues.append(dict(id=f'w{wi}v{vi}',type='strike',effect=strike_sheet+'/'+row,
                                         start=start,end=end,x=x,y=y,w=width,h=height,angle=angle,scale=1.))
            windows.append(dict(start=start,end=end,tag=tag,volumes=volumes))
        events=[]
        for ei, e in enumerate(move.get('events', [])):
            kind=e['kind']; name=kind['variant'] if isinstance(kind,dict) else kind
            details=kind['value'] if isinstance(kind,dict) else {}
            events.append({'at':e['at_s']*1000,'kind':name,'details':details})
            if name=='Vfx':
                fx=details.get('by_form',{}).get(worn,details['effect'])
                x,y=details.get('at',[0,0]); scale=details.get('scale',1.)
                # FX_DEFAULT_WORLD_SIZE in ambition_render/src/fx.rs.
                cues.append(dict(id=f'e{ei}',type='oneshot',effect=special_sheet+'/'+fx,
                                 start=e['at_s']*1000,x=x,y=y,w=56.,h=56.,angle=0.,scale=scale))
        hold=move.get('move_charge')
        result.append(dict(id=move['id'],name=move.get('display_name') or move['id'],
                           clip=clip['clip'],fallbacks=clip.get('fallbacks',[]),duration=duration,
                           windows=windows,events=events,cues=cues,warnings=list(dict.fromkeys(warnings)),
                           charge={'at':hold['hold_at_s']*1000,'max':hold['max_hold_s']*1000} if hold else None))
    return result


class Lab:
    def __init__(self, root, renderer, moves_path, entity, scratch, rig_dir=None, *, fighter='fia'):
        self.root=root; self.scratch=scratch; self.rig_dir=rig_dir
        sys.path.insert(0,str(renderer))
        self.fighter=fighter
        self.source=str(moves_path)
        self.lock=threading.RLock()
        self.effects={}; self.effect_rows={}; self.effect_errors=[]; self.rows={}
        if fighter=='mallory':
            import mallory_adapter as adapter
            self.mallory=adapter; self.targets=adapter.modules()
            self.forms={k:v.DISPLAY_NAME for k,v in self.targets.items()}
            self.moves_by_form={form:move_list(moves_path,owner,strike_sheet=strike,
                                    special_sheet='mallory_chaos_vfx',borrow=True)
                                for form,(owner,strike) in adapter.FORMS.items()}
            effects=[v[1] for v in adapter.FORMS.values()]+['mallory_chaos_vfx','mallory_probability_vfx']
            for form,target in self.targets.items():
                self.rows[form]=set(target.ROWS)|{r+'~mirrored' for r in target.ROWS}
        elif fighter=='oiler':
            import oiler_adapter as adapter
            self.oiler=adapter; self.targets=adapter.modules()
            self.forms=adapter.FORMS.copy()
            buff_moves=moves_path.with_name('oiler_buff.ron')
            self.moves_by_form={form:move_list(moves_path if form=='oiler' else buff_moves, 'npc_'+form,
                    strike_sheet=form+'_strike_fx',special_sheet=form+'_vfx') for form in self.forms}
            effects=[form+suffix for form in self.forms for suffix in ('_strike_fx','_vfx')]+['generic_exotic_fx','oiler_cast_vfx']
            shared={'oiler_buff_vfx/steam_vent':'generic_exotic_fx/steam_vent',
                    'oiler_buff_vfx/pressure_vent':'oiler_vfx/pressure_vent'}
            for move in self.moves_by_form['oiler_buff']:
                for cue in move['cues']:
                    cue['effect']=shared.get(cue['effect'],cue['effect'])
            catalog=Ron(catalog_text(root/'game/ambition_content/assets/data/character_catalog.ron')).parse()
            # The catalog's named table has a different owner in some revisions.
            self.standing_heights={}
            def find_height(value,entity):
                if isinstance(value,dict):
                    if entity in value and isinstance(value[entity],dict) and 'standing_height' in value[entity]:
                        return value[entity]['standing_height']
                    for sub in value.values():
                        found=find_height(sub,entity)
                        if found is not None:return found
                elif isinstance(value,list):
                    for sub in value:
                        found=find_height(sub,entity)
                        if found is not None:return found
                return None
            for form,target in self.targets.items():
                self.rows[form]={r for r,n,ms in target.ROWS}
                self.standing_heights[form]=find_height(catalog,'npc_'+form)
                if not self.standing_heights[form]:raise ValueError('Missing standing height for '+form)
        else:
            self.fia=import_module('ambition_sprite2d_renderer.targets.characters.fia')
            self.forms={k:v.display_name for k,v in self.fia.LOOKS.items()}
            self.moves_by_form={
                form: move_list(
                    moves_path, entity, worn='npc_'+form,
                    strike_sheet='fia_base_strike_fx' if form=='fia' else 'fia_strike_fx',
                    special_sheet='fia_base_combat_fx' if form=='fia' else 'void_combat_fx',
                )
                for form in self.forms
            }
            effects=['fia_base_strike_fx','fia_strike_fx','fia_base_combat_fx','void_combat_fx']
            for form in self.forms:
                spec=self.fia.load_spec(form)
                self.rows[form]=set(self.fia.pose_rows(form,spec))
        self.moves=self.moves_by_form[next(iter(self.forms))]
        self.move_by_id={m['id']:m for moves in self.moves_by_form.values() for m in moves}
        self.move_ids_by_form={form:{m['id'] for m in moves} for form,moves in self.moves_by_form.items()}
        for name in effects:
            try:
                module=import_module('ambition_sprite2d_renderer.targets.props.'+name)
            except ImportError as ex:
                self.effect_errors.append(f'{name} unavailable: {ex}')
                continue
            rows=getattr(module,'ROWS',getattr(module.render,'rows',()))
            render_frame=getattr(module,'render_frame',getattr(module.render,'render_frame',None))
            if render_frame is None and fighter=='oiler':
                render_frame=getattr(module,'_draw_frame',None)
            if not rows or render_frame is None:
                self.effect_errors.append(f'{name}: no frame review hook');continue
            for row,n,ms in rows:
                key=name+'/'+row
                self.effects[key]=render_frame
                self.effect_rows[key]={'frames':n,'ms':ms}

    def resolve(self, form, move_id):
        if form not in self.forms: raise ValueError('Unknown form')
        if move_id not in self.move_ids_by_form[form]:raise ValueError('Move does not belong to selected form')
        m=self.move_by_id[move_id]
        row=next((r for r in [m['clip'],*m['fallbacks']] if r in self.rows[form]),None)
        # No implicit generic substitution: the missing authored row is useful
        # feedback in its own right. Let the reviewer choose another form.
        return row

    @lru_cache(maxsize=12)
    def sheet(self,form,row,left):
        twin=row+'~mirrored'
        requested=twin if left and twin in self.rows[form] else row
        if self.fighter=='mallory':
            sheet=self.mallory_sheet(form,row)
            return sheet,requested
        if self.fighter=='oiler':
            return self.oiler.Sheet(self.targets[form]),requested
        if self.rig_dir and form=='fia' and not left:
            # Developer diagnostic path for already prepared native rigs.
            from ambition_sprite2d_renderer.chargen.sheets import RiggedCharacter
            rigs={p.name.removeprefix('fia_').removesuffix('.rig.json'):p
                  for p in self.rig_dir.glob('fia_*.rig.json') if not p.stem.endswith('_mirrored.rig')}
            try:
                return RiggedCharacter(rigs,(row,)),row
            except (KeyError,ValueError):
                pass
        spec=self.fia.load_spec(form)
        out=self.scratch/form/(row+('_left' if left else '_right'))
        out.mkdir(parents=True,exist_ok=True)
        print(f'Preparing {form}: {requested}',flush=True)
        sheet=self.fia.prepare_pose(form,spec,requested,out)
        return sheet,requested

    def mallory_sheet(self,form,row):
        target=self.targets[form]
        if not hasattr(self,'_mallory_sheets'):self._mallory_sheets={}
        library=target.motion_library(target.character_spec())
        key=(form,library[row].view)
        sheet=self._mallory_sheets.get(key)
        if sheet is None or row not in sheet.views:
            out=self.scratch/form/row;out.mkdir(parents=True,exist_ok=True)
            print(f'Preparing {form}: {row} and shared-view rows',flush=True)
            sheet=self.mallory.prepare_pose(target,row,out)
            self._mallory_sheets[key]=sheet
        return sheet

    def describe(self,form,move_id,left):
        row=self.resolve(form,move_id)
        if row is None:
            return {'row':None,'message':'No requested clip or declared fallback is published for this form.'}
        sheet,actual=self.sheet(form,row,left)
        n,ms=next((n,ms) for r,n,ms in sheet.rows() if r==actual)
        w,h=sheet.frame_size()
        # Same uncropped rig coordinate calibration used by Fia's published
        # body metrics in the current renderer. Body centre may differ from
        # the runtime's prepared body; present it as an editable calibration.
        if self.fighter=='mallory':
            origin,ppu,ground=self.mallory.calibration(sheet,row,self.targets[form],left)
            return dict(row=row,actual=actual,frames=n,ms=ms,width=w,height=h,origin=origin,pxPerUnit=ppu,ground=ground,
                        fallback=row!=self.move_by_id[move_id]['clip'],hasAlternate=(row+'~mirrored') in self.rows[form])
        if self.fighter=='oiler':
            origin,ppu,ground=self.oiler.calibration(sheet,self.standing_heights[form],left)
            return dict(row=row,actual=actual,frames=n,ms=ms,width=w,height=h,origin=origin,pxPerUnit=ppu,ground=ground,
                        fallback=row!=self.move_by_id[move_id]['clip'],hasAlternate=(row+'~mirrored') in self.rows[form])
        box=self.fia._void_body_box((w,h)) if hasattr(self.fia,'_void_body_box') else (142*w/384,267*h/512,224*w/384,497*h/512)
        x0,y0,x1,y1=box
        return dict(row=row,actual=actual,frames=n,ms=ms,width=w,height=h,
                    origin=[w-(x0+x1)/2 if left else (x0+x1)/2,(y0+y1)/2],
                    pxPerUnit=(y1-y0)/64.3, ground=y1,
                    fallback=row!=self.move_by_id[move_id]['clip'],
                    hasAlternate=(row+'~mirrored') in self.rows[form])

    @lru_cache(maxsize=256)
    def frame(self,form,row,left,i,aura):
        from PIL import ImageOps
        sheet,actual=self.sheet(form,row,left)
        n=next(n for r,n,_ in sheet.rows() if r==actual)
        if not 0<=i<n: raise ValueError('Frame index outside row')
        if self.fighter=='fia' and aura and row!='transform':
            fn=sheet.preview_frame
        else:
            fn=sheet.render_frame if aura or not hasattr(sheet,'body_frame') else sheet.body_frame
        im=fn(actual,i,n)
        if left and actual==row: im=ImageOps.mirror(im)
        buffer=io.BytesIO(); im.save(buffer,format='PNG'); return buffer.getvalue()

    @lru_cache(maxsize=128)
    def fx(self,key,i):
        info=self.effect_rows[key]; n=info['frames']
        if not 0<=i<n: raise ValueError('Effect frame outside row')
        im=self.effects[key](key.split('/',1)[1],i,n)
        buffer=io.BytesIO(); im.save(buffer,format='PNG'); return buffer.getvalue()

    def catalog(self):
        return dict(moves=self.moves,movesByForm=self.moves_by_form,forms=self.forms,effects=self.effect_rows,source=self.source,
                    fighter=self.fighter,warnings=self.effect_errors,
                    coverage={form:{m['id']:self.resolve(form,m['id']) for m in self.moves_by_form[form]} for form in self.forms})


def review(lab, move_id, form, left, aura, output, draft_path=None, boxes=True,
           speed=0.5, fps=60, native_clock=False, zoom=None):
    """Headless review of the same body-local composition as the browser."""
    from PIL import Image, ImageDraw, ImageFont, ImageOps
    if speed <= 0 or fps < 1 or fps > 120:
        raise ValueError('Use positive speed and 1..120 fps')
    move=lab.move_by_id[move_id]
    info=lab.describe(form,move_id,left)
    if not info['row']:
        raise ValueError(info['message'])
    cues=move['cues']; trim=[0,0]
    if draft_path:
        draft=json.loads(draft_path.read_text())
        if draft.get('schema')!='ambition-combat-lab-draft-v1':
            raise ValueError('Not a Combat Lab V1 draft')
        cues=draft.get('drafts',{}).get(move_id,cues)
        cal=draft.get('calibration',{}); trim=[cal.get('originX',0),cal.get('originY',0)]
    max_ms=move['duration']
    for c in cues:
        if c['effect'] not in lab.effect_rows:
            print('Artwork unavailable:',c['effect'],flush=True);continue
        fx=lab.effect_rows[c['effect']]
        max_ms=max(max_ms,(c.get('end',c['start']) if c['type']=='strike' else c['start'])+fx['frames']*fx['ms'])
    max_ms+=90
    z=zoom if zoom is not None else (2.4 if lab.fighter=='oiler' else 4.5)
    if z<=0:raise ValueError('Zoom must be positive')
    x,y=400,264; facing=-1 if left else 1
    scale=z/info['pxPerUnit']; ox,oy=info['origin']
    print(f"Review: {move['name']} / {form} / {info['actual']}",flush=True)
    # Native frames are rendered once. The authored move clock and FX clock
    # are sampled separately. No duplicate rasterization at 60 Hz.
    body=[Image.open(io.BytesIO(lab.frame(form,info['row'],left,i,aura))).convert('RGBA') for i in range(info['frames'])]
    resized=[im.resize((round(im.width*scale),round(im.height*scale)),Image.Resampling.LANCZOS) for im in body]
    font=ImageFont.truetype('DejaVuSans.ttf',14)
    title=ImageFont.truetype('DejaVuSans-Bold.ttf',20)
    backdrop=Image.new('RGBA',(800,540),'#414448'); grid=ImageDraw.Draw(backdrop)
    for k in range(-15,16):
        grid.line((x+k*10*z,0,x+k*10*z,540),fill='#4e5155')
        grid.line((0,y+k*10*z,800,y+k*10*z),fill='#4e5155')
    floor=y+(info['ground']-oy)*scale
    grid.line((0,floor,800,floor),fill='#9b9a91')
    @lru_cache(maxsize=128)
    def transformed(key,i,w,h,angle,flip):
        im=Image.open(io.BytesIO(lab.fx(key,i))).convert('RGBA')
        im=im.resize((max(1,round(w*z)),max(1,round(h*z))),Image.Resampling.LANCZOS)
        if flip: im=ImageOps.mirror(im)
        return im.rotate(-angle,expand=True,resample=Image.Resampling.BICUBIC)
    def sample(t):
        im=backdrop.copy()
        i=min(len(body)-1,int(t/info['ms'] if native_clock else t/move['duration']*len(body)))
        im.alpha_composite(resized[i],(round(x-(ox+trim[0])*scale),round(y-(oy+trim[1])*scale)))
        for c in cues:
            key=c['effect']; row=key.rsplit('/',1)[-1]
            if left and c['type']=='strike' and row in ('rise','fall'):
                key=key.rsplit('/',1)[0]+'/'+('fall' if row=='rise' else 'rise')
            f=lab.effect_rows.get(key)
            if not f or t<c['start']:continue
            if c['type']=='strike' and c.get('end',0)>c['start']:
                n=max(1,f['frames']-1)
                fi=min(n-1,int((t-c['start'])/(c['end']-c['start'])*n)) if t<c['end'] else int(n-1+(t-c['end'])/f['ms'])
            else: fi=int((t-c['start'])/f['ms'])
            if not 0<=fi<f['frames']:continue
            angle=(180-c['angle'] if c['type']=='strike' else -c['angle']) if left else c['angle']
            fx=transformed(key,fi,c['w']*c['scale'],c['h']*c['scale'],angle,left and c['type']!='strike')
            im.alpha_composite(fx,(round(x+facing*c['x']*z-fx.width/2),round(y+c['y']*z-fx.height/2)))
        win=[w for w in move['windows'] if w['start']<=t<w['end']]
        if boxes:
            draw=ImageDraw.Draw(im)
            for w in win:
                for v in w['volumes']:
                    xx=x+facing*v['x']*z; yy=y+v['y']*z; hw=v['w']*z/2;hh=v['h']*z/2
                    r=(xx-hw,yy-hh,xx+hw,yy+hh)
                    (draw.ellipse if v['shape']=='Circle' else draw.rectangle)(r,outline='#ff8b79',width=2)
        d=ImageDraw.Draw(im)
        d.rectangle((0,0,800,65),fill='#202326')
        d.text((16,10),f"{move['name']}  /  {lab.forms[form]}",font=title,fill='white')
        tags=' + '.join(w['tag'] for w in win if w['tag']!='Cancelable') or 'FX tail'
        d.text((16,39),f"{t:6.1f} ms   |   pose {i+1}/{len(body)}   |   {tags}",font=font,fill='#ddd')
        d.rectangle((0,500,800,540),fill='#202326')
        colors={'Startup':'#926c3d','Active':'#b84c45','Recovery':'#456d88'}
        for w in move['windows']:
            if w['tag'] not in colors:continue
            d.rectangle((16+768*w['start']/max_ms,510,16+768*w['end']/max_ms,524),fill=colors[w['tag']])
        d.line((16+768*t/max_ms,505,16+768*t/max_ms,530),fill='white',width=2)
        return im.convert('RGB')
    output.parent.mkdir(parents=True,exist_ok=True)
    step=1000/fps
    frames=[sample(min(max_ms,i*step)) for i in range(math.ceil(max_ms/step)+1)]
    frames[0].save(output,save_all=True,append_images=frames[1:],duration=round(step/speed),loop=0,disposal=2,optimize=True)
    # Still comparison at the real authored active edge (or the event edge).
    active=next((w['start'] for w in move['windows'] if w['tag']=='Active'),None)
    if active is None:active=next((c['start'] for c in cues),0.)
    still=output.with_suffix('.png');sample(active+.001).save(still)
    print(f'Wrote {output} and {still}; body-local placement review, not a gameplay capture.',flush=True)


def handler(lab):
    class Handler(BaseHTTPRequestHandler):
        def send(self,data,mime,status=200):
            self.send_response(status); self.send_header('Content-Type',mime)
            self.send_header('Content-Length',str(len(data)))
            self.send_header('Cache-Control','no-store')
            self.end_headers(); self.wfile.write(data)
        def data(self,value,status=200):
            self.send(json.dumps(value).encode(),'application/json',status)
        def do_GET(self):
            try:
                url=urlsplit(self.path); q={k:v[0] for k,v in parse_qs(url.query).items()}
                if url.path=='/': self.send((HERE/'index.html').read_bytes(),'text/html; charset=utf-8'); return
                if url.path=='/app.js': self.send((HERE/'app.js').read_bytes(),'text/javascript'); return
                if url.path=='/api/catalog': self.data(lab.catalog()); return
                with lab.lock:
                    if url.path=='/api/clip':
                        self.data(lab.describe(q['form'],q['move'],q.get('left')=='1')); return
                    if url.path=='/api/frame':
                        row=lab.resolve(q['form'],q['move'])
                        self.send(lab.frame(q['form'],row,q.get('left')=='1',int(q['i']),q.get('aura','1')=='1'),'image/png'); return
                    if url.path=='/api/fx':
                        self.send(lab.fx(q['effect'],int(q['i'])),'image/png'); return
                self.data({'error':'Unknown endpoint'},404)
            except (BrokenPipeError,ConnectionResetError):
                return
            except Exception as ex:
                import traceback; traceback.print_exc()
                try: self.data({'error':str(ex)},400)
                except (BrokenPipeError,ConnectionResetError): pass
    return Handler


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--root',type=Path,default=HERE.parents[2])
    ap.add_argument('--renderer',type=Path)
    ap.add_argument('--moves',type=Path)
    ap.add_argument('--fighter',choices=('fia','mallory','oiler'),default='fia')
    ap.add_argument('--entity',default='npc_fia')
    ap.add_argument('--port',type=int,default=8765)
    ap.add_argument('--rig-dir',type=Path,help=argparse.SUPPRESS)
    ap.add_argument('--catalog-only',action='store_true')
    ap.add_argument('--review',help='Export a headless GIF for a move ID, then exit')
    ap.add_argument('--form')
    ap.add_argument('--left',action='store_true')
    ap.add_argument('--no-aura',action='store_true')
    ap.add_argument('--no-boxes',action='store_true')
    ap.add_argument('--native-clock',action='store_true')
    ap.add_argument('--out',type=Path,default=Path('combat_review.gif'))
    ap.add_argument('--draft',type=Path)
    ap.add_argument('--speed',type=float,default=.5)
    ap.add_argument('--fps',type=int,default=60)
    ap.add_argument('--zoom',type=float,help='Headless pixels per world unit')
    a=ap.parse_args(); root=a.root.resolve()
    renderer=(a.renderer or root/'tools/ambition_sprite2d_renderer').resolve()
    moves=(a.moves or root/f'game/ambition_content/assets/data/movesets/{a.fighter}.ron').resolve()
    with tempfile.TemporaryDirectory(prefix='combat-lab-') as tmp:
        lab=Lab(root,renderer,moves,a.entity,Path(tmp),a.rig_dir,fighter=a.fighter)
        if a.catalog_only:
            print(json.dumps(lab.catalog(),indent=2));return
        if a.review:
            review(lab,a.review,a.form or next(iter(lab.forms)),a.left,not a.no_aura,a.out,a.draft,not a.no_boxes,a.speed,a.fps,a.native_clock,a.zoom)
            return
        http=ThreadingHTTPServer(('127.0.0.1',a.port),handler(lab))
        print(f'Combat Lab: http://127.0.0.1:{http.server_port}/',flush=True)
        print('First encounter with each pose renders native parts; repeat frames are cached. Ctrl-C to stop.',flush=True)
        try: http.serve_forever()
        except KeyboardInterrupt: pass
        finally: http.server_close()


if __name__=='__main__': main()
