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
| S42 | high | 82% | checked | The Android package drops the full-size pages that sword slashes, sheet projectiles and shrines load, so these draw nothing on Android |
| S43 | low | 92% | traced | In a hosted world, every guest at a card table is sent the hidden cards of all players |
| S44 | low | 88% | checked | The riff track picture gets the room root's component, so every live room's view draws it |
| S45 | low | 72% | checked | A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks |
| S46 | low | 70% | traced | A guest who sits down to War in the middle of a battle sees wrong card counts |
| S47 | medium | 88% | checked | A rest until morning, and a wait for a train, are lost when another room rewinds (hosted) |
| S48 | low | 85% | checked | Foot dust is drawn at the head of a body that stands on a ceiling, and beside one on a wall |
| S49 | low | 55% | traced | A solid breakable never comes back while a dropped item lies in its place |

**S47 to S49 were read against** `414339e0b3`: the code that changed after `18530584ad`,
about 2,600 added lines in 154 files, with one reader. Most of it is the fixes for S1 to
S41. Except for S47 and S49, no fault was found in those fixes.

### S42. The Android package drops the full-size pages that sword slashes, sheet projectiles and shrines load, so these draw nothing on Android

Static only. Confidence 82%. Checked. Severity: high.

`scripts/package/package_asset_guard.py:775-779` (commit d8c5c967aa); readers
`crates/ambition_render/src/rendering/slash_visuals.rs:160`,
`projectile_visuals.rs:319`, `shrine_visuals.rs:299`

**Scenario:** `android_replaced_images` used to keep each sheet that has no owner in the
pack (`if not owners or not all(...)`). It now lets such a sheet go when half, quarter
and potato versions exist. The comment gives the reason: "Each of these loaders takes
the texture scale of the device." This is true for characters, props, bosses and
`load_fx_sheet`. It is not true for three loaders. Each takes
`SheetRegistry::get(target)` (the key with no tier marker, so the full record) and loads
`record.image` as it is. On Android that page is no longer in the package. The load
fails, and the slash arc (`attack_vfx`, the `*_strike_fx` sheets), each
`ProjectileArtSource::Sheet` shot (`shot_kit` fireball and charge, playing card, oiler
cog, siren echo, trap darts) and the shrine are invisible. The hits still work, so the
player is hit by shots that cannot be seen.

**Why it survives:** `load_sheet_image` changes a path only through `image_path`, which
maps a logical path to its published address. It selects no tier. `index_parsed` gives
each record the image of its own tier, so the base key is `sprites/full/...`. The
`projectile_visuals` schema and `attack_vfx` state a target and no asset path, so the
pack gives no owner and no direct reference. The new test uses an invented prop
(`hero`), and it asserts that its page is removed. Wielded items are safe:
`wielded_item_art.ron` names its page by path.

**Direction:** make the three loaders select the tier as `fx_sheet_spec` does (the rects
and the layout must come from the same tier's record). Or keep the page of each target
that these loaders can ask for.

**Confidence:** 82% — I read the guard, the three loaders, `load_sheet_image`,
`index_parsed` and the schema. I did not see the published sprites: this checkout has
none under `sprites/`, so "these sheets have all three smaller tiers" comes from the
publisher code and the commit message. A sheet with no complete set stays in the
package.

**Confirm:** on a machine with the art, run the guard's `compose --profile android` and
look for `sprites/full/*_strike_fx_spritesheet.png`, `shot_kit_spritesheet.png` and the
shrine page. If they are there, this is wrong.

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

### S44. The riff track picture gets the room root's component, so every live room's view draws it

Static only. Confidence 88%. Checked. Severity: low.

`game/ambition_riff_track/src/lib.rs:275`

**Scenario:** Two live rooms, one player in each, both views drawn. The director plays
the guitar solo in room A. The note track is also drawn in the view of room B, at the
same world coordinates.

**Why it survives:** `commands.entity(picture).insert(room)` inserts `LiveRoomInstance`,
the component of a room root, and not `InRoomInstance(room)`. It compiles because both
are components. `isolate_live_rooms` (`view_isolation.rs:266`) moves only entities with
`InRoomInstance` to a room layer; an unstamped one stays on the layer that every camera
draws. With one live room nothing is wrong.

**Direction:** insert `InRoomInstance(room)`, as `bubble_shield.rs:311`, `fx.rs:1851`
and `retained_drawings.rs:64` do.

**Confidence:** 88% — I read the spawn, `spawn_in_session` and `isolate_live_rooms`. I
did not check for a later system that stamps it.

**Confirm:** spawn the track with two live rooms and look for `InRoomInstance` on "riff
track picture", or for a room band in its `RenderLayers`. Disproved if either is there.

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

## Coverage

Read: the whole diff of the Rust, Rhai, shader, shell and Python code, without the tests.
Skimmed: shaders and moved tests. Not read: generated art, most data tables, new map
content and the submodules.

For S47 to S49: the whole code diff was read, without the tests. Not read: the contents of
the changed submodules, data tables and generated art. S42 to S46 are not touched by these
commits.
