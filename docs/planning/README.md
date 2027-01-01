# `docs/planning`

**State:** live. This page is an index. Git keeps what is done: see [repository history](../recipes/repository-history.md).

| Question | Page |
|---|---|
| What do I do next? | [Work queues](queues/README.md), one page for each of five agents |
| Which design owns it? | A page under `engine/`, `game/` or `demos/`, listed below |
| What did Jon rule? | [Maintainer decisions](maintainer-decisions.md) |
| What does Jon have to answer? | [Open questions](awaiting-maintainer-decision.md) |
| Where does the game go? | [Vision](vision.md) |
| How do I choose when no page says? | [Decision principles](decision-principles.md) |
| What waits for a trigger? | [Tracks](tracks.md) |

Which page wins when two disagree: [ADR 0001](../adr/0001-source-of-truth-docs.md). An agent's plan is not a ruling.

## Where the open work is

The pages in [`queues/`](queues/README.md) select the work. No other page does.

| Agent | Queue |
|---|---|
| 1 | [Cities and the West](queues/cities-and-west.md) |
| 2 | [Countries and story places](queues/countries-and-story.md) |
| 3 | [Cast and combat](queues/cast-and-combat.md) |
| 4 | [Engine: pictures, sound and speed](queues/engine-pictures-and-speed.md) |
| 5 | [Engine: simulation, scripts and release](queues/engine-simulation-and-scripts.md) |

The in-game map editor has its own agent and no queue. Its page is [the room editor](engine/in-game-room-editing.md).

## Queue contract

- A row has one result, a check that this environment can do, and a link to its owner page.
- A playtest is never a gate, a check or a next action (Jon, 2026-12-22). A page can say "not playtested yet".
- When an item is done, delete its row. Put the durable fact in a page under `docs/systems`, `docs/sdk`, `docs/recipes` or an ADR.
- A row can be old. [Measure its claim again](../recipes/re-measuring-a-planning-claim.md) before you start.

## Form of a page

A page has a title, a **State** of one to three lines, the rules or the design, the words of Jon that direct it, and **Open** with
only real open items. It has no receipts, commit lists or diary. Delete a page when nothing in it is open and its rules are in the
system docs. Keep a heading that code or a policy cites. Link each page from here or from a sub-index.

## Index

### Sub-indexes and tests
- [demos/](demos/README.md) — the other games, and the pages about Smash.
- [consolidation/](consolidation/README.md) — one owner for each fact: the census and the plan.
- [triage/](triage/README.md) — faults with a known cause.
- [test-suite-rationalization](test-suite-rationalization.md) — which tests to keep, and the third pass.
- [test-consolidation-worklist](test-consolidation-worklist.md) — tests inside the crates to delete or join.

### Game: direction and story
- [vision](game/vision.md) — what Ambition is.
- [systemic-progression](game/systemic-progression.md) — progress by capability.
- [act-zero](game/act-zero.md) — the opening, from the workshop to Halfway Siding.
- [story-to-play](game/story-to-play.md) — from a story to systems that play.
- [story-mechanics](game/story-mechanics.md) — the SM numbers, their owners and words.
- [reactive-characters-and-dialogue](game/reactive-characters-and-dialogue.md) — residents who remember; generated dialogue, for later.
- [ability-loadout](game/ability-loadout.md) — the abilities in the grid, and their variants.
- [multiplayer](game/multiplayer.md) — what co-op is in Ambition.

### Game: places
- [world-composition](game/world-composition.md) — the shape of each region.
- [map-of-dimensions](game/map-of-dimensions.md) — one card for each dimension, and the map pages.
- [gate-network](game/gate-network.md) — gates, addresses and arches.
- [level-1](game/level-1.md) — Hobford: the map and the facts.
- [hobford-polish](game/hobford-polish.md) — Hobford: tone, residents and notes.
- [salt-mine-trip](game/salt-mine-trip.md) — travel with company, and the first dungeon.
- [leadensaddle](game/leadensaddle.md) — the Frontier: Dry Dock and Halfway Siding.
- [seamless-railway](game/seamless-railway.md) — the railway and its cars.
- [administration-dimension](game/administration-dimension.md) — Administration, the capital of the Gate Authority.
- [art-dimension](game/art-dimension.md) — the Art dimension and its museum.
- [art-country](game/art-country.md) — the towns and roads of the Art dimension.
- [automaton-dimension](game/automaton-dimension.md) — the Works and the Mind.
- [business-dimension](game/business-dimension.md) — Capital.
- [fantasy-expansion](game/fantasy-expansion.md) — the Fantasy country and the kobolds.
- [springtime](game/springtime.md) — the capital of the Evil dimension.
- [castle-godwin-walls-and-way-out](game/castle-godwin-walls-and-way-out.md) — the rooms of Castle Godwin.
- [noodle-dimension](game/noodle-dimension.md) — Brothlehem and the Pilgrims' Way.
- [noodly-temple](game/noodly-temple.md) — the level of keys and doors.
- [kitchen-arena](game/kitchen-arena.md) — the Kitchen Arena.
- [voyage-of-the-beagle](game/voyage-of-the-beagle.md) — the Beagle, and the ship of Badely.
- [hylberts-hotel](game/hylberts-hotel.md) — the infinite hotel.
- [tad-small](game/tad-small.md) — the laboratory of Dr. Tad Small.
- [unfinished-dimension](game/unfinished-dimension.md) — the site and Mara Town.
- [history-dimension](game/history-dimension.md) — History, a Development place.
- [guards-and-jail](game/guards-and-jail.md) — the law of each town.

### Game: look, sound and fights
- [art-and-ambiance](game/art-and-ambiance.md) — the rules for the art of a room.
- [silksong-notes](game/silksong-notes.md) — build rules for depth, wall edges and wall sounds.
- [look-and-feel-list](game/look-and-feel-list.md) — rules from Jon's reports of weak art.
- [doors](game/doors.md) — how a door looks and where it stands.
- [rescaling-campaign](game/rescaling-campaign.md) — the size of people, doors and furniture.
- [chargen-cartoon-look](game/chargen-cartoon-look.md) — the look of generated characters.
- [character-generations](game/character-generations.md) — old looks as skins, deferred.
- [quine](game/quine.md) — the house band of QED-TV.
- [character-combat-quality](game/character-combat-quality.md) — a good attack, and the cast that is left.
- [enemy-patterns](game/enemy-patterns.md) — notice, space, telegraph and attack.
- [combat-stances](game/combat-stances.md) — the stances in the grid.
- [robot-combat-feel](game/robot-combat-feel.md) — the blade of the robot.
- [smash-fighters-in-ambition](game/smash-fighters-in-ambition.md) — fighters under the rules of Ambition.
- [bosses](game/bosses.md) — the design of each boss.
- [final-boss](game/final-boss.md) — the last fight and its band.
- [monty-show-exhibition](game/monty-show-exhibition.md) — the stage show of Monty.
- [wolfenstein-fight-and-aura](game/wolfenstein-fight-and-aura.md) — the chase, and the shared aura.
- [gnu-ton-fight-debts](game/gnu-ton-fight-debts.md) — what is not elegant in the fight of GNU-ton.

### Engine: shape, SDK, tools and speed
- [architecture](engine/architecture.md) — the doctrine and the target authorities; policies cite it.
- [actor-monolith-decomposition](engine/actor-monolith-decomposition.md) — what leaves the actor kernel.
- [capability-and-runtime-composition](engine/capability-and-runtime-composition.md) — profiles, and the domains that the core still names.
- [capability-linking-and-prepared-facets](engine/capability-linking-and-prepared-facets.md) — typed links between domains.
- [public-sdk-1.0](engine/public-sdk-1.0.md) — the scope of the SDK.
- [public-entry-point](engine/public-entry-point.md) — the way in for another game.
- [small-demos](engine/small-demos.md) — two small games for the web.
- [extension-model](engine/extension-model.md) — the tiers of an extension.
- [extension-domain-contracts](engine/extension-domain-contracts.md) — native calls and their outcomes.
- [extension-state-and-execution](engine/extension-state-and-execution.md) — the state of a script.
- [extension-iteration-evidence](engine/extension-iteration-evidence.md) — how the script language and backend were chosen.
- [fast-iteration-implementation](engine/fast-iteration-implementation.md) — the fixtures FI1 to FI10.
- [script-first-ambition-gameplay](engine/script-first-ambition-gameplay.md) — what an author makes with a script.
- [script-ports](engine/script-ports.md) — what a script can call.
- [game-rules-in-scripts](engine/game-rules-in-scripts.md) — lives, timers and tables with no Rust.
- [object-templates](engine/object-templates.md) — build a thing once and place it often.
- [authored-technique-admission](engine/authored-technique-admission.md) — when a technique may start.
- [authored-gameplay-logic-and-orchestration](engine/authored-gameplay-logic-and-orchestration.md) — conditions, commands and rules.
- [authoring-and-tools](engine/authoring-and-tools.md) — tools for agents.
- [ldtk-authoring-and-world-tools](engine/ldtk-authoring-and-world-tools.md) — the map tools.
- [in-game-room-editing](engine/in-game-room-editing.md) — the room editor (F11).
- [inspection-diagnostics-and-workbench](engine/inspection-diagnostics-and-workbench.md) — inspection, and a workbench.
- [asset-library-editor-and-delivery](engine/asset-library-editor-and-delivery.md) — the asset library and its delivery.
- [asset-preparation-and-residency](engine/asset-preparation-and-residency.md) — loading, quality and memory of pictures.
- [content-generation-and-reload](engine/content-generation-and-reload.md) — content generations and reload.
- [project-build-and-distribution](engine/project-build-and-distribution.md) — builds and packages.
- [performance-and-iteration](engine/performance-and-iteration.md) — the rules of measurement.
- [runtime-frame-history](engine/runtime-frame-history.md) — the measured history of frame cost.
- [belt-frame-cost](engine/belt-frame-cost.md) — the cost of the railway room.
- [rollback-composition-and-build-cost](engine/rollback-composition-and-build-cost.md) — a build with no rollback.

### Engine: simulation, rooms, actors and movement
- [simulation-authority-and-determinism](engine/simulation-authority-and-determinism.md) — clocks, replay and order; policies cite it.
- [simulation-tick-rate-compatibility](engine/simulation-tick-rate-compatibility.md) — rates other than 60 Hz.
- [netcode](engine/netcode.md) — the rollback host and transport.
- [hosted-prediction-contract](engine/hosted-prediction-contract.md) — guest prediction, HP1 to HP5.
- [open-world-runtime-and-residency](engine/open-world-runtime-and-residency.md) — live and dormant rooms.
- [room-transition-loading](engine/room-transition-loading.md) — the first room, and loading at a door.
- [multiplayer-and-multiview](engine/multiplayer-and-multiview.md) — many views.
- [minigame-activities](engine/minigame-activities.md) — card tables, bands and seats.
- [world-facts-observations-and-memory](engine/world-facts-observations-and-memory.md) — facts, and who saw them.
- [space-travel](engine/space-travel.md) — flight to space and back.
- [map-drawings](engine/map-drawings.md) — the drawings on the map.
- [participant-action-system](engine/participant-action-system.md) — seats, devices and actions.
- [control-authority-and-ai-policy](engine/control-authority-and-ai-policy.md) — who controls a body.
- [relationship-endpoints-and-transitions](engine/relationship-endpoints-and-transitions.md) — mounts, grabs and possession.
- [addressed-behavior-inbox](engine/addressed-behavior-inbox.md) — delivery of signals.
- [character-authoring-package](engine/character-authoring-package.md) — the files of a character.
- [composable-actor-resources](engine/composable-actor-resources.md) — mana, limit and other meters.
- [actor-effects-and-modifier-composition](engine/actor-effects-and-modifier-composition.md) — holds and modifiers.
- [item-custody-and-accounting](engine/item-custody-and-accounting.md) — who has an item.
- [fighter-brain](engine/fighter-brain.md) — the brain of a fighter.
- [bounded-perception-and-attention](engine/bounded-perception-and-attention.md) — what a body notices, and its cost.
- [agentic-character-runtime](engine/agentic-character-runtime.md) — agentic characters, for later.
- [radiant-npc-planning](engine/radiant-npc-planning.md) — days and plans of residents.
- [story-sequences](engine/story-sequences.md) — authored scenes.
- [scripted-travel-and-navigation-execution](engine/scripted-travel-and-navigation-execution.md) — scripted walks.
- [things-are-not-characters](engine/things-are-not-characters.md) — props, scenery and characters.
- [combat-model](engine/combat-model.md) — the contract of a hit.
- [expressive-move-capabilities](engine/expressive-move-capabilities.md) — what a fighter's moves need.
- [boss-design](engine/boss-design.md) — the boss pipeline.
- [contact-driven-hit-presentation](engine/contact-driven-hit-presentation.md) — where a hit shows.
- [unified-movement-kernel](engine/unified-movement-kernel.md) — work left in the kernel.
- [ledge-interaction](engine/ledge-interaction.md) — ledges and the vault.
- [environmental-collision-profiles](engine/environmental-collision-profiles.md) — body profiles and ramps.
- [kinematic-world-objects](engine/kinematic-world-objects.md) — things that move and carry.
- [door-locks](engine/door-locks.md) — bars and key locks.
- [portal-parts-similarity-and-chirality](engine/portal-parts-similarity-and-chirality.md) — open work on portals.
- [curved-surfaces-and-local-gravity](engine/curved-surfaces-and-local-gravity.md) — round worlds, a decision aid.
- [platformer-navigation-and-reachability](engine/platformer-navigation-and-reachability.md) — paths and routes.
- [slower-light](engine/slower-light.md) — a later 3D game.

### Engine: picture and sound
- [presentation-order-and-25d-rendering](engine/presentation-order-and-25d-rendering.md) — draw order and the card view.
- [render-animation-and-vfx](engine/render-animation-and-vfx.md) — who owns a drawable.
- [runtime-rigged-sprite-animation](engine/runtime-rigged-sprite-animation.md) — characters drawn from parts.
- [runtime-equipment-and-character-composition](engine/runtime-equipment-and-character-composition.md) — worn and held art.
- [svg-component-character-migration](engine/svg-component-character-migration.md) — editable SVG characters.
- [the-art-says-where-a-body-stands](engine/the-art-says-where-a-body-stands.md) — seats and ground from the sheet.
- [feet-that-fit-the-ground](engine/feet-that-fit-the-ground.md) — strides and slopes.
- [directional-anatomy-and-chirality](engine/directional-anatomy-and-chirality.md) — art with a right side.
- [actor-power-presentation](engine/actor-power-presentation.md) — how power looks: Mallory.
- [scene-color-refraction](engine/scene-color-refraction.md) — glass and hidden bodies.
- [weather-on-pictures](engine/weather-on-pictures.md) — rain on a picture.
- [music-programs-and-playback](engine/music-programs-and-playback.md) — music programs.
- [note-highway](engine/note-highway.md) — the rhythm track.
- [procedural-dialogue-mumblespeak](engine/procedural-dialogue-mumblespeak.md) — speech-like sounds, deferred.
- [ui-localization-and-accessibility](engine/ui-localization-and-accessibility.md) — text, languages and access.
