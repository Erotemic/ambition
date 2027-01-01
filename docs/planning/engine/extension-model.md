# The engine extension model

**Scope:** how content, procedural code and engine code join without a host
build. **Authority:** this page owns the tiers, the dependency directions and
the open work of the project road. Related owners:

- [State and execution](extension-state-and-execution.md): the protocol of one call.
- [Domain contracts](extension-domain-contracts.md): requests and results.
- [Generation and reload](content-generation-and-reload.md): candidates and publication.
- [Iteration packets](fast-iteration-implementation.md): remaining packets and acceptance fixtures.
- [Evidence](extension-iteration-evidence.md): measurements, the backend and the language decision.
- [Script SDK reference](../../sdk/README.md): what an author can call.

Only the [work queues](../queues/README.md) select work.

## Goal

Ordinary game edits do not pay an engine build and link. Lightweight Rust
authoring, runtime scripts, custom mechanics, rollback-aware state and direct
use of Bevy all stay available. A small SDK must not mean a small set of
possible games.

## Current topology

| Tier | What an author changes | Owner |
| --- | --- | --- |
| Data | Content packs, read from disk in a development build and reloaded in a running game | `ambition_content_pack`, `ambition_content::reload` |
| Procedural | Algorithms with their own state, in Rust (linked or WASM) or Rhai | `ambition_extension_sdk`, `ambition_extension_host`, `ambition_extension_wasm`, `ambition_extension_rhai` |
| Engine | Fundamental services | Ordinary Bevy plugins |

A project is a directory with a `project.ron`. An existing host opens it with
`--project`. The project names its content pack, its scripts, its modules and
its entry room. The how-to is
[iterating without a rebuild](../../recipes/iterating-without-a-rebuild.md).

## Decisions

- **D1. Content production is separate from the engine executable.** A
  migrated data edit makes a loadable artifact without a host build. A small
  crate that is linked into the host does not complete this requirement.
- **D2. Reuse the preparation road.** Extend `ambition_content_pack` and the
  domain validators. Do not add a second catalog, a script-only damage system
  or a second flow interpreter.
- **D3. Keep three tiers.** Rust, a script and WASM are bindings of the
  procedural tier. They are not different gameplay authorities.
- **D4. State and ownership are explicit.** Each value that can change the
  future simulation is in registered, rollback-visible state. Procedural code
  changes its own state. It changes engine facts only through the domain
  protocols that native systems use.
- **D5. Bevy stays in the engine.** The portable SDK exposes no `World`,
  `Commands`, `Entity` or `ComponentId`. Do not build a second general ECS.
- **D6. Code, data and schema are one generation.** A generation is immutable.
  A refused candidate leaves the active generation unchanged. Remote sessions
  pin their generation.
- **D7. There is one rollback authority.** The registrar and the GGRS host own
  snapshots and replay. Save and checkpoint eligibility is a separate decision.
- **D8. Keep the edit loops distinct.** Content, module and engine edits have
  different costs. Do not call a file move a latency improvement without an
  edit-to-result measurement.
- **D9. Work is proportional to the changed or active set.** Stage the write
  set of a call, not a copy of the store. Do not walk dormant records to update
  one actor.
- **D10. Failure and lifetime are visible.** A submitted request is not an
  applied action. Existence, simulation, residency, persistence and visibility
  are separate policies. A missing policy refuses; it is not a silent no-op.
- **D11. Migrate complete verticals.** A migrated mechanic has one state owner,
  one producer and one result path. Do not keep a parallel production fallback.

## Dependency directions

| Surface | Rule | Must not depend on |
| --- | --- | --- |
| Move values and pure builders | `ambition_entity_catalog` | Bevy, live character preparation, combat runtime |
| Artifact pipeline | `ambition_content_pack`, `ambition_registry_core` | Installed handlers, game catalogs |
| Procedural values, state, ports | `ambition_extension_sdk`, with no dependencies | Bevy, runtime, render, audio, game crates |
| Domain port values | A light port crate for each domain | A central enum of all requests |
| Host adapter | `ambition_extension_host`; domain adapters install into it | Game algorithms, an inventory of concrete extension state types |
| Executable backends | Only the host and the SDK | Domain, runtime and game crates |
| Composition SDK | The `ambition_platformer2d` facade | It is not the small SDK of a content author |

A new service extends a versioned port set. It does not edit a central match
over game mechanics.

## Three representations

| Representation | Meaning | Must not contain |
| --- | --- | --- |
| Authored source | Documents, builder expressions, symbolic references | Reliance on the running world |
| Portable artifact | Canonical sections, declared references, schema and protocol versions | Function pointers, vtables, Bevy handles, device resources |
| Admitted generation | Resolved services, prepared values, immutable executable objects | A fallback parser or a second source of a definition |

A required section that the host does not know is refused. An optional section
is ignored only if its contract says that it cannot change the simulation.
Debug paths and timestamps are outside the mechanical digest. The host admits
an artifact again, even from a trusted compiler: a schema manifest is not
permission to execute.

The IR does not get an enum variant for each spell or boss algorithm. Add a
domain concept for a reusable ownership contract. Use procedural code for the
algorithm. Quests, factions and world algorithms do not become fake moves to
get an entry point.

## Which closed lists to open

A closed list is not wrong. Open one only where a game needs a new member.

| List | Verdict |
| --- | --- |
| Buttons (12) | Open with `input_actions` ([game rules](game-rules-in-scripts.md#5-its-own-commands-words-and-buttons-r11)) |
| Animation rows | Open: a pose claim names any row of the sheet. The fixed names stay for the states that the engine selects |
| Placement kinds | Open: an [object template](../../sdk/object-templates.md) of them needs no Rust |
| Ability grants | Leave. They are verbs of the movement kernel. A new verb is a technique |
| Brain templates | Leave. [A script brain](../../sdk/script-enemies.md) is the road |
| Block kinds | Leave. Give a surface new data (a belt's speed, a sound, damage), not a new kind |
| Particle kinds, engine sounds | Leave. `particle_looks` and the `id` of a sound are open |

Do not migrate working gameplay to a script to show coverage.

## Two uses of a script

- **Authoring mode** runs offline and emits an artifact. Play never reruns the
  generator.
- **Simulation mode** reads published facts, updates its own records and sends
  domain requests. A missing host function becomes a domain service, not an
  unrestricted mutation call.

## Reload policy

| Context | Policy |
| --- | --- |
| Invalid candidate | Report the source; keep definitions, code and timeline |
| Valid mechanical edit, local development | Queue for the session or reconstruction boundary; validate before anything retires; start a new timeline |
| Active remote session | Refuse; all peers admit the same generation for the next session |
| Presentation-only change | Use the asset reload only if no mechanical fact reads the changed bytes |
| Arbitrary live-state migration | Not promised |

Watch events are notifications, not ordered simulation input. A reload must not
erase an unhealthy rollback diagnosis. Release packages freeze the same
artifacts. No target may fall back silently to a hidden local file.

## Open work

1. **Load a project through each target's asset provider.** The project reader
   (`game/ambition_app/src/app/project.rs`) and the module loader
   (`crates/ambition_platformer2d_runtime/src/extension_composition/module_files.rs`)
   use `std::fs`. A packaged Android build and a browser build cannot open a
   project's manifest, scripts or modules. Scripts that ship with the game are
   compiled in (`add_shipped_script`) and run on all targets. Give the two
   readers a byte provider for native files, packaged assets and browser fetch.
   Accept it only from a run on the target.

Known limits, each for a customer to lift: the world file list, content root,
entry room and module selection of a project are read once at the start; a refused
body-form transition gives no reason; a new compact body form is an enum arm; a
`body_contact` rule skips a driven body, so a contact that must survive possession
belongs to a status; `whereabouts` reports a cleared boss as `dormant`.

## Acceptance

- A changed authored value reaches the running host with no host build or link.
- A changed algorithm with a new state schema is built, admitted and run with no
  host link.
- A GGRS rewind over populated extension state gives the same state and the same
  request results.
- An invalid replacement keeps the active generation.
- An external Bevy plugin uses ordinary Bevy APIs.
- A project opens and runs its script on each target that claims support.

## Forbidden regressions

- No script writes a position, a velocity, health, custody or progression
  directly.
- A script records an attempt when it submits, and a success only after the
  owner's result.
- No universal ECS reflection for scripts, and no central enum of requests.
- A mechanical edit may rebuild a known scenario. It must not overwrite a
  durable save or erase progress.
- Do not split the actor kernel only because it is large.
- A gameplay extension cannot bring a physics solver that contradicts the
  engine's.
