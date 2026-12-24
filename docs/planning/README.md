# `docs/planning` — live planning control plane

This directory contains current work and open proposals, not binding decisions or repository history. Git history is the
archive. Before you treat a locally absent commit as lost evidence, read
[repository history and reconstruction](repository-history.md).

A planning document is here because it answers one of four questions:

1. What must happen next? → [`queues/`](queues/README.md), one page for each
   of five agents
2. Which durable design owns that work? → a focused owner document under
   `engine/`, `game/` or `demos/`
3. Which explicit maintainer ruling constrains it? →
   [`maintainer-decisions.md`](maintainer-decisions.md)
4. Which question needs a maintainer answer? →
   [`awaiting-maintainer-decision.md`](awaiting-maintainer-decision.md)

[`tracks.md`](tracks.md) holds valuable work that is not selected now.
[`status.md`](status.md) is a short orientation snapshot. Neither is an
execution diary.

## Decision status versus implementation status

Accepted ADRs can be revisited deliberately; an agent-written roadmap is not an explicit maintainer constraint. Treat **implemented**, **proposed**, **measured**, **tentative**, and **maintainer-required** as distinct statuses. Architecture reviews inform the focused owners and queue; they do not silently approve large code migrations. See [ADR 0001](../adr/0001-source-of-truth-docs.md).

## Where the open work is

The five pages in [`queues/`](queues/README.md) are the live execution ledger. Work that is
not executable yet goes in a focused owner document or in the maintainer decision
ledger, not in a second queue.
Give each selected item a result and a check the assigned environment can
deliver. A playtest is never an acceptance item, a gate or a next action
(Jon, 2026-12-22): he plays when he can and reports problems, and development
continues without it. The most a document says is "not playtested yet". In the owner document, record which future decision needs external
evidence and when that evidence can be collected.

## Index

Each planning document is listed once, here or in the sub-index that this page
links to.

### Control plane

- [`queues/README.md`](queues/README.md) — live execution order: five queues,
  one for each agent, and how the agents work together.
- [`queue.md`](queue.md) — old rows, kept for detail until they close. It
  selects no work.
- [`status.md`](status.md) — orientation snapshot.
- [`tracks.md`](tracks.md) — standing backlog and trigger-based work.
- [`roadmap.md`](roadmap.md) — Ambition and Engine 1.0 direction.
- [`vision.md`](vision.md) — engine and product vision.
- [`maintainer-decisions.md`](maintainer-decisions.md) — explicit rulings.
- [`awaiting-maintainer-decision.md`](awaiting-maintainer-decision.md) — open
  questions for the maintainer.
- [`decision-principles.md`](decision-principles.md) — how to choose when you
  work autonomously.
- [`repository-history.md`](repository-history.md) — Git epochs and the cold
  store.

### Sub-indexes

- [`consolidation/README.md`](consolidation/README.md) — architecture
  consolidation census, plan, metrics and ledger.
- [`architecture-warts/README.md`](architecture-warts/README.md) — local
  semantic defects to re-measure.
- [`triage/README.md`](triage/README.md) — diagnosed findings that are not
  scheduled.
- [`demos/README.md`](demos/README.md) — secondary games, the Smash inventory
  and moveset reviews.

### Other root documents

- [`engine_rename_campaign.md`](engine_rename_campaign.md) — engine
  restructuring candidates and their triggers.
- [`moveset-inspector.md`](moveset-inspector.md) — combat inspection and the
  moveset observatory.
- [`test-corpus-static-audit-phase2.md`](test-corpus-static-audit-phase2.md) — initial static test-corpus inventory and analyzer limits.
- [`test-corpus-static-audit-findings-2026-10-26.md`](test-corpus-static-audit-findings-2026-10-26.md) — corrected historical test-audit evidence.
- [`test-suite-consolidation-action-plan-2026-10-26.md`](test-suite-consolidation-action-plan-2026-10-26.md) — superseded by test-suite rationalization.
- [`test-suite-rationalization.md`](test-suite-rationalization.md) — current owner of the test-suite reduction.
- [`contextual-input-and-island-pause-2026-11-24.md`](contextual-input-and-island-pause-2026-11-24.md) — the contextual binding contract (what each control means per context) and island pause.
- [`ambition-hazard-placement-campaign.md`](ambition-hazard-placement-campaign.md) — where the authored hazard art goes, room by room: a placement brief for content authoring.
- [`treant-uproot-ground-strikes.md`](treant-uproot-ground-strikes.md) — authored flat-floor prototype and the remaining native ground-targeting contract.

### Game (`game/`)

- [Act Zero production plan](game/act-zero.md) — opening route, story branches, travel fixes, art, combat and acceptance through Halfway Siding.
- [Story mechanics](game/story-mechanics.md) — mechanics the story needs after the opening, the engine gap for each, and the build order.
- [Act Zero continuity](game/act-zero-continuity.md) — checks of the opening across choices and room changes.
- [`game/level-1.md`](game/level-1.md) — Hobford and the opening rooms: the current build.
- [`game/hobford-polish.md`](game/hobford-polish.md) — Hobford: polish passes, routes and residents.
- [`game/workshop-raid-simulation-and-staging.md`](game/workshop-raid-simulation-and-staging.md) — the workshop raid: simulation and staging.
- [Act Zero playtest guide](game/act-zero-playtest.md) — observations, prior fixes and checks in the current build.
- [`game/vision.md`](game/vision.md) — Ambition game vision.
- [`game/ambition.md`](game/ambition.md) — Ambition as the flagship engine
  customer.
- [`game/open-world-roadmap.md`](game/open-world-roadmap.md) — open-world
  milestones.
- [`game/leadensaddle.md`](game/leadensaddle.md) — the Frontier dimension, Dry Dock and Marshal Gallus.
- [`game/techno-western-frontier-first-slice.md`](game/techno-western-frontier-first-slice.md) — Halfway Siding, the freight and Clinker Flats: rooms and assets.
- [`game/poker-stakes-and-hobford-war.md`](game/poker-stakes-and-hobford-war.md) — card tables: poker stakes and War.
- Begun dimensions: [automaton](game/automaton-dimension.md),
  [business](game/business-dimension.md), [central hub](game/central-hub-dimension.md),
  [neural](game/neural-dimension.md), [noodle](game/noodle-dimension.md) and
  [unfinished](game/unfinished-dimension.md).
- [`game/elemental-mine.md`](game/elemental-mine.md) — the Elemental Mine and Mother Lode.
- [`game/sequester-legacy-rooms.md`](game/sequester-legacy-rooms.md) — receipt: six legacy rooms moved out of Fantasy.
- [Fantasy dimension expansion](game/fantasy-expansion.md) — new routes,
  settlements and dungeons beyond the Old Watch.
- [`game/computational-dimension-design-lab.md`](game/computational-dimension-design-lab.md)
  — offline research prototype; dimension and topology proposals remain unapproved.
- [`game/gate-network.md`](game/gate-network.md) — gate-network design and integration questions.
- [`game/systemic-progression.md`](game/systemic-progression.md) —
  capability-first progression.
- [`game/reactive-characters-and-dialogue.md`](game/reactive-characters-and-dialogue.md)
  — character reactions to world state.
- [`game/inhabited-world-dialogue-pass.md`](game/inhabited-world-dialogue-pass.md) —
  inhabited-world dialogue and presentation follow-up.
- [`game/level-zero-report.md`](game/level-zero-report.md) — the opening
  (Act 0) build and playtest report: what passes, what is not tested.
- [`game/art-dimension.md`](game/art-dimension.md) — visual language and art-direction requirements.
- [`game/character-combat-quality.md`](game/character-combat-quality.md) —
  NPC combat coverage, readable attacks, per-strike depiction and bounded
  content batches; owns NPC-KIT-1/2.
- [`game/enemy-patterns.md`](game/enemy-patterns.md) — reusable enemy behavior and authored encounter design.
- [`game/goblin-combat-progression.md`](game/goblin-combat-progression.md) — enemy capabilities, fighter move selection and encounter validation.
- [`game/goblin-movement-attacks.md`](game/goblin-movement-attacks.md) — movement attack candidates and authored contact clocks.
- [`game/kobold-settlement.md`](game/kobold-settlement.md) — kobolds as a Fantasy-dimension population: proposed settlement direction.
- [`game/hylberts-hotel.md`](game/hylberts-hotel.md) — agent entry point and product acceptance for the addressable infinite hotel.
- [`game/history-dimension.md`](game/history-dimension.md) — History dimension world concept.
- [`game/history-dimension-long-range-roadmap.md`](game/history-dimension-long-range-roadmap.md) — longer-term History work, not an execution queue.
- [`game/history-atlas-report.md`](game/history-atlas-report.md) — dated History coverage and worldbuilding inventory.
- [`game/world-composition.md`](game/world-composition.md) — game-specific world structure and composition.
- [`game/world-layers-and-travel.md`](game/world-layers-and-travel.md) — route, layering, and travel semantics.
- [`game/world-detail-24h.md`](game/world-detail-24h.md) — completed world-detail run and remaining revalidation.
- [`game/art-and-ambiance.md`](game/art-and-ambiance.md) — backgrounds, terrain
  skins, foregrounds and motes for each biome; the rules of the art lane.
- [`game/collision-guided-environmental-composition.md`](game/collision-guided-environmental-composition.md) — making platforms read as branches, ledges and masonry: art beyond clean collision (the spectral-wing pilot).
- [`game/scenery-edge-visibility-audit.md`](game/scenery-edge-visibility-audit.md) — scenery edges that show a straight cut: the `scenery edges` audit.
- [`game/final-boss.md`](game/final-boss.md) — the bossofthegame on Full Stack.
- [`game/geppetto.md`](game/geppetto.md) — Geppetto as a stage performer.
- [`game/smash-fighters-in-ambition.md`](game/smash-fighters-in-ambition.md) — fighters under Ambition's rules.
- [`game/combat-stances.md`](game/combat-stances.md) — combat stances (built).
- [`game/grapple.md`](game/grapple.md) — the grapple (built).
- [`game/bosses.md`](game/bosses.md) — boss design language and specific bosses.
- [`game/wolfenstein-fight-and-aura.md`](game/wolfenstein-fight-and-aura.md) —
  handoff: the Inugami chase, Wolfenstein's phase, and the shared body aura.
- [`game/monty-car-boss.md`](game/monty-car-boss.md) — Monty Hall prize encounter, A NEW CAR.
- [`game/monty-show-exhibition.md`](game/monty-show-exhibition.md) — the Monty show staged in Rhai: composed scenes, set pieces, live presence.
- [`game/boss-cinematics-gnu2-and-motion.md`](game/boss-cinematics-gnu2-and-motion.md) — roster-wide cinematic intros, real GNU2 portal finale and measured GNU mount/part-motion repair.
- [`game/chargen-species-knobs-and-2d-overlays.md`](game/chargen-species-knobs-and-2d-overlays.md) — species parameters and per-view overlay art.
- [`game/character-generations.md`](game/character-generations.md) — audit
  distinct historical visual looks and curate presentation-only skins (Q170 ruled).
- [`game/noodly-temple.md`](game/noodly-temple.md) — the level of keys and
  doors that ends at the Flying Spaghetti Monster.
- [`game/ability-loadout.md`](game/ability-loadout.md) — the inventory's
  ability variants: equipped into a slot, one variant per slot.
- [`game/quine.md`](game/quine.md) — Quine, the house band of QED-TV.
- [`game/robot-combat-feel.md`](game/robot-combat-feel.md) — the robot's
  blade in Ambition: Hollow Knight feel (Jon's ruling), the moves that are
  built, and how the Smash game keeps a fighter's moves.
- [`game/gnu-ton-fighter.md`](game/gnu-ton-fighter.md) — GNU-ton as a
  Smash fighter and a boss that fights back with the same move table; what
  was measured of combat feel, and what is next.
- [`game/gnu-ton-fight-debts.md`](game/gnu-ton-fight-debts.md) — what is
  not elegant in GNU-ton's fight with arms and portals, what each part
  should be, and an order for the refactor.
- [`game/multiplayer.md`](game/multiplayer.md) — Ambition multiplayer product
  intent.
- [`engine/mallory-smash.md`](engine/mallory-smash.md) — Mallory's first
  platform-fighting kit: the selectable forms and their probability
  techniques; [implementation handoff](engine/mallory-probability-techniques.md).

### Engine: architecture

- [`engine/addressable-worlds-and-procedural-generation.md`](engine/addressable-worlds-and-procedural-generation.md)
  — common authored/generated room resolution, deterministic identity,
  bounded residency and the parallel hotel/dungeon implementation campaign.
- [`engine/semantic-authorability.md`](engine/semantic-authorability.md)
  — done 2026-12-10: bounded agent context, complete semantic operations and
  cheap verification (no model evaluation: maintainer, 2026-12-10); its
  reassessment routes the follow-ups to their owners.
- [`engine/remaining-gameplay-and-authoring-work.md`](engine/remaining-gameplay-and-authoring-work.md)
  — reconciliation of the delivered audits and chargen work, missing gameplay
  contracts, remaining pose work, and links to unfinished work at its owners.
- [`engine/implementation-review.md`](engine/implementation-review.md)
  — current source assessment, completed cuts, remaining action and authoring
  contracts, and the limits of exported measurements.
- [`engine/architectural-audit-frontier.md`](engine/architectural-audit-frontier.md)
  — source-backed audit coverage and bounded questions for the next review;
  not an execution queue.
- [`engine/architecture-reassessment-and-composable-multiplayer.md`](engine/architecture-reassessment-and-composable-multiplayer.md) — cross-document review of optional rollback, peer multiplayer, simulation islands, physical objects and crate-boundary tradeoffs (proposed; not queued).
- [`engine/architecture.md`](engine/architecture.md) — the owner page: converged
  shape, the rules workspace policies cite, decomposition doctrine, target
  authorities, standing decisions and the Engine 1.0 program map.
- [`engine/network-topology-and-authority-research.md`](engine/network-topology-and-authority-research.md) — network authority models and unresolved topology tradeoffs, not an approved migration.
- [`engine/peer-room-commit-protocol.md`](engine/peer-room-commit-protocol.md) — live peer-room commit requirements and remaining acceptance.
- [`engine/actor-monolith-work-frontier.md`](engine/actor-monolith-work-frontier.md)
  — bounded ownership packets A1–A12, including the completed breakable owner
  and its remaining return-time handoff.
- [`engine/actor-monolith-decomposition.md`](engine/actor-monolith-decomposition.md)
  — carve rules and edge dispositions for the actor kernel.
- [`engine/internal-module-cycle-breaking.md`](engine/internal-module-cycle-breaking.md)
  — source-audit findings, ownership boundaries and candidate cycle cuts.
- [`engine/controlled-character-actor-kernel.md`](engine/controlled-character-actor-kernel.md)
  — target contract for the actor kernel.
- [`engine/capability-and-runtime-composition.md`](engine/capability-and-runtime-composition.md)
  — capability and plugin composition.
- [`engine/capability-linking-and-prepared-facets.md`](engine/capability-linking-and-prepared-facets.md)
  — typed domain linking, prepared facets, native service selection and the
  pure-contract/native-adapter dependency boundary (planned 2026-11-21).
- [`engine/system-composition-audit.md`](engine/system-composition-audit.md)
  — which systems each game runs, and the plan to run only what it uses.
- [`engine/performance-and-composition-findings.md`](engine/performance-and-composition-findings.md)
  — CPU cost on weak devices and composition: findings, ranked proposals, decisions for Jon.
- [`engine/public-sdk-1.0.md`](engine/public-sdk-1.0.md) — public SDK scope.
- [`engine/prepared-definition-field-census.md`](engine/prepared-definition-field-census.md)
  — A6 per-field reader census.
- [`engine/pickup-carve-checklist.md`](engine/pickup-carve-checklist.md) — crate
  carve checklist.
- [`engine/source-text-guard-exposure.md`](engine/source-text-guard-exposure.md)
  — source-text guards that can go blind.
- [`engine/contextual-binding-tables-transition.md`](engine/contextual-binding-tables-transition.md)
  — contextual binding tables and the shared input opinions crate.
- [`engine/crushing-and-obstruction-response.md`](engine/crushing-and-obstruction-response.md)
  — crushing, compression and motion authority (Q187), staged C0-C6.

### Engine: the three highest-risk seams

- [`engine/checkpoint-restoration-protocol.md`](engine/checkpoint-restoration-protocol.md)
- [`engine/projectile-contact-protocol.md`](engine/projectile-contact-protocol.md)
  — retained-target sweeps and one landing decision across receiver families.
- [`engine/authored-technique-admission.md`](engine/authored-technique-admission.md)

### Engine: fast iteration and extensions

- [`engine/addressed-behavior-inbox.md`](engine/addressed-behavior-inbox.md) —
  shared delivery, complete retirement fanout and the remaining signal/result contracts.
- [`engine/native-action-completion.md`](engine/native-action-completion.md) —
  completed summon/cancellation contracts and AC3's conditional capture
  completion before hit-reaction replacement.

- [`engine/first-class-procedural-game-authoring.md`](engine/first-class-procedural-game-authoring.md)
  — completed Rhai/WASM/linked-Rust authoring fixture and the gameplay
  composition review, with focused owner corrections and native acceptance.
- [`engine/script-first-ambition-gameplay.md`](engine/script-first-ambition-gameplay.md)
  — the script-first capability program, with its
  [capability census](engine/script-first-capability-census.md).
- [`engine/scripting-language-bakeoff.md`](engine/scripting-language-bakeoff.md)
  — Rhai and Luau, measured.
- [`engine/extension-model.md`](engine/extension-model.md) — the model and its
  tiers.
- [`engine/extension-state-and-execution.md`](engine/extension-state-and-execution.md)
  — state/execution, exact script bindings and returning durable-state adoption.
- [`engine/content-generation-and-reload.md`](engine/content-generation-and-reload.md)
  — generations, fallible source observation and development reload.
- [`engine/extension-domain-contracts.md`](engine/extension-domain-contracts.md)
  — native call/outcome contracts and validation before cost reduction.
- [`engine/fast-iteration-implementation.md`](engine/fast-iteration-implementation.md)
  — implementation packets.
- [`engine/fast-iteration-acceptance.md`](engine/fast-iteration-acceptance.md) —
  acceptance fixtures.
- [`engine/extension-iteration-evidence.md`](engine/extension-iteration-evidence.md)
  — evidence and experiments.

### Engine: simulation, construction and lifetime

- [`engine/simulation-authority-and-determinism.md`](engine/simulation-authority-and-determinism.md)
  — current clock/replay review: one reaction budget, admitted input history,
  scoped recordings and sufficient native continuation after restore.
- [`engine/simulation-tick-rate-compatibility.md`](engine/simulation-tick-rate-compatibility.md)
  — audit and plan: a simulation rate other than 60 Hz (PLANNED).
- [`engine/netcode.md`](engine/netcode.md) — netcode and the rollback host.
- [`engine/island-rollback-and-compact-peer-input.md`](engine/island-rollback-and-compact-peer-input.md) — GGRS compact-input problem and conditional independent rollback branch; live portals stay local.
- [`engine/causal-world-commit.md`](engine/causal-world-commit.md)
  — CW1/CW2 receipts and remaining acceptance; CW3 merchant deals and CW4
  scoped finality (2026-12-14); CW3 continues through
  domain owners.
- [`engine/hosted-world-networking-experiment.md`](engine/hosted-world-networking-experiment.md) — authoritative host versus GGRS (closed 2026-12-15): results and the per-game synchronization decision.
- [`engine/hosted-prediction-contract.md`](engine/hosted-prediction-contract.md)
  — partly built native guest continuation, correction revisions, supported
  environment/assignment scope and world-commit permission (HP1–HP5).
- [`engine/construction-and-reconstitution.md`](engine/construction-and-reconstitution.md)
- [`engine/immutable-content-and-transactional-construction.md`](engine/immutable-content-and-transactional-construction.md)
  — shared vocabulary.
- [`engine/instance-lifetime-provenance-and-persistence.md`](engine/instance-lifetime-provenance-and-persistence.md)
- [`engine/relationship-endpoints-and-transitions.md`](engine/relationship-endpoints-and-transitions.md)
  — completed admission/transfer receipts; capture terminal operations and
  motion ownership, accepted revival rearm, effective pilot licences and
  retained item-exit context.
- [`engine/room-transition-loading.md`](engine/room-transition-loading.md)
- [`engine/readiness-driven-room-transitions.md`](engine/readiness-driven-room-transitions.md)
  — readiness for the selected dependencies, retained answers and visual transitions.
- [`engine/asset-preparation-and-residency.md`](engine/asset-preparation-and-residency.md)
  — current replacement review: selected rigs, multi-room parallax, readiness
  identity and retirement of derived part answers.
- [`engine/open-world-runtime-and-residency.md`](engine/open-world-runtime-and-residency.md)
  — live and dormant ownership, the world-object review, and transfer of local
  return time at room retirement.
- [`engine/binding-resolution-boundary.md`](engine/binding-resolution-boundary.md)
  — residual binding defects.

### Engine: actors, items and control

- [`engine/composable-actor-resources.md`](engine/composable-actor-resources.md)
- [`engine/actor-effects-and-modifier-composition.md`](engine/actor-effects-and-modifier-composition.md)
  — implemented application slices, situational capability withdrawal and
  remaining shared ownership work.
- [`engine/character-authoring-package.md`](engine/character-authoring-package.md)
- [`engine/item-custody-and-accounting.md`](engine/item-custody-and-accounting.md)
  — occurrence, custody and entitlement; completed shop and native object
  consumption transactions with their remaining scope limits.
- [`engine/item-recipes-and-live-continuity.md`](engine/item-recipes-and-live-continuity.md)
  — completed native recipes and capture without motion-driven dormant work;
  the remaining creator-sequence handoff at reconstruction.
- [`engine/participant-action-system.md`](engine/participant-action-system.md)
- [`engine/interaction-opportunities-and-activation.md`](engine/interaction-opportunities-and-activation.md)
  — domain-owned opportunities, prompt projections and accepted gesture consumption.
- [`engine/control-authority-and-ai-policy.md`](engine/control-authority-and-ai-policy.md)
  — current mount/possession review: scoped replay maintenance, native rider
  grants and preserved control, transfer and launch receipts.
- [`engine/capability-progression-and-world-gating.md`](engine/capability-progression-and-world-gating.md)

### Engine: combat, movement and world

- [`engine/combat-model.md`](engine/combat-model.md)
  — current outcome/lifetime review: authored zero, per-hit reaction,
  projectile landing and capability withdrawal.
- [`engine/body-action-execution.md`](engine/body-action-execution.md) —
  current action permission, coherent execution time and optional floor
  recovery episodes; shared Ambition/Smash corrections.
- [`engine/ledge-interaction.md`](engine/ledge-interaction.md) —
  data-driven ledge grabs, repeated-grab penalties and recovery (built; the
  values are open).
- [`engine/combat-reception-and-injury.md`](engine/combat-reception-and-injury.md) —
  completed native reaction/credit slices, remaining per-hit finalization,
  and the distinct struck surface and health recipient in GNU's limb injury.
- [`engine/expressive-move-capabilities.md`](engine/expressive-move-capabilities.md)
- [`engine/mortality-and-death-styles.md`](engine/mortality-and-death-styles.md) —
  built: authored `mortality` and `death` trees (`When`, `First`,
  `Pick`) over hit tags replace the three mortality switches.
- [`engine/performer-up-b-the-wire.md`](engine/performer-up-b-the-wire.md) —
  built; feel is open.
- [`engine/unified-movement-kernel.md`](engine/unified-movement-kernel.md)
  — shared body motion and capture's missing held-step authority, with explicit
  buffer and involuntary-launch policy.
- [`engine/the-art-says-where-a-body-stands.md`](engine/the-art-says-where-a-body-stands.md)
  The debts of the GNU-ton giant (2026-10-11) and the design that pays
  them: a sheet says each place on its body. Standing surfaces are built.
- [`engine/slopes-feet-ride-surfaces.md`](engine/slopes-feet-ride-surfaces.md)
  Fixed slopes and moving lines are built. SUP1 retains the changing shape
  and its motion interval; see the dated delivery status. ECP owns the new
  profile, static join, continuous navigation and shared grounding work.
- [`engine/environmental-collision-profiles.md`](engine/environmental-collision-profiles.md)
  ECP track and current ramp audit: actual Hobford source geometry, native
  supported-path and navigation handoffs, mixed-room flat performance controls,
  then prepared rectangular/ECB/paired-support profiles and admitted poses.
  The reported snag and new native acceptance remain open.
- [`engine/curved-surfaces-and-local-gravity.md`](engine/curved-surfaces-and-local-gravity.md)
  Tentative decision aid: grounded appearance, compiled curves, finite-body
  paths, continuous local-frame walking and an optional static planet.
  No new queue selection; attraction, adhesion and posture stay distinct.
- [`engine/portal-parts-similarity-and-chirality.md`](engine/portal-parts-similarity-and-chirality.md)
  Portal delivery owner: exact material, admitted topology/motion, conservative
  query preparation and per-observer presentation; bounded P1–P6 work.
- [`engine/portal-implementation-review.md`](engine/portal-implementation-review.md)
  Current source review: preserve landed portal work; complete motion attempt,
  rate/history, material response, held lifetime and presented-chart handoffs.
- [`engine/scale-relative-gameplay.md`](engine/scale-relative-gameplay.md)
  Same ordinary motion/action timing at different material scales; canonical
  body units, resolved world frames, contacts and relation consumers.
- [`engine/portal-pair-identity-and-aperture.md`](engine/portal-pair-identity-and-aperture.md)
  Directed occurrence, per-connection map law, atomic edits and scoped leases.
- [`engine/portals-are-moving-frames.md`](engine/portals-are-moving-frames.md)
  Accepted event-time motion, contact kinematics and retained trajectories.
- [`engine/portals-a-body-in-two-places.md`](engine/portals-a-body-in-two-places.md)
  Canonical material and distinct motion, reach, visibility and art domains.
- [`engine/portals-one-transit-for-every-mover.md`](engine/portals-one-transit-for-every-mover.md)
  Complete observer charts, ordered handoff, demand and ready capture sources.
- [`engine/door-locks.md`](engine/door-locks.md) — door locks with a default look.
- [`engine/dark-rooms-and-tunnels.md`](engine/dark-rooms-and-tunnels.md) — dark rooms and tunnels (built).
- [`engine/collision-and-ccd.md`](engine/collision-and-ccd.md)
- [`engine/kinematic-world-objects.md`](engine/kinematic-world-objects.md)
- [`engine/platformer-navigation-and-reachability.md`](engine/platformer-navigation-and-reachability.md)
- [`engine/scripted-travel-and-navigation-execution.md`](engine/scripted-travel-and-navigation-execution.md)
  — scripted walk lifetime, admitted route execution, shared Visit ownership
  and native story results; preserves flat walking and preparation reuse.
- [`engine/autonomous-character-travel.md`](engine/autonomous-character-travel.md)
  — a character's journey over rooms: one occurrence, real crossings, a
  dormant walk while no room of it is live; Alice and Bob in the opening.
- [`engine/cross-room-travel-and-custody.md`](engine/cross-room-travel-and-custody.md)
  — native carried groups, current route/arrival admission, dormant
  disposition and the accepted room-history cut for autonomous travel.
- [`engine/behavioral-fidelity-and-approximate-navigation.md`](engine/behavioral-fidelity-and-approximate-navigation.md)
- [`engine/world-geometry-and-spatial-semantics.md`](engine/world-geometry-and-spatial-semantics.md)
  — exact occupied material, navigation coverage and replay publication;
  broad surface/zone unification remains deferred.
- [`engine/reusable-authored-world-composition.md`](engine/reusable-authored-world-composition.md)
  — built local construction and mechanisms, placement/reuse follow-up,
  and explicit door clearance before new solid publication.
- [`engine/falling-sand.md`](engine/falling-sand.md) — removed; not a work item.
- [`engine/relativity.md`](engine/relativity.md)
- [`engine/frame-awareness.md`](engine/frame-awareness.md) — maintainer
  manifesto.
- [`engine/body-anchor-bindings.md`](engine/body-anchor-bindings.md)
  — align independently mapped body points; retain domain relation policies.
- [`engine/slower-light.md`](engine/slower-light.md) — deferred 3D direction.

### Engine: AI, perception and dialogue

- [`engine/fighter-brain.md`](engine/fighter-brain.md)
- [`engine/fighter-tactical-intent.md`](engine/fighter-tactical-intent.md) — paused tactical-intent experiment; do not substitute for production BRAIN work.
- [`engine/bounded-perception-and-attention.md`](engine/bounded-perception-and-attention.md)
- [`engine/world-facts-observations-and-memory.md`](engine/world-facts-observations-and-memory.md)
- [`engine/agentic-character-runtime.md`](engine/agentic-character-runtime.md)
- [`engine/radiant-npc-planning.md`](engine/radiant-npc-planning.md) — selected HTN/utility comparison, authored NPC schedules, smart objects and offscreen persistence.
- [`engine/story-sequences.md`](engine/story-sequences.md) — authored scenes: roles, waits, skips and results.
- [`engine/dialogue-continuity.md`](engine/dialogue-continuity.md)
- [`engine/authored-gameplay-logic-and-orchestration.md`](engine/authored-gameplay-logic-and-orchestration.md)
- [`engine/boss-system.md`](engine/boss-system.md) — actor-local boss behavior.
- [`engine/boss-character-unification.md`](engine/boss-character-unification.md) — one character body path, optional boss attributes, and multi-character encounters; agent handoff.
- [`engine/boss-design.md`](engine/boss-design.md) — boss fight quality.
- [`engine/procedural-dialogue-mumblespeak.md`](engine/procedural-dialogue-mumblespeak.md)
  — speech-like dialogue sounds without recorded lines; deferred.

### Engine: presentation, UI and multiplayer

- [`engine/note-highway.md`](engine/note-highway.md) —
  a generic 3D rhythm track for Bevy, for a standalone rhythm game, the final boss fight and a tavern minigame.
- [`engine/minigame-activities.md`](engine/minigame-activities.md) —
  minigames that players enter from the world or a launcher route: seats,
  per-seat input and glyph prompts, one presentation for each viewer, open
  hands and the peek on a shared screen, the table as rollback state, and
  the pieces to extract. Poker is the first customer. Direction set
  2026-12-17.
- [`engine/music-programs-and-playback.md`](engine/music-programs-and-playback.md)
  — scoped musical goals, owned playback groups, prepared timing, and strict
  intro/loop/ending/layer recipes; completed MUS1–MUS4 and bounded follow-through.
- [`engine/music-gameplay-review.md`](engine/music-gameplay-review.md)
  — dialogue and retry source lifetime, missed transition deadlines, authored
  boss form and retained rings, and script selection of prepared music states.
- [`engine/render-animation-and-vfx.md`](engine/render-animation-and-vfx.md) —
  presentation ownership and body-owned drawables.
- [`engine/scene-color-refraction.md`](engine/scene-color-refraction.md) —
  ordered scene-color sources, silhouette-masked refraction, and the Eve pilot.
- [`engine/actor-power-presentation.md`](engine/actor-power-presentation.md) — how an actor's power is drawn: the Mallory pilot.
- [`engine/ignition-presentation.md`](engine/ignition-presentation.md) — ignition presentation (built).
- [`engine/optical-camouflage.md`](engine/optical-camouflage.md) —
  Eve's toggleable prismatic transparency and concealment presentation.
- [`engine/eve-combat-presentation.md`](engine/eve-combat-presentation.md) —
  prismatic combat art, native trails, contact effects and concealment integration.
- [`engine/procedural-fracture-and-breakable-props.md`](engine/procedural-fracture-and-breakable-props.md)
  — pilot for breakable props, shared debris motion, and optional rewards.
- [`engine/breakable-feel-and-severing.md`](engine/breakable-feel-and-severing.md)
  — open follow-up for textured subdivision, severable vegetation and signs,
  material response, and measured debris polish.
- [`engine/contact-driven-hit-presentation.md`](engine/contact-driven-hit-presentation.md)
  — impact placement and recoil from accepted contacts.
- [`engine/directional-anatomy-and-chirality.md`](engine/directional-anatomy-and-chirality.md)
  — part identity across facing changes and view-specific occlusion.
- [`engine/presentation-order-and-25d-rendering.md`](engine/presentation-order-and-25d-rendering.md)
  Cart interior slots and whole-appearance order; shared samples with
  optional Bevy 3D cards/meshes beside current 2D views.
- [`engine/sprite-renderer.md`](engine/sprite-renderer.md) — renderer contract and
  [remaining sprite work](../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#remaining-work).
- [`engine/external-art-library-migration.md`](engine/external-art-library-migration.md)
  — shared content libraries and explicit game selection.
- [`engine/character-texel-density.md`](engine/character-texel-density.md) —
  sheet pixels per world unit; the cast rollout is on hold.
- [`engine/runtime-rigged-sprite-animation.md`](engine/runtime-rigged-sprite-animation.md)
  — rigged sprites, compiled visual relations and staged image invalidation.
- [`engine/runtime-equipment-and-character-composition.md`](engine/runtime-equipment-and-character-composition.md)
  — interchangeable held/worn art, fit, pose/contact, coverage, storage and
  shared 2D/2.5D appearance (proposed).
- [`engine/mary-o-part-realization.md`](engine/mary-o-part-realization.md) —
  Mary-O drawn entirely from parts: gaps, validation, interpolation, phases.
- [`engine/part-first-publication.md`](engine/part-first-publication.md) — characters are published as parts (built).
- [`engine/semantic-part-rendering-and-ragdolls.md`](engine/semantic-part-rendering-and-ragdolls.md)
  — body parts drawn without a mandatory whole-body composite; 2D ragdolls.
- [`engine/svg-component-character-migration.md`](engine/svg-component-character-migration.md)
- [`engine/ui-localization-and-accessibility.md`](engine/ui-localization-and-accessibility.md)
- [`engine/shell-vanity-sequence.md`](engine/shell-vanity-sequence.md) —
  title launcher fade-in (VC5).
- [`engine/multiplayer-and-multiview.md`](engine/multiplayer-and-multiview.md)
- [`engine/local-coop-integration.md`](engine/local-coop-integration.md) —
  adaptive two-player input/body/view integration, diagnostics and acceptance.

### Engine: authoring, tools, build and performance

- [`engine/authoring-and-tools.md`](engine/authoring-and-tools.md)
- [`engine/authoring-tool-survey.md`](engine/authoring-tool-survey.md)
  — what each authoring tool inspects, edits and publishes (surveyed 2026-12-15).
- [`engine/ldtk-authoring-and-world-tools.md`](engine/ldtk-authoring-and-world-tools.md)
- [Room inspection and relocation](engine/room-inspection-and-relocation.md) — room dependencies, move preparation and route checks.
- [`engine/in-game-room-editing.md`](engine/in-game-room-editing.md) — edit layout and scenery with Shift+F11.
- [`engine/level-authoring-loop.md`](engine/level-authoring-loop.md)
  — inspecting and editing rooms, props and dressing for people and agents: room model, dress page, `room edit`, generator overrides, design study, running-game room jump (done 2026-12-18).
- [`engine/inspection-diagnostics-and-workbench.md`](engine/inspection-diagnostics-and-workbench.md)
- [`engine/geometry-observability-and-f1.md`](engine/geometry-observability-and-f1.md) — Godot-class F1 geometry coverage from domain-owned effective collision, hit/hurt, interaction, portal and navigation observations.
- [`engine/art-inspector-and-character-coverage.md`](engine/art-inspector-and-character-coverage.md)
  — character identity, art families and animation coverage without a game build.
- [`engine/asset-library-editor-and-delivery.md`](engine/asset-library-editor-and-delivery.md)
  — authored assets, immutable publication, inspector evolution, cleanup and content updates.
- [`engine/asset-library-implementation-review.md`](engine/asset-library-implementation-review.md) — asset selection, publication and inspector findings.
- [`engine/asset-authoring-and-prepared-media.md`](engine/asset-authoring-and-prepared-media.md)
  — editable sprite sources, explicit motion units, producer-owned music
  playback facts, and SFX layer preparation; links the selected script-context
  and map-candidate packets (planned 2026-11-21).
- [`engine/sprite-generation-and-iteration.md`](engine/sprite-generation-and-iteration.md)
  — selected motion before preparation, shared family geometry, semantic
  preservation through part optimization, frame reuse, preview/input evidence
  and incremental atlas publication; focused source review and bounded probes.
- [`engine/sprite-bundle-publication.md`](engine/sprite-bundle-publication.md) — sprite publication design and remaining work.
- [`engine/tooling-layout-and-editor-consolidation.md`](engine/tooling-layout-and-editor-consolidation.md) — developer tool ownership and layout.
- [`engine/headless-verification.md`](engine/headless-verification.md)
- [`engine/prevalidated-content-artifacts.md`](engine/prevalidated-content-artifacts.md)
  — content validated ahead of time for fast admission; deferred.
- [`engine/performance-and-iteration.md`](engine/performance-and-iteration.md)
- [`engine/compiler-boundaries-and-build-products.md`](engine/compiler-boundaries-and-build-products.md)
  — typed adapters with shared implementations, executable dependency selection,
  and bounded compile-time and binary-size experiments.
- [`engine/execution-specialization-and-work-selection.md`](engine/execution-specialization-and-work-selection.md)
  — full/reference semantics with fast gameplay paths; prepare fixed relations
  and select active query, visual, behavior and navigation work.
- [`engine/data-structure-kernels.md`](engine/data-structure-kernels.md)
  — interchangeable bounds-query and unique-lookup operations, with independent
  measurements of preparation, queries and consumption.
- [`engine/runtime-frame-history.md`](engine/runtime-frame-history.md)
- [`engine/android-smash-startup-assets.md`](engine/android-smash-startup-assets.md) — image demand at Android Smash startup, with its [profiling handoff](engine/android-smash-startup-handoff-2026-11-08.md).
- [`engine/project-build-and-distribution.md`](engine/project-build-and-distribution.md)
- [`engine/godot-class-2d-capability.md`](engine/godot-class-2d-capability.md) —
  capability and expressiveness census.

## Mechanical checks

`scripts/checks/check_planning_docs_survive.py` checks that named control-plane
documents exist and retain their required headings and body content. It does
not require a minimum number of lines or open tasks. Its
`LIVE_CONTROL_PLANE` table names the protected documents.

For the full list of checks on this tree, run `./run_tests.sh --maintenance` and
read the job names. The lane prints what it does not run; `pytest scripts/tests`
is not part of it. Three classes of check are easy to forget:

- a gate sentence that names a campaign that `queue.md` marks finished;
- a number copied away from its source;
- a link to a heading. A heading rename breaks it, and only
  `scripts/checks/check_planning_anchors_resolve.py` sees that.

Sentence-continuation and adjacent-heading checks are optional prose audits,
not mandatory gates. Run the checker directly, or enable both pytest corpus
checks when reviewing substantial Markdown edits:

```sh
python3 scripts/checks/check_severed_sentences.py
AMBITION_PLANNING_PROSE_LINT=1 python3 -m pytest -q \
  scripts/tests/test_planning_markdown_structure.py \
  scripts/tests/test_no_severed_sentences.py
```

## Authority order

Keep observations and decisions separate.

- **What the software does now:** source and executed behavior take precedence
  over a plan. A source inspection is not an executed acceptance test. Record a
  contradiction; do not edit the observation to fit the design.
- **What the software must do:** explicit maintainer rulings constrain design.
  The focused owner document records the current engineering decision and its
  reasons; the pages in `queues/` select work under that decision. An implementation can
  violate a ruling but does not overrule it. An architectural recommendation is
  not a maintainer ruling.

Each document records which document it supersedes. A crate name, an older
campaign, an author or repeated commentary is not evidence of responsibility or
correctness.

## Direct maintainer observations

There is no permanent maintainer-observation log. When Jon reports something,
triage it immediately:

- reproducible engineering defect → the page in `queues/` that owns it, plus the owner plan if design is
  necessary;
- product or design choice → `awaiting-maintainer-decision.md`;
- explicit ruling → `maintainer-decisions.md`;
- durable product intent → the owner game or system document;
- fixed, superseded or not reproducible → do not keep it as live planning. Git
  history keeps the report.

## Queue contract

The pages in `queues/` contain only executable work. Their own rules are in
[`queues/README.md`](queues/README.md).

- `P0/P1/P2/P3` are priority bands, not permanent identifiers.
- A row names the current failure, the owner, the next action and the
  acceptance.
- Deep reasoning goes in the focused plan. The queue links to it.
- When a row closes, keep a short receipt only if another open row depends on
  that fact. Otherwise, remove the row in the same change.
- A finding that is only a human measurement or a maintainer choice does not
  occupy an engineering slot.
- Re-measure a row before you implement it. A queue row is a claim about a
  changing tree.
- When a row converges, rewrite it around its result. Do not append to it.

Keep the queue short enough to read in one sitting.

## Decision contract

`awaiting-maintainer-decision.md` contains only questions that current source,
existing rulings or normal engineering judgment cannot answer. Each entry has a
stable label, the exact question, enough context to choose, the owner plan, and
what changes for each different answer.

When a question is answered, move the ruling into `maintainer-decisions.md` and
delete the question. `maintainer-decisions.md` is compact: decision, date,
confidence, and only the consequence necessary to apply it.

## Focused owner documents

A healthy focused plan reads like an owner contract:

```text
scope
current authority
current topology / measurements when needed
executable work
acceptance
forbidden regressions
```

It does not contain the chronology of failed attempts. When an investigation
converges, rewrite the page around the result.

## Campaigns

A campaign document is a temporary execution scaffold. When a campaign closes:

- move durable design to the owner document;
- move open work to the queue or an inventory;
- delete the campaign file, and fix its inbound links.

## Verification receipts

A status document can carry a dated `Verified against <sha>` line when a pass
has re-read it against the tree. Keep only the most recent one. The receipt dates
the check, not the text. It does not replace running the instrument that owns a
count.

## Planning hygiene

Before you add prose, find out if the fact already has an owner. Prefer:

- one semantic helper to repeated identifier spellings;
- one current measurement and its command to a timeline of old numbers;
- one explicit prohibition to the story of each failed design;
- Git history to an archive section in a live page.
