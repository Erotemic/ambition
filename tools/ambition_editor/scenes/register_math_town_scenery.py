"""Opt in to the Math Town V2 scenery transfer without replacing other rows.

Run --targets to obtain the scenery publication targets; --register merges
only missing Math Town rows and refuses to overwrite an existing custom row.
The existing scenery transfer owns all LDtk and backdrop writes.
"""
import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROWS = [
    dict(room=room, world='math.ldtk', recipe=recipe, origin=[0, origin],
         exclude_bands=['ground'], backdrop={'base':'math_town','layers':{'sky':'math_clear_sky'}})
    for room,recipe,origin in (
        ('math_town_street','math_town_euclid_street_layered',1280),
        ('math_tessellation_commons','math_town_tessellation_commons_layered',560),
        ('math_counting_gardens','math_town_counting_gardens_layered',560),
    )
]


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    mode=parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--targets',action='store_true')
    mode.add_argument('--register',action='store_true')
    args=parser.parse_args()
    if args.targets:
        targets=set()
        for row in ROWS:
            doc=json.loads((HERE/(row['recipe']+'.json')).read_text())
            targets.update(c['target'] for c in doc['cards']
                           if c['target'].startswith('math_layer_') and c['band'] not in ('ground','room-doors'))
        print(' '.join(sorted(targets)))
        return
    path=HERE.parents[2]/'game/ambition_map_assets/ambition_content/room_scenery.json'
    doc=json.loads(path.read_text())
    existing={r['room']:r for r in doc['rooms']}
    conflicts=[r['room'] for r in ROWS if r['room'] in existing and r!=existing[r['room']]]
    if conflicts:
        raise SystemExit('Existing custom scenery rows; merge manually: '+', '.join(conflicts))
    missing=[r for r in ROWS if r['room'] not in existing]
    if missing:
        doc['rooms'].extend(missing)
        tmp=path.with_suffix('.math-town.tmp')
        tmp.write_text(json.dumps(doc,indent=1)+'\n')
        tmp.replace(path)
    print(f'{len(missing)} Math Town rows added; other rows retained.')


if __name__=='__main__': main()
