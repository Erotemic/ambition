# Sequester legacy rooms into their own world file

Status: executed 2026-12-19. Date opened: 2026-12-18.
Recon receipts below are from commit `f57bdb7c51`.

## What changed

Six early rooms moved out of `fantasy.ldtk` into a new optional world file,
`legacy_rooms.ldtk` (map-assets submodule):

* `under_town_pipes`
* `drain_alley`
* `combat_calibration_lab`
* `first_system_boss`
* `gate_stack_lower`
* `pirate_sky_arena`

The rooms are preserved, not deleted. They load at boot like every other
world file; the move is organizational, not a gameplay change.

## Why a new file, not `sandbox.ldtk`

The plan opened targeting `sandbox.ldtk`. The move tool
(`ambition_ldtk_tools world move-levels`) refused: the two files' entity
definitions had drifted apart incompatibly. `Prop`, `ShrineSpawn` and the
`AmbitionCameras` layer carry the same identifiers at different uids with
different fields; `CameraZone` lost fields; the `intro_lab` tileset is absent
from sandbox. Reconciling would have meant duplicate-identifier defs or
surgery on sandbox's shared defs — a worse trade than the problem. The
maintainer approved a new file instead. `world move-levels --init` builds it
from fantasy's own defs, so the six rooms moved with zero def reconciliation
and zero risk to sandbox.

## How it was done

* `world move-levels fantasy.ldtk legacy_rooms.ldtk --init` moved the six
  levels. The semantic diff reads as a file move: six `level_removed`, and the
  other 61 Fantasy levels report "no difference".
* Pack symlink `game/ambition_content/assets/worlds/legacy_rooms.ldtk`. The
  game, `build.rs` embedding, and the tooling all resolve worlds through that
  directory, so the link is what makes the new file reachable.
* `worlds.ron` lists it as an optional world (no `required` field, like the
  other dimensions). `sandbox.ldtk` remains the required primary.
* The world-count test and `scripts/baselines/authored_levels_baseline.json`
  were updated: the six names move from the `fantasy.ldtk` floor to a
  `legacy_rooms.ldtk` floor. The baseline edit is surgical; `--bless` is not
  usable here because the survival check scans generated `.agent/` snapshots.

## Guards

* `cargo test -p ambition_content --lib` is green, including the world
  manifest, the merged room set, no duplicate room ids across worlds, gate
  portals, and `each_shipped_room_cutscene_is_read_from_its_world_file`.
* `validate` passes for both `fantasy.ldtk` and `legacy_rooms.ldtk`. The two
  gate rings in `gate_stack_lower` (`intro_portal_zone`, `math_gate_home_zone`)
  are exempt as `gate_network.ron` rings once the pack symlink exists.
* `the_fantasy_country` dev-checks are id-based over the merged set, so they
  still run.

## Decisions

* The gate-network `home_gate_stack` dimension label stays `dimension:
  "fantasy"`. The rooms remain Fantasy-dimension rooms; moving the LDtk file
  does not change where they sit in the game world, and the label feeds the
  `every_terminal_away_from_home_posts_a_way_home` exemption.
* Area cards ("The Drain Market", "The Gate Stack") and boss/quest data are
  unchanged; they key by room id and survive the move.

## Notes

* The six formed a closed cluster with exactly one link to the hub
  (`gate_stack_lower -> central_hub_complex`), so the move detached them from
  Fantasy cleanly. Cross-file room links resolve from the merged room set.
* `check_authored_levels_survive.py` reports pre-existing `math.ldtk` and
  `sandbox.ldtk` losses (submodule/baseline drift in files this change never
  touched). The `fantasy.ldtk` and `legacy_rooms.ldtk` floors are clean.