# `ambition_sfx` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_sfx** — SFX runtime contract for Ambition.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`ids`](src/ids.rs) | Hand-maintained ids for reusable gameplay/presentation SFX. Provider-specific cast, story, and named-content ids belong with their provider/content. |
| [`message`](src/message.rs) | Session-owned SFX requests. |
| [`spatial`](src/spatial.rs) | Sound-emitter geometry and distance attenuation in world units. |
| [`takes`](src/takes.rs) | Takes: the interchangeable recordings of one cue. |
| [`voice`](src/voice.rs) | Which voice a speaker speaks with: the dialogue blip a speaker label or a dialogue id resolves to. |

_5 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
