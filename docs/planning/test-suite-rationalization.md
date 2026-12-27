# Test-suite rationalization

**Status:** in progress, started 2026-12-04 (Jon: "we probably have too many
tests, not merely too many slow tests").
**Goal:** routine verification of a change in under 20 minutes, build
included where practical, with strong coverage of the engine's consequential
contracts. Confidence per unit of engineering cost, not test count.
**Policy:** [testing and validation](../concepts/testing-and-validation.md).
**Record rule:** the grouped record below. The earlier 2026-10-26 plan, which
asked for a record before each probe deletion, is in Git history.

## Local edit feedback (SA1)

The semantic authorability work (done 2026-12-10) added
an edit-loop objective alongside, not instead of, the routine under-20-minute
lane. Extend the existing `select_tests.py` / `scripts/lib/test_selection.py`
and established runner/preflight. First measure a no-op and a small real
native edit with the actual feature selection; package-only Cargo builds can
invalidate a warm workspace cache (see the selection receipt below).

Provide a deliberately local mode: changed paths or an explicit owner select
its cheapest relevant validation (content preflight, package check, focused
rule tests or tooling checks). Prefer tests that exercise the owner directly
without an App boot when the invariant is truly local. Where a behavior
needs installed systems, select the smallest real native composition instead.
Report commands, reasons, actual matching test count, unavailable inputs and
what remains untested; never treat an empty match or unknown owner as green.
A proposed warm target is under two minutes for native feedback. Preserve
shared Cargo target/headroom policy, feature/profile truth, and existing
assembled, Smash, replay and architecture checks when applicable.

Move an integration assertion to a cheaper owner test only when it proves the
same rule; keep an independent composition witness for integration-sensitive
behavior. Reuse fixtures and remove genuinely redundant cases instead of
adding a permanent test for every content variant. Local feedback is not
permission to weaken the final verification policy or silently change
`--changed`. Record edit-to-first-diagnostic and edit-to-result costs at the
[performance owner](engine/performance-and-iteration.md).

**Landed 2026-12-10: `./run_tests.sh --local`** (`scripts/lib/local_check.py`).
Each changed path runs its owner's check: a crate's unit tests built alone
(`cargo test -p <crate> --lib`), a crate's own test binary, an `app_it`
module as a filter of the lane's workspace build, the reading crate's
declared content check (`[package.metadata.ambition] content_check`; the
content crate declares the shipped-pack compile and content-graph
validation), the `scripts/tests` modules that name a script, the link and
anchor checks for docs. It then prints what `--changed` would still run. A
step that ran no test, or a path no rule places (the workspace manifest, an
`app_it` helper, a script no test names), is NOT VERIFIED and exits 3, and
so is a Cargo step while the lane's content precondition fails (a content
checkout without its pinned commit).

Measured 2026-12-10 on this machine, wall time including Cargo:

| Edit | First local run of the crate | Warm, after a one-line edit | The routine lane for the same edit |
|---|---|---|---|
| `crates/ambition_combat/src/damage_types.rs` | `cargo check -p`: 54.5 s; test build: 59.7 s | `cargo check -p`: 2.1 s; test build 5.6 s; `--local` ran the crate's 930 unit tests in 8.3 s, build included | 989 to 1166 s |
| `game/ambition_content/assets/data/door_locks.ron` | test build: 534 s (the crate's own feature set, once) | content check 5.4 s: dev builds read the pack from disk, so nothing rebuilds | 4 crates and 111 `app_it` modules, about 24 min of tests with six threads before the build |
| `scripts/run_tests.py` | — | its 32 named pytest modules: 60 s on six workers (345 s serially) | the whole repo tooling job |

A crate built alone unifies only its own features, so its first local run
compiles shared dependencies again (Cargo keeps both builds); after that a
local edit is incremental. The local mode does not replace `--changed`,
`required_checks.py` or the full run.

## Protect these behaviors throughout the campaign

- Rollback registration coverage and poison controls in `rollback_coverage.rs`.
- Changed state across a real rewind in `rollback_exit_oracle.rs`,
  `rollback_populated_timeline.rs`, and the active save-mirror tests.
- Room re-entry, replay, and saved state in `canonical_reconstitution.rs`.
- Checkpoint death and item custody in `death_restores_the_checkpoint.rs` and
  `carried_item_crosses_rooms.rs`.
- Cross-game session cleanup in `shell_host_lifecycle.rs` and
  `shell_host_rendered.rs`.
- Actual input-to-action and composition paths in `smash_in_the_host.rs` and
  `an_edit_reaches_the_shipped_game.rs`.
- Scheduler order and cycle detection in `update_schedule_census.rs`.
- Two peers and two live rooms in `two_peers.rs` and
  `two_players_two_live_rooms.rs`.
- The test discovery guard in `app_it_sync.rs`.

Protect the **failure mechanisms**, not the current file size or helper design.
An extracted helper must not remove a test's premise or make its assertion
vacuous. A passing test that never enters its intended world is not evidence.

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
whose source names a changed crate, through umbrella aliases, curated
facade modules and re-exports; the `app_it` modules with a string literal in
a changed line (since 2026-12-18, item 4 of [Next](#next));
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

Also removed, the same day: the actor unit test
`gnu_ton_rider_phase1_is_materially_longer_than_other_bosses`. It asserted
that GNU-ton's phase-1 pattern lasts more than three Clockwork Warden attack
cycles. It turned red when the fight was retuned (6.15 s against the
Warden's 2.19 s cycle), and it compared two bosses' tuned timings.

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

### Removed: one move's or one item's feel (2026-12-07)

`the_robots_fireball_hops::a_fireball_hops_low_and_even_and_hurts_a_standing_body_along_its_range`
(38 s), `smash_change_form::max_powers_suplex_carries_the_foe_over_his_head_and_down_behind_him`
(11 s) and `::neither_forms_up_b_carries_him_into_the_ceiling_blast_line` (25 s),
`combat_stances::the_crescent_string_is_three_steps`, `::the_crescent_string_turns_with_the_stick`
and `::a_lunge_thrust_that_lands_becomes_a_flurry` (55 s together). Times are
the 2026-12-07 full run's (six threads).

Why: each pinned one authored tuning of one fighter or item. What stays: the
projectile engine's bounce tests (`fireball_bounces_off_floor_top`, the bounce
budget, one-way tops), the charge's hand anchor, Oiler's form change and its
refusal, and each stance's whole kit with its pogo and carry.

### A checkout without its pinned content is NOT RUN (2026-12-07)

`run_tests.py` asks `scripts/content_status.py` once before its cargo jobs.
A content submodule whose checkout lacks its pinned commit (behind it,
diverged from it, or without the object), or a library source a pack declares
and this machine never generated, makes each cargo job NOT RUN with the
remedy instead of running it and reading its failures as code failures. Both
were recorded causes of false reds (2026-11-19, 2026-11-28).

Input staleness is a note, not a precondition. Its recorded inputs include
the generators' own scripts and the library manifest: on 2026-12-07
`content_status` called fonts, backgrounds, music and sfx stale and
`sprites.sh --check` called 2323 sprite targets stale for shared code, and
the full `app_it` passed on that checkout. The `sprites.sh --check` note (40 s
a lane) is replaced by `content_status` (6 s).

### Designer expectations are advisory (2026-12-07, ADR 0040)

- `every_character_says_something` is deleted. The ambient bark ticker warns
  once per character that stands on a Hall pedestal with no line, where the
  silence is seen; the character still stands.
- `every_hall_door_leads_to_a_room_that_returns_to_the_hall` is a warning of
  the content graph audit (`content_validation`), which a hot reload runs on
  each candidate. A one-way door is legal.
- Kept failing on purpose: `every_boss_of_the_shipped_rooms_has_a_copy_in_the_hall`
  (Jon asked on 2026-11-11 for a check that fails), and the mechanical
  inventories (identity resolves, a preset resolves to a melee slot, rollback
  probes, schemas reload).

### The routine lane is bounded (2026-12-07)

`./run_tests.sh --changed` skips the routine tier
(`scripts/baselines/routine_skip.txt`: each test of 10 s or more in the last
full run of its binary, and the slow tier), and a change that selects
everything runs every crate and `app_it` module under that tier instead of
the comprehensive plan. Without the bound the dependency graph made a change
to `ambition_platformer2d_core` a 65-minute check and a change to the app
crate the whole suite. `python3 scripts/measure/slow_tier.py --routine
--from-log <libtest --report-time log> --write` writes the tier from a full
run; `--from-log` repeats, and a `cargo test` log names each binary in its
`Running` lines. A test no log times keeps its row, since a lane log skips
the tier it ran under.

Measured, the worst case (a change that selects everything), six threads,
the three jobs in sequence, build included:

| Run | Integration (nextest) | Unit (libtest) | `app_it` | Total |
|---|---|---|---|---|
| 2026-12-07, tier = `app_it` only (238544be4) | 2871 s (1317 s build; 452 tests in 1550 s) | 514 s | 675 s (601 tests) | 4059 s |
| 2026-12-08, tier + the six app binaries (5d7a76f3c) | 2167 s (1477 s build; 353 tests in 687 s) | 505 s | 688 s (604 tests) | 3360 s |
| 2026-12-08, demo apps under libtest, slow unit tests tiered (d1ae558e3) | 955 s (822 s build; 203 tests in 130 s) | 383 s | 247 s demo apps + 584 s (532 tests) | 2169 s |
| 2026-12-08, tier refreshed from that run, plus the domain declaration (d1ae558e3 + step 6) | 829 s (678 s build; 203 tests in 149 s) | 367 s | 184 s demo apps + 475 s (477 tests) | 1857 s |

A routine change, measured the same way: a change to one `ambition_combat`
file (`23772e1e6`, the file touched), which selects four jobs and 149 `app_it`
modules. Every job passed.

| Run | Integration (nextest) | Unit (libtest) | Demo apps | `app_it` | Total |
|---|---|---|---|---|---|
| 2026-12-08, combat change (23772e1e6) | 264 s (150 s build; 146 tests in 111 s) | 287 s (125 crates) | 157 s | 283 s | 991 s |

A change that selects everything (a core crate, a manifest) was still over
20 minutes under that tier: 1857 s, its tests 1175 s. The tests had to give
way, since the rebuild is compile time (the workspace links with mold and
builds dev without debuginfo). So a change that reaches more than half the
workspace's crates runs under the wide tier (`scripts/baselines/routine_skip_wide.txt`,
`slow_tier.py --wide`): each test of 6 s or more, 1646 rows with the routine
tier inside it. Under it `app_it` runs the 242 routine tests under 6 s, the
demo apps their few cheap tests, and the unit job is nearly unchanged (its
time is mostly one process per crate). The comprehensive run still runs
everything, and a combat or content change keeps the routine tier.

| Run | Integration (nextest) | Unit (libtest) | Demo apps | `app_it` | Total |
|---|---|---|---|---|---|
| 2026-12-08, everything, a one-line edit of `ambition_snapshot` (99 crates rebuilt), wide tier | 266 s (188 s build) | 281 s | 12 s | 225 s | 783 s |

Every job passed. The build of a deep change scales with how much source
changed, not only with how many crates it reaches: the same 99 crates took
678 s after step 6's edits to some forty crates, and 188 s after one line.

Re-measured 2026-12-08 on a one-line edit of an `ambition_combat` file
(`crates/ambition_combat/src/damage_types.rs`, 52 crates and 149 `app_it`
modules selected), build included, after a warm build. The repo tooling job
runs whenever a crate is selected; the 991 s row above did not count it.

| Run | Repo tooling | Integration (nextest) | Unit (libtest) | Demo apps | `app_it` | Total |
|---|---|---|---|---|---|---|
| 2026-12-08, `4f488c4f9` (warm) | 266 s | 682 s (576 s build) | 310 s | 166 s | 274 s | 1727 s |
| 2026-12-08, `c06992546`: the rollback adapter at opt-level 0, `--changed` incremental | 261 s | 232 s | 307 s | 163 s | 293 s | 1277 s |
| 2026-12-08, `3358732e0`: the repo tooling tier deselected | 174 s | 234 s | 301 s | 163 s | 283 s | 1175 s |
| 2026-12-08, `27313a268`: a one-line edit of `ambition_platformer2d_core` instead (89 crates, 321 modules, the wide tier) | 192 s | 215 s | 295 s | 13 s | 204 s | 936 s |
| 2026-12-09, `4cacc1a5d`: the combat edit again, the first run after the `bevy_ecs` revert and a day of merges (test profile rebuilt) | 179 s | 660 s | 305 s | 159 s | 303 s | 1619 s |
| 2026-12-09, `4cacc1a5d`: the same edit, warm | 193 s | 229 s | 303 s | 162 s | 279 s | 1193 s |
| 2026-12-09, `ba192abe0`: the combat edit after a sweep emptied the profile (cold; the tooling job failed on an unreferenced dependency) | 208 s | 1478 s | 319 s | 164 s | 291 s | 2491 s |
| 2026-12-09, `ba192abe0`: the same edit, warm (same failure) | 176 s | 242 s | 303 s | 165 s | 298 s | 1210 s |
| 2026-12-09, `432a1de86`: the combat edit with the published sheet-text pack and the dependency removed (51 crates, 149 modules) | 168 s | 210 s | 177 s | 129 s | 291 s | 989 s |
| 2026-12-09, `432a1de86`: the same edit, run again | 164 s | 196 s | 178 s | 130 s | 299 s | 989 s |
| 2026-12-09, `ac5312192`: the combat edit after the digest change and a day of merges | 167 s | 391 s | 176 s | 126 s | 293 s | 1166 s |

Every job passed in each run from `c06992546` on, except the two `ba192abe0` runs. At `432a1de86` the unit job fell from 303 s to 178 s and the demo apps from 165 s to 130 s, because each process that builds a sprite library reads one pack of sheet texts instead of opening 15,712 files on the virtiofs checkout (see prevalidated-content-artifacts.md). The lane passes in 989 s, under 20 minutes. At `ac5312192` it took 1166 s, still under 20 minutes; the integration job rebuilt the crates a day of merges had changed (391 s against 210 s), and the other jobs matched `432a1de86`. The warm combat edit at `4cacc1a5d` is 18 s slower than at `3358732e0`, from the tests merged in the day between, and is 7 s under 20 minutes. Its jobs run one after another and the unit job runs its 127 libtest binaries one at a time, so a binary's single-threaded tail is the next lever; refreshing the routine tier from the `ceb8c7aa8` full run would not be (it puts 737 `app_it` tests at 10 s or more against the 888 the tier skips now). The core edit selects 89 of 127 crates,
so it runs under the wide tier (every test of 6 s or more goes to the full
run) and finishes sooner than the narrower combat edit; with the rollback
adapter at opt-level 0, rebuilding under a deep crate no longer pushes the
lane past 20 minutes. What moved it:

- `ambition_platformer2d_rollback_ggrs` built at opt-level 3 (`70e897f8d`,
  for 15 s on four sync tests) and sits under most of the workspace: the
  edit rebuilt it for 427 s as a library and 469 s as its test target, the
  critical path of an 812 s build. At opt-level 0 the same build is 133 s.
- The runner set `CARGO_INCREMENTAL=0` for every job. `--changed` is the
  edit-rebuild loop, so it now builds incrementally (354 s -> 133 s for the
  test build); the full run keeps it off.
- The repo tooling job deselects its 33 tests of 10 s or more
  (`scripts/baselines/routine_skip_python.txt`, `slow_tier.py --python`).
- A dirty submodule checkout is no longer a change: every run appends its
  costs to `dev/ambition_dev_measurements`, which selected the tooling job on
  the next run even with no crate edited.

The integration job was the dominant cost: 320 of its 452 tests were six
app binaries, and under libtest those binaries spent 1050 s, 67% of their
test-seconds in tests of 10 s or more. The tier now takes those tests
(118 rows). The policy binary spent 204 s, mostly walking `game/` (427K
files) once per policy; its walks are memoized and it builds at opt-level 3
(36 s).

The second run's tests took 1880 s without the build. Nextest still started
a process per test, and in the four demo app binaries every test booted the
app cold: their 150 remaining tests took 3235 test-seconds, where all 239
take about 800 under libtest. The lane now runs those binaries under libtest
(`APP_TEST_BINARIES` in `run_tests.py`). Both libtest jobs ran at full
occupancy, so the tier now also takes their tests of 10 s or more from the
run's own logs: 109 unit tests (1590 of the unit job's 2425 test-seconds)
and 72 more `app_it` tests.

The last run's tests took 1175 s; its build (678 s) recompiled from the core
crates, which a change there costs, and a change to a game crate costs a
fraction of it. The first two builds also recompiled Bevy, because the timing
harness set `RUSTC_BOOTSTRAP` for cargo itself: that flag is part of rustc's
fingerprint, so a build with it and a build without it each discard the
other's artifacts. The lane sets it only where a test binary runs (a cargo
runner), and a measurement must do the same.

What the bound costs: the routine tier now skips 1237 tests, 890 of them
`app_it` tests that boot the app for 10 s or more under six-way contention.
The full suite runs them. Times near the threshold move with contention, so
regenerating the tier from each run keeps moving tests across it: regenerate
when the lane's test time passes 20 minutes, not after every run.

### Kept as a measurement instrument

`dev_checks::smash_cpus_damage_each_other::two_cpus_in_the_shipped_composition_damage_each_other`
is the instrument `scripts/measure/measure_duel_roster.py` and
`measure_duel_rung_sensitivity.py` drive (they pass `--include-ignored`). That
CPUs fight is the Smash demo's own test.

## Worklist: the second audit pass (handoff of 2026-12-04)

Jon handed over a source-grounded audit of `app_it` (groups A01-A09, B01-B09,
C01-C09). Its rules: DELETE what is no longer a contract; MERGE observations
of one scenario into one boot; REPLACE a long scenario with a narrow real
fixture before retiring it, and show the fixture catches the defect; DEV ONLY
only for a check someone uses. A move to `dev_checks` or a deletion is not a
speedup of a test; report them apart. Status:

| Group | Subject | Status |
|---|---|---|
| A01 | coconut regrowth: 2,400-tick timer walks | narrowed: the tests shorten the palm's authored wait in the room spec to 0.5 s; the real wait, record, growth and rewind run |
| A02 | room-residency census over every character | replaced: room preparation requests both placed characters and the staged character in a compact fixture. The Hall's reveal and residency checks stay in the app. |
| A03 | death reset runs all 2,400 frames | narrowed: stops 120 frames after the reset (check distance 4, prediction 10) |
| A04 | persistent-world playthroughs (3 tests, 1,003 s) | replaced the long routes with direct room commits. The survey choices and held-item input still run in the app. Death removes the survey flag and closes its gate. A new App reads the restored item location. A door fixture checks that the destination door opens and shuts. Focused runs of the three replacements took 30, 33, and 21 s on the VM. |
| A05 | two scientists, one bench | narrowed: the sync test runs the day four times as fast; a generic contention fixture open |
| A06 | void fighters | deleted 2026-12-04; the unaware-attacker contract is now an owner test (`a_resolved_hit_makes_an_unseen_striker_a_remembered_foe`) |
| A07 | Mockingbird winded window | deleted 2026-12-04 |
| A08 | final-boss encore, guitar rays | deleted 2026-12-04; the pending-attack cancellation remains |
| A09 | GNU-ton generic portal contacts | deleted 2026-12-08: `a_gnu_ton_fist_hits_once_after_three_cuts_and_replays_its_scaled_launch` (74.9 s) and `both_gnu_ton_fists_damage_separate_bodies_through_their_paths_in_one_tick` (74.5 s) placed GNU-ton's fists by hand and spawned their hitboxes, so no fight ran; the combat owner tests hold the contracts (`a_strike_through_two_chained_pairs_hurts_where_the_room_lets_it_reach`, `a_scaled_reflected_strike_carries_its_launch_through_an_unequal_native_pair`, `a_chained_half_scale_strike_keeps_its_launch_after_the_source_rebases`). Kept: `both_gnu_ton_fists_keep_their_owner_through_scaled_pairs_and_a_third_cut`, which checks the giant's own limbs |
| B01 | Smash roster checks in separate boots | merged: five boots into `the_smash_grid_is_the_roster_the_shipped_host_can_seat`; the pinned unarmed list deleted |
| B02 | Smash ring-out matrix | deleted 2026-12-04 |
| B03 | ambient bark timing | deleted 2026-12-04 (`hall_barks`, the gallery cadence) |
| B04 | two-room feature families | six per-boss and per-feature room tests deleted. One door fixture now checks room membership, split tracking, camera bounds, and the close when the players meet. The one-player control stays. |
| B05 | peer census over seven rooms | lowered the configured total from 1,680 to 816 settled frames. The bridge replay and encounter keep their full windows. A row counts as covered only in a frame both peers compare. The agreement test and the two divergence controls pass. |
| B06 | dog navigation rollback | narrowed: the sync test stands the player on the upper deck, so the dog climbs at once instead of when its roaming happens to; the nudge control kept |
| B07 | T-rex | deleted 2026-12-04 |
| B08 | extension host adapters | narrowed: both rollback arms start the warden's cursor at the special's telegraph (`start_at_the_telegraph_of`) instead of waiting out its cycle; the saddle arm watches one turn past both ways, not two; the sentry's life is shortened to its last half second after the deploy checks. The plain-run volley test deleted: the wasm arm counts the same two strikes without rollback. The seven wielded items stay one test each: each is one boot and a few dozen ticks, and their ports differ |
| B09 | bag-save probes | deleted 2026-12-04; `probe_what_a_rollback_frame_costs` deleted; the bisection helpers kept (the documented road when the oracle is red), the link-bytes measurement kept (cited by the netcode plan) |
| C01 | character containment per id | grouped by identical probe input: 804 characters are 751 probes (bodies differ by authored size), 157.6 s to 138.0 s. Then the probe stops at an exact fixed point (a step that leaves the whole scratch body, clusters and motion model, as it found it; the input, world and `dt` are constant, so every later step would too, and the outcome is unchanged): 1,498 of 1,502 probes come to rest, 159,578 of 1,351,800 steps run, 142 s to 29 s alone. The doorway control in the core tests still sees a crawler leave |
| C02 | tutorial lesson four times | narrowed: the rewind-0 pass dropped (rewind 4 runs the same lesson and compares) |
| C03 | D71 census | probes deleted; the census stops a second after the first crossing and asserts a transaction for each room change |
| C04 | loading screen and prefetch | the hub fixture visits a prepared door outside the index-order budget and returns with the first draw held. A separate small room uses a pending load contribution as the control. The small graph checks distance and budget order. The gate check and the combined startup prefetch check stay. |
| C05 | portal scale lab approach walks | narrowed: two round trips that end just past each door |
| C06 | Versus duplicate boots | merged: the route check into the seating test, the KO cues into the two KO tests, the drawn-seat check into the 1v1 gauge test (and run in the 2v2 gauge test too) |
| C07 | Smash gravity cognition | deleted 2026-12-04 |
| C08 | autoplay itineraries | the Primeval round trip is a dev check; Math Town stays the routine itinerary |
| C09 | local-history determinism | merged: identity and values over one pair of hosts |

### Narrowed and merged: the second pass (2026-12-04)

Each change keeps its contract and removes waiting or a repeated boot.
"Before" is the 2026-12-03 full gate (six threads, the whole suite running);
"after" is one run of the thirteen changed tests at six threads. The loads
differ, so read the ratio, not the seconds.

| Test | Before | After | Change |
|---|---:|---:|---|
| `the_primeval_trail::a_palm_grows_its_coconut_the_same_under_a_rewind` | 424.9 s | 23.9 s | the palm's 30 s wait shortened to 0.5 s in the room spec |
| `the_primeval_trail::a_palm_grows_a_taken_coconut_again` | 55.1 s | 8.7 s | the same; stops 1.5 s after the growth |
| `the_primeval_trail::a_regrown_coconut_keeps_its_extent_through_both_reconstructions` | 48.4 s | 9.5 s | the same |
| `rollback_lifecycle_reset::a_player_death_reset_survives_the_rollback_window` | 500.4 s | 70.1 s | stops 120 frames after the reset |
| `two_scientists_share_one_bench::the_bench_changes_hands_the_same_under_a_sync_test` | 310.5 s | 77.7 s | a day four times as fast |
| `d71_transaction_census::a_room_change_on_the_shipped_host_opens_a_readiness_transaction` | 213.4 s | 52.1 s | stops a second after the first crossing |
| `portal_scale_lab::walking_back_and_forth_through_the_scaling_doors_halves_and_restores_the_upright_body` | 216.5 s | 103.5 s | two round trips ending past each door |
| `intro_training::the_lesson_waits_for_a_landing_and_a_real_hit_under_rewinds` | 197.8 s | 122.3 s | the rewind-0 pass dropped |
| `shell_host_lifecycle::two_local_histories_name_and_compute_the_same_world` | 76.0 s (two tests) | 59.0 s | one pair of hosts for both comparisons |
| `smash_roster_movesets::the_smash_grid_is_the_roster_the_shipped_host_can_seat` | 5 tests, 5 boots | 33.9 s | one boot |
| `versus_stage` route and KO cue checks | 3 boots | none extra | folded into the seating and KO tests |

A second batch, run as one set of fourteen tests at six threads:

| Test | Before | After | Change |
|---|---:|---:|---|
| `a_boss_special_runs_on_the_extension_host::a_rollback_replays_the_fan_and_its_strike_latch` | 121.6 s | 47.3 s | starts at the volley's telegraph |
| `a_boss_special_runs_on_the_extension_host::a_rollback_replays_the_saddle_points_held_arm` | 119.6 s | 65.9 s | starts at the saddle point's telegraph; one turn past both ways |
| `a_boss_special_runs_on_the_extension_host::a_wielded_sentry_deploys_a_module_entity_on_the_extension_host` | 76.7 s | 16.3 s | the turret's last half second, not its 5 s |
| `a_boss_special_runs_on_the_extension_host::the_warden_fires_one_volley_per_strike_through_the_extension_host` | 39.1 s | deleted | the wasm arm runs the same count |
| `companion_dog::a_dog_that_navigates_resimulates_to_the_same_world_with_its_graph_dropped` | 245.0 s | 115.0 s | the player on the deck gives the dog its goal at once |
| `versus_stage::every_seated_fighter_has_something_on_screen` | its own boot | none extra | folded into the gauge tests |

## The per-App floor (2026-12-04)

A cheap app test is mostly the building of its App. A symbolized build
(`target/symbols`, `perf record --call-graph dwarf`) of three tests run one
at a time put a warm App at about 4.7 s: half of it composition (the pack's
libraries and sheet table, the character catalog and its digests, the
rollback registry), the rest stepping. Two costs were removed:

- **The rollback registry's identity check** recomputed `wire_type_identity`
  for every registered row on every registration, which made registration
  quadratic: a third of the time of the bare SDK host test. The registry now
  keeps an index of the identities it holds.
- **The first Apps of a run read the published sprite texts once each.**
  Threads start together, each missed the empty process cache and read
  the same ~14,000 files itself over the VM's virtiofs mount; FUSE waits were
  82% of the context switches of a six-thread run. The read is now
  single-flight: the first App reads and the rest wait for it. On twelve
  cheap tests at six threads, run twice each way: 39-42 s of wall time
  became 33-34 s, and 194-217 s of summed test time became 153-158 s.

**Contention.** A warm test takes about twice as long in the six-thread full
run as alone (`an_unarmed_recorder_records_nothing`: 9.5 s against 4.7 s).
CPU time per test rises about 1.6x while system calls per warm App are few,
and the VM's 14 vCPUs run on a 4-core, 8-thread Xeon Gold 5222. The
slowdown is the machine, not a lock in the code; more threads would not
help. (On-CPU profiles do not show waits; count `-e context-switches` with
dwarf stacks to see them.)

## Worklist: the third audit pass (2026-12-27)

Written from a static read on a machine that cannot build. Do it on a machine
that can compile. Each step is one commit. After each step, run the modules it
changed, and `app_it_sync` for steps that move a file.

**Why again:** `ambition_app` had 1,751 tests on 2026-12-18 and has 2,042 on
2026-12-27. Of the 303 new ones, 254 run by default. **None of the 254 is in
`routine_skip.txt` or `routine_skip_wide.txt`**, because the tier is a list of
names from a run of 2026-12-08. So a `--changed` run that selects their modules
runs them all, however long each takes. Many of them walk one place, follow one
resident, or play one scene, which the policy sends to `dev_checks/`.

### Step 1: time the new tests, and write the tiers again

Do this first: it shortens each routine run, and it gives the times that the
other steps are judged by. Take a full `app_it` run with six threads and
`--report-time`, then run `python3 scripts/measure/slow_tier.py --routine
--from-log <log> --write`, and the same with `--wide`. Record the number of new
rows and the time of the lane before and after.

### Step 2: move to `dev_checks/`

Move the file, take its `mod` line out of `app_it.rs`, add it to
`dev_checks/mod.rs` with a line that says when to run it, and give each test
`#[ignore = "dev check: ..."]`. Repair the links in the pages that name the
file (`git grep <module>`). Bodies read.

| Tests | Why |
|---|---|
| `the_high_country` (5), `the_brine_mills` (4), `the_capital_is_a_climb` (3), `the_brine_cavern_is_climbed_by_pogo` (2) | A walk of one place at authored coordinates. |
| `the_western_line`: the 15 tests from `the_base_kit_crosses_cinder_reach_and_climbs_its_crater` to the end of the file, as `dev_checks::the_western_stretches` | The same. Keep the first 7 in the suite: they are the rules of a moving train. The helpers `stage_at`, `along`, `feet` and `hold` are used by both parts. |
| `the_wolfs_leaps` (3), `the_inugami_chase` (4) | One boss's feel. Keep them: F4 and F8 of [his plan](game/wolfenstein-fight-and-aura.md) use them. |
| `the_final_boss_is_made_to_miss` (7), `the_final_boss_briefs_his_agent` (4) | One boss's fight and scenes. |
| `the_fight_on_the_train` (4), and `the_night_mail` without `a_bounty_goes_in_the_purse` (2) | One scene. That a train carries bodies is tested in `the_western_line`. |
| `the_voyage_of_the_beagle` (2) | A playthrough of a quest, two times. The runs differ in one choice. |
| `hobford_band`: `goose_sits_in_on_bass_then_goes_home`, `wren_sits_in_on_the_triangle_two_evenings_a_week` | One resident's evening. The band and the journey have their own tests. |
| `hobford_residents_keep_their_days`: `anvil_sleeps_at_the_forge_home`, `goose_sleeps_in_his_cottage`, `mutton_sleeps_in_the_bothy` | Keep `kit_and_agnes_sleep_in_the_rented_home` as the one test of going to bed. |

### Step 3: join or remove

| Tests | Do this | What still covers it |
|---|---|---|
| `hobford_residents_keep_their_days`: the 6 tests that only call `keeps` | Join them into one test over a table of resident, hour, window and place. They boot the app 20 times to read a plan. If the planner can be asked without an App, put the table in the content crate. | The same rows. Keep `gherkin_goes_in_from_the_rain`. |
| `hobford_residents_keep_their_days`: 3 of the 4 `scout_overhears_*` tests | Keep `scout_overhears_tuppence_and_temper_argue_the_order`. Remove the others. | `overheard.rs`: `the_shipped_scenes_are_well_formed`, `repeating_scenes_go_round_after_each_is_heard`. |
| `mara_town_talk_goes_round` | Remove. | `repeating_scenes_go_round_after_each_is_heard`. |
| `the_ship_of_the_imagination`: `scout_does_not_attack_from_inside_the_ship`, `nothing_reaches_scout_inside_the_ship`, `the_portal_gun_is_not_fired_from_inside_the_ship`, `scout_possesses_nobody_from_inside_the_ship`, `scout_does_not_talk_from_inside_the_ship` | Join them into one test: do each act on foot, board once, do each act again. | `scouts_own_buttons_do_nothing_inside_the_ship` already asserts that no move starts. |
| `eureka_quine_band::quine_plays_the_evening_set_then_puts_the_instruments_down` | Remove. | `the_inn_band_plays_then_returns_the_guitar` is the same capability. Keep `john_fetches_a_bass_that_lies_away_from_the_stage`, and `hotel_twin_primes` (a stage in a room made from a template). |
| `a_bomb_opens_the_divers_store::the_same_blows_break_the_wall_when_it_is_not_blast_only` | Remove. It is a control. | The policy: a control needs no permanent slot. |
| `the_king_leaves_his_bomb_bag` | Remove. It pins where three pickups lie. | Pickups have their own tests. |
| `shuriken_are_authored_in_rhai` | Keep, without the `4..=5` stars in a second, which pins a tuned rate. Assert more than one. | |

### Step 3b: put the story's playthroughs on the story route

These play one part of the story from a milestone to the next. The
[story route](queues/engine-and-release.md#story-route) already runs such tests
at each milestone of the story, and the first ones on it are ignored by
default. Move these to `dev_checks/` too, and give each a row in that table:

- `the_trip_for_help` (3), `the_man_who_lives_on_a_comet` (1), and
  `the_western_fights_can_be_won` (2; it has a row).
- `the_cartographers_go_home_by_halfway_siding` (10; it has a row). Keep its
  two `a_run_begins_at_each_milestone_*` tests in the suite: they ask a
  question of every milestone. Read from names and comments, not bodies.

Steps 2, 3 and 3b take 92 of the 254 out of the default run: 76 move and 16
go. Without them, a broken scene is seen at the next run of the route, not at
the next full run. Do step 3b last, and run the route once after it.

**Keep:** `a_rewind_keeps_to_its_room`, `card_tables_in_a_hosted_world`, each
`two_peers_*` test, `a_companions_fight_survives_every_rewind`,
`story_mechanics_land` (one test for each mechanic), `npcs_fight_beside_you`,
and `a_journey_over_rooms`.

### Step 4: measuring scripts that nothing uses

`scripts/tests` has 1,709 tests in 237 files. Ten of the scripts they test are
one-time measurements that no script, page, crate or command list names. Their
tests read made-up samples, or only show that the script still runs; none
guards the game. Remove each script with its test: 2,209 lines of script and
1,244 lines (54 tests).

`measure_sheet_occupancy`, `pose_body_box_distinctness`,
`measure_move_clock_shape`, `audit_test_corpus`,
`measure_installer_call_coverage`, `repeated_statements_in_one_function`,
`measure_symbol_sites_by_system`, `measure_portrait_tier_headroom`,
`unpriced_baseline_crates`, `authoring_surface`.

Do not remove `messages_nothing_reads`, `measure_id_prefixes_spelled_twice`,
`one_owner_per_canonical_identity`, `demo_resources_inserted_at_plugin_build`,
`measure_system_sets_without_members`, `measure_tier_variant_scaling` or
`measure_unreferenced_workspace_dependencies`. No script calls them either, but
their tests check the real tree.

### Step 5: the tests inside the crates

13 crates have 6,103 unit and demo tests. The [worklist](test-consolidation-worklist.md) names 601 to delete, join or move
down, crate by crate, with what still covers each. Start with the 312 at 85% or more: 11,200 lines.
The largest are a second fight simulator that only six tests use (1,208 lines), the seventeen choreography tests of one fighter (682), two
ignored Mary-O level runs that a fixture course replaced (686), and the per-fighter files of `ambition_content`.

## Next

1. One feature's feel (one item, one character, one scene), and content that
   is checked only for existing in its current form.
   *Read 2026-12-18: `gnu_ton_fight` is not removed.* 25 of its 48 tests
   pin GNU-ton's own moves, AI and orchard (the 2026-12-04 boss rule). But
   23 of the 25 are already in `scripts/baselines/routine_skip.txt`, and of
   the other two one is an ignored measurement, so the routine lane runs one
   of them, and a removal shortens only the full run. Nine are cited as
   evidence by the fight's debt record, the queue, the portal similarity
   page and the GNU2 cinematics page. The other 23
   name an engine contract with GNU-ton as its only customer: a port, a
   rewind, a persistence or gate defect, construction facts, limb and
   portal damage, drawn-surface standing, and the finale association.
2. The world walks in `dev_checks/`: in use by the world authors; decide with
   them.
3. The rest of the per-App floor: the character catalog is rendered to RON
   and digested by every App (about a quarter of a warm App between the
   catalog, the prepared cast and the room specs), and the world's room specs
   are rendered to RON for its fingerprint. The repo tooling job took 1002 s
   in the 2026-12-03 full run. Measured 2026-12-18 (debug,
   `boot_budget::probe_what_one_boot_costs`, a temporary timer not kept): the
   prepared cast's mechanics digest takes 459 to 544 ms per App on its own
   thread, against a warm harness build of 4.33 s (the first App 8.81 s). It
   is off the boot's critical path, so sharing it saves CPU under contention
   only. The digest feeds peer admission, so a cache shared between Apps
   must be keyed by the definitions themselves, not by a weaker identity.
   **Decided 2026-12-18: not done.** No exact key costs less than the
   digest. The derived `PartialEq` of the definitions is weaker than the
   digest: it takes `0.0` and `-0.0` as equal, and the canonical encoding
   keeps them apart (`canonical.rs` asserts this). So an equality key can
   give a peer a digest of other bytes. The canonical bytes are an exact
   key, but the encode is the cost. To share the prepared cast between Apps
   needs a key over every input of the cast (each composition adds its own
   rows), which is the weaker identity again. The gain is CPU only, at about
   0.5 s for each App on a thread the boot does not wait for. Reopen this
   item only if a measured run shows that this thread delays a test.
4. Validate the selection against history: commits that changed a crate and
   an `app_it` test together, and the ledger's failure rows.
   *Commits measured 2026-12-18.* Of the newest 1,500 non-merge commits, 172
   changed an `app_it` module and a crate path together: 383 (commit,
   module) pairs. The selection was replayed for each commit's crate paths
   alone, against today's tree. A pair in one commit is not proof that the
   test reads the change, and today's module sources are not the commit's.
   183 pairs selected everything. Of the other 199, 40 missed their module:
   - 20 were `ambition_content` changes. A test that boots the shipped game
     does not name the content crate in its source.
   - The curated facade modules were misread. `ambition_platformer2d::world`
     was taken for the `world` alias inside `extension`, so a test of rooms
     named only `ambition_world_port`.

   Two rules were added. A curated module (`pub mod world { pub use ...; }`)
   names the crate of each name it exports: 40 → 28 misses. A module whose
   string literal (an id, a line of dialogue) is in a changed line of a data
   file is selected: 28 → 16 misses. A selection then names 201 modules on
   average (197 before), and its estimate grows by 1.4 %. Rust lines were
   tried too (13 misses), but a literal such as `"ambition"` is in most
   Rust lines: 211 modules and 5 %. Of the 16 misses left, 3 are
   `ambition_app_tools` changes made beside a test, and 8 are content
   changes whose lines hold no literal of the test (most in its Rust).

   *Ledger failure rows read 2026-12-18.* The ledger (`target/lane_ledger.jsonl`,
   2026-10-09 to 2026-12-18) has 791 job rows, and 134 failed. A row names
   the failed job and its tree, not a test. Each failed row was paired with
   the same job's newest passing row before it, the two trees were diffed,
   and today's selection was replayed on the diff. 69 rows cannot be paired:
   29 jobs have no earlier pass, and 40 trees are no longer in the object
   store. In the 65 that can, the selection ran the failed job every time,
   but 54 of the diffs select everything (median 66 changed paths): the app
   crate changed (29), a shared `app_it` helper (7), the build files (3), or
   a path no rule knew (18). So the ledger rows test the narrow selection
   only 11 times, and the commits above are the sharper record. Of the paths
   no rule knew, the ones that still exist are the developer tools' own
   source, chiefly the LDtk tool. A tool with a test job of its own in the
   detached tools lane (`TOOL_JOBS`: the LDtk tool, the ECS architecture
   browser, the moveset inspector, the editor) now selects that job and the
   repo tooling job, not everything.
