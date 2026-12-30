# `ambition_cutscene_playback` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_cutscene_playback** — Cutscene playback: the native service that plays authored scripts.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`attempt`](src/attempt.rs) | A cutscene's `Attempt` and `Command` beats: the line asked for a result, the way a script's `story_command` with a reply is, and its answer read back. |
| [`input_context`](src/input_context.rs) | The cutscene input context: a playing cutscene captures the seats whose bodies are in its room. |
| [`listeners`](src/listeners.rs) | The roles of a scene look at the one who speaks. |
| [`rollback_registration`](src/rollback_registration.rs) | The rollback rows of cutscene playback. |
| [`script_port`](src/script_port.rs) | The script port for playback: a module asks for a cutscene and, when it asked for a reply, hears when the cutscene starts and ends. |

_5 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
