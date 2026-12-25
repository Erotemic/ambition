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
| S45 | low | 72% | checked | A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks |
| S46 | low | 70% | traced | A guest who sits down to War in the middle of a battle sees wrong card counts |
| S47 | medium | 88% | checked | A rest until morning, and a wait for a train, are lost when another room rewinds (hosted) |
| S48 | low | 85% | checked | Foot dust is drawn at the head of a body that stands on a ceiling, and beside one on a wall |
| S50 | high | 90% | checked | Sanic is moved to another platform, up to a whole act away, when a monitor breaks while he stands on a one-way platform |
| S51 | high | 90% | checked | A room with an authored rider and mount cannot be entered while a player has one of the two |
| S52 | medium | 88% | checked | A body that catches a ledge while it is on a rope keeps the rope, and is pulled off again |
| S53 | medium | 88% | checked | The host sees the signs of a room that only a guest is in, over its own room |
| S54 | low | 88% | checked | Charge and parry sounds are heard in every live room |
| S55 | low | 82% | checked | A brick that a rewind restores stays invisible |
| S56 | low | 98% | run | The map validator does not see painted walls |
| S57 | low | 97% | run | `area create --replace-existing` refuses a room with `connect_to` the second time |
| S58 | low | 97% | run | The floor snap of the map tools ignores the top part of a body |
| S59 | low | 92% | checked | In a split view, a body that a portal pair made smaller is framed as if it crouched |
| S60 | low | 85% | checked | The camera of a second player cuts on each blink |
| S61 | medium | 92% | checked | An enemy or NPC that cannot swim stops for ever when it touches water; five shipped animals start that way |
| S62 | medium | 90% | checked | A dash or an air dodge pressed in a ledge hang is spent, and the dash plays after the ledge jump |
| S63 | medium | 92% | checked | A blink from a ledge hang is spent, and the body is put back on the ledge |
| S64 | medium | 80% | checked | A press on the tick that a body crosses a portal counts twice |
| S65 | low | 85% | checked | An apple that was picked and put down hangs again after a room rebuild |
| S66 | low | 85% | checked | A computer fighter can hold a NaN stick in a room with an open edge |
| S67 | low | 75% | traced | A save in the middle of a Monty round offers "door 0" and "door 0" |
| S68 | low | 80% | checked | The custody handoff looks for the new holder on the session root, not the room root |

**S47 to S49 were read against** `414339e0b3`: the code that changed after `18530584ad`,
about 2,600 added lines in 154 files, with one reader. Most of it is the fixes for S1 to
S41. Except for S47 and S49, no fault was found in those fixes. S49 (a solid that never
returns while an item lies in its place) is now a plan:
[solid return policy](engine/solid-return-policy.md).

**S50 to S68 were read against** `0e6606b491`. This is a deep read of old code that no
review had reached: whole files, not a diff. "Run" means that a function of a Python tool was
called; nothing was built.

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

### S50. Sanic is moved to another platform when a monitor breaks while he stands on a one-way platform

Static only. Confidence 90%. Checked. Severity: high.

`crates/ambition_platformer2d_core/src/movement/surface_momentum/mod.rs:299`
(`resolve_surface`), used by `step_riding`; `crates/ambition_platformer2d_world/src/collision.rs`
(`apply_overlay_subtractions`)

**Scenario:** a momentum body keeps its ground as `SurfaceRef::Block(i)`, an index into the
composed list of blocks, from tick to tick. A broken monitor is hidden from that list, and
each block after it then has an index one lower (`Layered::locate`). The room conversion
puts entity blocks (the monitors) first and the painted tiles after them. In
`sanic_speedway`, `monitor_speed` stands on the one-way perch at x 4560 to 4848. Sanic lands
on the perch and rolls into the monitor. On the next step the same index names the next
one-way platform, at x 64 to 320. His position follows the surface, so he jumps about
4,500 px back, to the start of the act.

**Why it survives:** nothing compares the surface with the place where the body was. The only
guard is for an index with no block. The tests ride blocks in a world that does not change,
or break a monitor over a painted chain, whose index does not move.

**Reach:** `sanic_speedway`, `sanic_highway` (`monitor_rings_sky`) and `sanic_darkness` (the
observatory). Also each other runner on a tile platform at that moment. The same is true of
each change to the list under a rider: a portal that cuts a block (`carve_portal_apertures`)
and a block that an overlay adds or drops.

**Direction:** keep the `GeoId` of the block with the ride and find its index again on each
step. Go airborne if it is gone.

**Confidence:** 90% — the solver, `Layered`, the conversion order, the monitor code and the
map data were read.

**Confirm:** a kernel test: a rider on `blocks[1]`, a third block far away, then hide
`blocks[0]` and step once. Disproved if the body stays on its block.

### S51. A room with an authored rider and mount cannot be entered while a player has one of the two

Static only. Confidence 90%. Checked. Severity: high.

`crates/ambition_platformer2d_construction/src/lib.rs:2680` (`attach_authored_mount_links`),
called from `crates/ambition_platformer2d_publication/src/construction/mod.rs`
(`RoomFeatureConstructionPlan::prepare`)

**Scenario:** `pirate_sky_lookout` authors pirates on sharks. The player possesses a raider, or
takes a shark, and leaves the room with it. When the player goes back, the plan drops the row
of the body that the player already has. `attach_authored_mount_links` then looks for both
ends of each authored link in the rows that are left, does not find one, and returns
`MountLinkNamesNobody`. The room is refused and the door fails, each time, until the player
lets the body go. With two players, a shark that is left in the next room can keep the first
room closed while the other player stays there.

**Why it survives:** the error is for a typing fault in a map, but it is asked after the
continuity step removed rows. The test that carries a body out and back starts from
`vertical_shaft`, which has no mount link.

**Reach:** `pirate_sky_lookout` and `pirate_sky_arena`.

**Direction:** check the names against the authored spawns of the room. If an authored end
has no row in this plan, skip the link and build the other end alone.

**Confidence:** 90% — the planner, the continuity step, the custody rules and the two maps
were read.

**Confirm:** run `an_authored_actor_carried_out_of_its_room_and_back_does_not_meet_a_copy`
with `pirate_sky_lookout` as home and `pirate_cove` as away, and possess the rider. Disproved
if the player arrives.

### S52. A body that catches a ledge while it is on a rope keeps the rope, and is pulled off again

Static only. Confidence 88%. Checked. Severity: medium.

`crates/ambition_platformer2d_core/src/ledge_grab/runtime.rs:1085-1170`,
`movement/integration.rs:210`, `movement/authority.rs` (`release_departure`)

**Scenario:** a Performer or Geppetto below the lip uses the up special, with the stick toward
the stage. The body is on the rope for a short time and catches the ledge. The catch does not
clear `AxisManeuverState::wire`, and the clock of the rope does not run during the hang. When
the body climbs up or jumps, the next step follows the rope again and pulls the body sideways
off the stage. The speed of a ledge jump is lost. The rope of the grapple item has no clock,
so there it goes on until the player lets go.

The same state comes from a portal: `release_departure` drops the ledge and the wall hold,
because they belong to the place that was left, and keeps the rope, whose anchor is in that
place too. A blink also keeps it.

**Why it survives:** only the end of the lift, a jump on a held rope, the item, the tether and
a hit clear the rope. The rope tests have no ledge and no portal.

**Direction:** clear `wire` where the ledge latches, in `release_departure` and in
`complete_blink_clusters`.

**Confidence:** 88% — all writers of `wire` were listed. How often the rise puts the head at
the lip was not measured.

**Confirm:** a kernel test: a body on `catch_the_wire` beside a block, stick toward the block,
step until `ledge_grab` is `Some`, climb, then ten empty steps. Disproved if the body is still
on the block.

### S53. The host sees the signs of a room that only a guest is in, over its own room

Static only. Confidence 88%. Checked. Severity: medium.

`crates/ambition_render/src/rendering/label_layout.rs` (`layout_world_labels`),
`per_view.rs:159` (`ViewSights::drawers`), `view_isolation.rs` (`isolate_live_rooms`)

**Scenario:** two rooms are live and the only local view frames one of them, as on the host
when a guest is in another room. The room visuals are made for each live room. A sign of the
room that no view frames is given to the lowest view. The doc of `drawers` says that such a
drawing "is placed nowhere and not drawn", and the parallax and the motes obey this with
`sight_for(key, stamp)`. The label pass reads the key and never the room of the label, so it
places the sign and makes it visible. `isolate_live_rooms` does not move it to its own room's
layer, because it skips each drawing that is keyed to a view. With one view the sign stays on
the world layer, which each camera draws. So signs, chest names and "ONE WAY" plates of the
other room lie over the host's room, and push the host's own signs aside.

**Why it survives:** each label test gives a label to a view that frames its room. The
two-room test in `local_play_modes.rs` has one view for each room.

**Direction:** in the label pass, hide a label whose `InRoomInstance` is not the room that the
view frames, and give it no place in the layout.

**Confidence:** 88% — the mirror, the layout and both isolation passes were read.

**Confirm:** two live rooms, one view that frames the first, one `StaticWorldLabel` stamped
with the second. Run `mirror_for_each_view::<WorldLabel>` and `layout_world_labels`. Disproved
if the label is `Hidden`.

### S54. Charge and parry sounds are heard in every live room

Static only. Confidence 88%. Checked. Severity: low.

`crates/ambition_render/src/rendering/body_cues.rs:81,89,136`

**Scenario:** the three cues are written without a listening space, and a spatial sound with no
space reaches a listener in any room. A parry in a guest's room is heard by the host, as if it
came from the same coordinates of the host's room.

**Direction:** `sfx.in_space(ambition_vfx::sfx_space(room))`. The actor rows have `room`; for a
body row ask `LiveRooms`.

**Confirm:** two live rooms with a parry in the second. Disproved if the message has a `space`.

### S55. A brick that a rewind restores stays invisible

Static only. Confidence 82%. Checked. Severity: low.

`crates/ambition_render/src/rendering/world.rs` (`sync_removed_block_visuals`)

**Scenario:** when a block is removed, its picture is despawned, and only a room load makes
block pictures. `BrokenBricks` and `SpentMonitors` are rollback state. If a guest predicts a
break that did not happen, the correction puts the block back in the collision and not in the
picture. The block is solid and invisible until the room is loaded again.

**Direction:** hide the picture and show it again, and do not despawn it.

**Confirm:** put a name in `removed_block_names`, update, remove the name, update. Disproved if
the picture is there.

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

### S57. `area create --replace-existing` refuses a room with `connect_to` the second time

Static only for the game; reproduced with the tool on a scratch copy. Confidence 97%.
Severity: low.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/area_authoring.py`
(`add_reciprocal_loading_zone`), `area/plan.py`

**Scenario:** the first run makes a door in the target room. The second run finds that door in
the place where it wants to put it, and stops with "connect_to placement overlaps existing
entity". The new door also changes the fingerprint of the target room, so the target reads as
hand-edited and its own generator refuses it.

**Reach:** the specs with `connect_to`: the portal and cellular labs, the dark room and
`gate_network/`.

**Direction:** replace the door that this area made before, and record the target room again.

**Confirm:** run the command twice on a scratch copy of a world.

### S58. The floor snap of the map tools ignores the top part of a body

Static only for the game; reproduced by a call of the function. Confidence 97%. Severity: low.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/area_authoring.py` (`snap_entity_to_surface`)

**Scenario:** the number of free rows is `height // grid_size`, which rounds down. A body of
28 x 46 px is put in a gap of 32 px, with its head in the ceiling.

**Direction:** round up.

**Confirm:** snap a 46 px body into a 32 px gap. Disproved if it is refused or put elsewhere.

### S59. In a split view, a body that a portal pair made smaller is framed as if it crouched

Static only. Confidence 92%. Checked. Severity: low.

`crates/ambition_sim_view/src/camera_snapshot.rs`, about 2180 (`view_focus`)

**Scenario:** `base_size` comes from the pose and has no scale, and `size` is the physical size.
The camera reads the difference as a crouch, so its centre is wrong by half the difference. The
default path multiplies by `material.scale()`, with a comment on this same fault.

**Direction:** do the same in `view_focus`.

**Confirm:** a seat view on a body at half scale. Disproved if the focus is the body's centre.

### S60. The camera of a second player cuts on each blink

Static only. Confidence 85%. Checked. Severity: low.

`crates/ambition_sim_view/src/camera_snapshot.rs` (the explicit views get `blink: None`)

**Scenario:** the first player's camera eases over a blink. For a view with a named subject the
blink is not given, so the move reads as a body that was placed, and the camera snaps.

**Direction:** read `PlayerBlinkCameraState` of the view's own subject. Each player body has it.

**Confirm:** blink with the second player in a split, and read the camera centre of the next
frames. Disproved if it eases.

### S61. An enemy or NPC that cannot swim stops for ever when it touches water

Static only. Confidence 92%. Checked. Severity: medium.

`crates/ambition_platformer2d_core/src/movement/mod.rs:638` (the drowning gate);
`crates/ambition_platformer2d_actor/src/body/actors/update.rs`, about 1301

**Scenario:** a body in water with no `swim` gets `ResetCause::Drowned`, and the step ends before
gravity and motion. The owner must then act. A player body dies. The actor code reads only
`LeftTheWorld` and drops `Drowned`, so the actor hangs where it first touched the water. It
cannot walk, fall or be knocked away. It can still attack and be hit.

**Why it survives:** a character with no authored `abilities` gets `AbilitySet::classic_actor()`,
which has no swim. `kappa`, `river_otter` and others author `Swim`. The comment on the
`LeftTheWorld` arm describes this same fault for a body that falls out of the world.

**Reach:** five shipped animals start in water with no `Swim`: `saltwater_crocodile` in
`history_dong_son` and `history_angkor`, `kooyang` in `history_budj_bim`, and two `coral_crab` in
`history_nan_madol`. Also each walker that goes or is knocked into a pool.

**Direction:** give the water animals `Swim`. For the others, send the lethal hit that
`LeftTheWorld` sends. The other choice is to let the body walk on the bed. Jon has not ruled.

**Confirm:** load `history_dong_son`, stand near the crocodile for three seconds and compare its
position. Disproved if it moves.

### S62. A dash or an air dodge pressed in a ledge hang is spent, and the dash plays after the ledge jump

Static only. Confidence 90%. Checked. Severity: medium.

`crates/ambition_platformer2d_core/src/movement/mod.rs` (`apply_dodge`, `apply_dash`),
`ledge_grab/runtime.rs`

**Scenario:** neither call asks about the ledge. A dash pressed in a hang spends the charge and
sets `dash_timer`, and the hang returns before the code that counts it down. A ledge jump then
plays the dash, which has no gravity, so the jump goes about 72 px higher than its usual 88 px. In
Smash, shield held in a hang starts an air dodge, and its safe window makes the hang unhittable
also where the authored protection is zero.

**Why it survives:** the comment at the catch says that nothing between the grab and the exit can
spend the refill. `hang_a_body_from_a_wire` clears `dash_timer` for this reason; the ledge does
not.

**Direction:** let a hang refuse both spends, as `pose_owned_externally` does, and clear
`dash_timer` at the catch.

**Confirm:** a kernel test: a hang, one tick of burst, ten empty ticks, then jump. Disproved if the
top is the same as without the burst and the charge is still there.

### S63. A blink from a ledge hang is spent, and the body is put back on the ledge

Static only. Confidence 92%. Checked. Severity: medium.

`crates/ambition_platformer2d_core/src/movement/blink.rs:17` (`complete_blink_clusters`)

**Scenario:** the robot hangs and blinks up, toward the platform or with no direction. The blink
moves the body, starts the cooldown and reports the move. It does not clear `ledge_grab`, so in the
same tick the hang writes the ledge position again. The player sees the effect, pays the cooldown
and is still on the ledge. A blink down or away works, because that stick also lets go.

**Direction:** clear `ledge_grab` in `complete_blink_clusters`, with the regrab cooldown. Clear
`wire` there too (S52).

**Confirm:** a kernel test: a body in a hang blinks up. Disproved if its position is
`BlinkEvent::to`.

### S64. A press on the tick that a body crosses a portal counts twice

Static only. Confidence 80%. Checked. Severity: medium.

`crates/ambition_platformer2d_core/src/movement/kernel/continuation.rs:76,119`
(`step_through_crossings`)

**Scenario:** the step is cut at the crossing, and each part runs the whole step with the same
input. Only the axes and the facing change. So a jump press on that tick jumps in the first part
and fills the buffer again in the second, which spends an air jump. A fly toggle is undone. A slash
and its recoil occur twice. The control timers go down by two ticks.

**Reach:** each portal pair, for an axis body. It needs a press on that one tick, so it is rare.

**Direction:** give the press and release edges and the control time to one part only.

**Confidence:** 80% — not each release edge was followed through the second part.

**Confirm:** a test like those in `tests/chart_change.rs`: jump from the ground on the crossing tick
with one air jump. Disproved if the air jump is still there.

### S65. An apple that was picked and put down hangs again after a room rebuild

Static only. Confidence 85%. Checked. Severity: low.

`crates/ambition_platformer2d_construction/src/lib.rs:2044` (`relocate_request`)

**Scenario:** a picked apple is put on the floor, and the player leaves the room and returns. The
plan moves the authored item and keeps its `hang_seconds`, so the apple starts small, grows on the
floor and shakes, for up to 16 seconds. The release code says that a picked apple does not hang
again.

**Reach:** the `gnu_ton_*` rooms.

**Direction:** set `spec.hang_seconds = None` in the `GroundItem` arm.

**Confirm:** plan a `Placed` row for an item with `hang_seconds`. Disproved if the built entity has
no `HangingItem`.

### S66. A computer fighter can hold a NaN stick in a room with an open edge

Static only. Confidence 85%. Checked. Severity: low.

`crates/ambition_combat/src/brain/fighter/reeling.rs` (`survival_stick`)

**Scenario:** an edge with no authored margin is infinite. The centre of the box is then NaN or
infinite, and the stick is NaN when the fighter is in hitstun, in the air and almost still. The air
control reads NaN as no input, so shipped rooms show little. A stage with directional influence and
an open edge can get a NaN position.

**Direction:** steer to the centre of `view.stage.bounds`, which is finite, and return `None` for a
length that is not finite. `ControlledFlight::recovery_input` uses the same centre.

**Confirm:** a unit test of `survival_stick` with both side edges infinite and zero velocity.
Disproved if the axes are finite.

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
