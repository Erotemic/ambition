#!/usr/bin/env python3
"""Which body-rig joint each part track rides, measured from what shipped.

A character with a published body rig (`<target>_body_rig.ron`, the
simulation's joints) and a part flipbook (`<target>_parts.ron`, the draws the
game places) states the same pose twice: once as joint frames, once as one
transform per part per frame. They are one decomposition only if every part
rides a joint: its transform, taken in that joint's frame, is the same in every
frame of every clip (`docs/planning/engine/semantic-part-rendering-and-ragdolls.md`,
"one semantic body decomposition").

For a named binding, measure the joint from the published body rig. For a
track without a binding, measure each joint. In each frame the track draws, its pivot
and angle are carried into the joint's frame (the joint's world frame composed
down its parent chain), and the spread of that local placement over the frames
is the residual. The track rides the joint with the smallest residual; a
residual under `--tolerance` sheet pixels (and degrees) is a rigid ride. A track
no joint holds (an effect layer, a cape, a part that slides along its bone) is
listed apart: that is a part the pose does not yet name.

    python3 scripts/measure/measure_track_joints.py [--target pirate_raider] [--tolerance 0.75]
"""

from __future__ import annotations

import argparse
import math
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "ambition_sprite2d_renderer"))

from ambition_sprite2d_renderer.authoring.part_flipbook import PartFlipbook  # noqa: E402
from ambition_sprite2d_renderer.core.equivalence import parse_ron  # noqa: E402
from ambition_sprite2d_renderer.publication import store_root  # noqa: E402
from ambition_sprite2d_renderer.publication_store import Store  # noqa: E402

def read_body_rig(path: Path):
    body = parse_ron(path.read_text())
    joints = [(joint["name"], joint["parent"]) for joint in body["joints"]]
    return joints, body["clips"], body.get("part_bindings", {})


def world_frames(joints, poses):
    """Each joint's world frame `(x, y, angle, sx, sy)` from local poses."""
    index = {name: i for i, (name, _) in enumerate(joints)}
    out = {}

    def resolve(i):
        if i in out:
            return out[i]
        name, parent = joints[i]
        pose = poses[i]
        x, y = pose["translation"]
        rotation = pose["rotation"]
        sx, sy = pose["scale"]
        if parent is None:
            out[i] = (x, y, rotation, sx, sy)
        else:
            px, py, pr, psx, psy = resolve(index[parent])
            lx, ly = psx * x, psy * y
            c, s = math.cos(pr), math.sin(pr)
            out[i] = (px + lx * c - ly * s, py + lx * s + ly * c, pr + rotation, sx, sy)
        return out[i]

    return [resolve(i) for i in range(len(joints))]


def local_in(joint, at, rotation):
    """A draw's pivot and angle in `joint`'s frame (its scale divided out)."""
    jx, jy, jr, jsx, jsy = joint
    dx, dy = at[0] - jx, at[1] - jy
    c, s = math.cos(-jr), math.sin(-jr)
    lx, ly = dx * c - dy * s, dx * s + dy * c
    return (lx / (jsx or 1.0), ly / (jsy or 1.0), math.degrees(rotation - jr))


def spread(samples):
    """The largest distance of a sample from the samples' mean, in sheet pixels
    for the place and in degrees for the angle (wrapped)."""
    n = len(samples)
    mx = sum(s[0] for s in samples) / n
    my = sum(s[1] for s in samples) / n
    ref = samples[0][2]
    angles = [((s[2] - ref + 180.0) % 360.0) - 180.0 for s in samples]
    ma = sum(angles) / n
    place = max(math.hypot(s[0] - mx, s[1] - my) for s in samples)
    angle = max(abs(a - ma) for a in angles)
    return place, angle


def measure(rig_path: Path, parts_path: Path, tolerance: float):
    joints, clips, named = read_body_rig(rig_path)
    flipbook = PartFlipbook.from_published(parts_path)
    index = {name: i for i, (name, _) in enumerate(joints)}
    # track -> joint index -> samples
    samples = defaultdict(lambda: defaultdict(list))
    compared = 0
    for row, (_, frames) in flipbook.clips.items():
        rig_frames = clips.get(row, {}).get("frames")
        if not rig_frames or len(rig_frames) != len(frames):
            continue
        for draws, poses in zip(frames, rig_frames):
            if len(poses) != len(joints):
                continue
            compared += 1
            world = world_frames(joints, poses)
            for draw in draws:
                if draw.track is None:
                    continue
                at = (draw.at[0] / flipbook.texel_scale, draw.at[1] / flipbook.texel_scale)
                declared = named.get(draw.track)
                candidates = (index[declared],) if declared is not None else range(len(world))
                for j in candidates:
                    samples[draw.track][j].append(local_in(world[j], at, draw.rotation))
    rides, loose = [], []
    for track, by_joint in samples.items():
        scores = ((j, spread(s), len(s)) for j, s in by_joint.items())
        j, (place, angle), count = min(scores, key=lambda score: max(score[1][0], score[1][1] * 0.1))
        row = (track, joints[j][0], place, angle, count, track in named)
        (rides if place <= tolerance and angle <= tolerance * 4 else loose).append(row)
    return compared, sorted(rides), sorted(loose, key=lambda r: -r[2]), sorted(named.keys() - samples.keys())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--target", action="append", help="repeatable; default every target with both files")
    parser.add_argument("--tolerance", type=float, default=0.75, help="sheet pixels (and 4x as many degrees)")
    parser.add_argument("--sprites", type=Path, help="measure a sprite build directory")
    args = parser.parse_args()
    if args.sprites is None:
        store = Store(store_root())
        sprites = {
            Path(logical).name: store.root / item["path"]
            for logical, item in store.selected(verify_identity=False)["files"].items()
            if logical.startswith("sprites/") and logical.count("/") == 1
        }
    else:
        sprites = {path.name: path for path in args.sprites.glob("*.ron")}
    targets = args.target or sorted(
        name.removesuffix("_body_rig.ron")
        for name in sprites
        if name.endswith("_body_rig.ron") and name.replace("_body_rig.ron", "_parts.ron") in sprites
    )
    if not targets:
        print("no target publishes both a body rig and a part flipbook", file=sys.stderr)
        return 2
    total_rides = total_loose = 0
    for target in targets:
        rig = sprites.get(f"{target}_body_rig.ron")
        parts = sprites.get(f"{target}_parts.ron")
        if rig is None or parts is None:
            print(f"{target}: no body rig and part flipbook pair", file=sys.stderr)
            return 2
        compared, rides, loose, missing = measure(rig, parts, args.tolerance)
        if compared == 0:
            print(f"{target}: no clip has the same frames in both files; nothing compared", file=sys.stderr)
            return 2
        total_rides += len(rides)
        total_loose += len(loose)
        print(f"{target}: {compared} frames, {len(rides)} tracks ride a joint, {len(loose)} ride none")
        for track, joint, place, angle, count, named in rides:
            print(f"  {'named' if named else 'ride':<6} {track:<22} {joint:<16} {place:6.2f} px {angle:6.2f} deg  ({count} draws)")
        for track, joint, place, angle, count, named in loose:
            print(f"  loose  {track:<22} {'named' if named else 'nearest'} {joint:<16} {place:6.2f} px {angle:6.2f} deg  ({count} draws)")
        for track in missing:
            print(f"  absent {track:<22} named binding has no draw in shared clips")
    print(f"total: {total_rides} tracks ride a joint, {total_loose} ride none, over {len(targets)} targets")
    return 0


if __name__ == "__main__":
    sys.exit(main())
