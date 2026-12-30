# Mallory: kit and probability techniques

**State:** the platform-fighting kit is playable. The art for the probability
techniques is built. No move uses it yet: P1–P4 are open. This is a development
plan. It is not a reason to build a second combat engine.

## Current kit

Mallory is one pick in the Smash demo and ascends during the match. The rule is
in `game/ambition_demo_smash/src/ascent.rs` and `smash_rules.ron`: she starts
as the analyst, her first swing turns her to Malice, and a full Limit turns her
to Heart of Gold for a time. A lost stock starts her over.

- N-B Sensitive Dependence: a double palm. Powered forms can hold to charge it.
- Side-B Divergence: a committed heel kick that advances.
- Up-B Strange Ascent: a rising palm with one recovery for each airtime.
- Down-B Bifurcation: two opposing hit volumes. It is not a reflector.

The moveset owns damage, volumes and movement. The renderer owns presentation.
The aura is never a hurtbox. The base Analyst stays a martial artist without a
chaos field. More narrative power does not mean an unbounded Smash advantage.
Keep the powered melee specials until their replacements are connected.

Open: play all three forms in Smash and tune reach and timing against the drawn
limbs. Check that a two-sided attack hits a victim one time.

## Art that is ready

- Targets `mallory_attractor_seed` and `mallory_probability_vfx`, made with
  `./scripts/regen/sprites.sh --target ...`. Art points along +X.
- Looks `mallory_malice_*` and `mallory_heart_*` in `projectile_visuals.ron`:
  travel and held, five tiers each. The body width sets the nucleus, not the
  full glow.
- One-shot rows `gather`, `release`, `impact`, `split`, `field_open`,
  `field_close` and `redirect`; loops `field_loop` and `ward_loop`.
- Body rows `probability_seed_cast`, `probability_seed_hold`,
  `probability_ward_cast` and `probability_field_cast`.
- Review tools: `probability_review.py`, `probability_choreography.py` and
  `lab.py` in `scripts/dev/combat_lab` (see its README). They do not simulate
  charge, flight, collision or interception.

Do not infer physics from a glowing area. `impact` is a real contact, `split`
is a real branch, and `redirect` is a real interception. Do not show them for a
staged event.

## The three specials (Jon, 2026-12-29)

> Side B is interesting. I like the Mallory direction.

This section decides what P1 to P3 left open. Read from source; nothing was run. All numbers are first guesses: **tune**. Her up special, the butterfly path, is in [the move audit](../demos/move-audit-2026-12-29.md#mallory-strange-ascent-the-butterfly-yes-please).

**One idea for the kit: a small difference grows into a large one.** Her sign is the chaos butterfly, the two-winged line of the Lorenz attractor. Nothing is random: the same input always gives the same result, so it can be learned.

**Which form.** Malice and Heart of Gold have these moves. The Analyst keeps the blows of her body, because she has no chaos yet. Her first swing in a match turns her to Malice, so a player has them nearly at once.

Order to build: **side B**, then neutral B, then down B.

### Side B: Divergence, two of her

**Built** (2026-12-30): the first leg of `smash.flight` has two ways, and `twin` sends the other body. The low way is the plain one. In Heart of Gold the other one does full damage and stays 0.7 s. Her lines curl off at its end (`mallory_lines_fx`). In Heart of Gold the other one repeats her next attack.

- 0.00 to 0.20 s: she leans into the dash, and her outline doubles by a few pixels.
- **0.20 s: she splits.** One goes **low**, straight ahead. One goes **high**, over a foe's head. Both go 210 px in 0.25 s and end 110 px apart in height. Both look the same, both kick (8).
- **The stick at 0.20 s says which one is her:** up is the high one; else the low one. The player knows. The foe does not: her name tag and percent are away until the end.
- 0.45 s: the other one breaks into thin lines that curl off. She is there, and open for 0.30 s.
- A foe can be hit by one and then the other, but the second does only 3.
- **The answer to it:** a shield stops both. A blow at the false one breaks it and the foe loses nothing but the time. A blow at the real one ends both.
- In the air the high way lifts her by 70 px, one time before she lands. On the ground the low one stops at a ledge, and the high one goes over it.
- **Heart of Gold:** both do full damage, and the false one stays 0.4 s more and repeats her next blow.
- **How:** the choice is read once, at the split, so her body has one path. The other is a stand-in (`smash.stand_in`, one part with [Eve's image](../demos/eve-uses-her-invisibility.md) and [Sybil's copies](../demos/sybil-fighter.md)) with the same path mirrored in height, its own hit, and a life of 0.25 s. The paths are curves
  in the move file, not pushes: two pushes would drift apart from the drawing.
- **CPU:** high against a foe who shields or crouches at the edge, low against one in the air; else by turns from its own seed. A CPU foe must pick one of the two as a person would, and not know the real one.

### Neutral B: Sensitive Dependence, two seeds

**Built** (2026-12-30): `smash.diverging_seeds`, with the hold and the line that shows the two ways.

This is P1 and P2 together. The art is ready: `mallory_attractor_seed`, the `gather`, `release` and `split` rows, five sizes for each form.

- **Tap:** two seeds leave side by side, 4 px apart, at 420 px/s. For 0.25 s they are one shot. Then they curl away from each other, one up and one down, faster and faster. Damage 4 each; near her both hit.
- **The tilt of the stick at release** turns the start by 3° at most, and that decides the end: at 0.8 s a tilt of 1° has moved the seeds by about 90 px. A thin line shows the two ways for the first 0.3 s of a hold, so a player can learn it.
- **Hold (0.6 s at most):** larger, 7 each, and the split comes later: 0.4 s.
- They live for 1.1 s. They do not split again, and a shot that is sent back keeps its new owner.
- **How:** the ranged path and charge of P1. The curl is a bounded turn rate that grows with the age of the shot: `turn = k * (tilt ± small) * e^(age * r)`, at most 400° per second. It is a function of the shot's own state, so a rewind gives the same path.

### Down B: Bifurcation, the butterfly that multiplies

**Built** (2026-12-30): `smash.butterflies`. The art is a small Lorenz line (`mallory_fly_fx`).

This takes the place of the two choices of P3. A field that sends shots back can still be a technique of the adventure.

- She sets a small chaos butterfly 40 px before her. It hangs there for 8 s and hurts who touches it (2).
- **Whoever hits it, it becomes two.** They fly 70 px apart, at ±45° to the blow. Each can be hit again: 1, 2, 4, 8.
- **Down B again, eight of them, or the end of the time: all burst.** Each does 4 in a ring of 34 px, and one foe takes at most three bursts (12).
- So a foe who swings at it makes it worse, and she can hit it herself to spread it. Her own seeds split it too.
- **The answer to it:** leave it alone, shield the burst, or **grab** one: that closes it with no harm.
- One set for each Mallory. It ends with her stock.
- **How:** one made object with a generation number from 0 to 3. The two children are made in the same step that removes the parent (the rule of P2). Never more than 8 bodies.
- **The Analyst's** blow to both sides stays as it is.

**Tests:** side B, both ways, at a ledge, in the air, against a shield, and a blow on each of the two; the seeds end at the same place after a rewind and for each tilt; the butterfly gives 2, 4 and 8, never 9, and a grab closes one; the Analyst has none of this.

## P1 — Attractor Seed (powered neutral special)

Make powered N-B a chargeable shot. Base N-B stays a double palm.

- Use the shipped ranged path: `MoveEventKind::Ranged`, `RangedActionSpec` and
  `RangedCharge`. The `polygon_cannon` preset is an example. Do not add a
  second charge meter or dispatcher.
- Add ranged action presets for the powered forms only. Make sure that no other
  attack starts to fire.
- Remove the old damaging melee window, so one use does not pay two times.
- Start with one seed, no gravity and no split. An ordinary tap and an air
  release work. A cancelled charge fires nothing and removes the held visual.
- Give both powered forms the same first Smash budget. Home-game damage stays
  on its own scale.
- The held visual uses the same tier and charge clock as the shot.
  `projectile_visuals.rs` in `ambition_render` has a player charge path with
  fixed looks; make it general, with no Mallory query.
- Calibrate a real muzzle socket. The art rig is not an authority for damage or
  birth.

## P2 — Bifurcation as a projectile behavior

After P1 is playable, add a bounded branch policy in data that other games can
use. First experiment: a well-charged seed splits one time into two weaker
seeds at equal and opposite angles. A tap stays single.

- The split is an authoritative operation of the projectile owner. A
  presentation clock or a script after a terminal hit does not make it.
- Parent removal and child birth are one operation. Choose the order of split
  and contact in one tick, and keep it.
- Children inherit the room, chart, credit, allegiance, move occurrence and
  remaining lifetime. A reflected seed keeps its new owner.
- Children do not split. They share the damage budget of the parent.
- No random critical hits, random homing or identity check in the engine.

## P3 — Down special: interception first, field second

**Decided 2026-12-29:** [the butterfly](#down-b-bifurcation-the-butterfly-that-multiplies). The two candidates below are kept only as ideas for the adventure.

- **Weighted Outcome:** a short forward window that returns projectiles, with
  `WindowTag::ReflectProjectiles`, visible startup and punishable recovery. It
  gives no invulnerability. It does not reflect a friendly shot. An interrupted
  move leaves no reflecting region and no ward.
- **Instability field (alternate):** one field for each caster, fixed in the
  world, with a bounded life. It deflects each opposing projectile one time. No
  movement debuff, random teleport or damage from particles. It can be an
  adventure technique instead.

## P4 — Runtime presentation

Use [actor power presentation](actor-power-presentation.md), not a second
effects engine. Charge, aura, ward and field share a presentation clock, and
the simulation owns their life and strength. Open: the independent field clock,
a release that reads charge strength, trails fixed in the world, and
refraction. Keep the authored fields until the runtime ones work, and then
remove the duplicate glow. Test 2.5DP first.

For each step, inspect one charged release in both directions, at low and high
tier, with interruption, air release, reflection and a room transition. Then
tune from play. Land P1, P2 and P3 separately.
