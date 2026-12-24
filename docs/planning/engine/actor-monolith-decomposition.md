# Actor residual-kernel decomposition

**2026-10-26 review boundary:** D33's carve receipts describe historical and current
implementation work, not a permanent prerequisite for reconsidering package names or using a
non-rollback game profile. The actor crate is now `ambition_platformer2d_actor`.
The name describes its body, control and action responsibility; further carves remain valid.
Keep content-owner identities stable across source-only renames. Crate merges require higher evidence than a
successful carve; see [ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md) and
[architecture reassessment](architecture-reassessment-and-composable-multiplayer.md).
**Scope:** the rules for carving responsibilities out of
`ambition_platformer2d_actor` (track D33), the carve safety map and the
exit condition.
**Doctrine and target authorities:** [engine architecture](architecture.md).
**Packets:** [ownership migration packets](actor-monolith-work-frontier.md).
**Priority:** [the work queues](../queues/README.md).

## Goal

Keep a coherent body, control and action execution kernel. Move session
restoration, preparation, world-object behavior and content integration to
their owners. The residual crate is not the only mixed container: `combat`,
`characters`, `core` and `runtime` also hold mixed responsibilities.

## Current graph

Measure the intra-crate module graph with:

```bash
python3 scripts/measure/measure_kernel_module_graph.py --scc --cuts --edges 80
```

The module graph is a DAG after the October 24 vocabulary and ability cuts.
The session lifecycle and room-crossing policy now have a separate owner,
`ambition_platformer2d_session`, above the actor kernel. Publication and runtime
call that owner directly. The actor kernel has no production dependency on it.

The remaining work is responsibility separation. Keep device input and global
schedule assembly at runtime. Control owns participant input and held-frame
history. Move the remaining cross-domain adapters to their owners. Keep accepted
control, body custody, body motion, and action execution together. A dependency
on a lower domain is valid when the kernel needs that domain's facts.

The instrument counts textual `crate::<module>` paths inside one crate. It
misses many imported names, cross-crate dependencies, shared writers, message
timing, plugin prerequisites, macros and re-exports. Use
`scripts/measure/module_graph.py --crate ambition_platformer2d_actor` to
inspect `use` edges as a second view. The generated ECS and Cargo indexes
show system registrations and declared/resolved crate dependencies, but the
resolved Cargo graph is feature-unified across the workspace. A consumer's
closure still needs its own check. A lower SCC count is evidence, not a goal.
Keep a cycle only when its shared invariant is stated.

## Landed carves

- Settlement state and the corrected actor-spawn extraction
  (`ambition_platformer2d_actor_spawn`, builders only). Do not move live actor
  views, provocation, fighter-ladder projection or dismounted-rider rebuild back
  into spawning. The crate boundary and construction behavior tests hold this split.
- `ambition_conversation`, `ambition_encounter_features` and
  `ambition_abilities` (the wielded kit, the gravity grenade, traversal verbs and
  the shared cooldown).
- Checkpoint restoration and establishment live in `session::checkpoint`;
  `ambition_shrine` owns the rest interaction only (K3), and since
  2026-12-05 is an optional domain above the session that
  [the core does not name](capability-and-runtime-composition.md#optional-domains-are-customers-of-the-core).
- Actor construction planning is its own crate, `ambition_platformer2d_construction`
  (K6); placement lowering lives in its `placements` module.

## Deliberately not carved

- `possession` (`control::possession`), `teleport`, `trapdoor` and `flyline`
  (`abilities/traversal/`) are control authority. The runtime registers their
  systems, and `body_custody`, `control::authority` and
  `control::input_systems` use them. Moving them would rename the coupling.

For [semantic authorability](semantic-authorability.md) (SA7), prioritize
carves that remove caller obligations, hide private implementation, establish
real ownership or produce a measurably cheaper comprehension/verification
path for an actual customer. A large file is a candidate for inspection, not
a defect by itself. Prefer meaningful internal module boundaries before a
new crate where dependency or ownership separation is not needed. Preserve
the existing K receipts and rules below; no file-size or crate-count ratchet.

## Rules for every carve

1. **One packet, one ownership claim.** Separate a correctness fix from the
   mechanical move that follows it. List non-goals.
2. **The old internal path disappears.** Move consumers to the owner. Do not
   keep internal re-exports to avoid editing imports. A curated public facade
   re-export is a different, deliberate thing.
3. **State and lifetime travel together.** For each moved value, account for
   construction, writers, scope, retraction, rollback and checksum,
   reconstruction and observation. An unknown writer or lifetime holds that part
   of the packet.
4. **Preserve behavior and wire identity in a pure move.** Keep wire IDs and
   encoded meaning. A format change is a separate reviewed commit.
5. **Preserve scheduling semantics.** Record phase membership, ancestor gates,
   ordering, deferred flushes and the population that runs. Startup checkpoint
   restore must not move under a gameplay gate.
6. **A carved crate never depends back on the monolith.** Cargo forbids the
   production edge; the workspace policy also forbids the dev-dependency edge,
   which would drag the monolith's closure into the carved crate's tests.
7. **Put integration above the domains it joins.** For example, `interact`
   owns the interaction fact and asks a dialogue port for the dialogue fact, so
   `features` names no dialogue type.
8. **Tests witness consequences.** Use a production-path behavior fixture plus
   an absence or external-consumer fixture. A zero-test filtered run is not
   acceptance.
9. **Refresh citations in the same commit.** Update absence contracts (see the
   safety map), policy arguments and source citations for moved code.

A host that avoids a direct monolith dependency is a goal, not a ratchet. The
monolith still reaches the host through `ambition_platformer2d_runtime`.

### Edge dispositions

When a packet reviews a monolith edge, give it one disposition:

- **KEEP_DIRECT:** the consumer legitimately depends on this lower domain.
- **MOVE_AUTHORITY:** move behavior, state and installation together.
- **MOVE_ADAPTER:** keep the integration but move it to the integration owner.
- **GROUP_PACKAGE:** an internal cycle is part of one authority.
- **HOLD:** a named proof prerequisite is missing. No generic callback stands in.
- **REMOVE_AFTER_REPLACEMENT:** delete an obsolete projection only after its
  replacement covers every customer.

Standing examples: interactive objects reading `ActingParticipant` and
perception reading `ProjectileAllegiance` are KEEP_DIRECT. Session assembling
world and physics services is ordinary composition. `ActiveContentBinding`
stays with session; it is not a reason to add world IDs everywhere.

## Target package and integration boundary

Keep `ambition_platformer2d` as the public game-facing facade.
`ambition_platformer2d_runtime::PlatformerEnginePlugins` already composes
plugins and simulation phases. Do not add a second plugin-assembly crate.
Separate two kinds of integration work:

| Layer | Owns | Must not own |
| --- | --- | --- |
| `ambition_platformer2d_runtime` (exists) | Profile selection, installation, public phase ordering, schedule policy | Body algorithms and every feature transaction |
| `ambition_platformer2d_integration` (candidate) | Cross-domain simulation adapters and coordinated room-publication operations | General service lookup, named game content, domain state machines |
| `ambition_platformer2d_session` | Session construction, checkpoint admission, restoration, retirement, and room-crossing policy | Body algorithms, item transition rules, or publication receipts |
| Actor/body kernel | Accepted control, body custody, movement and action execution | Host load covers, checkpoint routing, content publishing |
| Construction, world, session, item and combat domains | Each domain's facts, transitions, validation and rollback state | Knowledge of the higher integration crate |
| Game providers and hosts | Selected content and device/presentation work | Engine-domain algorithms |

The name `ambition_platformer2d_integration` is **proposed**, not a crate
to create before it has a real owner packet. A catch-all engine crate
would not make the responsibilities clearer. Keep integration code in the
existing runtime where that is the narrowest present owner, then add the
integration crate **only if** the room-publication move gives it a stable
independent implementation and dependency direction. **It did (K4 step 3,
2026-10-22), and the crate is named for that one packet,
`ambition_platformer2d_publication`, not for the layer: a second packet
that belongs at this level earns its own crate or a deliberate rename.**

The target dependency direction is host/provider -> runtime -> integration
-> domains -> foundations. Runtime may also install domain plugins directly.
Domains must not depend upward on runtime or integration. Dependency direction
does not dictate message flow or simulation order. A crate move must not add
scheduled systems by default. It may move a system body and leave its one
registration in the same phase.

## Dependency-first extraction sequence

These are **design packets**, not a new priority queue. AP14 in
[the execution queue](../queue.md#ap14--actor-kernel-decomposition)
selects when the work proceeds. The A-packet
[catalog](actor-monolith-work-frontier.md) owns the existing behavior proofs.

### K1 — Move transition custody interpretation upward — DONE 2026-10-21

**Receipt:** `CustodyEndingAtCommit` now lives in runtime room-transition custody,
next to its one loader consumer. Durable `body_whereabouts` no longer imports
session types. Checkpoint/transfer tests guard custody selection; no
new simulation state or registration was introduced.

### K2 — Move commit-facts *selection* above construction — DONE 2026-10-21

**Receipt:** The room-publication transaction now owns `CommitFactsSource`.
Construction receives one resolved `PersistedFates` and no longer imports
`CheckpointOperationKey`. Checkpoint resolution still happens only after
admission; do not evaluate a candidate session's saved facts early.

### K3 — Prepare actor construction for a domain owner — DONE 2026-10-21

**Receipt:** Construction stopped naming sibling modules of the monolith. Durable
save-flag spellings live in persistence, shrine behavior in `ambition_shrine`,
and held-item names in `ambition_characters`. Its planning still covers
more than actor spawning, so do not fold it into `actor_spawn` by name.

### K4 — Room publication owns the transaction — DONE

**Receipt:** The publication domain owns candidate/commit transactions. Preserve one
admission boundary: do not expose partially prepared room, actor or
checkpoint state. Follow the current publication and construction owners
rather than the original step-by-step carve diary.

### K5 — Continue existing domain packets, then assess the residual kernel

Apply A7 to the `items <-> session` loop; keep item identities, custody and
accounting item-owned while session coordinates restore. Apply A2/A5 to
projectile contact arbitration; keep `ProjectileAllegiance` a legitimate
perception input. Apply A6 to session-specific character activation and
prepared definitions. Keep `avatar`, accepted control and body integration
together unless A4 finds an independent authority. Handle the
`assets <-> character_sprites` presentation cycle separately. Do not split
one coherent actor kernel only to make its internal module graph acyclic.

**Done 2026-10-21 — the asset cycle.** Its two edges were two different
things. `assets -> character_sprites` was the asset catalog's row builder
calling `all_character_sprite_filenames_in`, a projection of the character
catalog into manifest rows that had one production consumer: it moved to
`assets::platformer_assets` with its two tests. The other reads were
`game_assets` (it loads every kind of art into `GameAssets`) calling the
sheet builders; that is the higher layer, so `game_assets` is now a
top-level module above both. `character_sprites -> assets` (the catalog
ids) is the remaining, downward edge. No system or resource moved;
`PropSheets`' rollback exemption follows its new type path.

**Done — A2 contact helpers.** The swept contact pair and its ordering are
`crates/ambition_projectile_combat/src/feature_contact.rs`.
The shot-birth rule is
`ambition_combat::shot_birth::clear_of_the_feet`. Both projectile and brain
callers use the shared rule. `target_is_ignored` stays with damage resolution.
No system, resource, or message moved.

**Done 2026-10-22 — the rules reading.** `avatar -> session` was the
body control gate reading `session::governing_rules::RulesOf`: which rules
govern the live room an entity is in. Its owner is the rule declarations'
owner, not the session. The module (`CurrentRoom`, `LiveRuleRooms`,
`GoverningRules`, `RulesOf`) names nothing else in the monolith: it reads
`DeclaredRules` and `ActiveRoom` (`ambition_combat::scoped_rules`), the
world crate's rooms and shared_tangle's lifecycle, all of which
`ambition_combat` already depends on. So it is
`ambition_combat::governing_rules`, with its tests; its two-game session
fixture is `governing_rules::test_fixtures` under combat's `test-support`
feature, which the monolith's tests take as a dev-dependency. Readers in
the monolith (avatar, features, world, session's death rules), the
runtime, the sim view and the Smash and Sanic crates name it there. They
are SystemParams: no system, resource or message moved. The cycle went from
seven modules to four.

**Done 2026-10-22 — the room sweep.** `features -> world` was one
reference: room feature construction calling `RoomBindings::sweep`, which
resolves a room's patrol and motion path references before construction
mutates the world. The sweep reads only `RoomSpec` and the binding ledger,
both below the monolith, so it is the world crate's
(`ambition_platformer2d_world::rooms::binding`), with its tests; any content
backend can now run it without the monolith. No system, resource or message
moved. Its unused `CharacterId` namespace marker, left over from AC6, was
deleted first. The component is seven: `world` is out of it.

**Done 2026-10-23 — audio and music leave the crate.** `audio` (the Kira
install, the channels, the acoustic environment) and `music` (the intent from
encounter, boss, room, conversation and radio state) named nothing else in the
monolith in production; only two tests reached `session::data`'s registry
fixtures and the asset catalog. They are `ambition_platformer2d_audio`, a
crate below the facade that depends on `ambition_audio` (with `kira`), the
world, encounter, boss, conversation and character crates the intent reads,
and `bevy_kira_audio`. The facade's `audio` feature installs it
(`ambition_platformer2d::platformer_audio::Platformer2dAudioPlugin`); the
monolith lost its `audio`, `authored_audio` and `web_audio` features and its
`bevy_kira_audio` dependency, and its `visible` no longer implies audio, so a
windowed game that does not select `audio` (Outlander, the minimal game) no
longer links it. The catalog test (`every_live_music_track_resolves_under_web_served_assets`)
stayed in the monolith with the catalog it tests. No system, resource or
message changed; `AudioEnvironment`'s rollback-coverage row follows its new
path. Receipt (MEASURED, `wc -l`): about 1,200 production and 1,400 test lines moved; the
monolith's tests 1,338 → 1,289 lib tests, the new crate 49.

**Done 2026-10-23 — the gameplay trace recorder leaves the crate.**
`dev::trace` (the per-frame player and body recorders, OOB and teleport
detection, the F8 hotkey, the dump flush and the headless driver's
`record_simulation_frame`) named nothing else in the monolith in production;
one test helper wrapped a core constructor. It is `ambition_platformer2d_trace`,
below the runtime, beside the format crate `ambition_gameplay_trace`. The
runtime installs its `TraceSchedulePlugin` as before and its `portal` turns on
the recorder's (`BodyTeleported` as a frame fact); the facade names it
`trace_recorder`, and the app's hotkey and the headless binary use that path.
The monolith loses its `dev` module. No system, resource or message changed.
Receipt (MEASURED, `wc -l`): about 1,340 production and 910 test lines moved;
36 tests run in the new crate.
The same day, the room-entered quest producer (`quest`,
`push_room_entered_quest_events`) moved to the runtime that installs it. Its
note said it lived in the monolith "because `RoomSet` does"; `RoomSet` is the
world crate's now, and the runtime depends on both that and the quest
registry's crate, which do not depend on each other.
The cutscene player (`cutscene`: room-entry triggers, playback, the skip
hold and the seen-flag save effect, `CutsceneSchedulePlugin`) followed for
the same reason: it read nothing else of the monolith, `ambition_cutscene`
must stay gameplay-free, and the runtime installs it and is where a profile
without the `Cutscenes` capability leaves it out. About 400 lines.
The time module followed too, as the runtime's `sim_clock` (time control:
intents, smoothing, reporting; and the `SimDt` mirror with its set): only
the runtime named it. Its two source scans of the monolith's clock
discipline stayed in the monolith (`clock_discipline_tests`), because what
they scan is the monolith's source; left with the time module, they would
have scanned the runtime's.

**Done 2026-10-23 — the debris physics adapter leaves the crate.**
`world::physics` (the Avian install, paused while no debris exists; each live
room's floor; debris bursts, their lifetimes and safe retirement) named
nothing else in the monolith. It is `ambition_platformer2d_physics_debris`, a
leaf below the monolith; its `physics_debris` feature carries avian2d, and
without it only `PhysicsRoomEntity` and a no-op `retire_physics_entity` remain
(room transitions call it unconditionally). The monolith re-exports it as
`world::physics`, so no consumer path changed, and its `physics_debris`
forwards to the crate's. The clock-discipline scan loses its allowance for the
file. No system, resource or message changed. Receipt (MEASURED, `wc -l`):
about 580 production and 460 test lines moved; 11 tests run in the new crate
with avian and 2 without. `measure_kernel_module_graph.py`: `world` 2,557
production lines.

**Assessed 2026-10-21, not cut — A6 and A7.** `character_runtime -> avatar`
(1) is match preparation reading the session root's `InitialBodyPolicy`, to
refuse a local seat in a session that also lowers a home avatar; that is a
real read of home-avatar policy, and moving the declaration out of `avatar`
would only reshape the graph. `items -> session` (4 counted, 3 production)
is item systems joining session-declared boundary sets
(`DurableHorizonSet`, `DurableRestoreSet`, `ContentRoomReplayResetSet`) and
reading `SaveRestored`: session coordinates the boundary and the item
domain places itself in it, which is A7's stated destination. A7's open
work is the atomic durable horizon (one writer for occurrences, custody and
minted items) in [item custody](item-custody-and-accounting.md#open-work),
a save-semantics change with its own proof, not a module move.

### K6 — Actor construction becomes its own crate — DONE 2026-10-23

**Receipt:** Actor construction now lives in `ambition_platformer2d_construction`.
The caller must use the external owner and keep the source policy in its
proper domain; the old internal monolith module is not the authority.

### K7 — Session lifecycle leaves the actor kernel

Commit: `1f7f01c39`.

Checkpoint admission, restore, reset, session construction and teardown, and
room-crossing policy are `ambition_platformer2d_session`. The runtime installs
its checkpoint offer beside the item-domain offer. The combined actor wrapper
is deleted. The session owns its snapshot codec and rollback declaration;
schema keys, field order, phase membership, and gates stay the same. Callers use
the session crate or the facade's `session` surface. The actor crate exports no
session or room-crossing mirror.

The moved tests use the public body constructor. No production API is widened
for a test. The remaining kernel graph is a DAG. This cut does not complete D33.

### K8 — World services leave the actor kernel

Commit: `d22c2c18e`.

The world crate owns authored room commands and condition-gated lock walls.
`ambition_encounter_features` owns authored switch commands. The runtime owns
world-fact command and condition registration. The combined gate fixtures stay
in runtime because they join flags, inventory, abilities, encounters, and room
construction through public APIs. The room-command tests move with their owner.
No production API is widened for tests.

Derived rollback declarations move to the world and encounter owners. The
runtime calls both declarations in the existing registration pass. Phase
membership, gates, ordering, and the active system population stay the same.
The actor crate's `world` and `world_facts` paths are deleted. The debris
feature belongs to runtime composition. The display-state forwarding module,
empty platform module, and duplicate color helper are deleted.

### K9 — Match time and health effects belong to their domains

Commit: `33b070f86`.

`ambition_match` owns `LiveMatchTicks`, its wire codec, and its rollback
registration. Match identity and outcome declarations move to the same owner.
`ambition_damage::healing` owns heal requests and their consumer; its two routing
tests move with it. The message key, target policy, and wire meaning stay the same.
The runtime calls both domain declarations in its existing registration pass.

### K10 — Item lifecycle integration leaves the actor kernel

Commit: `33b070f86`.

`ambition_platformer2d_items` owns inventory commands and conditions, starting
bags, match item cadence, custody restoration, persistence, and checkpoint
baselines. It composes lower item capabilities and names no actor kernel type.
The session coordinates the same admitted capture and restore boundaries.
The facade publishes this integration as `item_runtime`; the inventory model
stays at `items`. The old actor `items` module is deleted.

### K11 — Projectile combat execution leaves the actor kernel

Commit: `33b070f86`.

`ambition_projectile_combat` owns charging, combat allegiance, swept contacts,
interception, and hit delivery. The reusable model stays at `ambition_projectiles`.
The allegiance codec and declaration move with the executor without a wire change.
Body construction and damage fixtures stay in the actor crate's `projectile_tests`.
Private contact tests and the module-entity bolt fixture move with their owner.
The old actor `projectile` module and its shot-birth forwarding export are deleted.

### K12 — Match activation belongs to session lifecycle

Commit: `33b070f86`.

The session owns match preparation admission, body seating, opening holds, match
object retirement, and the cast view declaration. `MatchLifecyclePlugin` installs
the same systems with the same phases, gates, chains, and projection edge.
The runtime composes it beside character materialization. Match activation tests
move with the session and use public body construction. No production API is
widened for a test. The actor character module exports no match activation path.

### K13 — Character materialization leaves the body kernel

Commit: `92c8dc8c4`.

`ambition_platformer2d_assets` owns character declarations, asset demand and
readiness, atlas residency, source attribution, catalog assembly, and startup
asset loading. The body kernel owns live mechanical projection and deterministic
pose resolution in `character_projection`. The runtime composes both installers
with the session's match lifecycle installer. The same systems retain their
phases, gates, chains, and ordering edges.

The asset owner has no dependency on the body kernel. The kernel uses the asset
owner only in integration tests. Core asset catalog types stay at
`ambition_asset_manager`; forwarding type exports and the source-plugin wrapper
are deleted. The public facade owns asset profile features. The actor crate's
asset, character-sprite, and character-runtime modules are deleted.

### K14 — World-object transitions leave the body kernel

Commit: `d48699d2a`.

`ambition_breakables` owns destructible state, accepted damage, stand collapse,
return timers, collision volumes, and destruction loot. State reads are public.
The damage operation changes health and starts the return timer together.
Hit dispatch keeps its recipient, room, and repeat-hit rules. (Since 2026-12-18
the breakables domain applies its own hits, `ambition_breakables::hits`, with
their recipient, room and repeat-hit rules; the kernel's drain applies hits to
bodies only.)

`ambition_platformer2d_items` owns pickup and chest grants, collection locks,
consumed occurrence horizons, and loot construction. `ambition_world_items`
owns physical chest state and falling motion. Boss rewards read that lower
state; item grant integration consumes boss lifecycle facts without a cycle.
`ambition_world_returns` owns admitted return times and their horizon owners.
Each domain keeps its own transition rules.

`ambition_time` owns elapsed session time and its wire codec. Shared lifecycle
advances the clock. `ambition_characters::control` owns acting participant
queries. Live-room reach and gestures belong to `ambition_platformer2d_interaction`.
Attempt residue is lifecycle vocabulary. Rollback keys and bytes stay the same.
The old actor object modules and forwarding exports are deleted.

### K15 — Room construction belongs to publication

The typed room plan, construction context, placement adapters, content staging,
receipt, and their tests move into `ambition_platformer2d_publication::construction`.
`RoomConstructionPlugin` installs the same placement interpreters. The runtime
composes it beside body simulation. Commit and verification operations are
private again. The forwarding spawn function and temporary source guard are
deleted. The actor kernel is a dev dependency of publication.

`ambition_encounter_features::spawn_service` owns wave spawn requests and their
body-construction tests. It calls the existing actor builder directly. The
request/service order stays unchanged. The old actor spawn forwarding function
and test-support feature are deleted. The old raw-spawn file inventory is
deleted; typed scopes and live receipt checks hold the construction boundary.
Shared data-only cast fixtures belong to
character test support. No scheduled invocation or rollback state is added.

### K16 — Device input and phase order belong to runtime

Commit: `f06fc1f87`.

Device decoding, participant seating, context claims, frame adapters, and their
behavior tests move to `ambition_platformer2d_runtime::input`. Runtime owns the
concrete phase graph. The actor `schedule` module and runtime `host_input`
forwarding module are deleted. Menu labels belong to `ambition_input`; the
slot-publication label belongs to `ambition_characters::control`.

The body kernel keeps raw-frame publication and its authority guard. Fixed-tick,
rollback, and frame-step hosts retain their publication rules. Chains, gates,
flushes, wire keys, and active system counts stay the same. Device dependencies
move out of the actor manifest. Runtime still selects device input, as it did
before this cut. Independent input profiles remain a separate exit.

### K17 — Cross-domain schedules belong to runtime

Commit: `feb474c84`.

Runtime owns the world-object, match, collection, interaction, and effect
schedule composition. `BodySimulationPlugin` keeps accepted control, body
execution, and their private state in the actor kernel. Existing chains, gates,
phase membership, and deferred visibility stay the same. No invocation is added.

Runtime owns the world overlay, combat-rule projection, match outcomes, and
sudden-death announcement. The announcement keeps its rollback key and bytes.
Persistence owns the shared flag-and-quest write. The actor effect-bus and
world-overlay paths are deleted.

Schedule, silhouette, and projectile integration fixtures move to runtime and
use the public prepared-body builder. The actor and view crates have no runtime
dev dependency. Private body constructors remain private to their tests.

### K18 — Startup policy and rollback declarations follow their owners

Session owns `initial_body`: startup character selection, whether to build a
home body, and its prepared resource bank. The kernel keeps live character
execution and body ability grants. The old startup module is deleted.

Each domain declares its own rollback state. Runtime composes the offers from
abilities, held items, body seeds, actor construction, shrines, and the existing
domain owners. Registration keys, probes, codecs, and wire versions stay the same.
The kernel registrar names only kernel state.

Persistence owns durable NPC provocation facts, their reducer, and the saved
NPC dialogue flag name. Runtime keeps their existing ordering. No system
invocation is added.

The public `body` API owns body execution. The old `features::ecs` tree,
controller-named movement wrapper, and crate-root forwarding exports are gone.
Foreign types are read from their owners.

Global moving-platform advancement and collision-cache retirement now belong
to the world owner. Runtime installs that step between body rescue and the
body-contact snapshot. The phase, deferred visibility, and invocation count
stay the same.

Observation captures trail geometry on the presentation clock. Rendering owns
its colors, retained gizmo assets, room bands, and retirement. A system pipe
passes plain drawing facts across that boundary in one Update invocation.
Trail creation and advancement stay in the body kernel.

Runtime owns fall-rescue integration. It combines room policy, boss activity,
body contacts, and world platform creation. Rescue stays after mount steering
and before the world platform step. The empty avatar compatibility modules
are deleted.

Observation initializes the default-view cast (`FramedCast`). Session/match
code publishes it for camera framing. Possession setup initializes control
state only.

**Remaining D33 work:** audit residual responsibilities and public operations
against the exit below and close the A4 acceptance arms. Possession stores
one record for each participant seat. Two participants can possess, drive,
and release separate bodies through one control path, including under rollback.
Boss bodies now use the common integration phase. Their optional envelope,
authored tuning, contact field, and movement cues use the same data path as
other actor bodies. Boss phase maintenance runs after integration.
Body reactions use one early phase with proper-time recovery and unscaled
hitstop expiry. Observer requests follow the body that holds the driving seat.
The empty actor-maintenance phase and the body-role clock paths are deleted.
Real simulation arms now cover removal of one possessed body while another
participant keeps control, and active-move continuity when a seat is released.
A constrained-motion witness now covers home and actor riders, both carrier
roles and timed dismount on eager and rollback hosts. It checks one tentative
kernel step before the saddle pin and one free step after release.
Control acceptance now owns script holds, commanded movement, and action
schemes. Room technique grants follow each body's driving relation, including
secondary participants. Rule reads borrow declarations; the primary observation
projection is not an eligibility authority.
Keep accepted control, body custody, motion, and action execution together.
Capability profiles remain a separate C2/SDK exit.

### K19 — Owned body API

`3efa243ff`: public `body` operations replace the legacy `features::ecs` tree, enemy wrapper, and root forwarding exports.
State fields, wire keys, phase order, and invocation counts stay the same.
Guards: 600 actor, 262 runtime, 116 app, 58 Smash, and five profile tests; 35 workspace policies and 53 absence contracts.
Do not restore compatibility aliases or foreign type forwarding.

### K20 — World-owned platform step

`7cf962e92` fixes lift detection for ordinary bodies, collision frames, planes,
and live rooms. `e952081cf` moves platform advancement and collision-cache
retirement to the world owner. Runtime keeps rescue before the step and contact
snapshots after it. The portal pose anchor still has one member. State fields,
wire keys, deferred visibility, and active invocation counts stay the same.
Guards: 158 world, 597 actor, 262 runtime, 156 app, 58 Smash, and five profile
tests; 35 workspace policies and 53 absence contracts. The app compiles and the
kernel graph remains a DAG. Android performance was not measured.
Do not restore a body-owned global platform driver or gate lift contact by
controller kind.

`495734ea2`: room roots now keep their room identity when a second room opens.
Both room-spec readers recognize roots; resident stamps and the single-room
fallback keep their priority. Guards: 339 shared, 159 world, and 63 app tests;
the app compiles. No state, wire key, or system invocation changes.

### K21 — Trail observation and drawing owners

`0fd8c7757`: observation captures plain trail geometry; rendering owns retained
gizmo assets, colors, room bands, caching, and retirement. One Update system
pipe replaces the kernel's drawing system. Trail creation, advancement,
messages, and simulation ordering stay the same.
Guards: 595 actor, 481 render, 140 observation, 15 app, and five profile tests;
35 workspace policies and 53 absence contracts. The app compiles and the
kernel graph remains a DAG. Android performance was not measured.
Do not restore render assets or drawing systems in the body kernel.

### K22 — Runtime-owned fall rescue

`66317caff`: runtime owns room-policy rescue, boss checks, and carrier creation.
Rescue stays after mount steering and before platform advancement. Body contact
snapshots stay after the world step. Empty avatar compatibility modules and the
old rescue export are deleted. State, wire keys, and invocation counts stay the
same. The causal fixture now includes the owner of its observers.
Guards: 595 actor, 270 runtime, six causal, 35 app, and five profile tests;
35 workspace policies and 53 absence contracts. The app compiles and the
kernel graph remains a DAG. No Android performance measurement was made.
Do not move room rescue policy back into the body kernel.

### K23 — Observation-owned default cast

`90e68b736`: observation initializes `FramedCast`; session/match code publishes
it for camera framing. Possession initializes control state only. State, wire
keys, and scheduling stay the same.
Guards: 595 actor and 140 observation tests, five profiles, 35 workspace
policies, and 53 absence contracts. The app compiles.
Do not make possession setup a prerequisite for camera cast projection.

### K24 — Per-participant possession

`7afeb3a0a`: one possession record held only the primary seat. Per-seat records
now use one trigger, custody projection, and driving projection. Contested
targets grant neither seat. Each claim names its home body's stable identity.
Rollback schema v385 maps every record and probes its seat, timer, and input edge.
The probe is for localization; this remains clone snapshot state.
Guards: 603 actor, 270 runtime, 112 app, 10 session teardown, eight Mary-O/Sanic,
and 52 Smash tests; six app and six Smash tests stay ignored. All 35
workspace policies and 53 absence contracts pass. The default-feature app
compiles with no warnings. The full workspace feature union was not run.
Do not restore a separate primary-seat possession path. A4 still owes its
remaining body-tick acceptance arm.

### K25 — Shared boss body integration

`d23d6f0b9`: bosses called the common integrator from a separate scheduled
loop. Boss bodies now use `integrate_sim_bodies`, with optional envelope,
tuning, contacts, and movement cues. Boss phase maintenance follows integration.
The old file and public entry are deleted: one fewer active ECS invocation.
State, rollback registrations, and wire rows stay the same.
Guards: 603 actor, 270 runtime, 145 app, and 52 Smash tests; six app and six
Smash tests stay ignored. All 35 workspace policies and 53 absence contracts
pass. The default-feature app compiles with no warnings. The kernel graph is
a DAG and the resource-writer census stays at 131 adjudicated resources.
The full feature union and Android performance were not measured.
Do not restore a boss-only motion loop.

### K26 — Shared body reaction clocks

`bf2e60c8f`: home, actor, and boss reactions used different clocks and phases.
One early body phase now advances recovery in proper time and hitstop expiry
in unscaled simulation time. Observer requests follow the driven body. The
actor-only maintenance phase is deleted: one fewer active ECS invocation.
Schema v386 records the new semantics; codec layouts stay the same.
Guards: 2,005 owner library tests, 146 app tests, eight Mary-O/Sanic host tests,
70 Smash tests, 35 workspace policies, and 53 absence contracts pass. Six app
and six Smash tests remain ignored. The default app compiles with no warnings;
the kernel graph is a DAG. The full feature union was not run.
Do not restore role-specific reaction clocks or use home identity to select the observer.

### K27 — Shared body control acceptance

`956ae7472`: the action gate used the primary observation projection to grant
room techniques. Each driven body now reads its own room rule. Control owns
hold blanking, commanded movement, and action acceptance. Rule readers borrow
values; stored projections make their own copies. Invocations, phases, state
rows, and wire layouts stay the same.
Guards: 3,153 owner library tests, 47 app tests, 14 mode-scope tests, 17
Mary-O/Sanic host tests, 70 Smash tests, and 35 workspace policies pass. Six
owner tests and six Smash tests remain ignored. The default app compiles with
no warnings; the kernel graph is a DAG. The full feature union was not run.
Sprite-publication census and fixture-lockfile findings remain with that work.
Do not use the primary observation projection to grant body techniques.

### K28 — Body-owned movement output

`e3f9f237b`: body integration depended on avatar-owned movement facts and public
per-body helpers. `body::BodyFrameOutput` and private integration helpers now
own those facts. Avatar policy consumes the output. The app forwarding export
is deleted. Required components, the derived rollback key, phases and codec
layouts stay the same. No systems were added.
Guards: 61 selected library tests, 31 app tests, 11 power-loop tests, 12 Mary-O
host tests, 70 Smash tests and 35 workspace policies pass. Six Smash tests stay
ignored. The default app compiles with no warnings; the kernel graph is a DAG.
The sprite-publication fixture lockfile remains stale (52 of 53 absence
contracts pass). The full feature union and Android performance were not run.
Do not expose a home-body helper as a second public movement route.

### K29 — Control-owned participant input

`f941e5547`: generic participant input and held-frame history lived under
avatar. Control now owns their producer, state and ordering set. Runtime
registers the same persona, input and body-mode phases directly. The avatar
forwarding installer is deleted. State fields, clone probe, key, checksum and
phase edges stay the same. No systems were added.
Guards: 16 selected owner tests, six real-app control and rollback tests, and
35 workspace policies pass. The default app compiles with no warnings; codec
layouts stay the same and the kernel graph is a DAG. The full feature union
and Android performance were not run.
Do not make the primary home identity the owner of participant input history.

### K30 — Mana policy at its ability owner

`d694e20fc`: avatar held the named Mana rate and refill system. The ability
owner now provides `ManaRegen` and `regenerate_driven_mana` beside its pool and
spending API. The old systems module and exports are deleted. Selection, rate,
phase, resource gate and bank rollback identity stay the same. No systems or
dependencies were added.
Guards: 17 selected owner tests, eight app tests, 17 Mary-O/Sanic host tests,
70 Smash tests and 35 workspace policies pass. Six Smash tests stay ignored.
The default app compiles with no warnings; codec layouts stay the same and
the kernel graph is a DAG. The known sprite fixture lockfile remains stale.
The full feature union and Android performance were not run.
Do not put named ability resource policy back in the body kernel.

### K31 — Conversation-owned entry selection

`752655df3`: the body kernel selected dialogue entry IDs through a temporary
combat-domain request. Conversation opening now owns the selector. Interaction
and content validation call that rule. The old helper, forwarding export and
request carrier are deleted. Blank and authored IDs keep their meaning. The
selector borrows its result; it adds no system, dependency or rollback state.
Guards: 37 selected owner tests, four app conversation tests and all
35 workspace policies pass. The default app compiles with no warnings; codec
layouts stay the same and the kernel graph is a DAG. The global doc-link check
reports five links in untouched docs. The full feature union and Android
performance were not run. Keep dialogue entry policy at the conversation owner.

### K32 — Projectile-combat clash integration

`513679f29`: projectile combat takes the kernel's melee/projectile collector
and ordered arbitration/rebound unit. Combat keeps the pure rule. No new systems,
dependencies or state. Guards: 28 owner, six app, 70 Smash and 35 policy tests pass;
six tests ignored; default app and strict owner rustdoc pass. The old module is gone.
Keep this adapter outside the kernel. Full feature union and Android were not run.

### Constrained-body release acceptance

`bbcdf67ff`: actor-baseline queries skipped home riders. Both release paths now
release those bodies and keep their size. The app guard covers tentative motion,
timed dismount and later rollback. Guards: 14 mount, 14 app, 70 Smash and 35 policy
tests; six Smash diagnostics ignored; default app compiles with no warnings.
Keep release independent of controller kind. No production systems or state added.

### K33 — Runtime identity diagnostics

`6efa03591`: damageable-body identity observation moved from the kernel to runtime.
Both identity censuses remain. The old module and forwarding API are gone.
Guards: 14 runtime, five app and 35 policy tests; default app and strict rustdoc pass.
Schedule, gates, state lifetime and codec shapes stay the same. Keep diagnostics
outside body execution. Full feature union and Android were not run.

### K34 — Runtime repertoire composition

`ddaf2311f`: runtime now schedules repertoire reconciliation; the kernel wrapper is gone.
The cut keeps the system count, phase, gates, state and dependencies.
Guards at that cut: three kernel, six app, 58 Smash and 35 policy tests; default app passes.
Six diagnostics ignored. After merge `271bf1821`, repertoire and shared-host app guards pass.
Keep global composition at runtime. Full feature union and Android were not run.

### K35 — Core body construction

`0c3965ba1`: home-body setup used a forwarding constructor. Session setup and fixtures
now call the core constructor; safety and gesture tests live with their owners.
Guards: nine owner, 14 kernel, 145 runtime/session, 45 app and 35 policy tests pass.
The default app compiles without warnings. State and schedules stay the same.
Keep body construction at its core owner. Full feature union and Android were not run.

### K36 — Empowerment at its combat owner — DONE 2026-11-20

`body::empowerment` (the timed or held `Empowered` grant, `empowerment_of`,
contact harm as ordinary `HitEvent`s, `EmpowermentLifecyclePlugin` and its
`EmpowermentExpiry` set) named nothing else in the monolith; its only
monolith reader was the rollback registrar. Every crate it read is already a
dependency of `ambition_combat`, whose vocabulary it writes (hits,
invulnerability reasons), so it is `ambition_combat::empowerment`, with its
12 tests. The runtime installs the plugin from there; Mary-O, Sanic, the Smash
tests and the demo app tests name `ambition_platformer2d::combat::empowerment`.
The old path is gone. The `feature.empowered` rollback row stays in the
monolith's registrar with its owner string, so wire identity is unchanged.
Moving the registration to combat's registrar changes the owner it records
and is a separate commit with `rollback_codec_shape.py`. Guards: combat 891,
monolith 595, runtime 285 (unified features), Mary-O 194 and Sanic 102 lib
tests; the workspace checks at all targets.

### K37, K38 — The fade's writers and the death beat at combat — DONE 2026-11-20

`withdraw_faded_contact`, `pin_fade_rows` and `FADE_ROW_WRITER` now live in
`ambition_combat::fade` beside the `faded` rule they derive from (`4eb91bdbe`).
`advance_death_beats` is `ambition_combat::death_beat` (`ae68b000b`); the
monolith still chains it before its own death-row finales, which read the
damage module. Sets, order, run conditions and state are unchanged. The
`ImpactHitstop` adjudication and the session None-arm row follow the path.
Guards: combat 877 and monolith 594 lib tests, app_it `spectral_wolf` and
`a_mite_becomes_its_finale`, workspace check at all targets.

### Residual body inventory (measured 2026-11-20)

`body` holds 20,812 production lines in 39 submodules after K36 (21,168 before;
`measure_kernel_module_graph.py`; the module graph is still a DAG). The census counts
`crate::` and `super::` paths in non-comment lines, so it cannot see names
reached through `use super::*`, which 20 modules use; only a compile proves
those modules are leaves. Modules with neither a path nor the glob:

| module | lines | reads | disposition |
|---|---:|---|---|
| `fade_rows` | 75 | characters, combat, sprite_sheet, time | moved into `ambition_combat::fade` beside its rule (K37) |
| `death_beat` | 92 | characters, combat, shared_tangle, world, time | `ambition_combat::death_beat` (K38) |
| `perception` | 1,401 | characters, combat, projectiles, construction, game_shell, dev_tools, body_seed | no crate below the monolith has them all, and it feeds the brain dispatch (`brain_tick`), which lives here because only this crate sees every destination. Not cut |
| `integration`, `reactions` | 178, 141 | core, characters, combat | body execution and the shared reaction clocks (K26): kernel |
| `ledge_grab`, `swim` | 122, 16 | core | gone (2026-11-21): both held only tests of the core's own step, and nothing named either module. Their tests moved to the owner, `ambition_platformer2d_core` (`movement/tests/swimming.rs`, and `hang_then_climb` in `movement/tests/ledge_grab.rs`; 9 pass). `body`: 20,512 production lines, 36,439 in all; still a DAG |
| `beat_cues`, `drawn_ledges` | 35, 46 | presentation, mount | `beat_cues` stays: it reads the body's `ActorDecisionFrames`, so it is kernel. `drawn_ledges` moved (2026-11-21) to `ambition_platformer2d_runtime::drawn_ledges`, the composition that already installed it: it joins the mount's `BackLedge` and the sprite sheet's `PinnedRow`, two owners that do not depend on each other. `body`: 20,455 production lines; still a DAG |
| `character_policy` | 32 | policy | folded into its one caller, `brain_command` (2026-11-21) |

The brain feed (`aggression`, `brain_command`, `brain_effects`, `rally`,
`errand`, `navigation`, `visit`, `direction`, `life`) and the NPC conduct
modules (`interact`, `npcs`, `pet`, `talk_spacing`, `wallet_shield`, `wear`,
`summon`, `transform_beat`) read through the glob or each other. Their owner
question is the brain dispatch's, not a module move.

**The owner question, answered from the reads (2026-11-21).** Each module's
`crate::`/`super::` paths outside comments, and where its `use super::*` sits
(only `npcs` and `summon` glob in production; every other glob is a test
module's):

| Group | Modules | What ties them |
|---|---|---|
| navigation | `navigation`, `errand`, `visit`, `life`, `direction` | `navigation` and `errand` read each other; `visit`, `life` and `direction` read into them; `direction` also reads `brain_command`, `rest_row` and `actors` |
| command | `aggression`, `rally`, `brain_command`, `interact`, `npcs`, `summon` | `BrainCommand`, `actors`, `npcs`, `control::possession`, `participant_seat`; `npcs` and `summon` read the glob |
| small chains | `talk_spacing` → `pet` → `avatar`; `wear` → `transform_beat`; `brain_effects` → `muzzle_world_pos` | one sibling or kernel type each |

Two that named nothing else moved: `fighter_ladder` (K39) and `wallet_shield`
(K40). Of the rest, none moves alone: each reads a sibling or a kernel type,
so a move takes its group, and the groups feed the brain dispatch
(`brain_tick`), which stays for the reason `perception` does. `transform_beat`
is the one module with no sibling read; its blocker is the rollback owner
string and the lack of an obvious owner, below. The owner question is closed
for this pass.

### K39 — The fighter ladder projection at combat — DONE 2026-11-21

`project_authored_fighter_ladder` reads the room's `FighterBrainLadder`
through `RulesOf` (world) and `LiveRoomInstance` (shared_tangle) and writes
`Brain`. `ambition_characters` depends on neither, so it is not the owner;
`ambition_combat` depends on all three and already holds the fighter brain's
decision code and the ladder's content schema. It is now
`ambition_combat::brain::fighter::ladder`, with its 8 tests and a
`FighterLadderPlugin` that installs it in `ActorDecisionSet::Prepare`; the
runtime adds the plugin beside `BodySimulationPlugin`, its only installer.
The chain with `assess_dormancy` is gone: dormancy writes `ActorControl` and
the ladder writes `Brain`, so the chain only ordered two disjoint systems,
and dormancy's commands still flush at the set boundary. One system, one set,
no new state.

### K40 — The wallet shield at damage — DONE 2026-11-21

`project_wallet_shields` derives `BodyWalletShield` from the worn character's
`wallet_shield` and the room's `WalletShieldRule`, before
`ambition_damage::PlayerHitResolutionSet`, whose resolvers read it.
`ambition_damage` already depends on characters, world and shared_tangle and
owns that resolution and `WalletShieldSpent`, so the module is
`ambition_damage::wallet_shield` with its plugin and tests; the runtime
installs the plugin from there and Sanic names
`ambition_platformer2d::damage::wallet_shield::WalletShieldRule`. Same set,
same order, derived state only.

### K41 — The transform beat at combat — DONE 2026-12-04

`transform_beat` names nothing else in the actor crate. It reads
`BodyHealth` (characters), `CharacterAnim`/`PinnedRow` (sprite_sheet) and
the clock-scale request (time), and it pins a row, holds the body and sets
its invulnerability for a beat. That is the shape of `death_beat` and the
fade's writers, which moved to `ambition_combat` (K37, K38). Combat already
depends on all three crates. `ambition_characters` cannot own it, because
`ambition_sprite_sheet` depends on characters.
- The module is `ambition_combat::transform_beat`, with its plugin and its
  seven tests.
- Its three rollback rows (`entity:transform_beat`, `actor.transform_beat`,
  `actor.transform_beat_requested`) are registered by combat under the same
  keys. The schema rows carry no owner, so the schema is unchanged.
- The runtime installs the plugin from there. `wear` (actor) and the
  Mary-O and Sanic demos name `ambition_platformer2d::combat::transform_beat`;
  no alias was left at the old path.
- The kernel module graph is still a DAG, and `body` has 21,783 production
  lines.

Run: combat lib 915 and actor lib 588 passed. The actor's one failure is the
inherited GNU-ton duration test. `rollback_schema` 4 and
`rollback_coverage` 21 passed.

### K42 — Wearing by request at combat — DONE 2026-12-08

`wear` named nothing else in the actor crate once `transform_beat` moved
(K41): it reads `ambition_characters` (the worn form and its re-character
request), `ambition_sprite_sheet` (the authored sheets and the `transform`
row), the shared lifecycle's live bodies and the transform beat, all of them
dependencies of `ambition_combat`. It is `ambition_combat::wear`, beside the
beat it asks for, with its tests. `WearRequested`'s rollback row
(`message.wear_requested`) is declared by combat under the same key; the
runtime schedules `apply_wear_requests` and the special's form change calls
`wear_look` from there; the content's Yarn vocabulary, the capture tool and
the app test name the new path. No alias is left at the old one. Systems,
phases, gates and the message key are unchanged.

Measured with `measure_kernel_module_graph.py`: `body` 21,664 production
lines (38,179 in all) before, 21,326 (37,841) after; the module graph is
still a DAG, and no single edge splits the largest component.

### K43 — Telegraph rows at combat — DONE 2026-12-08

`telegraph_rows` pins an enemy's `notice` and `windup` rows from its brain
and its swing, the same shape as the fade rows (K38) that run just before it.
It reads `ambition_characters` (the brain), combat's moveset and attack
phase, `ambition_sprite_sheet` (`PinnedRow`) and `ambition_time`, and nothing
else in the actor crate. It is `ambition_combat::telegraph_rows`, with its
tests; the runtime chains `pin_fade_rows` then `pin_telegraph_rows`, both at
combat. It has no rollback row (its pins are derived every tick). The writer
name, row names, phase and order are unchanged; no alias is left at the old
path.

Measured with `measure_kernel_module_graph.py`: `body` 21,326 production
lines (37,841 in all) before, 21,214 (37,729) after; still a DAG, and no
single edge splits the largest component.

### K44 — The rest row at the sprite sheet — DONE 2026-12-08

`rest_row` pins the row a catalog look names as its rest (`rest_row`) on each
body nothing else has pinned. It reads the catalog's types
(`ambition_characters`), the sim clock and `PinnedRow`, the channel the
sprite sheet defines, and nothing in the actor crate. It is
`ambition_sprite_sheet::character::rest_row`, beside `PinnedRow`, with its
test. Combat also had every read, but a rest look is not combat; the sprite
sheet owns the pin channel and the rows. Its one new direct edge,
`ambition_time`, was already in the sprite sheet's closure (world,
shared_tangle and vfx depend on it), so no consumer links a new crate. The
runtime chains it before `direction::pin_poses`, and `direction` names
`REST_ROW_WRITER` at the new path. No rollback row (derived every tick); the
schedule-memory adjudication follows the path.

Measured with `measure_kernel_module_graph.py`: `body` 21,214 production
lines (37,729 in all) before, 20,962 (37,477) after; still a DAG, and no
single edge splits the largest component.

### K45 — Movement feedback at the runtime — DONE 2026-12-09

`movement_fx` turns a frame's engine events into sound and particle facts
and arms the overlay timers they imply. It reads only core, vfx, sfx and
characters. Its one caller is the runtime's `body_feedback` system, which
already depended on all four, so it is
`ambition_platformer2d_runtime::movement_fx`; the system and its schedule
are unchanged. `landing_force`, a wrapper only its tests called, is deleted;
they call `splat_force(_, SplatBand::FLOOR)` (`5b4e5312e`).

Measured with `measure_kernel_module_graph.py`: `body` 21,744 production
lines before (the day's merges had added 782 since K44), 20,658 after
(20,648 at `162cedbd8`); its out-edges are unchanged and the graph is still
a DAG.

### Residual audit after K45 (measured 2026-12-18)

`measure_kernel_module_graph.py --scc --cuts --edges 80` at `6139e3abd`:
`body` has 24,930 production lines (20,648 after K45). The graph is still a
DAG, and `body` has four out-edges: `causal`, `control`, `brain_tick` and
`participant_seat`.

The growth is NPC life content that peers added for Hobford from
2026-12-08 to 2026-12-17, not a kernel responsibility that came back. The
new modules, with their sibling reads by path (no production glob):

| module | lines | reads | readers |
|---|---:|---|---|
| `journey` | 784 | `brain_command`, `life`, `direction`, `visit` | `expedition`, the module root |
| `expedition` | 505 | `journey`, `condition` | the module root |
| `social` | 378 | none | `life`, `brain_command` |
| `gathering` | 339 | none | `life` |
| `seating` | 289 | `life`, `prop_contacts` | the module root |
| `condition` | 186 | none | `expedition`, rollback rows |
| `prop_contacts` | 63 | none | `life`, `seating` |

`direction` (2,217) and `life` (1,637) grew with them. Each new module is
a part of the navigation group of the 2026-11-21 answer: it reads `life`,
`direction` or `journey`, or only `life` and its parts read it. So the
answer is unchanged. The group feeds the brain dispatch, and none of it
moves alone. The four modules with no sibling read (`social`, `gathering`,
`condition`, `prop_contacts`) are parts of `life`'s decision, not
operations that another owner already has.

Not cut now: `direction`, `life`, `journey`, `expedition`, `gathering` and
`seating` all changed on 2026-12-17, and a move of files under active edit
gives the peers merge conflicts for no change in ownership. The cut to
consider when the Hobford work settles is the navigation group as one
owner above the kernel, joined to the dispatch by a set and the body's
decision components.

Measured 2026-12-18 (sibling paths in the group's files and in the three
dispatch modules). From the group to the dispatch, which an owner above
the kernel may keep:

- `visit`: the `Visit`, `VisitOutcome` and `VisitOwner` values (`journey`,
  `direction`, `expedition`, `life`). `visit` (148 lines) reads only
  `navigation::NavigationAdvice`, so it can stay below the group.
- `brain_command`: `journey` and `direction` write the `BrainCommand`
  message. This is a value that the dispatch applies.
- `actors`: one operation, `provoke_actor_in_place` (`direction`).

From the dispatch to the group, which the cut must remove:

- The dispatch's plugin scheduled `social::observe_harm` after
  `apply_actor_stimuli` and before `rally_allies_to_the_fight`. This is
  the "installs a system that is not the domain's" row of
  [the cut](capability-and-runtime-composition.md#optional-domains-are-customers-of-the-core).
  **Cut 2026-12-18:** the body plugin's lives block, which installs the
  rest of the group, installs it with the same two edges and the same
  phase.
- The idle bark in `actors/update.rs` reads `seating::ChairUse`,
  `life::LifeBook` and `life::LifeLedger` to ask whether a seated
  resident's gathering holds that resident's voice. This is a value read.
  The group publishes the answer on the body in the kernel's vocabulary,
  and the bark reads that. **Cut 2026-12-18:** the bark reads `VoiceHeld`
  (the last tick a scene holds the voice), a kernel component that a chair
  requires. The group's `gathering::hold_voices` writes it in `WorldPrep`
  just before the bark, and clears it on a body that stood up. No system
  changes the scenes, the chairs or the book in `WorldPrep`, so the bark
  reads the same answer. It is a derived rollback row
  (`derived.voice_held`). The cut adds one system, which runs only while a
  body carries the value (a body that sat down).

No other site in `brain_command`, `actors` or `visit` names `life`,
`direction`, `journey`, `expedition`, `seating`, `gathering`, `social`,
`condition` or `prop_contacts`.

The rest of the kernel, measured the same day, names the group at three
more sites. Each is a seam the cut must remove too:

- `rally` reads `LifeLedger::witnesses` to find a resident's personal foe.
  The witness record is what `social::observe_harm` writes. The kernel owns
  that record in its own vocabulary; the group writes it and `rally` reads
  it. **Cut 2026-12-18:** the record is the kernel's `ResidentWitnesses`
  (`body::witnesses`), a resource of its own and not a `LifeLedger`
  field. `observe_harm` writes it, the lives and the social conditions
  (`resident.witnessed_harm`) read it, and `rally` reads it. Its rollback row is
  `actor.resident_witnesses`, with the same text checksum the ledger used.
  It is reset with each session and by a New Game (`start_lives_fresh`, as
  the ledger was), the room rewind retracts its recent sightings, and the
  save section (`actor.witnessed_harm`) is unchanged.
- Interaction selection (`interact/selection.rs`) takes
  `seating::SeatOptions` to offer a seat. The group offers the seat through
  a value that interaction reads, as the mount domain offers a saddle
  (`ambition_mount::BoardFacts`). **Cut 2026-12-18:** the selection reads
  `ambition_platformer2d_interaction::SeatOffers` (the interaction crate's,
  beside `InteractSelection`): a seated body's stand, or a driven body's
  nearest free seat. The group's `seating::offer_seats` rebuilds it in
  `PlayerInput` after the input commit and just before
  `InteractSelectionSet`. The selection asks only for driven bodies and the
  controlled subject, and a body that is neither seated nor driven was
  offered no seat, so the answers are the same. It is a derived rollback
  row (`derived.seat_offers`). The system runs only while a body sits, a
  room places seats, or an offer is left to clear.
- `errand::cancel_replaced` took the replies of `direction::Leaving` and
  `direction::Fighting` as well as its own. `errand` stays in the kernel:
  `navigation` and `rally` read it. **Cut 2026-12-18:** `errand` cancels
  its errand and walk replies only, and `direction::cancel_replaced` calls
  it, then cancels its own departure and fight replies. The order of the
  four answers is unchanged.

`lib.rs` resets `LifeLedger`, `Journeys` and `OccurrenceConditions` with
each session, and `rollback_registration.rs` declares the group's rows.
Both move with the group to its plugin and its `DomainDeclaration`.

### Migration acceptance for each packet

Capture a before/after record with: removed file paths and edges, resolved
imports, API callers, type and state writers, construction/defaults,
rollback and checksum, ownership of plugin installation, phase order and
`apply_deferred` barriers, run conditions, teardown, tests and external
consumers. Re-run the graph and declared Cargo closure. A completed crate
move adds **zero active ECS invocations** unless a measured behavior need
justifies one. Keep normal and minimal headless consumer tests and compare
Android numbers if a hot system moved. See the
[system fusion plan](system-composition-audit.md#s7--consolidate-coherent-active-ecs-systems-proposed-2026-10-20).

## Index follow-up

The October 20 index is enough to select K1 and K2 and identify likely
owners for K3/K4. It does not yet prove the reason for each source dependency.
Extend the existing `scripts/measure/module_graph.py` / agent index when a packet
needs it. A useful edge record has source and target module and symbol,
file and line, reference kind (`use`, type, function call, registration),
Cargo feature or cfg condition, and the active schedule/set for installed
systems. Human-reviewed edge disposition remains in this plan, not in a
machine classifier. Use the generation stamp to reject stale reports.

Do not write a new full-repository parser to start K1. Confirm its three
references and production consumer in source, implement the narrow move,
then use the result to decide if a durable edge report is needed. The
current `measure_kernel_module_graph.py` is a text-reference graph, and
`module_graph.py` only resolves `use` declarations; neither alone certifies
a Cargo carve.

## Packet receipt

Record the base and new head, the owner and moved operations, removed source
paths, the new dependency direction, state and registration changes, preserved
phase visibility, the tests that ran and the remaining limits. Record SCC
changes as diagnostics without a target.

## Exit

D33 exits when the residual crate owns only the body, control and action kernel,
every other responsibility has an explicit owner and no consumer needs the
crate's internal topology. A retained cycle has a stated shared invariant.
Independent capability profiles are a separate C2/SDK exit.

## Post-carve safety map

A carve that moves one of these owner files must update the corresponding absence
contract in the same commit. This table belongs here rather than in `queue.md`
because it is durable decomposition doctrine.

| If your carve moves… | Update these absence contracts |
|---|---|
| `crates/ambition_combat/src/moveset/mod.rs` | `ending-a-move-goes-through-the-one-teardown-path` |
| `crates/ambition_characters/src/brain/fighter`, `crates/ambition_characters/src/brain/state_machine/mod.rs`, `crates/ambition_characters/src/snapshot_impls.rs`, or `crates/ambition_characters/src/brain/mod.rs` | `the-generic-brain-does-not-grow-new-platform-fighter-edges` |
| `crates/ambition_platformer2d_session/src/match_activation.rs` or `game/ambition_app/src/app/versus.rs` | `a-second-writer-of-a-match-global-must-answer-ownership` |
| `crates/ambition_platformer2d_runtime/src/input.rs` or `game/ambition_app/src/dev/rollback_observatory.rs` | `the-seat-topology-has-one-engine-side-creator` |
| `game/ambition_app/src/app/versus.rs` or `game/ambition_demo_smash/src/lib.rs` | `the-global-roster-is-retired-only-by-its-owner` |
| `tools/ambition_ldtk_tools/ambition_ldtk_tools/ldtk/paths.py` or `tools/ambition_ldtk_tools/tests/test_ldtk_core_helpers.py` | `the-worlds-path-is-confined-to-ldtk-paths` |
| `crates/ambition_characters/src/smash_fighter/` | `the-smash-fighter-facet-is-read-only-by-its-owner` |
| `crates/ambition_platformer2d_assets/src/materialization/presentation.rs` | `the-provider-resolver-is-confined-to-one-file` |
| `crates/ambition_characters/src/actor/character_catalog/registry.rs`, `crates/ambition_platformer2d_assets/src/materialization/audit.rs`, or `game/ambition_app/tests/app_local_catalog_composition.rs` | `the-catalog-owners-map-is-not-a-provider-authority` |
| `crates/ambition_characters/src/prepared.rs`, `crates/ambition_platformer2d_actor/src/avatar/character_execution.rs`, or `crates/ambition_characters/src/actor/character_catalog/mod.rs` | `the-catalog-axis-tuning-is-confined-to-one-file` |
| `crates/ambition_platformer2d_actor/src/avatar/character_execution.rs` or `crates/ambition_platformer2d_actor/src/avatar/mod.rs` | `the-movement-tuning-resolver-is-confined-to-one-file` |
| `crates/ambition_platformer2d_shared_tangle/src/construction/mod.rs`, `crates/ambition_platformer2d_shared_tangle/src/lifecycle/session.rs`, or `crates/ambition_platformer2d_publication/src/stage.rs` | `only-the-candidate-builder-hides-a-root` |
| `crates/ambition_platformer2d_shared_tangle/src/construction/mod.rs`, `crates/ambition_platformer2d_publication/src/transaction.rs`, or `crates/ambition_platformer2d_provider/src/lifecycle.rs` | `only-the-publication-authority-publishes-a-candidate` |
| `crates/ambition_platformer2d_world/src/collision.rs`, `crates/ambition_platformer2d_world/src/platforms/mod.rs`, or `game/ambition_demo_mary_o/src/bricks.rs` | `only-the-collision-world-composes-collision` |
