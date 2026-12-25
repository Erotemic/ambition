# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

S1 to S46 are settled. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. Agent 3 has it in hand.

## Findings

**Read against:** `18530584ad`. **Scope:** all the code that changed after `9d9113be5d`,
about 11,800 added lines in 477 files, by the same method. The diff was read whole, by
three readers, one part each. This is not a read of all the code around it.

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S47 | medium | 88% | checked | A rest until morning, and a wait for a train, are lost when another room rewinds (hosted) |
| S48 | low | 85% | checked | Foot dust is drawn at the head of a body that stands on a ceiling, and beside one on a wall |
| S49 | low | 55% | traced | A solid breakable never comes back while a dropped item lies in its place |

**S47 to S49 were read against** `414339e0b3`: the code that changed after `18530584ad`,
about 2,600 added lines in 154 files, with one reader. Most of it is the fixes for S1 to
S41. Except for S47 and S49, no fault was found in those fixes.

### S47. A rest until morning, and a wait for a train, are lost when another room rewinds

Static only. Confidence 88%. Checked. Severity: medium.

`crates/ambition_platformer2d_runtime/src/world_facts.rs` (`wait_until`),
`crates/ambition_platformer2d_runtime/src/trains.rs` (`wait_for_train`)

**Scenario:** hosted, two rooms live. A player rests until morning. A few ticks later a
late input of a guest rewinds the other room to a tick before the rest. The rewind puts
the shared day clock back to its save, and the replay adds only the jumps that
`ClockJumpsInRooms` holds. This jump is not there, so it is evening again for everyone.
The scene or the talk that made the jump does not run again.

**Why it survives:** the fix added `jump_clock`, which records a jump. `world.wait` and
`world.advance_clock` use it. `world.wait_until` and `world.wait_for_train` still write
the clock with `insert_resource`. One live room does not show it.

**Reach:** `rest.yarn` ("until evening", "until morning") and three commands in
`cutscenes/west.ron`.

**Direction:** send both through `jump_clock`, with the room of the command's context.

**Confidence:** 88%. All writers of `DayClock` were listed, and the rewind was read.

**Confirm:** in a test with two live rooms, run `world.wait_until morning` in room A, then
rewind room B to a tick before it. Disproved if the clock is still at morning.

### S48. Foot dust is drawn at the head of a body that stands on a ceiling

Static only. Confidence 85%. Checked. Severity: low (picture only).

`crates/ambition_platformer2d_runtime/src/movement_fx.rs` (`emit_movement_fx`),
`crates/ambition_render/src/fx/cue.rs` (`spawn_particles`)

**Scenario:** a body jumps in a gravity zone whose direction is `up` (`gravity_lab`,
`gnu_ton_orchard`, `ceiling_cross`). `feet` is the middle of the body plus half its height
along world +y, so the dust is at its head. In a sideways zone it is beside the body. The
floor splat goes along world up, and `Throw::Ground` and `Throw::Up` use world axes too.

**Why it survives:** a landing already used this place. The change to cues now uses it for
jumps, dodges, knockdowns and ledge moves, whose dust was at the middle of the body, which
is the same place in every frame.

**Direction:** give `emit_movement_fx` the gravity direction of the body, as
`locomotion_dust.rs` has it for `feet`, and give `CueAt` the "up" of the floor.

**Confirm:** call `emit_movement_fx` for a jump of a body under upward gravity, and read
the position of the `FootPush` cue. Disproved if it is on the ceiling side.

### S49. A solid breakable never comes back while a dropped item lies in its place

Static only. Confidence 55%. Traced. Severity: low.

`crates/ambition_breakables/src/simulation.rs` (`update_ecs_breakables`)

**Scenario:** a player breaks the solid wall of `switch_lab` and drops a held item where it
stood. The breakable now waits for each body in its place, and the test takes everything
with `BodyKinematics`. A loose item has that component and can lie there with no end, so the
wall does not come back until somebody takes the item. A body that stays after a death would
do the same.

**Direction:** wait only for bodies that a solid can trap: a living body with health.

**Confidence:** 55%. The query and the item's components were read. Whether a wall that
waits for an item is wanted is a choice. Few shipped breakables are both solid and timed.

**Confirm:** break a solid breakable with `AfterSeconds`, put a `GroundItem` at rest in its
box, and run past the timer. Disproved if it comes back.

## Leads

Not followed to the end. Confirm one before you fix it.

- 35% — `lay_buried` (`terrain_skin.rs:1182`) runs for the whole room each time one
  block with a skin is added or removed (`lay_room_skin`). It tests about 150 points
  for each 100 x 78 place, plus a linear `clear_of`. In a very large room with
  breakable ground this can add several milliseconds to the frame of each broken
  brick. It needs a measurement.
- 30% — `prop_asset_for_kind` now loads unplaced art only after the first miss
  (4345a07612). A thing that code draws once, at the moment it breaks
  (`fracture_pieces.rs:492,636`, `sever.rs:162`), draws nothing the first time if its
  kind is not in the room and is not `resident`. A comparison of the prop rows with
  the map files and the source strings gave 37 kinds that are named in code or data,
  are in no map file I could read, and are not `resident`: for example
  `saloon_mirror`, `saloon_chair`, `workshop_pane` (`fracture_materials.ron`),
  `frontier_flume_trolley` (`platform_looks.ron`), `sanic_goal_post`,
  `super_mary_o_flag`. Some map files do not resolve in this checkout and the Mary-O
  and Sanic rooms are made in code, so most of these are probably placed. I did not
  follow each one.
- 30% — `asked_props` never shrinks, and an asked sheet stays loaded. A long run through
  many rooms keeps art of every kind that was once asked for. Placed props already
  behave so.
- 20% — `NameplateTints` (`demo_smash/src/lib.rs:739`) is written by Smash and is never
  cleared when its session ends. The keys are `<character>#seat<n>`, so only another
  match mode with the same character in the same seat, and with nameplates on, would
  show the old colours. I found no such mode that labels its fighters.
- 20% — `ViewedStick::mode` (`camera_snapshot.rs:2594`) takes the first framed view, not
  the view of the touch player. It is wrong only with two views on a touch device.
- 90%, not a defect of play — the doc comment of `ask_wallet_balance` is now over
  `ask_owed_to` (`yarn_vocabulary.rs`, the new function was put between them), so it
  says that the debt is "the purse".
- (3% that it matters today) `aftermath.rs:61`, `curtain.rs:54`, `extension.rs:358`,
  `:403`, `:452`, `:521` match a boss's minions by the parent's `SimId` and not by the
  room. `DefinitionAlreadyLive` refuses two live rooms of one definition, so nothing
  is wrong now. When instanced rooms come, compare the room too, as `roster_of` does.
- 95% that the gap is real, no effect in shipped data: `move_timing_over`
  (`crates/ambition_characters/src/move_damage.rs:312`) retimes windows, events,
  repeat and charge, but not the new `beats`. `running_grab_from`
  (`crates/ambition_entity_catalog/src/smash_capture.rs`, about 372) also shifts
  events and copies `beats` unshifted. `move_timing` in `director.ron` does not name
  the guitar solo, the move with beats.
- 60%, latent: `strike_with_hazards` (`crates/ambition_combat/src/hazards.rs`, about
  219) does not remove its strike volume when the hazard turns inactive; it can still
  hit until `rehit_seconds` runs out. The shipped saw is always active.
- 40%: `clear_what_a_fallen_boss_sent` also despawns a boss minion that a player
  possesses. The possession record is cleared, but the home body is not moved, so the
  player is back at the old place. No soft lock seen.
- 30%: `keep_riders_inside` (`crates/ambition_mount/src/lib.rs`, about 182) gives no
  `INSIDE` plane to a rider that already has another `DepthPlane`.
- 25%: `drop_point`, `FrameAlongside` and the speech bubble "over the head" use world y,
  not the gravity frame.
- (30%) `poker.rs`, the table with `last_hand_among`: if one seat holds all the chips
  before the last hand, the session ends as `LastStanding` before the busted seats get
  new chips. The arranged last hand is then never dealt, and `last_hand` can name a
  character that the story does not expect.
- (25%) `seating.rs` `slot`: two beds with one name are claimed by placement id by a
  player and by name by a routine, so `taken` can miss a resident who already lies
  there.

## Coverage

Read: the whole diff of the Rust, Rhai, shader, shell and Python code, without the tests.
Skimmed: shaders and moved tests. Not read: generated art, most data tables, new map
content and the submodules.

For S47 to S49: the whole code diff was read, without the tests. Not read: the contents of
the changed submodules, data tables and generated art. S42 to S46 are not touched by these
commits.
