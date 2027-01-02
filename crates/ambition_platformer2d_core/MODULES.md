# `ambition_platformer2d_core` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_core** — Content-free deterministic movement and body-state foundation.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`abilities`](src/abilities.rs) | Optional movement/combat capabilities. |
| [`ability_projection`](src/ability_projection.rs) | The body's effective verbs, projected from its base and what live situations contribute. |
| [`applications`](src/applications.rs) | Who owns a contribution to a body: independently revocable applications. |
| [`body_clusters`](src/body_clusters.rs) | Authoritative movement-state components shared by every actor body. |
| [`carried_component`](src/carried_component.rs) | A component a character's body carries from the batch that builds it. |
| [`cast`](src/cast.rs) | Shared swept collision primitives. |
| [`collision_semantics`](src/collision_semantics.rs) | Gravity-relative collision classification and geometry shared by actor movement. |
| [`color_shift`](src/color_shift.rs) | The colours of a look as data: what a catalog row authors and what the HUD passes on. |
| [`config`](src/config.rs) | Coordinate transforms and layer/grid constants. |
| [`confirmed_frame`](src/confirmed_frame.rs) | Host-published boundary between confirmed and speculative simulation frames. |
| [`content_epoch`](src/content_epoch.rs) | Content activation identity and peer-stable content identity. |
| [`control_buttons`](src/control_buttons.rs) | The numbered buttons of a [`crate::ControlFrame`]. |
| [`control_frame`](src/control_frame.rs) | Device-agnostic per-frame control vocabulary. |
| [`crush`](src/crush.rs) | Crushing policy (docs/systems/collision-geometry-and-secondary-physics.md): how hard a moving surface pushes, how a body gives way, and the game's rule for both, merged most specific first. |
| [`developer_powers`](src/developer_powers.rs) | Developer powers (god mode): what the simulation does differently for a developer playtesting the game. |
| [`effects`](src/effects.rs) | Timed numeric effects on a body, each owned by its source. |
| [`frame`](src/frame.rs) | `frame` — the engine-level aperture vocabulary (docs/concepts/movement-collision.md). |
| [`geo_id`](src/geo_id.rs) | Durable geometry identity — `GeoId`/`GeoFaceRef` (docs/concepts/movement-collision.md). |
| [`hit_response`](src/hit_response.rs) | Carved down from `ambition_damage` (FB6b, fighter-brain.md §12.3 route 1) so ONE formula answers both callers: |
| [`input_stream`](src/input_stream.rs) | Versioned per-tick input recordings for replay, trajectories, and desync analysis. |
| [`kinematic_path`](src/kinematic_path.rs) | Declarative movement paths for moving platforms, spike balls, patrol dummies, and scripted hazards. |
| [`layered`](src/layered.rs) | A list shared between worlds, with a layer of its own on top: the room's blocks (or lines) as one shared base, and per world a few of them hidden and a few more added. |
| [`ledge_grab`](src/ledge_grab/mod.rs) | Ledge grab probe, state, and movement-pipeline tick helpers. |
| [`motion_codec`](src/motion_codec.rs) | The movement-policy (`MotionModel`) rollback checksum codec — ADR 0024 §9. |
| [`motion_quality`](src/motion_quality.rs) | Numeric diagnostics for the shape of an authoritative per-tick trajectory. |
| [`movement`](src/movement/mod.rs) | One trusted, frame-aware movement kernel with swappable physics policies. |
| [`navigation`](src/navigation.rs) | The navigation contract: one leg of a route, and the rule that follows it. |
| [`party_controls`](src/party_controls.rs) | Fixed-width participant requests for party travel preferences. |
| [`player_state`](src/player_state.rs) | Reusable player-state vocabulary. |
| [`receipts`](src/receipts.rs) | Receipts: what became of each request an operation's owner answers. |
| [`resources`](src/resources.rs) | The per-actor resource bank: the one mutable authority for every resource a body holds. |
| [`rollback_kind`](src/rollback_kind.rs) | What a rollback registration IS, and the sentence that describes it. |
| [`rollback_registration`](src/rollback_registration.rs) | The engine floor's own rollback declarations. |
| [`room_metadata`](src/room_metadata.rs) | Room metadata and visual profile: authored names and numbers, with no room behind them, so the art crates read them without the world. |
| [`sim_random`](src/sim_random.rs) | RANDOMNESS THAT SURVIVES A REWIND — and it survives by not existing. |
| [`snapshot_impls`](src/snapshot_impls.rs) | `SnapshotState` for this crate's own types — the rollback wire format. |
| [`solid_lines`](src/solid_lines.rs) | A body is not inside a solid outline ([`SurfaceKind::Solid`]): what a portal pair carries of a block when it turns it is that block's true shape, turned, and a walker's box meets it as it is (`docs/systems/portals.md`). |
| [`surface_loop`](src/surface_loop.rs) | Attached loops: a full 360° loop a runner enters from a floor and leaves onto the same floor, as one authored fact. |
| [`walkable_lines`](src/walkable_lines.rs) | A body that walks stands on a slope: the room's surface lines are ground for the ordinary (axis-swept) body too, as one-way floors. |
| [`world`](src/world.rs) | Generated sandbox room data. |

_40 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
