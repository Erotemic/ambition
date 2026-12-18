# `ambition_platformer2d_interaction` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_interaction** — Live-room interaction reach and body gestures, and the switches a press activates.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`driven`](src/driven.rs) | Every body whose presses are somebody's: the population a press-gated action (a pickup, a throw, a rest, a chest) acts on. |
| [`switches`](src/switches.rs) | Switches: the typed `switch:<id>:<action>:<target>` payload a placed switch carries ([`SwitchActivation`], parsed once at spawn), the queue of presses, their one drain and what each resolved to. |

_2 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
