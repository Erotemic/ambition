# `ambition_platformer2d_runtime` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_runtime** — Content-free platformer simulation assembly.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`action_replies`](src/action_replies.rs) | Deliver native action results at the next actor read cut. |
| [`activities`](src/activities.rs) | How a song, a card table or a fight ended, for a story to ask. |
| [`activity_seat`](src/activity_seat.rs) | The claim of one body on one seat of one activity: a card table, a stage, an open panel. |
| [`actor_creation`](src/actor_creation.rs) | Native character construction with declared script-state initialization. |
| [`authored_switch_commands`](src/authored_switch_commands.rs) | Runs commands authored directly on `Switch` entities. |
| [`authored_verdict_timeline`](src/authored_verdict_timeline.rs) | Reconcile the authored-verdict ring with the host's rollback timeline. |
| [`behavior_events`](src/behavior_events.rs) | Typed native facts routed to named methods through the addressed inbox. |
| [`behavior_inbox`](src/behavior_inbox.rs) | One addressed delivery pass for typed outcomes, requests and native facts. |
| [`body_feedback`](src/body_feedback.rs) | Emit movement feedback for every integrated body. |
| [`causal`](src/causal.rs) | Bevy host adapter for `ambition_causal` recording and frame stamps. |
| [`checkpoint_horizon`](src/checkpoint_horizon.rs) | Host wiring for the reset/checkpoint horizon. |
| [`chest_commands`](src/chest_commands.rs) | `actor.open_chest`: a resident opens a chest for its own errand. |
| [`combat_rules`](src/combat_rules.rs) | Project match rules into the live combat tuning. |
| [`combat_schedule`](src/combat_schedule.rs) | Combat-phase schedule plugin. |
| [`content_identity`](src/content_identity.rs) | Immutable prepared-content identity shared by preparation, activation, snapshots, and transactional hot reload. |
| [`death_fee`](src/death_fee.rs) | What a participant's death costs (PLAYER-DEATH, Q174's default): the gate network's insurance takes its fee ([`DeathFee`]) from the wallet, and the coins it took lie where the body was taken until someone fetches them. |
| [`death_look`](src/death_look.rs) | A participant's death, drawn: the game's [`DeathLook`] effect where the body is taken when its death window opens, and the other where it comes back into play (PLAYER-DEATH). |
| [`door_locks`](src/door_locks.rs) | Door locks DL3: the answer to a press on a locked door (`docs/planning/engine/door-locks.md`). |
| [`drawn_ledges`](src/drawn_ledges.rs) | A mount's ledges and slope that follow its art (`CharacterMount::drawn_ledges`, `CharacterMount::slope_follows`) read the row and frame the mount is drawn in. |
| [`durable_save_horizon`](src/durable_save_horizon.rs) | Host installation of the durable save horizon. |
| [`effect_bus`](src/effect_bus.rs) | Apply typed flag, quest, switch, and audio effects. |
| [`extension_composition`](src/extension_composition.rs) | The extension host in the platformer composition (fast-iteration I4). |
| [`external_effects`](src/external_effects.rs) | Defers presentation-only simulation effects until their producing frame is confirmed. |
| [`fall_rescue`](src/fall_rescue.rs) | Create and retire rescue platforms under authored room policy. |
| [`feature_interaction_order_tests`](src/feature_interaction_order_tests.rs) | The `FeatureInteraction` cross-domain order, asserted as the app composes it. |
| [`form_change`](src/form_change.rs) | A special's change of form (`ambition.body.change_form`): the fighter wears another look of its own character, as a conversation's `<<transform>>` makes a body do, through the one wear ([`ambition_combat::wear::wear_look`]). |
| [`gravity`](src/gravity/mod.rs) | Gravity-zone mechanic. |
| [`hud_values`](src/hud_values.rs) | The values of a HUD that a game states as data (`ambition_platformer2d_shared_tangle::gameplay_presentation::hud_file`): the engine's sources, the values of scripts, and the publishing of both. |
| [`ignition`](src/ignition.rs) | Lower body-owned feedback at its existing extension phase. |
| [`input`](src/input.rs) | Device input, participant seating, context claims, and frame publication adapters. |
| [`input_drive`](src/input_drive.rs) | Backend-neutral authored input delivery for simulation drivers. |
| [`input_sampling`](src/input_sampling.rs) | Local input sources that read the body before each new input tick. |
| [`input_stream`](src/input_stream.rs) | Input-stream capture (netcode N0.2) — the one place a session's input is recorded. |
| [`journey_dormancy`](src/journey_dormancy.rs) | The dormant half of a journey (`ambition_platformer2d_actor::body::journey`, `docs/systems/character-journeys.md`). |
| [`live_presence`](src/live_presence.rs) | A placement whose `present_when` changes while its room is live arrives or leaves then. |
| [`mechanism_creation`](src/mechanism_creation.rs) | Correlated native mechanism creation in every body request phase: lifts the platform domain moves, doors, and switches that send a lift or open a door, made together. |
| [`menu_pause`](src/menu_pause.rs) | Publish the pause roster from session admission and simulation authority. |
| [`milestones`](src/milestones.rs) | Reach the story's milestones, and answer the conditions about them. |
| [`mode_scope`](src/mode_scope.rs) | Scoped game-mode runtime for hosted demos/rulesets. |
| [`module_save_road`](src/module_save_road.rs) | The session durable save road of the extension host ([`SaveRoad::SessionDurable`]): a module's session record whose schema says `SaveEligibility::Durable` is kept in the durable world save, and comes back when that save loads. |
| [`movement_fx`](src/movement_fx.rs) | Movement-event presentation facts: translate a frame's engine [`ae::FrameEvents`] (jump/dash/blink/ledge/etc. |
| [`object_behaviors`](src/object_behaviors.rs) | Private reusable behavior instances and bounded directed object calls. |
| [`object_scripts`](src/object_scripts.rs) | The scripts of the placed objects of a room (`RoomSpec::object_scripts`): bound one time in each live room, on the road of `attach_behaviors`. |
| [`obstructions`](src/obstructions.rs) | Crushing (docs/systems/collision-geometry-and-secondary-physics.md): each tick's obstruction facts, one per conflict a body's step reported, in identity order, for the responses (C3 movers, C4 bodies) and diagnostics to read. |
| [`panels`](src/panels.rs) | Open panels (`ambition_platformer2d_world::panels`) as simulation state. |
| [`player_schedule`](src/player_schedule.rs) | Engine-generic per-frame player lifecycle and its host extension slots. |
| [`portal_body`](src/portal_body.rs) | Runtime witnesses for atomic portal body transfer. |
| [`portal_fault`](src/portal_fault.rs) | The visible face of a numeric portal refusal (PSIM-5). |
| [`portal_schedule`](src/portal_schedule.rs) | Portal simulation assembly and schedule placement. |
| [`portal_seat`](src/portal_seat.rs) | What a portal transit means for the body a seat drives. |
| [`portal_world`](src/portal_world/mod.rs) | Apply portal geometry to a room's collision world. |
| [`profile`](src/profile.rs) | Named supported engine profiles: capability contracts, not plugin lists. |
| [`progression_schedule`](src/progression_schedule.rs) | Progression-phase schedule plugin. |
| [`projectile_schedule`](src/projectile_schedule.rs) | Projectile schedule seams owned by the runtime composition tier. |
| [`quest`](src/quest.rs) | Gameplay-core adapter for the generic quest runtime. |
| [`record_seeds`](src/record_seeds.rs) | Script-authored initial records for a body that a native constructor creates. |
| [`removal`](src/removal.rs) | Removal volumes (story mechanics SM7): a stationary Void that consumes what enters it. |
| [`rollback`](src/rollback/mod.rs) | Backend-neutral rollback schema composition. |
| [`room_departure`](src/room_departure.rs) | Leaving a room because the level in it is done: the one road for "go on". |
| [`room_fires`](src/room_fires.rs) | The `fire` commands: a scene lights, feeds, lowers and puts out the fires of its room. |
| [`room_schedule`](src/room_schedule.rs) | Room-transition schedule anchors. |
| [`room_transition`](src/room_transition/mod.rs) | Engine-owned room-transition orchestration. |
| [`runtime_census`](src/runtime_census.rs) | `[census] rooms` — WHICH ROOM IS LIVE, AND WHAT THE CROSSING IS DOING. |
| [`sandbox_reset`](src/sandbox_reset.rs) | The sandbox reset authority and its room-replay consumer. |
| [`schedule`](src/schedule.rs) | Runtime phase order and shared simulation gates. |
| [`script_conditions`](src/script_conditions.rs) | The conditions a script entry asks (`asks`): the engine's one [`ConditionCatalog`], in the live room of the entry's subject. |
| [`session_world`](src/session_world.rs) | Prepared platformer definitions and canonical live session components. |
| [`sim_clock`](src/sim_clock/mod.rs) | Time domain plumbing: clocks (ADR 0010/0011), time-control authority, per-entity proper-time scale, and game-feel tuning. |
| [`sim_core_resources`](src/sim_core_resources.rs) | The engine-generic simulation messages + resource defaults (E5 step 6). |
| [`sim_identity`](src/sim_identity.rs) | Stable simulation identity maintenance and construction diagnostics. |
| [`staged_actors`](src/staged_actors.rs) | The programmatic spawn road (scenario setup, an RL reset, a dev command): a [`SpawnActorRequest`] is built through the construction executor, in the live room it is for, as the row a stager of that room plans (`staged_actor_requests`). |
| [`stocks_match`](src/stocks_match.rs) | Resolve match outcomes and sudden-death entry. |
| [`story_requests`](src/story_requests.rs) | Headless and visible sessions release the same local story requests. |
| [`story_script`](src/story_script.rs) | Room story scripts read simulation facts and request domain actions. |
| [`technique_link`](src/technique_link.rs) | A body's technique binding needs an execution route: a native system that reads its edge ([`NativeTechniqueRoutes`]) or a selected module entry on `technique_use` with its id as the selector. |
| [`trains`](src/trains.rs) | Trains under authored control (story mechanics SM1 cut T3). |
| [`verdict_census`](src/verdict_census.rs) | Diagnostic summary of the existing authored-verdict ring. |
| [`world_facts`](src/world_facts.rs) | Authored-logic domain for durable world flags, sounds and the day clock. |
| [`world_gating`](src/world_gating.rs) | The core's writers of `gate_solids`, registered in one place. |
| [`world_integration_tests`](src/world_integration_tests.rs) | ECS-feature behavior tests. |
| [`world_overlay`](src/world_overlay.rs) | Feature collision-world overlay rebuilt from ECS-owned world geometry. |
| [`world_posts`](src/world_posts.rs) | The committed world road between rollback islands: `post_world_signal`. |
| [`world_schedule`](src/world_schedule.rs) | Cross-domain simulation assembly for world objects, matches, and gameplay effects. |
| [`world_values`](src/world_values.rs) | Named world values: state the durable save keeps and every room reads. |

_84 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
