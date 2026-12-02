# Kobolds in the Fantasy Dimension

**State:** Proposed settlement direction; character art authored, world and
behavior integration open. Kobolds are a population, not a hostile enemy type.
This does not establish a named town, faction allegiance or plot event.

## Population and roles

Use the same draconic humanoid ancestry for civilians, guards and adventurers.
A settlement should contain ordinary inhabitants as well as the more specialized
roles. Color and wingedness are individual variation, not a caste or a rule
about occupation or disposition.

| Authoring target | Role / intended use |
| --- | --- |
| `kobold` | Resident, traveler, worker or adventurer |
| `kobold_spearman` | Guard, escort, hunter or opponent |
| `kobold_miner` | Mining and stonework; pickaxe and lamp; `work` |
| `kobold_merchant` | Shopkeeper or traveling trader; ledger and pack; `trade` |
| `kobold_shaman` | Local low-magic practitioner; staff; `cast` |
| `kobold_inventor` | Toolmaker, repairer or tinkerer; goggles and wrench; `work` |
| `kobold_winged` | Winged individual; ordinary locomotion and `fly_idle` / `fly` |

All targets expose talk and melee poses and start with peaceful action
metadata. The shared family keeps anatomy, gait, chirality and attachments
consistent while allowing different garments and tools.

## Settlement proposal

A hillside or underground settlement connected to the surface by walkable
paths, with living quarters, a mine or stoneworking yard, a trading space and
an inventor's workshop. The shaman's low magic can coexist with the practical
work of the miners and toolmakers. The existing low-magic Fantasy Dimension
and its imported goods provide the setting; the inhabitants need not have a
single attitude toward the Gate Authority or each other. The winged individuals
should have roles beyond being flying enemies. Not every encounter needs a
joke, a quest or a fight.

## Integration tasks

- Choose the location, scope, and relationship to other settlements; do not
  change the intro's existing routes as a prerequisite.
- Publish the targets and prepare/register actual character packages.
- Assign interaction, work schedules, shops and guard behavior at the actor
  instance level. Avoid species-wide hostility.
- Bind the role-specific clips to the relevant activity states. The clips
  currently describe movement, not mining, trade or spell effects.
- Verify appropriate actor sizes, collisions and locomotion permissions in-game,
  especially flight for winged individuals. No flight physics are authored here.
- Place a mix of ordinary civilians and specialists before creating any quests.

Names, politics, religion, exact geography and the extent of kobold contact with
dragons remain open. The above is a reversible settlement proposal, not new
story canon.
