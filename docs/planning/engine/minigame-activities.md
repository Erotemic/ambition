# Minigame activities: seats, views, input and online play

**State:** MG0 to MG4 are built, and MG5 between two peers. Open: a table in
the hosted world (MG5), MG6 and MG7.

This document owns the design of a minigame that players enter from the
world or from a launcher route: alone, with other players on the same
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
  view, with a layout that changes with the view's size.
- Shared-screen play: open hands, and the peek.
- The table as simulation state, in a rollback (GGRS) session and in the
  hosted world.
- Results that change the world (flags, chips, a wallet).
- Reusable pieces to extract from Ambition crates into small engine crates.

Out of scope:

- Poker rules. `crates/bevy_poker_core` owns them.
- Network transport. [`netcode.md`](netcode.md) and
  [`hosted-multiplayer.md`](../../systems/hosted-multiplayer.md)
  own it.
- General split-screen layout.
  [`multiplayer-and-multiview.md`](multiplayer-and-multiview.md) owns it.

## Maintainer direction (2026-12-17)

The decision ledger records these rulings (Q199–Q202 and the engine
direction, [`../maintainer-decisions.md`](../maintainer-decisions.md)):

- Players who adventure together must be able to play a minigame together,
  on one screen and online.
- Several local players at one poker table at the same time, each in their
  own split-screen view, is explicitly supported.
- A seated body stays in the world and can be hurt. A hit that interrupts
  the body ends its activity: the seat folds the hand and leaves the table.
- On a shared screen, a table can show open hands or use hold-to-peek. A
  peek is an animated character action. It gives presentation events, so
  that characters can react. Occasional jokes about cards that "leak"
  between views are welcome. They must stay rare and fit the context.
- The turn clock is a table setting, with an unlimited option.
  Disconnection and departure have defined results.
- Poker runs in rollback sessions. Ambition is a game for friends, not a
  competitive poker service. A client may hold the full table state: the
  deck and every hand. Build no separate network design and no
  cryptographic protocol to stop cheating.
- Keep three kinds of information access apart:
  - the simulation holds everything;
  - a presentation shows what its viewer may see;
  - a computer player decides only from what its character may know.

  A character who cheats on purpose (Eve, who listens at doors) is a
  possible later mechanic, not a requirement now.
- Trust between friends is not a license for simulation bugs. Chips are
  conserved, every action is checked, and the state stays in sync.
- Extract per-player input, controller glyph resolution, activity ownership
  and card drawing where they fit. The gate terminal is the second user of
  the activity contract.
- Keep the identities of seat, character, player, input owner and viewer
  apart.
- Keep today's poker visuals and animation quality through the refactor.
- Test several view sizes and player counts. A small view changes the
  composition; it does not only scale down the full-screen layout.
- Intermediate acceptance: two local players play at one table while a
  third player keeps adventuring.
- Work in steps, starting with MG0 and the existing controller glyphs.

The Ambition product rules in [`../game/multiplayer.md`](../game/multiplayer.md)
also apply. Dialogue shows only in the talker's view. Each local player has
an independent menu. The online pause rule is not decided.

## Current state

### Poker as built

| Concern | Now | Where |
|---|---|---|
| Players | One human seat (`hero: Option<Seat>`). A command names no seat. | `PokerSession`, `PokerCommand` in `crates/bevy_poker/src/session.rs` |
| State | One resource outside any simulation holds the full table. | `PokerSession` |
| Determinism | The rules engine (`chironaut`) shuffles with `thread_rng` in each new hand; `crates/bevy_poker_core/src/deal.rs` replaces the deck after it. The core depends on `rand`, which the determinism policy bans in a simulation crate (`tests/ambition_workspace_policy/policies/determinism.toml`). | `crates/bevy_poker_core/Cargo.toml` |
| Input | Reads the bindings table `PokerBindings` from the devices that `PokerInputSource` names. Ambition names the primary seat's keyboard and pads, and stops the reader while a menu, a conversation or a cutscene has that seat's input (MG0, 2026-12-17). | `crates/bevy_poker/src/input.rs`, `game/ambition_poker/src/controls.rs` |
| Prompts | Ambition names each control with the glyph of the player's device (MG0, 2026-12-17). The plugin alone prints its bindings ("F · pad B"). | `crates/bevy_poker/src/prompts.rs`, `game/ambition_poker/src/prompts.rs` |
| Views | One fixed 1920 by 1080 canvas, one 2D camera (and one 3D camera in depth), one render layer, full screen. | `crates/bevy_poker/src/layout.rs`, `crates/bevy_poker/src/scene.rs` |
| What the viewer saw | One `TableView`. | `crates/bevy_poker/src/view.rs` |
| In the world | `hold_the_world` sets `GameMode::Cutscene`, which stops the world for every player. `claim_input` claims every participant, below the pause menu (MG0): a seated player can pause. | `game/ambition_poker/src/in_world.rs` |
| Results | Flags, written from `Update`. Not a confirmed world operation. | `game/ambition_poker/src/in_world.rs` |
| Local seats | Ambition offers two local seats (`AMBITION_SEATS`); the engine has four input slots. | `game/ambition_content/src/provider.rs` |

The rules core already keeps information apart. `Observation::of` gives one
seat's view of the table, `PokerEvent::visible_to` hides the hole cards that
a viewer may not see, and a computer player decides from an `Observation`
only.

### Engine pieces a minigame can use

| Concern | Piece | Status for a minigame |
|---|---|---|
| A player's activity | A per-seat `ContextClaim`, resolved into `SeatInputContexts` (`crates/ambition_input/src/participant.rs`). Dialogue, room cutscenes and the gate terminal use it. | Use it. Do not use a `GameMode`. |
| A sim-owned activity | The gate terminal: the simulation records which body uses which terminal (`GateNetworkState`), and a press enters the simulation as a `GateTerminalIntent` through the `HostIntentLedger` (`game/ambition_content/src/gate_terminal.rs`). | The template for "this body sits at this table", and the second user of the activity contract. |
| Seats for a route | `declare_route_seating` with a `RouteSeating` (`crates/ambition_game_shell/src/route_seating.rs`). | Use it for the launcher route. |
| Per-seat menu input | `SeatMenuFrames` (`crates/ambition_input/src/menu.rs`). | Use it in the glue. |
| Prompts | `glyph_for` names the control for a seat's device. `GamepadStyle` (Xbox, PlayStation, Switch, generic) comes from the pad's vendor id. `SeatActiveDevices` gives each seat's device. `PhysicalControl::glyph_path` and `ControlGlyphImages` give the icon image. The icons are drawn by `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/icons/input_glyphs/`. | Use them in the glue. The touch overlay already does this (`crates/ambition_touch_input/src/bevy_plugin.rs`). |
| A player's screen area | `ParticipantSurface` maps an `InputOwner` to that player's view rectangle (`crates/ambition_render/src/ui_surface.rs`). Cameras bind to a view with `PresentsView`. | Use them in the glue. |
| Rollback state | `RollbackRegistrar`; the determinism rules of ADR 0023. | The table becomes rollback state (D5). |
| Online | GGRS peer sessions, and the hosted world (the host simulates; a guest sends `GuestInput` for its `GuestSeat`, `crates/ambition_hosted_world`). | The same simulated table serves both. |
| Pause | `MenuPauseHold` is the session-wide adapter. `NetworkMenuPause` asks the host, which needs every guest to agree. | A minigame must not add a third pause. |

Most of these pieces live in crates that depend on the platformer core.
`bevy_poker` must not depend on Ambition, so today only the Ambition glue
can use them. D9 names the pieces to extract.

## Design

### D0. Five identities

| Identity | What it is | Who knows it |
|---|---|---|
| Player | A person: a local participant or an online guest. | Ambition (`ParticipantId`, a guest seat). |
| Character | The body the player drives in the world, and the art at the table. | Ambition. The poker plugin sees only the art. |
| Seat | A place at one table. | The poker plugin and the simulation. |
| Input owner | Whose input a surface takes (`InputOwner`, a `ContextClaim`). | Ambition. |
| Viewer | One presentation of the table: a screen area, a render layer, a camera, and a seat or none. | The poker plugin, as placed by the host. |

The host maps them. One player can sit at a seat and have a viewer. A
viewer can show a spectator with no seat. One screen area can show two
seats when two players share one view of one table.

### D1. An activity is a claim on one seat, not a game mode

Sitting at a table is an activity of one player. It must not stop the world
for the others.

- The simulation records which body sits at which seat of which table, as
  `GateNetworkState` records terminals. To sit down or stand up is an intent
  that enters the simulation on a stamped tick. In a peer session it
  travels with the seat's input.
- While a player sits, a `ContextClaim` takes that player's input only. Its
  priority is below the pause menu, so a seated player can open the menu.
- The world keeps running. Remove `hold_the_world`.
- The seated body stays in the world, in a seated pose, and it can be hurt.
  A hit that interrupts the body (combat reception decides which hits do)
  is a forced departure (D6).

### D2. The minigame plugin names seats, not players

`bevy_poker` must stay free of Ambition types. It sees seats and viewers,
never a participant.

- A session has a set of human seats, not one hero. Computer players fill
  the other seats.
- `PokerCommand::Act` names the seat that acts. The table refuses an action
  from a seat that is not to act, and an action that is not legal.
- A standalone app maps the keyboard to one seat.

### D3. One presentation for each viewer, laid out for its size

- Each viewer has its own `TableView`, built only from the events visible to
  its seat (`PokerEvent::visible_to`), and its own scene on its own render
  layer, with its own camera and viewport. In depth, each viewer has its
  own 3D camera and orbit. A table has at most a few human viewers, so the
  cost of duplicate entities is small. The scene code assumes one viewer
  everywhere, so this is simpler than one shared scene with private
  overlays.
- The Ambition glue gets each viewport from `ParticipantSurface` and binds
  each camera with `PresentsView`.
- The layout starts from the viewport, not from a 1920 by 1080 window. A
  small view changes the composition. Examples: in a half-width view the
  opponents become a row of plates above the board, and the action bar
  becomes a column; in a half-height view the room and the far seats get
  less space and the player's own hand gets more. The layout constants
  become rules over the viewport size and the seat count.
- Test matrix: full 16:9, Steam Deck 16:10, half-width, half-height, and a
  quarter; two, four and six seats.
- Keep today's look and motion. Each step compares captures with today's
  full-screen captures.

### D4. Shared-screen play: open hands and the peek

Two players on one screen see both views. A table setting chooses how hands
behave on a shared screen:

- **Open hands.** Every hand shows face up in its owner's view, and the
  other view can see it. This is the friendly default for couch play.
- **Hold to peek.** Hole cards rest face down. While the owner holds the
  peek control, the owner's character lifts the cards and tilts them toward
  itself, and looks down. The owner's view shows the faces. Every other view
  shows the backs of the lifted cards. Release returns the cards to the
  table.

The peek is a character action in the poker plugin: a puppet clip, a card
motion, and two presentation events, peek started and peek ended, with the
seat. The host decides the reactions. In Ambition, a character can glance
at the peeking seat, show an expression, or say a line. Scout can drop the
poker-face visor while it peeks. A line about leaked cards ("Your hand is
bleeding." "No damage detected.") plays only on a shared screen, only now
and then (a cooldown and a chance), and never on every peek. The lines are
Ambition data in the character catalog; the clip and the events are
reusable.

The peek does not change what anyone may know. No other viewer's
presentation and no computer player receives the peeking seat's cards.
What a person sees in the other half of the screen is a property of the
display, not of the simulation.

Single-player can turn the peek on as a feel option. It is off by default:
a player must not hold a button to read their own hand.

### D5. The table is simulation state

The table runs in the simulation, as other game state does. The same
simulated table serves a GGRS peer session and the hosted world, where the
host simulates and the world state replicates to guests.

- **Information.** The simulation holds everything: the deck and every
  hand. Every client may hold it. A presentation shows only what its viewer
  may see (D3, D4). A computer player decides from its seat's `Observation`
  only. A character that cheats on purpose would get a wider view as an
  explicit, named exception.
- **Determinism.** The deal comes from the session's seeded stream. No
  `thread_rng` runs in the simulation, so the core owns its deal and its
  hand state machine. It keeps `chironaut` only where `chironaut` does not
  draw randomness, or it replaces `chironaut`. `bevy_poker_core` depends on
  `rand_core` and `rand_chacha`, not on `rand`, so that it can be a
  simulation root under the determinism policy.
- **Rollback.** The table, the seat records and each computer player's
  random stream are registered rollback state, with checksums.
- **Actions are input.** A seat's action reaches every peer on the same
  tick. In a GGRS session it travels in the seat's control frame; in the
  hosted world it travels in the guest's input. A raise amount must fit in
  that input. The bet sizer stays local presentation; only the committed
  action travels.
- **Cost.** A computer player's decision runs again when a rollback
  re-simulates. Its cost is bounded (a fixed sample count), or its result is
  stored by its input.
- **Presentation.** The presentation reads the table's events after the
  confirmed boundary, so that a rollback never shows a card that the
  simulation then takes back. A turn-based game hides this short delay.
- **Correctness.** Chip conservation, legal-action checks and determinism
  have tests: the existing core tests, plus a GGRS sync test with a table in
  play.
- **Composition.** `bevy_poker` stays free of Ambition. It exposes the step
  that advances a table as systems that the host schedules: Ambition puts
  them in its simulation schedule; a standalone app puts them in `Update`.

### D6. The turn clock, departure and disconnection

- **Turn clock.** A table setting: a time limit for each turn, or no limit.
  At the limit, the seat checks if it can, or folds.
- **Menus.** A seated player's menu does not stop the table online. The
  clock runs. With no limit, the table waits for that player.
- **Departure.** A player who stands up folds the current hand and leaves
  with their chips. A hit that interrupts the body does the same.
- **Disconnection.** A player who disconnects departs in the same way. The
  chips are that player's result.
- **The empty seat.** A table setting: the seat stays empty, or a computer
  player takes it at the next hand.

### D7. Input and prompts come from the seat

- In Ambition, the glue turns off the plugin's own input reader
  (`PokerInputDefaults`). It reads each seated player's menu input from
  `SeatMenuFrames`, or from registered semantic actions, and writes seat
  commands.
- The plugin takes prompt content for each viewer from the host: for each
  control, a label and an optional image. The Ambition glue fills it from
  `glyph_for`, `PhysicalControl::glyph_path` and `ControlGlyphImages`, for
  that seat's device in `SeatActiveDevices`. A rebind or a change of
  controller changes the prompt.
- Touch keeps the tappable buttons. A standalone app keeps the plugin's own
  reader and text prompts, for one seat.

### D8. Results are world operations

- A result (a flag, chips won, a wallet stake) belongs to one player. It is
  a confirmed world operation ([`hosted-multiplayer.md`](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room)),
  not a flag write from `Update`.
- A table that a story opens reports its result to that story through the
  authored command that opened it.

### D9. What to extract

A minigame tests the engine's composition: it is not a platformer. Each
piece that poker had to build again marks an engine piece that is tied to
the platformer without a reason.

| Piece | Source now | Why |
|---|---|---|
| Per-player input without the platformer: seats, semantic actions, controller style, glyph names and glyph images | `crates/ambition_input` (it depends on `ambition_platformer2d_core`), `ControlGlyphImages` in `crates/ambition_render` | Every minigame needs rebindable per-seat input and correct prompts. |
| An activity contract: a per-seat activity record in the simulation, its claim, its viewer placement, its intents, forced departure | The gate terminal and poker each have their own | The gate terminal and poker are its first two users; a shop or a crafting bench has the same shape. |
| Sprite-to-card drawing for 2.5D: quads for atlas, sliced and tiled sprites, the card material, the mesh cache, the paint-order hook for blended cards, the off-axis projection | `crates/ambition_render/src/rendering/card_view.rs`, `crates/ambition_render/src/rendering/card_view/paint_order.rs`, `crates/bevy_poker/src/spatial.rs` | Poker has a smaller copy of each. Two paint-order overrides of one render phase can conflict when both run in one app. |
| Presentation motion: tweens, a presentation clock with speed and skip | `crates/bevy_poker/src/motion.rs`; the repository has about fifteen private copies of an ease function | Extract when a second minigame needs it, not before. |

The poker glue uses these now, with no new dependency (done in MG0):

- sound takes by the `ambition_sfx` convention (`poker.card.deal.01` to
  `.03`), picked by `SfxVariation`. The route's allowlist names each take,
  because it authorizes clips.
- names and table talk from the character catalog: the display name, and
  lines under `barks.occasions` (`poker.won`, `poker.all_in`, ...), read by
  `CharacterCatalog::occasion_line`. An occasion is a free key, so another
  activity adds its own without a change to the catalog's code.
- Bevy's `EaseFunction` for the linear and cubic eases. The plugin keeps its
  own back and bounce curves: Bevy's `BackOut` overshoots by 10% (the
  plugin's by 7%), and its `BounceOut` falls back 0.30 after the first
  contact (the plugin's 0.25). A card placed or a chip dropped wants the
  smaller motion.
- the render layer and camera order from the game's camera layer registry.
- the menu sounds on the controls that are not table actions (`ControlUsed`:
  the bet size moves, speed and skip accept, leave and close go back).

## Executable work

Each step ends committed, with its check. The selected step goes to
its page in the [work queues](../queues/README.md) when it starts.

- **MG0. One player, done right.** Done (2026-12-17): prompts with the
  controller glyph icons from the host (D7); the music reads `TableView`,
  not sound cues; input from the seat's own devices (`PokerInputSource`,
  with the device rules of `SeatDeviceOwners`); the poker claim below the
  pause menu, with the table's cameras under the HUD camera while a menu has
  the input (`TableCameraOrder`, the camera layer registry); the glue items
  of D9.
  *Check (done):* a unit test maps each `GamepadStyle` to the icon for each
  control; captures with a keyboard prompt and with each pad style; a
  plugin test that a press from before the reader resumes does not reach
  the table; captures and a trace of an in-world table: Escape opens the
  menu over the table, C under the menu does nothing, and C after it calls
  once; a route session at 4× with a skip, where 57 sounds play with none
  refused, a character speaks a catalog line, and every character stays
  drawn.
- **MG1. Seats and viewers in `bevy_poker`.** D2 and D3, with the layout for
  each view size. Done (2026-12-17): D2. The core's `SessionLimits` names
  several heroes; any seat can leave, and the session ends for every seat
  (the engine has no empty seat: D6 in MG4). Commands that concern a seat
  name it. The director makes a human seat's `ToAct` a `Beat::Turn`, waits
  on that seat (`Director::turn`), and the driver takes an action only from
  it. The view is again a pure function of the beats: the driver no longer
  writes its turn flags. Done (2026-12-17): D3 without the layout for each
  view size. Each viewer is an entity with its own view (the beats as its
  seat may see them), layout, layer, cameras, area of the window, controls,
  devices and prompts; everything drawn for it carries `InView`. The first
  viewer is the table's voice: it sounds the cues and starts the reactions
  once, and the characters in every view react. In depth, each viewer has
  its own 3D camera and orbit; two 3D cameras at one order in one window
  draw only one view, so each view has orders of its own. Done
  (2026-12-17): the layout for each view size. A view shows the canvas
  while a unit takes at least half a pixel, and less of it when it is
  smaller (`layout::frame_for`). `TableLayout::fit` composes the table for
  that frame by rules over its width, its height and the seat count: up
  from the bottom edge, the far seats taking what is left under a band for
  the controls; in a narrow frame a table as wide as the frame, plates on
  the far seats' chests in a row above the board, and the action bar a
  column. Each viewer's layout is fitted again when its view's size
  changes, and everything placed from it (`scene::Spot`) moves to its new
  place. The design frame keeps today's composition, except that a seat
  near the middle now keeps the pot's label clear.
  *Check:* a headless test where two human seats and two computer players
  finish a session; the test that skipping the presentation does not change
  the game passes for each viewer; the capture matrix of D3. Met: the two
  tests pass; a layout test fits the matrix (16:9, 16:10, half-width,
  half-height and quarter views of 1280 by 720 and 1920 by 1080 screens,
  with two, four and six seats); captures of the matrix, flat and in depth,
  and of the in-world table.
- **MG2. Sitting down does not stop the world.** D1 for one local player,
  with forced departure. Ambition offers three local seats.
  *Check:* an app test where player 2's body moves while player 1 sits; an
  app test where a hit on the seated body folds the hand and stands it up;
  a split-screen capture with the table in one view and the world in the
  other. Met (2026-12-23): `game/ambition_tables/src/claim.rs` owns the claim,
  and `tables_in_the_world` in the app's tests holds the three checks.
- **MG3. Two local players at one table.** D4: open hands, the peek, its
  events and the Ambition reactions.
  *Check:* a test that no viewer's `TableView` holds another seat's face-up
  hole cards before the showdown in peek mode, and that no computer player
  reads more than its `Observation`; the intermediate acceptance below.
  Met (2026-12-23): `bevy_poker/src/peek.rs`. A player on a touch screen has
  an open hand. One poker table is drawn at a time on one machine.
- **MG4. The table in the simulation.** D5 and D6: the core's own
  deterministic deal, rollback registration, actions as seat input,
  presentation after the confirmed boundary, the turn clock, departure.
  *Check:* the core tests; a GGRS sync test with a hand in play; a
  determinism policy run with `bevy_poker_core` as a simulation root. Met
  (2026-12-23): the tables are rollback state of `ambition_tables`, and a
  choice is input of the seat (`ActivityPress` on the control frame).
- **MG5. Online.** The simulated table in a GGRS peer session and in the
  hosted world.
  *Check:* two peers finish a hand with the same checksums; a human session
  (with HOSTED-PLAY). The first part is met (2026-12-23), for poker and for
  War (`two_peers_finish_a_hand_of_poker`, `two_peers_fight_a_war`). Open: the
  hosted world, and the human session.
- **MG6. One sprite-to-card crate.** D9. The game's card view and poker both
  use it.
  *Check:* before-and-after captures of the game's card view and of the
  table; the card view tests pass.
- **MG7. The input core and the activity contract.** D9. Measure the cut of
  the input core and record the decision here. Extract the activity
  contract, with the gate terminal and poker as its users.

## Acceptance

Intermediate (after MG3): two local players sit at one table in their own
views and play a hand at the same time, while a third local player keeps
adventuring in the world. Each prompt shows that player's controller glyphs.
The world does not stop.

Final: two friends online walk into the Wet Whistle and sit at one table. A
third friend keeps adventuring. When they stand up, each one's result is in
that player's world state, and every peer's checksums agree.

## Forbidden regressions

- `bevy_poker` and `bevy_poker_core` gain no Ambition dependency.
- No `GameMode` change stands for one player's activity.
- A computer player never reads more than its seat's `Observation`, unless
  a named character exception says so.
- A viewer's presentation never receives another seat's hidden cards from
  the table. The other half of a shared screen is the only "leak".
- No separate network design and no cryptographic protocol for poker.
- In a session with more than one seat, no system reads the global keyboard
  or every gamepad for a seat.
- The single-player launcher route keeps its behavior, its look and its
  motion.
