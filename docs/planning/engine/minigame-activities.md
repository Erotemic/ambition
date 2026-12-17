# Minigame activities: seats, views, input and online play

**State:** PROPOSED (2026-12-17). Not selected. No queue row yet.

This document owns the design of a minigame that players enter from the
world or from a launcher route: alone, with a second player on the same
screen, or with friends online. Poker (`crates/bevy_poker`,
`game/ambition_poker`) is the first customer. The document also lists the
engine pieces that the minigame must use or extract, so that the next
minigame costs less than the first.

## Scope

In scope:

- An activity that one or more participants enter: how a seat is taken,
  who controls it, and what happens to the world while they play.
- Input and button prompts for each seat.
- Presentation for each viewer, in a full screen or in one split-screen
  view.
- Hidden information: what each player, each screen and each network peer
  may know.
- Online play in the hosted world, and what a rollback (GGRS) session can
  offer.
- Results that change the world (flags, chips, a wallet).
- Reusable pieces to extract from Ambition crates into small engine crates.

Out of scope:

- Poker rules. `crates/bevy_poker_core` owns them.
- Network transport. [`netcode.md`](netcode.md) and
  [`hosted-world-networking-experiment.md`](hosted-world-networking-experiment.md)
  own it.
- General split-screen layout.
  [`multiplayer-and-multiview.md`](multiplayer-and-multiview.md) owns it.

## Product intent

The maintainer gave this direction on 2026-12-17:

- Players who adventure together online must be able to play a minigame
  together. A minigame is part of the shared world, not a single-player
  side room.
- A button prompt shows the game's glyph icon for the control on that
  player's controller type. It does not show text such as "pad A".
- Find what is reusable and refactor toward it. The long-term health of the
  game is more important than the speed of one feature.

The Ambition product rules in [`../game/multiplayer.md`](../game/multiplayer.md)
also apply. Dialogue shows only in the talker's view. Each local player has
an independent menu. The online pause rule is not decided.

## Current state

### Poker as built

| Concern | Now | Where |
|---|---|---|
| Players | One human seat (`hero: Option<Seat>`). A command names no seat. | `PokerSession`, `PokerCommand` in `crates/bevy_poker/src/session.rs` |
| State | One resource holds the full table: the deck and every hole card. | `PokerSession` |
| Input | Reads the keyboard and every gamepad directly. A host can turn this off with `PokerInputDefaults`. | `crates/bevy_poker/src/input.rs` |
| Prompts | Text strings such as "F · pad B". They are wrong on PlayStation and Switch pads. | `crates/bevy_poker/src/ui.rs` |
| Views | One fixed 1920 by 1080 canvas, one 2D camera (and one 3D camera in depth), one render layer, full screen. | `crates/bevy_poker/src/layout.rs`, `crates/bevy_poker/src/scene.rs` |
| What the viewer saw | One `TableView`. | `crates/bevy_poker/src/view.rs` |
| In the world | `hold_the_world` sets `GameMode::Cutscene`, which stops the world for every player. `claim_input` claims every participant above the pause menu, so a seated player cannot pause. | `game/ambition_poker/src/in_world.rs` |
| Results | Flags, written from `Update`. Not a confirmed world operation. | `game/ambition_poker/src/in_world.rs` |
| Deal seed | `session_seed` uses the wall clock when no seed is set. | `game/ambition_poker/src/tables.rs` |

The rules core is ready for hidden information. `Observation::of` gives one
seat's view of the table, and `PokerEvent::visible_to` hides the hole cards
that a viewer may not see. Nothing in the presentation or in Ambition uses
them for more than one viewer yet.

### Engine pieces a minigame can use

| Concern | Piece | Status for a minigame |
|---|---|---|
| A player's activity | A per-seat `ContextClaim`, resolved into `SeatInputContexts` (`crates/ambition_input/src/participant.rs`). Dialogue, room cutscenes and the gate terminal use it. | Use it. Do not use a `GameMode`. |
| A sim-owned activity | The gate terminal: the simulation records which body uses which terminal (`GateNetworkState`), and a press enters the simulation as a `GateTerminalIntent` through the `HostIntentLedger` (`game/ambition_content/src/gate_terminal.rs`). | The template for "this body sits at this table". |
| Seats for a route | `declare_route_seating` with a `RouteSeating` (`crates/ambition_game_shell/src/route_seating.rs`). | Use it for the launcher route. |
| Per-seat menu input | `SeatMenuFrames` (`crates/ambition_input/src/menu.rs`). | Use it in the glue. |
| Prompts | `glyph_for` names the control for a seat's device. `GamepadStyle` (Xbox, PlayStation, Switch, generic) comes from the pad's vendor id. `SeatActiveDevices` gives each seat's device. `PhysicalControl::glyph_path` and `ControlGlyphImages` give the icon image. The icons are drawn by `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/icons/input_glyphs/`. | Use them in the glue. The touch overlay already does this (`crates/ambition_touch_input/src/bevy_plugin.rs`). |
| A player's screen area | `ParticipantSurface` maps an `InputOwner` to that player's view rectangle (`crates/ambition_render/src/ui_surface.rs`). Cameras bind to a view with `PresentsView`. | Use them in the glue. |
| Online authority | The hosted world: the host simulates; a guest sends `GuestInput` for its `GuestSeat` (`crates/ambition_hosted_world`). Ambition selected it (ADR 0036). | The base for online play. |
| Rollback state | `RollbackRegistrar`; the determinism rules of ADR 0023. | Only for state that every peer may know. |
| Pause | `MenuPauseHold` is the session-wide adapter. `NetworkMenuPause` asks the host, which needs every guest to agree. | A minigame must not add a third pause. |

Most of these pieces live in crates that depend on the platformer core.
`bevy_poker` must not depend on Ambition, so today only the Ambition glue
can use them. Design D9 names the pieces to extract.

## Design

### D1. An activity is a claim on one seat, not a game mode

Sitting at a table is an activity of one participant. It must not stop the
world for the others.

- The simulation records which body sits at which seat of which table, as
  `GateNetworkState` records terminals. To sit down or stand up is an intent
  that enters the simulation on a stamped tick. In a peer session, it
  travels with the seat's input.
- While a participant sits, a `ContextClaim` takes that participant's input
  only. Its priority is below the pause menu, so a seated player can open
  the menu. The claim is not for every participant.
- The world keeps running. The seated body stays in the world, in a seated
  pose, and other players see it. Q199 decides what can happen to that
  body.
- Remove `hold_the_world`. The world stops for a seated player only under
  the existing pause rules.

### D2. The minigame plugin names seats, not players

`bevy_poker` must stay free of Ambition types. It sees seats and an opaque
host key, never a participant.

- A session has a set of human seats, not one hero. Bots fill the other
  seats.
- `PokerCommand::Act` names the seat that acts. The plugin refuses an action
  from a seat that is not to act.
- The host maps its participants to seats. Ambition maps a local
  participant or a hosted guest. A standalone app maps the keyboard to one
  seat.

### D3. One presentation for each viewer

A viewer is a seated player or a spectator. Each viewer has a screen area, a
render layer, a camera order and a seat (or none).

- Each viewer has its own `TableView`, built only from the events visible to
  its seat (`PokerEvent::visible_to`).
- Each viewer has its own scene entities on its own render layer, and its
  own camera with a viewport. In depth, each viewer also has its own 3D
  camera and orbit.
- Recommendation: one scene for each viewer, not one shared scene with
  private overlays. The scene code assumes one viewer everywhere. A table
  has at most four human viewers, so the cost of duplicate entities is
  small.
- The layout fits a viewport, not the window. A half-screen view needs a
  compact layout: the fixed 1920 by 1080 canvas does not read well at half
  height. The layout constants become rules that start from the viewport
  size and the seat count.
- The Ambition glue gets each viewport from `ParticipantSurface` and binds
  each camera with `PresentsView`.

### D4. Hidden information on one screen

Two players on one screen can see both halves of it. A split screen does not
hide a hand.

- When all the local seated players sit at the same table, show one shared
  table view, as at a real table. Each hand sits in front of its seat.
- How a player looks at a hidden hand on a shared screen is a product
  question (Q200). The recommendation is "hold to look": hole cards stay
  face down in every view, and the owner holds a button to lift them.

### D5. Online: the host owns the table

Only the host holds the full table.

- The table is not replicated world state. The host sends each guest that
  guest's `Observation` and the public events. A guest sends its actions.
  The host checks each action against the legal actions.
- Poker is turn based. A guest does not predict the table, and normal
  network delay is acceptable.
- The deal seed is a secret of the host. It is not in replicated state or in
  rollback state.
- The record of who sits where, and the results, are world state. They
  replicate as other world state does.
- The host can see every card. A small session among friends can accept
  this; [`network-topology-and-authority-research.md`](network-topology-and-authority-research.md)
  already accepts host advantage for that case.
- A guest's menu cannot stop the table for the other players. Q201 decides
  what stops a player from holding the table without end.
- In a rollback (GGRS) session, every peer simulates every input. If the
  table is in the simulation, every peer knows every card. Q202 decides
  what a rollback session offers.

### D6. Input and prompts come from the seat

- In Ambition, the glue turns off the plugin's own input reader
  (`PokerInputDefaults`). It reads each seated participant's menu input from
  `SeatMenuFrames`, or from registered semantic actions, and writes seat
  commands.
- The plugin takes prompt content for each viewer from the host: a label and
  an optional image for each control. The Ambition glue fills it from
  `glyph_for`, `PhysicalControl::glyph_path` and `ControlGlyphImages`, for
  that seat's device in `SeatActiveDevices`. A rebind or a change of
  controller changes the prompt.
- Touch keeps the tappable buttons.
- A standalone app keeps the plugin's own reader, for one seat.

### D7. Results are world operations

- A result (a flag, chips won, a wallet stake) belongs to one participant.
  It is a confirmed world operation
  ([`causal-world-commit.md`](causal-world-commit.md)), not a flag write
  from `Update`.
- A table that a story opens reports its result to that story through the
  authored command that opened it.

### D8. Join, leave and spectators

- A participant can take a free seat between hands. A free seat has a bot or
  is empty.
- A player who stands up folds the current hand and leaves with their
  chips.
- A guest who disconnects becomes a bot until the hand ends. Then the seat
  becomes free.
- A player who does not sit sees the seated bodies in the world. A spectator
  view, with public information only, comes later.

### D9. What to extract

A minigame is a good test of the engine's composition: it is not a
platformer. Each piece that poker had to build again marks an engine piece
that is tied to the platformer without a reason.

| Piece | Source now | Why |
|---|---|---|
| Sprite-to-card drawing for 2.5D: quads for atlas, sliced and tiled sprites, the card material, the mesh cache, the paint-order hook for blended cards, the off-axis projection | `crates/ambition_render/src/rendering/card_view.rs`, `crates/ambition_render/src/rendering/card_view/paint_order.rs`, `crates/bevy_poker/src/spatial.rs` | Poker has a smaller copy of each. Two paint-order overrides of one render phase can conflict when both run in one app. |
| An input core without the platformer: seats, semantic actions, device style, glyph names | `crates/ambition_input` (it depends on `ambition_platformer2d_core`) | Every minigame needs rebindable per-seat input and correct prompts. |
| An activity contract: a per-seat activity record, its claim, its viewer placement and its intents | The gate terminal and poker each have their own | The next minigame, a shop or a crafting bench has the same shape. |
| Presentation motion: tweens, a presentation clock with speed and skip | `crates/bevy_poker/src/motion.rs`; the repository has about fifteen private copies of an ease function | Extract when a second minigame needs it, not before. |

Use these in the poker glue now, with no new dependency:

- sound takes by the `ambition_sfx` convention (`<cue>.01`, `<cue>.02`), with
  `SfxVariation` for jitter;
- character lines in `CharacterBarks` (`bark_line`), and names from the
  character catalog;
- Bevy's own ease functions in place of the plugin's own;
- the render layer and camera order from the game's camera layer registry;
- the menu sounds on button presses.

## Executable work

These are candidate rows. When the maintainer selects this work, move them
to [`../queue.md`](../queue.md).

- **MG0. One player, done right.** Prompts with glyph icons from the host
  (D6). Input from the seat. The music reads `TableView`, not sound cues.
  One sound table feeds both the sounds and the route's allowlist. The poker
  claim goes below the pause menu. The glue items of D9.
  *Check:* a unit test maps each `GamepadStyle` to the icon path for each
  control; a capture of the table with a keyboard prompt and a pad prompt.
- **MG1. Seats and viewers in `bevy_poker`.** D2 and D3. A standalone
  example with two human seats on one screen.
  *Check:* a headless test where two human seats and two bots finish a
  session; the test that skipping the presentation does not change the game
  passes for each viewer; a capture with two viewports.
- **MG2. Sitting down does not stop the world.** D1 for one local player.
  *Check:* an app test where player 2's body moves while player 1 sits; a
  split-screen capture with the table in one view and the world in the
  other.
- **MG3. Two local players at one table.** D4, after Q200.
  *Check:* a test that no viewer's `TableView` holds another seat's face-up
  hole cards before the showdown; a capture.
- **MG4. Online in the hosted world.** D5, after Q201.
  *Check:* a test with a host and a guest that reads every message the
  guest receives and finds no other seat's hole card before the showdown;
  a human session (with HOSTED-PLAY).
- **MG5. One sprite-to-card crate.** D9, first row. The game's card view and
  poker both use it.
  *Check:* before-and-after captures of the game's card view and of the
  table; the card view tests pass.
- **MG6. Measure the input core cut.** D9, second row. Record the size of
  the cut and the decision in this document.

## Acceptance

Two friends in the hosted world walk into the Wet Whistle. They sit at the
same table. Each sees the prompt icons of their own controller. Each sees
only their own hole cards. A third friend keeps adventuring outside, and
the world does not stop. When they stand up, each one's result is in that
player's world state.

## Forbidden regressions

- `bevy_poker` and `bevy_poker_core` gain no Ambition dependency.
- No `GameMode` change stands for one player's activity.
- The full table (the deck, another seat's hole cards, the deal seed) is
  never in replicated state, never in rollback state, and never in a
  message to a guest before the showdown.
- In a session with more than one seat, no system reads the global keyboard
  or every gamepad for a seat.
- The single-player launcher route keeps its current behavior and its
  current captures.

## Open questions

- [Q199](../awaiting-maintainer-decision.md#q199--does-the-world-keep-running-for-a-player-who-sits-at-a-table-and-can-a-seated-body-be-hurt) —
  the world and the seated body.
- [Q200](../awaiting-maintainer-decision.md#q200--how-do-players-who-share-one-screen-keep-their-hands-private) —
  hands on a shared screen.
- [Q201](../awaiting-maintainer-decision.md#q201--online-what-stops-one-player-from-holding-a-table-without-end) —
  a stalled online table.
- [Q202](../awaiting-maintainer-decision.md#q202--can-a-rollback-ggrs-session-offer-a-minigame-with-hidden-information) —
  hidden information under rollback.
