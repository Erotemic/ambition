# `ambition_content` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_content** — THE named Ambition game content — everything that names this game's specific world: quests, bosses, items, dialogue, banter, the intro, the enemy roster, music cues, and the cross-content validator.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`area_cards`](src/area_cards.rs) | Ambition's areas (`data/area_cards.ron`): the card shown on entering each. |
| [`audio_registries`](src/audio_registries.rs) | Ambition's authored audio registries — CONTENT data, evicted from the engine core (R3.2: the engine ships no tracks and no cues). |
| [`authored_movesets`](src/authored_movesets.rs) | Every move table this crate ships, in one list, read from the content pack. |
| [`autoplay`](src/autoplay.rs) | Ambition plays itself, for unattended profiling: `AMBITION_AUTOPLAY=ambition`. |
| [`bosses`](src/bosses/mod.rs) | Named Ambition boss content registration. |
| [`break_remains`](src/break_remains.rs) | Make the pieces of a broken prop in the order of their rooms and names. |
| [`character_catalog`](src/character_catalog.rs) | Ambition's character-catalog data and the cast it registers. |
| [`content_validation`](src/content_validation.rs) | Cross-content validation for authored sandbox data. |
| [`content_watch`](src/content_watch.rs) | ⭐ THE RUNNING GAME PLAYS A CONTENT EDIT (fast-iteration I3 step 4: "file watching calls the same request path"). |
| [`day_cycle`](src/day_cycle.rs) | Ambition's day, as its pack states it (`day` in `data/ambition_rules.ron`): how long it is, where its phases begin, and how its light looks under the sky. |
| [`developer_triggers`](src/developer_triggers.rs) | The active pack supplies the list. |
| [`dialogue`](src/dialogue/mod.rs) | Named Ambition dialogue / cutscene content registration. |
| [`door_locks`](src/door_locks.rs) | Ambition's door locks (the pack's `data/door_locks.ron`), registered into the App's [`DoorLockRegistry`](ambition_platformer2d::world::rooms::DoorLockRegistry) by the loading zone each one holds. |
| [`duel_arena`](src/duel_arena.rs) | Spectator-duel CONTENT — the PCA-vs-robot exhibition fight (R3.3: room mechanics split by kind; this one is a `RoomLoaded` consumer). |
| [`encounters`](src/encounters.rs) | Content encounter customers on the GENERIC lifecycle (E13). |
| [`gameplay_defaults`](src/gameplay_defaults.rs) | Ambition's authored movement and combat defaults. |
| [`gate_inscription`](src/gate_inscription.rs) | Ambition's gate inscription: how an address is spelled on a ring. |
| [`gate_network`](src/gate_network.rs) | Ambition's gate network (the pack's `data/gate_network.ron`): the addresses a terminal dials and each ring of the network. |
| [`gate_portals`](src/gate_portals.rs) | Ambition's gate portals (the pack's `data/gate_portals.ron`): the intro's gate and the Math gate pair, by the loading zone each one holds. |
| [`gate_sickness`](src/gate_sickness.rs) | Gate sickness (story mechanics SM8, `docs/planning/game/story-mechanics.md`): a biological traveller comes out of a gate slowed, and recovers after the seconds its row in `ambition_rules.ron` (`gate_sickness`) states. |
| [`gate_terminal`](src/gate_terminal.rs) | The gate terminal's model: what a terminal shows and what a press on it asks of the simulation. |
| [`health_plates`](src/health_plates.rs) | Health plates (story: "Temper's health upgrade", opening-handoff.md): Temper fits a plate to Scout's frame, and each one in the bag raises a player body's health pool by [`PLATE_HEALTH`] over its catalog pool. |
| [`hotel`](src/hotel/mod.rs) | Hylbert's Hotel: an effectively infinite hotel of numbered rooms, resolved by address through the engine's room sources (`docs/planning/game/hylberts-hotel.md`). |
| [`imagination_ship`](src/imagination_ship.rs) | Scout's Ship of the Imagination: the menu's Use of its item brings the ship out beside Scout in a burst of stars, and sends it away again. |
| [`input_techniques`](src/input_techniques.rs) | Ambition's motion techniques: the pack's `data/motion_techniques.ron`. |
| [`intro`](src/intro/mod.rs) | Intro sequence story content. |
| [`inventory_layout`](src/inventory_layout.rs) | Ambition's pause-menu equipment page layout, as an App resource. |
| [`items`](src/items/mod.rs) | Named Ambition item-roster / default-inventory registration. |
| [`moves_are_content`](src/moves_are_content.rs) | Are this provider's move tables content? |
| [`music`](src/music.rs) | Ambition's adaptive music, handed to the reusable music director. |
| [`npc_lives`](src/npc_lives.rs) | Ambition's NPC lives (`data/npc_lives.ron`), published to the engine's executor as its [`LifeBook`]. |
| [`overheard`](src/overheard.rs) | Overheard conversations: people nearby talking to each other, which the player hears without stopping to listen. |
| [`pack`](src/pack.rs) | Ambition's own content pack: the compile that is the load path. |
| [`player_robot_lineage`](src/player_robot_lineage.rs) | The player robot's lineage: `robot` (v0), `player_robot_v2` and `player_robot_v3`, three incarnations of one character. |
| [`player_robot_moveset`](src/player_robot_moveset.rs) | The player robot's actions, and the tests that pin its two move tables. |
| [`plugin`](src/plugin.rs) | Ambition game-content registration. |
| [`portal`](src/portal/mod.rs) | Ambition-specific portal adapters. |
| [`presentation`](src/presentation/mod.rs) | Content-owned presentation plugins — named Ambition looks layered onto the reusable renderer's PUBLIC seams. |
| [`primeval`](src/primeval.rs) | Swallows fetch coconuts from the primeval trail and release them over prey. |
| [`projectiles`](src/projectiles.rs) | Ambition's projectile looks: the pack's `data/projectile_visuals.ron`. |
| [`prop_sheets`](src/prop_sheets.rs) | Ambition's prop sheets (the pack's `data/prop_sheets/`) and its platform looks (`data/platform_looks.ron`). |
| [`provider`](src/provider.rs) | Reusable Ambition gameplay provider. |
| [`quest`](src/quest.rs) | Ambition's authored quests + their completion payouts. |
| [`quests`](src/quests/mod.rs) | Named Ambition quest content registration. |
| [`reload`](src/reload.rs) | Reload every move table from disk into a running host. |
| [`room_look_state`](src/room_look_state.rs) | The state of a two-state room: pure, balanced or corrupt. |
| [`sky`](src/sky.rs) | The sky of a planet, up to space: a room source that opens the top of each outdoor room of a country and hangs one sky over all of them (`docs/planning/engine/continuous-space-travel-spike.md`, S2). |
| [`start_profile`](src/start_profile.rs) | The start profile a run begins with (`data/start_profiles.ron`). |
| [`story_links`](src/story_links.rs) | Check the links of the story: each fact that content reads has something that writes it, each milestone and each scene can be reached, and no two scenes of one milestone can start on one tick. |
| [`tuning`](src/tuning.rs) | Ambition's own tuning: the pack's `data/ambition_rules.ron` (schema `ambition_rules`, owned by `ambition_content_schemas`). |
| [`world_preparation`](src/world_preparation.rs) | Ambition's world, prepared from the asset catalog the host built: its LDtk project, validated against the pack, as the room set a session enters. |
| [`worlds`](src/worlds.rs) | World declarations for the installed Ambition profile. |
| [`yarn_vocabulary`](src/yarn_vocabulary.rs) | Yarn command, function, and markup registrations available to authored `.yarn` content. |

_53 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
