# `ambition_audio` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_audio** — Content-free audio data/runtime layer.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`bank_asset`](src/bank_asset.rs) | Provider-qualified SFX bank loading and playback. |
| [`catalog`](src/catalog.rs) | App-local authored-audio catalogs contributed by experience providers. |
| [`content_schema`](src/content_schema.rs) | Authored-content schemas for the audio capability. |
| [`cue_program`](src/cue_program.rs) | Validate authored music and resolve its sources, indices, and layer gains. |
| [`cue_spec`](src/cue_spec.rs) | Adaptive music cues as authored data: the cue graph (sections, layers, states) and the encounter and room bindings that choose a cue. |
| [`library`](src/library.rs) | Authored-audio playback library: typed SFX cue table, lazily-loaded pre-rendered music tracks, SFX channels, and radio requests. |
| [`mix`](src/mix.rs) | Host-supplied mix levels. |
| [`music`](src/music/mod.rs) | Music selection, prepared cue data, and owned native playback. |
| [`music_media`](src/music_media/mod.rs) | Import playback facts and media from one accepted library snapshot. |
| [`music_policy`](src/music_policy.rs) | Authored exits and limits for the native music transport. |
| [`output`](src/output.rs) | Runtime selection of the audio backend and final output side effect. |
| [`render`](src/render.rs) | Provider-relative SFX source resolution and Kira adapters. |
| [`selection`](src/selection.rs) | App-local active audio context. |
| [`sfx_loops`](src/sfx_loops.rs) | Sustained (looping) SFX: a cue held under a key until it is stopped. |
| [`spatial`](src/spatial.rs) | Shared distance mixing for active one-shot and sustained sound voices. |
| [`spec`](src/spec.rs) | Audio data schema: the authored (RON) shapes for procedural SFX and pre-rendered music. |
| [`tune`](src/tune.rs) | Music as a text file of notes, played by the engine. |
| [`tuned`](src/tuned.rs) | Cues that play along with the music: in the chord of the bar, on the beat. |
| [`variation`](src/variation.rs) | Play-to-play SFX variation: alternate takes, pitch and loudness. |
| [`web_unlock`](src/web_unlock.rs) | The host reports the browser audio state. |

_20 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
