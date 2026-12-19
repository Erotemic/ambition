# Sequester legacy rooms into the sandbox world

Status: plan only. Not selected for execution. Date opened: 2026-12-18.
Recon receipts below are from commit `f57bdb7c51`.

## Goal

Move six old rooms out of the Fantasy dimension and into the sandbox world
file. Keep the rooms in the game. Do not delete them. The rooms are early
work that no longer belongs in the Fantasy country, so they move to the
sandbox world, which is the development and holding world.

The six rooms are:

* `under_town_pipes`
* `drain_alley`
* `combat_calibration_lab`
* `first_system_boss`
* `gate_stack_lower`
* `pirate_sky_arena`

This is an authored-content change. It moves level data between two LDtk
world files. It does not change room geometry, room logic, or engine code.

## Current authority

* LDtk owns world and level authoring.
* `game/ambition_content/assets/data/worlds.ron` lists the world files. Its
  rule is: "One world file is one dimension; the rooms of every file join one
  room set." Rooms are addressed by id from the merged set, not by file.
* The six rooms are authored levels in
  `game/ambition_map_assets/ambition_content/worlds/fantasy.ldtk` (map-assets
  submodule). `fantasy.ldtk` holds 67 levels today.
* The target file is
  `game/ambition_map_assets/ambition_content/worlds/sandbox.ldtk`. It holds
  169 levels today and is `required: true` in `worlds.ron`.

## Verified facts (recon, commit `f57bdb7c51`)

These facts make the move bounded. They are the reason this is low risk.

* **The six rooms form a closed cluster.** Every `LoadingZone` link between
  the six rooms stays inside the group. There is exactly one link out:
  `gate_stack_lower -> central_hub_complex` (zone `gate_stack_portal`). No
  other Fantasy room links into the six. Moving the six detaches them from
  Fantasy with no dangling link.
* **Cross-file room links already work.** The sandbox hub `central_hub_main`
  already has a door (`gate_stack_portal`) that targets `gate_stack_lower`,
  which lives in `fantasy.ldtk` today. The engine resolves room ids from the
  merged room set (`LdtkProject::load_default_for_dev(&world_manifest())`).
  Moving `gate_stack_lower` into `sandbox.ldtk` makes that link intra-file.
  It does not create a new mechanism.
* **No level-uid collision.** Fantasy level uids are 104349-118086. Sandbox
  level uids are 1067-10605. The ranges do not overlap, so moving a level
  keeps every uid unique. Entity `iid`s travel with the level; the ranges are
  disjoint, so a collision is unlikely. Confirm during the move.
* **The map is connection-based, not file-based.** The Map page draws regions
  from edge-exit and door joins and the per-level `map_path` field
  (`crates/ambition_menu/src/map/view.rs`, `crates/ambition_menu/src/map/systems.rs`).
  Moving rooms between files does not change map regions. The six stay one
  region.
* **Content data is keyed by room id, so it survives.** `area_cards.ron`
  ("The Drain Market" = drain_alley + under_town_pipes; "The Gate Stack" =
  gate_stack_lower + combat_calibration_lab + first_system_boss), `quests.ron`
  (first_system_boss), and boss encounters all key by room id. The cutscene
  validation test loads the merged set and still passes.
* **The gate-network dimension label is authored data, not derived from the
  file.** `gate_network.ron` gives facility `home_gate_stack` the label
  `dimension: "fantasy"`. The engine reads that label from the authored data
  (`game/ambition_content/src/gate_network.rs`), not from the LDtk file. The
  move does not silently change gate dialing. The label becomes stale; see
  the decision below.
* **Baselines are keyed by world file.** `scripts/baselines/authored_levels_baseline.json`
  holds a room-name list per file. The six names move from the `fantasy.ldtk`
  list to the `sandbox.ldtk` list.
* **No content decision is attached to these rooms.** A search of
  `docs/authoring/content-decisions.md` finds no ruling for the six.

## Executable work

1. **Move the level data.** Extract the six level objects from `fantasy.ldtk`
   and append them to `sandbox.ldtk`. Keep identifiers, zones, entities, and
   links unchanged. There is no ready-made "move level between files" command;
   `tools/ambition_ldtk_tools` `level_clone` shows the pattern for carrying uid
   and iid safely. Write both files.
2. **Reposition the cluster.** The six sit at Fantasy coordinates (for example
   `gate_stack_lower` at 4928,0). Position does not affect connectivity, which
   is zone-based. Offset the whole cluster into an empty region of sandbox
   space so it does not overlap sandbox levels on the flat map.
3. **Confirm the move with the semantic diff.** Run
   `PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff`
   on each changed file (see `tools/ambition_ldtk_tools/README.md#semantic-diff`).
   The verdict should read as a file move, not serializer churn.
4. **Re-baseline.** Regenerate `scripts/baselines/authored_levels_baseline.json`
   so the six names move to the sandbox list. Review `routine_skip_wide.txt`
   and `rollback_schema_baseline.rs`.
5. **Settle the content decisions below.** At minimum, decide the
   `home_gate_stack` dimension label.
6. **Review tests that assert world-file membership.** Search for any test
   that asserts a room's world file or iterates one file's rooms. Recon found
   none that hard-assert file membership. The cutscene test and the
   `the_fantasy_country` dev-checks are id-based and merged-set based, so they
   survive. Update any file-membership assertion that the search finds.
7. **Run the verification gates below.**
8. **Commit.** The LDtk change lives in the `game/ambition_map_assets`
   submodule. Push the submodule before the superproject pointer. Put the
   baseline, content-data, and test changes in the superproject. Carry the
   co-author trailer.

## Acceptance

* The six rooms load and play from `sandbox.ldtk`. A traveller can reach
  `gate_stack_lower` from the hub door and return.
* `fantasy.ldtk` no longer contains the six rooms. The other 61 Fantasy rooms
  are unchanged and still connect to each other.
* No dangling room link. The semantic diff reads as a file move.
* Content validation passes, including
  `each_shipped_room_cutscene_is_read_from_its_world_file`.
* `cargo test -p ambition_app --test app_it` passes for the touched population.
* `cargo check -p ambition_app` passes.
* The authored-levels baseline is regenerated and consistent.

## Forbidden regressions

* Do not delete any of the six rooms. Sequester, not remove.
* Do not change room geometry, collision, or logic as part of the move.
* Do not break the hub-to-`gate_stack_lower` link or the return link.
* Do not leave a Fantasy room pointing at a moved room in a way the merged
  room set cannot resolve.
* Do not commit binary asset files. The move edits text LDtk JSON only.
* Do not sweep unrelated working-tree changes into the commit.

## Maintainer decisions

These are content choices. They do not block the move, but they should be
settled with the maintainer.

* **Gate-network dimension label.** `home_gate_stack` is labelled
  `dimension: "fantasy"`. After the move its rooms live in the sandbox file.
  Relabel it to `"sandbox"`? This is a real behaviour choice: sandbox-dimension
  rings are exempt from `every_terminal_away_from_home_posts_a_way_home`. Keep
  the label, or update it.
* **sandbox.ldtk is always loaded.** It is `required: true`, the development
  entry world. The six rooms will load on every boot. That is acceptable for
  six small rooms. The alternative is a new optional world file
  (`required: false`) added to `worlds.ron`, which sequesters the rooms without
  always loading them. The maintainer asked for `sandbox.ldtk`, so that is the
  default plan.
* **Area-card grouping.** Keep "The Drain Market" and "The Gate Stack" area
  cards as they are, or retire or move them once the rooms are sequestered.
* **Dev-check naming.** `the_fantasy_country` dev-checks simulate
  `gate_stack_lower` and `pirate_sky_arena` by id. They still run after the
  move. Keep the "Fantasy country" name, or update or retire it with the move.