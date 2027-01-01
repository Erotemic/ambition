# Card tables

Ambition has one kind of card table, and games to play on it: Texas Hold'em,
War and rummy. The launcher's "Cards" row opens a choice of game. A closed table
goes back to the choice.

At Hold'em the player sits down as Scout with Galwah, Fia and the Card Shark
at the back table of the Wet Whistle saloon.
Scout sits at the near left corner of the table, in front of the near rail,
turned toward the middle, with its cards, chips, name and controls beside
it. The table follows the game's renderer: in the 2.5D (perspective) view it
is drawn in depth too. The
table is the reusable `bevy_cards` plugin (see
[its README](../../crates/bevy_cards/README.md)). The crate
`game/ambition_cards` gives the plugin Ambition's art, characters, sounds and
routes.

| Crate | Holds |
|---|---|
| `bevy_cards_core` | The card, the deck and seeded shuffles |
| `bevy_poker_core`, `bevy_war_core`, `bevy_rummy_core` | The rules of one game each |
| `bevy_cards` | The table: cards, chips, piles, seated characters, controls |
| `game/ambition_tables` | The tables of the world, as simulation state |
| `game/ambition_cards` | Ambition's skin, characters and launcher route |

To add a game:
1. Write its rules crate on `bevy_cards_core`.
2. Give it a `TableGame` in `bevy_cards`, if none of Hold'em, piles and hands fits.
3. Add the game to `CardGame` in `game/ambition_cards/src/lib.rs`. Add its
   table to `open_the_game` and its hand to `CardGame::fan`.
4. Add a row to `game/ambition_cards/assets/data/panels.ron`. Use the key
   from `CardGame::key`. The order of the rows sets the order on the screen.
5. Write its rules in `game/ambition_cards/assets/data/rules.ron`.

## Launch

| What | Command |
|---|---|
| The choice of a game | `./run_game.sh cards` (`AMBITION_BOOT_ROUTE=card_table`) |
| One game's table | `./run_game.sh poker`, `war` or `rummy` (`AMBITION_CARD_GAME` with the same name and the route) |
| The showcase | `./run_game.sh poker-showcase` (`AMBITION_BOOT_ROUTE=poker_showcase`) |
| From the title screen | Select "Cards" in the launcher, then a game |
| In the story | Frontier, the Wet Whistle: talk to Elias Crane, ask "Is there a card game in this town?", then "Deal me in." |
| A replay of one deal sequence | `AMBITION_CARDS_SEED=1234 ./run_game.sh poker` |
| Another character as the player | `AMBITION_CARDS_AVATAR=fia ./run_game.sh poker` (an id or a name: `npc_galwah`, `fia`, `card_shark`, ...). The others sit across. |
| Fewer or more players across | `AMBITION_CARDS_OPPONENTS=1` to `5`. Players past the three characters are strangers with medallions. |
| The player at the near right | `AMBITION_CARDS_CORNER=right` |
| Several players at one table, each with a view | `AMBITION_CARDS_PLAYERS=2` to `4`: the first seats are human, side by side (two) or in quarters (three or four). Each view gets a layout for its size. The player's devices play the first view; a click plays any. |
| The table flat or in depth, whatever the game's renderer | `AMBITION_CARDS_RENDERER=plane`, `perspective` or `orthographic` |
| A recording | `AMBITION_CARDS_STEP=<seconds>` makes each app frame that much table time (see Captures) |

The showcase plays the same every time:
1. Each character sits idle, then takes every pose of the vocabulary with a
   caption. Then Scout switches its visor off (its poker face) and on again.
2. A short talk, during which the others lean in to listen.
3. Three hands from Scout's seat, on autopilot:
   - a raise, calls, a fold, a check-raise behind a dark visor and a river
     showdown;
   - an all-in with a side pot;
   - a hand the computer players play as they like.

## Controls

| Action | Keyboard | Pad | Mouse or touch |
|---|---|---|---|
| Fold | F | East (B) | Fold button |
| Check or call | C, Space | South (A) | Call button |
| Raise to the sized bet | R, Enter | North (Y) | Raise button |
| All in | A | Hold West (X) | All In button |
| Bet size | Arrows, wheel; 1, 2, 3 for min, ½ pot, pot | D-pad; bumpers for ½ pot, pot | − and + buttons, presets |
| Skip the presentation | S, Enter (not your turn) | South (not your turn) | Skip |
| Speed (1×, 2×, 4×) | Tab | Left trigger | 1× button |
| Leave the table | L | Select, or East (B) in War and rummy | Leave button |
| The pause menu, with the rules and the way out | Escape | Start | Menu button |
| Poker face on or off | V | Right trigger | Poker face button |

Each button shows the picture of its key or pad button, for the device
that the player holds now, as other prompts in the game do: Circle and
Cross on a DualSense, the mirrored A and B on a Switch pad, no hint on a
touch screen (`game/ambition_cards/src/controls.rs`). The table's
`TableBindings` say which key or button presses what, so a prompt and a
press always agree. `capture_scene --device playstation` photographs a pad's
prompts.

The **Leave** button is at the top right. During a game, press it twice
within three seconds. The same rule applies to the keyboard and gamepad.
Another action cancels the request. When the game ends, press once.
In poker, East folds. Only poker has the speed and skip controls in Ambition.

Escape, Start or **Menu** opens the pause menu with **Leave table** selected.
Press Enter or South to leave immediately. **Rules** is the next row.
Only players at the table see these rows. Both menus read the rows from
`PauseRows` and send the selection with `PauseRowChosen`
(`game/ambition_cards/src/pause.rs`).

Rules closes the menu and opens the rules over that player's view
(`bevy_cards::RulesView`). Left and right turn the pages. Escape, Enter, East or
South closes them, and so does a click on the button. While they are open, no
other press acts at that seat, but the table goes on. The words are in
`game/ambition_cards/assets/data/rules.ron`, and the numbers in them come from
the open table. A new `CardGame` needs pages there.

A table in the world has the input of the players who sit at it, and of no
other player (the `activity` input context; the launcher's table has the
`cards` context). Both are below the pause menu, conversations and cutscenes,
and above gameplay. The player pauses at a table as anywhere else: Escape or
the pad's Start opens the menu over the table, and the table waits. The table
reads only the player's own keyboard and pads, and only while it has the
input; a key that closes the menu is not a press at the table. The menus keep their
buttons (Start, Escape, I, M and the stick clicks): the table binds none of
them. The table draws over the game's HUD while the player plays, and under
the HUD camera, which draws the menus, while a menu has the input
(`ACTIVITY_CAMERA_ORDER` and `ACTIVITY_UNDER_HUD_CAMERA_ORDER` in the camera
layer registry).

The glue routes each player's devices, prompts and camera order to the viewer
drawn from that player's seat, in that player's part of the screen. The
launcher's table has its player in the first seat (`tables::PLAYER_SEAT`). Each view of a table draws on a layer of its own
(`ACTIVITY_RENDER_LAYER + i`, for up to `ACTIVITY_VIEWS` views) at orders of
its own (`ACTIVITY_CAMERA_ORDER + 2i`).

Each view's table is composed for the view's size, not scaled from the
full screen (`bevy_cards` README, "Layout for each view"). A half-width
view has a table as wide as the view, the far seats' plates in a row on
their chests and the action bar as a column; a half-height view gives the
far seats and the room less and the player's cards more; a quarter does
both. A window that changes size is laid out again at once. On Android, the
table views fit inside the area clear of system bars and display cutouts.

## Tables in the story

A table in the world is part of the simulation (`game/ambition_tables`). The
body that sits holds a claim on one seat (`claim::AtActivity`). The world goes
on around it, and it can be hurt. The claim ends when the player leaves, when
a hit moves the body, and when the body dies or leaves the place: the house
then folds that hand, and takes the chair with its own chips at the next hand.
A second player who sits down is dealt in from the next hand.

The games of a room are components of that room's root (`PokerGames`,
`WarGames`). A hosted world replays one room alone, and its games go back and
run again with it. A room that ends takes its games with it.

A choice at the table is input. It rides the seat's `ControlFrame`
(`ActivityPress`), so a replay and a peer get it as they get a jump. The table
is rollback state. The presentation shows the ticks that are confirmed, and it
decides nothing.

`game/ambition_tables/assets/data/poker.ron` lists the tables. Each has:
- the characters who sit at it (character ids);
- the stakes, and everyone's chips at the start (`stack`);
- `buy_in`: what a stack costs in coins. The wallet must hold it. When a
  player gets up, the wallet changes by what the chips gained or lost, at the
  same rate. Zero is a friendly game;
- `hold_to_peek`: players who share a screen hold P (pad: left trigger) to see
  their own cards. Without it, each hand is open in its player's view;
- `turn_seconds`: the limit of a turn while another player waits;
- optional `max_hands`, and an optional chip `target` for a player.

The player sits as the character it is playing as. If that character does
not play cards, the player sits as Scout. That character does not also sit
across the table.

| Command or question | Effect |
|---|---|
| `poker.sit <who> <table>` | Give a player's body a seat. `@initiator` is the body that opened the conversation. It refuses an unknown table, a full table, a body with a seat, and a wallet that is short. |
| `poker.leave <who>` | Get the player up now. |
| `poker.can_sit <who> <table>` | True while the player has the coins and the table has a chair. |

Yarn: `<<command "poker.sit" "@initiator" "wet_whistle">>`.

When a player is done, `activity.ended poker.<table> <result>` answers `won`,
`lost` or `left`. After each hand, `activity.ended poker.<table>.last_hand
<who>` answers `player` or the winner's character id. These are save facts
(`poker.wet_whistle.won`), so a later line can read them after a load. Elias's
line in `frontier.yarn` does this.

The player won if they reached the target, were the last player with chips, or
left a finished table with more chips than they brought. A player who gets up
from a game that goes on has `left`, and the coins still settle.

A quit during a game costs nothing: the wallet changes only when the player
gets up.

`docs/sdk/authored-operations.md` lists the commands. Regenerate it after a
change to them.

## Tables in a hosted world

The host alone plays the tables. A guest's press is in the control frame of its
seat, which the link already carries. The host sends each room's tables back to
the guests in that room (`ambition_tables::hosted::TablesRow`): the claims, the
chairs, and the events that a late input can no longer change. The guest puts
them on its own room, and the usual presentation draws them. A guest runs no
table of its own. Its `poker.sit` does nothing: the host runs the same command.
`HostedTablesPlugin` installs this beside `HostedWorldPlugin`.

A song that a guest plays with a band does not cross the link yet.

## War at the inn

War is a second table of the same kind (`ambition_tables::war`, rules in
`crates/bevy_war_core`, picture in `ambition_cards::in_world`; the launcher's game is
`ambition_cards::house_war`). Its tables are in
`game/ambition_tables/assets/data/war.ron`, and each names the room it stands
in. `war.sit <who> <table>` gives a player a pile, `war.open <table>` asks
whether one is free there, and nobody decides anything: the one press turns up
the next card, and a battle waits for each player at the table. It has no
stakes. `activity.ended war.<table>` answers `won`, `lost` or `left` for the
players together, and `war.<table>.winner` has `player` or a character id.

## Rummy

Rummy is a third table of the same kind (`ambition_tables::rummy`, rules in
`crates/bevy_rummy_core`, picture in `ambition_cards::in_world`; the launcher's
game is `ambition_cards::house_rummy`). Two to four players draw and throw
cards, and lay down a hand with few loose points. The house players see only
`Rummy::seen_by` their own seat.

Its tables are in `game/ambition_tables/assets/data/rummy.ron`. Elias offers the
one at the Wet Whistle ("Do they play anything slower?"), with Fia, Galwah and
the Card Shark, to 60 points and with no stakes. `rummy.sit <who> <table>` gives
a player a hand, and a second player takes the hand of a house player.
`rummy.open <table>` asks whether one is free. `activity.ended rummy.<table>`
answers `won`, `lost` or `left`, and `rummy.<table>.winner` has `player` or a
character id. One player alone can think for ever; while another waits, the
house makes a move after a minute.

The game remembers its last steps, each as the whole table (`RummyShown`), so
a view shows a step when it is final. The row for a hosted guest has the backs of every
hand (`RummyRow`), and the guest's own hand goes to that guest alone (`OwnHands`).

The table is `TableGame::Hands` (`bevy_cards::hands`). The host runs the game.
After each step it sends the whole table as a `HandsView`, and the table moves
the cards to match. A press comes back as `TableCommand::Hand`. The hand keeps
its cards in order: melds first, then loose cards, with the dearest last.

## 52 Pickup

52 Pickup is played in the world only: the launcher's choice of games does not
have it. A character throws a deck about the room, and the player picks it up.
Duckworth offers it at the inn ("Do you know any other games?"), and Elias at
the Wet Whistle ("Do you play anything yourself?").

The simulation has the cards (`ambition_tables::fifty_two`), as one rollback
component of the room's root. They flutter down and lie where they land, and a
player takes one by touch. Nobody holds a seat: the player can walk away, and any
other player can help. A card that is blown out of the room, or stays in the air
for too long, lies where the player stood. A room that ends takes its cards with
it. `ambition_cards::floor_cards` draws them and counts what is left.

`fifty_two.throw <who> <thrower>` starts it, for any character in the room.
`fifty_two.open <thrower>` asks whether the floor is clear.
`activity.ended fifty_two.<thrower> won` is true after the last card is picked
up.

## Characters

| Character | Personality (as a computer player) | Rig the sheet is drawn from |
|---|---|---|
| Scout (the player) | loose | robot v3 (chibi) |
| Galwah | analytical | his CharGen study, three-quarter view |
| Fia | conservative | chargen pose kit (emotions, visemes) |
| Card Shark | aggressive | part scene, side view |

`game/ambition_cards/src/tables.rs` holds the personalities. Each
character's name and table talk come from its row in
`game/ambition_content/assets/data/characters/`: the lines under
`barks.occasions` for each reaction (`poker.won`, `poker.big_win`,
`poker.all_in`, `poker.big_bet`, `poker.folded`, `poker.lost`,
`poker.faced_big_bet`, `poker.considering`, `poker.strong_reveal`,
`poker.eliminated`). A big win with no `poker.big_win` lines speaks a
`poker.won` line, and an all-in with no `poker.all_in` lines a
`poker.big_bet` line. A character with no lines for an occasion says
nothing. The personalities and the lines are provisional and are not
canon.

### The player's character

The player's seat is a seat like the others: it has a character, a puppet
and the same poses. The character draws in front of the felt and of the
near rail. A nameboard runs along the bottom of the player's corner, in
front of the character's waist. It holds the name, the stack and the Poker
face button. The player's hand, in words ("Pocket Fives", "Three Fives"),
reads on a ribbon between the board and the player's cards. Three things
are separate:
- who the character is: the seat's presenter (`PresenterSpec::Host(id)`);
- where it sits: the layout puts the human's seat at a near corner
  (`HeroCorner`);
- who plays it: the seat's kind (`SeatKind::Human`, or `Autopilot` in the
  showcase).

The player's character moves on the table's public events only: it peeks
at its cards after the deal, thinks at its turn, knocks to check, pushes
chips to bet, throws its cards to fold, and wins or loses at the showdown.
Nothing it shows comes from the strength of its cards. The computer players
read only their observations, never the picture.

### Scout's poker face

Scout can switch its visor off: the screen goes black, with no eyes. Press
V (pad right trigger) or the Poker face button on Scout's nameboard; press it again to
switch the visor on. Scout puts a hand to its headphone, the eyes squash
into one bright line, the line becomes a dot and the dot goes out. Switched
on, the screen lights from a dot to a line to the eyes. While the visor is
off, every pose and blink keeps its body and has a black screen.

The sheet holds the effect as a face set (`poker_face`): a twin of each
frame with the screen dark, and the frames of the change. A character with
no face set has no Poker face button.

## The table in depth

The table follows the game's renderer (`CardViewSettings`, chosen when the
table opens):

| The game's view | The table |
|---|---|
| Perspective (the 2.5D view; the desktop default) | In depth, with perspective |
| Orthographic 3D | In depth, with no perspective |
| 2D (Steam Deck and mobile by default) | Flat |

In depth, the room, the table and its rail, the characters, the cards and
the chips are cards at their depths under a 3D camera. The eye drifts
slowly, so the room behind moves most, the characters across less, and
Scout least. At the eye's rest, the picture is the flat picture. Names,
plates, bubbles, the hand line and the controls stay flat, in front.
`AMBITION_CARDS_RENDERER` overrides the choice.

A middle drag over the table orbits the camera to show the layers, the wheel
then zooms, and a double middle click puts it back, as in the game's view.
Both views read this gesture from one engine crate, `bevy_card_orbit`.
`capture_scene --route card_table --renderer perspective --card-orbit
35,15` films an orbited table.

The table and the game's view share the gesture and the rules, not the
drawing code. The game's card view makes its cards from the platformer's
bodies, rigs, rooms and portals. The table makes its cards from its plain
sprites (`bevy_cards`, `spatial` feature; see its README).

## Art and sound

The game does not keep the art in Git. The producers make it, the content
library publishes it, and the game loads it through the asset server, as it
loads all other art. A checkout gets the art from its producers, or from
another machine with `./scripts/sync_assets.sh --from <host>`.

| Asset | Made by | Published as | Command |
|---|---|---|---|
| Cards, chips, table, rail, room, dealer button | renderer target `poker_saloon` | `sprites/full/poker/*.png` | `./scripts/regen/sprites.sh --target poker_saloon --target poker_seated` |
| Seated sheets | renderer target `poker_seated` | `sprites/full/poker/<id>.png` and `<id>.puppet.ron` | (the same run) |
| The Rye display font | the fonts producer (`authored/fonts.json`) | `fonts/bundled/Rye-Regular.ttf`, catalog id `font.poker_display` | `python3 scripts/regen/grab_font_assets.py` |
| Sound cues `poker.*` | `game/ambition_cards/art/make_poker_sfx.py` writes recipes to `tools/ambition_sfx_renderer/sounds/active/` | `audio/sfx.bank` | `python3 game/ambition_cards/art/make_poker_sfx.py && ./scripts/regen/sfx.sh` |
| Songs `poker_*` | the music renderer's `dev/compose_poker_*.py` (scores in `scores/active/`) | `audio/music/generated/poker_*` | `./scripts/regen/music.sh --only-missing` |

The card and chip cues are synthesized. Their shapes (the share of energy
in each band, the attack and the decay) were matched by measurement to
recordings of real cards and clay chips (Kenney's Casino Audio, CC0), which
are references only and are not in the game
(`tools/ambition_sfx_renderer/docs/references.md`). Each card that is dealt
sounds as it lands. The deal and flip sounds each have three takes
(`poker.card.deal.01` to `.03`, `poker.card.flip.01` to `.03`), which the
engine's `SfxVariation` picks among, so a deal of many cards is not one
sound repeated.

The controls that are not table actions play the menu sounds: the bet
size moves (`ui.menu.move_icon`), speed and skip accept (`ui.menu.accept`),
and leave and close go back (`ui.menu.back`). A table action has its own
sound on the table when the action lands.

### Music

The saloon's card-table band plays four original songs. `ambition_cards::music`
chooses one from the table as presented:

| Song | Id | When |
|---|---|---|
| Ante Up | `poker_ante_up` | A table theme. The form is a deck: 52 bars, four suits of 13 (twelve bars of tune, then the deal), the tune passed from the fiddle to the harmonica, the banjo and the piano. |
| The Tell | `poker_the_tell` | The other table theme. The guitar twitches in the bar before each key change; once, the key stays (a bluff). |
| All In | `poker_all_in` | From an all-in to the next deal. A five-note ostinato (the board) runs against the bar; the band enters as the flop, turn, river and showdown. |
| Full House | `poker_full_house` | When the player wins the table. 5/4 in three and two: every bar is a three-note figure and a pair. |

The table themes take turns, five hands each. The poker routes declare
their sound (`FrontendAudioProfile`): these songs, the `poker.*` sound
effects and the menu sounds. A route that declares nothing gets the
launcher's sound, which allows only the menu sounds. At a table in the
world, the room's music plays.

The composers share the band in the renderer's `dev/saloon_band.py`.

The targets are in `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/props/`.
`poker_saloon` letters the cards in Rye and Abril Fatface (OFL). It pins each
font by URL and SHA-256, and keeps the files in
`~/.cache/ambition_sprite2d_renderer/fonts/`.

A table opens when its art has settled: each file has loaded or failed.
When a file is missing, the plain skin of `bevy_cards` takes its place, a
seat without a sheet gets a medallion, and one warning names the commands
above.

## Captures

`capture_scene` photographs the table:

```bash
AMBITION_CARDS_STEP=0.05 target/debug/capture_scene --route poker_showcase out/s.png 1280x720 \
    --warmup 30 --frames 90 --stride 20
target/debug/capture_scene frontier_wet_whistle player out/ww.png 1280x720 --include-ui \
    --save-flag frontier_prospector_met --warmup 120 \
    --press hold:right,wait:40,release:right,wait:10,f,wait:60,down,wait:10,down,wait:10,enter,wait:60,enter,wait:40,enter,wait:60,enter,wait:240
```

A film (`--frames N --stride 1`) takes a shot after each readback
returns, about every 4 app frames on this machine. The table's clock moves
on every app frame. For a 30 fps film at normal speed, set
`AMBITION_CARDS_STEP=0.008333` (1/120 s); for one third speed, `0.002778`.
Check the cadence before trusting a film: two events a known time apart
must be the right number of shots apart.

Add `--renderer perspective` to photograph the table in depth.

The view sizes of the layout's test matrix: `1280x720` (16:9), `1280x800`
(Steam Deck), `640x720` (half of a 1280 by 720 screen, side by side),
`1280x360` (half, one over the other) and `640x360` (a quarter). A single
view at one of these sizes is the same view as a part of a split screen.
`AMBITION_CARDS_PLAYERS=2` or `4` photographs the split itself, and
`AMBITION_CARDS_OPPONENTS=1` or `5` gives two or six seats.

Under `--include-ui`, a room capture points the table's camera at the image.
The table's buttons cannot then be clicked with `touch:`, so use their keys
(`--press` knows `r` and `s`).

## Known limitations

The plan for several players (split screen and online), per-seat input
and glyph prompts is
[`../planning/engine/minigame-activities.md`](../planning/engine/minigame-activities.md).

- Each pose is one of a few frames that a rig rendered. There is no blend
  between poses, and the motion between them is procedural: a hop, a squash,
  breath and sway.
- A character holds its cards only while it peeks, just after the deal. The
  rest of the time its cards lie on the felt in front of it.
- A character's face does not follow the action with its eyes. Gaze is part
  of the pose.
- The win hop and the lean-in are procedural, so they look the same for every
  character.
- The characters show from the chest up, behind the far rail. They are
  smaller in the frame than the characters in Poker Night, where the table is
  a narrow strip in the foreground.
- The player's character is the same three-quarter art as the others, drawn
  larger at the near corner. The table does not turn it toward the camera
  more than its art does.
- In depth, the characters and cards are flat cards: depth moves them, but
  does not turn them. The names, plates and bubbles stay flat in front, so
  a plate moves a little against its character while the eye drifts.
- The player's own last action has no line on its plate (the nameboard has
  no room under the plate). Its chips and the action bar show it.
- With five or more players across (strangers past the three characters),
  name plates come close to their neighbours.
- All pots share one pile of chips. The label gives each side pot's amount,
  but not who can win it.
- One poker table is drawn on a machine at a time: that of its first player.
- When the presentation runs on real time, a slow frame moves the table on
  in large steps. Recordings use `AMBITION_CARDS_STEP`.
- No person has listened to the sound cues: their shapes and levels were
  measured against the reference recordings.

## Direction

- One currency works in all dimensions. Places can have different names for it,
  with the same price and no exchange rate. Gold is the favoured name (Jon,
  2026-12-18).
- War is the game of Hobford. Its people take a game with no strategy seriously,
  and that is the joke. Poker belongs to the Western world.
- "Cards" is the activity, and the player selects the game. War uses the scene
  and the characters of the poker table (Jon, 2026-12-24).
