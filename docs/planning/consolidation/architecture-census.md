# Architecture consolidation census

**State:** The single-owner shapes below hold now. Code against them. The campaigns that act
on this map are in [`consolidation-plan.md`](consolidation-plan.md). For counts, run
`python3 scripts/measure/architecture_census.py`.

## Current authority map

These single-owner shapes hold now. Code against them.

1. **Rollback.** `ActiveRollbackAuthority` owns the rollback owner, timeline
   generation, content/schema contract and health as one resource. Confirmation
   is derived from it, not stored.
2. **Session world.** `SessionRoot` carries the live session world as components
   (`PlatformerSessionWorld`, `PreparedContent`, `PreparedContentIdentity`,
   `ActiveContentBinding`). There is exactly one canonical live root. A prepared
   candidate carries `CandidateSessionRoot` and stays hidden until adoption.
3. **Live rooms.** Each live room is its own `RoomInstanceRoot` entity. Its
   `RoomGeometry`, `MovingPlatformSet` and `LiveRoomDefinition` are components on
   that root. `RoomSet` on the session root keeps the room definitions and the
   activation room.
4. **Replacement.** A room or session replacement is one candidate publication.
   `replace_live_world` stages the whole world, builds it hidden, verifies it and
   publishes or drops it; `settle_publication` reads the verdict once. A refusal
   leaves world N intact.
5. **Construction input.** Live construction reads only the activated generation
   (`GenerationMechanics::of` / `for_live_session`). There is no App-registry
   fallback.
6. **Content.** Active selection and a pending candidate are separate. A pending
   generation does not become the active selection because preparation started.
7. **Editor edits.** Every mechanical editor domain uses Propose -> Admit ->
   Publish (`MechanicalEditSet`), and the rollback owner can refuse or rebase.
8. **Identity.** Local lifetime and correlation ids stay local. Peer comparison
   uses projections (`TransactionId::peer_stable_checksum`, `PeerContentIdentity`)
   and stable `SimId`.

## Duplicate-truth families

The split:
**0 open, 20 resolved, 4 legitimate separation.**

A `RESOLVED` row names the one owner and its standing rule. A `LEGITIMATE_SEPARATION` row says
that two similar owners hold different facts.
`scripts/checks/check_separated_authorities_stay_separated.py` keeps the separations separate.

| ID | Family | State | Current owner | Rule or open point |
| --- | --- | --- | --- | --- |
| DUP-SESSION-CURRENT | Current gameplay-session identity family | RESOLVED | `ActiveGameplaySession`, `ActiveSessionScope`, `SessionRoot` and `GameplaySessionWorldRoot` each answer a different layer's question. The one copy that was not a layer split, a one-entry resource that duplicated the live correlation, is deleted. | Keep the layer split. `ambition_platformer2d_shared_tangle` may not reach `ambition_game_shell` (`platformer-primitives-stays-a-foundation` in `scripts/checks/check_absence_contracts.py`). |
| DUP-CONTENT-CURRENT | Live content-generation identity family | RESOLVED | `PreparedContent`, `PreparedContentIdentity` and `ActiveContentBinding` are Components on the session root from one lowering. The hot reload advances the content generation only behind `publication_succeeded`. | — |
| DUP-GENERATION-MECHANICS | Activated generation mechanics versus App registries | RESOLVED | `GenerationMechanics` holds one set of registries. Callers choose `of` or `for_live_session`, which refuses when no generation is active. No live rebuild, the LDtk world reload included, reads App registries. | A direct composition that rebuilds rooms installs its own scoped `SessionMechanics` (`install_direct_session_root`). `perception_extent_for` keeps an App fallback on purpose: it is a read at decision time, not construction. |
| DUP-LAUNCH-LAW | How far a hit launches its victim | RESOLVED | One owner, `ambition_entity_catalog::launch::launch_speed`, in a crate that combat and the fighter brain both see. It takes the move's growth as an `Option`, and `LaunchConditions` carries the ruleset growth, so no caller decides "the ruleset decides" early. `ambition_combat` resolves the inputs (`ResolvedCombatTuning`) and does not own the arithmetic. | Rule: a factor that multiplies only part of each candidate's expression can reorder candidates even when it is common to all of them. Per-move staling is such a factor. |
| DUP-RESET-FACING | Which way a body looks after a reset | RESOLVED | The caller answers through `ResetFacing::{Keep, Toward}`. The Smash respawn faces stage centre, the versus round boundary states its facing, and a room arrival or hazard respawn keeps its heading. | Rule: a parameter removes a duplicate only where each call site supplies a real answer. Audit the call sites, not the signature. |
| DUP-CHARACTER-KIT | A body's pre-equipment repertoire baseline | RESOLVED | `IdentityKit` is the one baseline. `PreparedKit::baseline` is the one kit that the spawn grant and the re-wear both consume, with the character's own `ranged_execution`; `install_ranged_execution` installs charging from the character on every road that owns its kit. | Ruling: an authored repertoire says what a character is. A progression mask is an explicit prepared ruleset policy, not an engine law; a body with no mask wears its authored kit ungated. |
| DUP-BODY-ABILITIES | What a body may do — the character's answer versus the constructor's | RESOLVED | `ActorBody::from_abilities` takes a resolved ability set and grants nothing. An unauthored character's abilities are its content provider's declaration, resolved during preparation. | Rule: a union cannot express a refusal. An authored `false` must reach the body. |
| DUP-DISMOUNT-REPERTOIRE | What a fallen rider swings | RESOLVED | A dismount changes only the brain. The rider keeps its own `IdentityKit`. A rider that authored no melee comes down without one. | — |
| DUP-RESET-METER | What a reset does to a body's resource meter | RESOLVED | A body's meters are slots of its `ActorResources` bank, declared by the ruleset or provider (`MatchRules::resources`, `HomeBodyResources`). Every reset road returns each slot to its declared start. A Smash seat is built with its Limit empty. No body holds Mana merely by existing. | Rule: a census of a defaulted fact lists its writers, not only its constructors. Owner: [composable actor resources](../engine/composable-actor-resources.md). |
| DUP-CROUCH-GEOMETRY | Which box a sheet-authored body stands in when the stance decision reads it | RESOLVED | The prepared-body grant publishes the standing box at construction. The pose pass runs in `PlayerInputSet::PosedGeometry`, before the stance decision, and projects the current pose only. `BodyMode::shape` is the one crouch rule. | A sheet's crouch rectangle measures the drawing; it is not a gameplay box, and no production code reads it. Do not make the sheet authoritative. |
| DUP-EFFECTIVE-REPERTOIRE | What a body can do right now | RESOLVED | `ambition_characters::repertoire::effective_repertoire(identity, worn, hand)` is the one fold and returns the `ActionSet` + `ActorMoveset` pair. Every hand transition refolds for the hand it produces (`ambition_combat::hand`). Provocation, dismount and catalog restore change only the brain. Every repertoire-bearing body is built with an `ActorMoveset`. | Open: a hand that brings no melee (portal gun, javelin) leaves the wearer's `attack` verbs in the contract, because the action scheme offers the Attack slot from them. The fix is a hand-aware action scheme, not a narrower fold. |
| DUP-UNDESCRIBED-REPERTOIRE | What a body swings when nobody authored a repertoire for it | RESOLVED | A placement that names no character gets `ActionSet::peaceful()`. A provider declares its provoked default; a character with no resolved provoked policy is not provokable. | `default_player_action_set` survives only as a test fixture kit. |
| DUP-TRAVELED-PATH | How far a body travelled this tick | RESOLVED | `SweepSample` is the one path. Every authority that moves a body after the kernel states its effect on it. Readers take it whole (`SweepSample::ending_at`) after `BodyPathSet::{Carry, Contacts, Crossing}`. | The writer-side `Option` is permanent: the fighter brain runs the movement kernel over a scratch body that is not an entity. |
| DUP-BOSS-DISPOSITION | Whether a boss is hostile right now | RESOLVED | `boss_component_snapshot` is construction only (identity and the initial `Hostile`). Targeting and release own the disposition after that. The per-tick rewrite is deleted. | — |
| DUP-SWITCH-STATE | Whether a switch is on | RESOLVED | The switch drain is the one press-time writer. Readers take the save by the activation id. | — |
| DUP-PERSISTED-FATE | Whether an authored body the save says is dead / provoked / cleared starts that way | RESOLVED | The fate is a commit fact, not a plan fact. `ConstructionDomain::CommitFacts` carries `construction::PersistedFates`, read when the commit is requested, and the spawn roads take a `RecordedFate`. `NpcProvocationChanged` is announced by the two transitions that own provocation, and `record_npc_provocations` is the one writer of the durable flag. | — |
| DUP-RELEASE-MIND | What a released NPC's body is | RESOLVED | A release restores the brain profile and brain only. `brain_builders::provoked_mind` is the one answer for what provocation produces, on the live flip and on construction from a save. A rollback load restores the brain and its binding together, so no post-load reconciler exists. | Open: when a mount-controlled ride ends, nothing resumes the recorded brain source. Ruling Q76 keeps mount and rider support and asks for the repair with an early customer. |
| DUP-EDITOR-STAGES | Mechanical editor desired/admitted/projection stages | LEGITIMATE_SEPARATION | Editable mirrors, pending proposals, admission, admitted authority, and runtime projection are intentionally different stages. The body-profile and ability repairs show that collapsing admission with projection loses state when a target entity is absent. | Consolidate protocol shape and registration, not the distinct values. New editable mechanical domains must use the same stages or explicitly document why a stage is not applicable. |
| DUP-CONTENT-CANDIDATE | Active content selection versus pending generation inputs | LEGITIMATE_SEPARATION | SelectedContentIdentity is active App selection. PendingGeneration and PendingGenerationInputs own candidate transaction values until activation. They must not overwrite the active selection during preparation. | Keep the active/candidate split. `PendingGenerationInputs::characters_for` returns a nested `Option` so a stranger's claim cannot fall through to the App registry; do not flatten it. |
| DUP-ROLLBACK-CONFIRMATION | Rollback authority versus confirmation answer | LEGITIMATE_SEPARATION | RollbackConfirmationState is deliberately not a Resource. It is derived from ActiveRollbackAuthority for a requested session scope. | Preserve this pattern. Do not promote derived answers into independently mutable resources. |
| DUP-CONSTRUCTION-DIAGNOSTICS | Construction authority versus last-result diagnostics | LEGITIMATE_SEPARATION | LastRoomConstructionCommit and LastConstructionVerification are documented as developer/test evidence. RoomSet and spawned authoritative entities remain live authority. | Keep diagnostics read-only. Do not let future systems use the last-result resources as simulation authority. |
| DUP-ROOM-PUBLICATION | Room replacement publishes through one candidate decision | RESOLVED | One room replacement is staged whole in `PendingWorldReplacement`, built as HIDDEN candidates, projected and validated, and published only on admission — root components, `MovingPlatformSet`, room entities and generation state are projections of that one decision. A refusal drops the candidates and the staged world and leaves world N untouched. | — |
| DUP-MOVE-REACH | How far a move reaches, and what region it covers | RESOLVED | `MoveSpec::frame_data()` folds captures as well as hit volumes, and `capture_candidate` is a legality gate that reads it. `MoveFrameData::hazard` is `Option<MoveHazard>`: `Spawned` for what the catalog measures, `OwnersRangedAction` for a ranged action whose numbers live on the body. `coverage_box()` is the one spelling of reach. | Rule: before you teach the fold a new road, ask whether the number answers "what can this do to them" or "where can this take me". Travel is not threat. |
| DUP-PRESENTATION-BINDING | Which art a body is finally bound to, and from which geometry | RESOLVED | Worn-player binders finalize only from a `BodyPoseView` whose pose geometry is settled. An actor whose content declares its art waits for that sheet. | Two windows that no shipped road reaches are recorded, not fixed. The first road that spawns a boss outside room preparation, or re-wears a non-player actor, closes the matching one: demand the dedicated sheet before admission, or key the actor binding on the worn identity. |

⛔ Do not merge the staged editor values, active-versus-pending content, the
rollback confirmation answer or the construction diagnostics into their
underlying authorities. They answer different questions.

`0 open` is a statement about named families. Use two probes when you review a new area: a doc
comment that argues that a duplicate is harmless, and a behaviour whose two sides must give a
symmetric answer.

## Lifetimes

```text
App/process
  -> shell transaction
  -> content generation
  -> gameplay session
  -> match / room
  -> entity
  -> presentation
```

`SessionRoot` stores the session world. Each domain's `DomainDeclaration` names its
session-lived App resources. Activation resets them, and retirement cleans them. The C03
section of the [plan](consolidation-plan.md) says when a member moves to the root.

- A state that is needed before a `SessionRoot` exists can stay in a process coordinator, if it
  has an explicit session key.
- A presentation latch can stay separate from mechanical state.
- A rollback-registered value keeps its key and its restore rule when it moves.

| ID | What holds |
| --- | --- |
| BEVY-SESSION-ROOT | `SessionWorldRef<T>` and `SessionWorldMut<T>` are `pub type` aliases for `Single<.., With<SessionRoot>>`. The choice of filter is the Ambition content: a system that names one cannot fall back to process-resident state. Count the callers with `git grep -c 'SessionWorldRef<'`. The `SoleLiveRoom*` aliases are a separate debt of one live room, owned by [open-world residency](../engine/open-world-runtime-and-residency.md). |
| ORDER-SESSION-LIFECYCLE | `SessionScopeSet` is RetireAuthority -> Cleanup -> Activate -> Presentation, in `Update`, declared once by `SessionScopePlugin`. Old session state cannot become input to the next activation. `Cleanup -> Activate` is the load-bearing edge. Held by `the_retired_scopes_sweep_precedes_the_incoming_sessions_construction`. |
| TRANS-FACADE-MIRRORS | `crates/ambition_platformer2d/src/lib.rs` re-exports and does not own. Internal imports name the owner crate. Useful external names stay. |

## Distinctions to keep

Keep these distinctions:

- rollback owner, timeline generation, schema/content contract and health as one
  rollback authority;
- gameplay session lifetime separate from process and shell transaction lifetime;
- peer-stable simulation identity separate from Bevy `Entity` and local
  correlation ids;
- immutable prepared content generation separate from mutable timeline state;
- active content selection separate from a pending candidate;
- editable desired value, admission decision, admitted authority and runtime
  projection;
- checkpoint admission and pinned continuity separate from generic room
  construction;
- typed deterministic construction and explicit publication/retirement;
- direct Bevy ECS, resources, components, systems, schedules, plugins, queries
  and messages where those already express the semantics.

## Open pressure

- Process storage for state that source declares session-owned or generation-owned (C03).
- Readers that assume exactly one live room (`SoleLiveRoom*`).
- A body whose hand brings no melee (portal gun, javelin) keeps its `attack` verbs in the
  contract, because the action scheme offers the Attack slot from them. The fix is a hand-aware
  action scheme.
- Facade and large-crate ownership (C08 and C09).
