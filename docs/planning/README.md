# `docs/planning` — live planning control plane

See the [December 30 non-Smash handoff](non-smash-handoff.md) for the last checks and open work.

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
- [`queue.md`](queue.md) — empty; its old rows are in Git. It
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
  consolidation census, plan and metrics.
- [`architecture-warts/README.md`](architecture-warts/README.md) — local
  semantic defects to re-measure.
- [`triage/README.md`](triage/README.md) — diagnosed findings that are not
  scheduled.
- [`demos/README.md`](demos/README.md) — secondary games, the Smash inventory
  and moveset reviews.

### Other root documents

- [`remaining-items-and-review-from-untracked-todo.md`](remaining-items-and-review-from-untracked-todo.md)
  — what is left of Jon's private list, and the defects that its review found.
- [`review-coverage.md`](review-coverage.md) — which code no reviewer has opened.
- [`silksong-playthrough-observations.md`](silksong-playthrough-observations.md)
  — notes from a Silksong playthrough, as proposals for Ambition.
- [`engine_rename_campaign.md`](engine_rename_campaign.md) — engine
  restructuring candidates and their triggers.
- [`moveset-inspector.md`](moveset-inspector.md) — combat inspection and the
  moveset observatory.
- [`test-suite-rationalization.md`](test-suite-rationalization.md) — current owner of the test-suite reduction.
- [`test-consolidation-worklist.md`](test-consolidation-worklist.md) — the tests inside the crates to delete or join, by crate.
- [`contextual-input-and-island-pause-2026-11-24.md`](contextual-input-and-island-pause-2026-11-24.md) — the contextual binding contract (what each control means per context) and island pause.
- [`ambition-hazard-placement-campaign.md`](ambition-hazard-placement-campaign.md) — where the authored hazard art goes, room by room: a placement brief for content authoring.
- [`treant-uproot-ground-strikes.md`](treant-uproot-ground-strikes.md) — authored flat-floor prototype and the remaining native ground-targeting contract.

### Game (`game/`)

- [Act Zero production plan](game/act-zero.md) — opening route, story branches, travel fixes, art, combat and acceptance through Halfway Siding.
- [From story to playable systems](game/story-to-play.md) — start with a ride, a report, a change of control and [rain on a picture](engine/weather-on-pictures.md).
- [Story mechanics](game/story-mechanics.md) — mechanics the story needs after the opening, the engine gap for each, and the build order.
- [Act Zero continuity](game/act-zero-continuity.md) — checks of the opening across choices and room changes.
- [`game/level-1.md`](game/level-1.md) — Hobford and the opening rooms: the current build.
- [`game/hobford-polish.md`](game/hobford-polish.md) — Hobford: polish passes, routes and residents.
- [The salt mine trip](game/salt-mine-trip.md) — a party that travels with the player and costs them no time; the slug; who can double jump.
- [Alice and Garrett at the desk](game/alice-and-garrett-at-the-desk.md) — seats in place of poses, who looks at whom in a talk of three, Alice's chair rows and her pole.
- [Jon's playtest notes of 2026-12-29](playtest-2026-12-29.md) — open notes and their owner pages.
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
  [business](game/business-dimension.md), [Dr. Tad Small](game/tad-small.md), [central hub](game/administration-dimension.md),
  [noodle](game/noodle-dimension.md) and
  [unfinished](game/unfinished-dimension.md),
  [springtime](game/springtime.md).
- [`game/elemental-mine.md`](game/elemental-mine.md) — the Elemental Mine and Mother Lode.
- [Fantasy dimension expansion](game/fantasy-expansion.md) — new routes,
  settlements and dungeons beyond the Old Watch.
- [`game/computational-dimension-design-lab.md`](game/computational-dimension-design-lab.md)
  — offline research prototype; dimension and topology proposals remain unapproved.
- [`game/jem-and-dill-co-op.md`](game/jem-and-dill-co-op.md) — the second and third player are Jem and Dill, and people call them by name.
- [`game/guards-and-jail.md`](game/guards-and-jail.md) — a crime, a guard who stops you, and a short time in a cell.
- [`game/map-of-dimensions.md`](game/map-of-dimensions.md) — one card for each dimension; History as a special place; each gate and where it is listed.
- [`game/triangle-gates-and-the-museum-gate.md`](game/triangle-gates-and-the-museum-gate.md) — the Dinosaur gates, the restricted gallery and The Ascent of Sprite.
- [`game/gate-network.md`](game/gate-network.md) — gate-network design and integration questions.
- [`game/systemic-progression.md`](game/systemic-progression.md) —
  capability-first progression.
- [`game/reactive-characters-and-dialogue.md`](game/reactive-characters-and-dialogue.md)
- [`game/seamless-railway.md`](game/seamless-railway.md) — the Western belt as one
  long stage, and a train that is a room of its own.
- [`game/rescaling-campaign.md`](game/rescaling-campaign.md) — one metric scale for
  people, doors and furniture; Scout does not change.
- [`game/look-and-feel-list.md`](game/look-and-feel-list.md) — what looks or feels weak in the game, to polish.
- [`game/railway-car-insides.md`](game/railway-car-insides.md) — a car is entered by its door, and a drop from its roof falls in front.
- [`game/trains-that-feel-right.md`](game/trains-that-feel-right.md) — a rider keeps
  the train's motion, and the engine leads.
- [`engine/map-drawings.md`](engine/map-drawings.md) — an abstract drawing of each room on the map page.
- [`engine/belt-frame-cost.md`](engine/belt-frame-cost.md) — make the railway room cheap.
- [`engine/rain-and-thunderstorms.md`](engine/rain-and-thunderstorms.md) — rain that lands on
  roofs and streets, and storms with lightning.
- [`game/property-and-witnesses.md`](game/property-and-witnesses.md)
  — character reactions to world state.
- [`game/inhabited-world-dialogue-pass.md`](game/inhabited-world-dialogue-pass.md) —
  inhabited-world dialogue and presentation follow-up.
- [`game/level-zero-report.md`](game/level-zero-report.md) — the opening
  (Act 0) build and playtest report: what passes, what is not tested.
- [`game/art-dimension.md`](game/art-dimension.md) — visual language and art-direction requirements.
- [`game/art-country.md`](game/art-country.md) — the towns of the Art dimension and the roads between them.
- [`game/character-combat-quality.md`](game/character-combat-quality.md) —
  NPC combat coverage, readable attacks, per-strike depiction and bounded
  content batches; owns NPC-KIT-1/2.
- [`game/enemy-patterns.md`](game/enemy-patterns.md) — reusable enemy behavior and authored encounter design.
- [`game/conscripts-dig-out.md`](game/conscripts-dig-out.md) — the Risen Conscript comes back out of the ground.
- [`game/goblin-combat-progression.md`](game/goblin-combat-progression.md) — enemy capabilities, fighter move selection and encounter validation.
- [`game/goblin-movement-attacks.md`](game/goblin-movement-attacks.md) — movement attack candidates and authored contact clocks.
- [`game/kobold-settlement.md`](game/kobold-settlement.md) — kobolds as a Fantasy-dimension population: proposed settlement direction.
- [`game/hylberts-hotel.md`](game/hylberts-hotel.md) — agent entry point and product acceptance for the addressable infinite hotel.
- [`game/voyage-of-the-beagle.md`](game/voyage-of-the-beagle.md) — the Beagle quest, and the polish of Pirates and Ninjas.
- [`game/history-dimension.md`](game/history-dimension.md) — History dimension world concept.
- [`game/history-dimension-long-range-roadmap.md`](game/history-dimension-long-range-roadmap.md) — longer-term History work, not an execution queue.
- [`game/history-atlas-report.md`](game/history-atlas-report.md) — dated History coverage and worldbuilding inventory.
- [`game/world-composition.md`](game/world-composition.md) — game-specific world structure and composition.
- [`game/world-layers-and-travel.md`](game/world-layers-and-travel.md) — route, layering, and travel semantics.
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
- [`game/castle-godwin-walls-and-way-out.md`](game/castle-godwin-walls-and-way-out.md) —
  walls behind the posters of Castle Godwin, and Morinu opens the way out.
- [`game/wolfenstein-fight-and-aura.md`](game/wolfenstein-fight-and-aura.md) —
  handoff: the Inugami chase, Wolfenstein's phase, and the shared body aura.
- [`game/monty-car-boss.md`](game/monty-car-boss.md) — Monty Hall prize encounter, A NEW CAR.
- [`game/monty-show-exhibition.md`](game/monty-show-exhibition.md) — the Monty show staged in Rhai: composed scenes, set pieces, live presence.
- [`game/boss-cinematics-gnu2-and-motion.md`](game/boss-cinematics-gnu2-and-motion.md) — roster-wide cinematic intros, real GNU2 portal finale and measured GNU mount/part-motion repair.
- [`game/chargen-species-knobs-and-2d-overlays.md`](game/chargen-species-knobs-and-2d-overlays.md) — species parameters and per-view overlay art.
- [`game/painted-windows.md`](game/painted-windows.md) — rooms whose windows are pictures, and how to open one.
- [`game/chargen-cartoon-look.md`](game/chargen-cartoon-look.md) — the small cartoon drawing layer, and how residents move to it.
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
- [`engine/mallory-probability-techniques.md`](engine/mallory-probability-techniques.md) — Mallory's
  platform-fighting kit and the plan for its probability
  techniques.

### Engine: architecture








- [`engine/remaining-gameplay-and-authoring-work.md`](engine/remaining-gameplay-and-authoring-work.md)
  — reconciliation of the delivered audits and chargen work, missing gameplay
  contracts, remaining pose work, and links to unfinished work at its owners.







- [`engine/architecture-review-2026-12-27.md`](engine/architecture-review-2026-12-27.md)
  — composability, the SDK, what scripts cannot do and what is missing against
  Godot and Unity, tested against the source, in four lanes. Its build plans:
  - [`engine/defaults-and-overrides.md`](engine/defaults-and-overrides.md) — a number, a row, a script or a part: how a game changes a default.
  - [`engine/public-entry-point.md`](engine/public-entry-point.md) — keys, sound, doors, neutral art, packages and a starter for another game.
  - [`engine/painted-tiles.md`](engine/painted-tiles.md) — draw the tiles that LDtk paints.
  - [`engine/own-movement-kernel.md`](engine/own-movement-kernel.md) — a movement kernel that a game writes.
  - [`engine/script-ports.md`](engine/script-ports.md) — what a script can call: a verdict and a design for each engine port.
  - [`engine/game-rules-in-scripts.md`](engine/game-rules-in-scripts.md) — lives, timers, tables, events, modifiers and commands with no Rust.
  - [`engine/declared-panels-and-looks.md`](engine/declared-panels-and-looks.md) — theme, HUD, shops, lists and shader looks as rows.
  - [`engine/held-items-as-data.md`](engine/held-items-as-data.md) — built; an item with a script is left.
  - [`engine/object-templates.md`](engine/object-templates.md) — build a thing once, place it in many rooms.
- [`engine/architecture.md`](engine/architecture.md) — the owner page: converged
  shape, the rules workspace policies cite, decomposition doctrine, target
  authorities, standing decisions and the Engine 1.0 program map.





- [`engine/actor-monolith-decomposition.md`](engine/actor-monolith-decomposition.md)
  — carve rules and edge dispositions for the actor kernel.




- [`engine/capability-and-runtime-composition.md`](engine/capability-and-runtime-composition.md)
  — capability and plugin composition.
- [`engine/capability-linking-and-prepared-facets.md`](engine/capability-linking-and-prepared-facets.md)
  — typed domain linking, prepared facets, native service selection and the
  pure-contract/native-adapter dependency boundary (planned 2026-11-21).




- [`engine/public-sdk-1.0.md`](engine/public-sdk-1.0.md) — public SDK scope.
- [`engine/prepared-definition-field-census.md`](engine/prepared-definition-field-census.md)
  — A6 per-field reader census.









### Engine: the three highest-risk seams




- [`engine/authored-technique-admission.md`](engine/authored-technique-admission.md)

### Engine: fast iteration and extensions

- [`engine/addressed-behavior-inbox.md`](engine/addressed-behavior-inbox.md) —
  shared delivery, complete retirement fanout and the remaining signal/result contracts.







- [`engine/script-first-ambition-gameplay.md`](engine/script-first-ambition-gameplay.md)
  — the script-first capability frontier.



- [`engine/extension-model.md`](engine/extension-model.md) — the model and its
  tiers.
- [`engine/extension-state-and-execution.md`](engine/extension-state-and-execution.md)
  — state/execution, exact script bindings and returning durable-state adoption.
- [`engine/content-generation-and-reload.md`](engine/content-generation-and-reload.md)
  — generations, fallible source observation and development reload.
- [`engine/extension-domain-contracts.md`](engine/extension-domain-contracts.md)
  — native call/outcome contracts and validation before cost reduction.
- [`engine/fast-iteration-implementation.md`](engine/fast-iteration-implementation.md)
  — open packets and the acceptance fixtures FI1-FI10.


- [`engine/extension-iteration-evidence.md`](engine/extension-iteration-evidence.md)
  — measurement method, backend and scripting-language decisions.

### Engine: simulation, construction and lifetime

- [`engine/simulation-authority-and-determinism.md`](engine/simulation-authority-and-determinism.md)
  — current clock/replay review: one reaction budget, admitted input history,
  scoped recordings and sufficient native continuation after restore.
- [`engine/simulation-tick-rate-compatibility.md`](engine/simulation-tick-rate-compatibility.md)
  — audit and plan: a simulation rate other than 60 Hz (PLANNED).
- [`engine/netcode.md`](engine/netcode.md) — netcode and the rollback host.






- [`engine/hosted-prediction-contract.md`](engine/hosted-prediction-contract.md)
  — partly built native guest continuation, correction revisions, supported
  environment/assignment scope and world-commit permission (HP1–HP5).
- [`engine/construction-and-reconstitution.md`](engine/construction-and-reconstitution.md)



- [`engine/relationship-endpoints-and-transitions.md`](engine/relationship-endpoints-and-transitions.md)
  — completed admission/transfer receipts; capture terminal operations and
  motion ownership, accepted revival rearm, effective pilot licences and
  retained item-exit context.
- [`engine/room-transition-loading.md`](engine/room-transition-loading.md)


- [`engine/asset-preparation-and-residency.md`](engine/asset-preparation-and-residency.md)
- [`engine/shared-part-paint.md`](engine/shared-part-paint.md)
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



- [`engine/participant-action-system.md`](engine/participant-action-system.md)


- [`engine/control-authority-and-ai-policy.md`](engine/control-authority-and-ai-policy.md)
  — current mount/possession review: scoped replay maintenance, native rider
  grants and preserved control, transfer and launch receipts.


### Engine: combat, movement and world

- [`engine/combat-model.md`](engine/combat-model.md)
  — current outcome/lifetime review: authored zero, per-hit reaction,
  projectile landing and capability withdrawal.



- [`engine/what-a-broken-thing-leaves.md`](engine/what-a-broken-thing-leaves.md) — a broken prop leaves real pieces that can be broken too, by data: the packed suitcases first.
- [`engine/things-are-not-characters.md`](engine/things-are-not-characters.md) — a leek and a news board are props; interactable props, scenery and characters in the inspector, the engine and the style.
- [`engine/ways-to-start-a-system.md`](engine/ways-to-start-a-system.md) — one command for each system, for a dialogue row, a script and the Developer menu; bands first.
- [`engine/rain-on-sprites.md`](engine/rain-on-sprites.md) — in Ultra, rain breaks on the drawn shape of a body.
- [`engine/feet-that-fit-the-ground.md`](engine/feet-that-fit-the-ground.md) — the stride of each sheet, the limits of the legs, and residents who walk at a walk.
- [`engine/ledge-interaction.md`](engine/ledge-interaction.md) —
  data-driven ledge grabs, repeated-grab penalties and recovery (built; the
  values are open).



- [`engine/expressive-move-capabilities.md`](engine/expressive-move-capabilities.md)





- [`engine/unified-movement-kernel.md`](engine/unified-movement-kernel.md)
  — remaining work in the shared movement kernel: crawler transfer, contact
  rules, scale in the fighter rollout and the ledge reach report.
- [`engine/the-art-says-where-a-body-stands.md`](engine/the-art-says-where-a-body-stands.md)
  — a sheet says each place on a body. Standing surfaces are built; the seat,
  the room copies and the fight heights are open.




- [`engine/environmental-collision-profiles.md`](engine/environmental-collision-profiles.md)
  — open gates for ramps and body profiles, and the rules for a new profile.



- [`engine/curved-surfaces-and-local-gravity.md`](engine/curved-surfaces-and-local-gravity.md)
  — tentative: one curve recipe, continuous down, a round world.


- [`engine/portal-parts-similarity-and-chirality.md`](engine/portal-parts-similarity-and-chirality.md)
  — open portal work; how portals work is in `docs/systems/portals.md`.















- [`engine/door-locks.md`](engine/door-locks.md) — door locks with a default look.


- [`engine/kinematic-world-objects.md`](engine/kinematic-world-objects.md)
- [`engine/conveyor-belts.md`](engine/conveyor-belts.md) — belts that carry what stands on them.
- [`engine/platformer-navigation-and-reachability.md`](engine/platformer-navigation-and-reachability.md)
- [`engine/scripted-travel-and-navigation-execution.md`](engine/scripted-travel-and-navigation-execution.md)
  — scripted walk lifetime, admitted route execution, shared Visit ownership
  and native story results; preserves flat walking and preparation reuse.






- [`engine/behavioral-fidelity-and-approximate-navigation.md`](engine/behavioral-fidelity-and-approximate-navigation.md)



- [`engine/reusable-authored-world-composition.md`](engine/reusable-authored-world-composition.md)
  — built local construction and mechanisms, placement/reuse follow-up,
  and explicit door clearance before new solid publication.


- [`engine/frame-awareness.md`](engine/frame-awareness.md) — maintainer
  manifesto.
- [`engine/body-anchor-bindings.md`](engine/body-anchor-bindings.md)
  — align independently mapped body points; retain domain relation policies.
- [`engine/slower-light.md`](engine/slower-light.md) — deferred 3D direction.

### Engine: AI, perception and dialogue

- [`engine/fighter-brain.md`](engine/fighter-brain.md)

- [`engine/bounded-perception-and-attention.md`](engine/bounded-perception-and-attention.md)
- [`engine/world-facts-observations-and-memory.md`](engine/world-facts-observations-and-memory.md)
- [`engine/agentic-character-runtime.md`](engine/agentic-character-runtime.md)
- [`engine/radiant-npc-planning.md`](engine/radiant-npc-planning.md) — selected HTN/utility comparison, authored NPC schedules, smart objects and offscreen persistence.
- [`engine/resident-days-review.md`](engine/resident-days-review.md) — done: who has a day, and the parts that content uses little.
- [`engine/people-who-talk-look-at-each-other.md`](engine/people-who-talk-look-at-each-other.md) — who a body attends to while people talk: turning, standing still
  and the `talk` row, for each kind of talk. Not started.
- [`engine/sit-on-any-seat.md`](engine/sit-on-any-seat.md) — any body that can sit uses any seat, from the art and with no list. Open: more bodies that can sit.
- [`engine/story-sequences.md`](engine/story-sequences.md) — authored scenes: roles, waits, skips and results.

- [`engine/authored-gameplay-logic-and-orchestration.md`](engine/authored-gameplay-logic-and-orchestration.md)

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



- [`engine/particle-meanings.md`](engine/particle-meanings.md) — what each
  particle effect tells the player, and the senders that still choose a look.
- [`engine/render-animation-and-vfx.md`](engine/render-animation-and-vfx.md) —
  presentation ownership and body-owned drawables.
- [`engine/scene-color-refraction.md`](engine/scene-color-refraction.md) —
  ordered scene-color sources, silhouette-masked refraction, and the Eve pilot.
- [`engine/actor-power-presentation.md`](engine/actor-power-presentation.md) — how an actor's power is drawn: the Mallory pilot.

- [`engine/optical-camouflage.md`](engine/optical-camouflage.md) —
  Eve's toggleable prismatic transparency and concealment presentation.
- [`engine/eve-combat-presentation.md`](engine/eve-combat-presentation.md) —
  prismatic combat art, native trails, contact effects and concealment integration.





- [`engine/contact-driven-hit-presentation.md`](engine/contact-driven-hit-presentation.md)
  — impact placement and recoil from accepted contacts.
- [`engine/directional-anatomy-and-chirality.md`](engine/directional-anatomy-and-chirality.md)
  — part identity across facing changes and view-specific occlusion.
- [`engine/presentation-order-and-25d-rendering.md`](engine/presentation-order-and-25d-rendering.md)
  Cart interior slots and whole-appearance order; shared samples with
  optional Bevy 3D cards/meshes beside current 2D views.

- [Remaining sprite work](../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#remaining-work) in the renderer submodule.
- [`engine/character-texel-density.md`](engine/character-texel-density.md) —
  sheet pixels per world unit; the cast rollout is on hold.
- [`engine/runtime-rigged-sprite-animation.md`](engine/runtime-rigged-sprite-animation.md)
  — rigged sprites, compiled visual relations and staged image invalidation.
- [`engine/runtime-equipment-and-character-composition.md`](engine/runtime-equipment-and-character-composition.md)
  — interchangeable held/worn art, fit, pose/contact, coverage, storage and
  shared 2D/2.5D appearance (proposed).





- [`engine/svg-component-character-migration.md`](engine/svg-component-character-migration.md)
- [`engine/ui-localization-and-accessibility.md`](engine/ui-localization-and-accessibility.md)
- [`engine/shell-vanity-sequence.md`](engine/shell-vanity-sequence.md) —
  title launcher fade-in (VC5).
- [`engine/multiplayer-and-multiview.md`](engine/multiplayer-and-multiview.md)



### Engine: authoring, tools, build and performance

- [`engine/authoring-and-tools.md`](engine/authoring-and-tools.md)


- [`engine/ldtk-authoring-and-world-tools.md`](engine/ldtk-authoring-and-world-tools.md)
- [Room inspection and relocation](engine/room-inspection-and-relocation.md) — room dependencies, move preparation and route checks.
- [`engine/in-game-room-editing.md`](engine/in-game-room-editing.md) — edit layout and scenery with F11.
- [`engine/leading-the-player.md`](engine/leading-the-player.md) —
  a character you follow keeps your pace and waits for you.
- [`engine/camera-framing-in-the-game.md`](engine/camera-framing-in-the-game.md) — see and edit the camera zones with F11.


- [`engine/inspection-diagnostics-and-workbench.md`](engine/inspection-diagnostics-and-workbench.md)



- [`engine/asset-library-editor-and-delivery.md`](engine/asset-library-editor-and-delivery.md)
  — authored assets, immutable publication, inspector evolution, cleanup and content updates.












- [`engine/prevalidated-content-artifacts.md`](engine/prevalidated-content-artifacts.md)
  — content validated ahead of time for fast admission; deferred.
- [`engine/performance-and-iteration.md`](engine/performance-and-iteration.md)
- [`engine/rollback-composition-and-build-cost.md`](engine/rollback-composition-and-build-cost.md)
  — what a rebuild waits for, what single player pays for rollback, and the steps to make
  both cheaper; starts with a timing on a machine that can build.









- [`engine/runtime-frame-history.md`](engine/runtime-frame-history.md)
- [`engine/android-smash-startup-assets.md`](engine/android-smash-startup-assets.md) — image demand at Android Smash startup.
- [`engine/small-demos.md`](engine/small-demos.md) — a web build with only some places: Hylbert's Hotel, and Roo Badely.
- [`engine/web-demo-readiness.md`](engine/web-demo-readiness.md) — browser assets, audio, controls and dialogue recovery.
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

The adjacent-heading check is an optional prose audit, not a mandatory gate.
Enable it when reviewing substantial Markdown edits:

```sh
AMBITION_PLANNING_PROSE_LINT=1 python3 -m pytest -q \
  scripts/tests/test_planning_markdown_structure.py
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
