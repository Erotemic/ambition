# Sybil as a Smash fighter

**State:** built. Approved by Jon, 2026-12-29: "Yes for Sybil". Her moves are in `movesets/sybil.ron`. The copies are
`smash.stand_in` (`ambition_fighter_specials::stand_in`).

## Who she is, as a fighter

One woman in many bodies. Her name is the Sybil attack: one actor who shows many faces to a system that counts heads. She owns a firm and is all of its staff. So:

> **She does not hit you. One of her does.**

- **Every blow is struck by an associate** who steps out of her, does that one job, and is gone. The hit is beside her, not on her own arm: good reach, and her own body stays back.
- **Her magic is a faceted gold mask** (Jon's concept sheets). It turns once in the air and a copy steps out of it. It breaks into gold when a copy ends. She does not hold or play with a mask: Jon does not want that as a gesture.
- **She is one mind with one budget of attention.** Each copy that stays out takes some. That is her weakness.
- **Alone she is weak. With two of her out she is a problem.** A foe wins by breaking the copies, or by never letting her set up.

Not like the others: Geppetto pulls strings on puppets, Eve leaves **one** image to trick you. Sybil fights **as a group**, in the open.

Her skins (Jon, 2027-01-01): her palettes (`_cast/swaps.py`), and each associate as a disguise. The pictures of her blows use the
same drawings (`sybil_associates_fx.py`).

## The rule of the copies

| | |
|---|---|
| How many stay out | 2, and herself |
| How long | 6 s, or one hit |
| What a copy is | a made body in her sheet or an associate's; no seat, no stock, no percent, no weight for the camera |
| The cost | each one out takes 10% from the damage of her own blows |
| When a foe breaks one | she staggers for 0.15 s, and that place is empty for 3 s |
| When she is launched hard or loses a stock | all of them go |

The bodies that only do one blow of a normal attack are **pictures**, not bodies. They cannot be hit and do not count.

## Specials

| Button | Name | What it does |
|---|---|---|
| **Neutral B** | Send Someone | An associate steps out and walks ahead. At the first foe she hits (5). **Hold** B: she stays where she is put, and from then on does each ground attack that Sybil does, 0.25 s later, at 40% of the damage |
| **Side B** | You Must Mean Her | Sybil dashes and leaves a copy in her place. **If a copy is out**, she changes places with the nearest one at once. A foe who swings at her hits the wrong one |
| **Up B** | Going Up | A copy appears under her, takes her foot and throws her. Press again for a second one, once. The stick leans each throw by 30°. The copies fall and hit who is under them (4) |
| **Down B** | Quorum | "All in favour?" Every Sybil raises a hand, and a ring shows for 0.4 s round each. Then the vote is counted: each foe is hit once for **each Sybil within 130 px**. One vote: 5 and a small push. Two: 11. Three: 20, and the foe is outvoted: a strong launch |

- The first throw of *Going Up* alone reaches the ledge from where a plain up special does.
- *Quorum* with three is the best hit she has, and slow (0.5 s). Its rings tell all the players what is coming.

## Attacks: a job for each associate

| Attack | Who, and how |
|---|---|
| Jab | The **Receptionist** rings the desk bell in your face, two times, then a slap |
| Side tilt | The **Visitor** shakes your hand, much too hard |
| Up tilt | The **Cough** coughs upward, a small green puff |
| Down tilt | A foot under the coat trips you. Nobody looks |
| Dash attack | A **queue** of three runs past, shoulder first. Three small hits |
| Side smash | The **Guard** steps through and stops you with a flat hand. Charge: he signs you in first |
| Up smash | The **Applause** claps over her head. Hits on both sides of the hands |
| Down smash | Two of her sweep out to both sides |
| Neutral air | Four of her, back to back, turn once |
| Forward air | The **Director** claps the slate. The end of it is the good spot |
| Back air | The **Brother** is behind her, elbow first. His moustache comes off |
| Up air | The **Gasp**: both arms up |
| Down air | The one from the **tank**, in her wetsuit, dives feet first |
| Grab | Two of her take an arm each |
| Throws | Forward: handed down a line of two and shown out. Back: the same, the other way. Up: the paternoster lifts you off. Down: the **Mother** sits you down |
| Taunt | "One." "One." "One." They all count, and all are right |

**Her body:** light (0.92), a middling run, a good air drift, small damage from her own hand. In a team or a crowd she is better than in a duel.

**Her body** and her drawing are for all games. In Ambition she is peaceful, and no conversation gets this kit.

Eve's image uses the same `smash.stand_in`. Her last stock and a launch take the copies away. The vote of *Quorum* reads
the places at the end of the rings, not at the press. Her name tag and her percent stay over the real one.

## Open

- The copies have no pale look, so the player can lose the real one.
- A foe that breaks a copy does not stagger her, and the place is not empty for 3 s. Check the 10% cost of each copy too.
