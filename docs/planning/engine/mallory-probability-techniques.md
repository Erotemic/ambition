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

Keep Bifurcation until a candidate is compared in a real match. Do not put
three specials on one binding.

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
