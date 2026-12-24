# Ownership migration packets

**Scope:** the A1-A12 packet catalog for moving engine responsibilities to
their owners. Each packet names a responsibility, not an SCC score.
**Doctrine:** [engine architecture](architecture.md) and
[actor residual-kernel decomposition](actor-monolith-decomposition.md).
**Priority is owned only by [the work queues](../queues/README.md).** This file is a catalog,
not a second queue. Proposed file and API names below are design targets.

When a hold is discharged, rewrite the hold sentence in place to name what
discharged it. Do not add a banner above it.
`scripts/checks/check_discharged_holds_are_rewritten.py` enforces this.

## Readiness map

```text
fresh source/behavior preflight for every packet
    +-- A1 checkpoint restoration (closed; verification widening open)
    |       -> A7 item custody/accounting separation
    +-- A2a geometry, A2b obstruction and swept targets, A2c contact
    |   recipient (landed) -> A5 destructibles (owner landed; lifetime follow-up)
    +-- A3 construction placement adapter (closed 2026-12-11)
    +-- A4 accepted control/body execution (regrouping open)
    +-- A6 definitions / materialization (field census delivered)
    +-- A8 live world-instance isolation (several live rooms landed)
    +-- A9 minimal profiles
    +-- A10 bounded candidate construction (closed)
    +-- A11a/A11b installed support (landed) -> A12b checked runtime
            -> A11c explicit activation
```

**October 20 dependency preflight:**
[the decomposition plan](actor-monolith-decomposition.md#dependency-first-extraction-sequence)
records five K packets. K1 (transition custody) and K2 (commit-facts
selection) are small boundary moves; K3 prepares A3; K4 is a coordinated
room-publication transfer; K5 continues A2, A4, A6, A7 and A9. They are not
new independent authorities and do not replace the A1-A12 proofs. Run the
[system consolidation plan](system-composition-audit.md#s7--consolidate-coherent-active-ecs-systems-proposed-2026-10-20)
independently. Do not add a scheduled system merely because its implementation
moves to a new crate.

A3 and A9 do not wait for A1. Do not build A2c on top of a geometry
disagreement. A5 follows the resolved-contact contract. Do not split accepted
control across crates to make A4 green. The
[extension packet catalog](fast-iteration-implementation.md) uses A6's census,
A9's closure method and A11/A12's admission; only specific domain ports wait on
A2/A4 contracts.

## Before any production edit

Record HEAD, the working tree, the ownership claim, callers, state writers,
lifetime, schedule phase and gates and the current behavioral witness. Line
numbers are locators; re-read the symbols on the working head.

```bash
git rev-parse HEAD
git status --short
python3 scripts/measure/measure_kernel_module_graph.py --scc --cuts --edges 80
```

A regex search is not a compiler dependency graph. Widen a query before you
report that something has no readers. Separate a semantic fix from a
behavior-preserving move. Avoid compatibility re-exports under old paths. Run
the [cheapest sufficient check](../../recipes/cheapest-sufficient-check.md) for
the touched invariant.

## A1. Checkpoint restoration belongs to session lifecycle

**State:** closed. **Owner:**
[checkpoint restoration protocol](checkpoint-restoration-protocol.md).
Restoration lives in `ambition_platformer2d_session::checkpoint`; healing and capture stay in
`shrine`. Domain reducers read one admitted operation; a refused reset changes
no occurrence, custody or owned-item state. The P2P road stays inert below
`commit_confirmed_lifecycle`'s `LocalSyncTest` gate. A coordinated peer-level
rule is a new packet.

**Open remainder:** widen post-apply verification of checkpoint replay
consequences. The real confirmed-host runtime-item arm checks deferred custody
materialization and later loads of its frame-zero baseline. Pin typed immutable checkpoint data on admission when
deferred application makes it load-bearing. No live-ledger swap and no generic
snapshot registry.
*Disposition 2026-12-11:* the owner's open list
([checkpoint protocol](checkpoint-restoration-protocol.md#open-work)) names
clocks and portals as the replay consequences with no accepted snapshot.
Portal work is outside this campaign, and no clock defect is observed, so
the widening waits for a failing case. Its other rows wait for their first
customer: a production road that removes a live primary body, and a
presentation consumer of the terminal outcome.

## A2. Establish coherent projectile contacts before removing family knowledge

**Owner:** [projectile contact protocol](projectile-contact-protocol.md), which
holds the live status. **Landed:** A2a (`apply_boss_hit` and the preflight read
the published `DamageableVolumes`; a boss has no fallback hull) and A2b's
obstruction half (both branches sweep the shot's box under its own
`WorldHitPolicy`). Projectile roads no longer use family predicates or construct
`UnresolvedFeatures`. A2b's swept-target half and A2c have also landed: contacts
over the traveled segment are ordered by time of impact, and a direct contact
names its recipient (`HitTarget::Feature`). The protocol doc's "Current shape"
table lists the witnesses. The swept contact pair and the shot-birth rule moved
from `features` to the monolith's `projectile` module (K5, 2026-10-21), which
removed `projectile -> features`. **Open:** only the optional move of pure
flight helpers to `ambition_projectiles`; do it when it removes an authority or
a dependency edge.
*Disposition 2026-12-11:* no authority or dependency edge would leave with
the helpers today, so the optional move is not taken.

**A2c:** a direct contact names its recipient once. Interception and terminal
flight response happen during stepping; ordinary damage resolves in its later
phase from the targeted witness. No family re-query, no same-tick recursion and
no area-style reinterpretation. Pure flight helpers move to
`ambition_projectiles`; runtime owns ordering, not contact algorithms.

Preserve return-leg hit memory, one target per step on return, splash inclusion,
allegiance and one area event per hit. Land receiver-neutral return survival and
direct-before-splash ordering as explicit semantic corrections with their own
fixtures. Do not sort endpoint centers and call it continuous collision. The
destruction and surface identity tests are A5 prerequisites; they do not justify
one generic breakable crate.

## A3. Move authored placement lowering to the construction boundary

**State:** the lowering context lives in
`crates/ambition_platformer2d_construction/src/placements.rs`.
`ambition_platformer2d_world` names no actor crate and `LoweringCtx<C>` is
generic. The character catalog and authored sheets ride on
`ActorConstructionContext`. Keep immutable room and placement records and the
provider-neutral lowering protocol at the world owner. Do not add a universal
placement enum or callback registry.

**Acceptance:** provider lowering and construction preflight tests; unknown kind
and conflicting registration; the same prepared plan and construction
fingerprint; first-tick volume, `SimId` and provenance; save-based preparation;
no second copy of catalog authority, exercised through the real registered
provider path. No gameplay or ordering change.

**Acceptance run on 2026-12-11; each item has a witness that passes:**

| Item | Witness | Run |
| --- | --- | --- |
| Unknown kind, conflicting registration | `placements` tests in `ambition_platformer2d_world` (`missing_interpreter_panics_with_kind`, `conflicting_interpreter_registration_is_structured_and_transactional`, `identical_interpreter_registration_is_idempotent`) | 5 pass |
| Provider lowering, identity and provenance; one plan row per identity | `ambition_platformer2d_publication` lib (`a_room_plans_its_authored_and_provider_staged_families_with_real_provenance`, `rebuilding_one_planned_entity_reproduces_its_identity_and_provenance`, `committed_entities_carry_their_identity_and_provenance`) | 180 pass |
| Same plan and construction fingerprint | `peers_refuse_different_room_plans_under_the_same_content_identity`, `two_hosts_at_different_content_epochs_share_one_construction_provenance` | 8 `app_it` tests with the next row, all pass |
| Save-based preparation | the `neighbor_prefetch_prepares_rooms` tests, including `a_checkpoint_outlook_refuses_a_plan_prepared_without_one` | in the 8 above |

Two fixtures in the publication lib still seated GNU-ton as a boss rider
after he stopped riding. They now seat the Boss of the Game on a
giant-class mount (`f40b024d0`). A3 is closed.

## A4. Co-locate accepted control and body execution

**State:** the writer map found no split to make. `InCustodyOf` carries
`CustodyDurability { Restored, SessionOnly }` with no `Default`, so every
producer decides durability. `ambition_held_items` writes `Restored`;
`body_custody::project_body_custody` writes `SessionOnly` (riders, limbs,
possessions). The claim value is `ControlClaims` / `ControlClaimant`
([control authority](control-authority-and-ai-policy.md)); add no further
abstraction.

**Source regions:** `control/authority.rs`, `control/input_systems.rs`,
`control/possession.rs`, `body_custody.rs`, live actor clusters, `avatar` and
`body/actors/update.rs`. **Destination:** coherent actor and control
modules in the same package. Possession eligibility stays optional ability
policy. Generic motion stays at its body owner.

`BodyAnimFacts` is rollback state (`actor.animation_facts`); its writers run in
the deterministic simulation. Decay lives at
`ambition_characters::actor::advance_body_anim_overlays`; arming stays in the
monolith because it reads engine events.

**Standing invariant:** `control::body_driving_seat` refuses a seat held by two
bodies, and the refused seat writes `ActorControlFrame::neutral()` because
`ActorControl` is latched. Recovery comes from the claim going away, so the
refusal is a per-tick resolution, not a latch.
`project_driving_participant` retracts a stale holder only for a seat with a
possession return record. This rule applies to each participant. It leaves
unrelated authored seat assignments in place. Simultaneous possession requests
for one target grant neither seat.

**Production arms:**

| acceptance item | arm |
|---|---|
| human -> possession -> brain -> human | `possession_end_to_end::a_player_can_possess_drive_and_release_an_actor_end_to_end` |
| competing claims | `competing_control_claims::a_seat_claimed_by_two_bodies_drives_neither_and_recovers_when_one_vacates` |
| mount and dismount | `a_player_pilots_a_mount_end_to_end`, `a_dead_mount_rebuilds_its_riders_brain_through_the_real_schedule` |
| rollback over handoff | `possession_survives_the_real_rollback_window`, `a_mount_dying_under_a_possession_survives_rewinds` |
| two mechanisms releasing independently | `a_mount_dying_under_a_possession_leaves_the_player_driving` |
| two participants | `possession_end_to_end::two_participants_possess_drive_and_release_independently` |
| two participants under rollback | `possession_end_to_end::rollback_preserves_two_participants_possession_handoffs` |
| body clocks and freeze expiry | `body_reaction_clocks::a_driven_actors_freeze_expires_for_every_body_and_proper_recovery_resumes` |
| removal of a controlled body | `possession_end_to_end::a_removed_possessed_body_returns_only_its_participants_seat` |
| action continuity on release | `possession_end_to_end::releasing_a_seat_keeps_the_active_move_on_its_original_body` |
| one tick before and after two seat releases | `possession_end_to_end::possession_handoffs_do_not_advance_a_free_body_twice` (two homes and two unmounted actors in clear space) |
| mounted motion and timed dismount | `player_pilots_mount_end_to_end::constrained_motion::home_and_actor_riders_resume_one_body_step_when_their_leases_end` (home and actor riders, both carrier roles, eager and rollback hosts) |
| room techniques for two participants | `body_control_acceptance::two_participants_route_a_room_granted_attack_through_the_same_gate` |

**Control ordering:**
`sim_phase_pins::every_control_writer_is_ordered_against_the_gate_and_the_gate_before_integration`
checks every declared `ActorControl` writer in the shipped schedule. The
post-gate writers consume or route accepted control. Boss bodies now use
`integrate_sim_bodies`; they have no separate scheduled integration loop.

Body reactions use one early body phase. Recovery follows body proper time;
hitstop expiry follows the unscaled simulation step. Observer time requests
follow the body's driving seat, not its home marker.

`control` owns participant input, held-frame history, hold blanking, commanded
movement, and action-scheme acceptance. Runtime registers the input phases
directly; the avatar forwarding installer is deleted.
`BodyControlGate` is the action-scheme ordering point. Each body reads its own
room's driven techniques when it has `DrivingParticipant`; the primary
observation projection grants no technique. The prompt uses the same relation.
`body::BodyFrameOutput` owns the retained movement facts. Integration helpers
are private to `body`; `avatar` publishes the home death policy from those facts.
Rule readers borrow the declared values. Owned projections copy them when they
store state. Mana rate and refill policy live at `ambition_abilities::mana`;
the avatar systems module is deleted.

**Open:** continue the regrouping and the distinction of home-avatar, driver,
camera and participant identities. Free-motion checks cover a boss and two
homes plus two unmounted actors before and after seat releases. Mounted-motion
checks cover home and actor riders before the saddle pin and after timed
release, with later rollback loads. A system registration count does not prove
that each body takes one step.

The 2026-11-29 [mount/control review](control-authority-and-ai-policy.md#mount-and-possession-authority-review)
preserves this table. Its new A4 composition is
[foreign possession during local replay](control-authority-and-ai-policy.md#keep-foreign-possession-intact-during-room-replay):
scope native record and component writes before treating a hidden endpoint
as removed. Both parts have landed; the mount owner holds the receipt for
[REL7 rearm grants](relationship-endpoints-and-transitions.md#rel7--rearm-only-the-accepted-saddle-grant).
Neither finding calls for another actor extraction or a second control gate.
*Disposition 2026-12-11:* the regrouping is a behaviour-preserving move of
modules within one package. **Blocked by:** Jon's 2026-12-11 direction,
which excludes broad mechanical refactoring and arbitrary file-size targets;
it waits for a slice whose behaviour change needs the move. The production arms above all have
witnesses.

## A5. Give destructible world objects their full transition authority

**State:** the native owner is built. Source rechecked at `c903d99e8c2e`,
2026-11-29. `ambition_breakables` entered the tree in `2f8f8105`
(2026-11-12). It owns the private `BreakableFeature` state, authored
construction, accepted strike/consume transitions, stand timers, return
mirrors, damage-volume publication and rollback registration.
`Breakable::apply_damage` remains the small state primitive in
`ambition_interaction`. Runtime installs the systems and composes their
collision contribution with other world contributors. Do not start another
crate extraction from the old destination text.

**Preserve these native roads:**

- Hit and stand use `ambition_breakables::strike`; one successful transition
  publishes `BrokenCommitted` and starts a return timer only for the authored
  `AfterSeconds` policy. Hit, stand and
  script consumption retain their own admitted effects and reward policy.
- `consume_contact` and `consume_self` share checked consumption and inventory
  commitment. The loaded `scripted_contact_consumption` fixtures cover failed
  costs, competing claims, purchase, collision withdrawal, replay, saved
  spent state and an edited price. Keep those receipts at the
  [item/accounting owner](item-custody-and-accounting.md).
- Runtime factories use the authored placement lowerer after bounded batch
  validation. They admit room-lifetime objects with an optional positive
  return delay; persistent dynamic props are explicitly refused. Creator
  retirement does not itself retire the prop.
- Stand eligibility is body-generic. `23b46d8b` (2026-11-18) added the
  `an_autonomous_body_loads_the_same_breakable_support` guard; current code
  queries `BodyKinematics`, not a player marker. Preserve the same-room
  condition and the existing native geometry contract.
- `ambition_platformer2d_runtime::world_overlay::breakable_geometry_agreement`
  guards the published geometry. An intact contributed surface carries its
  placement identity; a broken object loses its damage and rebound volumes
  and its solid contribution at the declared publication cut. A surface and
  damageable volume form one compound projectile contact (Q96).

Chests keep their container owner in `ambition_world_items`. Existing chest
constructor and `Spent`/encounter-reward policy remain separate; this packet
does not select an all-interactables dispatcher.

**Open lifetime case:** the
[OW5 return-clock handoff](open-world-runtime-and-residency.md#transfer-live-return-time-at-room-retirement)
must retain a slowed or held live object's remaining interval when its room
retires. The live timer is correct at local room pace, but the first shared
deadline can be stale by retirement. Keep native loaded/unloaded respawn,
pickup regrowth, participant checkpoint ownership and room-undo receipts.
The source and branch model establish the mismatch; this review ran no
native simulation or performance test.

**Acceptance:** extend the existing native return fixtures across a two-room
local hold/slowdown and accepted retirement, then reconstruction. Preserve
hit, stand and pogo eligibility; simultaneous-contact deduplication; one
break and one admitted reward; collision restoration; room replay and save
policy; and headless operation. This review selects the lifetime witness at
this owner. It does not select a migration of every interactive object.
*Corrected 2026-12-11:* the open lifetime case landed on 2026-12-01
([OW5](open-world-runtime-and-residency.md#transfer-live-return-time-at-room-retirement)).
`transfer_live_returns` moves a retiring body's live `RespawnTimer` into
the schedule at the publication commit; a temporary probe showed the held
second kept. The native hold acceptance landed on 2026-12-11
(`a_held_room_keeps_its_platforms_return_across_retirement`): a held room
retires and its rebuilt platform keeps the live remainder. The same run
resimulates under a GGRS sync test across the retirement and the rebuild
(`a_held_rooms_return_resimulates_across_its_retirement`). A publication
that retires and rebuilds the same occurrence builds its candidate from the
schedule the commit will leave (`CommitMoment::AfterRetiring`, one move
function shared with the transfer; OW5). The A5 lifetime case is closed.


## A6. Separate prepared character definitions from live materialization/policy

**State:** the [saved field census](prepared-definition-field-census.md)
refutes a two-way split: several fields serve both construction and runtime.
Preparation folds movement tuning and autonomous policy. Beat sounds and
nameplate policy are also prepared facts. Their readers use `SessionCast`;
publication alone changes neither. Both consumer tests fail when a reader
prefers the published cast before activation.

**The four runtime catalog readers moved (2026-12-11).** Rest rows,
petting, barks and form selection were read from the build-time
`CharacterCatalog` inside the simulation. A reload's catalog therefore
reached them before its cast was activated. Each is now a field of
`PreparedCharacterDefinition`, folded from the catalog generation prepared
with the cast, and read through `SessionCast`, as cues and nameplates
already were:

| Field | What it holds | Who reads it |
| --- | --- | --- |
| `petting` | the row's `petting` | `apply_pet_requests`, `advance_pet_beats` |
| `voice` (`CharacterVoice`) | the row's pools and `fallback_dialogue`, then its lineage's, then its `form_of`'s | the idle ticker, hit and provoked barks, conversation-cut barks, the struck-body bark in `apply_actor_hit` |
| `rest_row` | the row's `rest_row` | `pin_rest_rows`, which no longer keeps its own copy of the catalog |
| `form_of` | the row's `form_of` | `form_change::character_of` |

`voice` uses the same fallback order as `CharacterCatalog::bark_line`:
both walk the one `voices` list and pick lines with `pick_line`. The damage
system's `FeatureHitCatalogs` no longer holds the character catalog.
Build-time catalog assembly is unchanged.

Run:
- actor lib (574), characters lib (582), and the rest-row, form-change and
  wear unit tests;
- `app_it` filtered on `pet companion_dog app_local_catalog bark provoke`:
  20 passed;
- `app_it` on `resolved_combat_tuning two_scientists hall`: 38 passed and 2
  failed. Both failures are in `hall_transition_cover`, where
  `gram_reaper_basis_node` (added 2026-12-10) has no realized sheet in this
  checkout; its art is not published here.

The prepared definition now carries both a voice for each character and
these runtime facts; this is not a wholesale type split.

**Destination:** logical prepared-definition, action-execution, intent-policy,
asset-materialization and session-activation owners. Keep a tightly coupled
action schema and executor together. Move texture readiness out of schema and
deterministic simulation. No brain or catalog path requires a render install to
select an action.

**Acceptance:** one character definition supports headless and windowed runs,
player and CPU, alternate action schemes and equipment; no duplicate movement
authority; preparation errors name a field and source; hot activation does not
mix mechanical and visual values from different revisions.

## A7. Separate item custody/accounting from lifecycle orchestration

**State:** A1 is closed. [Item custody and accounting](item-custody-and-accounting.md)
owns the item writers. The checkpoint baseline is written by `ambition_platformer2d_items`;
`OwnedItems` is written from four crates. `GroundItem` is `#[non_exhaustive]`
with `at_rest` and `released` as its only constructors. Every death drop goes
through `spawn_death_drop` with a `DropIdentity` that has no default
(`every_death_drop_is_room_scoped_and_states_its_parent`). Not a generic item
request bus.

**Destination:** domain-owned custody and accounting modules plus explicit
session horizon integration. Item ordering stays item-owned. Session
coordinates capture and restore boundaries only. No save-every-component
reflection.

**Acceptance:** collectibles without held items; a thrown persistent weapon
keeps per-item identity; no double acquisition across resimulation; capture
after settlement; death, reset and room retirement with foreign controlled
bodies; item absence does not suppress session restoration.
*Disposition 2026-12-11:* A7's open consumers have landed. REL4's held exit
context and scoped custodian succession landed on 2026-12-01 and
2026-12-04, and XR1–XR4's first steps on 2026-12-01 and 2026-12-04; the
owner docs now say so. What remains is outside this campaign: dormant-room
mount reconstruction (XR3). The destination's history across a hosted
import (XR4) landed 2026-12-14.

**Done 2026-10-24: `items` and `abilities` are out of the knot.** The knot
was `abilities`, `features`, `items`, `session`
(`measure_kernel_module_graph.py --scc`). Three cuts took it to
`features`, `session`:
- `items -> session` (3 production references; a fourth was a test fixture
  the graph script counted as production, fixed in the script) was
  vocabulary. `DurableHorizonSet`, `DurableRestoreSet`, `SaveRestored` and
  the three content reset slots (`ContentRoomResetSet`,
  `ContentDialogueFollowupSet`, `ContentRoomReplayResetSet`) are
  `ambition_platformer2d_shared_tangle::lifecycle`'s, beside
  `ResetToCheckpoint`; every consumer names them there.
- `abilities -> features/session` was the puppy-slug gun spawning its slug
  through the minion spawner. It asks the summon executor now
  (`ambition_characters::summon::SummonCalling::Companion`), the executor marks the body
  `SummonedCompanion`, and the gun is `ambition_abilities::thrown`'s, in
  `ItemPickupSet::WieldedAbilities`. Rollback schema v381.
- `items -> abilities` was the gun's registration in the item plugin; it
  went with the gun.

**Then the last two: the kernel's module graph is a DAG.** `features ->
session` was 11 references to two pieces of vocabulary, and both left the
session:
- `SessionMechanics` and `GenerationMechanics`, the frozen construction
  values of one content generation, are
  `ambition_platformer2d_construction::mechanics`: every construction road
  reads them, and the session only activates and retires them.
- `HostIntentPlugin` and its ledger, a stamped ingress gated by the live
  session scope, are `ambition_platformer2d_shared_tangle::host_intents`.

`session -> features` (4: the consumed-pickups ledger, the world-time
schedule, one ordering edge) stays: the session orchestrates the domains'
checkpoint state, as it does `items`'.

## A8. Prove live world-instance isolation before generalizing residency

**State:** several live rooms are landed (see
[engine architecture](architecture.md#converged-shape) and
[open-world planning](open-world-runtime-and-residency.md), OW1).
`SimId::placement(id)` is `"placement:{id}"` with no room or instance scope; a
second live instance of one prepared room is refused at publication
(`DefinitionAlreadyLive`, OW3). `GeoSource::TileLayer { layer }` is
level-scoped only by a string convention. Run
`scripts/measure/measure_identity_instance_scope.py` for the per-constructor table.

**Open:**

1. Two instances of one prepared room with identical placement IDs: qualify the
   values that lose instance scope at their owner. No universal ID wrapper.
2. Define the saved occurrence namespace before two instances persist one local
   placement. Candidate and reload IDs never become save identity.
3. Route queries and transfers through scoped owners; one body and one custody
   writer during handoff.
4. Only then add residency interests, population changes and budgets (no hard budget in pre-alpha, Q94 2026-10-19).

**Acceptance:** no cross-instance collision, observation, lookup or despawn;
transfer preserves body and custody identity; unloading one instance leaves the
other intact; two views of one instance do not duplicate simulation. The
one-room profile is the same implementation with one instance.
*Disposition 2026-12-11:* instance isolation and residency are the
addressable-worlds work, excluded from this campaign.

## A9. Prove public profiles and actual compile/runtime optionality

**State:** the facade -> host -> render edge is cut (the host's presentation
plugins sit behind its `render` feature; the world map is the runtime's `map`
feature). `the-featureless-facade-links-none-of-these` ratchets this.
`fixtures/headless_profile` is the headless consumer; `fixtures/minimal_game` is
the windowed sentinel. `scripts/measure/measure_minimum_profile_closure.py --minimum`
prices a profile; cutting one edge saves little because the hubs reach the same
crates.

Sprite metadata selects Bevy data features, not a rendering pipeline.
Window backends belong to hosts. Dialogue, conversation, trace and audio
runtime crates no longer select X11. The four standalone demo apps have a
`desktop` feature that selects rendering and `desktop_platform`; browser and
offscreen builds keep their own platform choice.

The headless fixture's normal graph fell from 377 to 357 package versions on
2026-10-31. Winit and 19 supporting packages left it. No package entered it.
This measures dependencies, not binary size or build time. Re-run with
`cargo tree --manifest-path fixtures/headless_profile/Cargo.toml --locked
--offline --edges normal --prefix none`. Local before/after evidence is under
`target/headless-platform-closure-probe/`.

The assembled app, four standalone desktop binaries, Mary-O offscreen capture
and Mary-O WASM pass compile checks. The separate headless consumer passes four
tests; the renderer consumer passes eighteen. Both consumer test runs use
`CARGO_PROFILE_DEV_DEBUG=0` and the bound target. These checks do not measure
binary size or build time. The flagship launcher startup test also passes with
frame pacing selected and no GPU backend.

**Composition ruling:** Q108 and Q106 are resolved with Q146 and Q144 in
[maintainer decisions](../maintainer-decisions.md). Direct and shell hosts use
the same mechanics. Reduced tools can omit capabilities; content that needs an
omitted capability is refused.

**Covered:** the registry in `ambition_platformer2d_runtime::profile` names the
supported profiles. The `supported_profiles` host tests step real bodies, check
capability omissions and admission refusal, and repeat a session in one process.
The tests pass with the host's default features off, including the renderer-free
dependency cut above.

**Open:** several capability domains remain mandatory compile dependencies even
when a profile does not install them. Keep installation and compile-closure
claims distinct. Cut a dependency only with its complete installation and
lifetime contract. Measure build time and binary size separately.
*Disposition 2026-12-11:* no profile customer has selected a cut since
2026-10-31, and each cut needs its full installation and lifetime contract
plus a build measurement. Not taken without a customer.

## A10. Constrain candidate construction for reliable development reload

**State:** closed. **Owner:**
[construction and reconstitution](construction-and-reconstitution.md).
Candidate roots carry `InactiveCandidate`, a registered disabling component;
publication removes it. `ConstructionPlan::commit_inactive` refuses with
`InactiveCommitRefused::FilterNotInstalled` when the filter is not registered.
`publish_candidate` and `retire_candidate` return how many roots they touched.
Recipes receive `ConstructionRootCtx` / `RootScope`, which expose no `Commands`;
do not add an accessor that returns `&mut Commands`. Isolation covers planned
roots only. General unsafe-plugin recovery and arbitrary save migration are out
of scope.

## A11. Make installed technique support a preparation contract

**Owner:** [authored technique admission](authored-technique-admission.md).
A11a (support declared by the installer, `InstalledTechniques`) and A11b
(`MoveSpec::effect_refs`, refusal before publication) are landed.
**Open: A11c**, the end-to-end authoring route after A12b: edit ->
selected-profile preparation -> headless fixture -> review -> explicit activation
at a session or reconstruction boundary. Last-good prepared definitions are
required; last-good-world retention after native failure is not.
*Disposition 2026-12-11:* A12b is closed (below), so A11c's precondition
holds. Each stage of the road has a witness; A11c waits on its trigger, the
first authored technique a game ships through it
([owner](authored-technique-admission.md#candidate-revisions-and-activation)).

## A12. Align flow validation, prepared representation and execution bounds

This A12 is flow validation. `queue.md`'s
[`A12`](../queue.md#a12--finish-move-contact-attribution-and-reflection-identity---done-2026-09-19)
is move-contact attribution, a different subject on the same `MovePlayback`. Say
*flow bounds* or *contact attribution*.

**Owner:** [authored technique admission](authored-technique-admission.md).
A12a is landed (`TechniqueFlow::problems`). A12b is half landed: edges are
`u16` and the per-tick clone is gone (`Arc<MoveSpec>`). **Landed 2026-10-07:** a structurally invalid flow is refused at admission and
its character withheld (an earlier note here said the boundary already did; it
only reported). No stored checked-flow type: see the invariant in the owner doc.
**Closed 2026-12-11 as intentional decisions (Jon), under one verified
condition: no published move definition bypasses preparation.** Audited
that day, every moveset that can carry an authored flow or technique
reference reaches a body from a prepared character definition, which
`admission_refusals` checks before the registry takes it:
- the identity kit (`character_body`, `character_execution`, actor spawn);
- the match seat's overlay of it (`PreparedSeat::moveset`);
- the hand and worn rebuild (`effective_repertoire`), which keeps the
  identity moveset and adds only moves derived from melee and ranged
  specs, with no flow.

Boss attack movesets are built with `flow: None`, and the Smash
`PACK.moveset` road is test-only (`capture.rs` is `#![cfg(test)]`). So:
- **The move copy stays.** Each start deep-copies its `MoveSpec`, at a
  median of 0.81 µs per start. It is kept unless a correctness or
  performance problem appears.
- **The public fields stay.** The registry lends only `&`, so a published
  definition cannot be edited.

The earlier record follows.

**Formerly open:** no prepared revision is pinned on the playback (the road it
guards is closed today); the move start deep-clones a `MoveSpec` (median
0.81 us); prepared definitions' fields are still public (measured
2026-12-11: `PreparedCharacterRegistry` keeps its definitions private and
lends only `&PreparedCharacterDefinition`, so a published definition cannot
be edited; public fields allow reading, and editing a local copy in tests.
Accessors for about 130 reads would be churn with no correctness gain).
Do not create a VM,
a per-beat signal bus or a code registry to fix this.
*Re-measured 2026-12-11:* each production start still deep-copies a
`MoveSpec`. `StartingMove::spec` is owned, and the catalog stores
`Vec<MoveSpec>`, which the boss and fighter roads clone into
`MovePlayback`'s `Arc`. Removing the copy means changing the catalog's
storage to shared handles at every constructor. That is a mechanical
change across the catalog for a cost measured at a median of 0.81 µs per
move start (not per tick), so it is not taken in this campaign.

## Packet receipt and stop conditions

Record the base and new head, the moved responsibility and owner, removed
internal paths, state, lifetime and rollback changes, phase ancestry and gates,
the focused tests that ran, profile evidence and open questions. Run:

```bash
git diff --check
python3 scripts/checks/check_doc_links.py
python3 scripts/checks/check_planning_citations.py
```

Stop and revise the packet if the claimed state has an unknown writer, the move
needs a generic registry, an absence test needs an undeclared sibling or a
behavior change has no policy answer. A smaller coherent packet beats a
completed checklist with the wrong authority.
