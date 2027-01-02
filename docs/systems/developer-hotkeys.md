# Developer hotkeys

`crates/ambition_platformer2d_host/src/developer_keys.rs` owns the physical
bindings. It maps exact key chords to `DeveloperAction`; consumers
match the semantic action rather than reading function keys independently.
`crates/ambition_platformer2d_shared_tangle/src/developer_hotkeys.rs` defines
the actions and names no key.

## Default bindings

| Chord | Action |
|---|---|
| `F1` | Toggle debug overlay |
| `Shift+F1` | Toggle combat overlay |
| `F2` | Toggle developer slow motion |
| `Shift+F2` | Advance the game's day clock by one hour |
| `F3` | Toggle resource inspector |
| `Shift+F3` | Advance the day clock to the next morning, day, evening or night |
| `F4` | Toggle world inspector |
| `F5` | Toggle overview camera |
| `F6` | Toggle FPS overlay |
| `Shift+F6` | Show controller routes and reset the stick peaks |
| `F7` | Toggle portal gun |
| `F8` | Dump a gameplay trace |
| `Shift+F8` | Dump the portal view cone |
| `F9` | Request bounded GGRS rollback proof |
| `F10` | Quit session to the home route |
| `Shift+F11` | Validate/apply pending LDtk content |
| `F12` | Take saved edits, on or off (off at the start): maps, content, dialogue, tuning and sprites. While it is off the game looks at no source file |
| `F11` | Room editor: select, move and remove the room's cards, props, doors and placements in the game (`dev/room_editor.rs`) |

These bindings are defaults, not an additional gameplay input layer. Add or
change chords in `DeveloperHotkeyBindings::default`; the plugin validates
uniqueness. The player's settings (`controls.developer_keys`) can replace a
chord. If the settings assign one chord twice, the defaults apply. Exact matching prevents a modified chord from also firing its
unmodified counterpart. File-writing diagnostics run outside rollback.

Display mode and portal mapping convention are separate configuration choices;
they have no developer shortcuts.

## Time of day (`Shift+F2`, `Shift+F3`)

The Developer menu page has the same two steps: **Advance 1 Hour** shows the
day and time, and **Advance Time of Day** shows the phase. The clock only goes
forward, as it does for a rest (`world.wait`), so NPC routines, trains, music
and light follow it. The new time is saved with the game. The keys and the
menu do nothing in a game with no day cycle, and are refused while another
machine shares the session.

The key or row writes a `ClockAdvanceRequest` host intent
(`menu/day_time.rs`). The simulation applies it
(`world_facts::apply_clock_advance_requests`), so a rewind keeps the jump.

## Combat view (`Shift+F1`)

The combat preset shows hurt regions, active hitboxes, body collision, guards,
projectile state, and damage labels. The visual implementation is in
`crates/ambition_dev_ui/src/debug_overlay/gizmos.rs`. Use it to inspect actual
combat volumes; for offscreen screenshots, `capture_scene --combat-overlay`
enables the same class of evidence.

## Controller routes and stick axes (`Shift+F6`)

Follow a device to its seat. The seat shows the input context and the
body it drives. The pad numbers are the connection slots. A disconnected
pad can keep its claim. A free pad can take an open seat or recover a
claim. A shared seat keeps the pad it used last.

Start joins an open seat in a running game. On a seat that has joined,
Start opens the pause menu. If a menu owns the input, check the context
on the seat. A remote seat gets its input from a peer.
The display does not change the assignments.

The probe samples the raw Bevy `Gamepad` axes by connected controller and holds
observed peaks. Toggle it to reset peak values; toggle it off to log a readout
under `ambition::gamepad_probe`.

It exists to diagnose hardware that reports a smaller-than-expected stick
range. Smash flick detection applies `AttackGestureTuning::flick_threshold`
*after* input deadzone processing, so a controller may navigate normally yet
never cross the attack threshold. The probe reports the effective threshold
using the active settings rather than requiring an agent to guess a new tuning
constant. See `crates/ambition_dev_ui/src/gamepad_probe.rs` and
`crates/ambition_characters/src/actor/attack_gesture.rs`.

The probe diagnoses input; calibration or control-policy changes belong to the
shared input system, not in a fighter-specific workaround.

## Room editor (`F11`)

Edits the room on screen, in the game, where its art, parallax and draw
order are right. Hover names what is under the pointer; a click selects it,
a drag moves it, Tab steps through everything under the pointer (smallest
first), arrows nudge it (Shift: 16), PgUp/PgDn move a card nearer or deeper,
Delete removes it. Shift selects more, and all of it moves together. These
edits are a draft on the screen until Save writes them as one; Ctrl+Z takes
back a step of the draft, then the room's last save. The panel lists
every object with a filter, hides depth bands (far cards, cards behind the
play plane, props and placements, cards in front) and shows the pointer's
room coordinates. The player is held while it is open; `F5` shows more of
the room.

Each save is one batch of `dress` operations, posted to the Ambition Editor server
(`AMBITION_EDITOR_ADDR`, default `127.0.0.1:8767`; the
game starts it when none answers), which writes it to the object's owner: the
world, the overrides its generator keeps, or a card's Scene Composer recipe.
The game then reloads the world. Without the server it runs
`scripts/regen/dress.sh`, slower. `AMBITION_ROOM_EDITOR=1` opens it at start.
