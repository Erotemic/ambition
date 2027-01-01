# Environmental collision profiles (ECP): remaining work

**Scope:** how a body occupies and touches the room, chosen as data for each
body. The movement kernel stays one kernel. The current rules for slopes,
moving supports and profiles are in
[movement and collision](../../concepts/movement-collision.md#slopes-and-moving-supports).
No gate below is selected by a queue. Start one for a named customer.

**Direction from the maintainer:** a mix of shapes. Keep rectangles as the
first-class default, look first at fighter boxes with separate floor, wall and
ceiling features (an ECB) and at paired feet for four-legged bodies, and leave
round shapes for a later customer. The art must show where a body collides and
is hit. Levels prefer flat platforms and jumpable steps; a ramp that is
authored correctly must work.

## Current authority

`EnvironmentalProfile` has two values. `Rectangle` stands on its full width.
`Paired` gives two foot anchors, a torso and a pitch limit. The catalog states
the profile, preparation carries it, and the body's material record holds it.
The companion dog is its customer.

The kernel owns a profile's pose. `admit_body_righting` admits a turn against
the room before the step commits. `BodyPoseAdmission` is for outside pose
requests and does not prove that a new pitch or shape fits.

## Open gates

| Gate | Work | Accept when |
| --- | --- | --- |
| Paired feet | The feet find contacts on static surfaces in the root chart only. Moving supports and a foot through an opening need their own contact proof | The dog stands on a moving line and across a pair with both contacts on the surface that holds them |
| ECP3, fixed ECB | Scout as the pilot, with fixed floor, wall and ceiling features and a stated solid shape. Alice and Bob check that it is reusable | The same body in Adventure and Smash: ledges, one-way landing and drop, walls, tight passages, fast sweeps, hits, a portal and a scaled body |
| ECP5, slopes as places | A route cannot start or end at an arbitrary point of a slope. `slope_exit` first walks the body to a flat end | Stop, reverse, roam and replan at any slope position, with the same result after the graph is dropped. Then remove `slope_exit` |
| ECP6, foot placement | Optional. Move planted soles and limbs to the ground, inside the reach of the rig | The hit and attach points move with the art; a baked row has a fallback |
| ECP7, changing profiles | A profile that changes with the state, then with the animation. After ECP3 | The sweep covers the old and the new shape; a blocked growth keeps the old one; landing and hitstun times are tuned on purpose |

Cost work, when a profile of a real room shows it: `material_lines` prepares the
support cells before it looks for a nearby line, and it tests every segment of
each nearby chain. Reject first by the bounds of the actual support query (the
root box is not enough for a body in a pair), then by segment.

## Rules for a new profile

- Four rays from the ends of an ECB do not prove that a body fits. State the
  solid shape and sweep it.
- A profile is not a movement law, and it does not depend on who drives the
  body or on the game mode.
- Contact, solid shape, hurt and strike shapes, broad bounds and the picture
  are separate facts from one accepted pose. Do not read them from pixels.
- Do not move the whole picture below its body to hide a gap on a slope, and do
  not tilt a body after the step.
- Two feet are not permission to stand over a gap or on two unrelated objects.
  State the rule for one contact and for none.
- A query that does not support the profile refuses with a diagnostic. It never
  uses a rectangle in silence.
- An animation cannot make a landing, move the root or cancel a drop.
- Navigation uses the same profile and the same kernel, and it does not make
  every line a standing place. Many small lines once made a graph take seconds.
- Rectangles keep their direct sweeps. Compare a flat room before and after.

## Balance on ledges (T1)

A long animal could stand on the tip of one foot. `7941501c46` gives ten
ground animals `Balance` through their gaits. In the simulation a cow
stood on the platform and a bull slipped off when its center passed the edge.
See the balance tests in the movement kernel. Keep this choice in locomotion.
The `Wide` art category also includes vehicles, upright actors and flyers.
