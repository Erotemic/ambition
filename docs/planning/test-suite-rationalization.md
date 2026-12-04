# Test-suite rationalization

**Status:** in progress, started 2026-12-04 (Jon: "we probably have too many
tests, not merely too many slow tests").
**Goal:** routine verification of a change in under 20 minutes, build
included where practical, with strong coverage of the engine's consequential
contracts. Confidence per unit of engineering cost, not test count.
**Policy:** [testing and validation](../concepts/testing-and-validation.md).
**Earlier plan:** [the 2026-10-26 consolidation plan](test-suite-consolidation-action-plan-2026-10-26.md)
asked for a written record before each probe deletion. This effort replaces
that rule with the grouped record below.

## Baseline

The per-test ledger (`dev/ambition_dev_measurements/test_cost.jsonl`,
`scripts/measure/test_cost_report.py`). Test time is the sum over tests; a
run with six threads takes about a sixth of it.

| Row | Tests | Test time | app_it |
|---|---:|---:|---|
| 2026-12-02, libtest import, before the first dev-check move | | | 1722 tests, 63 749 s |
| 2026-12-03 full gate (`0b703d221`) | 12 549 | 68 045 s (18.9 h) | 1558 tests, 41 297 s |

Of the 2026-12-03 row: unit tests 10 519 (18 572 s), app_it 1558
(41 297 s), the other integration binaries 472 (8 176 s).

## What changed, and why

### Runner: unit tests in one process per crate (2026-12-04, `ae90a4385`)

nextest starts a process for each test, and each process loaded the shared
content and art again (about 8 s). Every crate's unit tests now run in one
libtest process. This is a performance change; it removes no coverage.

| Crate | Tests | nextest test time | libtest wall |
|---|---:|---:|---:|
| `ambition_content` | 558 | 4606 s | 103 s |
| `ambition_platformer2d_actor` | 595 | 2792 s | 15 s |
| `ambition_platformer2d_publication` | 183 | 2228 s | 9 s |
| `ambition_render` | 555 | 2079 s | 11 s |
| `ambition_platformer2d_runtime` | 286 | 914 s | 10 s |
| `ambition_platformer2d_assets` | 77 | 891 s | 29 s |
| `ambition_demo_sanic` | 103 | 834 s | 52 s |
| `ambition_demo_mary_o` | 197 | 727 s | 19 s |
| `ambition_sprite_sheet` | 168 | 592 s | 45 s |

Shared-process check: each failure in these runs was run alone as well, and
failed the same way.

Defect found later the same day: `cargo test` stops at the first binary that
fails, so from `ae90a4385` on, one red crate's unit tests hid every crate
after it in the run (17 of 124 binaries ran in the first `--changed` run).
Every libtest job now passes `--no-fail-fast`, as nextest already did.

### Selection: `./run_tests.sh --changed` (2026-12-04)

The routine check of a change runs what the change selects
(`scripts/lib/test_selection.py`; `scripts/select_tests.py` explains it): the
changed crates and their dependents by the manifests; the `app_it` modules
whose source names a changed crate, through umbrella aliases and re-exports;
a smoke set of cheap `app_it` modules (mean of 10 s or less, 56 modules); for
a submodule or tool, the crates with a symlink into it or a string literal
naming it. A path no rule places selects the default plan.

Every job builds what the workspace run builds (`--workspace` and its
features) and narrows what runs: nextest by `package()`, unit tests by a
cargo runner that skips the other crates' binaries
(`scripts/lib/unit_test_runner.py`), `app_it` by module filters. Measured:
naming two crates with `-p` after a warm workspace build compiled for 2 min,
and `--workspace` with most crates excluded for 2.5 min, because cargo unifies
features over the crates it is given. Excluding two crates compiled nothing.

### Removed: one boss's choreography (2026-12-04)

The fight files of the T-rex, the Mockingbird, Wolfenstein, Hunny, the
Inugami, the Flying Spaghetti Monster, the Supreme Leader and the void
fighters, and the single-boss files `castle_godwin_variants`,
`spectral_wolf`, `marshal_gallus`, `the_gnu_ton_apples`, `gram_reaper`,
`the_trex_is_drawn_from_his_parts`, `the_mockingbirds_sharks_flee`,
`new_car`, `the_final_boss_stands_on_full_stack`,
`the_robots_fireball_against_the_mockingbird`, `gnu_ton_in_a_match` and
`the_behemoth_shoots_from_its_eyes`; the stage-jet encore of
`the_boss_stage_has_scripted_pyro`; the two content triggers of
`cut_rope_arena`; three of the Shock Warden's four shield tests.

Why: each asserted one boss's authored moves, timings, positions or poses.
Those change whenever the fight is tuned, which is ordinary feature work, and
a regression in them is seen at once in play. They are not engine contracts.

What still covers bosses: `every_boss_shows_its_name` wakes every shipped
boss in its room; `boss_lifecycle`, `boss_replay_retraction` (a replay that
undoes a defeat), `boss_contact_iframes`, `boss_motion_parity`,
`symmetry_attunement` (the generic encounter path),
`a_boss_special_runs_on_the_extension_host` (boss modules on the extension
host, under rollback), `every_hit_on_a_sandbag_lands_under_rollback`, the
module-versus-native parity tests of `ambition_content`, and the guard's own
unit tests (`ambition_combat::guard`). `gnu_ton_fight` is kept for now: it
is being edited by another agent.

Kept as a reproduction: `dev_checks::kernel_lift_double_carry`, the only
reproduction of the open "Kernel lift double carry" queue defect.

### Removed: one-time diagnostics (2026-12-04)

Print-only probes and measurements whose question is answered and recorded
in the planning pages: the NA-2b guest probes
(`a_guest_app_applies_the_host`, 17), the NA-2 hosted-world measurement,
`room_rollback_census`, `room_rollback_host`, `walked_route_census`,
`nav_graph_census`, `grounded_attack_momentum`, `mary_o_archetype_census`,
`shield_ring_probe`, and the PROBE tests in
`how_much_of_the_peer_checksum_actually_varies` (4),
`which_hashed_entry_moves_when_the_bag_does` (2), `d71_transaction_census`
(2), `does_a_presence_probed_row_move_when_its_value_does`,
`f1_blocks_against_collision`, `a_recharacterize_request_crosses_a_rewind`,
`smash_ride`, `smash_cpus_damage_each_other`, `the_robots_fireball_hops`,
`walking_into_a_loading_zone` (one), and the three `SetFlagsRequested`
straddle playtests of `a_bag_changed_mid_window_reaches_the_save`.

Why: a diagnostic answers one question. The answers are in the pages that
cite them; the code is in git history (`git log --diff-filter=D --
game/ambition_app/tests/<file>.rs`). Kept: the measurements an owning script
runs (`hall_redecode_census`, `parallax_theme_retires_on_walk`,
`boot_budget`), the failure-bisection helpers of `rollback_exit_oracle` and
`rollback_lifecycle_reset`, the rollback coverage audit listings, and a probe
another check cites as evidence for an open item.

### Removed: Smash mechanics tested again through the Ambition host (2026-12-04)

`smash_in_the_host` went from 72 tests to 41. Removed: the knockback
acceptance matrix (`ring_out`, `launched`, and its percent-scale sweep in
`dev_checks`); single fighters' moves and feel (the crawler, the pogo, Oiler's
geyser, the puppy slug, George's weight, the dash-less fighters, a portrait,
a polygon move); CPU guarding and senses; the grab follow-ups on the pad
(pummel, throw, mash, trigger guard); the second unattended profile and the
second pad-claim and disconnect variants; respawn invulnerability and
recovery; a ratchet that the grid's move tables "only grow". Also removed:
`smash_cpu_cognition` (the Emmy mirror and CPU frames), `smash_reaction_poses`,
`smash_cpus_damage_each_other`, `the_trap_holds_her_under`, eleven of the
admiral's shark-ride tests in `smash_ride`, ten fighters' specials in
`smash_hit_properties`, four roster reports and skins in
`smash_roster_movesets`, and the PCA's sprite in `duel_arena`.

Why: each tested one fighter's authored kit, or a Smash mechanic whose own
tests are in the Smash demo (`ambition_demo_smash_app`'s `smash_it`: select,
pads, stocks, KO, respawn, CPU play, cleanup, hitlag) or in
`ambition_combat`'s unit tests (staling, fixed and growing knockback,
percent). Played through the whole Ambition host, each cost 10 to 115 s.

What stays in the host: the road from the title to a match and back, a
second match, pausing and quitting, a pad given back, cross-game isolation
(`mary_o_plays_the_same_after_ambition_and_smash_had_the_host`), the
keyboard and pad stack, a speculative verdict that must not arm a countdown
or show on a card, rollback coverage of a hosted match, the roster and pack
parity checks, the stage's launch law reaching a seat, and the three hit
properties that are engine rules (clash before damage, a transcendent volume,
a hit that ends a paralysis).

### Removed: one item's, one fighter's or one scene's manifestation (2026-12-04)

`robot_blade_at_home` (the blade's feel), `admiral_gun_sword`,
`boomerang_hits_both_legs`, `director_teleport_blink`,
`the_director_leaves_a_note`, `the_guitar_answers_a_climb`, `hall_barks`,
`level_one_withholds_the_large_kit`, `a_body_stands_on_the_halls_giant`,
`the_cart_of_the_wake_room`, and the three-state walk of
`the_hub_switch_shifts_the_hall`.

Why: each played the whole app to show one authored thing doing what it was
authored to do. What stays: the capabilities they use have their own tests
(`hand_fired_held_shot`, `projectile_portal_transit`'s one contact budget per
leg, the hub switch's state in the save, the movement and combat crates' unit
tests).

### Kept as a measurement instrument

`dev_checks::smash_cpus_damage_each_other::two_cpus_in_the_shipped_composition_damage_each_other`
is the instrument `scripts/measure/measure_duel_roster.py` and
`measure_duel_rung_sensitivity.py` drive (they pass `--include-ignored`). That
CPUs fight is the Smash demo's own test.

## Next

1. One feature's feel (one item, one character, one scene), and content that
   is checked only for existing in its current form.
2. The world walks in `dev_checks/`: in use by the world authors; decide with
   them.
3. Where app_it time goes; shared fixtures; concurrency. The repo tooling
   job took 1002 s in the 2026-12-03 full run.
4. Validate the selection against history: commits that changed a crate and
   an `app_it` test together, and the ledger's failure rows.
