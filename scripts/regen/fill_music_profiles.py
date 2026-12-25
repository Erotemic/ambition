#!/usr/bin/env python3
"""Add the smaller package encodings to music that was published before them.

    python3 scripts/regen/fill_music_profiles.py --plan
    python3 scripts/regen/fill_music_profiles.py [--cue id,id] [--jobs 4]

`library.json` names `encoding_profiles` for the music producer. A new render
encodes each profile from its own PCM (`render/encoding_profiles.py`). A cue
that was published before the profile has no such files, so its package gets
the desktop files. This command decodes the published files and encodes the
profile from them. It does not render a score.

The new bundle keeps the recipe of the old one. Thus `music.sh --check` gives
the same state as before, and the next render replaces these files with files
that come from PCM. Each file must keep its frame count and its sample rate:
the playback description and the layer clocks read them.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts"), str(ROOT / "tools/ambition_sprite2d_renderer")]

from ambition_sprite2d_renderer.publication_store import Store  # noqa: E402
from lib.content_libraries import read_libraries, relative, selected_manifest  # noqa: E402

UNIT = "producer:music:cue:"


def tags(source: Path) -> dict[str, str]:
    """The Vorbis comments of a published file, chapters included."""
    from ambition_music_renderer.render.export import format_ogg_timestamp

    found = json.loads(subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "stream_tags", "-show_chapters", "-of", "json", str(source)],
        check=True, capture_output=True, text=True,
    ).stdout)
    metadata = {key: value for key, value in found["streams"][0].get("tags", {}).items() if key != "encoder"}
    # FFmpeg takes the times and the names out of the comments.
    for number, chapter in enumerate(found.get("chapters", []), 1):
        metadata[f"CHAPTER{number:03d}"] = format_ogg_timestamp(float(chapter["start_time"]))
        metadata[f"CHAPTER{number:03d}NAME"] = chapter.get("tags", {}).get("title", "")
    return metadata


def encode(source: Path, target: Path, quality: float) -> None:
    import soundfile as sf
    from ambition_music_renderer.render.export import write_ogg_from_audio

    pcm, rate = sf.read(source, dtype="float32", always_2d=True)
    write_ogg_from_audio(pcm, rate, target, quality=quality, metadata=tags(source), deterministic=True)
    before, after = sf.info(source), sf.info(target)
    if (before.frames, before.samplerate, before.channels) != (after.frames, after.samplerate, after.channels):
        raise ValueError(f"{source}: the encoding changed the clock: {before.frames} frames at "
                         f"{before.samplerate} Hz became {after.frames} at {after.samplerate} Hz")


def description(source: Path, target: Path) -> None:
    """The published playback description, with the digests of the new files."""
    playback = copy.deepcopy(json.loads(source.read_text())["music_playback"])
    for section in playback["sections"]:
        for product in section["products"]:
            product["sha256"] = hashlib.sha256((target.parent / product["path"]).read_bytes()).hexdigest()
    target.write_text(json.dumps({"music_playback": playback}, indent=2) + "\n")


def fill(store: Store, unit: str, key: str, profiles: dict, workers: ThreadPoolExecutor) -> tuple[str, int, int]:
    manifest = store.bundle(key)
    cue = unit.removeprefix(UNIT)
    prefix = f"audio/music/generated/{cue}/"
    base = store.root / "bundles" / key
    members = {logical: (base / row["path"], row["role"], row["tier"]) for logical, row in manifest["files"].items()}
    # The desktop description names its files under the cue's own directory.
    runtime = {logical.removeprefix(prefix): path for logical, (path, role, _) in list(members.items())
               if role == "runtime" and logical.startswith(prefix)}
    was = sum(path.stat().st_size for path in runtime.values())
    size = 0
    with tempfile.TemporaryDirectory(prefix="music-profile-") as temporary:
        for name, quality in profiles.items():
            if any(logical.startswith(f"profiles/{name}/") for logical in members):
                continue
            root = Path(temporary) / name
            jobs = [
                workers.submit(encode, path, root / tail,
                               quality["mix_quality" if tail.endswith("full.ogg") else "stem_quality"])
                for tail, path in runtime.items() if tail.endswith(".ogg")
            ]
            for job in jobs:
                job.result()
            for tail, path in runtime.items():
                if tail.endswith(".adaptive_manifest.json"):
                    description(path, root / tail)
                elif not tail.endswith(".ogg"):
                    raise ValueError(f"{cue}: no encoding rule for {tail}")
            for tail in runtime:
                members[f"profiles/{name}/{prefix}{tail}"] = (root / tail, "runtime", "full")
                size += (root / tail).stat().st_size
        accepted = store.accept(unit, members, manifest["recipe"], parents=manifest["parents"],
                                member_parents=manifest.get("member_parents"), roots=manifest.get("roots"))
    return accepted, was, size


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cue", help="only these cues, with commas between them")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--plan", action="store_true", help="name the cues and stop")
    args = parser.parse_args()
    path = selected_manifest(ROOT)
    library = next(iter(read_libraries([path]).values())).manifest
    profiles = library["producers"]["music"].get("encoding_profiles", {})
    store = Store(path.parent / relative(library["publication"]))
    selection = store.selected()
    wanted = set(args.cue.split(",")) if args.cue else None
    units = {
        unit: key for unit, key in sorted(selection["bundles"].items())
        if unit.startswith(UNIT) and (wanted is None or unit.removeprefix(UNIT) in wanted)
    }
    if wanted and (unknown := wanted - {unit.removeprefix(UNIT) for unit in units}):
        raise SystemExit(f"no published cue: {', '.join(sorted(unknown))}")
    pending = {
        unit: key for unit, key in units.items()
        if not all(any(logical.startswith(f"profiles/{name}/") for logical in store.bundle(key)["files"])
                   for name in profiles)
    }
    print(f"{len(pending)} of {len(units)} cues have no files for {', '.join(profiles)}", flush=True)
    if args.plan or not pending:
        for unit in pending:
            print(" ", unit.removeprefix(UNIT))
        return 0
    replacements, was, now = {}, 0, 0
    with ThreadPoolExecutor(args.jobs) as workers:
        for number, (unit, key) in enumerate(pending.items(), 1):
            replacements[unit], desktop, size = fill(store, unit, key, profiles, workers)
            was, now = was + desktop, now + size
            print(f"{number}/{len(pending)} {unit.removeprefix(UNIT)}: "
                  f"{desktop / 2**20:.1f} -> {size / 2**20:.1f} MiB", flush=True)
    # A cue that another agent published in the meantime keeps its new bundle.
    moved = store.selected()["bundles"]
    replacements = {unit: key for unit, key in replacements.items() if moved.get(unit) == pending[unit]}
    store.publish(replacements, selection)
    print(f"published {len(replacements)} cues: {was / 2**20:.0f} -> {now / 2**20:.0f} MiB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
