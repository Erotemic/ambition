# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S121 are settled.

**Read:** each code change up to `cdb3cfcced` (2026-12-27), and 590 files that ship and that no review had opened
([coverage](review-coverage.md)); S124 to S129 are from those. The last part, from `7242e2fb1f`, was about 100 commits:
the ledge rules and the vault, belts, ladders, bodies that lead, conscripts that dig out, the residents' days, offices and seats,
the camera zones of the room editor, station boards, painted parts, and the map tools. No fault was found in the engine
crates of that part, and the older fixes S112, S118 and S121 hold. **Not read:** the submodules (only the maps' data was
looked at), the art, and the people, encounters and shops of the Business dimension.

| ID | Severity | Finding | Confidence |
| --- | --- | --- | --- |
| S122 | low | The Siding line's locomotive does not whistle when it leaves Halfway Siding | 93% |
| S123 | low | While a door is open, each prop of the room is looked up by name on each frame | 95% that it does; the cost was not measured |
| S124 | medium | A walking pickup falls through one-way platforms, and walks on bricks that are gone | 90% |
| S125 | medium, touch | A slow finger drag does not scroll a menu | 93% |
| S126 | low | A Switch pad shows Xbox names for its shoulder buttons | 90% |
| S127 | low, authors | A cell rule that starts with a non-ASCII letter panics | 97% |
| S128 | low, developer record | The trace recorder counts its events again after a rewind | 88% |
| S129 | low, developer setting | A portal seen in a portal disappears in the 3D card view | 85% |
| S130 | medium | The yardmaster of Clinker Flats leaves on the first night and never comes back | 96% |
| S131 | medium | The two Eureka scientists go home once and never return to the lab | 93% |
| S132 | medium | A possessed body that no list names sits, but is drawn standing | 94% |
| S133 | medium, authors | The room editor crashes the game after Save or Discard of a new camera zone | 96% |
| S134 | medium, authors | Three camera zone buttons write zoom 1.0 when the author has not panned | 88% |
| S135 | low | After her research trip, Fia starts each visit from the wrong place | 85% |
| S136 | low | The mayor of Hobford cannot walk while the player sees him | 78% |
| S137 | low | A player who sits down from the front of a chair can face its back | 55% |
| S138 | low | The pages of painted characters stay in memory after the characters are gone | 88% |
| S139 | low, authors | To select a camera zone with a zoom below 1 changes it | 93% |
| S140 | low, authors | No camera zone of `frontier_belt` can be saved from the room editor | 93% |
| S141 | low, developer tool | `profile_tour.py --compare` can give one value the profile of another | 96% |
| S142 | low | Gate sickness does not slow Alice or Bob: they only look ill | 88% |

### S122. The Siding line's locomotive does not whistle when it leaves Halfway Siding

**Where:** `run_the_engines` and `give_off` (`crates/ambition_render/src/rendering/engines.rs`), `FOLDED_BEFORE_S`
(`crates/ambition_platformer2d_world/src/platforms/mod.rs`).

An engine that stands up is no footing, and `run_the_engines` skips it, so it has no beat in `last`. It is folded again
`FOLDED_BEFORE_S` (0.5 s) before it leaves. The whistle is due `WHISTLE_SECONDS` (2.4 s) before. On the first tick after the
fold there is no beat before, so `give_off` gives nothing, and `leaves` is already true. From then on `before.leaves` is true too, so the whistle
never comes. The stop of 8 s is too short to stand up at, so it whistles there. When a rider keeps the engine folded, it whistles at
Halfway Siding too.

**Test:** drive `run_the_engines` over the last 4 s of the stop with `stands_up` set, and count the whistles. One is expected.
**Fix:** for an engine that has another form, put a beat with `leaves: false` in `now` and give off nothing. The whistle then
comes on the tick after the fold. If 0.5 s is too short for it, make `FOLDED_BEFORE_S` longer than the whistle.

### S123. While a door is open, each prop of the room is looked up by name on each frame

**Where:** `open_door_props` (`crates/ambition_render/src/rendering/passage_visuals.rs`).

For each prop picture and each open door, `spec.props.iter().find(..)` compares ids until it finds the prop. The work grows with the square
of the number of props. `frontier_belt` has 671 props and 20 doors that are art, so that is about 225,000 string compares on
each frame of a passage. The next largest room has 98 props, where it does not matter. The loop also runs for a door that is not a prop.

**Test:** time the system in `frontier_belt` with one open door.
**Fix:** go from the door to its props. For each open door, find its zone once, stop if it shows a marker, and collect the ids of the
props that hold its middle. Then compare each picture with that short list.

### S124. A walking pickup falls through one-way platforms, and walks on bricks that are gone

**Where:** `move_axis` and `step_item_motion` (`crates/ambition_world_items/src/item_motion.rs`).

`move_axis` stops only on `BlockKind::Solid`, and `step_item_motion` reads the room's authored `RoomGeometry` and not the
composed world. So a one-way platform does not hold a wand or a bouncer, a broken brick still holds it or turns it (a break
is only in the overlay), and a moving platform does not carry it.

**Seen:** in Mary-O 1-2 the `?` block at (4832, 128) is above a one-way platform at (4832, 416). The wand walks off the
block and falls through the platform to the floor at 608.

**Test:** put a walker above a one-way block and step 2 s: it must stop on the top. Put a walker on a block that the overlay
removed: it must fall.
**Fix:** read the composed world, as `pickup_toss.rs` does (`ComposedRooms::solids`), and ask
`collision_semantics::{is_full_collision_surface, is_support_surface}` in place of the kind. A one-way holds only a pickup
that falls and that was above its top before the step.

### S125. A slow finger drag does not scroll a menu

**Where:** `DragScrollState::update` (`crates/ambition_ui_nav/src/drag.rs`), called with a dead zone of 3 px by
`crates/ambition_touch_input/src/menu_bridge.rs`.

The dead zone is compared with the move of ONE frame, and `last_pos` is written on each frame, so small moves are lost and
do not add up. At 60 frames per second a drag slower than 180 px/s scrolls nothing. At 120 the limit is 360 px/s. The
comment on the function promises the opposite. It affects the dialogue, the gate terminal and the kaleidoscope menu.

**Test:** 100 updates of -2 px with 30 px per step: the steps must add up to about -6. Now they add up to 0.
**Fix:** compare the dead zone with the distance from the start of the gesture. When it is passed one time, add each move.

### S126. A Switch pad shows Xbox names for its shoulder buttons

**Where:** `button_label` (`crates/ambition_input/src/glyphs.rs`). The four shoulder arms have a PlayStation name and
a default, so a Switch pad shows LB, RB, LT and RT. `AxisSource::label` has no Switch name either.

**Fix and test:** L, R, ZL and ZR.

### S127. A cell rule that starts with a non-ASCII letter panics

**Where:** `Rule::parse` (`game/ambition_cells/src/rule.rs`), `&token[1..]`. A content author gets a panic and not a message.

**Test:** `Rule::parse("é3/s23").is_err()`. **Fix:** `&token[tag.len_utf8()..]`.

### S128. The trace recorder counts its events again after a rewind

**Where:** `synthesize_events_from_diff` and `update_previous_snapshot` (`crates/ambition_platformer2d_trace/src/detect.rs`),
`push_event` (`crates/ambition_gameplay_trace/src/buffer.rs`).

A frame row has the key `(session, frame)`, and a second pass replaces it. An event has no key and is always added, so each
rewind records its jumps, hits and shots again, and the copies push the old ones out of the ring. `buffer.previous` does not
go back either: the first frame of a replay is compared with the newest frame, so a fast body gives a false `CollisionCorrection`.
With `AMBITION_TRACE_AUTO_DUMP=1` that writes a false teleport dump. Remember this when you read a trace of an online game.

**Test:** record frames 1 to 6 with a body at 600 px/s and a jump on frame 4, then frames 3 to 6 again as a replay. There must be
one `Jump` and no `CollisionCorrection`.
**Fix:** give an event the identity of its frame, and drop the events of a frame and later when it is recorded again. Take the previous
state from the row before the frame. Hold `TeleportAuto` until the frame is confirmed, as the out-of-bounds result is.

### S129. A portal seen in a portal disappears in the 3D card view

**Where:** `sync_captures` (`crates/ambition_render/src/rendering/card_view/portal_windows.rs`) and `nested::sync`
(`ambition_portal2d_presentation`).

`sync_captures` turns off each camera that it replaces, and skips a camera that is off. The root cameras are turned on
again on each frame, and the nested ones are not, so the nested picture is gone from the second frame. `recursion_depth`
is 0 unless the portal inspector changes it, so players do not see this.

**Test:** hold one nested rig for two frames in the card view. **Fix:** set `is_active = true` for each held rig in `nested::sync`.

### S130. The yardmaster of Clinker Flats leaves on the first night and never comes back

**Where:** `ambition_content/worlds/frontier.ldtk`, level `frontier_clinker_yard`, in the map repo; `npc_frontier_yardmaster` in
`game/ambition_content/assets/data/npc_lives.ron`.

His day names `@west_yardmaster_post` and `@west_yardmaster_round`. Map commit `79ef6bb` ("Put clerks behind their counters ...") lost both labels,
and put his `brain_override` back from `walks_to_town` to `stand_still`; its parent `b156d0b` has them. So he goes to the livery at 18:00, and at 7:00
`anchor_room` finds no post, `start_dormant_lives` logs a warning, and he stays there. In view he stands in the yard all night. All entities of
the eight worlds of that commit were compared: nothing else was lost.

**Test:** the `frontier_clinker_yard` line of `dry_dock_and_the_siding_goes_in_at_night` should fail now.
**Fix:** put the two labels and the brain back **in the generator** (`resident("npc_frontier_yardmaster", ..)` in
`generators/frontier/make_specs.py`), and regenerate. The generator has neither, so an edit of the map alone is lost again. The anchors of most days are in the
`.ldtk` files only (80%), so look for the same loss after each regeneration.

### S131. The two Eureka scientists go home once and never return to the lab

**Where:** `eureka_scientist_day` in `npc_lives.ron`; `start_dormant_lives` (`crates/ambition_npc_lives/src/life.rs`).

The day knows where they are from their own fact `at`, which only a finished `go_to` sets. A journey between rooms never finishes that step: in view the plan
stops with `Interrupted(JOURNEY)`, and unseen `send_unseen` writes no fact. At 18:00 they are sent home and `at` is still `lab`. At 8:00 the plan is
"already in the lab", so nobody is sent, on this day and on each later one.

**Test:** after an unseen evening, `npc_science_nikobolt` must come to `eureka_coil_lab` at 8:00.
**Fix:** remove `at`. Observe the place, as the window schedules do: `"at_home": AtPlace("nikobolt_night")`, `"at_lab": AtPlace("coil_lab_floor")`.

### S132. A possessed body that no list names sits, but is drawn standing

**Where:** `pin_activities` (`crates/ambition_npc_lives/src/activity.rs`); the offer is `nearest_seat` (`seating.rs`).

The offer asks the art of the body (`Posture::row_of_art`). The drawing still asks the list `seated_rows` (`Posture::idle`), and with no entry it pins no
row. Possess `npc_valley_knight`, `npc_village_ume` or `npc_frontier_schoolteacher` and press Sit: the prompt changes to Stand, and the body stands beside the
chair. Scout is in the list.

**Test:** `scout_sits_on_a_stool_that_no_list_names` with the form `npc_valley_knight`: `PinnedRow` must be `chair_sit_idle`.
**Fix:** use `row_of_art` when the list has no row, or remove the list (step 5 of [the seat plan](engine/sit-on-any-seat.md)). Do the same in `performance.rs`: such a body
cannot sit in at a piano.

### S133. The room editor crashes the game after Save or Discard of a new camera zone

**Where:** `CameraEdit::discard` and `panel` (`game/ambition_app/src/dev/room_editor/camera.rs`).

"New zone" adds to `draft` and selects the last index. `discard` puts the shorter `saved` list back and does not touch `selected`, and `panel` then reads
`camera.draft[index]`: out of bounds. A good Save also calls `refresh`, which calls `discard`. The map file is written before the crash. The bounds check in
`take` runs before `read_replies`, so it comes too late.

**Test:** add a zone, select it, `discard()`: `selected` must be `None` or in range.
**Fix:** hold the selection by zone id. That also keeps it right when an undo or a reload changes the order. Also check a new zone's id against `saved` and not only `draft`: a zone that was
removed and made again takes the old id, and is saved as an edit of the old one.

### S134. Three camera zone buttons write zoom 1.0 when the author has not panned

**Where:** `Screen { zoom }` in `point` (`room_editor.rs`), used by "Use this zoom", "Hold this view" and "Follow, framed like this" (`camera.rs`).

`zoom` is `camera_look_scale` during a pan and the constant 1.0 otherwise. Without a pan the screen shows the zone's own zoom (1.15 for a zone that states none), so the
button writes a zoom that is not "the zoom that the screen has now". After a pan the value is correct.

**Test:** with no pan, in a zone of zoom 1.5, `editor.screen.zoom` must be 1.5. **Fix:** without a pan, take `zoom_multiplier` from the view's snapshot.

### S135. After her research trip, Fia starts each visit from the wrong place

**Where:** `attach_lives` (`life.rs`), `story_starts_it`; `away_between: ("west_research_left", "west_research_told")` in `npc_lives.ron`.

`story_starts_it` is meant for the one time that the story gives her back, but it is true while the first flag is set, and a story flag stays set. So on each later visit she is
not put at the place of her hour: at 23:00 the player sees her walk to the bed that she should be in. It ends when `npc_fia_touched` replaces her.

**Test:** with both flags and a ledger row, open `frontier_capital_workshop` at 23:00: she must be in bed in the first second.
**Fix:** keep in the ledger that the life is away, and clear that on the first attach after it.

### S136. The mayor of Hobford cannot walk while the player sees him

**Where:** `npc_hobford_widdershins` in `fantasy.ldtk`, level `hobford_lower_meadow`: `brain_override: stand_still`.

[NPC routines](../authoring/npc-routines.md) says that a `stand_still` placement plans and never walks. When a room opens on him, he has that brain, so at the next hour his journey starts and
he stands there until the player leaves. At noon he does not go out to the common.

**Test:** open `hobford_town_office` at 11:00 and run to 12:30: he must have left. This case was not run. **Fix:** `keeps_to_its_tasks`, in the generator too.

### S137. A player who sits down from the front of a chair can face its back

**Where:** `press` and `begin` (`crates/ambition_npc_lives/src/seating.rs`).

For a seat that no list names, `begin` measures the side from the player's feet, which can be 20 px from the seat, and not from the seat. If the chair's `front` mark is
nearer to the seat than the player is, the sign is wrong. The marks could not be read here: if each is more than 20 px from its seat, there is no fault.

**Test:** `front` 12 px to the right, the body 18 px to the right: after the press `facing` is +1. **Fix:** measure from the seat's `contact`.

### S138. The pages of painted characters stay in memory after the characters are gone

**Where:** `draw_painted_slots` (`crates/ambition_render/src/rendering/actors/rigged/painted.rs`), the `Local` map of materials.

Each material in the map holds its two pages, and the map is emptied only above 2,048 entries. So the pages of the locomotives stay after the player leaves the railway, and after a
change to a lower quality. The size was not measured; the plan gives 32.8 MiB for all pages of the four.

**Test:** draw one painted slot, despawn it, drop the test's handles: the page must leave `Assets<Image>`. **Fix:** prune the map as `prune_card_cache` does.

### S139. To select a camera zone with a zoom below 1 changes it

**Where:** `panel` (`camera.rs`), the `DragValue` with `.range(1.0..=16.0)`.

egui puts a value outside the range back in it and reports a change. Eight shipped zones have 0.82 to 0.9. A click on one sets 1.0, and the next Save writes it. The game draws the same, so only the
authored value is lost. **Fix:** `.clamp_existing_to_range(false)`.

### S140. No camera zone of `frontier_belt` can be saved from the room editor

**Where:** `RoomEditor::save` sends the room id; `find_world` (`ldtk/locate.py`) looks for a level of that name.

`frontier_belt` is an area of 14 levels with 17 zones, and `central_hub_complex` one of 3. Save is refused, so nothing is lost but the author's work. Props have the same limit.
**Fix:** let the server find the level from the area and the place, and subtract the level's offset. Until then say so in the panel, and take no edits.

### S141. `profile_tour.py --compare` can give one value the profile of another

**Where:** `run_case` (`scripts/measure/profile_tour.py`): `PROFILES.glob(f"*{name}*")` and `found[-1]`.

A run `...-r2-1` also matches `...-r2-10`, which sorts last. So `--compare NAME=1,10` or `0.5,0.55` shows two values as nearly equal. A run that failed is hidden in the same way.
**Fix:** use the exact directory `desktop-{name}`, with or without its time stamp.

### S142. Gate sickness does not slow Alice or Bob

**Where:** `sicken_gate_travelers` (`game/ambition_content/src/gate_sickness.rs`) grants `TopSpeed` and `GroundAccel` at 0.55 for 60 s.
Only `params_under` (`crates/ambition_platformer2d_core/src/movement/model.rs`) reads those two, and only for a surface-momentum body.

Neither row (`npc_alice.ron`, `npc_bob.ron`) states momentum parameters, so `motion_model_spec` gives each an axis-swept body. They get the
pale look and walk at full speed. No other reader of the two attributes was found. Found in the architecture review; read, not run.
**Test:** send an axis-swept body with a row in `gate_sickness` out of a gate and measure its run speed in the next second.
**Fix:** let the two attributes act on an axis-swept body: step 1 of
[numbers that an effect changes](engine/game-rules-in-scripts.md#5-numbers-that-an-effect-changes-r6).

## Structure

Not faults now. Take one when you work in its file.

- **Room fields that a level can lose** (`crates/ambition_platformer2d_core/src/room_metadata.rs`). `RoomMetadata::is_empty`, `merge` and
  `conflicts` each list the fields by hand, and the lists differ: `merge` leaves out `camera_policy`, `conflicts` leaves out that and
  `view_frame`, and `is_empty` leaves out both and `map_origin`. The camera policy of the second level of an area is lost with no message. No map
  does this now. Take `self` apart with `let Self { .. }` and name every field, so that the compiler finds a field that is left out.
- **Code with no user:** `map_viewpoint_frame`, `visible_cone`, `copy_roll`, `between_for_convention`, `copy_transform_for_convention` and
  `view_point` (`ambition_portal2d/src/view.rs`; only its tests), `next_tab`, `previous_tab` and `set_tab` (`ambition_inventory_ui/src/model.rs`,
  behind an `allow(dead_code)`), `simulation_pass_is_authoritative`, and the shaders `hylbert_haunted_field`, `gram_reaper_fx` and
  `spectral_perturbation_fx` ("NOT YET WIRED").
- **One thing written more than one time:** `WorldItemArtManifest` and `HeldItemArtManifest`; the `MatchInstance` codec (4 times);
  `apply_deadzone` (2); the overlay quad of `deep_dream`, `fsm_sauce` and `optical_camouflage`.
- **Work done two times:** `AabbExt::strict_intersects` does a full separating-axis test and then asks parry the same question.

## Weak points, not findings

- **50%, low:** `PlayerLight` for the lantern is one resource. With two live rooms, a player near Cricket lights the other player's room.
- **45%, low:** `PortalDisorientIndicator` follows only the primary body when two players share a screen.
- **30%:** `SongLoad::advance` (`ambition_rhythm/src/loading.rs`) takes the `AudioSource` out of the shared `Assets`. If the music director holds the
  same file, one of them can lose it.
- **20%:** a power field with `beat_seconds` of 0 gives NaN in `lay_out`. It was not checked if the schema refuses 0.

- **55%, only a picture:** a wait at the first station can move the clock to less than 3.7 s before the train leaves (`rejoin_timetable`). A
  locomotive that stands then folds while it already travels, and is no footing for up to 3 s.
- **30%, no room does it yet:** `world.change_train` with `rest` makes a car solid again also when a body is in its box. The shipped
  cars that stand up are one-way, so they are safe. Breakables already have the rule for this
  (`SolidReturn`, `crates/ambition_breakables/src/returning.rs`).

- **35%:** `boss.at_rest`, `boss.past_first_phase` and `boss.engaged`
  (`ambition_boss_encounter/src/conditions.rs`) have no per-room form, so a wall in one live copy of an
  arena follows the fight in another copy.
- **30%:** `ask_door_lock_conditions` (`rooms/door_lock.rs`) asks with `room: None` and keeps one
  answer for all live copies of a room.
- **25%:** a body that skids off a fast train and steps on the next car before it slows can move at
  up to twice the train's speed for a moment (`support_frame::settle`).
- **25%:** a revived boss counts its summons from zero again. If a minion of the ended fight is still
  there, two minions have one name, and the picture is kept by name.
- **35%, needs two games in one session:** `sync_grown_form`, `the_sky_has_a_top` and the level clock of
  Mary-O select each player, also one in a room of another game.
- **30%:** `deforming_segment_cast` can end after 256 steps with no hit, on a fast slide along a bending
  chain. The next tick then finds the overlap.
- **55%, low:** the cursor of the pause menu can be out of sight after a resize or the first touch, and Confirm then acts on a row that
  is not shown (`PauseWindow`, `drive_shell_pause_menu`).
- **70% that it is so, perhaps intended:** in split screen, an outside (`PictureCover`) opens for each view when any player goes in.
- **45%:** health bars, speech bubbles and labels of an actor in a closed car do not ask for `BehindCover`, so they can show through its side.
- **25% that it is reached:** the flags of the Kitchen Arena belong to the world, so two live copies of the room can start and stop each other's contests.
- **20%:** `lower_parry_answers` writes to the attacker with a deferred command. If the attacker is despawned in the same tick, the command can panic.
- **Not a fault, but against the [menu rules](engine/flat-menu-polish.md):** the System list of the inventory still re-centres on each move
  (`system_window_start`).

From `7242e2fb1f..cdb3cfcced`:

- **85% wrong code, 30% reached:** the beam of a lit item (`ITEM_BEAM`, `item_visuals.rs`) is on the +x side. For a holder with no hand in its art who faces left, the picture is
  mirrored and not turned, so the beam goes behind them.
- **90% wrong code, 25% reached:** `holding_row` answers `item_talk` for each row that starts with `talk_`, also `talk_crouch`, so a crouched talker with an item is drawn standing.
- **90% wrong code, no data yet:** `Published::over` (`look.rs`) does not move the page of a part's mask and drops the look's `paints`. `Published::dressed` does it correctly.
- **55%, authors:** after a good Save the camera draft is the OLD zones until the reload arrives. A drag in that time is then a delta from the old place.
- **45%:** `Phase::Handing.since` of the mayor's hat is in parts of the clock, and the clock is saved once an hour. A load in the middle of it can leave the two face to face for up to a minute.
- **40%:** `Turn::step` hands the hat over when giver and taker are in one ROOM, also from far away.
- **40%:** a body that leads waits only if its brain is `Roam`. A `MeleeBrute` that is sent does not read `look_at` (`roam.rs` is its only reader).
- **35%:** `catch_up` does not ask if a resident is posed or possessed, and can move one to its place of the hour.
- **25%:** the mayor's handing over turns both bodies, also one that a player drives.
