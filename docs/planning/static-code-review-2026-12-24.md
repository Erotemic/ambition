# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

The first part of the review (S1 to S41) is settled. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. Agent 3 has it in hand.

## Findings

**Read against:** `18530584ad`. **Scope:** all the code that changed after `9d9113be5d`,
about 11,800 added lines in 477 files, by the same method. The diff was read whole, by
three readers, one part each. This is not a read of all the code around it.

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S43 | low | 92% | traced | In a hosted world, every guest at a card table is sent the hidden cards of all players |
| S45 | low | 72% | checked | A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks |
| S46 | low | 70% | traced | A guest who sits down to War in the middle of a battle sees wrong card counts |
| S56 | low | 98% | run | The map validator does not see painted walls |
| S67 | low | 75% | traced | A save in the middle of a Monty round offers "door 0" and "door 0" |
| S68 | low | 80% | checked | The custody handoff looks for the new holder on the session root, not the room root |
| S69 | medium | 92% | traced | A train passenger still prepares the room behind each door that the train goes past |
| S70 | low | 95% | traced | A creature that flies still maps the air of the whole room, and again in each band |

**S47 to S49 were read against** `414339e0b3`: the code that changed after `18530584ad`,
about 2,600 added lines in 154 files, with one reader. Most of it is the fixes for S1 to
S41. Except for S47 and S49, no fault was found in those fixes. S49 (a solid that never
returns while an item lies in its place) is fixed:
[obstruction and crushing](../systems/collision-geometry-and-secondary-physics.md#obstruction-and-crushing).

**S50 to S68 were read against** `0e6606b491`. This is a deep read of old code that no
review had reached: whole files, not a diff. "Run" means that a function of a Python tool was
called; nothing was built. S61 (an enemy that cannot swim stops for ever in water) is now a
plan: [swimming and drowning](engine/swimming-and-drowning.md).

**S69 and S70 were read against** `962bc6e357`: the code that changed after `414339e0b3`,
about 3,300 added lines in 138 files, with one reader. Much of it is the fixes for S42, S47,
S48, S50 to S55 and S62 to S64, and stages of the
[belt plan](engine/belt-frame-cost.md). No fault was found in the fixes for the findings.

### S43. In a hosted world, every guest at a card table is sent the hidden cards of all players

Static only. Confidence 92%. Traced. Severity: low.

`game/ambition_tables/src/poker.rs` (`PokerGame::row`, the `shown` field), `hosted.rs`
(`write_rows`); War: `war.rs` (`WarRow::war`)

**Scenario:** two players of one hosted world play poker. The host sends the room's
`TablesRow` to each guest in the room. Its `shown` list holds each `HoleCards { seat,
cards: Some(..) }` event as the table made it, for each seat, and the `Think` beats of
the house. A guest's program hides them when it draws, but it has them, so a changed
client or a log shows every hand. The War row holds the order of all the piles.

**Why it survives:** the module says that the row "holds what the players may be shown",
and `row` blanks the seed and the authored deals for that reason.
`PokerEvent::visible_to` exists for this and nothing calls it on this road. The test of
the hosted tables does not ask about it.

**Direction:** the row is one for the whole room, so blank the hole cards in it and send
each seat its own cards in a row for that seat (`RoomOf { seat: Some(..) }`). For War
send the counts and not the piles.

**Confidence:** 92% that the cards are sent (the row, the event and the writer were
read); whether it matters between friends is a choice for Jon.

**Confirm:** in `card_tables_in_a_hosted_world.rs`, read the guest's `TablesRow` after a
deal and look for `HoleCards` with `Some` cards of the host's seat. Disproved if there
are none.

### S45. A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks

Static only. Confidence 72%. Checked. Severity: low.

`game/ambition_content/src/presentation/warp_signs.rs:126-135` (`ship_of`), used by
`pose_the_signs` and `pose_the_streaks`

**Scenario:** two local players are in two rooms, each with a view. Player 2 is in the
Ship of the Imagination with the drive fitted. `work_the_drive` works for every pilot
(`rides.pairs()`), so Player 2 can warp. The signs ask only `ControlledSubject`, "the
body driven by the primary local control". Player 2's view has the text and streak
entities (`hang_the_signs` makes them for each room), but they stay at alpha 0. If both
are in one room, each view of that room shows Player 1's button.

**Why it survives:** the signs are already per room and are placed by the view that
frames the room. Only the choice of the ship is global. No other prompt says that the
button exists at the foot of that view.

**Direction:** for each room, take the ship of the body that the view of that room
follows, not the ship of `ControlledSubject`.

**Confidence:** 72% — read in full, with the `ControlledSubject` contract. Not checked:
whether Player 2 can reach the ship in normal play today (the call is from the menu's
Use of an item).

**Confirm:** a test with two live rooms, a fitted ship ridden by the second seat in the
second room, one update; read the alpha of `Sign::Start` in that room. A value of 1.0
disproves it.

### S46. A guest who sits down to War in the middle of a battle sees wrong card counts

Static only. Confidence 70%. Traced. Severity: low.

`game/ambition_cards/src/in_world.rs` (`war_table`), `game/ambition_tables/src/war.rs`
(`WarGame::row`)

**Scenario:** hosted. The host's player is in a game of War, and a guest takes a pile
while a battle is on the screen. `war_table` finds the counts before the battle: the
counts now, less every event in `shown`. On the guest, `war` is already the state after
the battle, but `shown` has only the events that are final so far. The events that
arrive later are not taken back first, and then they are played on top, so the piles
count them twice. The counts stay wrong until the table is drawn again.

**Why it survives:** on one machine `shown` holds the whole battle at once, so the sum
is right there.

**Direction:** send the counts at the start of the battle in the row, and open the table
from them.

**Confidence:** 70% — the row, the count and the beats were read; how the drawn pile
keeps its count was not read to the end.

**Confirm:** in the hosted table test, let a guest join while `WarRow::moving` is true,
wait for the end of the battle, and compare each drawn pile with `War::count`. Disproved
if they are equal.

### S56. The map validator does not see painted walls

Static only for the game; the check was run on the shipped maps. Confidence 98%.
Severity: low.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/validate.py` (arrival in a solid, `EdgeExit` over
a solid)

**Scenario:** both checks read only `Solid` entities. Rooms paint their walls as IntGrid cells,
and most worlds have no `Solid` entity, so the checks pass almost all rooms without a test. The
same rule over the painted cells finds 17 of 1,405 arrivals inside a wall. 16 are a few pixels
into the floor or an edge. In `frontier_freight_tail`, the whole body arrives in the wall at
`frontier_freight_tail_rail_west`. The game moves a blocked arrival to a free place
(`validated_spawn`), so no player is stuck, but the place is not the one the map shows.

**Direction:** add the cells of the values 1, 3 and 4 to the solids of both checks, then correct
the arrivals it finds.

**Confirm:** put an arrival inside painted wall in a scratch map and run the validator.

### S67. A save in the middle of a Monty round offers "door 0" and "door 0"

Static only. Confidence 75%. Traced. Severity: low.

`crates/ambition_dialog/src/bridge/runner_identity.rs:43`,
`game/ambition_content/assets/dialogue/sandbox/math.yarn` (`hotel_monty_carlo__switch`)

**Scenario:** the doors of the round are save flags, and the numbers are Yarn variables, which are
not saved. If the player quits while the goat scene plays, the next session opens `__switch` with
all numbers 0, and each answer wins. The other way round, a New Game in one process keeps the old
count of switches.

**Direction:** read the numbers from the flags, or clear the round flags on load. Reset the Yarn
variables on a New Game.

**Confirm:** set `monty_pick_1`, `monty_host_2` and `monty_car_is_3` on a fresh app and open the
ballroom. Disproved if the line shows real door numbers.

### S68. The custody handoff looks for the new holder on the session root, not the room root

Static only. Confidence 80%. Checked. Severity: low.

`crates/ambition_platformer2d_publication/src/transaction.rs:1829`,
`custody_handoffs.rs:131`

**Scenario:** `apply_custody_handoffs` wants the room root that the publication built. The caller
gives the session root, which has no `LiveRoomInstance`. So a holder that was built again is never
found, and its hand is not emptied. No case that a player can see was found (15%).

**Direction:** pass the `LiveRoomInstance` of the published room.

**Confirm:** a test that builds the holder again through `finalize_room_publication`. All tests now
pass `None`. Disproved if one hand is emptied.

### S69. A train passenger still prepares the room behind each door that the train goes past

Static only. Confidence 92%. Traced. Severity: medium.

`crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs`, `door_is_approached`
and its caller `prefetch_neighbor_room_preparation_system`

**Scenario:** a player stands in a train that goes 600 px/s along the belt. The rule is that a
player faster than `PASSING_SPEED` (450 px/s) only passes a door, so its room is not prepared.
But the speed is `kinematics.vel` of the player's body. A platform moves its rider by position
(the carry in `movement/integration.rs`) and does not write that velocity, so a passenger who
stands still has a speed of about 0. Each door within 1,280 px of the train is "approached", and
its room and art are prepared. This is the case that the rule was made for. The unit test gives the
speed by hand, so it does not see this.

**Direction:** use how far the body moved in the last tick, or add the velocity of its support.

**Confirm:** a test that puts a player on a platform of 600 px/s in a wide room and counts the
prepared rooms. Disproved if a passenger's `vel` has the speed of the train.

### S70. A creature that flies still maps the air of the whole room, and again in each band

Static only. Confidence 95% that it occurs; the time is not known. Traced. Severity: low.

`crates/ambition_platformer2d_world/src/navigation/graph.rs:491`, `flight.rs` (`FlightMap::build`)

**Scenario:** in a wide room a route map now has links only in the band near the body (`NavBand`).
The links obey the band. The flight map beside them does not: it has a cell for each 8 px of the
whole room, which is 7,168 columns in the belt. The band is part of the key, so the map of the
whole room is now built again in each band, where before it was built once for each kind. It also
makes one more list of that size for each closed solid outline. The bench of a belt crossing saw no
such map built, so this is not the cause of the slow crossing.

**Direction:** give `FlightMap::build` the span of the band, or keep the flight map apart from
the band so that the bands share it.

**Confirm:** `hall_bench --route-maps` prints the time of a flyer (`crow`) in a band. Time
`FlightMap::build` alone. Close this if it is under 1 ms in a release build.

## Leads

Not followed to the end. Confirm one before you fix it.

- 35%: `attach_lives` (`crates/ambition_npc_lives/src/life.rs`) takes `Life` off a person who is
  `away_between` two flags, but leaves the `Visit` that the life made (`VisitOwner::Life`). The
  body can go on to the place of its old routine until a scene directs it. Only Fia has this field.
- 30%, no shipped case: `start_star_falls` (`rendering/star_fall.rs`) finds the picture of an
  actor by its feature id and does not compare the live room. Two live rooms with one id can show
  the wrong fighter.
- 25%: when the place of a returning solid is cleared by `Push`, a pushed living body's
  `SweepSample` is not moved with it, only an item's (`returning.rs`). Bodies use `Wait` by default.
- 60%, very small: two of one item that go into a well in one tick both set the flag for the first
  one, because the save is read before either flag is set (`wells.rs`).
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
- 60%: riff track opens again and again. The close timer runs on render `Time`, the
  "done" test on the move clock (after 1.50 s of 1.70 s). If the move clock is held or
  slowed in that part (hitstop, slow motion), the track is gone after 0.22 s while the
  move still has beats, so a new track, camera and image are made, and close again.
  Cosmetic.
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
- 95%, small: `ShrineActivationPulse` is one resource, so a prayer at one shrine plays the
  active row of each shrine in each live room (`shrine_visuals.rs`).
- 60%: `level delete` leaves the generated and override records of the level, and
  `level clone` does not look for an overlap with another level (map tools).
- 50%: `world move-levels` writes two world files with no lock and no transaction. A stop
  between the two writes can lose or double a level.
- 60%, no shipped case: `open_beside_gates` (`rooms/spawn.rs`) depends on the order of two
  gates that together fill one side exit.
- 55%, no shipped case: `AxisLocomotion::scale_speed` (`movement/tuning.rs:1765`) does not
  scale `walk_speed`, so a slowed body can walk faster than it runs.
- 50%, one tick: `carry_body` moves `sweep.curr` and not `LinearTravel::Prefix`, so a walker on a
  change of grade that is also pushed has no valid path for that tick.
- 50%, one tick: `crawl_chain` leaves the open end of a chain with no attachment contact.
- 40%: a rider on a moving support that crosses a portal can be carried twice.
- 40%: `platforms/simulation.rs` (`pushing_solids`, `along_gravity`) uses the default gravity for
  one-way supports.
- 40%: `shift_frozen_body` and `blink_target` do not test closed solid chains.
- 40%: a ride or a crawl on `Chain(i)` has the index fault of S50 if a chain before it is hidden.
- 20%: `RecoveryLens::nearest_support` accepts a hazard block as a place to land.
- 15%: `restore_lives_from_save` and `restore_day_clock` return early for a save without that
  section, so the state of the game that was loaded before can stay.
- 10%: `install_save` can leave only the `.bak` file after a crash between its two moves, and the
  load does not read it.

## Coverage

For S69 and S70: the whole diff of the Rust, Python and shader code was read, without the
files of tests. Not read: data tables, generated art and the contents of the submodules.

Read: the whole diff of the Rust, Rhai, shader, shell and Python code, without the tests.
Skimmed: shaders and moved tests. Not read: generated art, most data tables, new map
content and the submodules.

For S47 to S49: the whole code diff was read, without the tests. Not read: the contents of
the changed submodules, data tables and generated art. S42 to S46 are not touched by these
commits.

For S50 to S68, read whole, without the tests: the movement kernel, the ledge code, world
collision, moving platforms, navigation and the room graph; room publication, construction and
loading; saves, except the control settings; `body/actors/update.rs`; `ambition_match` and
`ambition_dialog`; the fighter code for recovery, reeling, charge and ladder; `ambition_audio`; the
camera code of `ambition_sim_view`; touch input; the shell router, session and pause menu; the map
tools (validate, create, edit); and in `ambition_render` the effects, items, platforms,
projectiles, labels, signs, room visuals and the isolation of views and rooms. No finding came from
navigation, the room graph, `ambition_match`, saves or `update.rs`.

Not read: terrain skins, parallax, most of the 2.5D view, the character rigs, the HUD; most of the
fighter `decision.rs` and `rollout.rs`; `walkable_lines.rs`; the other Python tools; the submodules.
`comet.ldtk` is not in this checkout, so the list of rooms in S51 can be incomplete.
