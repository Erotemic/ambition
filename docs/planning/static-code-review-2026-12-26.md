# Static code review, 2026-12-26

**Method: static only.** The findings come from a read of the diff and of the
source around it. Nothing was built or run. Each finding has a confidence and
the smallest test that confirms it or disproves it. Confirm a finding before you
fix it. When it is settled, delete it here; when all are settled, delete the
page. The review of 2026-12-24 (S1 to S72) is settled and is in Git.

**Read:** the game, engine and tool code of `f25f034085..5d44ab3297`, about
9,300 added lines in 306 files.
**Not read:** test modules, most data tables, dialogue, maps, generated art and
the submodules.

**S81 to S91** come from a second pass of the same day: the commits up to `936d2ee117`,
and older code that no review had opened. [Review coverage](review-coverage.md) says
what is still unread. The structure findings of that pass are in the
[structure review](engine/structure-review.md).

| ID | Severity | Confidence | State | Finding |
|---|---|---|---|---|
| S73 | medium | 88% | open | A rummy guest can be shown false cards and then be unable to play |
| S74 | medium | 75% | open | A rider who boards from a moving train keeps the speed of the train |
| S75 | medium | 65% | open | A route map that was evicted is built inside the tick again |
| S76 | low | 93% | open | The house rummy player puts the ace over the king |
| S77 | low | 92% | open | Rain falls through bodies |
| S78 | low | 90% | open | A thin ledge over a street takes away the puddles of both |
| S79 | low | 85% | open | A landing on still ground stops the kept motion for one tick |
| S80 | low | 65% | open | A fast editor edit can report success and not be written |
| S81 | medium | 95% | open | Tap jump jumps when the stick goes down, not up |
| S82 | medium | 90% | open | One pull of the trigger is two Burst presses, and Attack is released while it is held |
| S83 | medium | 85% | open | A shot that a rewind makes again crosses the round boundary |
| S84 | low | 95% | open | A held stick repeats in a menu at the wrong speed |
| S85 | low | 90% | open | The clear screen area is cut on the wrong side |
| S86 | low | 90% | open | The purse shows a false loss when the view changes body |
| S87 | low | 85% | open | Dead bodies count as watchers in the `watch` conditions |
| S88 | low | 85% | open | A squash in one live room is also drawn in a copy of that room |
| S89 | low | 85% | open | Star contact throws along the screen, not along the side of the victim |
| S90 | low | 85% | open | The live art reload loses the images of the first of two changes |
| S91 | low | 95% | open | A scene, a switch and a dialogue ask their conditions of the whole world, not of their room |

## Findings

### S73. A rummy guest can be shown false cards and then be unable to play

Static only. Confidence 88%. `game/ambition_tables/src/rummy.rs`
(`RummyRow::game`), `game/ambition_tables/src/hosted.rs` (`take_the_row`),
`game/ambition_cards/src/in_world.rs` (`rummy_beats`).

The host sends a step two times: in `TablesRow` with all hands hidden, and in
the `HandRow` of the seat with its own cards. They are two replicated entities,
so their changes can arrive in different packets. `RummyRow::game` shows a step
that has no own hand yet, with the hidden hand. `rummy_beats` shows each serial
one time, so the correct hand that comes later is not drawn.

**Scenario:** A guest draws a card and the packet with the `HandRow` is late. The
guest sees eight copies of one card. It must throw, the host refuses the false
card, and a refused move makes no new step. With a second player the house moves
after 60 s. A guest who is the only player has no such limit
(`RummyGame::advance`) and must leave the table.

**Direction:** Do as `PokerRow::game` does: when this machine has a seat, stop at
the first step that has no own hand, unless the hands are open. `take_the_row`
must also tell "a seat and no hands yet" from "no seat".

**Confirm:** Make a row with steps 0 and 1 and `OwnHands` with step 0 only.
`row.game(Some((0, &hands)))` must have one step. By this read it has two.

### S74. A rider who boards from a moving train keeps the speed of the train

Static only. Confidence 75%. `crates/ambition_mount/src/lib.rs` (`board`,
`sync_riders_to_mounts`), `crates/ambition_platformer2d_core/src/movement/support_frame.rs`.

`board` and the saddle pin set the velocity to zero, but not `support_run` and
`frame_run`. The pin clears the ground flag, so `reconcile` moves `support_run`
into `frame_run`. A seated body does not land, meet a wall, swim or climb, and
only those end `frame_run`.

**Scenario:** Board a mount from a train at 600 px/s and ride away. A shot or a
dropped item still gets the 600 px/s (`SupportMotion::of`). After a dismount in
the air the body is taken toward 600 px/s until it lands. Not confirmed: that a
shipped room has a mount in reach of a moving train.

**Direction:** Set both fields to zero when a pose hold is claimed. That also
covers the other holders.

**Confirm:** Set `frame_run = 600`, `board`, step some ticks, dismount in the
air. `frame_run` must be 0 and `vel.x` near 0.

### S75. A route map that was evicted is built inside the tick again

Static only. Confidence 65%.
`crates/ambition_platformer2d_actor/src/body/navigation.rs` (`AwaitedMaps::is_due`,
`RoomNavigation::graph_of`).

A question in `AwaitedMaps` does not expire, but the cache keeps only 32 graphs.
When a body asks again for a graph that was evicted, `is_due` says yes at once,
no order is pending, and `graph_of` builds the graph in the tick. The figures at
`map_ticks` are 0.05 to 1.5 s for a band and 2 to 15 s for a whole room. The
graph is the same on each peer, so this is a stall and not a desync.

**Scenario:** Cross the belt until 33 newer graphs exist, then let a body of the
first band ask again. How often the belt has more than 32 keys is not measured.

**Direction:** Make the question expire by a rollback fact, for example the tick
of its last use, and order the graph again. The rule must not read the cache,
which is not rollback state.

**Confirm:** Ask for a key until it is due, ask for 33 others, and ask for the
first again. That call must build no graph.

### S76. The house rummy player puts the ace over the king

Static only. Confidence 93%. `crates/bevy_rummy_core/src/house.rs` (`cost`).

`near` uses `rank.value()`, where an ace is 14. In `melds.rs` the ace is low
(`low`). So the house keeps an ace with a king, which can not become a run, and
sees no pair in an ace and a two. Its play is legal, but weaker than intended.

**Direction:** Use `melds::low` in `near`.

**Confirm:** With equal loose points, `cost` must be lower for a hand that keeps
an ace and a two of one suit than for a hand with no pair.

### S77. Rain falls through bodies

Static only. Confidence 92%. `crates/ambition_render/src/rendering/rain/cover.rs`
(`add_roof`, `under`), `rain/sheets.rs` (`draw_drops`).

A `Lands::Body` stop has `dry_to` equal to its top. As soon as a drop is under
the top of a head, `under` returns the next stop, which is the ground. So the
drop is drawn on through the body, and the splash that needs a drop under its
stop is never drawn on a head. The plan asks for a splash there
([rain and thunderstorms](engine/rain-and-thunderstorms.md), "Heads").

**Direction:** Give a body a dry part of its own height.

**Confirm:** `under` for a point 10 px below the top of a body must return
`Lands::Body`.

### S78. A thin ledge over a street takes away the puddles of both

Static only. Confidence 90%. `crates/ambition_render/src/rendering/rain/mod.rs`
(`wet_the_ground`).

`Cover::surface` gives the pieces lane by lane. Where a lane has a thin ledge and
the ground more than `LEE` (100 px) under it, the pieces alternate between the
two. A run grows only from the last piece, so each run stays one lane long, and
the filter of 100 px drops all of them.

**Direction:** Join a piece to the open run at its height, not to the last one.

**Confirm:** A cover with ground at 780 and a 400 px ledge at 300 must give runs
of 100 px or more at both heights.

### S79. A landing on still ground stops the kept motion for one tick

Static only. Confidence 85%.
`crates/ambition_platformer2d_core/src/movement/integration.rs` (the support carry).

On the tick of a landing the side sweep has moved the body with `frame_run`. The
carry then takes `lent * dt` off again. That is correct for a landing on the same
train, but a still support has no step of its own, so the body goes back by about
10 px at 600 px/s. `settle` keeps the speed, so the body then skids on.

**Direction:** Take off only what the new support carries. For a still support
that is 0.

**Confirm:** In `a_body_that_leaves_the_train_lands_at_its_speed_and_stops`,
assert that `pos.x` also grows on the landing tick.

### S80. A fast editor edit can report success and not be written

Static only. Confidence 65%: the path is certain and the time window is short.
`tools/ambition_ldtk_tools/ambition_ldtk_tools/dressing.py` (`_fast_apply`).

The edit changes the parse that `_working` returned. The write loop calls
`_working` again. If another program saved the world in between, that call
returns a new parse without the edit, and `stage.take` copies the new file, so
`refuse_a_changed_file` finds no conflict. The tool answers `applied`. This is
older than the range of this review.

**Direction:** Take each world into the stage before the first change, and write
the object that was edited.

**Confirm:** In `test_dressing.py`, let `_layout` also save the world file.
`fast_apply` must refuse.

### S81. Tap jump jumps when the stick goes down, not up

Static only. Confidence 95%. `crates/ambition_input/src/control.rs`
(`read_gameplay_control_frame_with_settings`, `stick_up`).

`stick_up` is `(-axis.y).clamp(0.0, 1.0)`, but `axis` is the device pair, where up is
`+y`. The same function writes `axis_y: -axis.y` for the frame. The comment takes the
sign of the frame and applies it to the device axis.

**Scenario:** A player turns on "Tap jump" and pushes the stick up. Nothing occurs. A
push down is a jump press, and down held is the jump held. No test reads a frame with
`tap_jump` on.

**Direction:** `axis.y.clamp(0.0, 1.0)`, and correct the comment.

**Confirm:** Set `Move` to (0, 1) with `tap_jump: true` and read `pressed(JUMP)`.

### S82. One pull of the trigger is two Burst presses, and Attack is released while it is held

Static only. Confidence 90% on the frame, 65% that a player sees the second press (a
body in its cooldown refuses it). `crates/ambition_input/src/control.rs`
(`verb_buttons` and the overlays after it).

`verb_buttons` writes the device state of each verb. The overlays can only add bits.

- **Burst:** the right trigger is bound to `BURST` (digital, 0.75) and to
  `BURST_ANALOG` (0.55). The analog press comes first, and the digital press comes on a
  later frame. The settings `Trigger` and `Both` are then the same mode.
- **Attack:** hold Attack and Strong attack, then let Attack go. `verb_buttons` writes
  the release, while `attack_held` is still true.

Commit `7e46ba2e24` brought this in: before it, each field had one writer.

**Direction:** JUMP, BURST and ATTACK have a device rule of their own, so that rule
must be the only writer. Leave the three out of `verb_buttons`.

**Confirm:** Three frames with `BURST_ANALOG` 0.0, 0.6, 0.8 and `BURST` pressed on the
third. Count the presses: there must be one.

### S83. A shot that a rewind makes again crosses the round boundary

Static only. Confidence 85% for the registration, 75% for the schedule.
`crates/ambition_platformer2d_shared_tangle/src/lifecycle/round.rs`,
`rollback_registration.rs`.

`RoundScopedEntity` is not registered for rollback; its sibling `SessionScopedEntity`
is (`scope.session`). A shot that ends on a predicted tick and is made again by a
rewind has no round, so the next round does not remove it. Also, the cull runs in
`Update` and the round begins in the simulation. When one frame runs two or more
ticks, a shot of the old round still acts after the boundary, and two peers can
disagree about a hit.

**Reach:** `ambition_versus`, the one game that installs `RoundScopePlugin`.

**Direction:** Register the component as `scope.round`, and run the cull in the
simulation schedule after `settle_versus_round`.

**Confirm:** In `versus_stage.rs`, spawn a round-scoped shot, despawn it, rewind over
that tick and read the component back.

### S84. A held stick repeats in a menu at the wrong speed

Static only. Confidence 95% on the arithmetic. `crates/ambition_input/src/menu.rs`
(`centiseconds`), `crates/ambition_platformer2d_runtime/src/input.rs`
(`populate_seat_menu_frames`).

One step of 1/60 s is cut to 1 hundredth, so a delay of 0.32 s is 0.53 s and an
interval of 0.12 s is 0.20 s. The system also runs one time for each drawn frame with
the length of a simulation step, so the speed changes with the frame rate.

**Direction:** Hold the two times as `f32` seconds and read
`PresentationTime::wall_dt`. ⛔ Do both. With the correct clock and the cut, a screen
of more than 100 frames per second never repeats.

**Confirm:** Step 40 times with `dt = 1/60` and find the frame of the first repeat.

### S85. The clear screen area is cut on the wrong side

Static only. Confidence 90% that the code and its contract disagree, 60% that a player
sees it. `crates/ambition_platformer2d_shared_tangle/src/gameplay_presentation/resolve.rs`
(`carve_one`).

The contract says "whichever single side costs the least area". The code takes the
side with the shortest distance. On a wide touch screen a stick in the corner, 200 px
wide and 150 px high, takes 150 px off the whole bottom and not 200 px off the left.

**Direction:** Weigh each side by its distance times the extent of the other axis, and
pass over a side that breaks the floor when another side does not.

**Confirm:** A region of 1536 x 777 with that stick must be cut on the left.

### S86. The purse shows a false loss when the view changes body

Static only. Confidence 90%. `crates/ambition_render/src/hud.rs` (`update_player_hud`,
`purse_losses`).

The map is keyed by the label, and the facts of the HUD do not say which body they
are of. Possess a body with no wallet while you have $70: the label shows `$0  -70`.

**Direction:** Keep `(body, balance)`, and start with no loss when the body changes.

**Confirm:** Change the facts from 70 to 0 with another body: the text must be `$0`.

### S87. Dead bodies count as watchers in the `watch` conditions

Static only. Confidence 85% on the code, 45% that a player meets it now.
`crates/ambition_platformer2d_actor/src/body/watch.rs` (`bodies_of`, `unobserved`).

`alert_in_room` leaves out bodies with no health. `watch.unobserved`, `watch.sees`
and `watch.alert` do not, so a dead guard that faces the player still sees them.

**Direction:** Put the health test in `body_sees_a_player` and remove it from
`alert_in_room`: one rule in one place.

**Confirm:** Set the health of the watcher to 0 and ask `watch.unobserved`.

### S88. A squash in one live room is also drawn in a copy of that room

Static only. Confidence 85%. `crates/ambition_sim_view/src/squash_view.rs`
(`by_feature`), `crates/ambition_render/src/rendering/squash_visuals.rs`,
`launched.rs`.

The join uses the authored id alone. Two live copies of one room have the same ids, so
both bodies are drawn flat, or both spin. The other joins in `rendering/` use the id
and the room. **Reach:** hosted play with two copies of a room.

**Direction:** Key by `(id, LiveRoomInstance)`.

**Confirm:** Two rooms, one id: squash one. The scale of the other must stay 1.

### S89. Star contact throws along the screen, not along the side of the victim

Static only. Confidence 85% on the code. No shipped room of Sanic or Mary-O with
turned gravity was found. `crates/ambition_combat/src/empowerment.rs`
(`apply_contact_harm`).

`dir` comes from world X, and `knockback_velocity` reads it in the frame of the
victim. On a wall under sideways gravity the victim can fly into the striker.

**Direction:** Write `dir: 0.0`: `knockback_velocity` then takes the side from
`source_pos`.

**Confirm:** Gravity (1, 0), the victim 20 px up its own side: the launch must point
away.

### S90. The live art reload loses the images of the first of two changes

Static only. Confidence 85%. Development builds only.
`crates/ambition_platformer2d/src/content/sprite_reload.rs`
(`take_what_the_watch_found`).

A changed table waits for the end of the session. A second change adds its manifests
to `watch.staged`, but it replaces `watch.images`. Each look lists only what changed
since the look before it, so the images of the first change are never loaded again.
A refused table also clears them.

**Direction:** Extend `watch.images`, and do not clear it when a table is refused.

**Confirm:** Two looks with one changed icon each, then one publication: both icons
must be in the reload.

### S91. A scene, a switch and a dialogue ask their conditions of the whole world

Static only. Confidence 95% on the code, 40% that a player meets it now.
`crates/ambition_cutscene_playback/src/lib.rs` (`trigger_cutscenes_on_conditions`,
`answer_cutscene_wait`), `authored_switch_commands.rs`, `authored_room_commands.rs`,
`crates/ambition_conversation/src/dialog/authored_conditions.rs`.

`boss.cleared`, `boss.encounter_won`, `breakable.broken` and `fire.is_lit` have a form for
one room, which `ConditionCatalog::ask_in` selects. Only `gated_lock_walls.rs` calls it.
The others know their room and do not give it. With two live copies of a room,
`breakable.broken` takes the first body with that id, so a scene in one copy can read the
door of the other. In the trigger, `if !opens { break; }` also uses one answer for all
rooms of a script.

**Direction:** Let one `ask` take `Option<LiveRoomInstance>`, so that each caller must
say. In the trigger, change `break` to `continue`.

**Confirm:** Two live copies of the barn room: break the door in one and read the answer of
the scene in the other.

## Leads

Weak points that were not traced to the end.

- 55%: Writers of velocity outside the movement kernel do not know `frame_run`: a
  move's `Impulse`, `SetVelocityPort`, `LaunchToucherPort` and the rebound pad. In
  the air over a train they write a velocity that is not relative to the train.
- 50%: `follow_the_hosts_day` (`ambition_hosted_world`) compares days for
  inequality. A guest that is a little ahead at midnight can change between two
  days for about 1 s.
- 40%: A body in hitlag in the air over a train is not carried.
- 40%: `swim_stroke` is not called for the `Fighter` arm of `brain_tick.rs`.
- 30%: `scripts/package/package_asset_guard.py` protects only the pages that files
  or folders named `sheets` load. A sheet projectile, slash or shrine whose target
  gets a parts table could lose its page on Android.
- 30%: `InRain` (`npc_lives/schedule.rs`) has no check of the climate name, and
  hours that go past midnight never match.
- 20%: If one of several `route-maps` threads panics in a build, `take_built` can
  wait for ever.
- 60%: `tileset add-layer` rounds the tile count of a room down and `tileset paint`
  expects it rounded up, so `paint` refuses a room that is not a multiple of the tile
  size. It has effect only for tiles larger than 16 px; no map has such a layer now.
- 45%: `draw_sprite_effects` (`ambition_sprite_fx`) does not keep `flip_y` or the
  colour of the sprite. Its sibling `draw_following_sprite_effects` does. No shipping
  code uses the first one now.
- 30%: A held room crossing that starts while a door fade still lifts copies the
  picture without the cover, so the black goes away at once.
- 50%: `VisualRoots::of` (`posed_hand.rs`) scans every drawn body 3 to 5 times for each held
  or worn item on each frame. One index for each frame would do.
- 50%: The title screen writes `Node.left` of four layers on each frame, so the UI layout
  runs on each frame. A `UiTransform` does not start a layout.
- 40%: A breakable whose picture is absent stops the launch with a panic
  (`world_preparation.rs`). ADR 0040 wants a warning for one bad object.
- 45%: `actor.playing_move` is true for a driven body in any live room.
- 35%: `PortalCameraContinuityHostView` is one resource for all views; with two local views
  the last writer wins.
