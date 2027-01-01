---
status: current
last_verified: 2026-07-18
---

# Input, control authority, prompts, and UI

This page describes the current cross-crate control flow. For durable principles,
read [`../concepts/input-and-game-modes.md`](../concepts/input-and-game-modes.md)
and ADR 0025.

## Runtime flow

1. `ambition_input` maps keyboard/gamepad state into semantic gameplay and menu
   frames. `ambition_touch_input` contributes to the same frames.
2. possession/control relationships choose the controlled subject. Input does
   not assume that the home avatar is always controlled.
3. actor integration builds actor-local control intent.
4. `ambition_characters::action_scheme::derive_action_scheme` derives the action
   scheme from the body's current abilities, moveset, and registered techniques.
   Each reader derives it; no body stores it.
5. the shared slot resolver strips unavailable actions, leaves moveset-owned
   verbs, and reroutes technique slots into keyed edges.
6. movement, interaction, and `MovePlayback` consume the resolved intent.
7. `ambition_sim_view::ControlPrompt` is rebuilt from the same controlled
   subject and action scheme.
8. touch UI, gamepad/dynamic labels, menu adapters, and product UI consume the
   prompt/read model instead of reimplementing capability checks.

## Action slots

The device-shaped slot vocabulary is defined in
`ambition_entity_catalog::action_scheme`. A slot is stable across characters;
its action ID, label, gate, and availability are character/context dependent.
Content techniques may replace a base action on a slot, but must consume the
shared resolver's keyed technique edge rather than intercepting a raw verb.

Each game declares its controls where it registers its experience
(`declare_game_controls`): the verbs it speaks, and any rows it places itself.
A verb a game does not name has no key, pad button, touch button, prompt or
remap row there. Only Smash speaks Special. In Ambition a possessed boss's
signature move is Up and Attack.

A verb is an open name with a button number:
`InputAction::verb("Jump", ControlButton::JUMP)`. The engine's own actions are
movement, pause and menus. The platformer's verbs are in
`ambition_input::verbs`. A game declares a new one in its own crate with a
number from `ControlButton::game`.

A game with no body declares its verbs the same way and reads them with
`VerbReader` (the rhythm game's lanes, `game/ambition_rhythm/src/controls.rs`).
The card table does not: `bevy_cards` has no engine dependency, one of its
buttons has a different meaning at each moment, and it is also played inside
Ambition, whose controls are then in force. It takes only the seat's devices
and the names of the controls from here.

The seat's `ControlFrame` carries the numbered buttons (pressed, held,
released) and no verb, so a new verb changes neither rollback, the peer format
nor a recording. The player brain (`tick_player_brain_from_control`) is where
the platformer's buttons become body intent.

The standard gamepad uses A for Jump, X for Attack, Y for Interact, B for Dash
(the shared Burst slot), LB for Utility, LT for Shield, RB for Blink, and RT for
Projectile. The right stick throws tilts, and aims while Blink or Projectile is
held; a setting changes it to strong attacks. Left stick press does nothing,
right stick press opens the inventory, and View/Select is Reset. The defaults are in
`opinions/ambition_input_opinions/src/defaults.rs`. The run or stance modifier
has no default pad button. If a pad button is bound to it, each press toggles
the modifier. Keyboard and touch modifier controls use hold.
Menus do not change the toggle. Disconnects and binding changes clear it.
Saved control changes and game controls can replace these defaults. Bodies with Dash show Dash for the Burst slot;
bodies that only have Dodge keep that action name.

## The binding table

The engine owns acquisition, contextual routing, participant routing and remapping.
A participant's recipe composes the shared defaults, the game's rows
(`GameControls`) and the player's saved overrides into one effective `BindingTable`
and one acquisition map. Prompts, settings, touch controls and `--explain-bindings`
read that table. Prefer a row in a table to inference or a second policy.

- A context change routes the rows of that context. Physical press history stops a
  held button from acting in an interface that has just opened. When a seat's pad
  changes, a button that the new pad reports as just pressed still makes its edge.
  A rebind with no pad change suppresses the held buttons.
- A conflict in one context replaces a binding. The same control in two contexts is
  intentional. An explicit unbind row removes an inherited binding.
- Digital movement comes from the same directional rows as the press edges.
- Engine crates do not depend on `ambition_input_opinions`, in production or in tests.
- A game states its keys with `ModuleDraft::controls`, or mounts `ambition_standard_game::StandardGame` and gets those of `ambition_input_opinions`.
  A window whose game does neither, and does not say `no_controls()`, is refused.
- A participant with a recipe does not fall back to raw menu actions when its table
  is absent. Raw-map injection is only for explicit fixtures.
- Not built: a player remapping editor for each context, a touch layout editor, and
  names for presets beyond the four that exist.

## Local seats and controllers

Owner: `ambition_input` (`seating.rs`, `local_seats.rs`, `sources.rs`,
`channels.rs`).

- **The pad table is the one answer to "which controller is pad `n`".**
  `LocalDeviceOrder` gives each connected controller a numbered slot, and
  `LocalInputSource::Pad(n)` is slot `n`. A slot keeps its number: a disconnect
  empties the slot and moves no other controller. A controller that comes back
  takes the slot it had (by its entity first, because Bevy keeps the entity of a
  disconnected gamepad, and then by its name and USB identifiers). A new
  controller takes the lowest empty slot.
- **A seat listens to one source.** The frozen `LocalChannelPlan` of a session
  names the source of each channel. Without a plan, `sources::source_for_seat`
  names it from the seat number and the keyboard owner: the keyboard seat is
  the keyboard, and the other seats count their pads from zero. A lobby hand,
  its label and the roster the lobby publishes use this one mapping.
- **`assign_local_seat_devices` projects the source onto the seat's input map**
  and decides nothing else. A seat with no pad gets `NO_PAD`. ⛔ Do not leave a
  seat with no association while pads are connected: leafwing gives such an
  input map the first connected pad, so the seat follows another seat's
  controller.
- **One player with no plan** hears the pad that player uses. The seat follows
  the connected pad that shows input.
- **A frozen session** (`LocalSeatTopology`) keeps the pad table as it was at
  the freeze. A seat hears only the controller that was frozen for it. A
  controller that disconnects leaves its seat with no input, the same controller
  gets the seat back, and a different controller does not get it.
- **Without a frozen session** (a lobby, a menu) the live pad table decides, so
  controllers connect and disconnect freely.

The Smash select screen gives a hand to each source: the keyboard and up to
four pads (`MAX_SELECT_SOURCES`). A hand takes one of the four slots, so four
pads can play with the keyboard in no slot.

Witnesses: `seating::pad_table_tests` and `local_seats::tests` in
`ambition_input` (run with `--features input`),
and `each_pad_drives_its_own_seat` in `ambition_demo_smash_app`
(run with `--features input`).

## The admitted input of a tick

Each seat has one input value for a tick. `AdmittedSeatInput` is the point where
it is complete: after all producers, and before a body interprets it. Recording,
replay, a room rewind and a peer session all use the value at this point.

- Interpretation changes the working table of this tick only. It never writes
  into the next proposal.
- A replay reads the retained value. It does not sample a device or an autopilot
  again. A replay of one room rewrites only the recorded columns of its seats.
- A host event that is not in the input cannot change the simulation. A replay or
  a peer would not see its cause.
- Several samples in one tick keep one whole attack press
  (`ControlFrame::qualified_press`): its strength, its source and its direction.
- `SeatSourceEdges` follows the physical control while an interface owns the
  seat. A control held through a menu or a rebind is not a new press.
- `input_interrupted` tells the simulation that a capture occurred. A neutral
  sample is not a release. A pending charge ends with no shot when its seat is
  interrupted, its driver leaves or its slot changes. A move that has started
  stays on its body.
- A portal or gravity guard acts on the resolved locomotion of the body, not on
  the raw stick. The aim stick keeps its own direction
  (`attack_axis_from_aim_stick`).

## Menus and shell modes

Gameplay control and menu control are separate semantic frames. Shell routing,
pause/home, settings, dialogue, and focused menu verbs may reuse a physical
button, but their authority is selected by explicit mode/focus/scope state.

Current responsibilities:

- `ambition_menu`: renderer-neutral menu/page models.
- `ambition_settings_menu`: settings and system-menu IR.
- `ambition_ui_nav`: list, pointer, focus, and drag navigation helpers.
- `ambition_game_shell`: top-level experience/route/input policy.
- app/render crates: concrete presentation and product-specific menu content.
- dialogue: `ambition_dialog` owns progression, `ambition_sim_view::DialogView`
  publishes raw visible facts, and one provider-selected presenter owns the UI
  tree through `DialogPresentationSet` (ADR 0028).

In an Ambition session, Start opens or closes the unified inventory and
System menu, from gameplay and over any interface: a player can always pause
during a conversation, a cutscene or a terminal (Q184). The keyboard's Start
is Enter, which is also Select: outside the open menu it pauses, and the
opening press confirms nothing underneath; inside the menu it confirms. A
dedicated Start, such as gamepad Start, also closes the menu.

The flat menus (`ambition_menu/src/render/bevy_ui/`) hold still:

- A host changes its live tree. It calls `BevyUiMenuPageBodies::update` first, and spawns
  a tree only when that returns `false`.
- A text starts at the size that the fit settles at. `BevyUiMenuView::surface` gives it.
- `focused` is the cursor, and `selected` is a chosen value. Do not pass a cursor as
  `selected`.
- Rows have one height on each page. Do not size a row from the row count, or a list from
  its longest text. A longer list scrolls with `scroll_into_view`, by one row at its edge.
- The wheel and the scroll bar move the rows and not the cursor.

Menu controls have their own binding tables in
`opinions/ambition_input_opinions/src/defaults.rs`. They do not come from the
gameplay bindings. On a pad (`GAMEPAD_UI`), A confirms, B backs out, the bumpers
turn pages and the D-pad moves. All keyboard presets share `KEYBOARD_SESSION`
and `KEYBOARD_UI`: Enter, numpad Enter and Space confirm, Escape and Backspace
back out, Page Up/Down turn pages and the arrows move. Each preset also has its
own table (`CLASSIC_UI`, `JKL_UI`, `QWER_UI`, `UIPO_UI`). In each preset, the
Jump key confirms and the Blink key backs out. Q and E turn pages, but the QWER
preset confirms with Q. To change a menu control, change its row in these
tables. If you change a gameplay key of a preset, also check its menu table.

A prompt names a control as one `ambition_input::NamedControl`: its word,
its published picture and the control itself, chosen once
(`ActionBindings::named_for`, `confirm_named`, `back_named`). Dialogue boxes,
control prompts, signs and touch buttons read that value, so the word and the
picture cannot name different controls. Every drawn picture carries a
`GlyphPress` (`ambition_render::control_glyphs`): while its control is held
the picture sinks, shrinks and darkens, and it springs back on release. A
keyboard key or pad button presses it from the device; a touch button
presses its own picture.

Back opens the menu only when gameplay owns input or no interface claims it.
A gate, dialogue, or cutscene keeps its own Back policy. A dialogue that
forbids cancel ignores Back. Back inside the menu returns from a System page
before it closes the menu. A Back control shared with gameplay, such as the
default pad's Dash button, retains its gameplay action when no interface is
open.

The open menu captures input above in-session interfaces and below developer
and launcher interfaces. A gate terminal suspends its panel and pointer
input while its participant's menu is open. Its model and simulation state
remain intact. Menu pause restores Playing, Dialogue, or Cutscene after the
last local menu closes. A local menu does not stop a remote shared timeline.

### What each control means

| Control | Play | Session interface (a gate) | Pause menu | Launcher |
|---|---|---|---|---|
| Enter, numpad Enter | Pause | Confirm | Confirm | Confirm |
| Escape | Pause | Pause | Back | Back |
| Gamepad Start, touch Menu | Pause | Pause | Resume | Shell menu |
| Gamepad South | Game action | Confirm | Confirm | Confirm |
| Gamepad East | Game action | Back | Back | Back |
| Backspace, Android Back | None | Back | Back | Back |
| Delete, Select | Reset (development) | None | None | None |
| Home | Return to the party leader | None | None | None |
| I, M | Inventory, map | Inventory, map | Inventory, map | None |

- Back at the first page closes the menu. A pause interrupts a gate terminal and does
  not destroy it.
- A consumer reads the resolved intent, not the key. It does not take a pause from Back
  or Reset.
- One press does not also act in the new context.
- A game with no map or inventory page does not open another page for I or M.

## Map

The Cube and Grid open the map on the group that contains the menu owner's
current room. The map selects the room and shows it with nearby rooms.
Zoom out to see more of the group. Fit shows the full group.
If there is no current room on the map, the map opens at Dimensions.
Dimensions includes the sandbox. Select a dimension or group to open it.
Use the D-pad or the direction keys to select a room. Press the opposite
direction to return to the previous room. Move the left stick for a free
pointer. Gold marks the current room. Blue marks the selection.

Press Confirm to open the room card. For rooms that overlap, first select a
room from the list. Press Confirm again to travel. Select Look inside to
see the room map. If travel is unavailable, the card gives the reason and
selects Look inside. Back closes the card or returns to the parent level.
Back at Dimensions closes the menu.

Use the triggers or the minus and equal keys to zoom. Use Y or Home to
return to your room. X or Tab opens Places. The list shows favourites,
the last six other rooms, and groups of rooms. Use Up and Down to move.
Use Right to open a group and Left to close it. Hold X or press F2 to
change the star on the selected room. The settings keep the stars.
Press / or select the Places title to search. Type part of a room name.
Backspace deletes a letter. Escape leaves the search.

Move the mouse to show the tools. Drag to pan. Use the wheel or vertical
touchpad scroll to zoom. Horizontal touchpad scroll pans the map.
On a touch screen, spread two fingers to zoom in or pinch them together
to zoom out. Move both fingers together to pan.

Each visited room on the map is a small drawing of its own terrain: ground,
ledges, water and large scenery (`menu/map_page/chart.rs`). The drawing comes
from the room data. Do not put icons of places on
the map of a dimension: it shows space. The page of the dimensions has the
emblems. `map_art` on a row of `worlds.ron` names two pictures of a dimension:
the emblem for its card, and the land, a quiet landscape behind its rooms. The
`map_dimensions` target of the sprite renderer draws them. `tint` on a row of
`area_cards.ron` is the colour of the rooms of that area; an area with none has
a colour made from its name. A room that the player has not visited keeps a
plain tile.

A page that opens something over its contents calls `MenuPageModel::cover`
first. Each node after the cover is in front of each node before it, with its
text. Do not use a layer for this: a layer orders panels and pictures only, and
a label is in front of each layer. One function in each renderer gives the
order of a node: `node_depth` in the cube, `node_order` in the flat menu.

A game supplies room data to `ambition_platformer2d::menu::map::browser::MapAtlas`.
The LDtk adapter supplies room bounds, world IDs, doors, and pins.
Levels with the same active area form one room. Each level keeps its own
rectangle. Select any of these rectangles to open the same room.
A game can set world titles and room group paths in `MapHierarchy`. Each path
can contain any number of groups inside the room's world. `MapBrowser` supplies
the viewport, selection, and actions for one menu. `MapAccess` supplies visits,
the current room, and permissions. The view uses fractions of the viewport.
A renderer uses these fractions and the entry IDs to draw and select the
same rooms. For pinch input, give `MapBrowser::pinch_viewport` the old and new
midpoints in viewport fractions and the ratio of the new span to the old span.

Ambition offers Fast Travel on the room card and the room detail page in development builds with
a local timeline. The host sends a `RoomTravelRequested` intent for the menu
owner's body. The simulation checks the body and room, then sends the intent to
the room transition loader. When the map names a template, the room source
supplies a playable address. Travel arrives at that room's spawn point, with
the exits the source gives the address.

## Touch

`ambition_touch_input` owns the touch HUD lifecycle and folds virtual controls
into the same semantic frames. Button visibility/labels come from
`ControlPrompt`; unavailable actions are masked before they reach simulation.
Touch exclusion zones keep menu drag gestures from becoming gameplay input.

The buttons keep their current action words beside the same published control
pictures used by dialogue and signs. The primary seat's bindings and saved
control changes select each picture. Keyboard and mouse use keycaps. Touch uses
the last active gamepad style for that seat, or Xbox-style pictures before a pad
is used. A keyboard-only seat uses its gamepad binding recipe for these touch
pictures. This reference does not change input ownership. A missing or loading
picture shows the control's text label instead. Menu confirmation and Back use
their menu bindings, rather than the gameplay action in the same touch position.

## Clock contract

There is one body simulation path. Human precision during bullet-time is
represented by `InputState::control_dt` supplied by the input side. Brains leave
that affordance at simulation time. Do not rebuild the retired split between a
player-control phase and a separate player-simulation phase.

## Validation

```bash
./run_tests.sh -p ambition_input
./run_tests.sh -p ambition_touch_input
./run_tests.sh -p ambition_ui_nav
./run_tests.sh -k action_scheme
./run_tests.sh -k control_prompt
./run_tests.sh -k temporary_control
```
