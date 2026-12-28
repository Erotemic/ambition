# `ambition_platformer2d_ldtk` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_ldtk** — LDtk authoring adapter for the platformer world IR.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`contract`](src/contract.rs) | Shared LDtk entity-authoring contract. |
| [`conversion`](src/conversion/mod.rs) | LDtk → Ambition runtime conversion. |
| [`fields`](src/fields.rs) | LDtk field accessors + value parsers for entity instances. |
| [`index`](src/index.rs) | The LDtk project's area table, read from the pure parser's project. |
| [`intgrid`](src/intgrid.rs) | IntGrid layer decoding: grid-cell values → engine collision/water/climbable. |
| [`loading`](src/loading.rs) | LDtk file-loading policy for worlds declared by a `WorldManifest`. |
| [`objects`](src/objects.rs) | The `Object` entity of a map: a use of an [`ObjectTemplates`] row. |
| [`paint`](src/paint.rs) | The painted tiles of a map file, as [`RoomPaint`]. |
| [`project`](src/project.rs) | LDtk JSON deserialization types. |
| [`scenery_file`](src/scenery_file.rs) | A world's `SceneryCard`s, read from `<world>.scenery.json` beside it. |
| [`surfaces`](src/surfaces.rs) | Typed `Surface` authoring primitive: parse, then compile to engine collision. |
| [`terrain`](src/terrain.rs) | Painted terrain: the `Terrain` IntGrid layer lowered to rideable surface chains. |

_12 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
