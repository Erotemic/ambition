# `ambition_portal2d` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_portal2d** — Reusable, content-free portal mechanic.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`color`](src/color.rs) | Portal pair-linking identity. |
| [`connection`](src/connection.rs) | Each admitted connection owns its map convention (`docs/planning/engine/portal-pair-identity-and-aperture.md`, "The connection owns its map convention"). |
| [`eviction`](src/eviction.rs) | Straddle eviction: a pushout for a plane that moved or closed under a body. |
| [`extension`](src/extension.rs) | The portal domain's extension request adapters: a module's HELD pair of portals ([`HeldPortalPairPort`]), and its lines of light that are no portal ([`LightLinePort`]). |
| [`generator`](src/generator.rs) | Whatever opens portals. |
| [`generator_lifecycle`](src/generator_lifecycle.rs) | Portals a generator opened do not outlive it. |
| [`gun_projectile`](src/gun_projectile.rs) | Compatibility projectile for portal-gun-style placement. |
| [`lifecycle`](src/lifecycle.rs) | Portal lifecycle and persistence policy for placed portals and transit cooldowns. |
| [`link`](src/link.rs) | Explicit portal linking by id. |
| [`messages`](src/messages.rs) | Portal intent and outcome messages. |
| [`observation`](src/observation.rs) | The portals of a room, for geometry observation (GOBS-3, `docs/planning/engine/geometry-observability-and-f1.md`). |
| [`passages`](src/passages.rs) | Publish this tick's pairs and straddlers in core geometry ([`BodyGeometry`]), for a domain that is not the portal's (combat) to tell where a volume is. |
| [`pieces`](src/pieces.rs) | Aperture geometry for portal placement, transit and host carving. |
| [`placement`](src/placement.rs) | Portal-aware geometry and the surface-fit / aperture-crossing decision logic. |
| [`plugin`](src/plugin.rs) | Portal plugin assembly: reusable simulation plus optional portal generators. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_portal2d`. |
| [`rooms`](src/rooms.rs) | Which live room a portal is in, and the portals of each live room (OW1). |
| [`schedule`](src/schedule.rs) | The portal-owned [`PortalSet`] schedule labels (carves, input warp, weapon, transit, room-reset ordering). |
| [`snag`](src/snag.rs) | The snag's geometry: does a body go through an opening whole? |
| [`test_owner`](src/test_owner.rs) | A minimal motion owner for portal tests. |
| [`transit`](src/transit.rs) | Portal-specific transit systems: drive every body and in-flight item through a placed portal pair via the shared [`super::placement::transit_step`] aperture machine, plus the carve / input / ability-suppression guards that make a crossing feel right. |
| [`tuning`](src/tuning.rs) | Runtime-tunable portal feel and convention policy. |
| [`types`](src/types.rs) | Shared portal types, geometry constants, and small helpers used across the portal submodules (placement, transit, presentation, …). |
| [`view`](src/view.rs) | Pure through-portal view geometry. |

_24 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
