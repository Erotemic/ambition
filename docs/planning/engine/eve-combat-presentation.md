# Eve combat presentation

**State:** OPEN for native review and integration. The authored art, acting, cloth and
three-quarter poses are supplied in `targets/characters/eve_sculpted.py` and
`_eve_prism_fx.py`. This is a presentation task, not a balance change.

**Owners:** [render, animation and VFX](render-animation-and-vfx.md),
[actor power](actor-power-presentation.md),
[contact-driven hits](contact-driven-hit-presentation.md),
[optical camouflage](optical-camouflage.md),
[scene-color refraction](scene-color-refraction.md).

## Look

Eve is light, evasive and observant. Her blows are quick and exact, not large energy
attacks like those of Mallory or Fia. Concealment bends light. It gives no shield, no
teleport, no more reach and no second form. Keep her purple clothes, brown curls, blue eyes
and gold trim. The accents are ivory, soft gold, rose, lavender and pale cyan. They look
iridescent, not like fire. There is no large permanent aura. (The [new kit](../demos/eve-uses-her-invisibility.md) gives her a short
teleport and a decoy. Its rules win over this page.)

| Moves | Accent |
| --- | --- |
| Jab, tilts | Short pointed glints or a narrow arc that follows the hand or foot |
| Dash attack, forward and back air | A wake in the direction of the attack |
| Smashes | Load glints and a short wide fan. No added hit volume |
| Keep Back | A brief fan, then the retreat. Not a shield |
| Slip Past | Narrow ribbons, and later a short trail of poses |
| High Step | A tapered wake below her. Not a flight spell |
| Conceal, Reveal | A small shimmer over the body. The runtime skin owns the opacity |
| Grabs, throws | The pose and the contact effect only |

Rules:

- The move clock drives the accents. They show motion, not a hit.
- The slash from `VolumeSpec.vfx` appears at the active edge, not at an accepted contact.
  Do not use it for a contact spark, and do not draw two large arcs for one release.
- The character must be readable with the accents off.
- Do not change reach, hit volumes, impulses or timing to agree with the art.
- The low sweep, ledge, grab, throw and held-item poses stay in side view. The combat poses
  that use a three-quarter view do not turn the stage. Do not add a rule in the runtime for
  Eve only.

## R1 — first native review

Publish `eve_sculpted` and look at her in the Hall and in Smash: normal and concealed, four
specials, three charged smashes, a hit and a miss, both facings, bright and dark rooms. Use
perspective first, then the other two for order. Decide:

- if the fight idle and fight walk rows are used in play. Do not replace the peaceful idle
  for all scenes;
- if the shorter dress and rear cloak are correct in peaceful scenes. They are an art
  proposal; a separate ordinary look is possible;
- if low kicks, aerials, recovery and quick turns show a gap in the cloth. Do not hide a limb
  with draw order;
- that a cancelled move leaves no glint.

## R2 — motion in the world

`dash_afterimage.rs` copies the drawn picture while a body dashes, with one tint and one time.
Add an authored contribution for an admitted move and its phase. Do not read buttons or a
name. The profile sets tint, time, spacing and count.

- Slip Past: a few pale, short copies. High Step: a tapered trail, not many full copies.
- A copy keeps its pose, facing, place and room. It does not show a movement that did not
  occur. A concealed Eve must not leave an opaque copy.
- Emission stops when the move ends or is cancelled. Copies that exist fade in their room.
- Keep the present rules for ticks, rollback, portals and order. Do not add another dash
  renderer.

## R3 — sparks and sound at an accepted contact

A small ivory core, a few angular shards and a short gold light. A charged smash has a wider
fan. A miss has no spark. A block and a parry have their own effect. Put it at the contact of
the victim, in the correct room. Sounds are light: a cloth snap, a soft chime, an airy sweep.
Only an accepted conceal or reveal plays the success sound.

## R4 — camouflage and the combat accents

The camouflage mask must be the body and the clothes, not the empty area of a strike fan.
Provide a body-only mask or part selection if it is necessary, and draw the glints in their own
slot. If the runtime shimmer replaces the local band, turn the local band off.

**Answered by Jon, 2026-12-29:** a concealment that only changes the look "does nothing in a smash
game". It becomes part of her moves, and a strike or a hit reveals her. The rules are in
[Eve uses her invisibility](../demos/eve-uses-her-invisibility.md).

R1 is first. Refraction is not necessary for this work.
