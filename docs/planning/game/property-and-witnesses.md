# People see what you break

**State:** the Wet Whistle has it (2026-12-24): Mae sees it, says so, keeps a
bill and stops serving. Anger, the sheriff and the next rooms are open. It is an
item of the [Western queue](../queues/western.md).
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

- `body/property.rs` has the rules. `npc_lives.ron` says which room has an
  owner, what each prop is worth (by the start of its name), the `limit`, and
  between which two story flags nothing is charged. A prop with no worth has no
  owner.
- `BrokenCommitted` says what broke, where, and who broke it. Only a player gets
  a bill, and only when the owner is in the room, alive and near enough to see.
- The bill is in `ResidentWitnesses`: it rolls back and it is saved. The owner
  says a `property.broken` line, or a `property.enough` line at the limit.
- Dialogue asks `resident.is_owed`, `resident.bars` and `resident.can_settle`,
  and prints `owed_to(...)`. `resident.settle` takes the coins, and
  `resident.forgive` ends the bill for work done. Mae offers both.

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

1. **The angry step.** At a second limit, or for the mirror and the piano, the
   owner does what their character says: throws the player out, calls the
   sheriff, or fights. The band stops for a moment.
2. **Someone else did it.** An enemy or a companion that breaks a thing gets the
   blame, and the owner says so. Now such a thing goes on no bill.
3. **Nobody saw it.** Mae finds the broken glass later and does not know who
   did it.
4. **The next rooms.** The inn at Hobford and the shops of the Capital.

## Acceptance

- Done, in `mae_keeps_a_bill.rs`: mugs and the mirror add up, the bill saves,
  payment or work ends it, the Marshal's picture costs nothing, and the brawl of
  the date goes on no bill.
- An owner who is thrown out of patience does one visible thing, and the player
  can put it right afterwards.

## Open choices

- Does the saloon brawl of the first date count? Working choice: no. In a fight
  that the player did not start, the ones who started it owe the bill.
- Do prices of the shops change with what is owed? Working choice: a person
  refuses, and prices stay the same.
