# Guards and jail

**State:** in the game. Five places have a law: the Authority, the Western capital, Dry Dock,
Brackenford and Castle Godwin. Each law is a row of `laws` in
`game/ambition_content/assets/data/npc_lives.ron`. The code is `ambition_npc_lives/src/law.rs`, and the
check is `the_authority_keeps_the_law`.

You take what is not yours in front of a witness. The word goes to a guard, who walks to you and says:
"Stop! You have violated the law!" (Jon, 2026-12-29). You can pay, go to the cell, talk, or resist. The
cell never makes you wait.

## Rules

1. **Respect the player's time** (Jon's ruling). From the word "jail" to a free player is at most 10 seconds of real time
   if the player wants it. No timer runs in the cell.
2. **No witness, no crime.** The law knows only what somebody saw.
3. The engine owns the mechanism. The game owns each law, as data. A place with no law is the same as today.
4. The property bill comes first. If an owner keeps a bill for a thing, the law does not count that thing too.
5. The law never takes an item, and never blocks a story. It never starts in a scene, or in a story window that the law excuses.
6. Nobody dies of an arrest: not the player, not a guard.

## Decisions

**What is a crime.** Four kinds. A law gives each a fine.

| Kind | Fact | Counted when |
|---|---|---|
| `theft` | `TakenCommitted` (step 1) | the thing is in the law's `goods` table |
| `damage` | `BrokenCommitted` | the thing is in `goods`, and no `RoomProperty` row gives it a worth |
| `assault` | `BodyHitResolved` with a player as the source | the victim is a peaceful resident of a law room, and does not have the offender as its `Fighting` foe. One count for each victim in 5 s |
| `escape`, `resisting` | the law itself | see below |

Trespass is not a kind: a locked door does that work.

**Who sees it.** A witness is a living, peaceful body with a character form in the same live room, not driven by a player, for whom
`sees(..)` is true. The victim of an assault is always a witness. The guards are witnesses too. The nearest witness speaks. If nobody
sees it, nothing is written.

**How word reaches a guard.** If the witness is a guard, the law knows at once. If not, the witness says its line, and the law
knows after `word_seconds` (6, **tune**). No body walks with the news: a messenger can get stuck, and nobody watches it. After that each guard of
the law, in every room of the law, knows the offender by sight. The delay is the player's chance to leave.

**The first blow is a warning.** Below `arrest_at` coins, a guard who sees the offender says a warning, once, and does not come. An
accidental swing in a town is common, so one blow (8) is under the limit (15) and a second one is over it.

**Whose crime is it.** The crime belongs to the body that did it, by its `SimId`, as a bill does. Consequences:
- Player 2 is not wanted for what player 1 did.
- A player who does a crime in a possessed body leaves the crime with that body. A guard comes only for a body that a player
  drives now. If the guard arrests a possessed body, the possession ends by its usual road, the row is closed, and the resident goes back
  to its day with the line "He has never done anything like this." The player lost the body, and that is the price.
- The player's own body is not wanted for it. This is a legal trick, and we keep it.

**Held items.** The player keeps everything. The cell has a sign: "PROPERTY: PLEASE KEEP IT. WE HAVE NO FORM FOR IT." So no item is lost, and
no story item can be locked away. A stolen reward is not taken back either: the fine is larger than the reward.

**The end.** Paid, served and let off all close the rows. Small rows are also forgotten after `forget_hours` with no new crime. When the
rows close, all guards of the law stand down. After an escape the rows stay, with `escape` added.

**Several players.** Each offender has their own pursuit. A guard has one pursuit at a time; the lowest `SimId` goes first. The arrest
moves one body. The clock moves only if there is one player: the shared clock is not one player's to move. With more players the
cut is the same and the clock stays.

## The five laws

| Law | What is its own |
|---|---|
| `gate_authority` | The holding room. The clerk's desk, the cot, and a loose grate out through lost baggage. |
| `capital` | Sheriff Crook, in the story windows that place Crook. The shops keep their own bills. A shop owner can report a bill at its limit. Payment of the fine leaves the bill. |
| `dry_dock` | A deputy and fines only. No cell. The law ends when Gallus is beaten, and his fight is outside the law. |
| `brackenford_watch` | The warden at the inn, and a guard in the cellar. The innkeeper reports an unpaid bill, and the watch adds its own fine. Do not charge two times for the same damage. |
| `castle_godwin` | Osgood and Dunmore. The lever and the trapdoor of the cells are the escape. |

Hobford has no law: its neighbours remember harm themselves. The King's Gaol is story, and not a cell of a
law. Read the story pages of a place before you write a window for it, and do not copy from them.

## Traps

- The provocation of a guard is in the save. If the arrest does not send `provoked: false`, the guard attacks on the next visit.
- `authority_gate_guards` is a friend group: a blow on one provokes all. `law.rs` must own that fight, or the guards fight to the death beside the law.
- The Trooper and the Sentry also act in scenes of `cutscenes/west.ron`, and some guards are erased there. Skip a guard that a scene holds, and expect that one is not there. With no guard in any room, `Wanted` simply lasts until it is forgotten.
- The Trooper is on the upper floor and Bertram on the lower. If the visit finds no route in 12 s, the guard goes back. Never move a guard by teleport.
- Nothing in the capital fights until the player chooses "Resist arrest" or strikes a guard.
- A tick of a settled row can be from an earlier session. Use game hours, not ticks, for `forget_hours`.
- `RoomProperty` and `goods` must not both price one thing. The property row wins.
- Gallery and practice rooms (`gallery`, `practice: true`) have no law, also if a list names them.

## Out of scope

Bounty hunters, disguises, bribes, lockpicks, a skill for sneaking, taking stolen goods back, trials, a law for residents against residents, and a wanted level on the HUD.

## Open

- **Two looks.** The deputy of Dry Dock uses the sheet of the sheriff. The watch of Brackenford talks
  about sleep, and `dwarf_guard` has no row for it.
