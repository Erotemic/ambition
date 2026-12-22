#!/usr/bin/env python3
"""Draft a chart from the note timeline of a rendered song.

The renderer writes each note of a song, with its time, beside the song's
audio. This tool picks the notes that one instrument plays, and gives each a
lane that follows the tune: a higher note is a lane to the right. The draft is
a start. Edit the chart file after, and do not draft over an edited one.

    python3 game/ambition_rhythm/tools/draft_chart.py make_no_mistakes \
        --lead lead twin --rhythm rhythm_r
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
GENERATED = REPO / "tools/ambition_music_renderer/generated"
CHARTS = REPO / "game/ambition_rhythm/assets/charts"
LANES = 5


def onsets(timeline: dict, groups: list[str]) -> list[dict]:
    """The notes of `groups` that start together, as one onset each."""
    found: list[dict] = []
    notes = [n for n in timeline["notes"] if n["group"] in groups]
    for note in sorted(notes, key=lambda n: (n["start_seconds"], n["pitch"])):
        if found and note["start_seconds"] - found[-1]["time"] < 0.03:
            onset = found[-1]
            onset["pitches"].append(note["pitch"])
            onset["end"] = max(onset["end"], note["end_seconds"])
            onset["velocity"] = max(onset["velocity"], note["velocity"])
        else:
            found.append({"time": note["start_seconds"], "end": note["end_seconds"],
                          "pitches": [note["pitch"]], "velocity": note["velocity"]})
    return found


def one_part(lead: list[dict], rhythm: list[dict], beat: float) -> list[dict]:
    """The lead where it plays, and the rhythm where the lead rests."""
    picked = [dict(o, lead=True) for o in lead]
    for onset in rhythm:
        if all(not (t - 0.6 * beat < onset["time"] < e + 0.6 * beat)
               for t, e in ((o["time"], o["end"]) for o in lead)):
            picked.append(dict(onset, lead=False))
    return sorted(picked, key=lambda o: o["time"])


def join_tremolo(part: list[dict], beat: float) -> list[dict]:
    """A pitch repeated fast for a beat or more is one held note."""
    joined: list[dict] = []
    i = 0
    while i < len(part):
        j = i
        while (j + 1 < len(part) and part[j + 1]["pitches"] == part[i]["pitches"]
               and part[j + 1]["time"] - part[j]["time"] < 0.3 * beat):
            j += 1
        if part[j]["time"] - part[i]["time"] > 0.95 * beat:
            joined.append(dict(part[i], end=part[j]["end"]))
        else:
            joined.extend(part[i:j + 1])
        i = j + 1
    return joined


def snap(time: float, step: float) -> float:
    return round(time / step) * step


def thin(part: list[dict], gap: float) -> list[dict]:
    """Drop the weaker of two onsets that are nearer than `gap`."""
    kept: list[dict] = []
    for onset in part:
        if kept and onset["time"] - kept[-1]["time"] < gap - 1e-6:
            if onset["velocity"] > kept[-1]["velocity"] + 6:
                kept[-1] = onset
            continue
        kept.append(onset)
    return kept


def lanes_of(part: list[dict], beat: float) -> list[int]:
    """The lane of each onset's top pitch: its rank among the pitches near it,
    and always a move the same way as the tune."""
    lanes: list[int] = []
    for i, onset in enumerate(part):
        near = sorted({max(o["pitches"]) for o in part
                       if abs(o["time"] - onset["time"]) < 6 * beat and o["lead"] == onset["lead"]})
        top = max(onset["pitches"])
        rank = near.index(top)
        lane = 2 if len(near) == 1 else round(rank * (LANES - 1) / (len(near) - 1))
        if i:
            before = max(part[i - 1]["pitches"])
            if top == before:
                lane = lanes[-1]
            elif top > before and lane <= lanes[-1]:
                lane = min(LANES - 1, lanes[-1] + 1)
            elif top < before and lane >= lanes[-1]:
                lane = max(0, lanes[-1] - 1)
        lanes.append(lane)
    return lanes


def draft(timeline: dict, lead: list[str], rhythm: list[str], gap_beats: float) -> dict:
    grid = timeline["grid"]
    beat = grid[1]["time_seconds"] - grid[0]["time_seconds"]
    end = timeline["duration_seconds"]
    part = one_part(join_tremolo(onsets(timeline, lead), beat), onsets(timeline, rhythm), beat)
    for onset in part:
        onset["time"] = max(0.0, snap(onset["time"], beat / 12))
    part = thin(part, gap_beats * beat)
    notes = []
    for i, (onset, lane) in enumerate(zip(part, lanes_of(part, beat))):
        after = part[i + 1]["time"] if i + 1 < len(part) else end
        bits = 1 << lane
        # A strong strum of a chord is two lanes.
        chord = len(onset["pitches"]) > 1 and (onset["velocity"] >= 104 or not onset["lead"])
        on_beat = abs(onset["time"] / beat - round(onset["time"] / beat)) < 0.01
        if chord and on_beat:
            other = lane + 1 if lane + 1 < LANES else lane - 1
            bits |= 1 << other
        length = min(onset["end"], after - 0.25 * beat, end) - onset["time"]
        sustain = snap(length, beat / 4) if length >= 0.9 * beat else 0.0
        sustain = min(sustain, end - onset["time"])
        before = onset["time"] - part[i - 1]["time"] if i else 9.0
        quick = before < 0.4 * beat
        hammer = quick and bits.bit_count() == 1 and bits != notes[-1]["lanes"]
        bar = int(onset["time"] / (4 * beat) + 1e-6)
        # A star phrase: two bars of each sixteen.
        star = bar % 16 in (6, 7)
        notes.append({"time": round(onset["time"], 4), "lanes": bits, "sustain": round(sustain, 4),
                      "kind": "HammerOn" if hammer else "Strum", "star": star})
    return {
        "title": timeline["title"], "lanes": LANES, "duration": end, "notes": notes,
        "beats": [{"time": round(g["time_seconds"], 4), "bar": bool(g["major"])} for g in grid],
        "sections": [{"time": round(s["start_seconds"], 4), "name": s["label"].replace("_", " ")}
                     for s in timeline["sections"]],
    }


def ron(chart: dict) -> str:
    def note(n: dict) -> str:
        fields = [f"time: {n['time']}", f"lanes: 0b{n['lanes']:05b}"]
        if n["sustain"]:
            fields.append(f"sustain: {n['sustain']}")
        if n["kind"] != "Strum":
            fields.append(f"kind: {n['kind']}")
        if n["star"]:
            fields.append("star: true")
        return "(" + ", ".join(fields) + ")"

    def beat(b: dict) -> str:
        return f"(time: {b['time']}" + (", bar: true)" if b["bar"] else ")")

    lines = ["// Drafted by game/ambition_rhythm/tools/draft_chart.py. Bit 0 of `lanes` is the left lane.",
             "(", f"    title: {json.dumps(chart['title'])},", f"    lanes: {chart['lanes']},",
             f"    duration: {chart['duration']},", "    notes: ["]
    lines += [f"        {note(n)}," for n in chart["notes"]]
    lines += ["    ],", "    beats: ["]
    beats = [beat(b) for b in chart["beats"]]
    lines += ["        " + ", ".join(beats[i:i + 4]) + "," for i in range(0, len(beats), 4)]
    lines += ["    ],", "    sections: ["]
    lines += [f"        (time: {s['time']}, name: {json.dumps(s['name'])})," for s in chart["sections"]]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("cue")
    parser.add_argument("--lead", nargs="+", required=True, help="the score's groups that carry the tune")
    parser.add_argument("--rhythm", nargs="+", default=[], help="the groups that play where the lead rests")
    parser.add_argument("--gap", type=float, default=0.5, help="the least time between two notes, in beats")
    parser.add_argument("--force", action="store_true", help="write over a chart that exists")
    args = parser.parse_args()
    [source] = (GENERATED / args.cue / "latest/authoring").glob("*.note_timeline.json")
    out = CHARTS / f"{args.cue}.chart.ron"
    if out.exists() and not args.force:
        raise SystemExit(f"{out} exists; --force writes over it")
    chart = draft(json.loads(source.read_text()), args.lead, args.rhythm, args.gap)
    out.write_text(ron(chart))
    notes = chart["notes"]
    print(f"{out.relative_to(REPO)}: {len(notes)} notes, {len(notes) / chart['duration']:.1f} a second")
    for i, section in enumerate(chart["sections"]):
        to = chart["sections"][i + 1]["time"] if i + 1 < len(chart["sections"]) else chart["duration"]
        inside = [n for n in notes if section["time"] <= n["time"] < to]
        by_lane = [sum(n["lanes"] >> lane & 1 for n in inside) for lane in range(LANES)]
        print(f"  {section['name']:14} {len(inside) / (to - section['time']):4.1f}/s  lanes {by_lane}"
              f"  held {sum(n['sustain'] > 0 for n in inside)}  hammer {sum(n['kind'] != 'Strum' for n in inside)}")


if __name__ == "__main__":
    main()
