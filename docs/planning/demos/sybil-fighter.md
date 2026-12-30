# Sybil as a Smash fighter

**Status:** OPEN and **approved** ("Yes for Sybil", Jon, 2026-12-29). (Jon, 2026-12-29: "we also are going to have to design a moveset for Sybil. She's going to get added to Smash.") **Steps 1, 2, 4, 5 and 7 are built** (2026-12-30): *Send Someone*, *You Must Mean Her* and *Quorum* use real copies (`npc_sybil_other`), at most two, and they go when she is launched. Open: the associates that strike (step 3), *Going Up* with a copy that throws her (step 6), the CPU (step 8), and from step 4 the pale look of a copy and what a broken copy costs her.

## Who she is, as a fighter

One woman in many bodies. Her name is the Sybil attack: one actor who shows many faces to a system that counts heads. She owns a firm and is all of its staff. So:

> **She does not hit you. One of her does.**

- **Every blow is struck by an associate** who steps out of her, does that one job, and is gone. The hit is beside her, not on her own arm: good reach, and her own body stays back.
- **Her magic is a faceted gold mask** (Jon's concept sheets). It turns once in the air and a copy steps out of it. It breaks into gold when a copy ends. She does not hold or play with a mask: Jon does not want that as a gesture.
- **She is one mind with one budget of attention.** Each copy that stays out takes some. That is her weakness.
- **Alone she is weak. With two of her out she is a problem.** A foe wins by breaking the copies, or by never letting her set up.

Not like the others: Geppetto pulls strings on puppets, Eve leaves **one** image to trick you. Sybil fights **as a group**, in the open.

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

**Costumes:** the associates' clothes, as skins. The one from the tank too.

**Lines** (placeholders): on a win, "The motion carries." On a loss, "I'll send someone else."

## How to build it

Each step is one commit.

1. **Her fight pictures. DONE.** Her new drawing, `sybil_v2`, has all the rows of a fighter: jumps, ledge, shield, smashes, aerials, grabs, throws, taunt and victory. The poses are Mallory's until step 3 needs others. The associates keep their old sheets (`sybil.py`), which have no fight rows.
2. **She is in the grid. BUILT.** `fighters/npc_sybil.ron`, `movesets/sybil.ron` and the roster in `smash_rules.ron`, after Wren. Every button has a plain blow with its name from the tables above. The boxes are where an associate will strike. Not felt in play yet, and the four specials are only plain moves.
3. **The associates of the attacks. BUILT** (2026-12-30), `sybil_associates_fx`, from the associates' own rigs and their one blow. Each has her job now: the bell, the handshake, the flat hand, the clap, the slate, the moustache, the two who grab, and the four throws. As effects: one short clip for each job from the associate's own rig, drawn beside her on the clock of the move (`Vfx` with `follows`). The gold mask before, gold flakes after.
4. **A copy that stays.** One part of the Smash rules, `smash.stand_in`: a made body of a look of the same character, with a life of one hit and a time. It is the same thing as the image of [Eve](eve-uses-her-invisibility.md) (her step 4). **Build it once.** Rollback state; at most two for each owner; it ends with
   its owner's stock and with the match.
5. **Neutral and side B** on it: the walk, the wait, the echo, the change of places (`transit_body`, and keep each one's facing).
6. **Up B. BUILT** (2026-12-30): two legs of `smash.flight`, each with a thrower (`sybil_thrower`) and a blow that falls (`smash.left_blow`). The plan was: the throw is a push; the thrower is a picture that falls and has a hit.
7. **Down B:** the count reads the places of the owner and her stand-ins at the end of the rings, not at the press.
8. **CPU. BUILT** (2026-12-30), by the `Opening` of the move: *Quorum* with two votes or more; side B leaves a copy when the foe is near, and changes places when a blow comes and a copy is farther away. The plan was: keep one copy waiting behind the foe; use *Quorum* only with two votes or more on a foe; change places when a blow is coming and a copy is farther away. A foe's CPU must break a copy that stands within its reach, about half the time, and else go for her.

**Traps:** which one is she? Her name tag and her percent stay over the real one. The copies are drawn 10% paler with a thin gold edge, or the player loses herself. Four Sybils in one match are 12 bodies: measure that match at step 5.

**In Ambition** nothing changes: she is peaceful, and no conversation gets this kit. If a fight with her ever comes, it can use it.

**Tests:** a copy breaks in one hit and she staggers; never three; the swap at a ledge and in the air; *Quorum* with one, two and three votes, and with a copy broken during the rings; a rewind over a swap; her last stock takes the copies away.
