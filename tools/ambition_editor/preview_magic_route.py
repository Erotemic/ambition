#!/usr/bin/env python3
"""Render stationary gameplay-scale review views of the six Magic room studies.

Uses the authored XY cards and source art, not the live gameplay camera or
simulation. No scene recipe is modified; the Scout reference is moved only in
memory. This is an authoring aid for checking scenery while moving between
landmarks. The default 320-unit vertical lens is the Duel zoom preset.
"""
from argparse import ArgumentParser
from dataclasses import replace
from pathlib import Path

from asset_index.scene_preview import Assets, load_scene, render

# (camera X, standing Y, Scout X, description); room-local XY, positive Y up.
ROUTES = {
    'starlight_square': [(700,-640,700,'Wand shop'),(1240,-640,1240,'Market walk'),(1632,-640,1570,'Old well')],
    'gate_garden': [(545,-640,545,'Gate'),(1040,-512,1040,'Star step'),(1408,-640,1350,'Hatch')],
    'toadstool_dell': [(368,-646,368,'Lily pond'),(1000,-640,1000,'Stool cottage'),(1420,-496,1420,'Stone steps')],
    'stardune_road': [(620,-640,620,'Oasis approach'),(1296,-528,1296,'Lower dune'),(1596,-448,1596,'Upper dune')],
    'starlight_heights': [(480,-640,480,'Arch'),(1056,-416,1056,'Cloud stair'),(2816,-336,2816,'Star rack')],
    'starless_hollow': [(384,-576,384,'Garden shaft'),(1512,-384,1512,'High ledge'),(2290,-576,2290,'Sleeping stars')],
}


def main():
    root=Path(__file__).resolve().parents[2]
    parser=ArgumentParser(description=__doc__)
    parser.add_argument('--room', action='append', choices=tuple(ROUTES), help='Repeat to review multiple rooms; default is all six')
    parser.add_argument('--station', type=int, choices=(1,2,3), help='Render one numbered station per selected room')
    parser.add_argument('--out', type=Path, default=root/'.agent/scene_previews/magic_route')
    parser.add_argument('--height', type=float, default=320, help='Play-plane view height in world units')
    parser.add_argument('--size', type=int, nargs=2, default=(960,540), metavar=('WIDTH','HEIGHT'))
    args=parser.parse_args()
    if not 120 <= args.height <= 1800:
        parser.error('Choose a view height between 120 and 1800 units')
    args.out.mkdir(parents=True,exist_ok=True)
    scene_dir=root/'tools/ambition_editor/scenes'
    assets=Assets(root,scene_dir,'source')
    for room in args.room or ROUTES:
        scene=load_scene(scene_dir/f'magical_{room}_layered.json')
        for i,(x,y,sx,label) in enumerate(ROUTES[room],1):
            if args.station is not None and i!=args.station:continue
            cards=tuple(replace(c,pos=(sx,y,0)) if c.id=='scout-reference' else c for c in scene.cards)
            camera=replace(scene.camera,target=(x,y+60),view_height=args.height,fov=22,yaw=0,pitch=0)
            result=render(replace(scene,camera=camera,cards=cards,resolution=tuple(args.size)),assets)
            dest=args.out/f'{room}_{i-1}.jpg'
            result.image.convert('RGB').save(dest,quality=94)
            scout=next(r for r in result.report['cards'] if r['id']=='scout-reference')
            print(f'{dest}: {label}; Scout visible opaque pixels {scout["topmost_opaque_pixels"]}/{scout["projected_opaque_pixels"]}',flush=True)


if __name__=='__main__':
    main()
