# Agent 3: cast and combat

**In hand:** item 1, the Mechanical Bull and the Train Robber (no map file).

**Result:** each character on a route can fight, sit, walk and sound like
itself, and a player can read each blow.
**Writes:** `data/characters`, `data/movesets`, boss scripts and modules, the
combat crates, and character art in the sprite renderer.
**Owners:** [combat quality](../game/character-combat-quality.md),
[bosses](../game/bosses.md), [boss design](../engine/boss-design.md),
[contact-driven hits](../engine/contact-driven-hit-presentation.md) and
[chargen look](../game/chargen-cartoon-look.md).

Sizes: S is hours, M is a day, L is more than a day. Time a render before and after
each art change: about 1 minute for a target, 3 at most.

## Characters on the routes

1. **The Mechanical Bull and the Train Robber cannot fight** (P1, M). Both stand on
   Western routes, both are `peaceful`, and a player who hits them gets no
   answer. Give each form a kit: a head-down charge, a punch, a rush, a heavy strike.
   Tell agent 1 if you must move them.
2. **The front of Sybil & Associates, and one desk bell** (P1, M; Jon 2026-12-27).
   The front is flat colour with equal windows. The full specification is in
   [Business](../game/business-dimension.md). Put the bell in `_furniture.py` and use
   it in both shops. The ledges do not move.
3. **Attack poses** (P2, M). These strike while they stand still: the Curator first,
   then Lucy, Genghis Can, the Pulse Voyager captain, the General and the Architect.
4. **The swipe of the void star** (P2, S). It has a strike and no picture of it. Remove
   the strike or draw a flare.
5. **Own sounds for Wolfenstein, then for the Hunny Horror** (P2, M). Both use
   borrowed sounds.
6. **One contact for the recoil and the spark** (P2, M). A large strike can play a
   high recoil with a low spark. See
   [contact-driven hits](../engine/contact-driven-hit-presentation.md).
7. **Telegraphs for seven bosses** (P2, M). Look first: attack marks can already show
   the blow. See [boss design](../engine/boss-design.md).
8. **Fight reports with a real player** (P2, M). Put the fighter brain in the
   player's seat of `fight_discovery`, and run the story bosses.

## Bodies and art

9. **Walks and runs that fit the ground** (P2, M; Jon 2026-12-29). Garrett, Alice and
   the mine party are next. See
   [feet](../engine/feet-that-fit-the-ground.md).
10. **Seats for Bob, Fia and Oiler, and skirts that fold** (P2, M; Jon 2026-12-27). See
    [seats](../../systems/npc-lives.md).
11. **The dyed bow in the icon and the portrait** (P2, M; Jon 2026-12-29). See
    [bow tie](../../systems/costumes.md).
12. **Reaction poses of the hand-made characters** (P2, L). Run
    `scripts/measure/campaign_sheet_gaps.py` first. Do one rig at a time.
13. **Share pictures between the toon people, then delete the old chargen code** (P2,
    L). Measure the growth of the package first.
14. **Small art** (P3, S each): a picture for the ponytail throw (`polygon_bolt`), a
    look for the deputy, a tint for a slowed body, a larger Imperfect Cellular
    Automaton, and signs whose letters reverse.

## Small faults

15. **Small fight faults** (P3, S each): GNU-ton's two roads up cross; a giant that
    walks from the first frame can fail the sync test; effects fade from their first
    frame. See [GNU-ton debts](../game/gnu-ton-fight-debts.md).

## Requests

None.
