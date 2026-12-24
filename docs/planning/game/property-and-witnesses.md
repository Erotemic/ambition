# People see what you break

**State:** proposed by Jon on 2026-12-24. Not started. It is an item of the
[Western queue](../queues/western.md).
**First place:** the Wet Whistle in Dry Dock, with Mae Calloway behind the bar.
**Owners of the parts:** [breakable
props](../../systems/collision-geometry-and-secondary-physics.md#breakable-props-and-severing) say what broke,
[world facts, observations and
memory](../engine/world-facts-observations-and-memory.md) say who saw it, and
[reactive characters](reactive-characters-and-dialogue.md) say how a person
changes.

**Result:** when a player breaks things near people, the people who see it
notice. The first pieces get a remark. More of them get a person angry, and
they remember it. A player can put it right.

## Now (source, 2026-12-24)

- Nobody reacts to a broken prop. In the saloon Mae fights back only when a
  blow hits her. A film of the broken mirror shows her on the bar with "That's
  it!", because the blows that broke the glass also reached her.
- A broken prop gives the message `BrokenCommitted` (`object`, `room`). It does
  not say who broke it. `CollectedCommitted` and `DefeatCommitted` have a `by`.
- A resident keeps the harm that they saw: who did it and to whom
  (`ResidentWitnesses` in `body/witnesses.rs`). It rolls back and it is saved.
  Dialogue reads it with `resident.distrusts`. This page adds things to it.

## What a player sees

| Damage | Example | What a witness does |
|---|---|---|
| Small | a mug, a chair | Looks, and says a line: "That's coming out of somebody's pocket." |
| More, or a warning ignored | a shelf of bottles, a table | Names the price, and stops selling to the player |
| Large, or something loved | the mirror, the piano | Gets angry: throws the player out, calls the sheriff or fights, as their character says |

- **It has an owner.** The bar belongs to Mae. Another guest can laugh, and the
  band can stop playing. The Marshal's portrait makes Mae smile.
- **It has to be seen.** An empty room has no witness. Mae still finds the
  broken glass later, and she does not know who did it.
- **It is about who did it.** In a brawl, the one who broke the chair gets the
  blame, a companion or an enemy too.
- **Some things are made to be broken.** Crates in a dungeon, targets, and an
  enemy's goods have no owner, and nobody minds.
- **It can be put right.** Pay the bill, help to clean up, or let time pass. No
  person needed by the story becomes an enemy for good because of a chair.

## Items

1. **Say who broke it.** Add `by` to `BrokenCommitted`, from the hit that spent
   the prop. A fall or a trap has no `by`.
2. **Say whose it is.** An optional `owner` (a character id) and a `worth` in
   coins on a breakable prop, and a default owner for a room. No owner means
   that nobody minds.
3. **Who saw it.** A person who can see the prop when it breaks, and can see who
   broke it, keeps a fact beside `HarmFact`: the observer, the owner, the
   source and the worth. Do not put it in `WorldMemory`, which forgets.
4. **What they do.** Three limits in character data (remark, refuse, angry),
   with a line for each, and what the angry one does. Dialogue asks
   `resident.owed <resident> <who>`, and a command settles it.
5. **The Wet Whistle.** Mae's lines, her bill, the band that stops for a moment,
   and the sheriff when the player does not pay.
6. **The next rooms.** The inn at Hobford and the shops of the Capital.

## Acceptance

- In a headless room, the same broken bottle gives a remark with a witness, and
  nothing with no witness.
- An enemy that breaks the bottle does not make Mae angry with the player.
- After the mirror, Mae refuses to sell. Payment ends it. Both are true after a
  save, and two peers agree on them.
- A crate with no owner changes nobody.

## Open choices

- Does the saloon brawl of the first date count? Working choice: no. In a fight
  that the player did not start, the ones who started it owe the bill.
- Do prices of the shops change with what is owed? Working choice: a person
  refuses, and prices stay the same.
