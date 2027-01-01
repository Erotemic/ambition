"""One scene authoring contract for the inspector UI and local agents.

Run `python scripts/asset_inspector.py scene help`. The existing scene JSON is
canonical; no generated index, Rust build, sprite publication or sidecar is
needed. All mutations are explicit batches. Render is read-only.
"""
from __future__ import annotations

import base64
import copy
from dataclasses import replace
from functools import lru_cache
import hashlib
import importlib
import io
import json
import math
from pathlib import Path
import re
import sys
import threading
from itertools import groupby

from .paths import replace_generated_file
from .scene_preview import Assets, CARD_AXES, Card, parse_scene, render, write
from .scenery_contact import settle, measure

NAME = re.compile(r'[a-zA-Z0-9][a-zA-Z0-9_-]{0,95}')
MAX_CARDS = 1024
MAX_PIXELS = 1920 * 1080
FIELDS = set(Card.__dataclass_fields__) - {'id', 'target', 'module', 'category', 'image'}
SETTINGS = {'resolution', 'camera', 'background', 'fog_color', 'fog_distance', 'fog_max', 'card_ambient', 'card_lights'}

# The same machine-readable contract is displayed by CLI help and in the UI.
CONTRACT = {
    'coordinates': 'X right, Y up, Z toward camera. Plane xy is frontal, xz is horizontal (texture top is -Z), zy is a side surface (texture right is +Z). Supports require XY cards at the same Z. Paint breaks same-depth ties. Anchor is normalized in the untrimmed frame: [0.5,1] bottom center, [0.5,0] top center.',
    'workflow': ['Quick agent path: scene assets QUERY, then scene compose NAME --input batch.json --out PREVIEW_DIR. Use create:true for a new scene; write:true explicitly saves after a successful preview.', 'assets: search by target ID; asset: inspect one target and its defaults', 'open an existing scene or new for a draft', 'edit with operations in order; no disk writes', 'render the returned document; inspect PNG and diagnostics', 'save explicitly with the revision returned by open/new; use null revision only for a new filename'],
    'actions': {
        'compose': {'name': 'my_scene', 'create': True, 'settings': {'camera': {'view_height': 600}}, 'operations': [], 'write': False, 'preview': {'resolution': [960,540]}},
        'list': {}, 'assets': {'query': 'noodle water', 'limit': 30},
        'asset': {'target': 'noodle_water_wave_cap'},
        'open': {'name': 'noodle_temple_sanctuary', 'world': 'noodle', 'room': 'noodly_nave'},
        'new': {'name': 'my_scene', 'settings': {'camera': {'target': [0, 0], 'view_height': 600}}},
        'edit': {'document': '<document returned by open/new/edit, or use name to read disk>', 'operations': [{'op': 'place', 'id': 'floor', 'target': 'noodle_sanctuary_pasta_foundation', 'pos': [0, -250, 0]}, {'op': 'place', 'id': 'column', 'target': 'noodle_sanctuary_rigatoni_column', 'pos': [0, 0, 0]}, {'op': 'snap', 'id': 'column', 'support': 'floor'}]},
        'geometry': {'name': 'noodle_temple_sanctuary', 'known': ['texture keys the caller holds']},
        'room_geometry': {'world': 'fantasy', 'room': 'intro_hobford', 'known': ['texture keys the caller holds']},
        'render': {'name': 'noodle_temple_sanctuary', 'resolution': [960, 540], 'yaw': 0, 'pitch': 0, 'time_ms': 0, 'hide': [], 'bands': [], 'density': 1},
        'save': {'name': 'my_scene', 'revision': None, 'document': '<edited document>'},
    },
    'operations': {
        'place': {'id': 'unique-id', 'target': 'registered source-ready target', 'pos': [0, 0, 0], 'optional': 'plane, scale, anchor, band, paint, opacity, tint, flip, repeat, row, frame, loop_frames, frame_ms (resolved defaults; no module needed)'},
        'set': {'id': 'existing-id', 'changes': {'pos': [30, 0, -100], 'scale': 1.2}},
        'snap': {'id': 'child', 'support': 'parent', 'optional': 'hanging (false), overlap (4), root_band (12), span ([left,right] in world X)'},
        'detach': {'id': 'child'}, 'remove': {'id': 'card (detach dependents first)'},
        'tile_rect': {'id': 'floor', 'target': 'noodle_cistern_masonry_tile', 'pos': [-200,-120,0], 'size': [400,96], 'scale': 0.5, 'optional': 'plane, band, paint, tint, opacity; pos is texture-local bottom-left; exact multiples of scaled tile dimensions; splits large rectangles automatically'},
        'liquid': {'id': 'pool', 'material': 'water (or soda, broth, butter, oil, lava)', 'pos': [0, -90, 0], 'size': [320,80], 'optional': 'instead of size specify tiles, rows and scale; band, paint, tint, opacity; pos Y is mean surface; exact width and depth, final body tile clipped; synchronized cap/body seam'},
        'settings': {'changes': {'camera': {'yaw': 18}, 'card_ambient': [0.8, 0.8, 0.8]}},
    },
    'notes': ['Source-ready planar cards only (XY, XZ or ZY). Existing scene files remain renderer-compatible. A saved support follows parent X movement and is re-settled after edits, including Y/Z and paint. Detach before setting a supported child to an independent depth.', 'Preview-only; no collision, runtime level or publication changes. Legacy solid/model and arbitrary image recipes are outside this editor. CLI render outputs scene.png, depth.png, pick.png, report.json. Browser preview selects the actual opaque topmost card.'],
}


@lru_cache(maxsize=8)
def shared_assets(repo, mode='source', density=1):
    """One frame loader per server process (and density), so a frame is
    produced once, not once per request. Restart the server after editing
    source art, as for any source change."""
    return Assets(Path(repo), scenes_dir(Path(repo)), mode, density)


def scenes_dir(repo):
    return repo / 'tools/ambition_editor/scenes'


def scene_path(repo, name):
    if not isinstance(name, str) or not NAME.fullmatch(name):
        raise ValueError('Use a scene filename stem containing only letters, digits, underscores or hyphens (no directory or .json).')
    path = scenes_dir(repo) / (name + '.json')
    if path.is_symlink():
        raise ValueError('Scene files may not be symlinks.')
    return path


def lookup(module, field, name, default=None):
    values = getattr(module,field,None)
    return values.get(name,default) if isinstance(values,dict) else default


_REGISTRY = threading.Lock()


def registry(repo):
    """The props and characters that a scene can use. The first call imports
    each target of the renderer (15 s). A call that comes meanwhile waits for it."""
    with _REGISTRY:
        return _registry(repo)


@lru_cache(maxsize=1)
def _registry(repo):
    sys.path.insert(0, str(repo / 'tools/ambition_sprite2d_renderer'))
    from ambition_sprite2d_renderer.registry.discovery import discover_module_targets
    result = discover_module_targets()
    available = {}
    for name, target in result.targets.items():
        if target.category not in ('props', 'characters') or not target.module_path:
            continue
        mod = importlib.import_module(target.module_path)
        if target.category == 'props':
            art = lookup(mod,'ART',name)
            spec = lookup(mod,'SPECS',name)
            metadata = lookup(mod,'SCENE_ASSETS',name)
            if art is None and ((spec is None and metadata is None) or not hasattr(mod, 'source_frame')):
                continue
            if art is not None and not hasattr(art, 'assemble') and not hasattr(mod, 'source_frame'):
                continue
        elif getattr(mod, 'TARGET_NAME', None) != name or not hasattr(mod, 'published_frame'):
            continue
        available[name] = (target, mod)
    return available, result.failures


@lru_cache(maxsize=1)
def prop_roles(repo):
    from ambition_sprite2d_renderer.core.equivalence import parse_ron
    from .tables import files, prop_sheets_text
    p = repo / 'game/ambition_content/assets/data/prop_sheets.ron'
    if not files(p): return {}
    return {name: ('backdrop' if fields.get('backdrop') else 'foreground' if fields.get('over') == 'Cast' else 'middle')
            for name,fields in parse_ron(prop_sheets_text(p)).items() if isinstance(fields,dict)}


def asset(repo, name, *, exact=False):
    targets, failures = registry(repo)
    if name not in targets:
        similar = [n for n in targets if isinstance(name, str) and name.lower() in n.lower()][:8]
        raise ValueError(f'{name}: no registered source-frame adapter. Search assets for an alternative. Matches: {similar}. Registry import failures: {len(failures)}.')
    target, mod = targets[name]
    spec = lookup(mod,'SPECS',name)
    art = lookup(mod,'ART',name)
    metadata = lookup(mod,'SCENE_ASSETS',name,{})
    size = metadata.get('size') or getattr(art, 'size', None) or getattr(spec, 'size', None)
    count, ms = 1, 120
    role = lookup(mod,'ROLES',name,getattr(spec,'role','middle'))
    if spec is not None and hasattr(mod, 'source_frame'):
        if size is None and isinstance(spec, tuple):
            size = spec[0]
        count = getattr(spec, 'frame_count', getattr(mod, 'FRAMES', 1))
        ms = getattr(spec, 'frame_ms', getattr(mod, 'FRAME_MS', 120))
    count = metadata.get('idle_frames', count)
    ms = metadata.get('frame_ms', ms)
    if target.category == 'props':
        registered = prop_roles(repo).get(name)
        if registered is not None: role = registered
    if target.category == 'characters':
        count = next((n for row, n, _ in mod.ROWS if row == 'idle'), 1)
        ms = next((ms for row, _, ms in mod.ROWS if row == 'idle'), 120)
    defaults = dict(module=target.module_path.rsplit('.', 1)[-1], category=target.category,
                    anchor=[.5, 0 if getattr(spec, 'anchor', '') == 'top' else 1],
                    band={'backdrop': 'background', 'foreground': 'foreground'}.get(role, 'scenery'))
    # Animation is opt-in for characters; props use their actual declared idle metadata.
    if target.category == 'props' and count > 1 and metadata.get('auto_loop',True):
        defaults.update(loop_frames=count, frame_ms=ms)
    if exact and size is None:
        frame = shared_assets(repo)(Card(id='inspect', target=name, pos=(0,0,0), **defaults))
        size = frame.logical_size or frame.image.size
    return dict(target=name, size=list(size) if size is not None else None, role=role,
                idle_frames=count, frame_ms=ms, defaults=defaults,
                source=str(Path(mod.__file__).relative_to(repo)),
                inspector_query=name, preview_mode='source')


def search_assets(repo, query='', limit=30):
    if not isinstance(query, str) or type(limit) is not int or not 1 <= limit <= 200:
        raise ValueError('Search requires text and a limit from 1 to 200.')
    available, failures = registry(repo)
    words = query.lower().replace('-', '_').split()
    matches = sorted(n for n in available if all(w in n.lower() for w in words))
    return {'assets': [asset(repo, n) for n in matches[:limit]], 'total': len(matches),
            'registry_failures': list(failures), 'scope': 'registered targets with source-frame adapters'}


def read(repo, name):
    path = scene_path(repo, name)
    if not path.is_file():
        raise ValueError(f'Scene {name} does not exist. Use new to create a draft.')
    content = path.read_bytes()
    doc = json.loads(content)
    # No attempt to infer relationships from visual overlap. Import only explicit
    # existing measurements, as constraints, when a legacy recipe is opened.
    legacy = path.with_name(path.stem + '_contacts.json')
    if 'supports' not in doc and legacy.is_file() and not legacy.is_symlink():
        data = json.loads(legacy.read_text())
        if isinstance(data, list):
            doc['supports'] = [dict(child=r['child'], support=r['support'], hanging=r.get('hanging', False),
                                    root_band=r.get('root_band', 12), span=r.get('span'), overlap=4)
                               for r in data if isinstance(r, dict) and 'child' in r and 'support' in r]
    return {'name': name, 'document': doc, 'revision': hashlib.sha256(content).hexdigest()}


def new(repo, name, settings):
    scene_path(repo, name)
    doc = {'version': 1, 'camera': {'target': [0,0], 'view_height': 540}, 'resolution': [1440,810],
           'cards': [], 'supports': []}
    change_settings(doc, settings)
    validate(repo, doc)
    return {'name': name, 'document': doc, 'revision': None}


def change_settings(doc, changes):
    if set(changes) - SETTINGS:
        raise ValueError(f'Unknown scene settings: {sorted(set(changes)-SETTINGS)}')
    for key, value in changes.items():
        if key == 'camera':
            doc['camera'].update(value)
        else:
            doc[key] = value


def card_ids(doc):
    return {c['id']: c for c in doc['cards']}


def constraints(doc):
    relations = doc.get('supports', [])
    if not isinstance(relations, list):
        raise ValueError('supports must be a list of attachment relationships')
    by_id = card_ids(doc)
    by_child = {}
    for r in relations:
        if set(r) - {'child','support','hanging','overlap','root_band','span'}:
            raise ValueError('Unknown support field. See scene help.')
        child, support = r['child'], r['support']
        if child not in by_id or support not in by_id:
            raise ValueError(f'{child}: missing child or support {support}')
        if any(by_id[k].get('plane','xy') != 'xy' for k in (child,support)):
            raise ValueError('Support contacts require XY cards; detach before changing plane')
        if child in by_child:
            raise ValueError(f'{child}: only one support is permitted; detach first')
        if type(r.get('hanging',False)) is not bool:
            raise ValueError('hanging must be a boolean')
        for key, default, lo in (('overlap',4,0),('root_band',12,.001)):
            value = r.get(key,default)
            if type(value) not in (int,float) or not math.isfinite(value) or not lo <= value <= 500:
                raise ValueError(f'Invalid support {key}')
        span=r.get('span')
        if span is not None and (len(span)!=2 or not all(math.isfinite(x) for x in span) or span[0]>=span[1]):
            raise ValueError('span must be increasing world X coordinates')
        by_child[child]=r
    ordered=[]; visiting=set(); done=set()
    def visit(child):
        if child in visiting:
            raise ValueError(f'Support cycle at {child}')
        if child in done or child not in by_child:
            return
        visiting.add(child); r=by_child[child]; visit(r['support'])
        visiting.remove(child); done.add(child); ordered.append(r)
    for child in by_child: visit(child)
    return ordered


def validate(repo, doc):
    if doc.get('solids'):
        raise ValueError('Scene editor supports planar cards only; use the existing scene_preview CLI for solid studies.')
    scene = parse_scene(doc)
    if len(scene.cards)>MAX_CARDS or math.prod(scene.resolution)>MAX_PIXELS:
        raise ValueError(f'Editor limit: {MAX_CARDS} cards and {MAX_PIXELS} output pixels.')
    for card in scene.cards:
        if card.image:
            raise ValueError(f'{card.id}: arbitrary image paths are not supported by this editor')
        if card.target is None or not isinstance(card.target,str):
            raise ValueError(f'{card.id}: choose a registered target')
        info = asset(repo, card.target)
        if (card.module,card.category)!=(info['defaults']['module'],info['defaults']['category']):
            raise ValueError(f'{card.id}: target/module mismatch; use place with the target ID alone')
        if card.loop_frames and card.loop_frames>info['idle_frames'] and not card.target.startswith('noodle_sway_'):
            raise ValueError(f'{card.id}: animation requests more frames than declared')
    constraints(doc)
    return scene


def reflow(repo, doc, affected):
    ordered=constraints(doc)
    load=shared_assets(repo)
    by_id=card_ids(doc)
    reports=[]
    for r in ordered:
        c,s=by_id[r['child']],by_id[r['support']]
        options=dict(hanging=r.get('hanging',False),root_band=r.get('root_band',12),span=r.get('span'))
        if r['child'] in affected or r['support'] in affected:
            settled,report=settle(Card(**c),Card(**s),load,overlap=r.get('overlap',4),**options)
            c['pos']=list(settled.pos); c['paint']=settled.paint
            affected.add(c['id'])
        else:
            report=measure(Card(**c),Card(**s),load,**options)
        reports.append(report)
    return reports


def move_dependents(doc, parent, dx):
    if not dx: return
    by_id=card_ids(doc)
    for r in constraints(doc):
        if r['support']==parent:
            child=by_id[r['child']]
            child['pos'][0]+=dx
            if r.get('span') is not None: r['span']=[v+dx for v in r['span']]
            move_dependents(doc,child['id'],dx)


def place(repo, doc, operation):
    data=dict(operation); data.pop('op',None)
    name=data.pop('target'); identity=data.pop('id')
    if not isinstance(identity,str) or not NAME.fullmatch(identity) or identity in card_ids(doc):
        raise ValueError(f'{identity}: choose a unique card ID (letters, digits, underscores, hyphens)')
    if set(data)-FIELDS-{'pos'}:
        raise ValueError(f'Unsupported placement fields: {sorted(set(data)-FIELDS-{"pos"})}')
    info=asset(repo,name)
    card=dict(id=identity,target=name,**info['defaults']); card.update(data)
    Card(**card)
    doc['cards'].append(card)


def tile_rect(repo, doc, operation):
    data=dict(operation);data.pop('op');identity=data.pop('id');target=data.pop('target')
    x,y,z=data.pop('pos');w,h=data.pop('size');scale=data.pop('scale',1)
    plane=data.pop('plane','xy')
    if plane not in CARD_AXES:
        raise ValueError('tile_rect plane must be xy, xz or zy')
    right,up=CARD_AXES[plane]
    if set(data)-{'band','paint','tint','opacity'}:
        raise ValueError('tile_rect allows plane, band, paint, tint and opacity')
    if not all(math.isfinite(v) and v>0 for v in (w,h,scale)):
        raise ValueError('tile_rect requires positive size and scale')
    tw,th=(v*scale for v in asset(repo,target,exact=True)['size'])
    nx,ny=round(w/tw),round(h/th)
    if nx<1 or ny<1 or not math.isclose(nx*tw,w,abs_tol=1e-6) or not math.isclose(ny*th,h,abs_tol=1e-6):
        raise ValueError(f'{identity}: size must be exact multiples of the scaled tile size {tw:g} x {th:g}')
    if math.ceil(nx/32)*math.ceil(ny/32)+len(doc['cards'])>MAX_CARDS:
        raise ValueError('Rectangle would exceed the scene card limit')
    for iy in range(0,ny,32):
        for ix in range(0,nx,32):
            name=identity if nx<=32 and ny<=32 else f'{identity}-{ix}-{iy}'
            pos=[p+ix*tw*r+iy*th*u for p,r,u in zip((x,y,z),right,up)]
            place(repo,doc,dict(data,id=name,target=target,pos=pos,plane=plane,anchor=[0,1],scale=scale,repeat=[min(32,nx-ix),min(32,ny-iy)]))


def liquid(repo, doc, operation):
    registry(repo)
    from ambition_sprite2d_renderer.targets.props import noodle_liquid_loops as liquid_art
    data=dict(operation); data.pop('op'); identity=data.pop('id'); material=data.pop('material')
    x,y,z=data.pop('pos')
    depth=None
    if 'size' in data:
        if set(data)&{'tiles','rows','scale'}: raise ValueError('Specify liquid size or tiles/rows/scale, not both')
        width,depth=data.pop('size')
        if not all(math.isfinite(v) and v>0 for v in (width,depth)): raise ValueError('Liquid size must be positive')
        tiles=max(1,math.ceil(width/liquid_art.PERIOD),math.floor(width*(liquid_art.CAP_HEIGHT-liquid_art.WATERLINE)/(liquid_art.PERIOD*depth))+1);scale=width/(tiles*liquid_art.PERIOD)
        rows=max(1,math.ceil((depth-(liquid_art.CAP_HEIGHT-liquid_art.WATERLINE)*scale)/(liquid_art.BODY_HEIGHT*scale)))
    else:
        tiles=data.pop('tiles');rows=data.pop('rows',1);scale=data.pop('scale',1)
    if material not in ('water','soda','broth','butter','oil','lava') or type(tiles) is not int or type(rows) is not int or not 1<=tiles<=32 or not 1<=rows<=32:
        raise ValueError('liquid requires a supported material, 1-32 tiles and 1-32 rows')
    if set(data)-{'band','paint','tint','opacity'}:
        raise ValueError('liquid allows only band, paint, tint, opacity in addition to the required fields and scale')
    seam=y-(liquid_art.CAP_HEIGHT-liquid_art.WATERLINE)*scale
    for suffix,yy,repeat in (('body',seam-rows*liquid_art.BODY_HEIGHT*scale,[tiles,rows]),('wave_cap',seam,[tiles,1])):
        card=dict(data,id=identity+('-cap' if suffix=='wave_cap' else '-body'),target=f'noodle_{material}_{suffix}',pos=[x,yy,z],scale=scale,repeat=repeat,anchor=[.5,1])
        if suffix=='body' and depth is not None:
            visible=(depth-(liquid_art.CAP_HEIGHT-liquid_art.WATERLINE)*scale)/(rows*liquid_art.BODY_HEIGHT*scale)
            card['clip_rect']=[0,0,1,min(1.,visible)]
        place(repo,doc,card)


def edit(repo, document, operations):
    if not isinstance(operations,list) or len(operations)>300:
        raise ValueError('operations must be a list of at most 300 edits')
    doc=copy.deepcopy(document); doc.setdefault('supports',[]); affected=set()
    # Validate the existing draft before using it as a base.
    validate(repo,doc)
    for i, operation in enumerate(operations):
        try:
            op=operation['op']; by_id=card_ids(doc)
            if op=='place': place(repo,doc,operation)
            elif op=='liquid': liquid(repo,doc,operation)
            elif op=='tile_rect': tile_rect(repo,doc,operation)
            elif op=='settings': change_settings(doc,operation['changes'])
            elif op=='set':
                card=by_id[operation['id']]; changes=operation['changes']
                if set(changes)-FIELDS-{'pos'}:
                    raise ValueError('set changes placement fields only; use remove/place to replace a target')
                if 'pos' in changes:
                    dx=changes['pos'][0]-card['pos'][0]
                    for r in doc['supports']:
                        if r['child']==card['id'] and r.get('span') is not None:
                            r['span']=[v+dx for v in r['span']]
                    move_dependents(doc,card['id'],dx)
                card.update(changes); Card(**card)
                if set(changes)&{'pos','scale','anchor','flip','repeat','row','frame','paint','clip_rect'}: affected.add(card['id'])
            elif op=='snap':
                child=operation['id']; support=operation['support']
                relation=dict(child=child,support=support,**{k:v for k,v in operation.items() if k not in ('op','id','support')})
                doc['supports']=[r for r in doc['supports'] if r['child']!=child]+[relation]
                constraints(doc);affected.add(child)
            elif op=='detach':
                if operation['id'] not in by_id: raise ValueError('Unknown card ID')
                doc['supports']=[r for r in doc['supports'] if r['child']!=operation['id']]
            elif op=='remove':
                identity=operation['id']
                if identity not in by_id: raise ValueError('Unknown card ID')
                if any(r['support']==identity for r in doc['supports']):
                    raise ValueError('Detach or remove dependent cards before removing their support')
                doc['supports']=[r for r in doc['supports'] if r['child']!=identity]
                doc['cards'].remove(by_id[identity])
            else: raise ValueError(f'Unknown operation {op}; see scene help')
        except (KeyError,TypeError,ValueError,IndexError) as error:
            raise ValueError(f'Operation {i+1} ({operation}): {error}') from error
    validate(repo,doc)
    reports=reflow(repo,doc,affected)
    validate(repo,doc)
    return {'document':doc,'contacts':reports,'card_count':len(doc['cards'])}


def png_data(image):
    f=io.BytesIO(); image.save(f,format='PNG')
    return 'data:image/png;base64,'+base64.b64encode(f.getvalue()).decode('ascii')


def preview(repo, doc, options, out=None):
    scene=validate(repo,doc)
    camera={k:options[k] for k in ('yaw','pitch','projection') if k in options}
    size=tuple(options.get('resolution',scene.resolution))
    scene=replace(scene,camera=replace(scene.camera,**camera),resolution=size)
    if math.prod(size)>MAX_PIXELS: raise ValueError('Preview resolution exceeds editor limit')
    load=shared_assets(repo,'source',options.get('density',1))
    result=render(scene,load,hide=options.get('hide',[]),bands=options.get('bands',[]),time_ms=options.get('time_ms',0))
    contacts=[]
    by_id={c.id:c for c in scene.cards}
    for r in constraints(doc):
        try:
            contacts.append(measure(by_id[r['child']],by_id[r['support']],load,hanging=r.get('hanging',False),root_band=r.get('root_band',12),span=r.get('span')))
        except ValueError as error:
            contacts.append({'child':r['child'],'support':r['support'],'error':str(error)})
    result.report['contacts']=contacts
    if out is not None:
        write(result,out)
        return {'output':str(out.resolve()),'image':str((out/'scene.png').resolve()),'report':str((out/'report.json').resolve()),'card_count':len(scene.cards),'contacts':contacts}
    return {'image':png_data(result.image),'pick':png_data(result.pick),'depth':png_data(result.depth),'report':result.report}


def _alpha(frame):
    """The frame's alpha as rows of bytes, cached on the frame."""
    cached = getattr(frame, '_alpha_rows', None)
    if cached is None:
        im = frame.image.getchannel('A')
        cached = (im.size, im.tobytes())
        object.__setattr__(frame, '_alpha_rows', cached)
    return cached


def _card_box(card, frame):
    """World size of the card's drawn image (repeat included) and its frame size."""
    lw, lh = frame.logical_size or frame.image.size
    nx, ny = card.repeat
    return (lw * nx, lh * ny), (lw, lh)


def _opaque_at(card, frame, wx, wy):
    """Whether the XY card's art is opaque at world (wx, wy)."""
    (w, h), (lw, lh) = _card_box(card, frame)
    corners = card.corners((w, h))
    left, top = corners[0][0], corners[0][1]
    sw, sh = w * card.scale, h * card.scale
    u, v = (wx - left) / sw, (top - wy) / sh
    if not (0 <= u < 1 and 0 <= v < 1):
        return False
    if card.flip:
        u = 1 - u
    if card.clip_rect is not None:
        x0, y0, x1, y1 = card.clip_rect
        if not (x0 <= u < x1 and y0 <= v < y1):
            return False
    nx, ny = card.repeat
    u, v = (u * nx) % 1, (v * ny) % 1
    (iw, ih), data = _alpha(frame)
    return data[min(ih - 1, int(v * ih)) * iw + min(iw - 1, int(u * iw))] >= 128


def unsupported(scene, load, frames=None, *, sky=('sky',), reach=60.0, below=6.0):
    """`[{id, foot, kind, gap}]` for each XY card whose foot rests on nothing
    at its own depth. `kind` is `floating` when no card behind it holds the
    foot at all, or `loose` when only ground more than `reach` behind it
    does (`gap`): it stands only for the authored camera, and slides off its
    ground when the camera moves or the card is carried into a room.

    Ground (art whose foot is a wide solid cut, a landform: the game
    continues it down) and sky cards are not tested, nor hanging art (art
    from the top of its frame that does not stand on its foot)."""
    cards = [c for c in scene.cards if c.plane == 'xy']
    if frames is None:
        frames = {}
        for c in cards:
            try:
                frames[c.id] = load(c)
            except ValueError:
                pass
    out = []
    for c in cards:
        if c.band in sky or c.id not in frames:
            continue
        frame = frames[c.id]
        (iw, ih), data = _alpha(frame)
        sample = range(0, iw, max(1, iw // 64))
        rows = [r for r in range(ih) if any(data[r * iw + x] >= 128 for x in sample)]
        if not rows:
            continue
        top_row, low_row = rows[0], rows[-1]
        if top_row <= 0.02 * ih and low_row < 0.9 * ih:
            continue  # hanging
        # Ground: a row near the art's foot opaque across 40% of the frame.
        if any(sum(data[r * iw + x] >= 250 for x in range(iw)) >= 0.4 * iw
               for r in range(low_row, max(-1, low_row - int(0.06 * ih) - 1), -1)):
            continue
        (w, h), _ = _card_box(c, frame)
        corners = c.corners((w, h))
        left, top = corners[0][0], corners[0][1]
        sw, sh = w * c.scale, h * c.scale
        # Foot points: the lowest opaque texels of the columns that reach
        # within 3% of the art's lowest row.
        feet = []
        for x in range(0, iw, max(1, iw // 24)):
            low = next((r for r in range(ih - 1, -1, -1) if data[r * iw + x] >= 128), None)
            if low is not None and low >= low_row - 0.03 * ih:
                u = (x + 0.5) / iw
                if c.flip:
                    u = 1 - u
                feet.append((left + u * sw, top - (low + 1) / ih * sh))
        if not feet:
            continue
        z = c.pos[2]
        behind = sorted((g for g in cards if g.id != c.id and g.id in frames and g.pos[2] <= z + 1),
                        key=lambda g: -g.pos[2])

        def holder(fx, fy):
            for g in behind:
                if any(_opaque_at(g, frames[g.id], fx, fy - dy) for dy in (0.0, below / 2, below)):
                    return g
            return None

        holders = [holder(*f) for f in feet]
        if sum(g is not None and z - g.pos[2] <= reach for g in holders) * 2 >= len(feet):
            continue
        loose = [f for f, g in zip(feet, holders) if g is None or z - g.pos[2] > reach]
        nearest = [z - g.pos[2] for g in holders if g is not None]
        entry = {'id': c.id, 'foot': [round(sum(f[0] for f in loose) / len(loose), 1), round(min(f[1] for f in loose), 1), z]}
        if sum(g is not None for g in holders) * 2 >= len(feet):
            entry.update(kind='loose', gap=round(min(nearest), 1))
        else:
            entry.update(kind='floating')
        out.append(entry)
    return out


def geometry(repo, doc, known=()):
    """What a browser needs to draw the scene itself: each XY/XZ/ZY card's
    world corners, texture key, repeat, flip, clip, tint and opacity, the
    scene's camera, light and fog, the frames whose keys `known` lacks (PNG
    data URLs), and the cards whose foot rests on nothing (`unsupported`)."""
    # Viewing is lenient: a card the registry cannot draw is listed, and the
    # rest of the scene is still shown.
    if doc.get('solids'):
        raise ValueError('Scene editor supports planar cards only; use the existing scene_preview CLI for solid studies.')
    scene = parse_scene(doc)
    load = shared_assets(repo)
    cards, textures, skipped, frames = [], {}, [], {}
    for card in scene.cards:
        try:
            frame = load(card)
        except (ValueError, KeyError, ImportError, AttributeError) as error:
            skipped.append({'id': card.id, 'error': str(error)})
            continue
        frames[card.id] = frame
        (w, h), _ = _card_box(card, frame)
        key = f'{card.target or card.image}|{card.row}|{card.frame}'
        if key not in known and key not in textures:
            textures[key] = png_data(frame.image)
        cards.append({
            'id': card.id, 'band': card.band, 'paint': card.paint, 'plane': card.plane,
            'corners': [list(map(float, p)) for p in card.corners((w, h))],
            'texture': key, 'repeat': list(card.repeat), 'flip': card.flip,
            'clip': list(card.clip_rect) if card.clip_rect else None,
            'tint': card.tint, 'opacity': card.opacity,
        })
    return {
        'camera': scene.camera.__dict__, 'resolution': list(scene.resolution),
        'background': list(scene.background) if getattr(scene, 'background', None) else None,
        'fog': {'color': scene.fog_color, 'distance': scene.fog_distance, 'max': scene.fog_max},
        'ambient': list(scene.card_ambient), 'cards': cards, 'textures': textures,
        'skipped': skipped, 'solids': len(scene.solids),
        'unsupported': unsupported(scene, load, frames),
    }


ROOM_TABLE = 'game/ambition_map_assets/ambition_content/room_scenery.json'


def scenery_rows(repo):
    """The rooms the scenery transfer dresses: room id -> its row."""
    path = Path(repo) / ROOM_TABLE
    if not path.is_file():
        return {}
    return {row['room']: row for row in json.loads(path.read_text()).get('rooms', [])}


def rooms_using(repo, recipe):
    """`[{world, room}]` of the rooms whose scenery comes from `recipe`."""
    return [{'world': Path(row['world']).stem, 'room': room}
            for room, row in scenery_rows(repo).items() if row.get('recipe') == recipe]


def _world_path(repo, world):
    """The LDtk file of world `world` (its stem)."""
    if not NAME.fullmatch(world):
        raise ValueError(f'Invalid world name {world!r}')
    for root in ('game/ambition_map_assets', 'game'):
        found = sorted((Path(repo) / root).rglob(f'worlds/{world}.ldtk'))
        if found:
            return found[0]
    raise ValueError(f'No world {world!r}')


def _rgb(text, default=(1.0, 1.0, 1.0)):
    if not text or not str(text).startswith('#') or len(str(text)) != 7:
        return list(default)
    n = int(str(text)[1:], 16)
    return [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255]


def _read_room(repo, world, room_id, ldtk=None):
    tool = Path(__file__).resolve().parents[3] / 'tools' / 'ambition_ldtk_tools'
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools import room_model

    # Through the one room model: the room's cards from the world's card
    # file, parsed once per version of the files. Read-only.
    document = room_model.project(Path(ldtk) if ldtk else _world_path(repo, world))
    level = next((l for l in document.get('levels', []) if l.get('identifier') == room_id), None)
    if level is None:
        raise ValueError(f'No room {room_id!r} in {world}')
    return document, level


def _room_overlay(document, level, origin=(0, 0), depth=0):
    tool = Path(__file__).resolve().parents[3] / 'tools' / 'ambition_ldtk_tools'
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools.room_support.geometry import ONE_WAY_VALUES, SOLID_VALUES, RoomGeometry

    geometry = RoomGeometry.of(document, level)
    ox, oy = origin
    overlay = []

    def add(kind, x, y, w, h):
        overlay.append({'kind': kind, 'rect': [x - ox, oy - y, w, h], 'z': depth})

    add('room', 0, 0, geometry.width, geometry.height)
    if 'Collision' in geometry.layers:
        cells, width, height, size = geometry.layers['Collision']
        kinds = {value: 'Solid' if name in SOLID_VALUES else 'OneWayPlatform'
                 for value, name in geometry.names['Collision'].items()
                 if name in SOLID_VALUES or name in ONE_WAY_VALUES}
        for y in range(height):
            x = 0
            for kind, run in groupby(kinds.get(value) for value in cells[y * width:(y + 1) * width]):
                length = sum(1 for _ in run)
                if kind:
                    add(kind, x * size, y * size, length * size, size)
                x += length

    surfaces = {'solid': 'Solid', 'one-way': 'OneWayPlatform'}
    for entity in geometry.entities:
        kind = surfaces.get(entity.surface)
        if entity.identifier in ('LoadingZone', 'EdgeExit'):
            kind = 'LoadingZone'
        if kind:
            rect = entity.rect
            add(kind, rect.x0, rect.y0, rect.w, rect.h)
    return overlay


def room_geometry(repo, world, room_id, known=(), ldtk=None):
    """Read a room's placed cards and overlay in room coordinates. `ldtk`: read
    this world file instead of the room's (a staged copy, before an apply)."""
    document, level = _read_room(repo, world, room_id, ldtk)
    load = shared_assets(repo)
    cards, textures, skipped = [], {}, []
    W, H = level['pxWid'], level['pxHei']
    for layer in level.get('layerInstances') or []:
        for e in layer.get('entityInstances') or []:
            if e.get('__identifier') != 'SceneryCard':
                continue
            (x, y), w, h = e['px'], e.get('width', 0), e.get('height', 0)
            f = {fi['__identifier']: fi.get('__value') for fi in e.get('fieldInstances') or []}
            try:
                info = asset(repo, f['kind'])
                defaults = info['defaults']
                card = Card(id=f.get('id') or e.get('iid'), target=f['kind'], pos=(0, 0, 0), module=defaults.get('module'),
                            category=defaults.get('category', 'props'), row='idle', frame=int(f.get('frame') or 0))
                frame = load(card)
            except (ValueError, KeyError, ImportError, AttributeError) as error:
                skipped.append({'id': f.get('id'), 'error': str(error)})
                continue
            if f.get('box'):
                x, y, w, h = (float(v) for v in str(f['box']).split(','))
            depth = float(f.get('depth') or 0)
            plane = f.get('plane') or 'xy'

            def point(u, v):
                if plane == 'xz':
                    return [x + u * w, -y, depth - (1 - v) * h]
                if plane == 'zy':
                    return [x, -(y + v * h), depth + u * w]
                return [x + u * w, -(y + v * h), depth]

            key = f"{f['kind']}|idle|{int(f.get('frame') or 0)}"
            if key not in known and key not in textures:
                textures[key] = png_data(frame.image)
            haze = _rgb(f.get('haze_color'), (0, 0, 0)) + [float(f.get('haze') or 0)]
            cards.append({
                'id': f.get('id'), 'band': 'room', 'paint': int(f.get('paint') or 0), 'plane': plane,
                'corners': [point(0, 0), point(1, 0), point(1, 1), point(0, 1)],
                'texture': key, 'repeat': [int(f.get('repeat_x') or 1), int(f.get('repeat_y') or 1)],
                'flip': bool(f.get('flip_x')),
                'clip': [float(v) for v in str(f['clip']).split(',')] if f.get('clip') else None,
                'tint': f.get('tint') or '#ffffff', 'opacity': float(f.get('opacity') if f.get('opacity') is not None else 1),
                'haze': haze, 'skirt': float(f.get('skirt') or 0),
            })
    row = scenery_rows(repo).get(room_id) or {}
    return {
        'room': room_id, 'world': world, 'study': row.get('recipe'),
        'camera': {'target': [W / 2, -H / 2], 'view_height': min(H, 1000), 'fov': 22, 'yaw': 0, 'pitch': 0,
                   'projection': 'perspective', 'near': 1},
        'resolution': [1600, 900], 'background': [level.get('__bgColor') or '#2b2f36'] * 2,
        'fog': {'color': '#000000', 'distance': 1e9, 'max': 0}, 'ambient': [1, 1, 1],
        'cards': cards, 'textures': textures, 'skipped': skipped, 'solids': 0,
        'overlay': _room_overlay(document, level),
        'unsupported': [],
    }


class Conflict(ValueError): pass


def request(repo, data, *, out=None):
    if not isinstance(data,dict): raise ValueError('Request must be a JSON object')
    repo=Path(repo).resolve(); action=data.get('action')
    if action=='help': return CONTRACT
    if action=='list':
        names=[]; unsupported=[]; errors=[]
        for p in sorted(scenes_dir(repo).glob('*.json')):
            if p.is_symlink() or p.stem.endswith('_contacts'): continue
            try:
                doc=json.loads(p.read_text())
                if isinstance(doc,dict) and 'cards' in doc:
                    (unsupported if doc.get('solids') or any(c.get('image') for c in doc['cards']) else names).append(p.stem)
            except (ValueError,OSError,TypeError) as e: errors.append(f'{p.name}: {e}')
        return {'scenes':names,'unsupported':unsupported,'errors':errors}
    if action=='assets': return search_assets(repo,data.get('query',''),data.get('limit',30))
    if action=='asset':
        result=asset(repo,data['target'],exact=True)
        if data.get('thumbnail',False):
            frame=shared_assets(repo)(Card(id='inspect',target=data['target'],pos=(0,0,0),**result['defaults']))
            im=frame.image.copy(); im.thumbnail((320,320)); result['thumbnail']=png_data(im)
        return result
    if action=='geometry':
        base=read(repo,data['name']) if 'document' not in data else {'document':data['document']}
        return geometry(repo,base['document'],set(data.get('known',())))
    if action=='room_geometry':
        return room_geometry(repo,data['world'],data['room'],set(data.get('known',())))
    if action=='open':
        opened=read(repo,data['name'])
        rooms = rooms_using(repo, data['name'])
        if 'room' in data:
            world, room = data['world'], data['room']
            if {'world': world, 'room': room} not in rooms:
                raise ValueError(f'{world}/{room} does not use {data["name"]}')
            document, level = _read_room(repo, world, room)
            placement = scenery_rows(repo)[room]
            opened['overlay'] = _room_overlay(document, level, placement['origin'], placement.get('plane_z', 0))
        return opened | {'rooms': rooms}
    if action=='new': return new(repo,data['name'],data.get('settings',{}))
    if action in ('edit','render'):
        base=read(repo,data['name']) if 'document' not in data else {'document':data['document']}
        if action=='edit': return base | edit(repo,base['document'],data['operations'])
        return preview(repo,base['document'],data,out=out)
    if action=='compose':
        if out is None: raise ValueError('compose is a CLI batch operation; use edit/render/save for the browser')
        name=data['name']
        if any(type(data.get(k,False)) is not bool for k in ('create','write')): raise ValueError('create and write must be JSON booleans')
        base=new(repo,name,data.get('settings',{})) if data.get('create',False) else read(repo,name)
        if data.get('create',False) and scene_path(repo,name).exists():
            raise Conflict(f'{name} already exists; omit create to edit it')
        edited=edit(repo,base['document'],data.get('operations',[]))
        doc=edited['document']
        options=data.get('preview',{})
        rendered=preview(repo,doc,options,out=out)
        draft=out/'draft.json'; draft.write_text(json.dumps(doc,indent=2,allow_nan=False)+'\n')
        result=dict(rendered,draft=str(draft.resolve()),name=name,saved=False,revision=base['revision'])
        if data.get('write',False):
            saved=request(repo,{'action':'save','name':name,'revision':base['revision'],'document':doc})
            result.update(saved=True,revision=saved['revision'],path=saved['path'])
        return result
    if action=='save':
        name=data['name']; path=scene_path(repo,name); doc=data['document']; expected=data['revision']
        old=hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None
        if expected!=old: raise Conflict(f'{name}: file changed or already exists. Reopen it before saving; no files changed.')
        # Save exactly the previewed positions, never silently re-settle on save.
        scene=validate(repo,doc)
        by_id={c.id:c for c in scene.cards};load=shared_assets(repo)
        for r in constraints(doc):
            report=measure(by_id[r['child']],by_id[r['support']],load,hanging=r.get('hanging',False),root_band=r.get('root_band',12),span=r.get('span'))
            if report['coverage']<.98 or report['max_gap']>.75:
                raise ValueError(f"{r['child']}: support no longer matches; edit/snap before saving ({report})")
        serialized=(json.dumps(doc,indent=2,allow_nan=False)+'\n').encode()
        replace_generated_file(path,serialized)
        return {'name':name,'revision':hashlib.sha256(serialized).hexdigest(),'path':str(path.relative_to(repo)),'card_count':len(doc['cards'])}
    raise ValueError('Unknown scene action. Run scene help.')


def cli(repo,args):
    try:
        if args.action=='request':
            if not args.value: raise ValueError('scene request needs a JSON path or - for stdin')
            data=json.load(sys.stdin) if args.value=='-' else json.loads(Path(args.value).read_text())
        else:
            data=json.loads(args.input.read_text()) if args.input else {}
            if isinstance(data,list) and args.action=='edit': data={'operations':data}
            data['action']=args.action
            if args.value is not None:
                data[{'assets':'query','asset':'target'}.get(args.action,'name')]=args.value
        out=(args.out or repo/'.agent/scene_previews/authoring') if data.get('action') in ('render','compose') else None
        if data.get('action')=='asset' and args.out:
            data['thumbnail']=True
            result=request(repo,data)
            args.out.mkdir(parents=True,exist_ok=True)
            (args.out/'asset.png').write_bytes(base64.b64decode(result.pop('thumbnail').split(',',1)[1]))
            result['image']=str((args.out/'asset.png').resolve())
        else: result=request(repo,data,out=out)
        print(json.dumps(result,indent=2,allow_nan=False))
        return 0
    except (OSError,ValueError,TypeError,KeyError,IndexError,ImportError) as error:
        print(json.dumps({'error':str(error),'hint':'Run python scripts/asset_inspector.py scene help'}),file=sys.stderr)
        return 1
