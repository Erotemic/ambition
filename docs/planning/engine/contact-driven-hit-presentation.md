# Contact-driven hit presentation

Status: open follow-up for the shared combat and presentation paths.
Source rechecked at `c903d99e8c2e`, 2026-11-29. The contact mismatch below
remains present; it is an existing planned correction, not a new finding
from this review. No native simulation or performance test ran.

## Ownership

- Character authoring supplies recoil poses, joint limits, and material/visual
  identity. Do not put a contact spark at a guessed point in a damage clip.
- Damage reception decides if a hit connects, if armor prevents interruption,
  and which reaction applies. Simulation controls the launch and hitstun.
- Presentation uses the accepted contact to place the impact effect and select
  the recoil pose. A strike that misses must not produce a contact spark.
  A block or parry can have its own feedback but is not a damaging hit.
- Retain the distinction between effects of a move (a sword trail, charge glow,
  or footstep dust) and effects of its contact with a target.

## Reuse the existing engine paths

The current source retains these owners:

- `ambition_combat::events::HitContact` already contains the contact point,
  normal, time, and target path. `HitEvent::contact_for` checks recipient identity.
  Area hits without a sampled contact can use the existing `contact_on_box`
  approximation. Do not invent a precise contact for a hit that has none.
- `ambition_damage::resolve_body_hit` sets `BodyCombat::struck_height` from
  `-(impact_pos - body_pos).dot(gravity_dir)`.
- `ambition_character_sprites::Recoil::of` selects high, mid, low, or air.
  `ambition_sim_view` already asks for these rows, with fallback clips.
- `ambition_combat::util::emit_hit_feedback` emits the impact, material feedback,
  and sound. It accepts a world-space position and the launch direction.

The completed [typed reaction and action-interruption work](combat-reception-and-injury.md#immediate-consumer-action-interruption)
already resolves status at accepted reception and carries the exact victim
move occurrence that was interrupted. Reuse those results. CR1's
[remaining finalization](combat-reception-and-injury.md#publish-the-reaction-earned-by-this-hit)
must carry this hit's earned reaction separately from retained body timers;
presentation must not reconstruct acceptance or reaction from current state.

## Remaining correction

In `crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs`, the actor
receiver passes `event.volume.center()` as the impact position to
`resolve_body_hit`, but later calls `event.contact_on_box(em.kin.aabb())` for
feedback. A large or offset strike can therefore select a recoil region that
does not match its displayed impact. A sampled contact can also be lost.

The home receiver selects its impact from knockback context or the volume
center. Check that route with the same recipient-contact contract rather
than treating actor feedback as the complete fix.

Resolve one recipient-specific contact before changing the victim pose. Prefer
`contact_for(victim).point` when the event carries a sampled contact in the
victim's chart; otherwise use a representative point from the existing overlap
geometry. Pass the same point to damage reception and feedback. Audit the
other receiver paths for the same mismatch. Preserve the room/portal chart and
simulation-time semantics of the sampled contact; do not derive it from the
camera or rendered sprite. Do not add a goblin-specific resolver.

## Acceptance

- High and low hits against the same body select different grounded recoil
  rows and place their effects at the corresponding contacts, including when
  gravity is rotated. The high/mid/low selection uses the existing body-relative
  height rule, not the artwork of the attacking weapon.
- An airborne hit selects an air reaction or launch appropriate to simulation.
- A whiff or ignored hit emits no damage effect. A blocked or armored hit uses
  the outcome-specific presentation, without forcing an unauthorized stagger.
- The player and NPC paths agree on the contact and the reaction for the same
  physical hit. One accepted hit produces one impact effect, not a sprite burst
  plus an engine burst.

A later presentation enhancement can blend a small local recoil from the
current pose using the contact direction and resolved reaction strength. This
is optional; keep authored stagger and launch poses as the existing baseline.
It must not introduce a second physics response or force a restart of an
armored attack.
