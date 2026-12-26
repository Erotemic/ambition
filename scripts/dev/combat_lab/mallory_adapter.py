"""Mallory's three native CharGen targets in the existing combat workbench.

No effect palette or pose is recreated here: the adapter calls the same
frame renderers and uses the actual per-form move file. Fixed actor origin
and authored volume geometry are still a review approximation, not physics.
"""
from importlib import import_module

FORMS = {
    'mallory_analyst': ('npc_mallory', 'mallory_strike_fx'),
    'mallory_malice': ('npc_mallory_malice', 'mallory_malice_strike_fx'),
    'mallory_heart_of_gold': ('npc_mallory_heart_of_gold', 'mallory_heart_of_gold_strike_fx'),
}


def modules():
    return {form:import_module('ambition_sprite2d_renderer.targets.characters.'+form)
            for form in FORMS}


def prepare_pose(target,row,out):
    from ambition_sprite2d_renderer.chargen.sheets import RiggedCharacter, row_demand
    from ambition_sprite2d_renderer.chargen.geometry import VIEW_BY_KEY
    class Sheet(RiggedCharacter):
        def body_frame(self, animation, frame_idx, frame_count):
            # Native aura and limb effects share the character's feature.
            # Disable only those features, and restore even after an error.
            saved=[]
            for doc in (*self.docs.values(),*self.mirrored_docs.values()):
                for key in ('malice:chaos_aura','heart_of_gold:aura'):
                    saved.append((doc,key,doc.features.get(key)))
                    doc.features[key]=False
            try:
                return self.render_frame(animation,frame_idx,frame_count)
            finally:
                for doc,key,value in saved:
                    if value is None:doc.features.pop(key,None)
                    else:doc.features[key]=value
    spec=target.character_spec()
    library=target.motion_library(spec)
    # One side rig can cover all Mallory's platform-combat rows. Build all
    # combat rows sharing that view once; expensive hair/parts are reusable.
    # Include every requested view even if a future clip adds a body turn.
    demand=row_demand((row,),library,tuple(VIEW_BY_KEY),keep_idle=False)
    rows=[r for r in target.ROWS if r in library and library[r].view==library[row].view
          and not library[r].turn and not library[r].facing_cycle]
    rows=list(dict.fromkeys([row,*rows]))
    for key,names in row_demand(rows,library,tuple(VIEW_BY_KEY),keep_idle=False).items():
        demand.setdefault(key,set()).update(names)
    files=target.write(out,clips_by_view=demand)
    return Sheet(files.rigs,tuple(rows),files.mirrored_rigs)


def calibration(sheet,row,target,left):
    # Derive the fixed uncropped actor center from the rig's ground, draw
    # scale, and authored body height, not from the aura's changing bounds.
    doc=sheet.docs[sheet.views[row]]
    f=doc.frame; k=int(f.get('render_scale',1)); w,h=sheet.frame_size()
    px_cm=doc.data['chargen']['px_per_cm']*k
    standing_height=84.9  # 175 cm in the catalog, for all three forms
    H=target.character_spec().body.height_cm
    y1=f['ground_y']*k; y0=y1-H*px_cm
    x=f['center_x']*k
    return (w-x if left else x,(y0+y1)/2), H*px_cm/standing_height, y1
