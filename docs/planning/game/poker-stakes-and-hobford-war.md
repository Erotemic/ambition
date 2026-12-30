# Card tables: poker stakes and War for Hobford

**State:** P1, P2 and P3 are BUILT (2026-12-23) in `game/ambition_tables`. The
system doc has the current behavior: [`docs/systems/card-tables.md`](../../systems/card-tables.md).
The gap table and the phases below are the plan as it was written. P0 (what
money means) stays open in systemic progression.
**Related:** [minigame activities](../engine/minigame-activities.md) owns the
engine lanes for poker (seats, views, the table in the simulation, online
play; phases MG0 to MG7). [Systemic progression](systemic-progression.md) owns
what currency means in the game (its state is OPEN). The system doc for today's
table is [`docs/systems/card-tables.md`](../../systems/card-tables.md).

**Commands:** `poker.sit` and `poker.leave` exist today. Commands in the phases
are marked *(proposed)* and do not exist yet.
**Provenance:** drafted 2026-12-18 by a small model, Qwen 35B class
(`qwen4-35b`; the runtime names it `qwen-dual-192k-f16-vision`). A stronger
model should reconsider the decisions here and change any of them that fits
the maintainer's intent better. The phases are proposals, not rulings.

## Goal

A card table is a real place in the game with real consequences. A player can
win chips, keep the winnings, and spend or bet them again. Hobford gets its own
card game, War, and poker keeps its home in the Western world.

Measurable form: one conversation line sits the player at a table; the table's
result changes what the player carries; the change survives a save and the next
load.

## What exists (measured 2026-12-18)

| Surface | State |
| --- | --- |
| Poker engine | `crates/bevy_poker_core` (Hold'em rules, computer personalities) and `crates/bevy_cards` (presentation, input, viewers). MG0 and MG1 of [minigame activities](../engine/minigame-activities.md) are done. |
| In-world poker | `game/ambition_cards`: `poker.sit <table>` opens a table over the game in cutscene mode. Tables live in `game/ambition_cards/assets/data/tables.ron`: `wet_whistle` (Fia, Galwah, Card Shark) and `wet_whistle_friendly`. |
| Story hook | Elias in the frontier town (sandbox world, `dialogue/sandbox/frontier.yarn`) offers "Deal me in", which runs `poker.sit wet_whistle`. His dialogue reads `poker.wet_whistle.won` afterwards. |
| Results | A session ends in flags only: `poker.<table>.played` plus one of `.won`, `.lost`, `.left`. Chips are table-local constants (for example a 1000 stack). The system doc lists the gap plainly: "The table has no stake in the player's wallet. A win changes only flags." |
| Card characters | The character catalog carries poker table talk for characters (`poker.won`, `poker.all_in`, and other occasions), and `card_shark` sits as a computer player. |
| War | Nothing. No rules, no art, no content. |
| Money | A body has a wallet (`BodyWallet`), shops charge it, and `wallet.can_afford` reads it. The poker table does not use it. (Corrected 2026-12-22; P0's storage question is answered.) |

## Gaps

**C1 — Stakes are fictional.** Poker stacks come from `tables.ron` and
disappear when the table closes. There is no purse for a player to carry, so
winning changes dialogue flags and nothing else.

**C2 — The poker hook lives in the sandbox.** The frontier world has the Wet
Whistle saloon as generated architecture, but today's playable sit-down is
authored in the sandbox world's frontier dialogue.

**C3 — `bevy_poker_core` is Texas Hold'em only.** It owns blinds, betting
rounds and side pots. War is a different game: no betting, a shared pile, and a
simple reveal-and-take loop. War needs its own rules core; the poker engine is
not a card-game framework and must not be stretched into one for this.

**C4 — Hobford has no card culture.** The Western world owns Hold'em through
the Wet Whistle. Hobford, a quiet fantasy valley, has no table of its own.

**C5 — Currency semantics are undecided.** What one unit of money is, what it
is called, and how much things cost belong to
[systemic progression](systemic-progression.md), which is OPEN. A purse phase
needs that answer, even a small one.

## Maintainer direction (2026-12-18, conversation)

These points are recorded as provisional direction, not rulings:

- One mechanically universal currency, with different colloquial names across
  dimensions (gold coins in one world, doubloons in another; the same price).
  No exchange rates. Gold is the favored name.
- Hobford keeps simple card games. War is the leading candidate: the party
  takes a game with no strategy depth seriously, which is funny.
- Poker keeps a stronger cultural association with the Western world.
- 52 Pickup, if it appears at all, is a dialogue joke, not a minigame.
- Rummy comes later, and only if a real customer needs a second social card
  game. It is a second rules engine, not a config row.
- The economy may break on purpose in the late game. Money is a means of
  progression, not a scarcity to guard forever. This is a direction note for
  the economy work; it is not scope here.
- Hobford card culture is a new authored choice. The story repository owns
  whether it becomes canon; the Hobford resident sheets are delegated working
  material, not settled casts.

- 2026-12-24, Jon: turn "poker" into "cards", with the game selected and poker
  as one game to select. Rummy or other card games come later. War uses the
  poker table's scene and characters.

## Phases

Order: P0 first. P1 and P2 are independent after P0. P3 needs P0 and the phase
it builds on.

**P0 — Decide the minimal purse.** One decision, written into
[systemic progression](systemic-progression.md): what one unit of currency is,
where the purse lives (a player component in the simulation, saved with the
run), and who may read it. The purse is deliberately small: a number and a
history of gains and losses, not a shop system.
*Done when:* the decision is recorded in the economy plan, including the
currency's name, and the storage choice names the save path.

**P1 — Poker stakes.** `poker.sit` takes a buy-in from the purse and refuses
when the purse is short; closing the table settles chips back into the purse.
The settle is a confirmed world operation, per D8 of
[minigame activities](../engine/minigame-activities.md), not a flag write from
`Update`. The existing flags stay: Elias's dialogue keeps working. Tables keep
their `tables.ron` stacks as the buy-in amount.
*Done when:* a win at `wet_whistle` persists into a save and the next load; a
second sit stakes the new balance; `poker.wet_whistle.won` still reads true in
the Elias dialogue.

**P2 — War rules core.** A new engine crate, for example
`crates/bevy_war_core`: the rules of War (split the deck, reveal, war on
ties, win the pile) with a seeded shuffle and no `thread_rng`, because
[minigame activities](../engine/minigame-activities.md) D5 shows the
determinism rules a simulation core must meet. No betting UI. The presentation
reuses the card drawing and seat machinery where those pieces exist; where
they do not, War draws its own minimal table. The in-world seat follows the
activity-claim pattern of D1, not today's cutscene mode: the world keeps
running and the seated body stays in the world.
*Done when:* a headless game completes against a computer opponent with a
seeded deck; a player can sit at a War table in the world without the world
freezing.

**P3 — Hobford's table.** Hobford gets a card culture around War. An Hobford
resident offers a game of War from a conversation, through a command such as
`war.sit` *(proposed)*. War is Hobford's game; poker is the Western game.
Which resident hosts, and what the town says about its game, is a story
decision: propose it to the story repository, do not settle it here.
*Done when:* a player in Hobford sits at a War table from a conversation line,
and a villager's dialogue refers to the table afterwards, as Elias's does for
poker.

## Open: a way out that a player can see (Jon, 2026-12-29)

> "There seems to be no way to exit 'war' in the tavern. That needs to be easy on gamepad and on mouse / keyboard
> and on touchscreen."

**Status:** Not built. The cause comes from reading the source (static, 90%). Nothing was run.

### The cause

A way out exists, but the table does not show it. Commit `800acc0b02` moved it into the pause menu: Escape or Start,
then the row "Leave table". It also took away the table's Leave button and its keys.

- The table shows only a small button "Menu" at the top right (`crates/bevy_cards/src/ui.rs`, `WayOut::HostMenu`).
  The word does not say that the way out is there. No key or pad button is named on it, because `Control::Menu` has
  no binding, and `name_the_controls` names only controls that have one.
- `bindings_beside` (`game/ambition_cards/src/controls.rs`) removes each binding for `Control::Leave`. So L and Select
  do nothing at a card table, but they do leave a band (`game/ambition_rhythm/src/tavern.rs`, `LEAVE`).
- Beside "Menu" are a speed button and "Skip >>". For War and rummy in the world they do nothing:
  `press_at_the_table` (`game/ambition_cards/src/in_world.rs`) drops both unless the game is poker. So a player who
  tries the buttons learns that they do not work.
- War is long, so the player seldom reaches the end panel, which does have a "Leave the table" button.

The simulation is correct: `war.rs` stands a player up on `ActivityPress::LEAVE`, and the house plays the pile.
Do not change it.

### The result

The same way out at War, rummy and poker, in the world and at the launcher's table:

| Device | To leave |
|---|---|
| Mouse, touch | The button **Leave**, always at the top right |
| Keyboard | L. Or Escape, then Enter: the pause menu opens with "Leave table" selected |
| Pad | Select. At War and rummy, East (B) also. At poker, East folds, so it does not leave |

- The button shows the key or the pad button of the device that the player holds. On touch it shows only the word.
- **Two presses while a game is in progress.** The first press changes the label to "Leave? Press again" for 3 s. At
  poker, with chips in the hand, it is "Fold and leave? Press again". The second press leaves. When the game is over,
  one press leaves.
- "Menu" stays beside it, for the rules and the settings.

### Steps

1. **Draw both buttons.** In `ui.rs`, `WayOut::HostMenu` draws `Control::Menu` and then `Control::Leave` ("Leave"), with
   Leave at the outer edge. Leave is at least 48 px high and 96 px wide on every scale, for a finger. The row already
   stays in the safe area (`fit_to_safe_area`).
2. **Bring the keys back.** In `bindings_beside`, remove the condition on `Control::Leave`, so L and Select work. The menus
   still win: a key that a menu uses is removed as before. Give the function the open game (`TableGame`), and add a
   binding of East to `Leave` when the game is not `Holdem`. Correct the comment there, and the last assertion of
   `the_menus_keep_their_buttons`.
3. **Ask once.** Put a component `LeaveAsked { until: f32 }` on the viewer (presentation only, real time, not rollback
   state). Where `ui.rs` turns `Control::Leave` into `TableCommand::Leave`, the first press sets it and the second sends
   the command. Any other control of that viewer clears it. The pause menu's row does not ask: it already takes two
   presses.
4. **Hide what does nothing.** Add `paced: bool` to the session's spec, default `true`. `war_spec` and `rummy_spec` in
   `in_world.rs` set it to `false`, and `ui.rs` then does not draw Speed and Skip.
5. **Escape, then Enter.** When a player at a table opens the pause menu, "Leave table" is the selected row. Check first
   where the row is now: `with_activity_rows` puts it in the System page, and I did not check which page the menu opens on.
   With activity rows, open on that page. This applies to the cube, the grid and the shell's pause menu.
6. **Correct the page** [card tables](../../systems/card-tables.md): the table of controls and the part on the pause menu.

Steps 1 and 2 are sufficient to leave War on each device. Do them first, in one commit.

### Tests

- In `controls.rs`: L and Select are bound to `Leave` for each game. East is bound to it for War and rummy, and only to
  `Fold` for poker.
- In `bevy_cards`: one `Leave` press sends no command, a second one within 3 s sends one, and a second one after 3 s
  sends none. With the session over, one press sends it.
- In `game/ambition_app/tests/tables_in_the_world.rs`, extend `each_player_at_a_war_table_has_a_table_and_turns_its_own_card`:
  one of two players leaves with the button, the other still plays, and the first can walk.

**Done when** a player at War in the inn can leave with the button, L, Select and B, and the button names the right one.

## Open questions

- **Which Hobford resident hosts War.** Candidates come from the resident
  sheets and the adventurers roster; the story repository owns the answer.
- **Do War stakes exist in Act Zero**, or is the first table for flavor only?
  Flavor-only War does not need P1, which makes P2 the shorter path to a
  Hobford table.
- **War versus MG2.** MG2 removes cutscene mode from poker. P2 should land on
  the activity-claim pattern from the start rather than reproduce cutscene
  mode; decide at P2 start whether MG2 has run or P2 builds the pattern itself.
- **The currency name.** Gold is favored; the decision is P0's.

## First measurement

Before P2, estimate the War build honestly: count what a new rules core needs
against `bevy_poker_core` (deck, shuffle, reveal loop, a winner) and what the
presentation needs that does not exist yet (table scene, chips or piles,
controls). Record the estimate in this plan. If the reusable pieces turn out
to be most of the table, P2 shrinks and the phase order may change.

## Out of scope

- Rummy and any further card game. Deferred until a customer needs one.
- A general card-game framework. The extraction work belongs to MG6 and MG7 of
  [minigame activities](../engine/minigame-activities.md).
- Economy balance, gems, valuables, shops and pawnshops. Those belong to
  [systemic progression](systemic-progression.md) and its future economy
  plans. This plan's purse is the seed they grow from, not the economy itself.
- Poker online play, split-screen and rollback. Those are MG2 to MG5.