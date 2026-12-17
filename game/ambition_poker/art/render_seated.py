"""Render the characters who sit at the saloon table, from their own rigs.

Each character is drawn by the rig the sprite renderer draws it with, at a
larger size, in poses for cards: resting at the table, thinking, peeking at
its cards, pushing chips, knocking, folding, winning, losing, showing. Each
pose is rendered with in-between frames from the rest pose, so the table can
play the way into a pose and back out of it. Blinking and talking are frames
of their own, so a face can move while the body holds a pose.

Only what shows above the table is kept: every frame of a character is cut
to one box, and the table line (where the rail meets its waist) is recorded
as the anchor. Run with the sprite renderer's environment:

    tools/ambition_sprite2d_renderer/.venv/bin/python game/ambition_poker/art/render_seated.py [names...]

It writes ../assets/seated/<id>.png (an atlas) and <id>.ron (its frames and
clips), which `ambition_poker::puppets` reads.
"""

from __future__ import annotations

import math
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Dict, List, Optional, Sequence, Tuple

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
OUT = HERE.parent / "assets" / "seated"
sys.path.insert(0, str(REPO / "tools" / "ambition_sprite2d_renderer"))

Point = Tuple[float, float]


@dataclass
class Frame:
    image: Image.Image
    # In the frame's own pixels: the table line under the character, and the
    # hands (for cards held in them).
    anchor: Point
    near_hand: Point
    far_hand: Point


@dataclass
class Clip:
    name: str
    frames: List[int]
    # Frames that replace the last frame while it holds: a blink and talking.
    blink: Optional[int] = None
    talk: List[int] = field(default_factory=list)


#: The poses every character has, in this order. Each is entered from rest.
POSES = ["think", "peek", "push", "knock", "fold", "win", "lose", "reveal", "lean_in"]
#: How many frames lead into each pose (the last is the pose itself).
STEPS = 3


def ease(u: float) -> float:
    return u * u * (3 - 2 * u)


# --------------------------------------------------------------------------
# Galwah, and anyone else of the person rig


def person_character(module: str, k: int, poses: Dict[str, dict], rest: dict, blink: dict, talk: Sequence[dict]):
    """The frames of a character of ``_person_rig``: ``poses`` are its card
    poses, each a ``P(...)`` keyword dict over its rest."""
    import importlib

    m = importlib.import_module(f"ambition_sprite2d_renderer.targets.characters.{module}")
    from ambition_sprite2d_renderer.targets.characters import _person_rig as R

    X = m.X
    K = X.K
    # Paint at k times the frame, two canvas pixels for each published one.
    K.out = (int(K.frame[0] * k), int(K.frame[1] * k))
    K.reduce = 2
    K.scale = int(2 * k)
    K.canvas = (K.frame[0] * K.scale, K.frame[1] * K.scale)
    K._pieces = {}
    scale = K.out[0] / K.frame[0]

    def frame(pose: dict) -> Frame:
        X.poses["__poker"] = lambda i, n: X.full(R.P(**pose))
        ctx = X.frame_context("__poker", 0, 1)
        img = X.render_frame("__poker", 0, 1)
        # The table meets the trunk a little above the hips.
        table = ctx.trunk(0.0, -6.0)
        return Frame(
            img,
            (ctx.hip[0] * scale, table[1] * scale),
            (ctx.hand[0] * scale, ctx.hand[1] * scale),
            (ctx.far_hand[0] * scale, ctx.far_hand[1] * scale),
        )

    def lerp_pose(a: dict, b: dict, u: float) -> dict:
        out = {}
        for key in set(a) | set(b):
            va, vb = a.get(key, R.REST[key]), b.get(key, R.REST[key])
            if isinstance(va, (int, float)) and isinstance(vb, (int, float)):
                out[key] = va + (vb - va) * u
            elif isinstance(va, tuple) and isinstance(vb, tuple):
                out[key] = tuple(x + (y - x) * u for x, y in zip(va, vb))
            else:
                # Words (a hand's shape, the eyes) change half way.
                out[key] = vb if u >= 0.5 else va
        return out

    return frame, lerp_pose, rest, blink, talk, poses


def galwah():
    """Galwah: he works the hand out. A set mouth, a hand to his chin, a
    finger raised when he has proved it."""
    rest = dict(lean=6.0, head=(0.4, 0.0, 4.0), na=(16.0, 16.0), fa=(20.0, 15.0), nh="flat", fh="flat", mouth="flat", brows=-1.0,
                nab=1.0, fab=1.0)
    poses = {
        "think": dict(rest, na=(8.0, -6.0), nh="fist", head=(0.6, 0.0, -4.0), eyes="up", brows=-1.0, lean=3.0),
        "peek": dict(rest, na=(13.0, 6.0), fa=(16.0, 7.0), nh="soft", fh="soft", head=(0.6, 0.0, 14.0), lean=9.0, eyes="open"),
        "push": dict(rest, na=(30.0, 14.0), nh="flat", lean=14.0, head=(0.6, 0.0, 2.0), brows=-1.0),
        "knock": dict(rest, na=(17.0, 12.0), nh="fist"),
        "fold": dict(rest, na=(24.0, 2.0), nh="open", lean=-3.0, head=(0.0, 0.0, -6.0), eyes="closed", mouth="flat"),
        "win": dict(rest, na=(6.0, -28.0), nh="point", lean=-4.0, head=(0.0, 0.0, -8.0), eyes="happy", mouth="smile", brows=1.0, nab=-1.0),
        "lose": dict(rest, lean=16.0, head=(0.4, 0.6, 16.0), eyes="closed", mouth="o", brows=1.0, na=(12.0, 22.0), fa=(14.0, 22.0)),
        "reveal": dict(rest, na=(28.0, 18.0), fa=(30.0, 19.0), nh="open", fh="open", eyes="wide", mouth="open", brows=1.0, lean=10.0),
        "lean_in": dict(rest, lean=14.0, head=(0.8, 0.0, 0.0), eyes="open", brows=-1.0, na=(20.0, 20.0)),
    }
    blink = dict(eyes="closed")
    talk = [dict(mouth="open"), dict(mouth="o")]
    return person_character("galwah", 4.5, poses, rest, blink, talk)


# --------------------------------------------------------------------------
# the card shark: a part scene with his own arms


def card_shark():
    """The card shark: a big shark in a gambler's hat. He leans in, grins
    with all his teeth, and pushes chips with a flat hand. His deck and his
    fan of cards stay in his pocket: at this table the dealer deals."""
    import importlib

    from ambition_sprite2d_renderer.authoring import part_scene as PS
    from ambition_sprite2d_renderer.authoring.skeleton import two_bone_ik_points

    m = importlib.import_module("ambition_sprite2d_renderer.targets.characters.card_shark")
    S = m.S
    k_num, k_den = 7, 3  # 2.33 times his frame: about one sheet pixel per table unit
    PS.PartScene.s = k_num

    class _Rigdoc:
        """The rigdoc module, but reducing a frame to the larger size."""

        def __init__(self, base):
            self._base = base

        def __getattr__(self, name):
            return getattr(self._base, name)

        @staticmethod
        def downsampled_canvas(frame, size, resample=None):
            return frame.resize((size[0] * k_num // k_den, size[1] * k_num // k_den), resample or Image.LANCZOS)

    if not isinstance(PS.rigdoc, _Rigdoc):
        PS.rigdoc = _Rigdoc(PS.rigdoc)
    scale = k_num / k_den
    YAW = 90
    hands: Dict[str, Point] = {}
    targets: Dict[str, Tuple[float, float]] = {}

    def arm(c, q, side, yaw, body, far):
        face = 1 if yaw >= 0 else -1
        root = body(side * 24, -49, 14 if far else -13)
        tilt = q.lean * math.sin(math.radians(yaw))
        fx, fy = targets["far" if far else "near"]
        hip = body(0, 0, 0)
        off = m.rot((face * fx, fy), tilt)
        target = (hip[0] + off[0], hip[1] + off[1])
        bend = 1 if far else -1
        e, h = two_bone_ik_points(root, target, 31, 32, bend, fold_margin=0.5, extension_margin=0.5)
        name = f"arm_{side:+d}"
        fore, hand = name + "_fore", name + "_hand"
        m._segment(c, name + "_upper", root, e, "upper", far, parent="torso")
        m._segment(c, fore, e, h, "fore", far, parent=name + "_upper")
        c.bind(hand, h, parent=fore)
        with c.part(hand, key=("hand", face, far)):
            S.draw_hand(m.SharkPaint(c, face), (0, 0), 0, not far)
        hands["far" if far else "near"] = h

    m._arm = arm

    def frame(pose: dict) -> Frame:
        targets["near"] = pose["near"]
        targets["far"] = pose["far"]
        q = m.Pose(**{k: v for k, v in pose.items() if k not in ("near", "far")})
        img = m.view_frame(q, YAW)
        hip_y = m.GROUND - 70 + q.bob
        hip_x = m.CX
        return Frame(
            img,
            (hip_x * scale, (hip_y - 10) * scale),
            (hands["near"][0] * scale, hands["near"][1] * scale),
            (hands["far"][0] * scale, hands["far"][1] * scale),
        )

    def lerp_pose(a: dict, b: dict, u: float) -> dict:
        out = {}
        for key in set(a) | set(b):
            va, vb = a.get(key, 0.0), b.get(key, 0.0)
            if isinstance(va, tuple):
                out[key] = tuple(x + (y - x) * u for x, y in zip(va, vb))
            else:
                out[key] = va + (vb - va) * u
        return out

    rest = dict(lean=2.0, neck=0.0, jaw=2.0, mood=0.1, near=(52.0, -16.0), far=(64.0, -18.0))
    poses = {
        "think": dict(rest, near=(34.0, -62.0), neck=-4.0, mood=0.35, jaw=2.0),
        "peek": dict(rest, near=(50.0, -40.0), far=(60.0, -42.0), neck=8.0, lean=6.0),
        "push": dict(rest, near=(80.0, -20.0), lean=10.0, mood=0.4, jaw=4.0),
        "knock": dict(rest, near=(58.0, -30.0)),
        "fold": dict(rest, near=(76.0, -36.0), lean=-6.0, neck=-6.0, mood=-0.2, blink=0.6),
        # He wins by raking the pot in with both arms, grinning.
        "win": dict(rest, near=(82.0, -24.0), far=(92.0, -26.0), lean=12.0, neck=-2.0, jaw=16.0, mood=-0.3),
        "lose": dict(rest, lean=12.0, neck=10.0, jaw=6.0, mood=0.0, blink=0.7, near=(46.0, -12.0), far=(58.0, -12.0)),
        "reveal": dict(rest, near=(78.0, -22.0), far=(86.0, -24.0), jaw=12.0, mood=-0.2, lean=6.0),
        "lean_in": dict(rest, lean=10.0, neck=6.0, mood=0.6, jaw=6.0, near=(60.0, -18.0)),
    }
    blink = dict(blink=1.0)
    talk = [dict(jaw=12.0), dict(jaw=7.0)]
    return frame, lerp_pose, rest, blink, talk, poses


# --------------------------------------------------------------------------
# Scout: the robot's rig document, posed by its channels


def scout():
    """Scout: small, eager and wordless. Its arms are short, so its poses are
    big: both fists up to win, a hand on its head to think, its whole visor
    tipped down to peek. Its face is the visor: open, fierce, squinting, or
    shut in a happy curve."""
    from ambition_sprite2d_renderer.targets.characters import player_robot_v3 as R

    doc = R.load_doc()
    base = doc.sample("idle", 0.0)
    scale = 3
    lift = 6.0  # the table meets it this far above its pelvis, frame pixels

    def frame(pose: dict) -> Frame:
        channels = dict(base, **pose)
        solved = doc.solve("idle", 0.0, sampled_channels=channels)
        img = R._compose("idle", "idle", 0.0, solved, 0, 1, scale=scale)
        world = solved[0]
        pelvis = world["pelvis"].origin
        near = world["near_arm_hand"].tip
        far = world["far_arm_hand"].tip
        return Frame(
            img,
            (pelvis[0] * scale, (pelvis[1] - lift) * scale),
            (near[0] * scale, near[1] * scale),
            (far[0] * scale, far[1] * scale),
        )

    def lerp_pose(a: dict, b: dict, u: float) -> dict:
        out = {}
        for key in set(a) | set(b):
            va, vb = a.get(key, base.get(key, 0.0)), b.get(key, base.get(key, 0.0))
            out[key] = va + (vb - va) * u
        return out

    rest = dict(near_arm_u=-40.0, near_arm_l=-20.0, far_arm_u=-35.0, far_arm_l=-20.0, head=0.0, torso=0.0)
    fierce = dict(face_open_vis=0.0, face_fierce_vis=1.0)
    happy = dict(face_open_vis=0.0, blink_vis=1.0)
    poses = {
        "think": dict(rest, near_arm_u=-150.0, near_arm_l=-20.0, head=-8.0, eye_squint=0.4),
        "peek": dict(rest, near_arm_u=-100.0, near_arm_l=-50.0, far_arm_u=-95.0, far_arm_l=-50.0, head=14.0, torso=6.0),
        "push": dict(rest, near_arm_u=-90.0, near_arm_l=0.0, far_arm_u=-80.0, far_arm_l=0.0, torso=10.0, **fierce),
        "knock": dict(rest, near_arm_u=-75.0, near_arm_l=-30.0),
        "fold": dict(rest, near_arm_u=-130.0, near_arm_l=40.0, head=-10.0, eye_squint=0.6),
        "win": dict(rest, near_arm_u=-165.0, near_arm_l=-10.0, far_arm_u=-160.0, far_arm_l=-10.0, head=-10.0, **happy),
        "lose": dict(rest, torso=14.0, head=22.0, near_arm_u=-10.0, far_arm_u=-10.0, eye_squint=0.8),
        "reveal": dict(rest, near_arm_u=-95.0, near_arm_l=-10.0, far_arm_u=-90.0, far_arm_l=-10.0, head=-6.0),
        "lean_in": dict(rest, torso=10.0, head=8.0, **fierce),
    }
    blink = dict(happy)
    # It has no mouth: it talks with its head and its eyes.
    talk = [dict(head=-4.0, eye_squint=0.3), dict(head=3.0)]
    return frame, lerp_pose, rest, blink, talk, poses


# --------------------------------------------------------------------------
# Fia: a character of chargen, posed by its pose kit and drawn from her rig


def fia():
    """Fia: an inventor who measures twice. She sits up straight, rests her
    gloved hands on the rail, and her face does the talking: her rig has
    the emotions and the mouth shapes."""
    import tempfile
    from functools import partial

    from ambition_sprite2d_renderer.targets.characters import fia as F
    from ambition_sprite2d_renderer.chargen.body import build
    from ambition_sprite2d_renderer.chargen.spec import check
    from ambition_sprite2d_renderer.chargen.motion import Kit as PoseKit, Clip as ChargenClip
    from ambition_sprite2d_renderer.chargen.rig import write_character

    spec = F.load_spec("fia")
    figure = build(check(spec))
    kit = PoseKit(figure)
    view = F.FIA_DEFAULT_VIEW
    scale = 5

    def pose_of(p: dict):
        return kit.pose(
            lean=p["lean"],
            head=p["head"],
            rh=kit.hand("right", *p["rh"]),
            lh=kit.hand("left", *p["lh"]),
            face=p["face"],
            vis=p["vis"],
            blink=p["blink"],
        )

    def frames_of(poses: List[dict]) -> List[Frame]:
        library = F.motion_library("fia", figure)
        names = []
        for i, p in enumerate(poses):
            name = f"poker_{i}"
            library[name] = ChargenClip(name, 1, 100, False, [(0.0, pose_of(p))], view, "misc")
            names.append(name)
        out_dir = Path(tempfile.mkdtemp(prefix="fia-poker-"))
        with F.using_art("fia"):
            files = write_character(spec, out_dir, clips=partial(F.fia_clips, library=library, target="fia"), library=library,
                                    clips_by_view={view: set(names)}, include_mirror=False)
        sheet = F.FiaPoseSheet(files.rigs, tuple(names), files.mirrored_rigs, target="fia")
        doc = sheet.docs[view]
        doc.frame["render_scale"] = scale
        out = []
        for name in names:
            img = sheet.render_frame(name, 0, 1)
            world, _ = doc.solve(name, 0.0)
            pelvis = world["pelvis"].origin
            near = world["near_arm_hand"].tip
            far = world["far_arm_hand"].tip
            out.append(Frame(img, (pelvis[0] * scale, (pelvis[1] - 4.0) * scale), (near[0] * scale, near[1] * scale),
                             (far[0] * scale, far[1] * scale)))
        return out

    frames_of.batch = True  # type: ignore[attr-defined]

    def lerp_pose(a: dict, b: dict, u: float) -> dict:
        out = {}
        for key in set(a) | set(b):
            va, vb = a[key], b[key]
            if isinstance(va, (int, float)):
                out[key] = va + (vb - va) * u
            elif isinstance(va, tuple):
                out[key] = tuple(x + (y - x) * u for x, y in zip(va, vb))
            else:
                out[key] = vb if u >= 0.5 else va
        return out

    rest = dict(lean=3.0, head=(0.0, 0.0), rh=(0.5, 0.72, 0.12), lh=(0.6, 0.74, 0.1), face="neutral", vis="rest", blink=0.0)
    poses = {
        "think": dict(rest, rh=(0.3, -0.02, -0.05), head=(-6.0, 0.0), face="look_up"),
        "peek": dict(rest, rh=(0.45, 0.35, 0.0), lh=(0.5, 0.38, 0.05), head=(14.0, 0.0), face="look_down", lean=6.0),
        "push": dict(rest, lh=(0.95, 0.55, 0.1), lean=10.0, face="determined"),
        "knock": dict(rest, lh=(0.62, 0.52, 0.1)),
        "fold": dict(rest, lh=(0.8, 0.32, 0.22), head=(-4.0, 0.0), face="sad"),
        "win": dict(rest, rh=(0.1, -0.9, 0.2), face="happy"),
        "lose": dict(rest, lean=12.0, head=(16.0, 0.0), face="sad", rh=(0.4, 0.85, 0.12), lh=(0.45, 0.86, 0.1)),
        "reveal": dict(rest, rh=(0.85, 0.6, 0.12), lh=(0.9, 0.62, 0.1), face="surprised"),
        "lean_in": dict(rest, lean=10.0, head=(4.0, 0.0), face="smug"),
    }
    blink = dict(blink=1.0)
    talk = [dict(vis="a"), dict(vis="o")]
    return frames_of, lerp_pose, rest, blink, talk, poses


CHARACTERS: Dict[str, Callable] = {"npc_galwah": galwah, "card_shark": card_shark, "player_robot_v3": scout, "npc_fia": fia}


# --------------------------------------------------------------------------
# rendering, cutting and packing


def render_character(cid: str):
    frame_fn, lerp_pose, rest, blink, talk, poses = CHARACTERS[cid]()
    frames: List[Frame] = []
    clips: List[Clip] = []

    wanted: List[dict] = []

    def add(pose: dict) -> int:
        wanted.append(pose)
        return len(wanted) - 1

    def with_face(pose: dict, extra: dict) -> dict:
        return dict(pose, **extra)

    r = add(rest)
    clips.append(Clip("rest", [r], blink=add(with_face(rest, blink)), talk=[add(with_face(rest, t)) for t in talk]))
    for name in POSES:
        target = poses[name]
        seq = [add(lerp_pose(rest, target, ease((s + 1) / STEPS))) for s in range(STEPS)]
        clip = Clip(name, seq)
        if name in ("think", "peek", "lean_in", "push"):
            clip.blink = add(with_face(target, blink))
        if name in ("think", "lean_in", "win", "lose", "reveal"):
            clip.talk = [add(with_face(target, talk[0]))]
        clips.append(clip)
    t = time.time()
    if getattr(frame_fn, "batch", False):
        frames.extend(frame_fn(wanted))
    else:
        for pose in wanted:
            frames.append(frame_fn(pose))
    print(f"  {cid}: {len(frames)} frames in {time.time() - t:.1f}s", flush=True)
    return frames, clips


def cut_and_pack(cid: str, frames: List[Frame], clips: List[Clip], pad: int = 6) -> None:
    # One box for all frames: everything above the lowest table line, plus a
    # little below it for the rail to cover.
    boxes = []
    below = 40
    for f in frames:
        a = np.asarray(f.image)[..., 3]
        ys, xs = np.nonzero(a > 8)
        bottom = int(f.anchor[1]) + below
        keep = ys <= bottom
        boxes.append((xs[keep].min(), ys[keep].min(), xs[keep].max(), bottom))
    x0 = max(0, min(b[0] for b in boxes) - pad)
    y0 = max(0, min(b[1] for b in boxes) - pad)
    x1 = max(b[2] for b in boxes) + pad
    y1 = max(b[3] for b in boxes)
    w, h = x1 - x0, y1 - y0
    cols = max(1, int(math.ceil(math.sqrt(len(frames) * h / w))))
    rows = int(math.ceil(len(frames) / cols))
    atlas = Image.new("RGBA", (cols * w, rows * h), (0, 0, 0, 0))
    entries = []
    for i, f in enumerate(frames):
        cut = f.image.crop((x0, y0, x1, y1))
        # Fade out what hangs below the table line, so no edge shows if the
        # rail does not cover all of it.
        arr = np.asarray(cut).astype(np.float32)
        line = f.anchor[1] - y0
        ramp = np.clip(1.0 - (np.arange(h)[:, None] - (line + below * 0.5)) / (below * 0.5), 0, 1)
        arr[..., 3] *= ramp
        cut = Image.fromarray(arr.astype(np.uint8), "RGBA")
        cx, cy = (i % cols) * w, (i // cols) * h
        atlas.alpha_composite(cut, (cx, cy))
        entries.append(
            dict(
                rect=(cx, cy, w, h),
                anchor=(f.anchor[0] - x0, f.anchor[1] - y0),
                near_hand=(f.near_hand[0] - x0, f.near_hand[1] - y0),
                far_hand=(f.far_hand[0] - x0, f.far_hand[1] - y0),
            )
        )
    OUT.mkdir(parents=True, exist_ok=True)
    # A palette of 256 colours: these are flat cartoon colours, and the
    # atlas is five times smaller for it with no visible change.
    atlas.quantize(colors=256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(OUT / f"{cid}.png", optimize=True)

    def pt(p):
        return f"({p[0]:.1f}, {p[1]:.1f})"

    lines = ["(", f'    character: "{cid}",', f"    frame_size: ({w}, {h}),", "    frames: ["]
    for e in entries:
        x, y, fw, fh = e["rect"]
        lines.append(f"        (rect: ({x}, {y}, {fw}, {fh}), anchor: {pt(e['anchor'])}, near_hand: {pt(e['near_hand'])}, far_hand: {pt(e['far_hand'])}),")
    lines.append("    ],")
    lines.append("    clips: [")
    for c in clips:
        blink = f"Some({c.blink})" if c.blink is not None else "None"
        lines.append(f'        (name: "{c.name}", frames: {list(c.frames)}, blink: {blink}, talk: {list(c.talk)}),')
    lines.append("    ],")
    lines.append(")")
    (OUT / f"{cid}.ron").write_text("\n".join(lines) + "\n")
    print(f"{cid}: {len(frames)} frames of {w}x{h}, atlas {atlas.size}, {(OUT / f'{cid}.png').stat().st_size // 1024} KiB")


def main(argv: Sequence[str]) -> None:
    names = list(argv) or list(CHARACTERS)
    for cid in names:
        frames, clips = render_character(cid)
        cut_and_pack(cid, frames, clips)


if __name__ == "__main__":
    main(sys.argv[1:])
