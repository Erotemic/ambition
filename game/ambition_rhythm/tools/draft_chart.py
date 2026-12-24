#!/usr/bin/env python3
"""Draft a chart from the note timeline of a rendered song.

The renderer writes each note of a song, with its time, beside the song's
audio. This tool picks the notes that one instrument plays, and gives each a
lane that follows the tune: a higher note is a lane to the right. The draft is
a start. Edit the chart file after, and do not draft over an edited one.

    python3 game/ambition_rhythm/tools/draft_chart.py make_no_mistakes \
        --tune lead keytar twin --rhythm rhythm_r --gap 0.25
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
GENERATED = REPO / "tools/ambition_music_renderer/generated"
CHARTS = REPO / "game/ambition_rhythm/assets/charts"
# The charts of a song that a band plays in the world, one for each instrument.
PARTS = REPO / "game/ambition_tables/assets/charts"
LANES = 5


def cut(timeline: dict, cuts: list[str]) -> dict:
    """The timeline of a song made from parts of the render, for a cue that
    has rings between its parts. Each cut is FROM-TO@AT, in seconds."""
    spans = []
    for text in cuts:
        span, at = text.split("@")
        spans.append((*map(float, span.split("-")), float(at)))

    def moved(rows: list[dict], key: str) -> list[dict]:
        out = []
        for start, end, at in spans:
            for row in rows:
                if start - 0.05 <= row[key] < end - 0.05:
                    row = dict(row)
                    row[key] = max(at, row[key] - start + at)
                    if key == "start_seconds" and "end_seconds" in row:
                        row["end_seconds"] = row["end_seconds"] - start + at
                    out.append(row)
        return out

    return dict(timeline, notes=moved(timeline["notes"], "start_seconds"), grid=moved(timeline["grid"], "time_seconds"),
                sections=moved(timeline["sections"], "start_seconds"), duration_seconds=max(at + end - start for start, end, at in spans))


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


def melody(voices: list[list[dict]], beat: float) -> list[dict]:
    """One tune from the voices that carry it. The first voice that plays has
    the tune, and a later voice answers where all before it rest."""
    tune: list[dict] = []
    for voice in voices:
        spans = [(o["time"], o["end"]) for o in tune]
        tune += [dict(o, lead=True) for o in voice
                 if all(o["time"] >= end - 0.05 * beat or o["time"] <= start - 0.45 * beat for start, end in spans)]
        tune.sort(key=lambda o: o["time"])
    return tune


def one_part(tune: list[dict], rhythm: list[dict], beat: float) -> list[dict]:
    """The tune, and the rhythm guitar where the tune rests.

    A rest of a bar or more in the tune is the rhythm guitar's own riff: all of it.
    Between two phrases of a tune only its accented chords are played. The
    muted strokes there are heard as drums, and hide the tune."""
    picked = list(tune)
    for onset in rhythm:
        since = min((onset["time"] - o["end"] for o in tune if o["time"] <= onset["time"]), default=99.0)
        until = min((o["time"] - onset["time"] for o in tune if o["time"] > onset["time"]), default=99.0)
        accent = len(set(onset["pitches"])) >= 3
        riff = since + until >= 4 * beat and since > -0.05 * beat and until > 0.7 * beat
        if riff or (accent and min(since, until) > 0.7 * beat):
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


def phrases(part: list[dict], beat: float, rests: bool = True) -> list[range]:
    """The onsets that belong together: one instrument, no rest of a beat and
    a half (unless `rests` is false), and one line of four bars."""
    found, start = [], 0
    for i in range(1, len(part) + 1):
        if (i == len(part) or part[i]["lead"] != part[i - 1]["lead"]
                or (rests and part[i]["time"] - min(part[i - 1]["end"], part[i]["time"]) > 1.5 * beat)
                or int(part[i]["time"] / (16 * beat) + 1e-6) != int(part[start]["time"] / (16 * beat) + 1e-6)):
            found.append(range(start, i))
            start = i
    return found


def lanes_of(part: list[dict], beat: float, voice=max, fixed: dict[int, int] | None = None, rests: bool = True) -> list[int]:
    """The lane of each onset's top pitch. In a phrase, one pitch is one lane,
    and the lanes go up as the pitches do. When a phrase has more pitches than
    there are lanes, a step of the tune still moves to the next lane.

    `voice` is `min` for a part whose bass note names its chord. `fixed` gives
    the lane of each pitch, for a drum kit."""
    if fixed:
        return [fixed[voice(onset["pitches"])] for onset in part]
    lanes: list[int] = []
    for phrase in phrases(part, beat, rests):
        pitches = sorted({voice(part[i]["pitches"]) for i in phrase})
        count = len(pitches)
        spread = min(LANES, count)
        first = (LANES - spread) // 2 if part[phrase.start]["lead"] else 0
        home = {pitch: first + (rank * (spread - 1) + (count - 1) // 2) // max(1, count - 1) for rank, pitch in enumerate(pitches)}
        for i in phrase:
            top = voice(part[i]["pitches"])
            lane = home[top]
            if i > phrase.start:
                before = voice(part[i - 1]["pitches"])
                if top > before and lane <= lanes[-1]:
                    lane = min(LANES - 1, lanes[-1] + 1)
                elif top < before and lane >= lanes[-1]:
                    lane = max(0, lanes[-1] - 1)
            lanes.append(lane)
    return lanes


def draft(timeline: dict, tune: list[str], rhythm: list[str], gap_beats: float, voice=max, fixed=None, rests=True) -> dict:
    grid = timeline["grid"]
    beat = grid[1]["time_seconds"] - grid[0]["time_seconds"]
    end = timeline["duration_seconds"]
    voices = [join_tremolo(onsets(timeline, [voice]), beat) for voice in tune]
    part = one_part(melody(voices, beat), onsets(timeline, rhythm), beat)
    for onset in part:
        onset["time"] = max(0.0, snap(onset["time"], beat / 12))
    part = thin(part, gap_beats * beat)
    notes = []
    for i, (onset, lane) in enumerate(zip(part, lanes_of(part, beat, voice, fixed, rests))):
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
    parser.add_argument("--part", help="the instrument, for a song with a chart for each: <cue>.<part>.chart.ron")
    parser.add_argument("--tune", nargs="+", required=True, help="the score's groups that carry the tune, the most important first")
    parser.add_argument("--rhythm", nargs="+", default=[], help="the groups that play where the tune rests")
    parser.add_argument("--gap", type=float, default=0.5, help="the least time between two notes, in beats")
    parser.add_argument("--lowest", action="store_true", help="the lanes follow the lowest pitch of each chord")
    parser.add_argument("--sparse", action="store_true", help="a rest does not end a phrase, for chords that are far apart")
    parser.add_argument("--lane", nargs="+", default=[], metavar="PITCH=LANE", help="the lane of each pitch, for drums",
                        type=lambda text: tuple(map(int, text.split("="))))
    parser.add_argument("--cut", nargs="+", default=[], metavar="FROM-TO@AT", help="the parts of the render that are the song")
    parser.add_argument("--title", help="the song's name, where the score's is longer")
    parser.add_argument("--force", action="store_true", help="write over a chart that exists")
    args = parser.parse_args()
    [source] = (GENERATED / args.cue / "latest/authoring").glob("*.note_timeline.json")
    name = f"{args.cue}.{args.part}" if args.part else args.cue
    out = (PARTS if args.part else CHARTS) / f"{name}.chart.ron"
    if out.exists() and not args.force:
        raise SystemExit(f"{out} exists; --force writes over it")
    timeline = json.loads(source.read_text())
    if args.cut:
        timeline = cut(timeline, args.cut)
    if args.title:
        timeline["title"] = args.title
    for section in timeline["sections"]:
        section["label"] = section["label"].split(":")[0]
    chart = draft(timeline, args.tune, args.rhythm, args.gap, min if args.lowest else max, dict(args.lane), not args.sparse)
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
