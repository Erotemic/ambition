# Fighter moves can change bodies in another live room

**P1 · Static review at `f2b3c809fe`** (2027-01-01)

Put Clause in room A and a second actor in room B. Give the second actor the same local coordinates as the first door in A. When the exit opens at a different point, `carry` can move the actor in B to those coordinates in B. Neither actor needs a match team.

## Cause

The Ambition provider installs these moves outside the Smash demo. In `places.rs`, `carry` reads the room for the visual effect. Its target query has no room. `is_foe` accepts every other body if the owner has no team. The call to `transit_body` changes the target directly, before any hit filter. `pull` and `slide` also compare positions from all rooms. In `butterflies.rs`, the list of blows loses the room of each shot and strike. In `stand_in.rs`, `mine` selects copies by `SimId` alone.

## Correction and check

Use the live room of the effect to select bodies, copies and blows before any distance check. End a placed effect if its owner leaves and the effect cannot stay in its original room. Check the door with one local target and one in a second instance of the same room. Only the local target must move. Repeat with a remote shot over a local butterfly.

**Owner** — [Fighters in Ambition](../game/smash-fighters-in-ambition.md)

**Trigger to promote** — Before the next fight with two live rooms.

## Evidence from the repository root

```bash
rg -n 'fighter_specials::install' game/ambition_content/src/provider.rs
rg -n 'fn (carry|slide|pull|is_foe)|transit_body|let mut blows|let mine =|stand_in.owner ==' game/ambition_fighter_specials/src/{places,butterflies,stand_in}.rs
rg -n 'smash.two_doors' game/ambition_content/assets/data/movesets/clause.ron
```
