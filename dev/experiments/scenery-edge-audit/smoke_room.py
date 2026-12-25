"""Smoke test: render one room through the audit driver and check seeded cards."""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

from sea.room import room_records
from sea.driver import audit_render
from sea.check import seed_from_card, check_card
from asset_index import scene_preview as sp

room = room_records(REPO, 'fantasy', 'fantasy_slatepine')
cards = room['cards']
print(f"room: {len(cards)} cards, {len(room['overlay'])} overlay entries, camera {room['camera']}")

render = audit_render(REPO, room, resolution=(1440, 810))
print(f"pick buffer: {render.pick.shape}, objects: {len(render.numbers)}")

# Cards with authored cover metadata are the natural first audit targets.
covered = [c for c in cards if c.cover]
print(f"cards with cover rects: {len(covered)}")
for c in covered[:5]:
    print('  ', c.iid, c.kind, f"cover:{len(c.cover)} core:{len(c.core)} depth:{c.depth}")

# Check the first few cover-seeded cards plus any fir trees.
targets = covered[:3] + [c for c in cards if 'fir' in c.kind][:2]
cam = sp.Camera(**room['camera'])
for rec in targets:
    ann = seed_from_card(rec)
    if not ann.regions:
        print(f"no regions for {rec.iid}")
        continue
    result = check_card(sp, cam, render, rec, ann, render.resolution)
    print(f"\n{rec.iid} ({rec.kind}): {result['verdict']} worst={result['worst_hidden_fraction']}")
    for r in result['regions'][:6]:
        print('   region', r['region'], 'hidden:', r.get('hidden_fraction'),
              'occluders:', list(r.get('occluders', {}))[:3])