"""Make a Godot project for one Scene Composer room trial."""
from __future__ import annotations

import argparse
import base64
import json
import math
from pathlib import Path

from asset_index import scene_authoring as composer
from asset_index.paths import repo_root


def vector(values):
    return f'Vector{len(values)}(' + ', '.join(f'{v:.8g}' for v in values) + ')'


def color(value):
    rgb = int(value.lstrip('#'), 16)
    return 'Color(' + ', '.join(str((rgb >> shift & 255) / 255) for shift in (16, 8, 0)) + ', 1)'


def make_project(out, document, geometry):
    out.mkdir(parents=True, exist_ok=False)
    (out / 'art').mkdir()
    sources = Path(__file__).with_name('godot_scene_trial')
    for name in ('card.gdshader', 'overlay.gd', 'export.gd', 'preview.gd'):
        (out / name).write_bytes((sources / name).read_bytes())
    (out / 'overlay.json').write_text(json.dumps(geometry['overlay']))
    # Use the Scene Composer browser's 16:9 view for the comparison.
    width = geometry['resolution'][0]
    height = round(width * 9 / 16)
    (out / 'project.godot').write_text(f'''config_version=5

[application]
config/name="Ambition scene trial"
run/main_scene="res://study.tscn"

[display]
window/size/viewport_width={width}
window/size/viewport_height={height}

[rendering]
renderer/rendering_method="gl_compatibility"
environment/defaults/default_clear_color={color(geometry['background'][0])}
''')
    ext = ['[ext_resource type="Shader" path="res://card.gdshader" id="card"]',
           '[ext_resource type="Script" path="res://overlay.gd" id="overlay"]']
    textures = {}
    for index, (key, uri) in enumerate(geometry['textures'].items()):
        asset = f'art/{index}.png'
        (out / asset).write_bytes(base64.b64decode(uri.split(',', 1)[1]))
        textures[key] = f'tex{index}'
        ext.append(f'[ext_resource type="Texture2D" path="res://{asset}" id="tex{index}"]')

    subs, nodes = [], ['[node name="Study" type="Node3D"]',
                       '[node name="Cards" type="Node3D" parent="."]']
    authored = {card['id']: card for card in document['cards']}
    fog = geometry['fog']
    fog_rgba = color(fog['color']).rsplit(',', 1)[0] + f", {float(fog['max'])})"
    ambient = geometry['ambient']
    for index, card in enumerate(geometry['cards']):
        identifier = card['id']
        position = authored[identifier]['pos']
        a, b, c, d = card['corners']
        right = [x - y for x, y in zip(b, a)]
        up = [x - y for x, y in zip(a, d)]
        w, h = math.hypot(*right), math.hypot(*up)
        right, up = [v / w for v in right], [v / h for v in up]
        normal = [right[(i+1) % 3] * up[(i+2) % 3] - right[(i+2) % 3] * up[(i+1) % 3] for i in range(3)]
        offset = [(x + y) / 2 - p for x, y, p in zip(a, c, position)]
        transform = ', '.join(f'{n:.8g}' for n in [*right, *up, *normal, *offset])
        channel = [int(card['tint'][i:i+2], 16) / 255 * value for i, value in zip((1, 3, 5), ambient)]
        tint = f'Color({", ".join(map(str, channel))}, 1)'
        clip = card['clip'] or (0, 0, 1, 1)
        material = f'Material{index}'
        mesh = f'Mesh{index}'
        subs.append(f'''[sub_resource type="ShaderMaterial" id="{material}"]
shader = ExtResource("card")
shader_parameter/art = ExtResource("{textures[card['texture']]}")
shader_parameter/repeats = {vector(card['repeat'])}
shader_parameter/clip = {vector(clip)}
shader_parameter/tint = {tint}
shader_parameter/fog = {fog_rgba}
shader_parameter/fog_distance = {max(1, float(fog['distance']))}
shader_parameter/flipped = {str(card['flip']).lower()}
shader_parameter/opacity = {card['opacity']}

[sub_resource type="QuadMesh" id="{mesh}"]
size = {vector((w, h))}
material = SubResource("{material}")''')
        safe_id = ''.join(c if c.isalnum() or c in '-_' else '_' for c in identifier)
        name = f'Card_{index}_{safe_id}'
        nodes.append(f'''[node name="{name}" type="Node3D" parent="Cards"]
position = {vector(position)}
metadata/card_id = {json.dumps(identifier)}
metadata/original_position = {vector(position)}

[node name="Art" type="MeshInstance3D" parent="Cards/{name}"]
transform = Transform3D({transform})
sorting_offset = {card['paint'] * .001}
mesh = SubResource("{mesh}")''')

    camera = composer.parse_scene(document).camera
    yaw, pitch = map(math.radians, (camera.yaw, camera.pitch))
    normal = (math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch))
    eye = [p + d * camera.distance for p, d in zip((*camera.target, 0), normal)]
    nodes.append(f'''[node name="ReferenceCamera" type="Camera3D" parent="."]
position = {vector(eye)}
rotation_degrees = {vector((-camera.pitch, camera.yaw, 0))}
projection = {1 if camera.projection == 'orthographic' else 0}
size = {camera.view_height}
fov = {camera.fov}
near = {camera.near}
far = 30000.0
current = true

[node name="LdtkCollision" type="MeshInstance3D" parent="."]
script = ExtResource("overlay")''')
    (out / 'study.tscn').write_text('\n\n'.join(['[gd_scene format=3]', '\n'.join(ext), *subs, *nodes]) + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('study')
    parser.add_argument('world')
    parser.add_argument('room')
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    repo = repo_root()
    opened = composer.request(repo, {'action': 'open', 'name': args.study, 'world': args.world, 'room': args.room})
    document = opened['document']
    geometry = composer.geometry(repo, document)
    if geometry['skipped']:
        parser.error(f"Cannot draw cards: {geometry['skipped']}")
    geometry['overlay'] = opened['overlay']
    make_project(args.out, document, geometry)
    print(f"{args.out}: {len(geometry['cards'])} cards, {len(geometry['overlay'])} LDtk outlines")


if __name__ == '__main__':
    main()
