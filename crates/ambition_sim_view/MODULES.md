# `ambition_sim_view` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_sim_view** — Plain-data observation boundary over simulation state.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`affordances`](src/affordances/mod.rs) | What the interact button would do right now. |
| [`anim_index`](src/anim_index.rs) | The actor and boss animation views. |
| [`attack_vfx_view`](src/attack_vfx_view.rs) | Resolved attack-art facts for presentation. |
| [`body_geometry_observer`](src/body_geometry_observer.rs) | Native body and projectile material, from the shared geometry query. |
| [`camera_policy`](src/camera_policy.rs) | The view-owned camera policy adapter. |
| [`camera_scenarios`](src/camera_scenarios.rs) | Deterministic cast-camera scenarios: 2, 3 and 4 bodies on a Smash-sized stage, moved on scripted paths through the real resolver at 60 Hz, and measured in screen-normalized terms. |
| [`camera_snapshot`](src/camera_snapshot.rs) | Pure 2D camera-follow snapshot policy. |
| [`combat_geometry_observer`](src/combat_geometry_observer.rs) | The combat read model's geometry, for observation ( `docs/systems/developer-tools.md`). |
| [`combat_geometry_view`](src/combat_geometry_view.rs) | Body-generic combat geometry for observers. |
| [`control_prompt`](src/control_prompt.rs) | `ControlPrompt` — the read-model of "what does each on-screen control do right now, and what is it called," for whatever currently owns input. |
| [`defense_view`](src/defense_view.rs) | Presentation-facing semantic causes of body untouchability. |
| [`dialog_view`](src/dialog_view.rs) | `DialogView` — the dialogue overlay's per-frame read-model (recon C3). |
| [`facts`](src/facts.rs) | The observation-boundary staging ground (E4): small sim-resolved view resources presentation consumes INSTEAD of querying live sim components. |
| [`geometry_inspection`](src/geometry_inspection.rs) | Room and subject context for read-only geometry reports. |
| [`interaction_reach_observer`](src/interaction_reach_observer.rs) | What a body's interact press reaches, for observation ( `docs/systems/developer-tools.md`). |
| [`live_room_rows`](src/live_room_rows.rs) | One view row per authored ID and live room. |
| [`local_view`](src/local_view.rs) | Per-observer presentation state for one local simulation view. |
| [`passage_view`](src/passage_view.rs) | What the passages through doors and gates look like this tick (`rooms::passage`): presentation reads these, never the passage. |
| [`pose_view`](src/pose_view.rs) | Per-body presentation POSE read-model for player-bodied entities (E4). |
| [`presented_pose`](src/presented_pose.rs) | Presentation-time body poses sampled from tick read-models. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_sim_view`. |
| [`squash_view`](src/squash_view.rs) | Which bodies a pinch has squashed, and how flat (crushing C4/C6): the read model presentation draws a flattened body from, keyed by the body (a player's picture is its body) and by its feature id (an actor's picture is a visual of that id). |
| [`status_facts`](src/status_facts.rs) | Which statuses a body holds, for presentation. |
| [`talking`](src/talking.rs) | Which bodies are seen to speak now. |
| [`tall_mount`](src/tall_mount.rs) | The big body under another one, for what is drawn beside the upper one. |
| [`trail_snapshot`](src/trail_snapshot.rs) | Trail geometry captured on the presentation clock. |
| [`view_index`](src/view_index.rs) | `FeatureViewIndex` resource and the per-frame rebuild pass. |

_27 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
