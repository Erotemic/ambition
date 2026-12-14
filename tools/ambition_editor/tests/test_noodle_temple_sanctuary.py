"""Check the sanctuary floor contacts and the flat scene contract."""
from pathlib import Path
import json
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, load_scene
from asset_index.scenery_contact import measure

ROOT=Path(__file__).resolve().parents[3]
SCENES=ROOT/'tools/ambition_editor/scenes'


def test_sanctuary_contacts():
    s=load_scene(SCENES/'noodle_temple_sanctuary.json')
    assert not s.solids
    assert not any(c.loop_frames for c in s.cards)
    by_id={c.id:c for c in s.cards}
    reports=json.loads((SCENES/'noodle_temple_sanctuary_contacts.json').read_text())
    load=Assets(ROOT,SCENES,'source',1)
    for r in reports:
        actual=measure(by_id[r['child']],by_id[r['support']],load,hanging=r['hanging'],root_band=r['root_band'],span=r['span'])
        assert actual==r
        assert actual['contact_fraction']>=.98 and actual['max_gap']==0
    # The added floor extensions overlap in the same physical plane.
    for c in s.cards:
        if '-extension-' in c.id:
            parent=by_id[c.id.split('-extension-')[0]]
            assert parent.pos[1:]==c.pos[1:] and parent.scale==c.scale
            assert abs(parent.pos[0]-c.pos[0])<720*c.scale
