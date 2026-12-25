# bevy_cards

A card table for Bevy 0.19: a staged presentation of cards, chips and seated
characters, and controls for mouse, keyboard, gamepad and touch. It plays
no-limit Hold'em for two to nine seats with computer players. It also shows
games of piles, such as War, and games of hands, such
as rummy, which the host runs (`TableGame::Piles`, `TableGame::Hands`).

The crate does not know the game that uses it. The host supplies the look
(`TableSkin`), the characters (`PuppetLibrary`), the sounds (it plays
`TableAudioCue`s) and the words (`SeatSpeech`).

## Three crates

| Crate | Concern |
|---|---|
| `bevy_cards_core` | The card, the deck and seeded shuffles, with no Bevy. The rules of any card game can use it. |
| `bevy_poker_core` | The rules of Hold'em, with no Bevy. A `Table` holds the authoritative state. `legal_actions` says what the seat to act may do. `act` applies an action and returns the `PokerEvent`s it caused, in order. The table also holds seeded or authored deals, observations and computer strategies. |
| `bevy_cards` | The Bevy plugin: the session driver, the director that presents events one beat at a time, the scene, the puppets, the controls. |

### The rules engine

The rules are those of [chironaut](https://crates.io/crates/chironaut) 0.5. It
handles side pots, odd chips, the minimum raise, and a short all-in that does
not reopen the betting. Chironaut shuffles with `thread_rng` and has no seed,
so `bevy_poker_core` replaces the deck after each deal with its own deck: a
ChaCha deck from the session seed, or an `AuthoredDeal`. It does this through
Chironaut's validated snapshot round-trip. The same seed and the same actions
give the same session. Our own types wrap the engine, so it can be replaced
without a change to the public API.

### Hidden information

A computer player receives an `Observation`: its own cards and the public
state. It never receives the `Table`. The `analytical` personality estimates
its equity by Monte Carlo against unknown hands. The view (`TableView`) knows
only the events the viewer has been shown. Other seats' cards stay unknown in
it until a showdown reveals them.

## Using it

```rust
app.add_plugins(bevy_cards::CardTablePlugin);

let seats = vec![
    SeatSpec::human("You", 1000),
    SeatSpec::computer("Ada", 1000, Personality::analytical()),
    SeatSpec::computer("Bo", 1000, Personality::aggressive()),
];
let spec = CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, seed);
commands.write_message(StartCardSession(spec));

// Later: the session ended and the player closed the table.
fn on_finished(mut done: MessageReader<CardSessionFinished>) { /* outcome, log */ }
```

`CardSessionSpec` also sets:
- the first button;
- authored deals, one per hand (`AuthoredDeal::parse(&["Ah Kd", ...], "Kh 5c Td 2s 9c")`);
- `SessionLimits`: the maximum number of hands, a chip target for the heroes (the human seats), and whether the session ends when every hero busts;
- `viewers`: who sees the table, a `ViewSpec` each: the seat it is drawn from, its area of the window, its render layer and camera order, its presentation, its layout and its devices. By default there is one viewer for each hero, side by side ([Viewers](#viewers));
- the presentation speed;
- `auto_deal`.

### Seat kinds

| `SeatKind` | Who plays |
|---|---|
| `Human` | A person, through commands that name the seat (the plugin's own controls give them for the view's seat). Its seat has a character like the others. A table can have several. |
| `Computer(personality)` | A built-in or custom `Personality`. |
| `Custom(factory)` | Your own `Strategy`, made by a factory. Use this for a `Scripted` seat that plays authored steps, then a personality. |
| `Autopilot(factory)` | A hero's seat played by the computer. A view drawn from it shows its cards; it never gets a turn. Showcases and recordings use it. |

Four personalities ship: `conservative` (tight and passive), `aggressive`
(loose, aggressive, bluffs), `analytical` (equity, pot odds, position) and
`loose` (a calling station).

### Commands

Send `TableCommand` messages. A command about a seat names it:
- `Act { seat, action }`: the table takes it only from the seat whose turn
  the presentation has shown. An action from another seat, or from the
  right seat before its turn is shown, does nothing.
- `Leave { seat }`: the seat folds now if it is to act, else at its next
  turn. The session ends after the hand, for every seat.
- `ToggleFace { seat }`: the seat's character's face set on or off.
- `Menu { seat }`: the seat's player asks for the host's menu. The table does
  nothing. Its button takes the place of the leave button when the spec's
  `way_out` is `WayOut::HostMenu`.

The others are the table's: `Skip` (show the rest of the current
presentation at once), `SetSpeed`, `DealNext` and `Close`. Skip and speed
change only the presentation. The table has already decided the hand;
tests check that the event log at 1×, 16× and skipped is the same, with
computer players only and with two human seats.

### Presentation

The `Director` turns events into `Beat`s and plays them. The view
(`TableView`) is a function of the beats played so far. Systems in
`TableSystems::Draw` move the scene to match the view. A human seat's turn
is a `Beat::Turn`: the presentation stops there (`Director::turn`) and
continues when that seat's action is given. The table runs ahead of the
presentation, so the director decides whether a turn waits when it
presents it: a seat that asked to leave in between does not.

`PresentationClock` runs the presentation. Set `fixed_step` to make each
frame the same amount of table time, for recordings that repeat exactly.

### Viewers

A table can be shown to several people at once: two players at one
screen, each in a part of it, or a player and a spectator. Each viewer is
an entity (`TableViewer`) with:
- its own `TableView`, made from the beats as its seat may see them
  (`Beat::visible_to`): no other seat's cards before the showdown. A
  spectator (no seat) sees every card dealt;
- its own `TableLayout`, with its seat at the near corner, fitted to the
  size of its view ([Layout for each view](#layout-for-each-view));
- its own render layer and cameras, in its `ViewArea` of the window, at
  its `TableCameraOrder`. Give each viewer a layer and orders of its own
  (a viewer in depth uses its order and the next): two 3D cameras at one
  order in one window draw only one view;
- its own controls: its action bar shows at its seat's turn, and its
  `TableInputSource` says which devices play its seat;
- its own `ControlPrompts`, from a host that names the controls.

Everything drawn for a viewer carries `InView`. The table itself is one:
one session, one director, one clock. The first viewer is the table's
voice: its drawing plays the sounds and starts the characters' reactions,
once for every view, and the characters in every view react.

### Characters

A seat with `PresenterSpec::Host(key)` is drawn by the puppet in the
`PuppetLibrary` under that key. A `PuppetSheet` (RON plus an atlas) holds:
- frames, each with an anchor point and hand points;
- clips for each `PuppetPose`: Rest, Think, Peek, Push, Knock, Fold, Reveal, Win, Lose, LeanIn, and FaceSwitch for a character with a face set. Each clip has a blink frame and talk frames;
- optional face sets (`faces`): a twin of every frame with another face, and the frames of the change into it (`enter`) and out of it (`leave`), at the FaceSwitch pose. Scout's poker face (its visor dark) is one.

The plugin loads the RON as a `PuppetSheetDef` asset from a `*.puppet.ron`
file (`PuppetSheetLoader`). Make the sheet with
`PuppetSheet::new(image, def, scale)`.

A `Puppet` plays several channels at the same time:
- the pose (enter, hold, leave);
- blinks;
- talk while a bubble shows;
- breath, sway, a hop and a squash spring;
- the face set (`Puppet::set_face`): the puppet goes to its FaceSwitch pose, plays the change, and then draws every frame by its twin.

Reactions select poses, for example: a bet pushes chips, a check knocks, a
fold throws the cards, the others lean in to listen. Bet chips leave the
pusher's hand point (`SeatHands`) at the moment of the push. A seat without a
puppet gets a medallion in its colour.

### Look

`TableSkin` holds:
- the card faces (an atlas or drawn faces) and the card back;
- the chips, by denomination;
- the table, the rail in front and the room behind;
- the dealer button;
- the fonts and the palette.

`placeholder_skin` draws a complete plain skin with no asset files.
`TableLayout` places the seats. `TableLayout::standard(n, hero)` puts the
human's seat at the near left corner of an oval table, with its character
turned to the middle, its cards large in front of it, its chips and the
action bar beyond them. The other seats sit across the far side, away from
that corner. `TableLayout::with_corner(n, hero, HeroCorner::NearRight)`
mirrors it. The human's character draws in front of the felt and of the
near rail (`depth::HERO_CHARACTER`): it sits at the table, not in it. A
nameboard (`TableLayout::hero_board`) covers its waist, where its sheet is
cut, and holds its name plate and its face button. Its hand, in words, reads
on a ribbon between the board and its cards (`TableLayout::hero_hand_line`).
Its puppet reacts to the same public events as the others, so the picture
never shows the strength of its cards.

### Layout for each view

The composition is made for a frame of 1920 by 1080 canvas units. A view of
another size or shape gets a composition of its own, not the design frame
scaled (`TableLayout::for_view`, from `layout::frame_for`):
- A view shows all of the canvas, and more on its longer side, while a
  unit takes at least half a pixel. A smaller view (a half or a quarter of
  a screen) shows less of the canvas, so that names, amounts and cards stay
  legible.
- The composition is built up from the frame's bottom edge: the player's
  cards, the line of its hand, the board, the far seats' cards, the far
  rail and the far seats. A short frame makes the cards smaller and gives
  the far seats and the room less: the far seats get what is left under a
  band at the top for the controls. A tall frame gives half of its extra
  height to the felt and half to the room.
- A narrow frame makes the table as wide as the frame. The far seats come
  closer together; seats with less room than six at the design frame are
  smaller. A name plate sits beside its character where the seats have
  room for it, and on the character's chest where it would cover the next
  seat, so that the plates make a row above the board; plates of close
  seats are narrower. A seat near the middle keeps the middle clear for
  the pot: its cards to one side and its stack to the other.
- The player's corner keeps its distances from the frame's side edge, so
  that its nameboard reaches the corner where its face button is. In a
  narrow frame its character is smaller and nearer the edge, and the board
  moves toward the far side, clear of it.
- The controls scale as the table is drawn, and smaller in a short view.
  Where the action bar's row does not fit beside the player's cards, the
  bar is a column of short buttons with a short sizer (the presets stay on
  their keys).

The viewer's `LayoutFit` holds the seat count, the seat and its corner
(`ViewSpec::corner`). When the view's size changes (a new split of the
window, a window made larger), the layout is fitted again and everything on
the table goes to its new place: what is at rest moves, and what is on its
way somewhere goes to the new place. A host that sets `ViewSpec::layout`
gets that layout at every size.

### Depth (the `spatial` feature)

With the `spatial` feature (it adds `bevy/bevy_pbr`), a session can draw the
table in depth. Set `ViewSpec::presentation`:
- `TablePresentation::Plane` (the default): the 2D table.
- `TablePresentation::Perspective { fov_degrees }`: the 2.5D table. Each
  physical sprite (the room, the table and its rail, the characters, the
  cards and the chips) is drawn as a card, a flat quad, at a physical depth
  (`spatial::physical_depth`) under a 3D camera. A card is enlarged by its
  distance, so from the eye's rest the picture is the 2D picture. The eye
  drifts slowly, and the projection stays pinned to the canvas plane, so
  that the room moves most and the hero's character least. The 3D camera
  shows the layout's frame, as the 2D camera does.
- `TablePresentation::Orthographic`: the cards under a 3D camera with no
  perspective.

Text, name plates, bubbles, ribbons and the other panels stay flat on the
2D camera, which draws over the 3D camera. Mark a sprite `TableOverlay` to
keep it there. The cards draw in the 2D order (by their sprite's z), not by
Bevy's sort of blended meshes, and the 3D camera has `NoIndirectDrawing`:
either one alone let a card go under the felt in some frames.

To see the layers, hold the middle mouse button over the table and drag: the
camera orbits about the canvas's middle. Turn the wheel while the button is
held to zoom. A double middle click puts the camera back. The gesture is the
engine crate `bevy_card_orbit`, which the game's card view also uses. While
the camera is orbited, the overlay is drawn through the same eye and lens,
on the plates' plane. While the middle button is held, the wheel does not
change the bet.

### Input

The default bindings:
- keys F, C or Space, R or Enter, and A (fold, check or call, raise, all in);
- the arrows and the mouse wheel (bet size);
- keys 1 to 3 (bet presets), S (skip), Tab (speed), L (leave) and V (face set);
- the pad: East, South, North, a held West for all in, the D-pad, the bumpers (bet presets), Select (leave), the left trigger (speed) and the right trigger (face set). Start and the stick clicks stay free: a host commonly opens its menus with them;
- the mouse and touch on the buttons.

The bindings are data (`TableBindings`): a key or pad button and the
controls it presses, the first that the moment allows (the pad's South calls
at your turn, skips while the table plays, and closes the table at the
end). The reader reads them, and each button's hint names them ("F · pad
B"). Insert your own `TableBindings` to rebind.

A host that knows a player's device names the controls itself: it puts
`ControlPrompts` on that player's viewer, a `Prompt` for each control (a
name, an optional picture, and whether it is a hold). The hints then show the picture, or the name
while the picture loads. A control without a prompt has no hint, as on a
touch screen, where the button is its own prompt. `HintPicture` marks each
hint's picture, for a host that animates it.

Each viewer's `TableInputSource` says which devices the reader reads for
its seat (the keyboard and mouse wheel, and every pad or a list of pads)
and whether it reads now. A host narrows it to one player's devices, and
stops it while another surface, such as its pause menu, has that player's
input. A click or a tap plays the viewer whose button it is. The reader keeps track of
the keys while it is stopped, so a key held when it starts again (the key
that closed the menu) is not a press, and a hold that began before does not
go all in. To read input yourself, give the viewers
`TableInputSource::off()` and write `TableCommand`s.

The spec can carry the `rules` of the game, as pages. To show them to a viewer,
set its `RulesView` to `Open`. They cover that viewer's part of the window, and
no other control of that viewer acts until they close. The panel has buttons;
turn the pages from your own menu input with `RulesView::press`.

Each control that a button, a key or a pad presses is also written as a
`ControlUsed` message, so a host can sound it. The plugin plays a table
action's sound when the action lands on the table, not when it is pressed.

`ViewSpec::camera_order` is the order a viewer's cameras start at; its
`TableCameraOrder` moves them at any time, for example under a host's menu
camera while that player's menu is open.

## Tests

```bash
cargo test -p bevy_poker_core -p bevy_cards
cargo check -p bevy_poker_core -p bevy_cards --target wasm32-unknown-unknown
```

The core tests cover:
- the minimum raise and reopening, and heads-up blind order;
- side and split pots with odd chips;
- a raise below the minimum, which the table refuses;
- chip conservation after every event;
- hidden information in observations;
- seed determinism;
- 40 sessions of up to 150 hands each, played by computer players only, with every chip kept;
- elimination and leaving;
- with two heroes: the session goes on while one has chips, and a target
  reached names the seat.

The layout tests fit the table to full screens, the Steam Deck, two views
side by side and one over the other, and four quarters, on 1280 by 720 and
1920 by 1080 screens, with two, four and six seats, from each corner and as
a spectator. In each, the board, the player's cards and the plates are in
the frame, the plates do not overlap, the player's cards and character keep
clear of the board, and the far seats' heads keep under the top band.

The plugin tests play seeded sessions headless at 1×, at 16× and skipped,
and compare the three event logs: one of computer players, and one with two
human seats, each with its own viewer, where each human answers only its own
turn as presented. In that one, each viewer's view at the end is the same in
the three, and no view holds another seat's cards before the showdown.
