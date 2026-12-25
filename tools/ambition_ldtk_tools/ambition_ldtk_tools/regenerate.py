"""Make one generator-made room again, whole, and leave every other room alone.

    level regenerate LEVEL [--dry-run] [--allow-others]

Runs the room's generator script exactly as a district run does, limited to
the room (`make_specs.py --apply --rooms=LEVEL`): its spec, then the
generator's later steps (entity adds, paints), which are written to be
repeated. The script comes from the world's generated record, or else from the
one generator whose sources name the level.

The generator runs against a scratch copy of the worlds
(`AMBITION_LDTK_WORLDS_DIR`), so a failed or refused run touches nothing.
The command prints the semantic diff and lists the levels that changed; then
it installs each changed world file, unless that file changed meanwhile.
A change to any level other than LEVEL (art republished under another room's
props, say) installs nothing unless you pass `--allow-others`. `--dry-run`
installs nothing.

An LDtk-owned room is not regenerated. One edited in LDtk since its generator
wrote it is refused by the generator: keep the edit (`level ownership adopt`)
or move it into the script (then `--overwrite-hand-edits` passes through).
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        prog="ambition_ldtk_tools level regenerate", description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1], formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    ap.add_argument("level")
    ap.add_argument("--dry-run", action="store_true", help="show what would change; install nothing")
    ap.add_argument("--allow-others", action="store_true", help="install changes to other levels too")
    ap.add_argument("--overwrite-hand-edits", action="store_true", help="discard LDtk edits to this room")
    ap.add_argument("--ldtk", type=Path, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)

    try:
        with generate(args.level, args.ldtk, overwrite_hand_edits=args.overwrite_hand_edits) as run:
            return _install_run(args, *run)
    except Refused as why:
        print(why, file=sys.stderr)
        return why.code


class Refused(Exception):
    def __init__(self, message: str, code: int = 2):
        super().__init__(message)
        self.code = code


@contextlib.contextmanager
def generate(level: str, ldtk: Path | None = None, *, overwrite_hand_edits: bool = False):
    """Run `level`'s generator in a scratch copy of the worlds; yield
    `(scratch, live, saved, records, generator)`: the scratch directory, each
    world's real path and bytes before the run, its record's bytes, and the
    script. Raises `Refused` when the room has no generator or it failed."""
    from ambition_ldtk_tools import generated_record, room_overrides
    from ambition_ldtk_tools.ldtk import scenery_file
    from ambition_ldtk_tools.ldtk.locate import display, resolve_ldtk
    from ambition_ldtk_tools.ldtk.paths import WORLDS_DIR_ENV, _repo_root, default_worlds_dir

    world = resolve_ldtk(ldtk, level)
    status, generator = generated_record.owner(world, level)
    if status == "ldtk-owned":
        raise Refused(f"{level} is LDtk-owned: edit it directly, or `level ownership release {level} --ldtk {display(world)}` "
                      "to give it back to its generator.")
    if not generator:
        if status == "unrecorded":
            raise Refused(f"no generator makes {level}: it is authored in LDtk. Edit it with the entity/intgrid commands.")
        raise Refused(f"{level} is recorded as generated, but no record names its generator: run that "
                      f"generator once (make_rooms records it).")
    root = _repo_root()
    script = root / generator
    if not script.exists():
        raise Refused(f"{level}'s recorded generator {generator} does not exist")
    text = script.read_text()
    if "make_rooms(" not in text and "selected_rooms(" not in text:
        raise Refused(f"{generator} cannot make one room alone yet (it makes rooms without district_kit.make_rooms, "
                      f"which reads --rooms). Run the whole generator, then review `diff semantic`.")

    live_dir = default_worlds_dir()
    with tempfile.TemporaryDirectory(prefix="ambition-regen-") as scratch:
        scratch = Path(scratch)
        live: dict[str, Path] = {}
        for path in sorted(live_dir.glob("*.ldtk")):
            live[path.name] = path.resolve()
            shutil.copyfile(path.resolve(), scratch / path.name)
            record = generated_record.record_path(path)
            if record.exists():
                shutil.copyfile(record, generated_record.record_path(scratch / path.name))
            # Read-only inputs of the run: the room's cards and its recorded
            # overrides (applied when the generator records the room).
            for sidecar in (scenery_file.path_for(path), room_overrides.path_for(path)):
                if sidecar.exists():
                    shutil.copyfile(sidecar, scratch / sidecar.name)
        saved = {name: (scratch / name).read_bytes() for name in live}
        records = {name: _read(generated_record.record_path(scratch / name)) for name in live}

        command = [sys.executable, str(script), "--apply", f"--rooms={level}"]
        if overwrite_hand_edits:
            command.append("--overwrite-hand-edits")
        print(f"$ {' '.join(command[1:])}   [{status}; in a scratch copy of the worlds]", flush=True)
        # District generators write their specs under the temp directory by
        # a fixed name: a private one keeps two runs from sharing them.
        (scratch / "tmp").mkdir()
        env = {**os.environ, WORLDS_DIR_ENV: str(scratch), "TMPDIR": str(scratch / "tmp")}
        done = subprocess.run(command, cwd=root, capture_output=True, text=True, env=env)
        if done.returncode != 0:
            print("\n".join((done.stdout + done.stderr).strip().splitlines()[-25:]), file=sys.stderr)
            raise Refused(f"generator failed (exit {done.returncode}); nothing installed", done.returncode)
        yield scratch, live, saved, records, generator


def _install_run(args, scratch, live, saved, records, generator) -> int:
    from ambition_ldtk_tools import generated_record
    from ambition_ldtk_tools.edit.semantic_diff import compare, format_text
    from ambition_ldtk_tools.ldtk.transaction import changed_levels

    changed: dict[str, set[str]] = {}
    for name in live:
        after = (scratch / name).read_bytes()
        if after != saved[name]:
            before_project, after_project = json.loads(saved[name]), json.loads(after)
            changed[name] = changed_levels(before_project, after_project)
            print(format_text(compare(before_project, after_project, before_label=name, after_label=name)).rstrip())
    others = sorted(f"{lv} ({name})" for name, levels in changed.items() for lv in levels if lv != args.level)
    if not changed:
        print(f"{args.level}: no change (the generator makes it as the world holds it)")
    if others and not args.allow_others:
        print(f"\nnothing installed: the run also changed {', '.join(others)}. Art republished under their "
              f"props, or a generator step that is not limited to the room. Rerun with --allow-others to install it all.",
              file=sys.stderr)
        return 1
    if args.dry_run:
        print("dry run: nothing installed")
        return 0
    conflicts = [name for name in changed if live[name].read_bytes() != saved[name]]
    if conflicts:
        print(f"nothing installed: {', '.join(conflicts)} changed while the generator ran; run again", file=sys.stderr)
        return 1
    for name in live:
        record = generated_record.record_path(scratch / name)
        if name in changed:
            _install(scratch / name, live[name])
        if _read(record) != records[name] and record.exists():
            _install(record, generated_record.record_path(live[name]))
    print(f"regenerated {args.level} with {generator}" + (f"; installed {', '.join(sorted(changed))}" if changed else ""))
    return 0


def _read(path: Path) -> bytes | None:
    return path.read_bytes() if path.exists() else None


def _install(source: Path, target: Path) -> None:
    staged = target.with_name(f".{target.name}.regen")
    shutil.copyfile(source, staged)
    staged.replace(target)


if __name__ == "__main__":
    raise SystemExit(main())
