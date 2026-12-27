# Static code review: open findings

**Status:** open. Delete a finding when it is settled, and delete the page when none is left.

**Method: static only,** except where a finding says that it was run. Nothing was built and
no game was run. **Confirm a finding before you fix it.** The confidence is that the fault is
real. S1 to S111 are settled.

**Read:** each code change from `7f810b7cdd` to `3dbfde9960` (2026-12-26), about 5,200 added lines, without
tests and most data. No fault was found in the engine half (the trains, the action locks, the parry answers, the route
maps, the day clock control, the session resets, the early build of the schedules), the load of the
world behind the load screen, the flat card material or the profiling scripts. **Not read:** the submodules, the art, and
the people, encounters and shops of the Business dimension.

| ID | Severity | Finding | Confidence |
| --- | --- | --- | --- |
| [S112](#s112) | medium | After a scroll, a row of the grid menu covers its own ◀ and ▶ | 93% |
| [S113](#s113) | medium | Far scenery of a wide room can stay invisible | 92% |
| [S114](#s114) | medium | A possessed body goes out of sight in a railway car or a hut | 85% |
| [S115](#s115) | medium, two players | Kitchen Arena: The Pull fills itself in a few ticks | 90% |
| [S116](#s116) | medium, author tool | The scenery tool stops on four rooms, and on every command without `--room` | 100%, run |
| [S117](#s117) | low | A thing drawn before its sheet loads never gets its outside | 90%, 50% that it is seen |
| [S118](#s118) | low | After a resize with the menu open, the description text flickers | 85% |
| [S119](#s119) | low | Kitchen Arena: cooks keep a pose after a practice or a surrender | 80% |
| [S120](#s120) | low | Kitchen Arena: the "random" round that Quison leaves out is always the same | 95% |
| [S121](#s121) | low | "Two taps to quit" can take one tap after the pause list scrolls | 70% |

<a id="s112"></a>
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

<a id="s113"></a>
### S113. Far scenery of a wide room can stay invisible

**Where:** `hide_art_no_view_reaches` (`crates/ambition_render/src/rendering/far_art.rs`): `PlacedArt`, `hidden.retain`.

A far leaf gets `InheritedVisibility::HIDDEN`, and its `Visibility` does not change. If it then gets a child, it is not
`PlacedArt` any more. The next step of 400 px drops it from `hidden` and does not mark its `Visibility` as changed. Bevy's
propagation looks only at changes, so the parent and its new child stay hidden for the life of the room.

- **A certain way:** `realize_plane_scenery` draws each card as children of the card, and the card view does not. Start in `frontier_belt` with
  the perspective renderer, then change to the 2D renderer (Ctrl+F5, or the Renderer panel).
- **A possible way in normal play (30%):** the 2D renderer is the default on Android and Steam Deck. The cards can be judged in a frame before they
  get their children. If this occurs, the severity is high.
- **A third way:** a far car or hut gets its outside (`sync_picture_covers`) after it was hidden, for example when the art waits for a new quality.

**Test:** in the tests of `far_art.rs`: `a_room(50_000.0)`, art at 20,000, update. Spawn a child of it, then look at 19,900. Both must be shown.
**Fix:** when an entity leaves `hidden` for any reason but a despawn, call `set_changed()` on its `Visibility`.

<a id="s114"></a>
### S114. A possessed body goes out of sight in a railway car or a hut

**Where:** `open_covers_for_players` (`crates/ambition_render/src/rendering/covers.rs`).

`players` is `With<PlayerVisual>`, and only a home body has that marker (`ambition_platformer2d_session/src/setup.rs`). A possessed body is
an actor with a `FeatureVisual`. When it goes into a car, no player is inside, so the outside stays closed, and the body is put behind it as a passenger.
Its nameplate goes away too.

**Test:** a closed cover and one actor in its box whose body has `DrivingParticipant`. The opacity must fall, and the actor must not get `BehindCover`.
**Fix:** ask who is driven, as `darkness.rs` does (`With<DrivingParticipant>`, `BodyPoseView`), and leave driven bodies out of the `actors` pass.

<a id="s115"></a>
### S115. Kitchen Arena: The Pull fills itself in a few ticks with two cooks

**Where:** `fn pull` and `fn service` (`game/ambition_content/rhai/kitchen_arena.rhai`).

`carrying` and `want` belong to the contest and not to a cook, and the loop runs over each driven body. With one cook at each post, one takes the
noodle and the other delivers it in the same tick or the next, so `count` goes up each tick or two. All ten points come in 7 to 14 ticks. In
The Service one cook takes a bowl at the stove and another at the judge's seat serves it at once. The bowl and the skein are also drawn over the last
cook in the list.

**Test:** the `the_kitchen_arena` harness with a cook at each post and `arena_try_6`. `points` must not be 10 after 14 ticks.
**Fix:** keep the id of the cook who carries. Only that body delivers, slips and holds.

<a id="s116"></a>
### S116. The scenery tool stops with an `AttributeError`

**Where:** `_excluded` and `resolve` (`tools/ambition_ldtk_tools/ambition_ldtk_tools/scenery.py`), since `83a976a8d7`.

`resolve` gives each of the `extra_recipes` `{"air": air, **source}`. In a world with no `air` the key is there with the value `None`, so
`row.get("air", {}).get("leave", ())` fails. The rooms are `intro_wake_room`, `hobford_western_falls`, `hobford_east_farm` and `math_takagi_saddle`.
`intro_wake_room` is the first row of the table, so `plan`, `check`, `audit`, `ledges` and `apply` without `--room` stop before the first room. `plan --room
intro_wake_room` was run and fails. No wrong file is written.

**Fix:** `(row.get("air") or {}).get("leave", ())`. **Test:** a row with `extra_recipes` and no `air`, in `test_scenery_air.py`.

<a id="s117"></a>
### S117. A thing drawn before its sheet loads never gets its outside

**Where:** `sync_picture_covers` (`covers.rs`). A prop with no loaded sheet has no `Sprite` yet, so `hosts.get(host)` fails and the code
goes on without a push to `waiting`. The host is asked only when it is added, so it never gets an outside: the car or hut is always
open. A usual room change loads the sheets first. A live room that is drawn without that preparation can show the fault.

**Test:** spawn a `PropVisual` of a covered kind with no sprite, update, insert the picture, update. There must be one `PictureCover`.
**Fix:** keep the host in `waiting` while it exists and has no picture.

<a id="s118"></a>
### S118. After a resize with the menu open, the description text flickers

**Where:** `apply_dynamic_text` and `MenuTextFit::start` (`crates/ambition_menu/src/render/bevy_ui/text.rs`). `start` is in pixels of the
window at the spawn, and a resize does not write it again. Each time a description gets shorter, the text goes to the old `start` for one frame, and then
`fit_menu_text` repairs it. It goes on until the tree is made again.

**Test:** spawn a `dynamic_text` page at 1280x720, change the target to 1920x1080, wait, set a shorter text, update one time, and compare the size with
the size 12 updates later.
**Fix:** let `fit_menu_text` write `start` when it finds a new largest size.

<a id="s119"></a>
### S119. Kitchen Arena: cooks keep a pose after a practice or a surrender

**Where:** `kitchen_arena.rhai`. The end of a practice calls `put_away()`, which releases nobody, so the judges of The Service keep the "happy" pose. The
`arena_quit` branch calls `send_home`, which releases `RIVALS[0..4]`: not Quison, who goes on with his cooking loop until the next contest. The fault shows for a
judge only if the sheet has a `happy` row; the art was not looked at.

**Fix:** release all five of `RIVALS` in `put_away()`.

<a id="s120"></a>
### S120. Kitchen Arena: the "random" round that Quison leaves out is always the same

**Where:** the IDLE branch of `contest` (`kitchen_arena.rhai`). `seed` is in the record of the room, so it is 0 each time the room is built. For Quison
that gives `omit = 3`: The Layers is always left out of the first contest of a visit, and its food, scores and gold are always the same too. The first
contest with each other rival repeats itself in the same way. The [plan](game/kitchen-arena.md) says that the round is random.

**Fix:** mix in something that a rewind keeps, for example the sim tick of the call.

<a id="s121"></a>
### S121. "Two taps to quit" can take one tap after the pause list scrolls

**Where:** `confirm_armed` (`crates/ambition_menu/src/lib.rs`, `press_pointer`). The first tap arms the PLACE of a row and not its action. The pause list scrolls
since the menu rework, in a window lower than 480 px. Tap Quit to Title, drag the scroll bar by one row, and tap the same place: "Quit to Desktop"
can be there now, and it needs no second tap.

**Fix:** arm the action beside the key, as `same_target` does for the press.

## Weak points, not findings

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
