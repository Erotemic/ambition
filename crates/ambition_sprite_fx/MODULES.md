# `ambition_sprite_fx` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_sprite_fx** — One sprite, one simple visual manipulation.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`planar`](src/planar.rs) | Prepared planar surfaces and their plane-camera draw bindings. |
| [`prepared_frame`](src/prepared_frame.rs) | The selected sprite frame an entity draws: its raster and pivot, which the plane draw and the mesh draw both read. |
| [`quad`](src/quad.rs) | The quad a mesh effect draws over a sprite: its corners and its transform, from the sprite's size and normalized anchor. |
| [`source_frame`](src/source_frame.rs) | Sample a sprite for subdivision into planar pieces. |
| [`subdivision`](src/subdivision.rs) | Clip convex material in its source coordinates and retain its texture samples. |

_5 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
