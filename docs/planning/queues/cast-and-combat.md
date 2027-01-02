# Agent 3: cast and combat

**In hand:** item 13, the old chargen code (no map file).

**Result:** each character on a route can fight, sit, walk and sound like
itself, and a player can read each blow.
**Writes:** `data/characters`, `data/movesets`, boss scripts and modules, the
combat crates, and character art in the sprite renderer.
**Owners:** [combat quality](../game/character-combat-quality.md),
[bosses](../game/bosses.md), [boss design](../engine/boss-design.md),
[hit reception](../../systems/hit-reception.md) and
[chargen look](../game/chargen-cartoon-look.md).

Sizes: S is hours, M is a day, L is more than a day. Time a render before and after
each art change: about 1 minute for a target, 3 at most.

## Bodies and art

13. **Share pictures between the toon people, then delete the old chargen code** (P2,
    L). Measure the growth of the package first.

## Small faults

15. **Small fight faults** (P3, S each): GNU-ton's two roads up cross; a giant that
    walks from the first frame can fail the sync test; effects fade from their first
    frame. See [GNU-ton debts](../game/gnu-ton-fight-debts.md).

## Requests

None.
