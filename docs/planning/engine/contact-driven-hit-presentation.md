# Contact-driven hit presentation

**State:** OPEN. The body pose and the effect of one hit can use different points.

## Owners

- Damage reception decides if a hit connects, if armor prevents interruption, and which
  reaction applies. Simulation controls the launch and the hitstun.
- Presentation uses the accepted contact to place the effect and to select the recoil. A
  miss makes no spark. A block or a parry has its own effect.
- An effect of a move (a trail, a glow, dust) is not an effect of its contact.

These parts exist. Reuse them:

- `HitContact` has the point, the normal, the time and the target path.
  `HitEvent::contact_for` checks the recipient. `contact_on_box` is the approximation for
  a hit with no sampled contact.
- `resolve_body_hit` sets `BodyCombat::struck_height` from the impact point. `Recoil::of`
  selects high, mid, low or air.
- `emit_hit_feedback` makes the effect and the sound.

The [hit finalizer](../../systems/hit-reception.md#one-finalizer) carries the reaction
that this hit earned. Presentation must not work it out again from the current state.

## Open

In `crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs`, the strike terms
get `event.volume.center()` as the impact. The feedback later gets
`event.contact_on_box(..)`. Thus a large or offset strike can play a high recoil with a
low spark, and a sampled contact can be lost. The home receiver in `ambition_damage` uses
the knockback point or the volume center.

Resolve one contact for the recipient before you change its pose. Use
`contact_for(victim)` when the event has a sampled contact in the chart of the victim.
Else use the overlap. Give the same point to reception and to feedback, on both
receivers. Do not use the camera or the drawn sprite.

## Acceptance

- High and low hits on one body select different recoil rows, and the effects are at the
  contacts. This is also true with rotated gravity.
- A miss or an ignored hit makes no damage effect. A blocked or armored hit does not force
  a stagger.
- The player and an NPC agree on the contact and the reaction of the same hit. One
  accepted hit makes one impact effect.
