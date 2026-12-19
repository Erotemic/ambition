# `ambition_asset_manager` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_asset_manager** — Ambition asset catalog + source/profile policy.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`art_publication`](src/art_publication.rs) | Resolve logical art paths from one accepted publication selection. |
| [`asset_publish`](src/asset_publish/mod.rs) | Publish/install boundary for generated sprite assets. |
| [`bevy_integration`](src/bevy_integration.rs) | Bevy plugin / resource / helper layer. |
| [`content_library`](src/content_library.rs) | Explicit content libraries and their immutable runtime file selections. |
| [`editor_art_refs`](src/editor_art_refs.rs) | Editor-only image references in an LDtk world, cleared before the game loads it. |
| [`exe_bundle`](src/exe_bundle.rs) | The asset tree inside the executable: one file to give a player. |
| [`id`](src/id.rs) | [`AssetId`] — stable logical identifier for an asset entry. |
| [`image_stages`](src/image_stages.rs) | Per-image stage ledger: when an image was demanded, when its decoded pixels reached `Assets<Image>`, and when the GPU copy was prepared. |
| [`kind`](src/kind.rs) | [`AssetKind`] — coarse Ambition-side classification of an asset. |
| [`library_source`](src/library_source.rs) | App-local content sources over Bevy's native, web, and APK readers. |
| [`location`](src/location.rs) | [`AssetLocation`] — where the bytes for a logical [`crate::AssetId`] live for a given [`crate::profile::AssetProfile`]. |
| [`manifest`](src/manifest.rs) | [`AssetManifest`] — the catalog of [`AssetEntry`] records. |
| [`platformer_assets`](src/platformer_assets/mod.rs) | Sandbox-side aggregator for the [`ambition_asset_manager`] catalog. |
| [`policy`](src/policy.rs) | Policy enums for handling missing assets and caching. |
| [`preload`](src/preload.rs) | [`PreloadGroup`] — coarse "load-this-set-up-front" tag. |
| [`profile`](src/profile.rs) | [`AssetProfile`] — the active platform/runtime persona that drives which [`crate::location::AssetLocation`] the resolver returns for a given [`crate::AssetId`]. |
| [`resolver`](src/resolver.rs) | Resolve `(AssetId, AssetProfile)` into a runtime asset location. |

_17 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
