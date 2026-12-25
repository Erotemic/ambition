# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

The findings (S1 to S46) are settled. The leads below are left. Delete a lead when it is
fixed or disproved, and delete the page when none is left. Agent 3 has it in hand.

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
- (25%) `trains.rs` `wait_for_train` moves the day clock with no `RoomWrite`, as
  `world.wait` does: a room rewind does not take it back.

## Coverage

Read: the whole diff of the Rust, Rhai, shader, shell and Python code, without the tests.
Skimmed: shaders and moved tests. Not read: generated art, most data tables, new map
content and the submodules.
