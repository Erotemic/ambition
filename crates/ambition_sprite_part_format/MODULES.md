# `ambition_sprite_part_format` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_sprite_part_format** — Compile sprite-part metadata before application startup.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`look`](src/look.rs) | Make the full table of a look from its base table and the parts it adds. |
| [`parts`](src/parts.rs) | The published sprite-part wire format. |
| [`worn`](src/worn.rs) | Make the full table of a character that draws from a shared wardrobe. |

_3 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

This crate has no Bevy dependency. Build tools and the live sprite reader use
one set of serde types.
