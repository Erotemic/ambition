# Static code review, 2026-12-24

**Method: static only.** Two reviewers and one checker read the source. Nobody built
the workspace, ran the game or ran a test for this page. Two findings are the only
exception: their pure Python functions were called on a small level. Treat each
entry as a claim to confirm on a machine that can build.

**Read against:** `9d9113be5d`. **Scope:** the code that changed after 2026-10-24,
about 485,600 added lines in 2,565 files. This is not a full read. The riskiest
files came first, and [Coverage](#5-coverage) lists what nobody reached.
[Section 6](#6-work-after-the-first-review) has the work that landed after it.

The defects in
[`remaining-items-and-review-from-untracked-todo.md`](remaining-items-and-review-from-untracked-todo.md)
(`R1` to `R35`) are not repeated here.

## 1. How to filter this list

- **Confidence** is the chance that the defect is real, as the reader judged it from
  the source. It is not a measure of how bad the defect is.
- **State:** "Checked" means that a second reader followed the code path and agreed.
  "Traced" means that one reader followed it. "Ran the function" means that the
  Python function was called and gave the wrong result.
- **Confirm** is the smallest test that decides the finding. It says what would
  disprove it.

Start with the high and medium rows. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. The
[queues](queues/README.md) select work; this page does not.

## 2. Causes that several findings share

1. **A room can now rewind alone, and older code does not know it.** Plain
   `MessageReader`s, demo rules and "is this room gone?" checks were written when the
   whole world rewound together. In a replay the other rooms are hidden, so a check
   for a live room says that they are gone.
2. **Code that asks for the primary player only.** Such a query is right for the
   camera or the save. It is wrong for a rule that each player's body must follow.
3. **State that outlives its session or its seat.** A resource beside it is often
   reset with each session, and this one was missed.

A search for the pattern found more defects than a read of the files in order. When
you confirm one finding, search for its siblings before you fix it.

## 3. Findings

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S1 | high | 93% | checked | A second player who falls out of the world, drowns or touches a hazard tile never dies: it falls for ever |
| S3 | high | 92% | checked | In a hosted room replay, systems with a plain `MessageReader` lose the replayed message, and then read old live messages again |
| S4 | medium | 97% | ran the function | A field edit made before a move is lost when a generated room is made again |
| S5 | medium | 95% | ran the function | An entity that is moved and then removed in a generated room comes back when the room is made again |
| S6 | medium | 90% | checked | In Sanic, a second player who is hit loses all rings with no scattered rings and no protection time |
| S7 | medium | 88% | checked | A rewind of one room ends another room's cutscene while that cutscene shows a line |
| S8 | medium | 88% | checked | A rewind of one room re-arms the blocks, bricks and monitors of every other room (Mary-O and Sanic, hosted) |
| S9 | medium | 88% | checked | A rewind of a room does not put back its own spent blocks, so the item of a ?-block is lost (Mary-O and Sanic, hosted) |
| S10 | medium | 88% | checked | A new attack press in the finisher of a flurry sends the move back into its loop |
| S11 | medium | 87% | checked | Each rewind of a guest's room runs the level clock again, so Mary-O's time runs out early (also Sanic's act clock) |
| S13 | medium | 85% | checked | A seat that leaves while it possesses another body leaves both bodies behind |
| S14 | medium | 85% | checked | In Mary-O, only Player 1 can go into a pipe |
| S15 | medium | 85% | checked | A player who joins a poker table in its last hand can be stuck in the seat |
| S16 | medium | 85% | checked | Developer hot reload: a script that is saved with its content during another reload is thrown away |
| S17 | medium | 80% | checked | A guest's input is dead after the host starts another session |
| S18 | medium | 80% | checked | After a seat that held an item at the checkpoint leaves, each checkpoint restore fails its verification and loses the item |
| S19 | medium | 80% | checked | A limb strike of a conducted boss loses its hit memory on each hitstop, so one punch can hit twice |
| S20 | medium | 80% | checked | A new game at a table replaces a finished game that others still sit at |
| S21 | medium | 75% | checked | Quit in a talk after `<<checkpoint>>`, and the next session moves the saved checkpoint to its own start point |
| S22 | low | 90% | checked | A second seat's room replay clears seat 1's gesture buffers, not its own |
| S24 | low | 88% | checked | The rollback checksum does not see the state of Sniper, ChargeCrash and Aerial brains, nor three decision fields of a playing move |
| S25 | low | 85% | traced | The QUEST page draws the sixth and later carried key items at or past its bottom edge, with no way to scroll to them |
| S26 | low | 82% | traced | A rewind of a guest's room moves the mode owner's visit there, and Player 1 gets a full clock and an intro card |
| S27 | low | 80% | traced | Two parts of the fighter brain use world x where the rest of it uses the body's own side axis |
| S28 | low | 80% | checked | Developer hot reload: a cancelled publication leaves its scripts held |
| S29 | low | 78% | traced | After a second player crosses into a room, its "last safe place" is still a place in the old room |
| S30 | low | 78% | traced | One player's room load deletes the hits that wait for a player in another room |
| S31 | low | 75% | traced | The pause after a failed checkpoint restore is undone by the end of the room transition |
| S32 | low | 75% | traced | "Try again" chosen in the cut-rope talk can replay a room of the NEXT session |
| S33 | low | 72% | traced | A gust that reaches the player first in a tick makes the other hits of that tick do nothing |
| S34 | low | 70% | traced | A second lone participant's recovery request is dropped |
| S35 | low | 70% | traced | A player who takes Lightning off while it crackles keeps the `zap` pose on the body |
| S36 | low | 65% | traced | A thrown coconut that hits during a world freeze writes its hit again on each frozen tick and loses its rebound |
| S37 | low | 62% | traced | Two save flags are written from a room that can rewind alone without the hold, so a rewind does not take them back |
| S38 | low | 60% | traced | A pickup in a room with no collector stops the magnet for all later pickups |
| S39 | low | 60% | traced | The shoulder buttons leave the menu page without dropping a pending quality choice |
| S40 | low | 50% | traced | Erasing a placement writes the shared save at once, also from a room that may rewind alone |
| S41 | low | 50% | checked | The editor server keeps a half-edited copy of a second world after a failed edit |

### High

#### S1. A second player who falls out of the world, drowns or touches a hazard tile never dies: it falls for ever

Static only. Confidence 93%. Checked.

`crates/ambition_platformer2d_actor/src/avatar/kernel_death.rs:11-17`
(`publish_kernel_reset_death`)

**Scenario:** a second local seat joins (`session/src/join.rs`), or a guest joins a
hosted world. Its body goes into a pit. The home step sets `BodyFrameOutput.reset` with
`LeftTheWorld` on each tick, but the only system that turns that into an
`ActorDiedMessage` reads `PrimaryPlayerOnly`. No death window opens, the body is never
put `OutOfPlay`, and nothing brings it back: the player falls with no end. A spike or
lava tile (`BlockKind::Hazard`) and drowning do nothing to that player, and its restart
button does nothing. If Player 1 then dies in the same room, `close_death_interlude`
still counts the falling body as "in play", so a level that resets "when no participant
remains" does not reset.

**Why it survives:** both kinds of second body are built without `PrimaryPlayer`
(`join.rs` passes `()`, `hosted_world/src/lib.rs:868-898` adds it for seat 0 only). The
actor road has its own blast-zone kill (`actors/update.rs:1301`), but its query is
`Without<PlayerEntity>`, so it does not cover them. The rescue platform
(`fall_rescue.rs`) covers only rooms that author one. The rules after the message
(`open_death_interlude`, `RecoverAtCheckpoint`) do handle a second seat, and their tests
write the `ActorDiedMessage` by hand (`a_second_seat_joins_the_session.rs`, `die`), so
they pass.

**Direction:** query every `PlayerEntity` body; the out-of-play guard is already in
`integrate_home_body`.

**Confidence:** 93% — the two spawn roads, the step, the publisher, the actor road's
filter and all readers of `reset` were read; the doubt is a room rule that I did not
find that returns such a body in another way (the party "return to leader" button works
only where the party rules allow it).

**Confirm:** in `game/ambition_app/tests/a_second_seat_joins_the_session.rs`, join seat
1, then place its body below the room's fall margin instead of calling `die`, and step
240 ticks. Disproved if the body gets `OutOfPlay` and comes back into play.

#### S3. In a hosted room replay, systems with a plain `MessageReader` lose the replayed message, and then read old live messages again

Static only. Confidence 92%. Checked.

`crates/ambition_platformer2d_items/src/loot.rs:183` (`drop_defeat_spoils`,
`DefeatSpoils`), `crates/ambition_platformer2d_actor/src/body/summon.rs:50`
(`SummonRequest`), `crates/ambition_encounter_features/src/spawn_service.rs:22`
(`EncounterEventMsg`), `crates/ambition_mount/src/lib.rs:1794` (`DismountRequested`),
`crates/ambition_boss_encounter/src/ecs/tick.rs:194` (`BossPhaseChanged`),
`crates/ambition_platformer2d_actor/src/body/perception.rs:828` (`ResolvedBodyHit`),
`crates/ambition_abilities/src/ride.rs:290` (`RiderDismounted`, `MountDied`).

**Scenario:** A guest and the host play in two rooms. An enemy dies in the guest's room,
and a late guest input makes the host replay that room over the tick of the death. The
restore removes the coin of the first run. The replay writes `DefeatSpoils` again, but
into a new private `Messages` whose ids start at 0 (`isolate_messages_for_replay`). The
cursor of `drop_defeat_spoils` is still at the live count, which is higher, so it reads
nothing and the coin, heart or weapon is not made. A summon or a wave mob of a replayed
tick is lost in the same way, and the wave then counts that mob as dead. Second effect:
when a plain reader runs on the private stream, Bevy sets its cursor to the small
private count. When the live stream comes back, the reader sees each message that is
still in the live buffers as new, so a defeat of the last ticks in ANOTHER room can drop
its loot a second time.

**Why it survives:** All these channels are registered with `clear_message_on_rollback`,
which also calls `register_room_replay_message`, so all of them are isolated.
`docs/systems/room-replay.md:29` says that a system that reads the same channel live and
in a replay "must use `ReplayMessageReader`". Whole-session rollback is safe, because
its message count only grows; `check_sim_schedule_memory_is_adjudicated.py` states only
that rule and accepts both readers. Siblings of the same channels do use the replay
reader (`apply_wave_encounter_effects`, `boss_phase_transition_feedback`,
`notify_bosses_on_mount_death`). `InTickWindow` also does not check a plain reader.

**Direction:** Change each sim reader of a replayed channel to `ReplayMessageReader`,
also in the `SystemParam` bundles.

**Confidence:** 92% — the isolation, the Bevy cursor code and the registrations are
read. The doubt is that the double read needs a message still in the live buffers when
the replay runs; the lost message does not need it.

**Confirm:** Extend `game/ambition_app/tests/a_guests_room_rewinds_on_the_host.rs`: kill
an enemy that drops a coin in the guest's room, send the guest input of that tick late,
and compare the coins of the room with the on-time run. The finding is false if both
runs have the same coins.

### Medium

#### S4. A field edit made before a move is lost when a generated room is made again

Static only. Confidence 97%. Ran the function.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/room_overrides.py` (`note`, the `move`
branch; `apply_level`)

**Scenario:** in the room editor, set a field of an entity in a generated room, then
move the entity. The record holds `set` first and `move` second, and `note` changes the
`at` of the `set` to the new position. The next regeneration makes the entity with a
fresh iid at its original position. `set` runs first and looks for the entity at the new
position, finds nothing, and becomes an orphan. Then `move` finds it by `from`. The
field value is gone.

**Why it survives:** the tool prints `ORPHANED override set`, but the text says that the
entity is gone, which is not true. With the edits in the other order there is no fault.

**Direction:** apply each entity's `move` before its `set`, or keep the generator's
position as the key of each edit.

**Confidence:** 97% — I ran `note` and `apply_level` on a level with one entity; the
full regeneration was not run.

**Confirm:** in a scratch copy of a world, `dress` a `set_prop` and then a `move_prop`
on a generated room, and regenerate it. Disproved if the field keeps its value.

#### S5. An entity that is moved and then removed in a generated room comes back when the room is made again

Static only. Confidence 95%. Ran the function.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/room_overrides.py:97` (`note`),
`dressing.py:556`

**Scenario:** move an entity of a generated room, then remove it. `note` drops the
`move`, which held the original position, and keeps `remove` with the moved position.
The regeneration makes the entity with a fresh iid at the original position, so `find`
misses and the entity stays.

**Why it survives:** a `remove` with no target is not reported, because its usual
meaning is "already gone".

**Direction:** when a `move` folds into a `remove`, copy `from` into `at`; report a
`remove` that finds nothing.

**Confidence:** 95% — I ran the same two functions on a level with one entity; the full
regeneration was not run.

**Confirm:** as above, with `move_prop` and then `remove_prop`. Disproved if the entity
is absent after the regeneration.

#### S6. In Sanic, a second player who is hit loses all rings with no scattered rings and no protection time

Static only. Confidence 90%. Checked.

`game/ambition_demo_sanic/src/lib.rs:1074-1115` (`scatter_rings_on_hit`)

**Scenario:** a second seat joins Sanic, or a guest plays there. The body holds 30 rings
and an enemy touches it. The wallet shield is put on every body with a ring character
(`ambition_damage/src/wallet_shield.rs`), so all 30 rings are taken. The system that
throws them out again reads `PrimaryPlayerOnly`. For the second body it logs one error
and does `continue`: no rings to pick up, no ring burst, and no `grant_protection`, so
only the short armour time guards against the next hit, which now hurts. Player 1 gets
all three.

**Why it survives:** the error text blames a missing `SimId`, but the filter is what
fails; both spawn roads give the body a `SimId`. The monitors of the same game were made
right for each seat.

**Direction:** drop the primary filter; the event names its victim.

**Confidence:** 90% — the shield, the event and the system were read, and `SimIdCounter`
comes with every `SimId` (`sim_identity.rs:106`); the doubt is only how often a second
player is in Sanic.

**Confirm:** in the Sanic tests, give a `PlayerEntity` body without `PrimaryPlayer` 10
rings and write `WalletShieldSpent` for it. Disproved if `ScatteredRing` entities
appear.

#### S7. A rewind of one room ends another room's cutscene while that cutscene shows a line

Static only. Confidence 88%. Checked.

`crates/ambition_cutscene_playback/src/attempt.rs:49-72`

**Scenario:** hosted play. Rooms A and B each play a cutscene, and B's scene is at a
`Dialogue` beat. A late guest input rewinds room A. The replay puts `Disabled` on each
entity of room B, also its `RoomInstanceRoot` (`room_scope_members` includes the root).
`try_cutscene_attempts` builds the list `live` from a query that does not see disabled
roots. So B's room looks gone, and `playing.retain` removes B's scene ("ends unseen: its
room is gone"). The replay does not put `ActiveCutscene` back for other rooms. After the
rewind the scene in B is closed, with no seen flag and none of its later commands, and
it does not start again until the room is built again. The same list also drops B's
failed runs (`forget_failures_outside`), so a scene that failed in B can start again on
each trigger (against Q191).

**Why it survives:** the per-room replay guard is in the loop below, after the `retain`.
`cutscene_room_is_running` stops the chain only when no playing scene is of the replayed
room. The other systems in this file check `replay.allows` first.

**Direction:** when a `RoomReplay` runs, decide "gone" and forget failures only for the
replayed room, or skip both steps in a replay.

**Confidence:** 88% — the entry is the replay path, the hidden roots and the query, all
read; I did not check that no test covers it by another name.

**Confirm:** extend `game/ambition_app/tests/a_room_rewinds_alone.rs`: play a scene in
two live rooms, B's at a `Dialogue` beat, and rewind A by 5 ticks. Disproved if
`ActiveCutscene` still holds B's scene.

#### S8. A rewind of one room re-arms the blocks, bricks and monitors of every other room (Mary-O and Sanic, hosted)

Static only. Confidence 88%. Checked.

`crates/ambition_platformer2d_session/src/reset/mod.rs:118-132` (`rearm_attempt_scoped`)

**Scenario:** `--host-world`, Mary-O. Player 1 and a guest are in two live rooms. A late
guest input rewinds the guest's room. The replay puts `Disabled` on the other rooms,
their `RoomInstanceRoot` included. `rearm_attempt_scoped` lists the live rooms with a
plain query, so it sees only the replayed room, and `retain_live` drops the state of
every other room. In Player 1's room each spent ?-block pays again (coins, items), and
each broken brick and fallen bridge plank is solid again, also around a body that stands
in the gap. In Sanic each monitor of the other room is whole and pays again. It happens
on each rewind, so a guest with jitter makes it frequent.

**Why it survives:** it runs on every tick with only the mode condition and no
`RoomReplay` guard, and a hidden root looks the same as a retired one. With one live
room it is right.

**Direction:** list the roots with `Allow<Disabled>` (as `room_pace.rs` and
`time_control` do), or skip the drop in a replay. The twin is `detect_cut_rope_rope_cut`
(`game/ambition_content/src/bosses/cut_rope/arena.rs:88-89`): the same `retain`, also
with no guard in `bosses/mod.rs`, so a cut rope is drawn whole again (there only effects
depend on it).

**Confidence:** 88% — the replay, the query, the schedule condition and the three owners
were read; I did not see a shipped test with Mary-O hosted.

**Confirm:** extend `game/ambition_app/tests/a_room_rewinds_alone.rs`: mark a brick
broken in room B, rewind room A by 3 ticks. Disproved if `BrokenBricks` still holds B's
brick.

#### S9. A rewind of a room does not put back its own spent blocks, so the item of a ?-block is lost (Mary-O and Sanic, hosted)

Static only. Confidence 88%. Checked.

`game/ambition_demo_mary_o/src/powerups.rs:469-486`,
`game/ambition_demo_mary_o/src/bricks.rs:204`,
`game/ambition_demo_sanic/src/monitors.rs:314-325`

**Scenario:** hosted, a guest hits a ?-block at tick 100. The block is marked spent in
the resource `SpentPowerBlocks`, and the item is spawned. Then an input for tick 98
arrives late. The restore of the room despawns the item (it was born after the save) and
puts the guest's wallet back, but the resource is not on a room entity and has no
retractor, so the block stays spent. In the replay the same hit finds `is_spent` true
and does `continue`: no item, no coin. A brick that the corrected input does not break
stays broken.

**Why it survives:** the three stores are whole-world rollback rows
(`rollback_resource_clone_checksum`), which is enough for GGRS. The per-room replay
restores only component rows of the room, the clock, and the stores with
`register_room_write_retractor`; no game crate registers one.

**Direction:** put the attempt state on the live room's root as a rollback component.
That also removes the re-arm sweep of S8.

**Confidence:** 88% — the save rows, the restore, the retractor list and the three
writers were read; how often an input is late by enough depends on the link.

**Confirm:** in `a_guests_room_rewinds_on_the_host.rs`, seat a guest in 1-1, let it hit
a power block, then send a changed input for two ticks before the hit that still makes
the hit. Disproved if the item is in the room after the rewind.

#### S10. A new attack press in the finisher of a flurry sends the move back into its loop

Static only. Confidence 88%. Checked.

`crates/ambition_combat/src/moveset/mod.rs:1586` (the `looped` match in
`advance_move_playback`).

**Scenario:** Tap attack to start a move with a `repeat` (the smash duelist A flurry in
`game/ambition_demo_smash/assets/data/movesets/smash_duelist_a.ron:544`, loop 0.06 to 0.20 s, finisher strike 0.20 to 0.27 s; also
`player_robot.ron:2492`). Release: the clock passes `to_s` and the finisher hits. Press
and hold attack again in the finisher or its recovery. The test is `playback.t >=
spec.to_s` on EVERY tick after the loop, not on the crossing, and `gesture.held` is set
by any press. So `t` goes back to `from_s + (t - to_s)`, the live boxes are dropped, and
the loop and the finisher strike play again. A masher skips the recovery and gets the 5
damage finisher again, up to `max_s` of laps (about 8 for the duelist).

**Why it survives:** `looped_s` counts only taken laps, so it does not close the loop
after a release. `MoveLoop` says that the loop "ends on the release", and the comment in
the code says "leaves on the very next crossing". Events after `to_s` are not armed
again, so the second finisher is also silent. The tests cover a constant hold and a
release, not a second press.

**Direction:** Loop only on the crossing (`t_prev < to_s`), or latch that the loop
ended.

**Confidence:** 88% — each step is read; the doubt is whether Jon wants a mash to
continue the flurry.

**Confirm:** Extend `a_held_flurry_repeats_its_authored_window_and_exits_on_release` in
`crates/ambition_combat/src/moveset/tests.rs`: release, step until `t > to_s + 0.03`,
set `melee_pressed` and `melee_held`, step once. The finding is false if `t` keeps
growing.

#### S11. Each rewind of a guest's room runs the level clock again, so Mary-O's time runs out early (also Sanic's act clock)

Static only. Confidence 87%. Checked.

`game/ambition_demo_mary_o/src/lib.rs` (`tick_level_clock`, `publish_timeout_death`),
`game/ambition_demo_sanic/src/lib.rs:992` (`tick_sanic_act`)

**Scenario:** hosted Mary-O, Player 1 and a guest in the same room or in two. A guest
input arrives three ticks late. The host puts the room back three ticks and runs three
ticks again. The clock is `MaryOLevelState` on the mode owner. That entity has a session
scope and a mode scope and no room, so it is not in the room's save and the replay does
not hide it. The three replayed ticks take their time from `time_remaining` a second
time. Ten rewinds of three ticks each second make the clock run 50% faster. At zero,
`publish_timeout_death` kills Player 1 and takes a life. In Sanic the act time that
gives the score grows in the same way.

**Why it survives:** the owner is a rollback entity, which is right for GGRS, where the
owner rewinds with everything. Engine clocks that no room owns are put back by `Clock`
in `room_rollback.rs`, or guarded with `not(resource_exists::<RoomReplay>)` (the gate
network, the lift). No system in the demo crates names `RoomReplay`.

**Direction:** do not run mode-owner clocks in a room replay, or let the host save and
restore mode-scoped entities with its clock.

**Confidence:** 87% — the clock, the owner's scope, the members of a room save and the
replay loop were read; the 50% is arithmetic, not a measurement.

**Confirm:** hosted fixture with Mary-O 1-1 and one guest: read `time_remaining`, force
a 5-tick rewind, compare with a run with no late input. Disproved if the two clocks are
equal after the same tick.

#### S13. A seat that leaves while it possesses another body leaves both bodies behind

Static only. Confidence 85%. Checked.

`crates/ambition_platformer2d_session/src/leave.rs:44` and `:58`

**Scenario:** seat 1 possesses an enemy, then uses "Leave Game", or a hosted guest that
possesses an enemy loses its connection. A possession removes `DrivingParticipant` from
the home body and puts it on the enemy (`project_driving_participant`,
`crates/ambition_platformer2d_actor/src/control/authority.rs:41`). The leave looks for
`PlayerEntity` bodies that carry `DrivingParticipant(seat)`: the home body has no
driver, and the enemy is not a `PlayerEntity`. So nothing is retired and nothing it
holds is put down, but the membership ends. The home body stands in the room for the
rest of the session, and the enemy stays driven by an empty seat. If the seat joins
again, a second home body with the same `SimId` is built, and two bodies then drive one
seat, which the item requests refuse.

**Why it survives:** the only `ParticipantLeavePrepare` system is the held items one,
and it receives the same empty list. No code in `leave.rs` or a caller reads
`PossessionState`.

**Direction:** end the seat's possession first through the control owner, and retire the
body that `PossessionState` names as the seat's home.

**Confidence:** 85% — I did not check each other system that can end a possession when a
membership ends.

**Confirm:** a test beside `retire_leaving_participants` in
`crates/ambition_platformer2d_session` (or `game/ambition_app/tests`): seat 1 possesses
an actor, write `ParticipantLeaveRequested { participant: 1 }`, run 3 ticks. Disproved
if no body with `SimId` slot 1 is alive and the actor has no `DrivingParticipant`.

#### S14. In Mary-O, only Player 1 can go into a pipe

Static only. Confidence 85%. Checked.

`game/ambition_demo_mary_o/src/lib.rs:1984` (`warp_through_secret_pipe`), `:2086`
(`leave_through_a_warp_pipe`), `:1413` (`PipeEntryLatch` is required by `PrimaryPlayer`)

**Scenario:** two players in a level with a secret pipe. The second player stands on the
pipe and holds down: nothing happens. Player 1 goes down alone, and the other cannot
follow into the bonus area.

**Why it survives:** the latch that the rule needs exists only on the primary body, so
removing the query filter alone would not fix it. Bricks, blocks, squashes and forms of
the same game were already changed to serve each player.

**Direction:** require the latch on `PlayerEntity` and drop both filters. The
whole-level exit through a warp pipe may stay with Player 1 if that is wanted.

**Confidence:** 85% that a second player cannot enter — both queries and the required
component were read; 15% that it is on purpose, though no comment says so.

**Confirm:** in the Mary-O app tests, put a second player body over a tube mouth with
down held. Disproved if it gets `PipeTransit`.

#### S15. A player who joins a poker table in its last hand can be stuck in the seat

Static only. Confidence 85%. Checked.

`game/ambition_tables/src/poker.rs` (`advance`, `between_hands`),
`game/ambition_poker/src/in_world.rs:86` (`at_the_table`)

**Scenario:** a second player sits down during a hand, and that hand ends the game. Only
`between_hands` deals an arrival in, and after `TablePhase::Over` `advance` does
nothing. The arrival keeps its claim, but no table is drawn for it, because its chair is
not a player's chair. LEAVE comes only from a drawn table, so the player's input stays
captured until something hits the body.

**Why it survives:** the tests sit both players before the first hand.

**Direction:** when the game is over, release each arrival that has no chair.

**Confidence:** 85% — traced through both crates; another exit that I did not find is
the doubt.

**Confirm:** extend `game/ambition_app/tests/tables_in_the_world.rs`: sit seat 1 in the
middle of a hand that seat 0 loses with its last chips, step until the game is over,
press back on seat 1. Disproved if seat 1 stands up.

#### S16. Developer hot reload: a script that is saved with its content during another reload is thrown away

Static only. Confidence 85%. Checked.

`game/ambition_app/src/app/source_pairing.rs:105`, `game/ambition_content/src/reload.rs`
(`request_reload`, `cancel_in_flight_generation`, `discard_staged_reload`)

**Scenario:** a content reload is in flight. A script and its content are then saved
together. The host stages the scripts, inserts `PairedModuleCandidate`, and asks for the
content reload. That request cancels the one in flight, and the cancel removes and
discards the pair that was staged a moment before. The content publishes with the old
script, but the log says that the modules publish with it. The script is not looked at
again until its next save. A second content-only save during a held pair has the same
effect.

**Why it survives:** `discard_staged_reload` cannot tell the pair of the old request
from the pair of the new one.

**Direction:** cancel the generation in flight before the new pair is inserted, or give
the pair its request identity.

**Confidence:** 85% — traced; it is a developer path only.

**Confirm:** request a content reload, and before it activates stage a module with a
content change; step to the activation. Disproved if `publish_paired_modules` runs and
returns true.

#### S17. A guest's input is dead after the host starts another session

Static only. Confidence 80%. Checked.

`crates/ambition_hosted_world/src/input_clock.rs:52` (`last_stamp`),
`crates/ambition_hosted_world/src/room_rollback.rs:169` (`GuestInputs::record`),
`crates/ambition_hosted_world/src/lib.rs:1002` (`told_through`)

**Scenario:** a guest is connected while the host plays to tick 36000. The host quits to
the title and starts or continues a game. `SimTick` goes back to 0 with each session.
The guest still stamps `max(estimate + lead, last_stamp)`, about 36000, and `record`
drops each input more than 38 ticks ahead of the host. The host also keeps `owned_since`
and `arrived` at the old ticks. The guest cannot press Start or move until the new
session is as old as the last one. `told_through` also holds back every world write
decision for the same time.

**Why it survives:** `TimeDomain::session` resets `SimTick`; the only resets of
`GuestInputs` are `begin_ownership`/`forget_seat`, which need a changed `GuestSeat`, and
the client entity keeps its `GuestSeat` over a session change. The guest clock resets
only on `SeatAssigned`, which is sent once.

**Direction:** on `SessionScopeActivated` on the host, reset `GuestInputs` and
`told_through`, and give each guest its seat again so that its clock and prediction
start again.

**Confidence:** 80% — each step is read; I did not prove that no host flow drops the
link when a session ends.

**Confirm:** extend `game/ambition_app/tests/a_hosted_guest_shows_the_hosts_bodies.rs`:
connect, run 300 ticks, activate a second session on the host, hold right on the guest.
Disproved if the guest's `SeatRawFrames` on the host is not neutral within 60 ticks.

#### S18. After a seat that held an item at the checkpoint leaves, each checkpoint restore fails its verification and loses the item

Static only. Confidence 80%. Checked.

`crates/ambition_platformer2d_session/src/checkpoint.rs:1771` (verification),
`crates/ambition_platformer2d_items/src/pickup/mod.rs` (`restore_custody_to_checkpoint`,
the `missing` pass), `crates/ambition_platformer2d_session/src/leave.rs:36`

**Scenario:** seat 1 holds an item when a checkpoint commits, so `CustodyBaseline` has
the row item → `player_slot(1)`. Seat 1 leaves the session (menu, or a guest
disconnects). The item is put down in the room. Then the player dies. The restore
rebuilds the room from a ledger that says `InCustody`, so the room does not build the
item. The custody restore finds no body for seat 1 and leaves the row for "the next
death". Then the verification finds the item "in nobody's custody" and answers
`Failed(Custody)`: `GameMode::Paused`. This happens again at each death until a new
checkpoint. The item is not in the world. In a host with no transition cover, the pause
has no exit: `MenuPauseHold` keeps `Paused` when the mode was `Paused` before the menu
opened. In a host with a cover, see S31. A co-op save that is loaded by one
player gives the same row (`adopt_the_ledger` takes each custody row from the file).

**Why it survives:** the leave changes the live custody, not the baseline, and no code
in the leave names `CustodyBaseline`. `a_seat_leaves_the_session.rs` has no checkpoint
or death. The reducer accepts an absent custodian and the verification does not.

**Direction:** at the pin, change a row whose custodian is not a body in this session
into "no hand" (the item goes back to its last placed row or its record), so the reducer
and the verification read one value.

**Confidence:** 80% — each step is read; not proven: that no other system rewrites the
baseline between the leave and the death.

**Confirm:** extend `game/ambition_app/tests/a_seat_leaves_the_session.rs`:
`seat_one_holds_the_object`, commit a checkpoint, `leave(1)`, then write
`ResetToCheckpoint` and step. Disproved if `SessionCheckpointOutcomes::latest()` is
`Committed` and one object is in the world.

#### S19. A limb strike of a conducted boss loses its hit memory on each hitstop, so one punch can hit twice

Static only. Confidence 80%. Checked.

`crates/ambition_boss_encounter/src/conduct.rs:607` (`strike_with_limbs`), installed at
`crates/ambition_boss_encounter/src/extension.rs:116`.

**Scenario:** A fist of GNU-ton or of gnu2 connects in a room that freezes on a hit.
`ImpactHitstop` sets the sim clock to 0 for some ticks. On those ticks
`queue_boss_conducts` returns early (`sim_dt() <= 0`), so no `LimbStrike` is submitted.
The adapter still runs (it is installed with `install_extension_request`, whose empty
tick is the release), so it despawns the box and removes `LimbStrikeBox`. After the
freeze the conductor asks for the SAME generation, and a new box is made with an empty
`HitboxHits`. A victim that is still in the box and whose damage window is short is hit
again by the same punch: an ordinary actor (`ACTOR_DAMAGE_IFRAME_S` = 0.2 s, against a
strike and hold of up to 0.6 s). `bond_limbs` has the same shape: `LimbBondStart` goes
away for each frozen tick, so the trail view of the fist changes.

**Why it survives:** The sibling adapter `lower_held_damage_boxes`
(`crates/ambition_combat/src/extension.rs:446`) got the guard "Keep the hit history
through hitstop" in 6af215cc91; these two did not. The phase set has no gate on
`sim_dt`. The player is mostly saved by the 0.75 s window
(`knockback_invulnerability_time`), which is longer than the strike.

**Direction:** Return early in `strike_with_limbs` and `bond_limbs` when `sim_dt() <=
0`, as the held box does.

**Confidence:** 80% — the box loss is read step by step; the second hit needs a body
with a short damage window (an ally, a summoned body) still in the box after the freeze.

**Confirm:** Extend `game/ambition_app/tests/gnu_ton_fight.rs`: while `LimbStrikeBox` is
on a fist, set `ImpactHitstop.until_tick` some ticks ahead, step, and compare the
`hitbox` entity and its `HitboxHits` before and after. The finding is false if the same
entity with the same hits is there after the freeze.

#### S20. A new game at a table replaces a finished game that others still sit at

Static only. Confidence 80%. Checked.

`game/ambition_tables/src/poker.rs` and `war.rs` (`sit_down`)

**Scenario:** two players sit at a finished game. One sits down again, or a third player
joins. `sit_down` ignores the finished game and writes a new one over it. The other
players still hold their seats, but in the new game their chairs belong to the house, so
nothing is drawn for them and LEAVE is not read. Two bodies can also claim chair 0, and
chips that were not settled yet are lost.

**Why it survives:** with one player, the replaced game has no other owner.

**Direction:** settle and release the seats of the old game before the new one starts.

**Confidence:** 80% — traced; it needs two players at one table.

**Confirm:** the same test file: end a game with two seats, sit seat 0 again, press back
on seat 1. Disproved if seat 1 can leave and its chips are paid.

#### S21. Quit in a talk after `<<checkpoint>>`, and the next session moves the saved checkpoint to its own start point

Static only. Confidence 75%. Checked.

`crates/ambition_platformer2d_session/src/checkpoint/establish.rs:185`,
`crates/ambition_platformer2d_session/src/lib.rs:40`

**Scenario:** a dialogue line runs `<<checkpoint>>` (`intro.yarn` has many).
`PendingAuthoredCheckpoint` holds it, because the commit waits for play. The player
opens the pause menu in that talk and quits to the title, then continues. On the first
play tick of the new session `commit_authored_checkpoint` runs. It is in
`CheckpointEstablish`, which is before `restore_checkpoint_on_session_start`. It writes
the save's checkpoint as the place where the new body was built, in the session's
opening room. The resume then reads that value and does not go to the real checkpoint.
The player's checkpoint is gone from the file. If the next session is another game
(Sanic, Mary-O), that game's save gets a checkpoint it did not ask for.

**Why it survives:** `PendingAuthoredCheckpoint` is a rollback resource, and
`GameplaySessionDomain::session` resets only `PendingLifecycleCommit`, `TravelOutcomes`
and `SaveRestored`. I found no other reset. The registered order
`.after(CheckpointEstablish)` is explicit.

**Direction:** add `PendingAuthoredCheckpoint` to `GameplaySessionDomain::session`.

**Confidence:** 75% — not proven: that no play tick runs between the quit and the end of
the session (it would commit the checkpoint correctly), and that the body exists on the
first tick.

**Confirm:** extend `crates/ambition_platformer2d_session/src/checkpoint/tests.rs`: set
`PendingAuthoredCheckpoint { asked: Some(None), .. }`, retire the session, activate
another with a save whose checkpoint is in room B and that opens in room A. Disproved if
the save still names room B after the first ticks.

### Low

#### S22. A second seat's room replay clears seat 1's gesture buffers, not its own

Static only. Confidence 90%. Checked.

`crates/ambition_platformer2d_runtime/src/sandbox_reset.rs:372` (seat resolved at about
`:350`)

**Scenario:** two seats play. Seat 2's room is replayed (reset, or "try again").
`return_the_replay_subject_to_spawn` works out the subject's seat and releases that
seat's crossing cooldown, then passes `slot_gestures.primary_mut()` to `reset_sandbox`,
which calls `interaction.reset()` on it. Seat 1, maybe in another room, loses a buffered
interact or half of a double-tap. Seat 2 keeps its own buffer and "Up held" timer, so a
press from before the reset can still act on what stands at the respawn point.

**Why it survives:** the OW1 commit `5a880bf67d` fixed the seat for the cooldown a few
lines above and left this argument. `input_systems.rs:90` and `:196` describe the same
`primary_mut` mistake as already fixed there. This looks like the last production use of
it.

**Direction:** use `slot_gestures.get_mut(seat)` with the `seat` already in scope.

**Confidence:** 90% — I read the system, the callee's `reset()` and the per-seat table.
The wrong seat is certain; the player-visible effect is small and lasts less than a
second.

**Confirm:** in a test with drivers on slots 0 and 1, set `interact_buffer_timer` on
both, admit a replay whose subject is slot 1's body, and read both slots after the
system. Disproved if slot 1 is cleared and slot 0 is kept.

#### S24. The rollback checksum does not see the state of Sniper, ChargeCrash and Aerial brains, nor three decision fields of a playing move

Static only. Confidence 88%. Checked.

`crates/ambition_characters/src/snapshot_impls.rs:732` (`_ => put_u8(out, 0)`),
`crates/ambition_combat/src/snapshot_impls.rs:183` (`MovePlayback::encode_ref`), `:349`
(`ActorAggression`)

**Scenario:** two peers differ in a sniper's `cooldown_remaining`, a charger's
`charge_remaining` / `charge_direction`, or a bird's dive `phase` / `phase_until` /
`waypoint`. Every such brain hashes to the same single byte 0, the same as `StandStill`.
In the same way `MovePlayback` does not hash `fired` (which timed events already went
off), `started_grounded` or `guided_shots`. `ActorAggression` writes 0 both for no
grudge and for a body grudge. The desync is reported only later, when a position or
health differs, and then points at the wrong component.

**Why it survives:** restore is a full clone, so nothing is LOST; only detection is
weak, and no test can fail on it. The fall-through arm has no comment that excuses it,
and the doc over the impl names only Boss-pattern and Smash. The `MovePlayback` impl was
extended field by field for exactly this reason. For a body grudge the entity id cannot
be hashed (the comment is right), but "has a body grudge" could be.

**Direction:** give the three state-bearing templates an arm and end the match without
`_`; add `fired`, `started_grounded` and `guided_shots`; use a separate tag for a body
grudge.

**Confidence:** 88% for the omission (I read both impls, the state structs and the
registrations); I did not check whether some other row hashes these values.

**Confirm:** in the snapshot tests beside these impls, encode two Sniper brains with
different `cooldown_remaining` and compare the bytes. Disproved if they differ.

#### S25. The QUEST page draws the sixth and later carried key items at or past its bottom edge, with no way to scroll to them

Static only. Confidence 85%. Traced.

`game/ambition_app/src/menu/model.rs` (`build_quest_page`, `QUEST_ROW_PITCH`)

**Scenario:** the page is 100 units high. Row `n` is at `top + 7 + 11n`, and `top` is 30
with no lead. So row 5 (the sixth item) has its name at 92, on top of the hint at 88 and
with its description at 95.6 and 98.2; row 6 is at 103. With two leads `top` is at least
46.8, so row 4 is already at 97.8 or lower. Two story milestones together give five key
items (field survey, mapping kit, three barrow keys), the bag starts with the neural
link, and `items.ron` has 14 key items.

**Why it survives:** the loop has no limit and no scroll. `QuestScroll` moves only
through recent dialogue. The only test carries two items. `ability-loadout.md` says that
the page lists EACH key item.

**Direction:** page or scroll the carried list, or use a smaller pitch when it is long.

**Confidence:** 85% — the numbers are in one function; I did not check that a normal
game holds six at the same time.

**Confirm:** call `build_quest_page` with seven key items owned and read the `y` of each
text node. DISPROVED if every `y` is under about 95 and no two overlap.

#### S26. A rewind of a guest's room moves the mode owner's visit there, and Player 1 gets a full clock and an intro card

Static only. Confidence 82%. Traced.

`crates/ambition_platformer2d_runtime/src/mode_scope.rs:328-353`
(`follow_mode_owner_rooms`), `game/ambition_demo_mary_o/src/lib.rs:1101-1141`

**Scenario:** hosted Mary-O, Player 1 in 1-1 and a guest in the bonus room. The first
rewind of the bonus room hides 1-1. `follow_mode_owner_rooms` does not find the owner's
room among the visible live rooms and takes the first governed one, the bonus room, so
the visit says `FromAnotherRoom`. `begin_a_lap_on_arrival` then calls `start_a_lap`: a
full clock and the intro card for Player 1, who did not move. The visit stays on the
bonus room after the replay, because that room is still live. Sanic's
`begin_act_on_arrival` resets the act in the same way. It repeats only when the owner's
room changes again.

**Why it survives:** the rule "stay while that room is live" is right, but a hidden room
is read as not live. This is the same class as S7.

**Direction:** skip the follow in a room replay. The mode sweep
`despawn_departed_mode_entities` (same file) asks the same question, and would despawn
the owner of a mode whose rooms are all hidden; no shipped session has two modes live.

**Confidence:** 82% — each step was read; it needs two Mary-O rooms live at one time,
which I did not see in a test.

**Confirm:** two live Mary-O rooms, Player 1 in the first, rewind the second by one
tick. Disproved if `ModeVisit::room` still names the first room.

#### S27. Two parts of the fighter brain use world x where the rest of it uses the body's own side axis

Static only. Confidence 80%. Traced.

`crates/ambition_combat/src/brain/fighter/decision.rs:1945` (`foe_sample`) and `:2095`
(`apply_movement`, `Recover` with no ledge)

**Scenario:** gravity points sideways, so a body walks along world y. (a) `closing` is
`-(foe.vel.x * toward.x.signum())`: a foe that walks at me has `vel.x` near 0, so the
habit model records Wait, or a wrong Approach or Retreat, and `habits.read` steers later
choices. (b) The stage centre is taken on world x with my own y, so its offset has no
part on my side axis, `side_toward` gives 0, and an offstage body with no known ledge
does not steer home.

**Why it survives:** the same file uses `to_local`/`side` everywhere else, and
`rollout.rs` (`movement_intent`, `Recover`) projects the stage bounds on `frame.side`,
so the two disagree. The gravity test in `decision/tests.rs` covers the foe direction
only. `situation.rs` says openly that `room_toward` still asks along world x; I do not
report that one.

**Direction:** use the body's side axis in both places, as `movement_intent` does.

**Confidence:** 80% — the code is clear; the doubt is how often a fighter brain fights
in a room with sideways gravity.

**Confirm:** with `gravity_down = (1, 0)`, a foe at `(0, 200)` and `vel = (0, -100)`,
read `foe_sample(view).closing`. DISPROVED if it is above 0.

#### S28. Developer hot reload: a cancelled publication leaves its scripts held

Static only. Confidence 80%. Checked.

`game/ambition_content/src/reload.rs:2717`
(`break_the_publication_lease_when_the_boundary_closes`)

**Scenario:** the rollback boundary closes while a paired reload is in flight. The
breaker takes the pending generation but not `PairedModuleCandidate`. When the
transaction ends, no pending generation owns it, so nothing discards the pair. `held`
stays true in `source_pairing.rs`, and later script-only saves join a reload that does
not exist.

**Direction:** call `discard_staged_reload` in the breaker.

**Confidence:** 80% — traced; it needs an unhealthy or foreign rollback session during a
reload.

**Confirm:** a test beside
`a_reload_whose_boundary_closes_while_it_waits_is_cancelled_whole` that also stages a
module. Disproved if `PairedModuleCandidate` is absent after the cancel.

#### S29. After a second player crosses into a room, its "last safe place" is still a place in the old room

Static only. Confidence 78%. Traced.

`crates/ambition_platformer2d_runtime/src/room_transition/commit.rs:763-768`, query at
`:913-922`

**Scenario:** a second seat or a guest jumps through a room edge and is killed by an
enemy before it stands on the ground. The crossing writes `last_safe_pos` only for the
primary body, so this body keeps its coordinates of the room it left. `owe_death_fees`
(`death_fee.rs:180`) lays the coin parcel at that point in the new room. That can be
inside a wall or outside the room, and the coins are lost. A hazard with the
safe-respawn mode would move the body there too. The snap of the blink camera is skipped
for the same body.

**Why it survives:** the place is right again as soon as the body stands on the ground
after the crossing cooldown, so the window is short.

**Direction:** drop the primary filter; every home body has both components.

**Confidence:** 78% — the write, the filter and both readers were read, and
`place_death_parcels` passes the stored place on with no check; I did not read
`drop_death_parcel`, which could move it.

**Confirm:** in `game/ambition_app/tests/a_second_seat_joins_the_session.rs`, cross with
seat 1 and read `PlayerSafetyState` on the arrival tick. Disproved if it is the arrival
place.

#### S30. One player's room load deletes the hits that wait for a player in another room

Static only. Confidence 78%. Traced.

`crates/ambition_damage/src/lib.rs:1367`
(`void_pending_player_hits_at_lifecycle_boundaries`), with `FreshAttempt::began` in
`crates/ambition_combat/src/events.rs:299`.

**Scenario:** Two live rooms. A strike connects with Alice at the end of tick N and is
staged for tick N+1. On tick N, Bob's room loads or replays. `began()` answers "in ANY
room", and the whole queue is cleared, so Alice takes no damage. The strike's ledger
already holds her, so it does not hit again.

**Why it survives:** The doc of `FreshAttempt` says that a queued player hit is "the
remaining customer" that is not kept per live room. The rewind path was made per room
(`retract_room_pending_player_hits`), this one was not. A checkpoint restore on
`RestoreConsequences` has the same shape.

**Direction:** Drop only hits whose victim is in the room that loaded.

**Confidence:** 78% — both steps are read; it needs two events in the same tick, so it
is rare.

**Confirm:** In `crates/ambition_damage/src/tests.rs`, stage a hit for a body stamped in
room 1, write `RoomLoaded` for room 2, run the guard. The finding is false if the hit
stays in `PendingPlayerHitEvents`.

#### S31. The pause after a failed checkpoint restore is undone by the end of the room transition

Static only. Confidence 75%. Traced.

`crates/ambition_platformer2d/src/world_flow/room_transition_presentation.rs:554`,
`crates/ambition_platformer2d_session/src/checkpoint.rs:1377`,
`crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs:710`

**Scenario:** a restore applies and does not verify.
`apply_committed_checkpoint_restore` sets `GameMode::Paused` and logs "Gameplay is
blocked". A restore is a room transition, and with presentation `cover_required` is
always true. When the cover retires some frames later, it sets `GameMode::Playing` for
each mode other than `Dialogue`. On the rollback host with no cover,
`retire_committed_room_transition` sets `Playing` in the same commit, after the restore.
So the player plays on in the world that did not verify, which the comment says cannot
occur. Without a cover on the eager host, the opposite occurs: the pause stays and
nothing ends it.

**Why it survives:** neither writer of `Playing` reads the restore outcome, and the unit
test reads only `NextState` at once after the restore.

**Direction:** make one owner decide the mode after a commit, and give a failed restore
a visible exit (retry or title) and not a bare `Paused`.

**Confidence:** 75% — I did not prove the call order in the caller of the rollback
commit.

**Confirm:** in a presentation-composed app test, force a `Failed(Custody)` restore and
step until the cover retires. Disproved if the mode is still `Paused`.

#### S32. "Try again" chosen in the cut-rope talk can replay a room of the NEXT session

Static only. Confidence 75%. Traced.

`game/ambition_content/src/bosses/cut_rope/mod.rs:73` (latch),
`game/ambition_content/src/bosses/mod.rs:327` (install), `cut_rope/mod.rs:133-137` (the
session declaration resets only `CutRopeHeavyObjectCycle`)

**Scenario:** the player picks "Try again"; `PendingCutRopeRoomReplay.requested` is set
and waits until the conversation ends. The pause menu may open over a conversation
(`menu/model.rs:576`), so the player quits to title with the last line still up and
starts another save or New Game. `ActiveConversation` IS reset with each session, the
latch is not. On the first tick that
`emit_cut_rope_room_replay_after_the_conversation_ends` runs, the conversation is not
live and the latch is true, so it writes `RoomReplayRequested::refight()` in a room that
has nothing to do with it. In the cut-rope room that also puts the boss record back to
`Untouched`.

**Why it survives:** the resource next to it got exactly this fix (its comment measures
the leak of the prop index across sessions); this one did not.
`PendingAuthoredCheckpoint` (`checkpoint/establish.rs:36`, asked in a talk, committed
when play resumes) has the same gap; its effect is only a checkpoint recorded at the new
session's spawn point.

**Direction:** add both resources to their domain's `reset_with_each_session` list.

**Confidence:** 75% — I read the latch, its only reader, both installs and the reset
lists; I did not trace the admission of the replay on the first tick of a session.

**Confirm:** in a shell-host test (the file that holds
`the_victory_npc_of_a_cleared_boss_ends_with_its_session`, `shell_host_lifecycle`), set
the latch, retire the session, activate another, and read the latch and the
`RoomReplayRequested` channel after the first ticks. Disproved if the latch is false or
no request is written.

#### S33. A gust that reaches the player first in a tick makes the other hits of that tick do nothing

Static only. Confidence 72%. Traced.

`crates/ambition_damage/src/lib.rs:611` (`handle_player_damage_events`:
`damage_events.first()`, and the loop that records the rest as `Ignored`).

**Scenario:** The player stands in the suction of a barrow vacuum (`barrow_vacuum.ron`,
a repeating windbox of 0.455 s, so one event on each tick). Another monster's strike
connects on one of those ticks and its event is after the gust. The player road resolves
only the first event: the gust pushes, does 0 damage and arms no window, and the strike
is recorded as `Ignored`. The strike has already put the player in its `HitboxHits`, so
it does not try again. While the player is in the gust, strikes that come later in the
query order never hurt.

**Why it survives:** "First event only" was correct while every accepted hit armed the
damage window. A windbox arms none, and `resolve_body_hit` returns early for it. The
actor road (`apply_feature_hit_events`) resolves every event, so the two roads differ.

**Direction:** Resolve gusts apart from strikes, or take the first event that is not a
windbox and apply the gust's push also.

**Confidence:** 72% — the path is read; the order of the two events is query order, so
in some fights the strike is first and nothing is lost.

**Confirm:** In `crates/ambition_damage/src/tests.rs`, give
`handle_player_damage_events` a windbox event and then a 2 damage strike in one call.
The finding is false if health falls by 2.

#### S34. A second lone participant's recovery request is dropped

Static only. Confidence 70%. Traced.

`crates/ambition_platformer2d_session/src/checkpoint.rs:1266`

**Scenario:** three or four seats (`MAX_SLOTS` is 4) are in different rooms. Seat 0
plays on. Seats 1 and 2 fall alone, and their death windows close on the same tick or
while another operation holds the lifecycle slot. `ask` keeps the first `Recover` and
drops the second, because the ranks are equal. `close_death_interlude` has already set
`consequence_pending = false`, so seat 2 does not ask again.
`return_a_fallen_participant` brings back only a seat whose room a living seat holds.
Seat 2 stays out of play until a wipe. A `Recover` for a seat that then left also stays
owed and blocks each later recovery.

**Why it survives:** the comment excuses this for two participants only; the seat limit
is four.

**Direction:** keep a small ordered set of recovering seats, and drop a seat that has no
body when it leaves.

**Confidence:** 70% — I read the request, the admission and the death window, but not
the whole of `return_a_fallen_participant`.

**Confirm:** extend `crates/ambition_platformer2d_session/src/checkpoint/tests.rs` with
two `RecoverAtCheckpoint` messages on one tick. Disproved if both seats' rooms are
restored.

#### S35. A player who takes Lightning off while it crackles keeps the `zap` pose on the body

Static only. Confidence 70%. Traced.

`game/ambition_content/rhai/lightning.rhai` (the stop branch, `drawn_row` with `names:
[]`) and `crates/ambition_abilities/src/extension.rs:447` (`queue_technique_uses`)

**Scenario:** hold Projectile with Lightning on, open the menu while it is held, equip
another projectile item (Fireball), close the menu. The scheme no longer has the
`lightning` technique, so `ResolvedTechniqueEdges` has no `lightning` edge and the entry
is not called again. Only that entry clears the `PinnedRow` it wrote. The pin is the
first clip candidate (`anim_index.rs`, `with_pin`), so the body is drawn in the `zap`
pose over its other rows, with only the legs free while it walks. `crackling` also stays
true.

**Why it survives:** the other writers of `PinnedRow` (rest, telegraph, fade) clear only
their own pins or replace an empty one. The two test cases near this release the button
first (`the_menu_equips_a_cone_...`), so they do not cover it.

**Direction:** when a technique leaves a body's scheme, give its module one last idle
call, or clear the pin that it wrote.

**Confidence:** 70% — I read the invocation, the pin and the drawing; I assumed that the
pause leaves no tick with the button up before the item changes.

**Confirm:** in `lightning_is_authored_in_rhai.rs`, hold for 5 ticks, equip Fireball
with no release, step 30 idle ticks, then read `PinnedRow` on the body. DISPROVED if
`is_pinned()` is false.

#### S36. A thrown coconut that hits during a world freeze writes its hit again on each frozen tick and loses its rebound

Static only. Confidence 65%. Traced.

`crates/ambition_held_items/src/motion.rs:91` (early return) and
`game/ambition_content/src/items/thrown_impact.rs` (`thrown_items_strike`).

**Scenario:** A coconut strikes a body on a tick in which another blow arms
`ImpactHitstop`. On the next ticks `sim_dt()` is 0, so `ground_item_physics` returns
before it removes `ItemStruckBody`. `thrown_items_strike` has no clock test: on each
frozen tick it writes the same hazard hit and calls `rebound_item`, which reverses the
velocity and multiplies it by 0.3. After a few ticks the coconut has almost no speed and
drops where it is. The extra hits are mostly stopped by the 0.2 s damage window.

**Why it survives:** The docs of `ItemStruckBody` and `ItemStruckSurface` say
"republished every tick … never a stale one", which is not true while the clock is
stopped. A hit from the item itself does not arm the freeze, so another blow must land
near the same time.

**Direction:** Remove the two markers before the early return (also in the held-room
branch at `dt <= 0.0`).

**Confidence:** 65% — both systems are read; I did not check that no set gate stops
`CombatSet::Materialize` during the freeze.

**Confirm:** In the tests of `thrown_impact.rs`, run physics and the rule for one tick
with a hit, set the sim clock scale to 0, run three more ticks. The finding is false if
one `HitEvent` is written and the velocity does not change after the first tick.

#### S37. Two save flags are written from a room that can rewind alone without the hold, so a rewind does not take them back

Static only. Confidence 62%. Traced.

`crates/ambition_boss_encounter/src/systems.rs:568` (`transition_reached_flag`, with a
checkpoint request beside it) and
`crates/ambition_platformer2d_actor/src/body/journey.rs` (`drive_journeys`, the
`arrival_fact` of a live traveler).

**Scenario:** Hosted play, a guest fights the Inugami. In the predicted timeline a hit
brings the boss into its transition. The flag goes straight to the shared save and a
checkpoint is asked for. A late input shows that the hit missed. The room rewinds, but
the flag stays, so the next try after a death opens past the first phase. The journey
fact has the same shape: a rewind across the arrival leaves the fact true.

**Why it survives:** `held_save_writes.rs` states that a room that rewinds alone "does
not write the shared save from a tick it may simulate again". The same function uses
`hold.hold_or_apply` for the defeat row 60 lines above. These two call
`save.data_mut().set_flag` directly.

**Direction:** Send both through `SaveWriteHold` (`SaveBit::Flag`), and ask for the
checkpoint when the flag settles.

**Confidence:** 62% — the direct writes and the rule are read; I did not read how the
hosted checkpoint request is confirmed, and a replay usually reaches the same transition
some ticks later.

**Confirm:** Extend `game/ambition_app/tests/a_guests_room_rewinds_on_the_host.rs`: let
a predicted hit start the transition of `wolfenstein_inugami`, then send an input that
removes the hit. The finding is false if the save does not hold the flag after the
rewind.

#### S38. A pickup in a room with no collector stops the magnet for all later pickups

Static only. Confidence 60%. Traced.

`crates/ambition_platformer2d_items/src/pickups.rs` (`magnetize_pickups`, the `else {
return; }` after `winner_by`)

**Scenario:** two rooms are live. A magnet pickup is in a room where no body can
collect. The loop filters the collectors by the pickup's room, finds none, and does
`return`, not `continue`. Each pickup after it in query order, also those beside a
player in another room, is not pulled on that tick. The order is archetype order, so two
peers can also differ.

**Why it survives:** the `return` was correct when the collectors were not filtered by
room. `collect_ecs_pickups` below uses `continue`.

**Direction:** `continue`.

**Confidence:** 60% — the code is certain; a live room with loot and no collecting body
is rare (a room is held by a participant's body), and I did not find a shipped case.

**Confirm:** a unit test in `pickups.rs` with two live rooms, a magnet coin in the empty
one first, and a coin near a player in the other. Disproved if the second coin moves.

#### S39. The shoulder buttons leave the menu page without dropping a pending quality choice

Static only. Confidence 60%. Traced.

`game/ambition_app/src/menu/grid_backend.rs` (`grid_menu_nav`, the `bump` branch); the
cube has the same gap in `kaleidoscope_app.rs:1023`

**Scenario:** in System > Video, step Visual Quality but do not confirm. Press a
shoulder button to go to another page, then come back to System. In the grid the tabs, a
click on a tab, Back, and opening or closing an entry all cancel the choice; the
shoulder buttons do not, so it is still pending. The cached System model is built with
the pending profile until an entry is opened or the menu closes.

**Why it survives:** opening an entry cancels it, so on the grid the effect is short:
nothing wrong is saved. On the cube the entry stays open, so the Apply and Cancel rows
are still there on return.

**Direction:** cancel in the `bump` branch too, or decide that the choice is kept and
make the tab path agree.

**Confidence:** 60% — the paths do differ, but keeping the choice on the cube can be
intended, and the harm is small.

**Confirm:** step the quality, send `page_right`, then read
`VisualQualityConfirmState::pending()`. DISPROVED if it is `None`.

#### S40. Erasing a placement writes the shared save at once, also from a room that may rewind alone

Static only. Confidence 50%. Traced.

`crates/ambition_platformer2d_actor/src/body/erasure.rs:46`, `:60`, `:78`, `:105`;
`crates/ambition_platformer2d_runtime/src/removal.rs:59`; `body/knowledge.rs:104`,
`:125`

**Scenario:** hosted play, where each room rewinds alone. A cutscene line `actor.erase
npc_alice` (`west.ron:191`), or a body that touches a removal volume, runs on a
predicted tick. `erased_<id>` is set in the shared save now. If the room rewinds and the
new timeline does not reach that line or that contact, the body comes back with the room
snapshot but the flag stays. The next build of the room, and the saved file, no longer
have that resident.

**Why it survives:** this is the same class as S37, which names
`boss_encounter/src/systems.rs:568` and the journey arrival fact. Switches, encounter
rewards, boss clears and cutscene `SetFlag` beats all go through `SaveWriteHold` or
carry `written`; these commands write `data_mut()` directly.

**Direction:** send them through `SetFlagsRequested` with `written`, as `activities.rs`
does, or through `SaveWriteHold::hold_or_apply`.

**Confidence:** 50% — the direct writes and the sibling's hold are read; that the
replayed ticks really diverge on such a line is assumed, and it needs a late remote
input (a scene skip, a push). Removal volumes stand only in `metal_detector_lab` today.

**Confirm:** in a hosted-room test, run `actor.erase` on a tick, rewind the room to
before it, resimulate without the command, and read `erased_npc_alice`. Disproved if the
flag is off.

#### S41. The editor server keeps a half-edited copy of a second world after a failed edit

Static only. Confidence 50%. Checked.

`tools/ambition_ldtk_tools/ambition_ldtk_tools/dressing.py` (`_fast_apply`)

**Scenario:** an edit that touches two worlds fails after it changed the second one in
memory. The `except` branch drops only the worlds that are already in `worlds`, and the
second world is added after success. The next edit of that world writes the half-made
change.

**Confidence:** 50% — I did not find an input that fails at that point.

**Confirm:** make the second world's step raise, then edit a room of that world.
Disproved if the written file has only the second edit.

## 4. Leads

Weak points that no reader followed to the end. A number is the confidence, where the
reader gave one; the rest are below 50%. Do not fix one of these before you confirm it.

- `ambition_hosted_world` `replay_room_ticks` loops `while SimTick < now`. If the
  gameplay root is gated off in that call, the tick does not advance and the loop does
  not end. I found no shipped path to it.
- `ambition_hosted_world` `build_spawned_bodies` marks rows `BuiltFromSpawnRow` before
  the batch plan. One row that fails makes the whole batch fail, with no retry.
- `report_own_room` (`said`) and `follow_own_crossing` (`asked`) keep `Local` values
  over a reconnect or a session change.
- `MAX_HELD_WORLD_WRITES` (64) counts the writes of all rooms, so a replay can meet a
  different admission than the first run.
- A checkpoint restore while a held bag allocation is open: possible duplicate item.
- `detect_room_transition_system`: "a jump does not leave the sky" reads
  `zone.aabb.min.y <= 0.0`, not the gravity frame.
- Party travel (`AllMembers`, `Together`): one member who is out of play blocks each
  crossing.
- `apply_shop_transactions` records the full `coins` on each item row. A deal with two
  item rows would count twice. I did not find such a deal.
- `world.set_region`, `world.wait` and `world.advance_clock` write the save or
  `DayClock` with no `RoomWrite`. A room rewind that then takes a different path does
  not take them back.
- A whole-world cutscene (room `None`) asks through the first live room's mailbox. If
  that room retires before the answer, a `Command` beat may never settle. Shipped
  `intro.ron` scenes have `Command` beats and no `starts_in`; the retirement in that
  window was not shown.
- `cutscene_room_is_running` skips the whole cutscene chain in a replay of room A when
  only another room plays a scene. An entry trigger of room A in that window may be
  lost.
- `Squash.rest` is kept over a change of character form, so recovery could give the new
  form the old size.
- `Journeys` records have no room retractor: a journey that starts after the save stays
  in the store, so a room replay can give it to the body before the direction that
  started it (`journey.rs`, `resume_journeys`).
- `wallet.can_afford` and `actor.follow player` ask only the primary player, so a second
  seat's talk can use Player 1's money.
- `rescue_falling_bodies` uses `vel.y` and `size.y`, not the body's gravity frame;
  matters only if a room with a rescue platform also turns gravity.
- `tick_encounter_scripts` (`boss_encounter/src/encounter_script.rs:104-112`) releases
  the script music of every hidden room in a replay. `SetMusic` claims it only once, so
  the track would not come back. I found no shipped script that sets a track.
- `spend_lives_on_death` in Mary-O reads only the primary body: a second player's death
  costs no life and does not take its power-up. It may be a rule on purpose.
- `emit_body_movement_feedback` shakes the camera for a hard landing only for the
  primary body, also in a split view.
- `play_overheard_scenes` and `show_overheard_line` (`content/src/overheard.rs`) start
  from the primary body only, so a guest alone in a room overhears nothing.
- Sanic: the act ends, and the milestone and super-form sounds play, only for the
  primary body.
- `cmd_spawn_fireworks` and `cmd_duel` place their effect at the primary body, not at
  the player who talks.
- (25%) `crates/ambition_breakables/src/simulation.rs` `update_ecs_breakables`: a solid
  breakable returns with no test for a body inside it, so the body can be left in a
  solid.
- (25%) The same file: stand-to-break uses world-Y contact, so it may not work under
  turned gravity.
- (25%) `body/direction/items.rs` `let_go_toward`, and `BackLedge` in `ambition_mount`:
  the geometry takes +y as down.
- (25%) `body/damage/actor_hit.rs`: the shots of `bursts_into` start at `pos.y + half
  height`, so they are not at the feet under turned gravity.
- (25%) `ambition_mount`: a rider whose mount is gone but who keeps `RidingOn` cannot
  board again (`board` refuses).
- (20%) `ambition_boss_encounter/src/systems.rs`: `players` leaves out
  `FeatureSimEntity`, so a boss with a `wake_radius` may stay asleep (and invulnerable)
  for a player who drives a possessed body.
- (20%) `body/summon.rs`: one summon that cannot be built refuses the whole batch of the
  tick, also those of another room.
- (20%) `held_items/src/hand.rs` `hand_over`: the material basis changes to the taker's
  without the giver's change since the take, so a scaled giver may hand over an item of
  the wrong size.
- (15%) `body/summon.rs`, `ambition_boss_encounter/src/life_switch.rs`: a boss that
  retreats has no `BossConfig` after its release, so a revive by switch may show green
  with no boss until the room is built again.
- (15%) A buffered charge shot may fire after the body's binding stopped routing there.
- (15%) `extension/body_query.rs` `lower`: `dispatch.reply.as_ref().unwrap()` panics if
  a `BodyQueryPort` request ever has no ticket.
- Doc only: the comments of `offer_breakables_to_shots` and `install` in
  `breakables/src/hits.rs` are swapped.
- `cut_rope/arena.rs:32`: `CutRopeBossArenaState` is keyed by live room and not reset
  per session, and the first room of each session has the same key. A session that
  starts in the cut-rope room straight after one that ended there can show the rope and
  anvil hidden. Drawing only. (28%: I did not check whether the sim ticks with no
  session, which would clear it.)
- `body/direction.rs`, `direct_fight`: it cancels the replies of a running walk,
  departure or errand but leaves `Visit`, `Leaving` and `Errand` on the body
  (`take_over` removes them). A body ordered to fight while it was sent out through a
  zone can still leave when the fight touches the zone. (25%: no authored line does this
  in that order that I found.)
- `body/interact.rs` (the `return` after a talk opens): it ends the system for all
  bodies. Since a talk no longer flips the global mode with two seats or rooms, its
  comment is out of date, and another seat's switch press on the same tick can be
  missed. (25%: the press may stay buffered for the next tick.)
- `runtime/src/door_locks.rs:32`: the key is spent and the flag written with `written:
  None`. When its plain `MessageReader` is changed to the replay reader (S3), a
  replay of the press may spend a second key. Fix both together. (25%)
- `rhai/intro_training.rhai`, phase 3 to 4: `state.phase = 4` is set when the scene is
  ASKED. If the request is refused on that tick, nothing asks again and the lesson
  cannot end. (20%: I did not find a way for it to be refused while `room.busy` is
  false.)
- `rollout.rs` `from_perceived`: the foe is carried forward by the view's age, the
  hostile projectiles are not (`incoming_attack` does carry them). It has no effect
  today: every rung of the shipped ladder has `rollout_depth: 0`.
- `lightning.rhai`: when a new crackle starts on a generation that divides by 3, the zap
  sound is asked for twice in one tick.
- `situation.rs`: `past_the_rise_line` compares world y only; under turned gravity the
  open side of the stage is another one.
- `boss_stage_feedback.rhai`: `limit: 8` allows 7 slope segments plus the sound; I did
  not count the segments of the guitar's slope.
- `swallows.rhai`: the record holds 16 birds and the entry 32 requests; I did not check
  what happens to a room with more.
- (35%) About 20 rollback checksums use `DefaultHasher` over `usize` values (for example
  `game/ambition_content/src/hotel/lift.rs:292`,
  `crates/ambition_combat/src/rollback_registration.rs:357`). A 32-bit web peer and a
  64-bit desktop peer can then report a desync that is not real. Other code uses FNV to
  avoid this.
- (35%) The room music route and the room dress route of the editor server use two
  different locks for one world file. A music save between the read and the write of a
  dress edit can be lost.

## 5. Coverage

"Read" means the production code; test modules were mostly skipped. Pattern searches
over all of `crates/` and `game/` went further than the reads: state that is not
reset per session, plain message readers in a replay, checks for a hidden room,
primary-player queries, `return` inside loops, and direct save writes. Each search
can miss code that is written in another shape.

**Read well (all or most of the production code):**

- Hosted world, room replay, replay messages, rollback `registry.rs` and `authority.rs`.
- Extension host, extension reload and save, the Rhai adapter.
- Mounts, seating, summons, captures, hitboxes, hitstop, clashes, healing.
- Boss conduct, yielding, life switches and retraction.
- Fighter brain decisions, options, intent, situation, profile and rollouts.
- Combat, character, match, core, projectile, encounter and time snapshot projections.
- Input sources, seats and tables; the poker rules, the tables domain, the rhythm core.
- The hotel lift, express and wing stays; the map browser; the room editor.

**Read in part:** damage, movesets, projectiles, actor update, direction and
perception; session reset, death, join and checkpoint; room transition; Mary-O,
Sanic and Smash rules; portals; navigation; menus; encounter scripts; most Rhai
scripts; the editor server, scenery, scene and room-override tools (Python).

**Not reached, in the order to read next:**

1. `movement/authority.rs` (second half) and the rest of the movement `kernel.rs`.
2. Room `construction` and `publication` internals, and `room_transition/prefetch.rs`.
3. Fighter `recovery`, `controlled_recovery`, `reeling`, `charge`, `ladder` and
   `evaluation`.
4. `actors/update.rs` in full, `body/life.rs` (end), `social.rs`, `supreme_leader.rs`,
   `inugami.rs`, `boss_special_port/*`, `intercept.rs`.
5. `extension_sdk`, `extension_rhai/declare.rs`, `extension_composition.rs`,
   `module_files.rs` and the content schema files.
6. Audio (bank, library, render, cue program, spatial) and camera files.
7. Most drawing code: `presentation`, `sprite_sheet`, lighting, `kaleidoscope_app.rs`.
8. Most Python tools outside the editor server, and all five submodules.

## 6. Work after the first review

**Read against:** `18530584ad`. **Scope:** all the code that changed after `9d9113be5d`,
about 11,800 added lines in 477 files, by the same method. The diff was read whole, by
three readers, one part each. This is not a read of all the code around it.

**Old findings.** S2 and S12 are fixed and gone from this page: the games of a room are now
components of its root. S15 and S20 are still open; War has the defect of S20 too. The diff
does not fix S10, S16, S19, S24, S27, S28, S39 or S41.

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S42 | high | 82% | checked | The Android package drops the full-size pages that sword slashes, sheet projectiles and shrines load, so these draw nothing on Android |
| S43 | low | 92% | traced | In a hosted world, every guest at a card table is sent the hidden cards of all players |
| S44 | low | 88% | checked | The riff track picture gets the room root's component, so every live room's view draws it |
| S45 | low | 72% | checked | A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks |
| S46 | low | 70% | traced | A guest who sits down to War in the middle of a battle sees wrong card counts |

#### S42. The Android package drops the full-size pages that sword slashes, sheet projectiles and shrines load, so these draw nothing on Android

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

#### S43. In a hosted world, every guest at a card table is sent the hidden cards of all players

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

#### S44. The riff track picture gets the room root's component, so every live room's view draws it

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

#### S45. A second local player who flies the ship sees no Warp button, no "Stop warp" and no streaks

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

#### S46. A guest who sits down to War in the middle of a battle sees wrong card counts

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

### Leads of this part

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
- (25%) `trains.rs` `wait_for_train` moves the day clock with no `RoomWrite`, as
  `world.wait` does: a room rewind does not take it back.

### Coverage of this part

Read: the whole diff of the Rust, Rhai, shader, shell and Python code, without the tests.
Skimmed: shaders and moved tests. Not read: generated art, most data tables, new map
content and the submodules.
