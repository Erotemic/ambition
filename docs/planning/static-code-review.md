# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S111, S113, S114, S116 and S117 are settled.

**Read:** each code change up to `7242e2fb1f` (2026-12-27), and 590 files that ship and that no review had opened
([coverage](review-coverage.md)); S124 to S129 are from those. The last part, from `3dbfde9960`, was about 2,100 added
lines and the data of the Voyage of the Beagle: its quest, scenes, talk, fights, moves and rooms. No fault was found in
the voyage, the settled findings S113, S114 and S117, the counters in the 3D view, the map tools or the profile tour.
**Not read:** the submodules (only the maps' data was looked at), the art, and the people, encounters and shops of the
Business dimension.

| ID | Severity | Finding | Confidence |
| --- | --- | --- | --- |
| S112 | medium | After a scroll, a row of the grid menu covers its own ◀ and ▶ | 93% |
| S115 | medium, two players | Kitchen Arena: The Pull fills itself in a few ticks | 90% |
| S118 | low | After a resize with the menu open, the description text flickers | 85% |
| S119 | low | Kitchen Arena: cooks keep a pose after a practice or a surrender | 80% |
| S120 | low | Kitchen Arena: the "random" round that Quison leaves out is always the same | 95% |
| S121 | low | "Two taps to quit" can take one tap after the pause list scrolls | 70% |
| S122 | low | The Siding line's locomotive does not whistle when it leaves Halfway Siding | 93% |
| S123 | low | While a door is open, each prop of the room is looked up by name on each frame | 95% that it does; the cost was not measured |
| S124 | medium | A walking pickup falls through one-way platforms, and walks on bricks that are gone | 90% |
| S125 | medium, touch | A slow finger drag does not scroll a menu | 93% |
| S126 | low | A Switch pad shows Xbox names for its shoulder buttons | 90% |
| S127 | low, authors | A cell rule that starts with a non-ASCII letter panics | 97% |
| S128 | low, developer record | The trace recorder counts its events again after a rewind | 88% |
| S129 | low, developer setting | A portal seen in a portal disappears in the 3D card view | 85% |

### S112. After a scroll, a row of the grid menu covers its own ◀ and ▶

**Where:** `BevyUiMenuPageBodies::update` (`crates/ambition_menu/src/render/bevy_ui/body.rs`), `match_page_nodes`
(`render/mod.rs`); the zones are made in `build_system_page_with_quality_prompt` (`game/ambition_app/src/menu/model.rs`).

A value row is one `OptionToggle` control and then two `OptionChoice` controls on its left and right ends. All of them have
the same `ZIndex`, so the later child is on top. Since `1da08b8998` the tree is kept and nodes are matched by index. A node of
the same kind keeps its place among the children. A node of another kind is despawned, and the new one goes to the END. When
a list mixes value rows (three nodes) and toggles (one node), a scroll by one row moves the indexes, and a new row can come after its
own zones. Nothing puts the children in order again.

**Seen:** ◀ or ▶ is missing. A click there hits the row, which steps the value UP, also where ◀ must be. In a model of the row
lists this occurs in about half of the scroll positions of Controls and in nearly all of Video. The keyboard is not affected.

**Test:** in `bevy_ui/tests.rs`, update `[row A, L, R, row B (toggle), row C, L, R]` to `[row B, row C, L, R]`. Each `OptionChoice` must
come after the row with the same `rect.y` in the `Children` of the body.
**Fix:** after the loop, put the children in the order of the model when it changed.

### S115. Kitchen Arena: The Pull fills itself in a few ticks with two cooks

**Where:** `fn pull` and `fn service` (`game/ambition_content/rhai/kitchen_arena.rhai`).

`carrying` and `want` belong to the contest and not to a cook, and the loop runs over each driven body. With one cook at each post, one takes the
noodle and the other delivers it in the same tick or the next, so `count` goes up each tick or two. All ten points come in 7 to 14 ticks. In
The Service one cook takes a bowl at the stove and another at the judge's seat serves it at once. The bowl and the skein are also drawn over the last
cook in the list.

**Test:** the `the_kitchen_arena` harness with a cook at each post and `arena_try_6`. `points` must not be 10 after 14 ticks.
**Fix:** keep the id of the cook who carries. Only that body delivers, slips and holds.

### S118. After a resize with the menu open, the description text flickers

**Where:** `apply_dynamic_text` and `MenuTextFit::start` (`crates/ambition_menu/src/render/bevy_ui/text.rs`). `start` is in pixels of the
window at the spawn, and a resize does not write it again. Each time a description gets shorter, the text goes to the old `start` for one frame, and then
`fit_menu_text` repairs it. It goes on until the tree is made again.

**Test:** spawn a `dynamic_text` page at 1280x720, change the target to 1920x1080, wait, set a shorter text, update one time, and compare the size with
the size 12 updates later.
**Fix:** let `fit_menu_text` write `start` when it finds a new largest size.

### S119. Kitchen Arena: cooks keep a pose after a practice or a surrender

**Where:** `kitchen_arena.rhai`. The end of a practice calls `put_away()`, which releases nobody, so the judges of The Service keep the "happy" pose. The
`arena_quit` branch calls `send_home`, which releases `RIVALS[0..4]`: not Quison, who goes on with his cooking loop until the next contest. The fault shows for a
judge only if the sheet has a `happy` row; the art was not looked at.

**Fix:** release all five of `RIVALS` in `put_away()`.

### S120. Kitchen Arena: the "random" round that Quison leaves out is always the same

**Where:** the IDLE branch of `contest` (`kitchen_arena.rhai`). `seed` is in the record of the room, so it is 0 each time the room is built. For Quison
that gives `omit = 3`: The Layers is always left out of the first contest of a visit, and its food, scores and gold are always the same too. The first
contest with each other rival repeats itself in the same way. The [plan](game/kitchen-arena.md) says that the round is random.

**Fix:** mix in something that a rewind keeps, for example the sim tick of the call.

### S121. "Two taps to quit" can take one tap after the pause list scrolls

**Where:** `confirm_armed` (`crates/ambition_menu/src/lib.rs`, `press_pointer`). The first tap arms the PLACE of a row and not its action. The pause list scrolls
since the menu rework, in a window lower than 480 px. Tap Quit to Title, drag the scroll bar by one row, and tap the same place: "Quit to Desktop"
can be there now, and it needs no second tap.

**Fix:** arm the action beside the key, as `same_target` does for the press.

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
  (`system_window_start`). This makes S112 more frequent.
