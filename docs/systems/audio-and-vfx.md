---
status: current
---

# Audio and VFX

Audio and visual effects consume simulation facts. Their providers can be
absent in headless mode without changing gameplay outcomes.

## Audio content and ownership

- Providers author named music, SFX cues, voiceprints and encounter bindings.
- `ambition_audio` owns App-local catalogs, selection, mixing, adaptive music,
  web unlock and playback.
- `ambition_sfx` owns shared emitter, spatial attenuation and message types.
- The host supplies settings and a device/backend when available.

The audio content schemas are in `ambition_audio::content_schema`:

| Schema | Purpose |
| --- | --- |
| `music_registry` | Rendered tracks and their asset requirements |
| `sfx_registry` | Procedural sound specifications |
| `music_cue_catalog` | Adaptive sections/layers/states plus room and encounter bindings |

Ambition's cue catalog is
`game/ambition_content/assets/audio/music_cues.ron`. Content preparation
validates references and required audio files. Generated audio is rendered and
published during authoring, not regenerated when the game starts.

## The sound of a new game

`StandardGame` (`opinions/ambition_standard_game`) gives a game what it does not
state: about 25 synthesized cues (`sounds.ron`) and one quiet tune. The rule is
`AudioDefaults` in the audio catalog, so a reload of a pack is completed too. A
game that borrows the resident bank gets no default cue, because a stated cue
wins over a clip of the bank. `silent` in an `sfx_registry` takes one cue away;
`no_audio()` takes them all.

A track can be a text file of notes. `*.tune.ron` (`ambition_audio::tune`) is
rendered when it loads, and a track names it as it names an `.ogg` file:

```ron
(bpm: 84.0, beats_per_bar: 4, voices: [
    (wave: Triangle, volume: 0.22, notes: "C3:4 | A2:2 G2:2"),
    (wave: Sine, volume: 0.16, notes: "E4 G4 C5:2 | - F#4 Bb4 C5"),
])
```

`C4` is one beat, `C4:2` is two, `-` is a rest, and `|` ends a bar. A bar with
the wrong number of beats is refused with its voice and its number.

## Adaptive music

An encounter binding selects music by fight phase or wave. A room binding
selects a state of a cue instead of starting its ordinary `music_track`. Rooms
sharing a cue retain playback when moving between bound states.

States on the same section change layer gains without restarting the track.
Switching sections starts the new section from its beginning. For a continuous
song spanning rooms or combat states, keep those states on the same looped
section and bind each room explicitly. An optional entry state may play a
one-shot section before the normal loop; an encounter can select a different
fight state. See [room music](../recipes/room-music.md).

## Spatial sound

`SfxEmitter` is either global or spatial. Spatial emitters describe a point,
circle or axis-aligned rectangle (`SfxShape`) and an inner/outer attenuation
range (`SfxFalloff`). A listener inside an extended source hears full volume;
gain falls toward zero beyond the inner radius and reaches zero at the outer
radius. World-space sources must use simulation coordinates, not screen
coordinates.

`SfxListeners` contains the local views' listener positions. The shared audio
output takes the **maximum** attenuation gain across listeners rather than
adding gains. A global sound needs no listener; `(0, 0)` is a valid world
position and must not stand in for global audio.

`SfxMix` carries effective user/environment gain. The voice mixer combines it
with spatial attenuation for each playing voice. Do not use a global Kira
channel-volume replacement for SFX, since it would override per-voice gains.
A loop may update its emitter without restarting, and moving listeners update
playing voices. Hosts without an output device may still calculate and record
these decisions for diagnostics.

## One-shot playback limits

The one-shot player limits each cue in each listening space. Sounds with
different cue IDs can share a limit when the emitter supplies a named
`SfxGroup`. Combat uses one group for impact sounds, including the different
materials in one crowd. The player considers audible requests first. In that
set, a higher priority wins, followed by the larger gain.

After a voice starts, its group waits 45 ms before another voice can start.
Each group can hold two voices at once. The one-shot player holds at most 24
voices across all groups. It discards excess requests before clip resolution.
The time limit uses real time, so combat hitstop does not extend it.

Combat uses the longest eligible hitstop on each tick. A room that already
has an impact hold can start a new hold after the current one ends.

## Visual effects

`ambition_vfx` provides presentation-neutral effect messages. Render/content
plugins turn those messages and read models into particles, trails, flashes,
shakes and provider-specific art. Hit/hurt geometry, shield state, movement,
projectile trajectories and action timing remain simulation authority.

A sender names what happened (`VfxMessage::Cue`), and a data row gives its
particles. See [particle cues](#particle-cues).

An effect, a beam or an aura must follow its owner through a portal. Jon: "it
should not be structurally possible to add something into the game that doesn't
work with portals." Draw a line or a polygon with `folded_mesh::FoldedMesh`.

Held rays can carry a set of game-defined damage type IDs. A jump carries
the types of the ray that caused it. The damage receiver publishes the types
with its decision. Ambition uses `ambition.electric` on Scout's lightning
and draws a shock on each body that takes the damage. The shock places
painted bone parts from the `shock_bones` atlas. The atlas uses the same
painters as the Barrow Skeleton. Each chargen spec supplies a head species.
The shock uses its skull with the shared upright skeleton. Catalog tags select
skulls and layouts for other characters. A quadruped has a horizontal spine
and four legs. The effect uses the head landmark when available. Boneless
characters show arcs.

### Particle cues

- **The sender names the meaning** (Jon, 2026-12-24). It writes
  `VfxMessage::Cue` with a `ParticleCue` and the facts: position, direction,
  strength and body height. It gives no colour, count or shape.
- **A row gives the look.** The shared rows are in
  `crates/ambition_vfx/data/particle_looks.ron`. A game replaces a row in its
  own `particle_looks` source.
- **An empty row is a decision.** That event has no particles, because a sound,
  a pose or a message already tells the player.
- Two events that a player must tell apart are two cues. A small landing and a
  large one are one cue with a different strength.
- A module names a cue on the port `ambition.feedback.cue` (`particle_cue` in a
  script). The names of the bosses are in `ambition_content_modules::cues`.
- Dust shrinks as it fades. Dust that grows reads as smoke. Use smoke only for
  a thing that smokes, and stars only for a comic blow.

To add a cue, add it to `crates/ambition_vfx/src/cue.rs` with a sentence that
says what it means, and add its shared row. A test refuses a cue with no row.

Some senders still give numbers in code: `HitBurst::HURT`, the bursts of one
boss on `ambition.feedback.burst`, and the trail, knockout and dizzy stars. A
door that is not an edge exit still uses `VfxMessage::ResetEffects`. Convert a
sender when you work on it.

### Body ignition

`ignition_looks` version 1 defines palettes and appearance bindings in a
content pack. A binding applies to each matching character or prop in a
live room that uses the pack. See [Preview ignition on a body](../recipes/preview-ignition.md).

`ambition.feedback.ignition` version 1 accepts a key, an intensity in 0 to 2,
and an optional look. The Rhai alias is `ignition`. The `boss_conduct` and
`technique_execution` grants apply to the calling body. Keys have 1 to 64
lowercase ASCII letters, digits, periods, underscores, or hyphens. The
lease set holds at most eight script sources per body. A valid request
replaces the intent with the same producer and key. Zero releases that
source. A lease expires after two advancing cuts without renewal. Restore
releases the leases of the restored room and clears its derived fire.

The strongest source selects one look per live subject. On equal
intensities, the producer and key give a stable order. The resolved look
and drawn pose give the renderer its sample and time. The planar and
side-on views use the same body-owned draw. Portal capture can reuse that
draw and clip it for each observer. The simulation can run with the same
requests and no renderer.

## When adding an effect

1. Identify the semantic event or read model that already represents the
   gameplay fact. Prefer that over a second side-effect channel.
2. Author/register the provider's cue or art and publish generated assets.
3. Connect presentation to the existing consumer, preserving headless
   behavior and provider selection.
4. Verify the actual cue/visual in the affected scene. For browser audio,
   follow [web audio testing](../recipes/web-audio-manual-test.md).

Missing or degraded presentation must not alter gameplay, and one gameplay
transition should not cause duplicate sound/event emissions.
