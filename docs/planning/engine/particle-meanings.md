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

- **A module names a cue too**, on the port `ambition.feedback.cue` (`particle_cue`
  in a script). Mary-O's squash and shell modules send `stomp`. The port is open to
  `body_contact`, `boss_conduct` and `technique_execution` entries. The names that
  bosses use are in `ambition_content_modules::cues`. A cue has a strength: a small
  landing and a large one are the same cue.

To add a cue, add it to `crates/ambition_vfx/src/cue.rs` with a sentence that says
what it means, and add its shared row. A test refuses a cue with no row.

## The kinds

Dust is a small round mote that stretches with its speed and shrinks as it fades. Do not let it grow:
dust that grows reads as smoke, and a jump must not look like a smoke bomb. Smoke
is only for a thing that smokes. Stars are for a comic blow. At the lowest quality
every kind is a plain square.

## Open

These still give numbers in code. Convert each one when you work on it.

| Sender | What must be separated |
|---|---|
| Boss modules (`ambition.feedback.burst`) | the sparks in the colour of one boss: fire, serum, spirit fire, gold. Stomps, falls, shocks, rubble, smoke, honey and electricity are cues (`ambition_content_modules::cues`) |
| `HitBurst::HURT` | the red shards of a player that is hit |
| Launch trail, knockout, dizzy stars | these calculate their look from the flight; give the colours to rows |
| Mary-O and Sanic rules | already in data, by event. Move them to rows if a second game needs them |
| Reset (`VfxMessage::ResetEffects`) | arrival through a door uses the reset look; it must have its own cue |
| `Fracture` dust and chips | already in data, by material |

The numbers in the shared rows are a first version. They are not playtested yet.
