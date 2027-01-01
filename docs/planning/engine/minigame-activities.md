# Minigame activities: seats, views, input and online play

**State:** built for one player, for several local players, between two peers and in the hosted
world: poker, War, rummy and the bands. Two extractions (MG6, MG7) are open.

[Card tables](../../systems/card-tables.md) describes the tables as they are. This page keeps the
contract that each minigame follows, so that the next one costs less.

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
- Keep the identities of seat, character, player, input owner and viewer
  apart.
- Keep the quality of poker's visuals and animation.
- Test several view sizes and player counts. A small view changes the
  composition; it does not only scale down the full-screen layout.

The Ambition product rules in [`../game/multiplayer.md`](../game/multiplayer.md)
also apply. Dialogue shows only in the talker's view. Each local player has
an independent menu. The online pause rule is not decided.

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
- The seated body stays in the world, in a seated pose, and it can be hurt.
  A hit that interrupts the body (combat reception decides which hits do)
  is a forced departure (D6).
- The world keeps running. Do not use a `GameMode` for one player's activity.

### D2. The minigame plugin names seats, not players

`bevy_cards` must stay free of Ambition types. It sees seats and viewers,
never a participant.

- A session has a set of human seats, not one hero. Computer players fill
  the other seats.
- `TableCommand::Act` names the seat that acts. The table refuses an action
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
- **Composition.** `bevy_cards` stays free of Ambition. It exposes the step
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
  (`TableInputDefaults`). It reads each seated player's menu input from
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
| Sprite-to-card drawing for 2.5D: quads for atlas, sliced and tiled sprites, the card material, the mesh cache, the paint-order hook for blended cards, the off-axis projection | `crates/ambition_render/src/rendering/card_view.rs`, `crates/ambition_render/src/rendering/card_view/paint_order.rs`, `crates/bevy_cards/src/spatial.rs` | Poker has a smaller copy of each. Two paint-order overrides of one render phase can conflict when both run in one app. |
| Presentation motion: tweens, a presentation clock with speed and skip | `crates/bevy_cards/src/motion.rs`; the repository has about fifteen private copies of an ease function | Extract when a second minigame needs it, not before. |

## Open

- **MG6. One sprite-to-card crate.** D9. The game's card view and poker both
  use it.
  *Check:* before-and-after captures of the game's card view and of the
  table; the card view tests pass.
- **MG7. The input core and the activity contract.** D9. Measure the cut of
  the input core and record the decision here. Extract the activity
  contract, with the gate terminal and poker as its users.

## Forbidden regressions

- `bevy_cards` and `bevy_poker_core` gain no Ambition dependency.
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
