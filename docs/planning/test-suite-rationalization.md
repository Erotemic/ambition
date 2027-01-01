# Test-suite rationalization

**State:** open. The routine check of a change takes under 20 minutes. The third pass
below is left, and [queue 4](queues/engine-pictures-and-speed.md) selects it.

Jon, 2026-12-04: "We probably have too many tests, not merely too many slow tests."

**Goal:** the routine check of a change takes under 20 minutes with its build, and the
important contracts of the engine keep strong cover. Count confidence for the cost, not
tests. The policy is in [testing and validation](../concepts/testing-and-validation.md).

## Local edit feedback (SA1)

`./run_tests.sh --local` runs the check of the owner of each changed path. Warm, it
answers a change of one crate in seconds. It does not replace `--changed` or the full run.

- A step that ran no test, or a path that no rule places, is NOT VERIFIED. It is never
  green.
- Move an assertion to a cheaper owner test only when it proves the same rule. Keep one
  test of the real composition for behavior that depends on it.
- Use shared fixtures. Do not add a permanent test for each variant of content.
- Record the time from edit to result at the
  [performance owner](engine/performance-and-iteration.md).

## Protect these behaviors

- Rollback registration and its poison controls: `rollback_coverage.rs`.
- Changed state across a real rewind: `rollback_exit_oracle.rs`,
  `rollback_populated_timeline.rs` and the save-mirror tests.
- Room re-entry, replay and saved state: `canonical_reconstitution.rs`.
- Checkpoint death and custody of items: `death_restores_the_checkpoint.rs` and
  `carried_item_crosses_rooms.rs`.
- Session cleanup across games: `shell_host_lifecycle.rs` and `shell_host_rendered.rs`.
- The road from input to action: `smash_in_the_host.rs` and
  `an_edit_reaches_the_shipped_game.rs`.
- Scheduler order and cycles: `update_schedule_census.rs`.
- Two peers and two live rooms: `two_peers.rs` and `two_players_two_live_rooms.rs`.
- Discovery of tests: `app_it_sync.rs`.

Protect the **failure**, not the size of the file or its helpers. A helper must not remove
the premise of a test. A test that never enters its world is not evidence.

## What does not get a test in the suite

- The authored moves, times, positions or poses of one boss, fighter or item. They change
  when the fight is tuned, and a fault shows at once in play.
- A probe whose question has an answer. Put the answer in its owner page.
- A mechanic that the tests of a smaller composition already cover.
- A walk through one place, the day of one resident, or one scene. These go to
  `dev_checks/`.

Keep these, because a script or an open item uses them: the instrument that
`scripts/measure/measure_duel_roster.py` drives, the bisection helpers of
`rollback_exit_oracle`, and `dev_checks::kernel_lift_double_carry`.
`every_boss_of_the_shipped_rooms_has_a_copy_in_the_hall` fails on purpose when a copy is
missing: Jon asked for that on 2026-11-11.

## Worklist: the third audit pass (2026-12-27)

Each step is one commit. After a step, run the modules that it changed, and `app_it_sync`
when a file moves.

1. **Time the new tests and write the tiers again.** The tiers are lists of names from a
   run of 2026-12-08, so a newer test is in none of them, however long it takes. Take a
   full `app_it` run with six threads and `--report-time`. Then run
   `python3 scripts/measure/slow_tier.py --routine --from-log <log> --write`, and the same
   with `--wide`. Write the tiers again only when the routine check passes 20 minutes:
   times near the limit move with the load of the machine.
2. **Move or join single scenes.**

   | Tests | Do this |
   |---|---|
   | `the_night_mail` without `a_bounty_goes_in_the_purse` (2), and the two evenings of Goose and Wren in `hobford_band` | Move to `dev_checks/` |
   | `mara_town_talk_goes_round`, `the_king_leaves_his_bomb_bag` | Remove. Tests of scenes that repeat, and of pickups, cover them |
   | The five tests in `the_ship_of_the_imagination` that try one act inside the ship | Join: do each act on foot, board once, do each act again |
   | `shuriken_are_authored_in_rhai` | Keep. Assert more than one star, not the tuned rate |

3. **Move the playthroughs of the story to `dev_checks/`**: `the_trip_for_help` (3),
   `the_man_who_lives_on_a_comet` (1), `the_western_fights_can_be_won` (2) and
   `the_cartographers_go_home_by_halfway_siding` (10). Keep the two
   `a_run_begins_at_each_milestone_*` tests of the last one. Run all of them once after
   the move. [Queue 2](queues/countries-and-story.md) owns the route.
4. **Remove measuring scripts that nothing uses**, each with its test:
   `measure_sheet_occupancy`, `pose_body_box_distinctness`, `measure_move_clock_shape`,
   `audit_test_corpus`, `measure_installer_call_coverage`,
   `repeated_statements_in_one_function`, `measure_symbol_sites_by_system`,
   `measure_portrait_tier_headroom`, `unpriced_baseline_crates`, `authoring_surface`.
   Keep `messages_nothing_reads`, `measure_id_prefixes_spelled_twice`,
   `one_owner_per_canonical_identity`, `demo_resources_inserted_at_plugin_build`,
   `measure_system_sets_without_members`, `measure_tier_variant_scaling` and
   `measure_unreferenced_workspace_dependencies`: their tests check the real tree.
5. **Delete or join tests inside the crates.** See the
   [worklist](test-consolidation-worklist.md).

Keep `a_rewind_keeps_to_its_room`, `card_tables_in_a_hosted_world`, each `two_peers_*`
test, `a_companions_fight_survives_every_rewind`, `story_mechanics_land`,
`npcs_fight_beside_you` and `a_journey_over_rooms`.

## Decided: not done

**One prepared cast for all Apps of a run** (2026-12-18). Each App digests the cast, which
costs about 0.5 s on a thread that the boot does not wait for. The digest feeds the
admission of peers, so a cache needs an exact key, and no exact key costs less than the
digest. Equality of the definitions is weaker: it takes `0.0` and `-0.0` as equal. Open
this again only if a run shows that this thread delays a test.
