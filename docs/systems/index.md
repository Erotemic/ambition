# System docs index

These guides explain the current contracts between subsystems. Source owns exact
symbols and implementation details; planning documents track future work and
reviews record investigations. Preserve useful historical records without
presenting their findings as current architecture.

## Core flows

| Area | Guide |
| --- | --- |
| Input and control authority | [Input, control and UI](input-control-and-ui.md) |
| Characters and brains | [Actors and character content](actors-brains-and-character-content.md) |
| Conversations | [Conversations](conversations.md) |
| Scripted scenes, roles and milestones | [Story scenes](story-scenes.md) |
| NPC schedules and lives | [NPC lives](npc-lives.md) |
| World and room loading | [LDtk world composition](ldtk-world-composition.md) |
| Save data and progression | [Persistence](persistence-settings-and-progression.md) |
| Headless runtime | [Headless simulation](headless-simulation.md) |
| Live rooms, crossings and dormant records | [Live rooms](live-rooms.md) |
| Room loading, readiness and covers | [Room transitions](room-transitions.md) |
| Construction, publication and lifetimes | [Construction and session lifetimes](construction-and-session-lifetimes.md) |
| Checkpoint restore and reset | [Checkpoint restoration](checkpoint-restoration.md) |
| Hosted world and guest prediction | [Hosted multiplayer](hosted-multiplayer.md) |
| GGRS peers, wire input and checksums | [Peer rollback](peer-rollback.md) |
| Room replay ownership | [Room replay](room-replay.md) |
| Gameplay messages | [Gameplay effects](gameplay-effects.md) |
| Audio and visual effects | [Audio and VFX](audio-and-vfx.md) |
| Traces | [Gameplay trace recorder](gameplay-trace-recorder.md) |
| Testing | [Testing strategy](testing-strategy.md) |

## Presentation and tooling

| Area | Guide |
| --- | --- |
| Asset catalog and publication | [Asset manager](asset-manager.md) |
| Camera zones and room visual metadata | [Camera and visual profiles](camera-and-visual-profiles.md) |
| Observer reference frames | [Camera reference frames](camera-reference-frames.md) |
| Seats, views and split screen | [Local multiplayer and views](local-multiplayer-and-views.md) |
| Scenery | [Parallax and terrain skins](parallax-backgrounds.md), [Room looks](room-looks.md) |
| Rain and storms | [Weather](weather.md) |
| Display and rendering | [Display modes](display-modes.md), [Gameplay presentation profiles](gameplay-presentation-profiles.md), [Presentation order and renderers](presentation-order-and-renderers.md) |
| Characters drawn from parts, landmarks | [Rigged sprites](rigged-sprites.md) |
| Music and sound | [Music diagnostics](music-playback-diagnostics.md), [Underwater audio](audio-underwater.md) |
| Developer controls | [Hotkeys](developer-hotkeys.md), [Developer tools](developer-tools.md) |
| LDtk iteration | [Hot reload](ldtk-hot-reload.md) |

## Gameplay and mechanics

| Area | Guide |
| --- | --- |
| Collision and secondary physics | [Collision](collision-geometry-and-secondary-physics.md) |
| Blink and fast-fall | [Blink](blink-and-fastfall.md), [Motion policy](blink-motion-policy.md) |
| Portals | [Portals](portals.md) |
| Special relativity | [Relativity](relativity.md) |
| Safe arrivals | [Transition validation](transition-spawn-validation.md) |
| NPC navigation | [NPC navigation](npc-navigation.md), [Character journeys](character-journeys.md) |
| Gates and abilities | [Gates and body abilities](gates-and-body-abilities.md) |
| Bosses | [Boss profiles](boss-behavior-profiles.md), [Encounter architecture](boss-encounter-architecture.md) |
| Hits | [Hit reception](hit-reception.md), [Projectile contacts](projectile-contacts.md), [Hit properties](hit-properties.md) |
| Actions, locks and hit pauses | [Body action execution](body-action-execution.md) |
| Touch, Use and collection | [Interaction](interaction.md) |
| Items, hands and exchanges | [Items and custody](items-and-custody.md) |
| Captures, rides and possession across changes | [Body relations](body-relations.md) |
| Wearables | [Worn gear](worn-gear.md), [Costumes](costumes.md) |
| Factions | [Factions](factions.md) |
| Card games | [Card tables](card-tables.md) |
| Death and survival | [Mortality and death styles](mortality-and-death-styles.md) |
| Water: who swims, who drowns, and the way out | [Swimming and drowning](swimming.md) |

To locate current implementation symbols and test ownership, use
`python scripts/agent_query.py "<system>"`. Do not treat an archived plan or
review as a substitute for checking the current implementation.
