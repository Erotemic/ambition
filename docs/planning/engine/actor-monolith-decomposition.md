# Actor residual-kernel decomposition

**Scope:** track D33. The rules to carve responsibilities out of
`ambition_platformer2d_actor`, the packet index A1-A12, the carve safety map and
the exit condition.
**State:** OPEN. The kernel module graph is a DAG, and most responsibilities have
an explicit owner. One cut remains to consider: the resident-life group.
**Doctrine:** [engine architecture](architecture.md) and
[ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md).
**Priority:** [the work queues](../queues/README.md).

## Goal

Keep a coherent body, control and action execution kernel. Move all other
behavior to its owner. Do not carve the crate because it is large: a carve must
remove a caller obligation, hide a private implementation, establish real
ownership, or make a check measurably cheaper for a real customer. Prefer a
module boundary to a new crate when no dependency or ownership separation is
necessary. The SCC count and file sizes are diagnostics, not targets.

```bash
python3 scripts/measure/measure_kernel_module_graph.py --scc --cuts --edges 80
python3 scripts/measure/module_graph.py --crate ambition_platformer2d_actor
```

The first counts textual `crate::<module>` paths; the second resolves `use`
declarations. Neither sees shared writers, message timing, macros or plugin
prerequisites, so neither certifies a carve. Only a compile does.

## What the kernel keeps

- Accepted control, body custody, body motion and action execution stay together.
- `control::possession` and the teleport, trapdoor and flyline traversal verbs are
  control authority. Moving them would only rename the coupling.
- `body::perception` feeds the brain dispatch (`brain_tick`), which must see every
  destination. The integration loop and the shared reaction clocks are body
  execution.
- `beat_cues` reads the body's `ActorDecisionFrames`.

## Prohibitions from completed carves

- Do not restore compatibility aliases, `features::ecs`, or forwarding exports of
  foreign types.
- Do not move live actor views, provocation, the fighter-ladder projection or the
  dismounted-rider rebuild into spawning.
- No boss-only motion loop, home-body movement route, or role-specific reaction
  clock. Recovery uses body proper time; hitstop expiry uses the unscaled
  simulation step. The driving seat selects the observer, not home identity.
- No separate primary-seat possession path, and no participant input owned by the
  home identity. The primary observation projection grants no room technique.
- No body-owned global platform driver. Lift contact does not depend on the
  controller kind. Room rescue and global schedule composition stay in the runtime.
- No render assets or drawing systems in the kernel. Camera cast projection does
  not depend on possession setup.
- Named ability resource policy stays with abilities. Dialogue entry policy stays
  with conversation. Melee against projectile clashes stay with projectile combat.
- Room publication keeps one admission boundary. Do not expose a partly prepared
  room, actor or checkpoint, and do not evaluate a candidate's saved facts before
  admission. K4 in code comments names this carve
  (`ambition_platformer2d_publication`).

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

`ambition_platformer2d` stays the public game-facing facade, and
`ambition_platformer2d_runtime` composes the plugins and phases. Do not add a
second plugin-assembly crate.

| Layer | Owns | Must not own |
| --- | --- | --- |
| Runtime | Profile selection, installation, public phase order, schedule policy, device input | Body algorithms and every feature transaction |
| Publication | Coordinated room candidate and commit operations | General service lookup, named content, domain state machines |
| Session | Session construction, checkpoint admission, restoration, retirement, room-crossing policy, match activation | Body algorithms, item transition rules, publication receipts |
| Actor/body kernel | Accepted control, body custody, movement and action execution | Host load covers, checkpoint routing, content publishing |
| Construction, world, item and combat domains | Each domain's facts, transitions, validation and rollback state | Knowledge of the higher layers |
| Game providers and hosts | Selected content and device or presentation work | Engine-domain algorithms |

The dependency direction is host/provider -> runtime -> publication and session ->
domains -> foundations. A second packet that belongs at the publication level earns
its own crate or a deliberate rename; publication is not a catch-all integration
crate. Dependency direction does not dictate message flow or simulation order.

## Dependency-first extraction sequence

[AP14](../queue.md#ap14--actor-kernel-decomposition) selects when the work
proceeds. The remaining candidate is the **resident-life group** in `body`:
`life`, `journey`, `expedition`, `social`, `gathering`, `seating`, `condition`,
`prop_contacts`, `direction`, and the later `delight`, `erasure`, `follow` and
`knowledge`. It feeds the brain dispatch and no member moves alone. The dispatch
does not name the group: the kernel owns the values that join them (`VoiceHeld`,
`ResidentWitnesses`, `SeatOffers`, `errand::cancel_replaced`), and the group writes
them. The damage drain does name it: `body::damage` reads `direction::Fighting` and
`FightRole`. The cut must remove that read first.

To cut it, move the group as one owner above the kernel:

- `visit` and `errand` stay below the group, in the kernel.
- `journey` and `direction` keep their `BrainCommand` messages, and `direction`
  keeps its one kernel operation, `provoke_actor_in_place`.
- The session reset of `LifeLedger`, `Journeys` and `OccurrenceConditions` and the
  group's rollback rows move with it to its plugin and `DomainDeclaration`.

Wait until the resident-life files are not under active edit. A move during active
work gives merge conflicts and changes no ownership.

The other brain-feed modules (`aggression`, `rally`, `brain_command`, `interact`,
`npcs`, `summon`, `navigation`, `errand`, `pet`) read each other or a kernel type.
Their owner is the brain dispatch, so they stay.

### Acceptance for each packet

Compare before and after: import edges, state writers, construction and defaults,
rollback and checksum rows, plugin installation, phase order and
`apply_deferred` barriers, run conditions, teardown, tests and external consumers.
Record the tests that ran and the remaining limits. A move adds no active system
invocation unless a measured behavior need justifies it. Stop when a claimed state
has an unknown writer, or when the move needs a generic registry.

## Ownership packets A1-A12

Other pages and code comments use these names. Each packet is a responsibility, and
its owner page holds the live contract. Do not reopen a closed packet as an
extraction.

| Packet | Responsibility and owner | Open work |
| --- | --- | --- |
| A1 | [Checkpoint restoration](../../systems/checkpoint-restoration.md) belongs to the session | Wider post-apply verification waits for a failing case |
| A2 | [Projectile contacts](../../systems/projectile-contacts.md) name one recipient over the swept path | None here |
| A3 | Placement lowering is at `ambition_platformer2d_construction`; no universal placement enum or callback registry | None |
| A4 | [Accepted control](control-authority-and-ai-policy.md) and body execution | None. Regroup modules only when a behavior change needs it |
| A5 | Destructible world objects belong to `ambition_breakables` | None |
| A6 | [Prepared definitions](prepared-definition-field-census.md) and live materialization | [Character authoring](character-authoring-package.md) |
| A7 | [Item custody and accounting](item-custody-and-accounting.md) | See the owner |
| A8 | [Live world-instance isolation](../../architecture/spatial-model.md#addressed-and-generated-rooms) | Two instances of one prepared room; below |
| A9 | [Public profiles and optionality](capability-and-runtime-composition.md) | Compile closure; below |
| A10 | [Bounded candidate construction](construction-and-reconstitution.md) | None |
| A11, A12 | [Technique admission and flow bounds](authored-technique-admission.md) | A11c. `queue.md`'s A12 (contact attribution) is a different subject |

**A8.** `SimId::placement(id)` has no room or instance scope, so publication refuses
a second live instance of one prepared room (`DefinitionAlreadyLive`). To permit it:
qualify the values that lose instance scope at their owner (no universal ID
wrapper), define the saved occurrence namespace first, and route queries and
transfers through scoped owners. `scripts/measure/measure_identity_instance_scope.py`
gives the table for each constructor.

**A9.** Some capability domains are compile dependencies of a profile that does not
install them. Keep installation claims and compile-closure claims distinct. Cut a
dependency only with its complete installation and lifetime contract, for a real
profile customer. `scripts/measure/measure_minimum_profile_closure.py --minimum`
prices a profile.

### A4 invariants

- `control::body_driving_seat` refuses a seat that two bodies hold. The refused seat
  writes a neutral frame, because `ActorControl` is latched. The refusal is resolved
  each tick, so recovery comes when one claim goes away. Simultaneous possession
  requests for one target grant neither seat.
- `project_driving_participant` retracts a stale holder only for a seat with a
  possession return record. It leaves unrelated authored seats in place.
- `InCustodyOf` states its `CustodyDurability`, with no default, so each producer
  decides if a restore keeps it.
- Each declared `ActorControl` writer is ordered against `BodyControlGate`, and the
  gate runs before integration
  (`sim_phase_pins::every_control_writer_is_ordered_against_the_gate_and_the_gate_before_integration`).
- Keep the witnesses in `possession_end_to_end`, `competing_control_claims`,
  `player_pilots_mount_end_to_end` and `body_reaction_clocks`: handoff, competing
  claims, rollback over a handoff, two participants, removal of a driven body, and
  one body step on each side of a release.

### A5 invariants

- Hit, stand and script consumption keep their own admitted effects. One accepted
  transition publishes one break and one reward, and starts a return timer only for
  the authored `AfterSeconds` policy.
- Stand eligibility reads the body, not a player marker.
- A broken object loses its damage volume, its rebound volume and its solid
  contribution at the same publication cut. The surface and the damage volume of an
  object are one compound projectile contact.
- A retiring room moves a live return timer's remainder into the schedule
  ([OW5](../../systems/live-rooms.md#time)).
- Chests stay with `ambition_world_items`. Do not add an all-interactables dispatcher.

## Exit

D33 exits when the residual crate owns only the body, control and action kernel,
every other responsibility has an explicit owner and no consumer needs the
crate's internal topology. A retained cycle states its shared invariant.
Independent capability profiles are a separate exit.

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
