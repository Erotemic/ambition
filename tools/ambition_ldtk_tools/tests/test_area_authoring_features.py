#!/usr/bin/env python3
"""Feature tests for ``ambition_ldtk_tools area create`` beyond the
basic smoketest:

- ``--dry-run`` builds the level entirely in memory, prints a preview,
  and does NOT mutate the file.
- ``connect_to:`` inserts a reciprocal ``LoadingZone`` into an existing
  target level.
- Biome metadata (``biome`` / ``music_track`` / etc.) is emitted as
  level field instances.
- Unknown entity identifiers and unknown fields produce actionable
  error messages with suggestions.

Run directly:
    python tools/ambition_ldtk_tools/tests/test_area_authoring_features.py

Exit code 0 means every feature behaves as documented.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from ambition_ldtk_tools.ldtk.paths import default_sandbox_ldtk  # noqa: E402

# tools/ambition_ldtk_tools/tests/test_area_authoring_features.py -> repo root
REPO_ROOT = Path(__file__).resolve().parents[3]
LDTK_PATH = default_sandbox_ldtk()
PKG_ROOT = REPO_ROOT / "tools" / "ambition_ldtk_tools"


def run_tool(
    spec_path: Path, ldtk_path: Path, *extra_args: str
) -> subprocess.CompletedProcess:
    cmd = [
        sys.executable,
        "-m",
        "ambition_ldtk_tools",
        "area",
        "create",
        str(spec_path),
        "--ldtk",
        str(ldtk_path),
        *extra_args,
    ]
    env = {**os.environ, "PYTHONPATH": str(PKG_ROOT)}
    return subprocess.run(cmd, capture_output=True, text=True, env=env)


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    raise SystemExit(1)


def test_dry_run_does_not_modify_file(tmp_path: Path) -> None:
    td = tmp_path
    spec_path = td / "dry.json"
    spec_path.write_text(
        json.dumps(
            {
                "id": "dryrun_area",
                "level_id": "dryrun_level",
                "world_x": 24000,
                "world_y": 1024,
                "px_wid": 256,
                "px_hei": 128,
                "fill_collision": "empty",
                "entities": [
                    {
                        "type": "PlayerStart",
                        "px": [16, 16],
                        "size": [28, 46],
                        "fields": {"name": "dry_spawn"},
                    },
                ],
            }
        )
    )
    ldtk_copy = td / "sandbox_dry.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)
    before_mtime = ldtk_copy.stat().st_mtime_ns
    before_size = ldtk_copy.stat().st_size

    r = run_tool(spec_path, ldtk_copy, "--dry-run")
    if r.returncode != 0:
        fail(f"dry-run exited {r.returncode}: {r.stderr}")
    if "preview" not in r.stdout:
        fail(f"dry-run did not print 'preview' header. stdout: {r.stdout!r}")
    if "no file written" not in r.stdout:
        fail("dry-run did not announce that no file was written")

    after_mtime = ldtk_copy.stat().st_mtime_ns
    after_size = ldtk_copy.stat().st_size
    if after_mtime != before_mtime or after_size != before_size:
        fail("dry-run mutated the LDtk file (mtime/size changed)")
    project = json.loads(ldtk_copy.read_text())
    if any(l.get("identifier") == "dryrun_level" for l in project.get("levels", [])):
        fail("dry-run wrote the new level into the LDtk file")
    print("ok: dry-run does not modify file or insert level")


def test_biome_metadata_lands_as_level_fields(tmp_path: Path) -> None:
    td = tmp_path
    ldtk_copy = td / "sandbox_biome.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)

    spec_path = td / "biome_spec.json"
    spec_path.write_text(
        json.dumps(
            {
                "id": "biome_area",
                "level_id": "biome_level",
                "world_x": 24500,
                "world_y": 1024,
                "px_wid": 256,
                "px_hei": 128,
                "fill_collision": "empty",
                "biome": "cave",
                "music_track": "original_lofi_loop",
                "ambient_profile": "damp",
                "visual_theme": "blue",
                "entities": [
                    {
                        "type": "PlayerStart",
                        "px": [16, 16],
                        "size": [28, 46],
                        "fields": {"name": "biome_spawn"},
                    },
                ],
            }
        )
    )
    r = run_tool(spec_path, ldtk_copy, "--no-repair")
    if r.returncode != 0:
        fail(f"biome metadata run exited {r.returncode}: {r.stderr}")

    project = json.loads(ldtk_copy.read_text())
    new_level = next(
        (l for l in project["levels"] if l["identifier"] == "biome_level"),
        None,
    )
    if new_level is None:
        fail("biome_level was not inserted")
    fields = {
        f["__identifier"]: f.get("__value") for f in new_level.get("fieldInstances", [])
    }
    expected = {
        "activeArea": "biome_area",
        "biome": "cave",
        "music_track": "original_lofi_loop",
        "ambient_profile": "damp",
        "visual_theme": "blue",
    }
    for k, v in expected.items():
        if fields.get(k) != v:
            fail(f"level field {k!r} = {fields.get(k)!r}, want {v!r}")
    print("ok: biome / music / ambient / theme land as level field instances")


def test_a_new_level_can_be_painted_with_water(tmp_path: Path) -> None:
    """A made level carries every IntGrid layer its project defines: the
    Searchlight Moor's bog, the tar pits and the Bamboo Pass's stream were
    each painted after their room was made, and the paint was refused (the
    level had no Water layer) until it did."""
    ldtk_copy = tmp_path / "sandbox_water.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)
    spec_path = tmp_path / "water_spec.json"
    spec_path.write_text(json.dumps({
        "id": "water_area", "level_id": "water_level", "world_x": 24500, "world_y": 2048,
        "px_wid": 256, "px_hei": 128, "fill_collision": "empty",
        "entities": [{"type": "PlayerStart", "px": [16, 16], "size": [28, 46], "fields": {"name": "water_spawn"}}],
    }))
    r = run_tool(spec_path, ldtk_copy, "--no-repair")
    if r.returncode != 0:
        fail(f"area create exited {r.returncode}: {r.stderr}")
    paint = subprocess.run(
        [sys.executable, "-m", "ambition_ldtk_tools", "intgrid", "paint", "--ldtk", str(ldtk_copy), "--level", "water_level",
         "--layer", "Water", "--value", "2", "--px", "32,64", "--size", "64,32", "--no-repair"],
        capture_output=True, text=True, env={**os.environ, "PYTHONPATH": str(PKG_ROOT)},
    )
    if paint.returncode != 0:
        fail(f"painting the new level's Water exited {paint.returncode}: {paint.stderr}")
    level = next(l for l in json.loads(ldtk_copy.read_text())["levels"] if l["identifier"] == "water_level")
    water = next(li for li in level["layerInstances"] if li["__identifier"] == "Water")
    if sum(1 for v in water["intGridCsv"] if v == 2) != 8:
        fail("the painted Water cells did not land")


def test_a_room_moved_in_the_editor_stays_put_when_regenerated(tmp_path: Path) -> None:
    """Jon (2026-10-30) lays a region out by default from its generator and
    then moves rooms in the LDtk editor: `--keep-position` regenerates a room
    where it stands, and without it the spec's place wins (a relayout)."""
    ldtk_copy = tmp_path / "sandbox_moved.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)
    spec_path = tmp_path / "moved_spec.json"
    spec_path.write_text(json.dumps({
        "id": "moved_area", "level_id": "moved_level", "world_x": 24500, "world_y": 2048,
        "px_wid": 256, "px_hei": 128, "fill_collision": "empty",
        "entities": [{"type": "PlayerStart", "px": [16, 16], "size": [28, 46], "fields": {"name": "moved_spawn"}}],
    }))
    if run_tool(spec_path, ldtk_copy, "--no-repair").returncode != 0:
        fail("making the level failed")

    def place():
        level = next(l for l in json.loads(ldtk_copy.read_text())["levels"] if l["identifier"] == "moved_level")
        return level["worldX"], level["worldY"]

    # The author moves it in the editor.
    project = json.loads(ldtk_copy.read_text())
    level = next(l for l in project["levels"] if l["identifier"] == "moved_level")
    level["worldX"], level["worldY"] = 24800, 2304
    ldtk_copy.write_text(json.dumps(project))
    r = run_tool(spec_path, ldtk_copy, "--no-repair", "--replace-existing", "--keep-position")
    if r.returncode != 0:
        fail(f"regenerating in place exited {r.returncode}: {r.stderr}")
    if place() != (24800, 2304):
        fail(f"the moved room went back to its spec's place: {place()}")
    if run_tool(spec_path, ldtk_copy, "--no-repair", "--replace-existing").returncode != 0:
        fail("relayout failed")
    if place() != (24500, 2048):
        fail(f"without --keep-position the spec's place wins: {place()}")


def test_connect_to_inserts_reciprocal_loading_zone(tmp_path: Path) -> None:
    td = tmp_path
    ldtk_copy = td / "sandbox_connect.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)

    # Place the new level in a fresh corridor of the world frame so it
    # does not overlap existing levels.
    spec_path = td / "connect_spec.json"
    spec_path.write_text(
        json.dumps(
            {
                "id": "connect_area",
                "level_id": "connect_level",
                "world_x": 25000,
                "world_y": 1024,
                "px_wid": 256,
                "px_hei": 128,
                "fill_collision": "empty",
                "entities": [
                    {
                        "type": "PlayerStart",
                        "px": [16, 16],
                        "size": [28, 46],
                        "fields": {"name": "connect_spawn"},
                    },
                    {
                        "type": "LoadingZone",
                        "px": [200, 16],
                        "size": [48, 96],
                        "fields": {
                            "id": "connect_entry",
                            "name": "connect_entry",
                            "activation": "Door",
                            "target_room": "central_hub_main",
                            "target_zone": "connect_door",
                            "bidirectional": True,
                        },
                    },
                ],
                "connect_to": [
                    {
                        "target_room": "central_hub_main",
                        # Pick coordinates that don't overlap any existing entity in
                        # central_hub_main. The hub is sparse near (240, 600) and
                        # this 16x96 footprint slots into the lower-floor zone.
                        "px": [240, 600],
                        "size": [16, 96],
                        "id": "connect_door",
                        "target_zone": "connect_entry",
                        "activation": "Door",
                        "bidirectional": True,
                    },
                ],
            }
        )
    )
    r = run_tool(spec_path, ldtk_copy, "--no-repair")
    if r.returncode != 0:
        fail(
            f"connect_to run exited {r.returncode}\n--- stdout ---\n{r.stdout}\n--- stderr ---\n{r.stderr}"
        )

    project = json.loads(ldtk_copy.read_text())
    hub = next(
        (l for l in project["levels"] if l["identifier"] == "central_hub_main"),
        None,
    )
    if hub is None:
        fail("central_hub_main not in project")
    ambition = next(
        (lay for lay in hub["layerInstances"] if lay["__identifier"] == "Ambition"),
        None,
    )
    if ambition is None:
        fail("central_hub_main has no Ambition layer")
    found = None
    for inst in ambition["entityInstances"]:
        if inst["__identifier"] != "LoadingZone":
            continue
        fields = {
            f["__identifier"]: f.get("__value") for f in inst.get("fieldInstances", [])
        }
        if fields.get("id") == "connect_door":
            found = (inst, fields)
            break
    if found is None:
        fail("reciprocal LoadingZone 'connect_door' not inserted into central_hub_main")
    inst, fields = found
    if fields.get("target_room") != "connect_level":
        fail(
            f"reciprocal LoadingZone target_room {fields.get('target_room')!r} != 'connect_level'"
        )
    if fields.get("target_zone") != "connect_entry":
        fail(
            f"reciprocal LoadingZone target_zone {fields.get('target_zone')!r} != 'connect_entry'"
        )
    print("ok: connect_to inserts reciprocal LoadingZone into the target level")

    # A second run replaces its own door, with the same identity, and the hub
    # still reads as its generator left it.
    from ambition_ldtk_tools import generated_record

    generated_record.record(ldtk_copy, ["central_hub_main"])
    spec = json.loads(spec_path.read_text())
    spec["connect_to"][0]["px"] = [256, 600]
    spec_path.write_text(json.dumps(spec))
    r = run_tool(spec_path, ldtk_copy, "--no-repair", "--replace-existing", "--overwrite-hand-edits")
    assert r.returncode == 0, r.stderr
    project = json.loads(ldtk_copy.read_text())
    hub = next(l for l in project["levels"] if l["identifier"] == "central_hub_main")
    doors = [
        (e["iid"], e["px"]) for lay in hub["layerInstances"] for e in lay.get("entityInstances") or []
        if any(f["__identifier"] == "id" and f.get("__value") == "connect_door" for f in e["fieldInstances"])
    ]
    assert doors == [(inst["iid"], [256, 600])]
    assert generated_record.owner_in(ldtk_copy, hub, project)[0] == "generated"


def test_unknown_entity_type_suggestion(tmp_path: Path) -> None:
    td = tmp_path
    ldtk_copy = td / "sandbox_typo.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)
    spec_path = td / "typo_spec.json"
    spec_path.write_text(
        json.dumps(
            {
                "id": "typo_area",
                "level_id": "typo_level",
                "world_x": 10_000_000,
                "world_y": 0,
                "px_wid": 256,
                "px_hei": 128,
                "fill_collision": "empty",
                "entities": [
                    {"type": "PlayerStrt", "px": [16, 16], "size": [28, 46]},
                ],
            }
        )
    )
    r = run_tool(spec_path, ldtk_copy, "--dry-run")
    if r.returncode == 0:
        fail("typo run unexpectedly succeeded")
    msg = (r.stderr or "") + (r.stdout or "")
    if "Did you mean 'PlayerStart'" not in msg:
        fail(f"missing suggestion for typo. output: {msg}")
    print("ok: unknown entity type produces 'Did you mean ...' suggestion")


def test_unknown_field_rejected(tmp_path: Path) -> None:
    td = tmp_path
    ldtk_copy = td / "sandbox_field.ldtk"
    shutil.copy2(LDTK_PATH, ldtk_copy)
    spec_path = td / "field_spec.json"
    spec_path.write_text(
        json.dumps(
            {
                "id": "field_area",
                "level_id": "field_level",
                # Far from any authored level — see `test_unknown_entity_type_suggestion`.
                "world_x": 10_000_000,
                "world_y": 256,
                "px_wid": 256,
                "px_hei": 128,
                "fill_collision": "empty",
                "entities": [
                    {
                        "type": "PlayerStart",
                        "px": [16, 16],
                        "size": [28, 46],
                        "fields": {"not_a_real_field": 42},
                    },
                ],
            }
        )
    )
    r = run_tool(spec_path, ldtk_copy, "--dry-run")
    if r.returncode == 0:
        fail("unknown-field run unexpectedly succeeded")
    msg = (r.stderr or "") + (r.stdout or "")
    if "no field 'not_a_real_field'" not in msg:
        fail(f"missing actionable error for unknown field. output: {msg}")
    print("ok: unknown field produces actionable error")


def main() -> int:
    if not LDTK_PATH.exists():
        print(f"error: missing source LDtk file {LDTK_PATH}", file=sys.stderr)
        return 1

    # Both forms supported: pytest provides `tmp_path` per-test, the
    # script form below mints a single TemporaryDirectory and reuses
    # it for the whole batch.
    with tempfile.TemporaryDirectory() as td:
        td_path = Path(td)
        test_dry_run_does_not_modify_file(td_path)
        test_biome_metadata_lands_as_level_fields(td_path)
        test_connect_to_inserts_reciprocal_loading_zone(td_path)
        test_unknown_entity_type_suggestion(td_path)
        test_unknown_field_rejected(td_path)
    print("PASS: all author_ldtk_area feature tests")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
