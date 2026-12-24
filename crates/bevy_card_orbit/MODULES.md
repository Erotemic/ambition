# `bevy_card_orbit` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**bevy_card_orbit** — Orbit a 2.5D camera to inspect the scene's layering and depth.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|

_0 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._

The crate has no game dependency. Each host owns its camera's pose: it marks
a camera with `CardOrbitCamera`, and composes the holder's `CardViewOrbit`
after `CardOrbitSystems`. Hosts: `ambition_render`'s card view
(`card_view::orbit`) and `bevy_cards`'s `spatial` table.
