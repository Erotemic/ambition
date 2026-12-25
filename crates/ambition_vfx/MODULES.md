# `ambition_vfx` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_vfx** — Shared visual-effect vocabulary.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`cue`](src/cue.rs) | What an effect tells the player, and the authored look of each meaning. |
| [`fracture_material`](src/fracture_material.rs) | Authored response profiles for fracture effects. |
| [`fracture_pattern`](src/fracture_pattern.rs) | Geometry data for a fracture source. |
| [`fx`](src/fx.rs) | Authored visual effects are named rows. |
| [`ignition`](src/ignition.rs) | Look data and source selection for ignition presentation. |
| [`ignition_art`](src/ignition_art.rs) | The regions of a body's art that supply its fire. |
| [`ignition_leases`](src/ignition_leases.rs) | Current ignition requests from simulation producers. |
| [`lightning`](src/lightning.rs) | The vocabulary of procedural lightning: what a producer asks for, with no renderer attached. |
| [`line`](src/line.rs) | Shared line looks for content validation and rendering. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_vfx`. |
| [`sever`](src/sever.rs) | The cuts a severable source (a sign) has taken, and where the next one goes. |
| [`vfx`](src/vfx.rs) | The visual-effects MESSAGE vocabulary — the presentation-neutral data a simulation system emits to ask for a cue, with NO renderer attached. |

_12 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
