# Capability and runtime composition

**2026-11-21 planned revision:** Move from full-engine installation followed by
omission toward explicit selected owner contributions. Keep compiled offers,
installed native services, experience requirements and room permission as
different facts. [Capability linking and prepared
facets](capability-linking-and-prepared-facets.md) owns the design and bounded
pilots. The profile receipts below describe the current implementation; this
revision does not claim new runtime or Cargo absence.

**2026-10-26 scope change:** Default minimum engine games should run deterministic fixed-step
gameplay **without GGRS/rollback or Avian in their resolved dependency closure**; opt-in
rollback is needed for Smash, while Mary-O/Sanic may choose level-scoped synchronization and
Ambition may need peer-hosted independent rooms. These are goals to test, not claims the current
default feature closure satisfies them. See [architecture
reassessment](architecture-reassessment-and-composable-multiplayer.md), [ADR
0036](../../adr/0036-synchronization-is-an-optional-game-capability.md), and [ADR
0039](../../adr/0039-evidence-based-crate-boundaries.md). Keep runtime installation, compile
closure, state ownership and public API as independent acceptance gates.
**Scope:** installation, scheduling, prerequisites and supported absence of
engine capabilities. **Doctrine:** [engine architecture](architecture.md).
**Profiles and closure work:** A9 in the
[packet catalog](actor-monolith-work-frontier.md). **Priority:**
the [work queues](../queues/README.md). Readiness is assessed per authority; a claim that one
boundary is ready does not certify another.

## Measurements

Re-run these before you quote a number. Do not copy counts into other pages.

```bash
python3 scripts/measure/measure_foreign_system_ordering.py
python3 scripts/measure/measure_carveable_installations.py
python3 scripts/checks/check_facade_dependency_closure.py
python3 scripts/measure/measure_minimum_profile_closure.py --minimum
```

- `measure_foreign_system_ordering.py` is a syntactic inventory of foreign
  installations and orderings. A binary root counts as composition whatever its
  package is called. It does not prove semantic correctness.
- `measure_carveable_installations.py` lists upper-bound candidates. An
  "irreducible" label means two packages share a block without a suitable
  dependency edge; it does not prove semantic independence.
- `check_facade_dependency_closure.py` owns the facade closure count and fails
  any planning page that disagrees. It also fails if `ambition_render` re-enters
  the facade's mandatory graph.

The capability-footprint sentinel (`fixtures/minimal_game`) links 72 other
workspace packages besides the facade — the `ambition_closure` of
`scripts/baselines/capability-footprint-baseline.json`, a different subject
from the facade closure. Re-quote this sentence in the commit that changes the
baseline.

`ambition_snapshot` and `ambition_replay_messages` add two packages to this
closure. They supply codecs and message readers to existing capabilities.

The November 10 measurement includes the new geometry observation service
from `21bab8c44` and the NPC planning contract from `dc206fea9`. The consumer
links the planning contract instead of the HTN backend. The contract remains
an unrequested NPC dependency. The baseline counts that cost explicitly.

S0.3 adds `ambition_hit_spec` as a shared value contract. It adds one package
to this closure. It has no ECS, SDK, or simulation dependency. Shared guard
values replace the authored and runtime guard twins. The new contact policy
serves moves, projectile ports, and body reactions.

## Four independently testable contracts

- **Authority:** private state and its transitions have one coherent owner.
- **Installation and lifetime:** an installed capability runs and retires with
  only its documented prerequisites.
- **Compile closure:** an absent optional capability is absent from the
  intended dependency and feature closure.
- **SDK:** an external consumer uses semantic entry points, not internal
  topology.

A passing optional-plugin suite does not prove compile closure. A green SDK
allowlist does not prove a good API. A falling foreign-installation count does
not prove the new installer owns the behavior.

## Selection and room permission

The current `shared_tangle::capability::Capability` enum serves three relations:
plugin omission, room system gates and a partial mapping to content schemas.
These relations are not one-to-one. Collection and held use can consume the
same item vocabulary; an installed capture service can be permitted in one
room and dormant in another. A compiler can understand a schema without
installing its native interpreter.

The target composition selects native service owners and their prerequisites.
An App installs the union needed by its mounted experiences. Each experience
declares its requirements and each room retains local use policy. Native
plugins do not load and unload when a body changes rooms.

Schema, port, construction and rewind offers must describe that selected
composition. They must not advertise an executable operation solely because
its metadata occurs in the repository. Keep the current four proof axes:
deriving related offers from one selected owner does not prove dependency
absence or runtime behavior by itself.

### Optional domains are customers of the core

**State:** IN PROGRESS. Landed 2026-12-05 and 12-06: rest points (`ambition_shrine`),
the flight recorder (`ambition_platformer2d_trace`), the debris adapter
(`ambition_platformer2d_physics_debris`) and wave encounters
(`ambition_encounter_features`). This is the selected-contribution
path the revision at the top of this page plans, done one domain at a time.

The core is the chain no composition can leave out: construction, the
actor kernel, session, publication, the read models, the runtime, the host
and the provider. A domain the core names is in every game's closure, and
adding such a domain means editing the core's lists: its rollback rows, its
schedules, its read models, its construction and its retirement. The target
is the other direction. An optional domain depends on the core, uses the
core's public operations and phases as a game's own plugin would, and
installs itself. The facade's engine group
(`ambition_platformer2d::engine::PlatformerEnginePlugins`) adds each
domain's plugin under the Cargo feature named after its crate, as `bevy`'s
features select its `DefaultPlugins`. `all_capabilities` lists every
domain; a game that states its features names the ones its worlds use. A
composition without the facade adds the core group
(`ambition_platformer2d_runtime::PlatformerEnginePlugins`) and the domain
plugins it wants.

Measure where the core still names a domain with:

```bash
python3 scripts/measure/measure_core_domain_edges.py
python3 scripts/measure/measure_core_domain_edges.py --domain ambition_mount --sites
```

Each cell is a place the core knows a domain. The numbers locate the
knowledge; they do not rule on it. The body kernel legitimately names
combat. Do not copy the counts into a planning page.

**The cut, for one domain.** Read every site first and give each one of
these answers:

| The core site | Where it goes |
| --- | --- |
| It builds or reads a placed fact (a component that only says what was authored where) | The fact moves to the world crate beside its spec; the domain keeps the behaviour. `HealShrine` is `ambition_platformer2d_world::rest_points`. |
| It installs the domain's systems | The domain's own plugin, in the core's public phases |
| It orders against the domain's set | A public set owned below both, named for the guarantee (`lifecycle::CheckpointEstablish`), which the domain's set joins |
| It lends the core an operation that is really the core's | The core owns it and publishes it; the domain calls it. Checkpoint establishment is the session's (`checkpoint::RestCheckpoints`); the shrine only rests. |
| It declares the domain's rollback rows | The domain's plugin implements `snapshot::DomainDeclaration` (its rows and its session part), and the facade preset installs a domain only through `add_domain` (or `add_domain_group`), which adds the plugin and declares its rows with the schema recorder and, under a rollback host, with the backend's registrar. A domain's plugin cannot declare them itself (the backend's registrar is a type no domain names), and since 2026-12-06 there is no separate row list to keep in step with the installs. A composition that installs a domain outside the group (Ambition's boss content, the twin-track demo's relativity) calls `engine::declare_domain_rows::<D>` once beside the plugin, which declares the rows with both registrars; since 2026-12-09 no game crate spells a domain's rows once per registrar. |
| It asks whether the domain is installed (a profile check) | The domain's plugin declares itself in `capability::InstalledCapabilities`; the check reads that and names no crate |
| It installs, through the domain's plugin, a system that is not the domain's (the banner drain, a switch's authored verb) | The system moves to its owner in the core first. The domain keeps only an ordering against the owner's set. |
| A read model in the core reads the domain's presentation state (the camera read `EncounterView` for a fight's zoom) | The request is the core's, in the reader's own vocabulary, and the domain publishes to it under its own name (`camera_ease::RoomZoomRequests`) |
| It installs a native service whole (cutscene playback: state, systems, an input context, a script port, rollback rows) | The service is a crate above the core with one plugin for all of it. The facade's group adds the plugin unless the composition omits the capability, and declares its rows only then. A core system that declared two surfaces' input contexts is split, and each surface declares its own in the shared set |
| A core function takes a request type the domain owns (`spawn_encounter_mob` took the encounter crate's mob seed) | The request type sits beside the function. The domain is above the function and already names it |
| The facade's room preparation asks the domain what a room will need (a wave's cast, a fight's music) | One function in the facade's preset that answers from the domain when it is selected and with nothing otherwise (`room_wave_encounter`) |
| The session resets the domain's process-global state at a session edge | The plugin that installs the resource declares it: `lifecycle::reset_with_each_session::<T>(app)` beside its `init_resource`. An `Option<ResMut<…>>` member of the session's teardown bundle was the tell that the state belonged to a capability a composition may leave out. Since 2026-12-07 there is no teardown bundle: every session-lived resource, the time family, the match mirrors and the session's own latches included, is declared by its installer, and a resource with two installers is reset once. |
| The session's New Game reducer wipes the domain's registry or live state, or sweeps the domain's residue that outlives a room | The domain's own reducer in `lifecycle::CheckpointDomainApply`, run while `FreshRunRestore` exists: the boss registry, the live wave encounters, loose ground items and the hand (the item domain, at the end of its restore chain, so it follows the custody restore without the session ordering against it), a gun's placed portals, a recall mark. The session dismisses only summoned companions, which are combat's. |
| A room commit reads a fact the domain keeps beside the save, or the save as the domain's restore consequence will leave it (the occurrences still gone, a boss defeat taken back) | The domain's part is a `construction::CommitFactSource`, asked for a `CommitMoment` (now, after a New Game, after this restore). `PersistedFates::of_world` and the restore's prospect run the registered sources and name no domain. The source applies, to a copy, the same function its consequence runs. The runtime registers a source beside the plugin it adds, for a domain that construction's own dependencies keep below it (world returns installs itself with `WorldReturnsPlugin` but cannot name construction without taking its closure). |
| The session's checkpoint restore pins, applies or verifies the domain's inputs (the bag and mints a restore promises, the grants and spends it keeps) | The domain's inputs implement `lifecycle::DomainRestoreInputs` (a checksum; the type is the key). Its system in `lifecycle::CheckpointDomainPin` pins them at the acceptance, reading `RestoreUnderPin` and, for a checkpoint restore, `combat::events::ReplayUnderPin`. The accepted operation holds every pin (`PinnedDomainInputs`) and installs each as its `RestorePin<T>` for `CheckpointDomainApply`. A domain that owns objects the restore keeps where they are corrects their rows in `RestoreUnderPin::lifecycle`. |
| The session removes, at retirement, a resource whose presence means "a session runs" and whose type is the domain's (the frozen boss catalog) | Whoever installs it at activation declares `lifecycle::absent_outside_a_session::<T>(app)` |
| It calls the domain to finish something the core started (retiring a room's physics bodies) | The core states the fact on the entity and the domain reacts. A resident that is `lifecycle::RetiredByOwner` is marked `RoomRetired` instead of despawned; the debris crate observes the mark. |
| It calls the domain before a room's residents go, to move state that must outlive them (a live return timer becomes a dormant deadline) | The publication runs `lifecycle::RoomRetirement` at its accepted cut with `RetiringResidents` installed. The domain's system there moves its own state (`world_returns::transfer_live_returns`). |
| It asks the domain which bodies go with a body (the mount under a rider, to exempt it from a loading zone's wall) | The lifecycle custody relation, which the projections already write for every carrier: `custody_closure` over `InCustodyOf`. It is the rule a crossing itself uses, so the wall and the crossing cannot name different sets. |
| It is real integration between two domains (a hit breaking a wall) | The upper domain, or the one adapter that already depends on both. Not a callback the core holds. |

Then remove the manifest edge from each core crate, make the facade's edge
optional, add the feature to `all_capabilities` and to each game whose
worlds use the domain, and confirm with `cargo tree` that the featureless
facade no longer links it. A cut that leaves an operation in the domain
which another composition needs (authored checkpoints lived in the shrine
crate and were installed by the item pickup plugin) is not finished: the
absent capability must not take a core operation with it.

**Do not** add a registry, a trait object or a message to carry a call the
domain can make directly; the domain is above the core and may name it.
Do not keep a re-export of a moved type at its old path.

**Check each feature set, not only the workspace.** A workspace build
unifies features, so a crate that compiles there can fail alone: the debris
crate's motion module called a stub that existed only without Avian, and
only `cargo check -p ambition_app --features rl_sim` said so. After a cut,
check the featureless facade, the sim-only game and each tools persona.

**What the instrument reads now (2026-12-06).** It separates three
classes. Foundation crates carry their reason in the script: combat, damage,
shots and their travel, the body seed, sheets, the save, interaction and the
effect vocabularies are what a body that runs, jumps and is hit is built on,
so projectile travel is ruled core and is not a cut. Crates that are optional
in every core manifest naming them are listed apart: a feature already
selects them (dialogue, portals, the renderer, the menu, LDtk, the script
backends). The rest is the work list.

**The remaining rows are one cluster, not a queue.** Bosses, mounts, held
items, abilities, the item pickup crates, the encounter vocabulary, match
rules, breakables and world returns each reach the movement-only closure
through another row as well as through the core
(`cargo tree -p ambition_platformer2d --no-default-features -e normal -i <crate>`):
no one of them leaves the closure alone, and the actor kernel names seven of
them. So the order is by column, not by row:

1. **Session.** Done for bosses and world returns (2026-12-06): teardown,
   the New Game reducer, the restore's prospect and the restore's pin, apply
   and verification name no capability's state (the rows above). The pin was
   the last central copy: one function decided which boss defeats, reward
   grants, bag spends and custody rows a restore keeps (Q151 ties the grants
   to the defeats). It is now a step the domains contribute to, as they
   already did for the apply step and the consequences. The accepted
   operation stays the one store, so a cancelled or retired restore drops
   every domain's pin with it. The mint recipes moved below the item crate
   the same day: a room is prepared from them, so they are a continuity
   input like the occurrence ledger (`lifecycle::{MintedItemBaseline,
   RetainedMintRecipes}`). The session pins the checkpoint's recipes with
   the ledger and custody (`CheckpointRestoreInputs::minted`, none for a New
   Game); room preparation, construction and the runtime read them there;
   the item domain captures and keeps them. The save horizon follows: the
   session reads and writes the mint rows beside the ledger rows they are
   keyed by (`durable_horizon::mint_recipes_from_save`, `MintedItemRows`) and
   adopts the recipes at a load with the ledger; the item domain adopts only
   its bag and purse. The session's code names no item-pickup type now (the
   crate is a dev-dependency, for the checkpoint fixtures). A participant's
   leave is a prepare step with a veto (`lifecycle::ParticipantLeavePrepare`,
   2026-12-06): the session installs `LeavingBodies` and runs the step, a
   domain stages its effect or refuses, and the session applies the staged
   effects, ends the membership and retires the bodies only when nobody
   refused. The item domain stages the put-down of what the bodies hold
   (`release_what_leaving_bodies_hold`); a release with nowhere to go
   refuses. The leave runs as one command of the session's system, where
   that system's commands applied before, so no exclusive system joins the
   schedule. The session names nothing of `ambition_held_items` outside its
   tests (2026-12-07): the save's pose overlay
   (`publish_durable_pose_overlay`) is the item domain's, in its checkpoint
   horizon plugin, and the occurrence mirror reads `CustodyRestoredOnLoad`,
   a marker the item domain states by requiring it on `ItemCustody`. Match
   activation is the session's own and stays.
2. **Construction and publication.** Read 2026-12-06 for bosses
   (`--domain ambition_boss_encounter --sites`). The recipe registry is
   already open: `ActorConstructionRegistry` maps a `RecipeId` to a function.
   Three things beside it are closed and hold the boss crate's types:
   - **The frozen catalog.** `ActorConstructionServices::boss_catalog`,
     `GenerationMechanics::bosses`, `ActiveSessionBosses` and the
     `boss_catalog` parameters of the publication's first-room and stage
     functions. **Optional since 2026-12-06:** the core no longer initialises
     a `BossCatalog` (`BossEncounterSimulationPlugin` does), the provider
     freezes `ActiveSessionBosses` only when the App has a catalog, and
     `GenerationMechanics::bosses`, `RoomFeatureConstructionPlan::prepare`
     and the two planners take `Option<&BossCatalog>`. A boss row planned
     without one refuses the room (`ActorConstructionError::BossWithoutBossDomain`),
     so a boss-free composition carries no default catalog. The neighbour
     prefetch plans with the frozen catalog, as the door does, where it read
     the App's. [Capability linking](capability-linking-and-prepared-facets.md#candidate-inputs-without-a-universal-field-bag)
     owns the answer and rules out the short one: the owner contributes its
     prepared candidate value to the selected generation and exposes a typed
     view, in explicit typed fields of the selected native composition. The
     generation inputs do not become a map of `Any` services, and the
     coordinator does not gain a field for each capability. The catalog also
     takes part in the mechanical fingerprint (`boss.catalog`) and in a
     reload's pending claim (`candidate_bosses_for`), so the cut is a facet
     with those three operations, not a moved field.
   - **The planning reads.** `planned_boss_profile`,
     `preflight_encounter_scripts`, the boss arm of `mount_capabilities_of`
     and `authored_actor_requests` read a boss's behaviour to plan its row.
     They become the boss domain's preflight, registered beside its recipe.
   - **The body assembly and the spawn kind.** `SpawnActorKind::Boss` holds
     `BossOverrides`, and `spawn_boss_with_overrides_into` (about 300 lines
     in the actor spawn crate) assembles the boss body. The assembly is the
     boss domain's recipe; it moves once the two reads above no longer make
     construction depend on the boss crate, because the boss crate will then
     depend on construction.
     **Moved below construction, 2026-12-06:** `BossOverrides` is defined
     beside the phase triggers it carries (`ambition_characters::boss_encounter`),
     and the assembly is the boss domain's (`ambition_boss_encounter::assembly`:
     `spawn_boss_with_overrides_into`, `spawn_staged_boss_into`; the boss
     half of the programmatic spawn road was deleted on 2026-12-07, see the
     note on the programmatic road below). The actor spawn crate no longer depends on the boss
     crate; the boss crate depends on it for the common seed and the character
     grant.
     **Rows erased, 2026-12-06:** construction names no boss type and no
     longer depends on the boss crate. A domain's row is
     a character row carrying a `CharacterFacetRow`, a shared
     `dyn CharacterFacet` that answers the questions construction asks a row
     (recipe, family, summary, payload bytes for the plan's identity, mount
     capabilities, preflight, fate) and states the role around the body
     construction builds (see the 2026-12-07 note below). The planners take an
     `Option<&dyn RoleRowPlanner>` (`authored_rows`, `staged_row`); a room
     that places a boss with none refuses with `BossWithoutBossDomain`. The
     boss domain implements both (`ambition_boss_encounter::rows`: `BossFacet`,
     and the planner on `BossCatalog` and on the session's frozen
     `ActiveSessionBosses`, which `GenerationMechanics` carries as the
     planner). The publication coordinator names the boss crate only in its
     tests.

   Order: the cleared-placement predicate (it is the save row's, so
   persistence owns it), the frozen catalog, the planning reads, then the
   assembly.

   The cleared-placement parameter (`ClearedBossPlacements`) is the save's,
   in `ambition_persistence::save` beside it (2026-12-06).

   **Resolved at planning, 2026-12-06.** A boss row carries what it is built
   from: `ambition_boss_encounter::ResolvedBoss` (behaviour, encounter and
   reward seed, worn sheet, the baked record its metrics come from, the
   provider's birth kit), which `BossCatalog::resolve` answers from the
   placement's own keys when the row is planned (`BossFacet::Authored` and
   `BossFacet::Staged` carry it). The assembly and the
   scratch's sizing read no catalog, so `ActorConstructionServices` holds
   none, the plan's identity covers the resolved values through the row's
   payload, and the planning reads (`mount_capabilities_of`,
   `preflight_facets`, `preflight_actor_relations`) read the row
   (through `CharacterFacet::mount_capabilities` and
   `CharacterFacet::preflight`). Runtime construction and
   summoning no longer require a boss catalog, and the hosted world no longer
   links the boss crate. The planners' input is now the boss domain's
   `RoleRowPlanner` (see the erased rows above), the shape
   [Capability linking](capability-linking-and-prepared-facets.md#candidate-inputs-without-a-universal-field-bag)
   rules on.

   **What construction already has, read 2026-12-06.** Two mechanisms carry
   work a core enum does not name, and neither fits a boss as it stands:
   - *Capability lanes* (`publication/src/construction/capability_lanes.rs`):
     a second `ConstructionDomain` beside the actor lane, as gravity zones
     are. A lane is a named field of the room plan and takes no services.
     A boss cannot be a lane: relations are closed inside one plan, and a
     boss is the pilot end of a mount link, which the actor lane checks
     from the row (`mount_capabilities_of`).
   - *The placement row* (`ActorConstructionParams::Placement`): a generic
     authored record beside the lowering function its owner registered,
     frozen at preparation. It is in the actor lane, so its body can join
     the same relations. This is the shape a boss row can take. Two things
     are missing. A placement row answers no mount capability today (a
     link names enemy and boss ids only), so that arm has to read the row.
     And the row has no access to the boss domain's frozen value: a
     lowering function is a plain function, and `ActorPlacementContext`
     holds the cast, sheets and brain profiles, with no place for a
     domain's catalog.

   **So the catalog question is narrower than "where does the field go".**
   The assembly reads the catalog at three points
   (`size_from_character`, `sheet_for_behavior`, `birth_kit`) and the
   planner at one (`authored_boss_behavior`). Each is a lookup by the
   placement's own keys. If the boss domain resolves them when the row is
   planned and the row carries the result, the recipe needs no catalog, the
   plan's identity covers the resolved values through its payload bytes,
   and `ActorConstructionServices::boss_catalog` goes. The catalog is then
   an input of planning only, and the one thing left to decide is how the
   boss domain's planner is handed the catalog frozen for the generation
   being planned (active or candidate) without the coordinator holding a
   field for it. [Capability linking](capability-linking-and-prepared-facets.md#candidate-inputs-without-a-universal-field-bag)
   rules on that. A value the owner contributes to the generation with its
   own operations (its fingerprint part, its reload claim, its rows for a
   room) and reads back only through its own typed view meets that page's
   text; a by-type bag or a lookup at tick time does not.

   **Two more facts that bound the answer, read 2026-12-06.**
   - *An owner's closure is already how a room's contents are contributed.*
     `RoomFeatureConstructionPlan::prepare` is a pure function, and beside
     the placement lowering registry it takes `RoomContentStagingRegistry`:
     closures an owner registered, run every time a room is staged
     (activation, transition, reset, reload, restore), each under an owner,
     source and schema identity that reaches the fingerprint. A closure can
     hold the value its owner froze. So the boss domain's planning needs no
     new step and no world access: it is a registered contribution of that
     kind, holding its catalog. What the existing registry lacks for it is
     the row form (a stager returns `SpawnActorRequest`, whose boss kind is
     the boss crate's type) and a registration per generation (stagers are
     registered once per App, and a candidate must plan with its own
     catalog).
   - *The recipe is not the domain's to supply.*
     [Construction](construction-and-reconstitution.md) rules out
     independent plugin spawn callbacks and a second body builder: one body
     uses one coordinated construction path, and a domain facet contributes
     typed work to it. The boss assembly already builds on the common seed
     (`ActorClusterSeed::new_character_in`, `initialize_prepared_character_with`);
     what is its own is the sizing scratch and the role's components. So
     the end state is the common character row plus a boss role the row
     carries resolved, not an opaque row with a boss constructor. That puts
     the kernel's half (item 3) before this one: while the kernel filters
     on `BossConfig`, the role cannot be an ordinary grant.
     **Done 2026-12-07: a boss is the ordinary character row carrying the
     boss facet.** `ActorConstructionParams::Role` is gone. A boss row is
     `CharacterBody { faction: Boss, authored: <its character and box>,
     facet: Some(CharacterFacetRow) }`, and the facet (`dyn CharacterFacet`;
     the boss domain's `BossFacet`) answers the planning questions (recipe,
     family, summary, payload, mount capabilities, preflight, fate).
     Construction builds the body: it resolves the row's character, the
     preflight refuses a character the cast has not prepared, and the facet
     is handed a `CharacterBodyBuild` (actor spawn) whose two steps are
     construction's — the body is spawned from the character's seed once
     (`seed`) and wears its character once (`wear`: the grant and the mount
     role). The facet states the role around them (`build_boss_body`) and
     cannot skip either, because each step consumes the one before. The
     refusal a facet raises is domain-neutral
     (`ActorConstructionError::FacetRefused`), so construction no longer
     names the encounter's script error. The programmatic spawn road builds
     the same `CharacterBodyBuild` (`spawn_boss_with_overrides_into`).
     **The programmatic road is construction too (2026-12-07).** A
     `SpawnActorRequest` (scenario setup, an RL reset, a dev command) was
     drained by two out-of-plan appliers (`apply_spawn_actor_requests`,
     `apply_boss_spawn_requests`) that gave a body no plan identity, refused a
     limbed host and wired grudges by hand. Both are deleted. The runtime's
     `staged_actors::construct_spawn_actor_requests` plans the frame's
     requests as the rows a stager of the requester's live room plans
     (`staged_actor_requests`) and commits them through the executor
     (`runtime::construct_staged_in_room`: a `RuntimeConstruction` whose
     source is the room, the rows naming their own placement identities,
     built as the save recorded them). A programmatic giant now builds with
     its hands, and a grudge is a planned relation. The roads that stayed beside
     it are construction too (2026-12-07):
     - an experience's session contents (`SessionContents::stage_actor`)
       plan the same staged rows and commit them inside the candidate
       session (`runtime::construct_in_session_candidate`, the candidate's
       own save for fates);
     - a hosted guest commits the host's replicated spawn rows onto the
       entities replication allocated (`ConstructionPlan::commit_replicated`,
       the one executor with the root given instead of spawned);
     - an encounter wave's mobs are `EncounterMob` rows committed into the
       live room the wave asked for (`ambition.encounter-mob`);
     - a dividing body's halves are summoned rows of calling `Offspring`,
       created by the dying body (`RuntimeConstruction::prepare`, its
       identity their parent);
     - the cut-rope victory NPC is an interactable-NPC placement row the
       content stages into its room (`construct_staged_in_room` with an
       initializer for the celebrant's own facts).
     `spawn_staged_actor`, `spawn_staged_boss`, `spawn_runtime_minion` and
     `spawn_encounter_mob` are deleted. A participant's body (a home body, a
     joining seat, a match seat) is built by the seat road, which states who
     drives it; it is not an occupant of a room's plan.

   **A staged request is a second door.** `SpawnActorKind::Boss` carries
   `BossOverrides`, and `spawn_staged_actor_into` calls the same assembly
   with the catalog. Whatever the authored row becomes, the staged road
   takes the same resolved form, or the catalog stays in the services for
   it alone.
3. **The kernel.** It excludes bosses from the ordinary update, damage,
   perception and target-volume passes by filtering on `BossConfig`, and
   runs boss-only passes beside them. That is the unfinished half of the
   boss common body; a marker that renames the filter would be a second
   body contract and is not the fix. Mounts and held items are named by the
   kernel for real integration (a rider's pose, a carried item crossing a
   room) and need their own seams.

   Not every kernel name is a filter. Some read a boss's config for a fact
   that belongs to another vocabulary, and those leave one at a time. The
   limb router was the first (2026-12-06): it read a riding boss's
   `BossConfig` for which of its moves drive its host's hands. The route
   types and the rider's table are limb vocabulary now
   (`ambition_characters::actor::limb::{LimbMotion, LimbRoute, LimbRouting}`),
   the boss assembly grants `LimbRouting` beside the pilot role, and the
   router names no kind of rider. The dismount rule was the second: a rider
   whose mount dies gets a brain derived from its kit, and the rule skipped
   a rider carrying `BossConfig` and one carrying `MatchSeat`. Those were two
   owners' names for one fact, `ambition_characters::brain::AssignedBrain`:
   the brain was chosen for the body. The boss assembly and the match's
   seating grant it, the rule names neither owner, and a game's own scripted
   rider can state it. A granted fact is rollback state like the config it
   came from: both have a row, and a row that holds a value has a value
   probe (`rollback_exit_oracle` refuses a presence-only one).

   The kernel read a match seat the same way, and a seat turned out to be
   statements about a body in the body's own vocabularies. Its brain is
   assigned (above). It knows where its opponents are:
   `ambition_combat::components::KnowsTheFight`, the fact a summon into a
   fight already stated under a summon's name, which the match now grants
   with the seat. And its touch is not an attack: the match's preparation
   builds the seat's body with no contact damage, as a summoner declines the
   hazard for a mount, so the contact pass has no rule about seats. The
   two reads left after that (the terms a match puts on the kit a seat
   wears, and the match as the context of the bark draw) went 2026-12-18:
   the match publishes both in lower vocabularies (`SeatTermsBook`,
   `MatchRandomContext`; see the record under "Optional domains"), and the
   kernel links the match only in its tests. Read the rest of the boss rows the same way
   (`--domain ambition_boss_encounter --sites`, the `actor` rows): a site
   that takes one authored fact from the config is a grant in that fact's
   vocabulary; a site that asks "is this a boss" is the filter above.

   Two of those went 2026-12-06. Which attackers hit heavy was asked as
   "is the attacker a boss" by the actor damage pass and by the player's
   (`ambition_damage`); it is `ambition_combat::components::HitsHeavy`,
   granted by the boss assembly, and `ambition_damage` no longer links the
   boss crate. The contact pass skipped a boss whose encounter was `Dormant`
   or `Intro`; the encounter now derives the boss's
   `ContactThreatWithdrawn` from its phase every tick before the contact pass
   (`withdraw_contact_outside_the_fight`, required by `BossEncounter`), as
   a fading body's tactics derive theirs, so the contact pass names no kind
   of body.

   **The filter, read 2026-12-06.** The boss body is the common seed's
   (`ActorClusterSeed::new_character_in`), so it has an actor cluster; the
   comment in `tick_actor_brains` that says otherwise is stale. What keeps it
   out of the ordinary passes is what each pass would do to it:
   - *Damage.* Done 2026-12-06. A boss is a complete combat body, so the
     strike resolver, the projectile body road, thrown items and scripted
     blows all name it (`HitTarget::Body`), and `apply_actor_hit` receives
     it; the boss arm (`boss_hit.rs`), the projectile's boss contact and the
     actor pass's `Without<BossConfig>` are gone. The arm's policies are
     stated in the body's vocabularies by `ecs::state_boss_reception_facts`
     before every hit: phase invulnerability is `Invulnerability::ENCOUNTER`,
     the conductor's floor is `HealthFloor`, a guarded hull is `TurnsBlows`
     (a `Protected` reception), the playtest aid is `PlaytestShotFloor`. A
     blow without launch or freeze is the seed's `BlowResponse::Stands`
     (`CombatTuning::blows`); the death belongs to the ruleset
     (`RulesetOwnsDeath`), and its drops are body data (`DefeatDrops`). The
     death edge (phase kill, banner, ragdoll) is `update_boss_encounters`'s,
     for a hit and for a conductor's passed blow alike.
   - *Hurt volumes.* Done 2026-12-06. A boss without authored hurtboxes
     was published by its own pass, from its parts sampled at the frame it
     is drawn at. The owner now states where its body is hurt
     (`ambition_combat::components::HurtSilhouette`: withdrawn, or its
     parts), the boss domain's `ecs::state_boss_reception_facts` states it
     before each of the two publications, and `refresh_body_damageable_volumes`
     publishes every body by one order: withdrawn, authored hurtboxes, stated
     parts, the body box. The sleeping successor (Inugami in Wolfenstein's
     body) is the withdrawn case.
   - *Brain.* Done 2026-12-06. The pattern is a `Brain` arm
     (`StateMachineCfg::BossPattern`), and `tick_actor_brains` ticks it with
     every other brain through the common dispatch. What it reads beyond the
     shared snapshot (encounter phase, room size, front-wall clearance, its
     live move, its target's body, its HP pool) the encounter states on the
     body before brains decide (`ambition_characters::brain::boss_pattern::PatternSituation`,
     `ecs::state_boss_pattern_situations` in `ActorDecisionSet::Prepare`), and
     the common tick copies it onto the snapshot. The fire intent is the
     boss domain's projection after the frames are published
     (`ecs::publish_boss_attack_intents`): the pattern's request. A possessed
     boss is driven by the participant input like any driven body; its own
     second player-brain tick is gone.
   - *Actions.* Done 2026-12-06. A driven boss's presses start its moves
     through the common trigger (`trigger_moveset_moves`), with its buffer,
     locks and cancel rules. The assembly binds its moveset's verbs
     (`attack_moveset::bind_possessed_verbs`: the authored `possessed_verbs`,
     else slot 0 and the signature special), so its scheme and prompt derive
     from the moveset like anyone's. A press enters its move at the strike
     (`PressesEnterAtStrike`), because its moves are an encounter's
     telegraphed beats. The boss's private press map, its `Technique` slots
     and the trigger's possession branch are gone; the boss trigger starts
     only the pattern's beats. A possessed boss's Projectile press now fires
     its ranged action (the `ranged` verb), not its special. A boss knows its fight
     (`KnowsTheFight`), so it reads the global target as before.
   - *Populations.* Done 2026-12-06. Crowd observation and the perception
     readers take a boss like any body: the crowd counts a fighting body by
     its crowd kind, not by what it is.

   The kernel names no boss now, and since 2026-12-14 it does not depend on
   the boss crate. The pattern's tick is beside its vocabulary
   (`ambition_characters::brain::boss_pattern::{tick, control_flow}`), so the
   common brain dispatch calls down. The boss domain's plugin installs its own
   two decision systems: the situation in `ActorDecisionSet::Prepare` and the
   attack request in `schedule::AttackIntentsPublished`, a public set that the
   kernel places and that the steer slot and the limb router order after.
   The item pickup crate kept the boss crate in the kernel's closure: a
   restore keeps the reward grants of the defeats it keeps (Q151), and a
   replay takes back a retracted defeat's mints, so it read the boss
   domain's defeat ledger. The ledger, its retraction message and its set
   are below both domains since 2026-12-14
   (`ambition_combat::defeats_since_checkpoint`); the boss domain records
   and retracts, and the item domain reads. `cargo tree -p
   ambition_platformer2d_actor -e normal -i ambition_boss_encounter` prints
   nothing.

   The runtime's schedule followed (2026-12-14): the boss body's tick, its
   strike trigger, its strike read-model projection, its animator and its
   reception facts are installed by `BossEncounterSimulationPlugin`, which
   orders them against the common systems and the public sets
   (`CombatSet::Trigger`/`Playback`, `WorldPrepSet::AfterIntegrate`,
   `WorldPrepVolumesPublished`, `DamageFacingVolumesPublished`). The new
   `WorldPrepVolumesPublished` names the first publication of damageable
   volumes, as `DamageFacingVolumesPublished` names the second. A game's
   two progression slots, which the boss crate defined and the runtime
   anchored, are the chain's own `ProgressionSet::EncounterVictory` and
   `ProgressionSet::QuestReward`. The replay retraction of boss defeats, its
   checkpoint-restore twin and the commit fact that builds a retracted boss
   alive are the boss plugin's too. The installation followed the same day:
   `ambition_boss_encounter::BossEncounterPlugins` (the simulation and the
   `boss.*` conditions, with the domain's rows as its `DomainDeclaration`)
   is a selected domain, which the facade's engine group adds under its
   `boss_encounters` feature, as it adds wave encounters. The plugin
   declares its capability (`InstalledCapabilities`), so the profile check
   names no boss plugin, and the core group's rows no longer include the
   boss rows. The conducted facing is the boss plugin's system in
   `BossSteerSlot`, and the fall rescue counts a room's bosses by the
   combat read-model every boss carries (`BossPhase`). What the runtime
   still names of the boss domain: the extension ports (their install
   order is the lowering order) and the frozen catalog (content identity,
   room loading, staged actors, live presence and the provider's
   generation). The crate stays in every closure until those
   go, so the feature selects the installation, not the link.

   Measured 2026-12-14 before cutting further
   (`measure_core_domain_edges.py --domain ambition_boss_encounter`): the
   runtime has 6 files and 11 uses, the provider 26 uses in its lifecycle,
   the read models (`ambition_sim_view`) 19, and the publication 2. The
   asset catalog (`ambition_platformer2d_assets`) also links the crate for
   the boss sprites. The construction crate does not: it reads a role
   planner through `RoleRowPlanner`. The frozen catalog is one value with
   five steps: the reload stages a candidate
   (`PendingGenerationInputs::bosses`), the provider freezes it, the
   fingerprint dumps it (`boss.catalog`), adoption installs it
   (`ActiveSessionBosses`), and the room builders read it. To remove the link,
   those five steps need a contract that a domain registers, with no
   named type in the provider. Bosses are the only optional domain with a
   frozen catalog, so that contract would have one implementor. It waits
   for a second domain whose catalog is frozen with the session. The
   extension ports keep their place because their install order is the
   lowering order. A port slot that a domain can fill from its own plugin
   is a change to the extension host, not to the boss domain.

   Placement interpreters follow the same rule (2026-12-14): the item
   domain's plugin registers the pickup and chest interpreters, so the
   publication crate depends on the item crate only for its fixtures. A
   composition that leaves the item domain out refuses a room that places a
   pickup (`PlacementLoweringError`), as it refuses any unknown kind.
   Breakables followed the same day: `ambition_breakables::BreakablesPlugin`
   registers their interpreter and the `breakable.broken` condition, and the
   publication crate no longer depends on the breakables crate. Their
   systems followed 2026-12-18: `BreakablesPlugin` places them, and the
   core group adds the plugin as a member, so `disable` can see it. In
   `WorldObjects` the breakables' chain runs in `schedule::BreakSlot`, a
   shared set the runtime places after `open_ecs_chests` and before
   `regrow_pickups`, so the domain names neither system. Their volumes publish after
   `WorldPrepVolumesPublished` and before `FeatureWorldOverlaySet`. These
   are the same places the runtime's two chains gave them, so the order is
   unchanged. The contact consumption ports followed the same day: their
   adapters and action domains are the domain's (`ambition_breakables::extension`),
   and the runtime calls `install_consumption` at the same place in its
   ordered port list, because the host lowers request ports in install
   order (as it does for the boss, combat and ability ports). The collision
   overlay followed the same day: the runtime's rebuild clears the overlay
   and adds the rebound surfaces, and the domain's
   `contribute_breakable_blocks` runs in `schedule::OverlaySlot`, which the
   runtime places in `FeatureWorldOverlaySet` after the rebuild and before
   `advance_hazards`. It puts each standing breakable's block at the front of
   its room's list, in query order, and takes out a broken breakable's
   rebound surfaces, so the overlay is the same as the rebuild made it. The
   runtime still names the domain for its rows, that install call and its
   creation port, which lowers through the runtime's object behaviors
   (`--domain ambition_breakables --sites`). The kernel's strike went
   2026-12-18 (the record below). The domain stays in every closure until
   the runtime's names go.

   The actor kernel's one read of world items went 2026-12-18. The
   Interact selection read a chest's `ChestFeature`, `Opened` and
   `FallingChest` to offer it. It now reads `markers::OpensOnPress`, a
   value below both that a chest requires. The runtime schedules
   `containers::offer_chests` (it already schedules the chest's opening and
   its fall) after the input commit and just before the selection, so the
   answer is the same in every profile, the one without the inventory
   capability included. The actor crate no longer depends on
   `ambition_world_items`; the runtime and the read models still name it
   (`--domain ambition_world_items --sites`).

   The actor kernel's one read of abilities went the same day. Its aimed
   teleport asked `ambition_abilities::traversal::blink::blink_target` for a
   line teleport's landing: a cast and an overlap test against the
   collision world, which is the core's operation. It is
   `ambition_platformer2d_core::movement::blink_target` now, with its tests,
   and the held blink and the teleport both call it there. The actor links
   abilities only in its tests.

   The actor kernel's reads of the match went the same day. The persona
   derivation read the roster for a seat's borrowed repertoire, its move
   damage and its movement body, and a hit's bark draw read the match
   receipt for its random context. The seat-body rule is
   `ambition_combat::worn_kit::SeatBodyRules` now, and seating and the
   re-wear of a seated body both call it. The match publishes
   `worn_kit::SeatTermsBook` from its roster (`publish_seat_terms`) and
   `sim_random::MatchRandomContext` from its receipt
   (`publish_match_random_context`), each tick. The runtime runs each writer
   just before its reader, so the answers are the same. The seat terms are
   not gated on the roster's change detection: a probe found that a hosted
   Smash match published its roster in a way the gate did not see. The actor
   links the match crate only in its tests.

   The actor kernel's spawns of item drops went the same day. The death
   path built a defeat's bounty coin, heart, ability pickup and dropped
   weapon with the item crate's functions, and held the economy's policy
   (the bounty, which enemy kinds drop a heart). It now states the spoils
   of each defeat as a fact, `ambition_combat::loot::DefeatSpoils`: whose
   defeat, where, the world economy's share when the defeat runs it (the
   body's catalog id and its own weapon), and its role's drops. The item
   domain reads the fact in the same tick
   (`ambition_platformer2d_items::loot::drop_defeat_spoils`, which the
   runtime chains just after the hit resolution), owns the policy and
   builds the drops, in the order the old path built them. A first version
   the same day kept the calls in place through a function the runtime
   installed; that was a callback the core held, which the cut table above
   rules out. The actor links the item crate only in its tests.

   The camera read model's read of the developer tools went the same day.
   The camera resolve read four of `DeveloperTools`' settings (a fixed view
   size, the overview and its scale). It reads
   `camera_ease::CameraDebugView` now, the request in the camera's own
   vocabulary, which the dev tools publish from their settings in
   `camera_ease::CameraDebugViewPublished`, before `CameraObservationSet`.
   The settings stay the dev tools' (they are saved with the dev profile).
   The read models no longer link `ambition_dev_tools` outside their tests.

   The item domain's collection phase went to its plugin the same day. The
   runtime's `FeatureCollectionSchedulePlugin` installed the pickup tosses,
   the timed collect locks, the magnet and the collection, and chained the
   magnet before the collection. `ItemPickupSimulationPlugin` installs
   them now, with the same sets and the same order, so a composition that
   disables the item domain does not run them. The runtime keeps the
   abilities' mana refill, after `PickupCollect`.

   The actor kernel's strike on a breakable went the same day. The
   bodies' hit drain (`apply_feature_hit_events`) also chose which
   breakables each hit reached, kept the swing's repeat-hit keys for them
   and called the domain's strike: a hit breaking a wall is integration
   between two domains, so it belongs to the upper one. The breakables
   domain reads the same hits now (`ambition_breakables::hits::apply_breakable_hits`),
   in `schedule::ObjectHitSlot`, which the runtime places just after the
   bodies' drain and before the spoils drop. A hit names a body or a world
   object, never both, so no hit is applied twice. The outgoing scales a
   driven attacker's hit takes are one rule both drains read
   (`PlayerDamagePolicy::dealt_by`). The bodies' volume publication left
   breakables out by their type; it now reads
   `components::VolumesPublishedByOwner`, which a breakable requires. Two
   things changed order, both inside one tick: a body's hit and a
   breakable's hit from different events no longer interleave (all the
   bodies' hits apply first), and the breakables' commands apply at their
   own sync point. Neither changes what a hit does. The actor links the
   breakables crate only in its tests.

   Two of the actor kernel's lighter reads of held items went the same day.
   The holding hand (where a body holds a weapon, and where a hand shot
   leaves) is body geometry: `ambition_combat::body_landmarks::holding_hand_world`,
   with its fixed fallback `fixed_hand_world_pos`, which the mount crate
   held as a rider's hand and which only the held-item domain used.
   `DrivenBodies`, the bodies whose presses are somebody's, is press
   vocabulary: `ambition_platformer2d_interaction::DrivenBodies`. The rest
   point no longer depends on the held-item crate, and the held-item crate
   no longer depends on the mount crate. A death's carried object followed:
   the death path asked whether the dying body carried a world object, to
   mint no weapon for it (the object comes down by custody). The spoils
   fact now names the body (`DefeatSpoils::body`) and the item domain asks
   when it drops them. No custody changes between the two reads in one
   tick, so the answer is the same. The bodies' custody projection
   (`project_body_custody`) left items out by their type; it reads
   `lifecycle::CustodyProjectedByOwner` now, which a ground item requires,
   as the volume publication reads `VolumesPublishedByOwner`. The kernel
   still names held items for custody: the crossing cohort, errands,
   scripted item acts and performances.

   The read models' geometry provider for breakables (`combat.breakables`,
   their impact bounds for F1) is registered by `BreakablesPlugin`, as the
   observation registry intends: the owning crate installs its provider.
   The read models' other rows for breakables followed (2026-12-18). The
   feature view index, the dynamic feature facts and the sever cuts read
   the breakable type. The read models stay the core's. The domain states
   its rows in the core's set for them (`ambition_sim_view::DomainFeatureRows`):
   its feature views into `StatedFeatureViews`, which the index takes at
   the rank the breakables had, its facts after the core's, and the whole
   sever-cut view. The read models no longer link the breakables crate.
   The pickups and chests followed the same day. The item domain lowers
   both, so it states both rows (`ambition_platformer2d_items::view_rows`):
   the pickups before the chests, as the index read them, and the reward
   chests and minted pickups in the dynamic facts. The index takes the
   stated rows before its own families, so the three families keep their
   rank. The read models no longer link `ambition_platformer2d_items`.
   The abilities went next. The recall marks' beacons are rebuilt by the
   domain that drops the marks, and the lit fuse on a thrown bomb is stated
   on its ground-item row after the core rebuilds the rows
   (`ambition_abilities::view_rows`, in `DomainFeatureRows`, which now also
   follows the ground items). The HUD's mana meter reads the pool the entity
   catalog declares as Mana (`ambition_entity_catalog::mana::MANA`), which
   the abilities crate only re-exported. The read models no longer link
   `ambition_abilities`.
   The bosses went the same day. The boss domain states each boss's
   feature view and rebuilds its render and frame rows
   (`ambition_boss_encounter::view_rows`). The actor family no longer
   leaves bosses out by their type: a boss's stated row comes first, and
   the first row wins. A nameplate waits for the boss's title card by the
   boss's own render row (`BossRenderView::introduced`), not by its
   encounter phase. The render row's stage is the read model's own
   (`BossStageView`): the boss domain states it from the conductor's
   request, and sim_view no longer re-exports the port's type. The read
   models link neither `ambition_boss_encounter` nor the boss port.
   The world items went last of the read models' item names. The item
   domain rebuilds the world items' view beside the chests it states:
   world items cannot state it themselves without taking the read models
   into their closure (28 crates to about 70). The interaction reach
   observer explains a container by the fact the press reads
   (`markers::OpensOnPress`), not by the chest type, so its role is
   `container` and its refusal is the one the press has. The read models no
   longer link `ambition_world_items`.
   The projectile step went next. It chose which breakables a shot reaches
   by the breakable's own state. A shot strikes a world object by a fact
   its owner states now (`components::StruckByShots`, which a breakable
   requires), restated every tick in `schedule::ShotTargetSlot`, which the
   runtime orders before `ProjectileStepSet`, as a chest states
   `OpensOnPress` before the Interact selection. `ambition_projectile_combat`
   no longer links the breakables crate; the runtime and the facade are the
   breakables' last core edges.
   The runtime's edge went the same day. Breakables are the facade's
   `ambition_breakables` feature, and the facade's engine group adds them
   with `add_domain`: `BreakablesPlugin` states its rollback rows and
   installs its interpreter, systems and script ports (consume self, consume
   by contact, the destructible state). A prop is a breakable, so the ports
   that create props, `world.create_breakables` and `world.create_objects`,
   are an adapter between the runtime's behavior bindings and the breakables
   (`ambition_platformer2d::object_creation`), in the facade, the one crate
   that depends on both. A build without the feature refuses a room that
   places a breakable, offers neither port and keeps `world.create_actors`.
   Each request port lowers after the port installed before it in its phase,
   so the breakables' ports now lower after the core's. The runtime still
   offers the `broken` event under the breakables' owner ID: the event and
   its message (`BrokenCommitted`) are the core's vocabulary, as `defeated`
   and `collected` are. The movement-only sentinel no longer links the
   crate (74 crates to 73).
   The held items left the read models the same day. The held items cannot
   state their rows: the read models depend on the kernel, which depends on
   them. The domain left out with them (`Capability::HeldUse`) states the
   rows (`ambition_abilities::view_rows`): it rebuilds the ground items in
   `GroundItemRows` and states a lit fuse after that set, and it states on
   each held item row the load two bodies carry and the material of the
   object in the hand. The core rebuilds the held item rows with neither,
   in the read model's own carry type (`CarryGeometry`), and `DomainFeatureRows`
   now follows those rebuilds. The read models no longer link
   `ambition_held_items`.

The encounter vocabulary (`ambition_encounter`) held two things. Its switch
half is the core's and moved 2026-12-06 to
`ambition_platformer2d_interaction::switches` (the feature, the activation
queue and its drain, the per-room press log, the on/off tests and their
rollback rows, installed by `SwitchPlugin`): a switch is an interaction, and
an encounter is one of the things a pressed switch can address. The actor
kernel and the session no longer link the encounter crate. What remains in
it is orchestration (specs, the lifecycle reducer, objectives, rewards, the
music request) that wave encounters and boss fights both build on. It is
those domains' shared vocabulary, not the core's. Two of the core's four
names for it went the same day. The wave mob's seed is the spawn crate's
(`EncounterMobSeed` sits beside `spawn_encounter_mob_into`, the function that
takes it: the caller is above and already names the callee). An
encounter's zoom is a request in the core's camera vocabulary
(`camera_ease::RoomZoomRequests`: a domain publishes its rooms' zooms under
its own name, and a view reads the largest for the room it frames), so the
camera names no encounter. Construction's `EncounterScriptError` left with
the boss planning reads. Two more went 2026-12-14. The music request is the
session root's by the encounter plugin's own requirement
(`lifecycle::require_on_session_root::<EncounterMusicRequest>`), so the
session bundle has no request field; and the reducer's place is
`ProgressionSet::Encounters` in the host's chain, which the plugin joins, so
the runtime configures no encounter set. The runtime still installs the
plugin, declares its rows and quarantines its release
(`--domain ambition_encounter --sites`). The boss domain no longer holds it
there (2026-12-14: both fight domains are selected above the core), but its
customers are wider than the two fight domains: Mary-O claims the
encounter music request for its star and flag music with no encounter
domain selected, the audio plugin registers the release message, and the
item domain (in the core group) pays an encounter's clear from
`ClearedEncounters`. Moving the registry up needs a home those three
also add, so it waits for a composition that wants fights without the
music request.

Cutscene playback left the runtime 2026-12-06
([L3 of capability linking](capability-linking-and-prepared-facets.md#l3--make-one-installed-service-an-honest-optional-contribution)
has the receipt). `ambition_cutscene_playback` is a selected domain like
wave encounters, and the first with the whole native contract: systems,
input context, script port, session retirement and rollback rows arrive
with one plugin. The runtime names the value contract once (the story
tick's `busy` flag) and the read models twice (the camera's directive, the
dialogue view's lines).

### SC1 — select rule subjects inside the work gate

**State:** DONE 2026-11-23 for the named writer; source retained at
`c903d99e8c2e`. `walk_by_default_run_while_held(scope)` takes the installer's
scope and changes only a body whose live room it governs. `EveryRoom` needs
no room lookup. The installer uses the same scope for `add_scoped_systems`.
`RulesScopeSet` is documented as a work gate. Keep this receipt; the old
unscoped-writer diagnosis is superseded.

A gate answers whether any room needs work. Subject selection answers which
body the operation may change. Preserve these separate relations:

| Relation | Existing owner | Meaning |
| --- | --- | --- |
| Installed service | Host and capability installer | The App can execute the operation |
| Work gate | `CurrentRoom::in_scope`, `RulesScopeSet` | Some live room matches the scope |
| Subject permission | `LiveRuleRooms`, `RulesOf<T>`, `RulesScope::governs` | This body's room admits this rule |
| Observation interval | Public schedule and room publication | Which published population the answer describes |

The native registration and writer are in
[`Mary-O movement`](../../../game/ambition_demo_mary_o/src/movement.rs) and
[its plugin](../../../game/ambition_demo_mary_o/src/lib.rs).
The reported temporary two-room probe measured the stage body at 0.6 with
run released and 1.0 held, while the hall body stayed at 1.0. It was removed.
This review did not rerun it or measure cost. The spark writer keeps its
separate ranged-grant and press policy.

Standing rule: a set run condition does not filter a query. An existing
`DeclaredRules<T>` consumer uses `RulesOf<T>::of(subject)` for its rule.
A scope-owned writer reuses the installer's scope and resolves each selected
subject's room before mutation. Preserve untagged rooms, mode absence,
unstamped-subject policy and no-session `EveryRoom`. Do not infer permission
from a missing technique edge. No parallel scoped-query registry is needed.

### Room gates have a stable observation interval

The existing scheduling contract also applies to a cached room answer.
Mary-O's registration expressly shares one condition per schedule run.
Its `RulesScopeSet` includes early `WorldPrep` gait and late
`GameplayEffects` work. The eager fixed-step path can publish a room
change between them in
[`RoomTransitionSet::Apply`](../../../crates/ambition_platformer2d_runtime/src/room_transition/mod.rs).
That path includes command application and
[`finalize_committed_room_transition`](../../../crates/ambition_platformer2d_runtime/src/room_transition/commit.rs).

Do not promise that a shared condition observes a new population after
publication without checking its evaluation contract in the pinned Bevy
source. The repository's once-per-run contract makes that a specific
static review question. It is not an executed mixed-mode crossing failure.
If late work must use the new population, give the groups on either side
of the **existing** publication boundary separate shared gates. If a domain
intentionally waits until the next tick, state that entry contract instead.
Do not restore one live-room scan per private system or invent a new phase
graph. The rollback host's delayed publication and mode-owner creation
must follow their actual cuts. Subject selection in SC1 remains necessary
even when a gate is evaluated at the correct cut.

## Capability installation contract

A capability declares required resources and services, optional integrations,
private systems, public milestones, state scope, rollback participation and
retirement. It owns its internal ordering. An installer is an ordinary Bevy
function or plugin; no new trait hierarchy.

The planned unit is the owner's complete contribution. Select its systems,
preparation support, ports, typed rewind declaration and retirement together.
Use direct typed owner functions and the existing registrars. Do not add an
independent table that claims what an opaque plugin should have installed.
`ModuleDraft::capability` currently stores such opaque closures; improving that
surface must keep ordinary Bevy plugins valid while making supported service
composition inspectable before content admission.

A missing required prerequisite fails with a concrete installation or
preparation diagnostic. Model supported absence on purpose. Do not require
dummy resources or hide required behavior behind an `Option` parameter. Do not
detect render readiness by a proxy such as `AssetPlugin` when the system needs
render-device resources.

**Q73 (ruled):** opaque installation is prohibited, not the Bevy `Plugin` type.
A capability may install its private systems through its own plugin when the
host requests the capability explicitly, the systems sit in documented public
milestones and the composition root controls whether the capability exists and
the order between published boundaries. A plugin that silently installs
unrelated capabilities or hides scheduling dependencies is not allowed.

**Portal clip startup, 2026-10-28:** the embedded registry did not prove that
mesh assets existed. Clip setup now requires both stores. Asset-only hosts
create no clip quad; repeated mesh-capable setup creates one valid quad.
Guards: clip material tests, Smash stage and body startup, and the app check.

## Procedural port installation

The [extension contract](extension-state-and-execution.md) adds executable
consumers of published domain ports. The owning capability installs each port's
schema, read projection or request reducer, phase guarantee and prerequisites
together. A metadata-only declaration cannot authorize a call. The runtime
composition root wires the host to selected domain offers; the host never
depends back on the runtime crate or enumerates game algorithms.

Modules write only their own registered state. Engine state keeps its owner.
Resolve phase dependencies at admission, reject cycles and preserve `Commands`
flush and run-condition contracts. Module invocation is stable and serial;
parallel invocation needs declared access and a merge proof.

[Domain contracts](extension-domain-contracts.md) keep operation schemas at the
domain owner and common wire and state primitives in the SDK. No central
all-requests enum, and the executor never imports every domain. An installed
port includes implementation, scope and grant, observation cut, consume barrier
and result. Bevy messages are not rollback queues.

## Composition owns integration, not every algorithm

A host selects capabilities and orders their public milestones. The lifecycle
coordinator owns admission, loading and commit state machines. Those roles can
share the runtime crate and still differ.

A composition block is justified when it states a real relation between
independent owners (capture after custody settlement, presentation after body
geometry publication). It is suspect when it lists one owner's private steps,
performs that owner's transitions or knows its special cases. Do not move
gameplay into runtime to escape Cargo direction. A wrapper that forwards the
same private calls has not reduced knowledge.

## Scheduling contract

For every public milestone, state what is true on entry and exit, the enclosing
phase, run conditions, whether `Commands` have been applied and the population
the guarantee covers. Order only on a real read/write or semantic prerequisite.

Examples that one `.before` cannot capture: reset admission runs before replay
admission in `PlayerInput`; startup checkpoint restoration can run before
gameplay is enabled; item capture observes settled custody. Empty optional
phases must not stop required phases.

### Single-source declarations and causal visibility (SA6)

The [semantic authorability campaign](semantic-authorability.md) selects
bounded extensions where a new domain fact still requires independent manual
registration. Start from the landed `DomainDeclaration` and installer-local
session lifetime declarations above. Trace actual duplication for save codec,
phase membership or content registration before choosing a packet; do not
assume those three meanings have identical owners or lifetimes. Derive
consumers from the authoritative declaration when they describe the same
fact, preserve optional profiles and independent providers, and keep
persistence distinct from rewind where their contracts differ. No umbrella
descriptor that imports every domain or replaces Bevy plugin composition.

Prefer construction/typing that makes a missing contribution impossible;
otherwise provide local diagnostics with the missing declaration's owner and
profile. A guard becomes redundant only when the relevant failure is actually
unconstructible or otherwise equivalently detected. Prove one real consumer
and its omission/invalid case before retiring any corresponding guard.

For scheduling, extend the public milestone contract above with the writer,
required input cut, output visibility (including deferred flush), rollback
scope, run conditions and meaningful within-phase dependencies. Start at a
concrete ordering defect or high-authority boundary; distinguish causal edges
from incidental ordering. Use the existing named phases and sets, not a flat
new scheduler. [Simulation authority](simulation-authority-and-determinism.md#s5--phase-and-ownership-decomposition)
owns the deterministic execution and replay acceptance. Preserve relevant
profile/absence and native replay witnesses when changing ordering.

**Landed 2026-12-10: a native domain's durable section.** A domain's
durable fact had to be written into `ambition_persistence::save_data`, a
crate the domain depends on but does not own: the day clock was a typed
field there with its getter, setter, reset arm, diff arm, a save-version
bump and its own migration, and, because the save's serde form is part of
the rollback checksum, a GGRS schema bump. Now a domain declares a
`DurableSection` (a key that names the domain and its value type) beside its
own systems. The save keeps each section as the RON text of its value under
its key. A build that does not know a key keeps its text and writes it back
unchanged, and a section that does not read is warned about and read as
absent. A new section needs no edit to `ambition_persistence`, no save
version and no rollback schema bump, because the save's serde form does not
change. The domain still decides when it writes and restores the section
(its `DurableHorizonSet` and `DurableRestoreSet` systems), so persistence
stays separate from rewind. The first consumer is the day clock
(`DayClockSection`, `time.day_clock`, in the actor crate's `body/life.rs`).
Save v13 moves a v12 file's `day_clock` field into that section. The field
is read but never written.
Evidence: the persistence library's 141 tests, including a witness that
covers the round trip, the unknown key and the v12 migration. App tests:
the scientist's saved clock, a bag changed mid-window, death restores the
checkpoint, a save remembers where you left things, and the rollback schema
baseline at v586. That one bump is for moving the day clock out of its
field. Two of the save tests' expected rows predated the occurrence origins
of `a2401d727` (AW4) and now name the authored room.

**Hardened 2026-12-10: the section contract** (`ambition_persistence::durable_section`).
A review found the first form unsafe for progression: a section that did not
read was read as absent, so the domain started from defaults and its next
write destroyed the old value; a write that did not encode was only logged;
two domains could claim one key; and a changed shape had no migration path.
Now:
- `section::<S>()` answers `Missing`, `Read(value)` or `Unreadable(why)`
  (a newer shape, or text that does not read).
- A write (now `write_owned_section`) refuses to write over an unreadable
  section and returns its refusal. Only `discard_section` removes one, on purpose.
- Each section stores the version of its domain's shape (`S::VERSION`), and
  `S::upgrade` reads an older one. The save version does not move for a
  domain's own change.
- The text is `ron::ser::to_string` with default options. A write whose text
  does not read back to the same text is refused, and the module docs forbid
  hash-ordered values.
- A composition declares each section once: a second type claiming a key,
  or a malformed key, panics while the app is built (superseded below: the
  declaration is now the only way to write).

Save v14 moves v13's unversioned sections to `durable_sections` at version 1.
The rollback schema goes to 587 for that move. The day clock keeps an
unreadable section and starts fresh with a warning.
Evidence: the persistence library's 144 tests, which cover each read state,
a write refused over a newer and over a garbled section, the discard, the
upgrade, the key clash and the canonical-text refusal. 99 save, checkpoint,
clock and schema app tests also passed.

**Owned by construction 2026-12-10.** Declaring a section was a second
obligation beside using it: a domain could read and write a section it never
declared, and then no clash with another domain's key was ever checked. The
hotel lift's `HotelLiftSection` (`hotel.lift`) is written that way. Now:
- `DurableSections::declare::<S>()` is the one way to get a `SectionOwner<S>`,
  and `write_owned_section` and `discard_section` take it. A section that is
  written was declared, and its key's clash was checked while the app was
  built.
- A platformer domain declares with
  `app.durable_section::<S>(mirror, restore)` (`lifecycle::DurableSectionApp`),
  which also installs the section's only writer and reader. The domain
  supplies two small systems: `mirror` is handed the saved value and returns
  the value to keep, and `restore` is handed `Missing`, `Read` or
  `Unreadable`. The horizon gates both (the loaded save applied, the primary
  player there). An equal value writes nothing, so the save is not marked
  changed. An unreadable section is kept and logged once per restore tick.
  `RestoreSection::of::<S>()` orders a domain's other restores after it.
  The day clock moved to it, and its two guard-laden systems became
  `mirror_day_clock` and `restore_day_clock`.
- Canonical text is a property of the value's type, not of one round trip.
  A round trip cannot show that equal values write equal text: a `HashMap`
  can come back in the same order, and `-0.0 == 0.0` writes two texts. So
  `DurableSection::Value` must be `CanonicalEncoding` (and `PartialEq`). The
  ordered std types have it; `f32`, `f64`, `HashMap` and `HashSet` do not.
  A struct claims it with `canonical_encoding!(Type { field, .. })`, which
  names every field (a missing one does not compile) and requires each to
  be canonical. The round-trip refusal stays, for a field written and not
  read.

The hotel's owner migrated the lift (`087eb6305`: `durable_section` with a
mirror and a restore), and the undeclared `write_section` is now removed
(fourth iteration, 2026-12-10). `write_owned_section` and `discard_section`
are the only writers, and both take the owner only `declare` mints.
Evidence: the persistence library's tests (each read state, the owner-only
write, the `canonical_encoding!` doc tests, one of which must not compile),
the day clock's app tests and the save round trips.

The scheduling half of SA6 is carried by the
[in-tick boundary](simulation-authority-and-determinism.md#the-in-tick-boundary-of-a-rewind-cleared-message-done-2026-12-10)
with [simulation authority](simulation-authority-and-determinism.md#s5--phase-and-ownership-decomposition).

## Separation mechanisms

| Mechanism | Legitimate use | Reject |
| --- | --- | --- |
| Direct Cargo dependency | body execution using geometry; a domain adapter using prepared definitions | assuming an acyclic graph proves correct ownership |
| Bevy plugin or installer | owner installs private systems against documented phases | a wrapper around foreign algorithms to move a metric |
| Published `SystemSet` | ordering and visibility between independent owners | one public set per private function |
| Typed intra-tick message | explicit observation with known delivery | replacing a required synchronous result with next-tick delivery |
| Rollback state and effect journal | speculative state restored on rewind; confirmed effects released once per process | treating every message buffer as rollback history |
| App-local provider registry | independent providers registered and frozen before use | dynamic service discovery during a tick |
| Schema or metadata registry | validate IDs, schemas, revisions and conflicts | metadata-only registration as an executable extension |
| Backend-neutral registrar | a domain declares rewind state without importing GGRS | a backend-owned list of every domain type |
| Shared values or `SystemParam` | small owned values; borrow grouping for one operation | bags that carry siblings' private resources |

`ambition_registry_core` is a canonical-registration helper with explicit
New/Idempotent/Conflict behavior. It is not a service locator.

## Compile-time optionality

Measure a real independent consumer manifest under the intended feature set.
Cargo features unify across paths, so an opt-out on one edge does not remove
another edge's request. Check normal, build, dev and target closures
separately. Do not infer binary bytes from graph counts.

The hard cut can be in interpretation rather than plugin installation.
`ActorConstructionServices` and `SessionMechanics` currently require boss
catalogs even where boss plugins are omitted. `ambition_engine_schemas` obtains
schemas from complete native capability crates. Adding a Cargo flag above
these paths leaves the dependency present. Move a selected pure authored/linked
contract below its native adapter, and let construction consume only the
selected owner values. Do this with the existing common-body work; do not
create a second boss body contract to preserve the old dependency.

L3 and L4 in [capability linking](capability-linking-and-prepared-facets.md)
define the bounded cutscene pilot and actual consumer graphs. An all-schema
tool may intentionally select all contracts. A minimum runtime does not have
to inherit that preset. Measure rebuild time separately from graph absence.

**The graph the suite compiles is not the graph the game ships.** `relativity`
is out of `all_capabilities`, and `cargo tree -e normal -p ambition_app` has no
`ambition_relativity2d`. A `--workspace` invocation unifies features and links
it, because `ambition_demo_twintrack` asks for it. So the suite compiles and
exercises a capability that the shipped game omits, and a defect that appears
only when the capability is absent is invisible to a workspace lane.
`the-featureless-facade-links-none-of-these` walks a per-package
feature-resolved tree and measures the right graph.

## Supported profiles

**Current implementation, 2026-10-08 (A9).** The profile set is a registry, not a convention:
`ambition_platformer2d_runtime::profile` declares each `EngineProfile` (name, face,
the `Capability` set it omits) and `PlatformerEnginePlugins::for_profile` builds the
group it names.

Preserve these supported behaviors while the selected-contribution path is
introduced. The subtraction model is an implementation to migrate, not the
target native service taxonomy. Full/default should become a positive preset
over the same owners that smaller compositions select. Do not drop a profile
promise merely because the representation changes.

| profile | face | omits |
| --- | --- | --- |
| `headless-body-world` | headless | nothing |
| `windowed-body-world` | windowed (drawing host) | nothing |
| `combat-without-inventory-boss-dialogue` | headless | `Inventory`, `HeldUse`, `BossEncounters`, `Dialogue` |
| `collection-without-held-use` | headless | `HeldUse` |
| `encounters-without-named-bosses` | headless | `BossEncounters` |
| `world-without-cutscenes` | headless | `Cutscenes` |
| `minimal-platformer` | headless | every removable capability |
| `level-platformer` | headless | `Dialogue`, `BossEncounters`, `HeldUse`, `Trails` |
| `stage-fighter` | headless | `Dialogue`, `BossEncounters`, `Trails` |

**The demo hosts compose these (S3, 2026-10-21).** Mary-O's and Sanic's hosts
build `level-platformer`, Smash's `stage-fighter`; each names it as its
`ENGINE_PROFILE` and compiles its own pack against the profile's schemas
(`EmbeddedPack::compile_for`) before the first frame. A guard in each
(`the_host_omits_only_what_the_game_does_not_use`) holds that the profile
leaves out only what the game's rooms declare unused, and that none of it is
installed. Mounts, wave encounters, portals, fighter specials and grabs
(`Captures`, added 2026-10-21) are gated capabilities, not removable units:
each game declares whether its rooms use them, and their systems sleep where
a room does not.

`Trails` (the player trail, S5, 2026-10-21) is a removable unit: leaving it
out drops `PlayerTrailPlugin` and the four room gizmo groups it registers,
each of which runs Bevy's per-frame and per-tick gizmo systems.

**Three claims per profile, none of which means anything alone**
(`ambition_platformer2d_host/tests/supported_profiles.rs`):

1. it STEPS A REAL BODY: sixty frames expend sixty ticks and the primary body
   moved. A probe that only builds certified an engine that took zero fixed steps;
2. each omitted capability is NOT INSTALLED (`Capability::is_installed`: its plugins
   are not added and the resource only it owns does not exist), and each kept one is;
3. the CONTROL arm builds the full group and requires every capability to read
   installed, so a probe that is always false cannot make a profile pass.

A fourth check covers the edges a ticking fixture never reaches:
`session_edge_params_validate` asks Bevy whether the session-teardown bundle and
the room-transition finalizer validate in the composition. The first probe of the
`Dialogue` omission stepped cleanly and would have failed at the first room
transition and the first session end.

**What the probe found, and what changed.** Omitting a capability failed on its
first tick in each case below. Each is a coupling repaired in source, not a profile
excluded:

| omission | failing parameter | repair |
| --- | --- | --- |
| `HeldUse` | `AuthoredOccurrences` (required by the session teardown and the room loader) installed by `HeldItemSimulationPlugin` | the ledger is session lifecycle state; `LifecycleCheckpointHorizonPlugin` installs it |
| `HeldUse` | `fire_puppy_slug_gun_system` ran ungated | the item-pickup kernel nests `CoreHeldItems` in `PlayerSimulation` itself, as the held-items domain also does |
| `Dialogue` | the conversation UI bridge required `DialogState` | `ConversationPlugin` is a member of the group (a plugin added from another plugin's `build` is invisible to `disable`) |
| `Dialogue` | the narrative ledger's release, the interaction system's `DialogueDispatch`, `space_the_talkers`, the transition finalizer, the teardown bundle, `rebuild_dialog_view` | each takes the conversation authority or `DialogState` as `Option`; C07's table records the reason |
| `Dialogue` | `speak_conversation_cut_barks` read a message only conversation registered | the consumer registers what it reads |
| `BossEncounters` | `simulation_world` required `BossCatalog` | the empty catalog is core construction input (`SimCoreResourcesPlugin`) |
| `BossEncounters` | Startup copied boss profiles to a second resource | Boss construction reads the catalog and stores the result on each boss. |
| `BossEncounters`, `Cutscenes` | the teardown bundle required their state | the members are `Option` |
| `Cutscenes` (with bosses kept) | `update_boss_encounters` required `CutsceneTriggerQueue` to request a boss intro | the queue is `Option`: with no cutscenes nothing plays the intro, and its banner still shows (`an_intro_requests_its_cutscene_where_there_is_a_queue`) |

**What a profile does NOT claim.**

* It claims *not installed*, not *not linked*. The crates behind these capabilities are
  unconditional dependencies (`Q106`); `scripts/checks/check_engine_profiles.py` asserts they
  ARE in the closure, so the day one becomes optional that check goes red and the
  contract can be upgraded.
* The bag itself (`OwnedItems`) is core state. `Inventory` removes collecting and the
  authored conditions that ask about the bag, not the bag.
* The closure claim that holds is the facade's: the headless host closure contains no
  `ambition_render` and no `ambition_menu`; the windowed one contains `ambition_render`.
* Not omittable today, each for a reason the probe printed: `dev_tools_sim` (the
  feel-tuning proposal system requires its `PendingMechanicalEdits`). It is not in the
  list.
* Content that requires an omitted capability must refuse at admission (`Q146`/`Q144`).
  A pack that requires an omitted pack capability is refused: a profile's schemas are
  `ambition_engine_schemas::engine_schemas_without(profile.omitted_content_capabilities())`
  (witness `a_profile_refuses_content_that_needs_a_capability_it_omits`). A Yarn script
  asked of a game with no dialogue is not refused: dialogue has no pack capability.
* Re-entry: a second session of each headless profile in one process steps as the
  first, bit for bit (`a_second_session_in_one_process_steps_as_the_first`). The
  windowed profile is not compared.

**Dropping one of these profiles' promises from the registry is a decision; a
witness that stopped iterating the registry would pass for any list**, so the guard
requires the iteration and the control arm to still be in the file.

## Rollback and external effects

A domain declares its authoritative rewind state; the backend implements the
registrar. Register an optional domain only when its profile includes it.
Loading or unloading arbitrary rewind-owning native plugins at runtime is out of
scope. Preserve wire IDs and encoding during an ownership-only move; the
same-build policy stands.

The current `register_engine_rollback_state` lists each built-in domain's
declaration (`DomainDeclaration::rollback_rows`) independently of runtime
omissions. A broad schema is not itself
a desync. The planned selection must drive both the schema and concrete backend
passes. Keep them typed: `RollbackRegistrar` has generic methods and cannot be
used as an object-safe `dyn` service. Do not add type-erased rollback lookup to
make contribution storage convenient.

`crates/ambition_platformer2d_runtime/src/external_effects.rs` is a bounded
confirmed-effects journal: replacement on resimulation, empty-frame
replacement, session reset and delivery after confirmation. Exactly-once
in-process release is not durable exactly-once delivery at a disk or network
sink.

## Ruleset and session scope

Games choose policy and capabilities; sessions own active lifetime; hosts
choose platform and backends. Restore the prior process policy when a scoped
ruleset leaves. A demo plugin never becomes the permanent owner of a setting
another experience uses. Re-entry, not only first startup, is a profile test.

## Completion evidence

Every claimed optional capability needs explicit prerequisites, a minimal
positive case, a supported absence case, correct re-entry and retirement,
rollback declaration and a resolved closure statement. Cross-owner composition
has a reason and a phase guarantee. Unsupported configurations report
unsupported; they do not borrow a plausible sibling default.
