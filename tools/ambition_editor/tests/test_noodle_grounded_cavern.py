"""Ground contacts use real alpha profiles and world depth, not padded bounds."""
from dataclasses import replace
from pathlib import Path
import json
import sys

import numpy as np
from PIL import Image, ImageDraw
import pytest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from asset_index.scene_preview import Assets, Card, Frame, load_scene
from asset_index.scenery_contact import measure, profile, settle

ROOT=Path(__file__).resolve().parents[3]
SCENES=ROOT/'tools/ambition_editor/scenes'


def test_contact_uses_visible_edge_and_logical_density():
    support_image=Image.new('RGBA',(60,40));ImageDraw.Draw(support_image).rectangle((2,20,57,36),fill='white')
    root_image=Image.new('RGBA',(20,40));ImageDraw.Draw(root_image).rectangle((6,4,13,25),fill='white')
    frames={'support':Frame(support_image,'test'), 'root':Frame(root_image.resize((40,80),Image.Resampling.NEAREST),'test',(20,40))}
    load=lambda c:frames[c.id]
    base=Card('support',(0,-20,-30),image='support.png')
    root=Card('root',(0,35,12),image='root.png')
    fixed,report=settle(root,base,load,overlap=3)
    assert fixed.pos[2]==base.pos[2]
    assert fixed.pos[1]==-17
    assert report['max_gap']==0 and report['coverage']==1
    with pytest.raises(ValueError,match='physical depth'):
        measure(root,base,load)
    with pytest.raises(ValueError,match='insufficient support'):
        settle(replace(root,pos=(100,35,12)),base,load)
    hanging,report=settle(root,base,load,hanging=True,overlap=3)
    assert report['max_gap']==0 and hanging.paint<base.paint


def test_grounded_cavern_contacts_and_play_edges():
    old=load_scene(SCENES/'noodle_natural_pasta_cavern_tangles.json')
    s=load_scene(SCENES/'noodle_natural_pasta_cavern_grounded.json')
    by_id={c.id:c for c in s.cards}
    old_by_id={c.id:c for c in old.cards}
    assert not s.solids
    for id in ('left-walk','right-walk','stepping-ledge-a','stepping-ledge-b','scout-on-ledge'):
        assert by_id[id]==old_by_id[id]
    assert [c for c in s.cards if c.loop_frames]==[c for c in old.cards if c.loop_frames]
    assert all(c.module=='noodle_liquid_loops' for c in s.cards if c.loop_frames)
    contacts=json.loads((SCENES/'noodle_natural_pasta_cavern_contacts.json').read_text())
    assert len(contacts)>=25
    required={'left-flowers','right-flowers','right-fern','left-willow','right-shells','deep-shells','inner-shells','inner-tortellini','near-shells-left','near-shells-right','near-flower','stepping-ledge-a','stepping-ledge-b'}
    assert required<={r['child'] for r in contacts}
    load=Assets(ROOT,SCENES,'source',1)
    for r in contacts:
        child,parent=by_id[r['child']],by_id[r['support']]
        assert child.pos[2]==parent.pos[2]
        actual=measure(child,parent,load,hanging=r['hanging'],root_band=r['root_band'],span=r['span'])
        assert actual==r
        assert actual['contact_fraction']>=.98
        assert actual['max_gap']==0
