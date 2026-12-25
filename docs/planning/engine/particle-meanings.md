# Particle meanings

**State:** OPEN. Jon ruled on 2026-12-24 that the sender names the event, that a
data table gives its look, and that an event can have no particles. The engine
senders use names. The senders in "Open" still give numbers.

**Related owners:** [render, animation and VFX](render-animation-and-vfx.md),
[audio and VFX](../../systems/audio-and-vfx.md).

## The rule

- **The sender names the meaning.** It writes `VfxMessage::Cue` with a
  `ParticleCue` and the facts: position, direction, strength, body height. It
  gives no colour, count or shape.
- **A row gives the look.** The shared rows are in
  `crates/ambition_vfx/data/particle_looks.ron`. A game replaces a row for its own
  rooms in its `particle_looks` source. Mary-O does this in
  `game/ambition_demo_mary_o/assets/data/particle_looks.ron`.
- **An empty row is a decision.** That event has no particles. Use it where a
  sound, a pose or a message already tells the player, as for a conversation.
- **Two events that a player must tell apart are two cues.** Do not use a cue for
  a different event because its look is suitable.

To add a cue, add it to `crates/ambition_vfx/src/cue.rs` with a sentence that says
what it means, and add its shared row. A test refuses a cue with no row.

## Open

These still give numbers in code. Convert each one when you work on it.

| Sender | What must be separated |
|---|---|
| Boss modules (`ambition.feedback.burst`) | foot stomps, body falls, machine smoke, honey, fire, electricity. Machine smoke must use `smoke`, small and slow |
| `HitBurst::HURT` | the red shards of a player that is hit |
| Launch trail, knockout, dizzy stars | these calculate their look from the flight; give the colours to rows |
| Mary-O and Sanic rules | already in data, by event. Move them to rows if a second game needs them |
| Reset (`VfxMessage::ResetEffects`) | arrival through a door uses the reset look; it must have its own cue |
| `Fracture` dust and chips | already in data, by material |

The numbers in the shared rows are a first version. They are not playtested yet.
