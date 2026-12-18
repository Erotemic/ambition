"""Capture one overview shot per calibration room and record its gameplay
view height (visible world size) from the art snapshot.

The gameplay view height is camera-policy output (zone zoom, breath), not a
simple function of authored zoom, so the audit reads it from the engine's own
snapshot instead of reimplementing the policy. One capture per room; the
snapshot's views[0].visible_size is the ground truth for that room's primary
zone. Writes view_heights.json.
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))

from sea.ldtk import load_world

RES = (1440, 810)


def main() -> None:
    calib = json.loads((HERE / 'calibration.json').read_text())
    rooms = sorted({c['room'] for c in calib})
    world = load_world(str(REPO / 'game/ambition_map_assets/ambition_content/worlds/fantasy.ldtk'))
    dims = {l['identifier']: (l['pxWid'], l['pxHei']) for l in world['levels']}
    out_dir = HERE / 'captures'
    out_dir.mkdir(exist_ok=True)
    heights = {}
    for room in rooms:
        W, H = dims[room]
        px, py = W / 2, H / 2
        png = out_dir / f'viewheight__{room}.png'
        cmd = [str(REPO / 'target/debug/capture_scene'), room, f'{px:.0f},{py:.0f}',
               str(png), f'{RES[0]}x{RES[1]}', '--renderer', 'perspective',
               '--warmup', '40', '--art-snapshot']
        print('capturing', room)
        subprocess.run(cmd, check=True, cwd=REPO, capture_output=True)
        art_path = png.parent / (png.stem + '.0000.art.json')
        doc = json.loads(art_path.read_text())
        view = doc['views'][0]
        heights[room] = {
            'view_height': view['visible_size'][1],
            'visible_size': view['visible_size'],
            'center': view['center'],
            'zoom': view.get('zoom'),
        }
        print(f'  {room}: view_height={view["visible_size"][1]} zoom={view.get("zoom")}')
    (HERE / 'view_heights.json').write_text(json.dumps(heights, indent=2) + '\n')
    print('wrote view_heights.json')


if __name__ == '__main__':
    main()