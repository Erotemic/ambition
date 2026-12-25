"""Smoke: audit a single placement across camera samples."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

import audit
from sea.room import room_records
from sea.driver import audit_render
from asset_index import scene_preview as sp

calib = json.loads((HERE / 'calibration.json').read_text())
annotations = audit.load_annotations()
place = calib[0]
print('placement:', place['room'], place['iid'], place['kind'], 'hypothesis:', place['hypothesis'])

room = room_records(REPO, 'fantasy', place['room'])
ann = annotations[place['kind']]
idx = next(i for i, c in enumerate(room['cards']) if c.iid == place['iid'])
rec = room['cards'][idx]
print('card:', rec.box, 'depth', rec.depth, 'image', rec.image.size if rec.image else None)

gaps = {(c['room'], c['iid']): c['gap'] for c in json.loads((HERE / 'candidates.json').read_text())}
gap = gaps.get((place['room'], place['iid']))
vh = audit.load_view_heights().get(place['room'], audit.DEFAULT_VIEW_HEIGHT)
centers = audit.sample_centers(room, vh)
print('camera samples:', len(centers), 'geometric gap:', gap)
for cx, cy in centers[:6]:
    cam = sp.Camera(target=(cx, cy), view_height=vh,
                    fov=22.0, projection='perspective')
    render = audit_render(REPO, room, camera=cam, resolution=audit.AUDIT_RESOLUTION)
    out = audit.classify(sp, cam, render, rec, idx, ann, audit.AUDIT_RESOLUTION,
                         geometric_gap=gap)
    print(f'  cam ({cx:.0f},{cy:.0f}): {out["outcome"]}',
          {k: v for k, v in out.items() if k in ('attach_band', 'probe')})