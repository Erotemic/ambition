# Story mechanics: what the story needs that the engine does not have

**Open plan.** This page lists the gameplay mechanics that the story
requires after the opening, compares each one with the engine, and
gives an order in which to build the missing parts. It does not own
any single mechanic. Each work item names the owner document that gets
the detailed design when work starts.

- **Story source:** the sibling `ambition_story` repository at
  revision `860a9d3` (2026-12-21). Start at `docs/storylines/OVERVIEW.md`, <!-- cite-ok: ambition_story commit -->
  `arcs/main-story.md`, `progression.md` and `continuity.md`. Each item
  below names its other story pages, relative to `docs/storylines/`.
  The story repository is private. Keep plot detail there; this page
  names mechanics, not plot.
- **Engine audit:** source reading on 2026-12-22 at `1db01fbed9`, with a
  second check of the claims in this page. No build, test or game run
  was done. Every status below is **reasoned from source**, not
  measured in play.
- **Boundary:** [Act Zero](act-zero.md) owns the opening through
  Halfway Siding. This page owns mechanics that later acts need, and the
  general form of mechanics that Act Zero solves for one case. When
  Act Zero already plans a part, this page points to it.

## Design rules for every item

- One body, one path. A new mechanic is a capability, controller or
  authored data on the common actor, never a player-only system.
- Portal support is structural. A moving train, an erased body or a
  carried captive must behave correctly while it straddles a portal.
- All new durable state is rollback state and saves with the game.
- Named content goes in data. A Rust table that names a story
  character is scaffolding.
- Gates are per actor. A route that one body can use does not open for
  the whole party. Abilities belong to a body; world facts are shared by
  all peers (Q129).
- **Every restriction has a god-mode override.** When an item makes the
  player start weaker or locks a route, the same change adds a switch
  on the developer God Mode page that lifts it. The switch changes what
  the body can do now; it does not write story flags or the save. A
  restriction without its override is not done.
- Distinguish a story outcome from a repeatable fight. A rematch, a
  room replay or a rest never undoes a unique story result.

## What already exists

These story needs have an engine base. They need content, not engine
work.

| Story need | Engine base |
|---|---|
| Story flags, one-time scenes, durable fates | `world_facts.rs`, `save_data.rs`, scene `seen_flag`, `RespawnPolicy` |
| Nonblocking barks during a fight | cutscene `Say` beat, catalog bark pools |
| Resident work, meals, sleep; a day clock | [NPC lives](../../systems/npc-lives.md), `ambition_time::day` |
| Lantern soft gate in dark places | [dark rooms](../../systems/camera-and-visual-profiles.md#room-level-visual-fields) |
| Keys, barred doors, shortcuts after a boss | `door_locks.rs`, `door_locks.ron` |
| Blink with range and wall tiers | `line_teleport.rs`, `BlinkWallTier` |
| Double jump, wall climb, dash tiers, grapple, Mark/Recall | `abilities.rs`, `items.ron` |
| Possession that keeps the target's own kit | `control/possession.rs` |
| Escalating enemy variants (Power Creeps) | five `power_creep` tiers |
| Texas hold'em with story flags | [poker](../../systems/card-tables.md) |
| Game-show stage | [Monty show](monty-show-exhibition.md) |
| Mounts and giant backs | ADR 0020, `ambition_mount` |
| Unequal abilities in co-op | [multiplayer](multiplayer.md), per-actor gates |
| A boss that flees undefeated; first victory versus rematch | `fight_to_yield`, `boss.cleared` |

Many story beats need no new mechanic: outings that fork, a poker game
that becomes a fight, trials, council votes, rumors and leads. Author
them with flags, scene `starts_when` conditions and Yarn. Do not add an
engine concept for them.

## Implementation status

Landed engine parts, with the command or data an author uses. Each one has
a focused test in `game/ambition_app/tests/story_mechanics_land.rs` or a
unit test beside its code.

| ID | What landed | Author with | Still open |
|---|---|---|---|
| SM0 | `start_profiles.ron` and `--start-profile story`; god-mode rows Gate Addresses, Light and Every Item; Bypass Door Locks applies to room exits | `--start-profile story` | — (the map's F key and Every Item are its overrides) |
| SM1 | T1: the Number 9 freight under the Halfway trestle, four path-following car platforms on one closed track; a body on a car rides with it. T3: `world.set_train_speed TRAIN FRACTION` and `world.train_stopped TRAIN` (a train is the cars whose id or name starts with its name). T4: a `KinematicPath` with `mode: "Timetable"` loops, and its cars take their place from the day clock when their room is built, so a train keeps time off screen and a wait moves it on; the Number 9 runs on one | `KinematicPath` + `MovingPlatform path_id` in the frontier generator; `world.set_train_speed frontier_siding_trestle_freight_car 0` | — (T2 landed: the sandbox's train lab, `train_lab_west` and `train_lab_east`, holds one timetabled track in both rooms; a rider carried into the deck-height edge exit arrives on the same car and rides on. The Frontier slice keeps its staged rail belt) |
| SM2 | `world.travel_players ROOM ZONE`; the `story_knockout_demo` scene composes power-off, travel, `world.wait` and power-on; `actor.heal CHARACTER` for a body that wakes repaired (`west_thrown_from_the_freight`) | `data/cutscenes/story.ron` | — (a train knockout is composed the same way: a fall or hit on the train lab or the freight, then `world.travel_players` and `world.wait`) |
| SM3 | item `unlocks` (a liftable access limit on the controlled body); dash, blink and the new Air Jump item gate their verbs; possession needs the new Neural Link (`unlocks: ["possession"]`, read by the possession trigger, so no rollback change) | `unlocks: [...]` in `items.ron` | — |
| SM4 | `actor.follow FOLLOWER LEADER BRAIN` and `actor.stop_following`: a journey to a moving body, live and dormant | `actor.follow npc_alice player keeps_to_its_tasks` | — (a companion's suggested destination is composed: its line plus a `map_report.<room>.<mark>` pin) |
| SM5 | learned facts as save flags `knows.<resident>.<fact>`; `resident.learn`, `resident.tell`; `news.` facts pass between friends who meet | `resident.learn npc_alice news.garrett_died` | — (Act Zero's `alice_knows_dennis` and `bob_knows_dennis` are now `knows.npc_alice.dennis` and `knows.npc_bob.dennis`, in the same store; the scenes still pass the news by hand, as the route is authored) |
| SM6 | `world.wait HOURS`, `world.wait_until PHASE`, `world.day_phase PHASE`, item `restock_at_rest`; the shared `station_rest` Yarn node (rest an hour, until evening, until morning, or a quick charge) | a station's node does `<<jump station_rest>>` | — |
| SM7 | `actor.erase` (a live body, or a resident by its character while its room is not live), `actor.restore PLACEMENT`, `world.restore_erased`; `world.erase PLACEMENT` erases any placement (a prop, a pickup, a body) by id; erased placements are not built | `actor.erase npc_x`, `world.erase <placement id>` | — (a removal volume: a `DamageVolume` whose id or name starts with `removal_` removes every body no participant drives and every loose item that enters it, recording placements as erased; the metal detector lab has one. Terrain is erasable as a `LockWall` gated on `world.flag_set erased_<id>`: `world.erase <id>` opens it and `actor.restore <id>` brings it back (the metal detector lab's boulder) |
| SM8 | ring `authority` (`dial_needs`, `refuse_calls_while`); gate sickness rows in `ambition_rules.ron` | `gate_network.ron` ring rows | — (the Western gates have controllers: Pad Three refuses calls in under `region.dry_dock.curfew`, the Civic Concourse under `region.western_capital.lockdown`) |
| SM9 | `watch.sees WATCHER`: a live body of the character sees a player (range, facing, no solid between); `watch.alert WATCHER LEVEL` (calm, suspicious, alarmed) from sight and the guard's perception memory, with no new state; `watch.unobserved`: no hostile body sees a player; the `story_overheard_demo` scene plays its talk only then | `not watch.sees npc_guard`, `watch.alert npc_guard suspicious`, `watch.unobserved` | — |
| SM10 | a captive follows its captor (`actor.follow captive captor ...`) while the captor travels; a rescue makes it follow the player. A carried captive rides its captor: `actor.board RIDER MOUNT` and `actor.dismount RIDER` seat one body on another through the mount rules (the captor's row is a mount class the captive may pilot) | `actor.follow`, `actor.travel_to`, `actor.board npc_captive npc_captor` | — |
| SM11 | `world.set_region REGION STATE` (one state at a time, as flags `region.<r>.<s>`), `world.region_is` | `present_when: region.western.occupied` | — (an invasion across rooms is composed: each room's invaders carry `present_when: region.<r>.invasion`, its townsfolk `present_when` the other states; content for the first invaded region) |
| SM12 | worn body params `damage_dealt` and `damage_taken`, on the player's and the actors' hit roads; the Aura item. The item changes numbers only: each form brings its own aura (below) | `modifiers` on a worn row | — |
| SM13 | the player's damage road honors a scene's `AllowDamage` floor; `story_scripted_loss_demo` | `AllowDamage(role: "scout", minimum_health: Some(1))` | — (a foe that no hit harms is a per-encounter `AllowDamage` or boss phase row) |
| SM14 | the Portal Sword, a held item as the portal gun is (Jon, 2026-12-22: not a power, and no Special in Ambition): its holder is a portal generator that opens ends by cutting. While it is held, Attack plays the robot's Portal Slashes ahead, up and down; the `portal.cut` effect opens the selected end where it cuts, across the cut, on the first surface it meets or in the air. Interact selects the other end, as for the portal gun, and the light behind the robot shows its colour. An end cut again moves. The pair stays open until the robot leaves the room or puts the sword away. A cut that completes a pair, or moves an end of one, costs Mana by the distance between the ends (`mana`: `at_sweet_spot`, `sweet_spot`, `per_px`); a lone end is free, and a body that cannot pay opens nothing | `HeldItemSpec::rebinds` (`("attack", "portal_slash")`, ...); `key: "portal.cut"`, `"direction": [1.0, 0.0], "reach": 30.0, "half_length": 34.0` | — |
| SM15 | the Field Charge item (three refills a station rest restores); remote messages as a scene's `Dialogue` beats gated on a coverage flag. An item's `scene` plays from the menu's Use and the item is kept: the Wireless Receiver calls through `story_receiver_call`, which reaches Alice only where `coverage.here` is set | `restock_at_rest: 3`; `scene: Some("story_receiver_call")` | — |
| SM16 | reported places: `map_report.<room>.<landmark>` flags pin a place without charting its room. Map items: a start profile's `map_item` (no map: the current room only) and `map_writer` (without it a visit draws nothing; charted rooms still show); the story profile uses the Field Survey and the new Mapping Kit; the developer map overrides both | `world.set_flag map_report.<room>.<mark> true`; `map_item`, `map_writer` in `start_profiles.ron` | — (a signed map is composed: the shop's Yarn does `<<buy_item>>`, then sets `map_survey.<room>` flags) |
| SM17 | a rail section is a region `rail_<section>`; `closed` stops and `degraded` halves every train whose car ids start with the section name, live and in rooms that load later. A closed line's train that no room shows stands at its line's first station; a train that is late waits there for its timetable and leaves on time. Signals and notices show the state: a `Prop` takes `present_when` too (its picture only) | `world.set_region rail_frontier_siding_line closed`; `rail_line.signals` | — (a station that closes with its section is composed: `present_when: not world.flag_set region.rail_<section>.closed` on its placements) |
| SM18 | the design spike, first pass: [continuous space travel](../engine/continuous-space-travel-spike.md), run 2026-12-22. A walker grounds only on a cardinal down, a whole-room down turn hands over smoothly, and a rider crosses a room edge at train speed. Each outdoor room of the Western opens on a sky that goes up to space over the round planet, and you land where you come down; from space you can go on to Eureka or to the aliens' little moon, at warp or through rocks that break (2026-12-23). The way to Eureka must go: [each dimension has its own space](space-by-dimension.md) (Jon, 2026-12-24) | a row of `PLANETS` in `sky.rs`; `sky/chart.ron` | the ship; the voyages |
| SM19 | `actor.delight WHO`: the `confetti_burst` effect over one character. The Metal Detector: an item the equipment page turns on and off, and off at first; while it is on, a beep that quickens near a buried find that still holds its reward, and near no other breakable (a buried find is a breakable with the look `buried`, not drawn; a low hit digs it up; the sandbox's `metal_detector_lab` has two). The Ocarina: worn in the stance slot, it binds the attack and smash directions to five notes (`ocarina_note_1` to `_5`, C5 D5 E5 G5 A5, rendered from the SFX renderer's recipes). A rhythm encounter is a scene that plays a phrase and judges each beat with `actor.playing_move MOVE` (`story_rhythm_demo`: `rhythm_demo.passed` or `.missed`) | `actor.delight npc_oiler`; `look: "buried"`; the Ocarina row; `Branch(condition: "actor.playing_move ocarina_note_3", ...)` | — |
| SM20 | item `value`, two valuables (Gem, Gold Nugget), `<<sell_valuables>>` for a pawn shop or jeweller | `value: 25` in `items.ron` | — (Merritt the salvager buys stones and nuggets in the Western capital: `capital_salvager`) |
| SM21 | flight fuel: gliding and free flight pay Mana (`FlightFuel`, from `ambition_rules.ron` `flight_fuel`), and below the reserve an access limit withholds both (All Abilities and Full Mana override it); strandbeests (`class: "strandbeest"`) and the Cave Bear (`class: "bear"`) are mounts, and the robot may ride both | `flight_fuel: Some((glide_per_sec: 24.0, fly_per_sec: 36.0, reserve: 5.0))`; a catalog row's `mount: Some((class: Some("strandbeest")))` | — (the Cave Bear is a mount of class `bear`, and the robot may ride it) |
| SM22 | the Yarn `#route` tag on an option marks the intended choice; `DialogChoice::route`, `DialogState::route_option`, and the test helpers `choose_route` and `ROUTE` read it. Alice's errand and Bob's map are tagged, and the persistent-world playthrough takes them by tag, not by their words. The narrator is an authored speaker on an off-route option | `-> I'll take it. #route` | — |

## Decisions this work took

Every item above has landed. Where the landed work raised a choice, the
recommended option was taken (2026-12-22); each can be overturned.

- **Space travel (SM18): one unbroken flight.** Jon ruled it (2026-12-22):
  the crossing from a surface to space to another planet is continuous, in
  the spirit of *No Man's Sky*; loading zones and a room per orbit with
  scripted crossings are what he does not want. Flat ground needs no curved
  walker, so CV3 and CV4 do not block it.
- **Auras (SM12): each form has its own.** Jon rejected the gold glow
  (2026-12-22) as bland, and it is removed. An aura is expressive and made
  for its character, as Fia's, Emmy's and Eternal Cosmic Mary-O's are. The
  Aura item keeps its combat numbers and has no look; a form is built with
  its look. The shared part is
  [a body boundary and layers](../engine/actor-power-presentation.md#the-shared-aura-a-body-boundary-then-layers),
  after the current fire work lands.
- **Sounds (SM19): instruments come from a SoundFont.** Jon ruled the
  General MIDI ocarina better than the synthesized tone (2026-12-22), and
  the Ocarina stays. Its five notes (`sounds/active/instrument.ocarina.*`)
  use the SFX renderer's `soundfont` layer, so another instrument is a
  recipe with another `midi_program`. The metal detector's beep
  (`item.metal_detector.beep`) stays synthesized. The registry's tones
  remain the procedural fallback.
- **The portal slash places two ends (SM14).** Jon ruled it (2026-12-22):
  the sword opens one end somewhere, and a switch of mode places the other
  end somewhere else. The switch is Interact, the portal gun's. The robot
  has stood where each end is, so the pair passes no wall it did not pass.

## Gap summary

Status: **M** missing, **P** partial. **Needs** lists the items that
must land first.

| ID | Mechanic | Story customer | Status | Needs | Phase |
|---|---|---|---|---|---|
| SM0 | Story start profile and god-mode overrides | every capability gate | P | — | 1 |
| SM1 | Moving trains across rooms | bridge fall, train-top fight, diagnostic ride | M | — | 1 |
| SM2 | Story knockout and wake elsewhere | thrown from the train, repair in a workshop | P | — | 1 |
| SM3 | Teachers grant abilities | dash from a teacher, later double jump, neural link | P | SM0 | 1 |
| SM4 | Player-led companions | outings, fetch errands, rescued captive to a gate | M | — | 1 |
| SM5 | Per-character knowledge and its transfer | who knows a death, investigation leads, witnesses | P | — | 1 |
| SM6 | Deliberate rest and waiting; station restock | "rest until later", time skips | P | — | 1 |
| SM7 | Erasure: remove and restore | the Void power, sample experiments, removing a gate part | M | — | 2 |
| SM8 | Gate authority and gate sickness | credentials, sovereign controller, dial-in refusal | P | SM7 | 2 |
| SM9 | Guard alert and unobserved conditions | night operation, optional eavesdrop | P | — | 2 |
| SM10 | Visible capture and rescue | an ally taken at the start of an invasion | P | SM4 | 2 |
| SM11 | Region state and town defense | occupation, invasion, collective defense | P | — | 2 |
| SM12 | Aura forms and combat modifiers | late transformations, NPC transformations | P | — | 3 |
| SM13 | Survive-until and scripted loss | a two-on-one fight the player cannot win | P | SM2 | 3 |
| SM14 | Learned portal techniques | portal study, a portal-opening slash | P | — | 3 |
| SM15 | Field recharge and remote messages | wireless receiver, wireless messaging | M | SM6 | 3 |
| SM16 | Map writing and map sources | cartographers, map shops, reported points | P | SM0 | 4 |
| SM17 | Railway service state | boom, overload, collapse, detours | M | SM1, SM11 | 4 |
| SM18 | Continuous surface-to-space travel | the Ship of the Imagination voyages | M | — | 4 |
| SM19 | Small activities | metal detecting, instruments, delight burst | M | — | 4 |
| SM20 | Economy breadth | valuables, pawn shops | P | — | 4 |
| SM21 | More mounts; flight fuel | bear, strandbeest, flight cost | P | — | 4 |
| SM22 | Intended route and deviation narrator | dev route playthrough, optional narrator | M | — | 4 |

## Phase 1 — Western arrival and the family (story Acts 2–3)

These block the next story slice after Act Zero.

### SM0 — story start profile and god-mode overrides

- **Story.** `progression.md` (starting kit), `arcs/opening-handoff.md`.
- **Gap.** The dev defaults open every gate:
  `DEVELOPER_MAP_BY_DEFAULT = true` (`ambition_menu/src/map/mod.rs`),
  `start_known: All` (`gate_directory.ron`), and `starting: 1` on the
  `dash` and `lantern` items (`items.ron`). Possession has no unlock: any
  player can use it from the start.
- **Build.** One authored start profile per mode (story, sandbox,
  developer). A new story game reads the story profile. Tests that need
  the dev kit name the developer profile.
- **God mode.** `GodMode` (`ambition_dev_tools/src/dev_tools/developer_tools.rs`)
  already has undying, full mana, overwhelming damage, phase-skipping
  shots, open locked doors and, with the master switch, unlock all
  abilities. Every Item reads the bag as holding one of every item, for
  every check of the bag; the bag does not change. Add the overrides that the story start needs. Each later
  item adds its row here:

  | Restriction | Override | Item |
  |---|---|---|
  | Ability or possession not learned yet | All Abilities, or Every Item for a verb an item unlocks (exists) | SM3 |
  | Lantern not in the bag | Light (exists) | SM0 |
  | Prepared `LockWall` condition false | Use Blink to cross the wall. The puzzle still controls the wall. | SM0 |
  | Map not revealed, no map item, no map writer | the map page's F key, or Every Item (exists) | SM0, SM16 |
  | Gate address unknown, no dial authority | Gate Addresses: know and dial every address (exists) | SM0, SM8 |
  | Station locked before the lesson | station always works | Act Zero, SM6 |
  | Form not earned | Every Item: wear any form or ability the bag does not hold (exists) | SM12 |
  | Field refills used up | Undying (a field charge restores health) (exists) | SM15 |
  | Flight fuel empty | Full Mana keeps the pool full; All Abilities lifts the limit (exists) | SM21 |
  | Train stopped, rail section closed | none needed: a train is a ride, not a gate; the foot route stays | SM1, SM17 |

- **Done when.** A story new game has no map, no addresses, no dash, no
  lantern and no possession; the sandbox still has all of them. With
  god mode on, the same story game reaches every room and uses every
  ability. Turning god mode off leaves the story state unchanged.
- **Owner.** [systemic progression](systemic-progression.md).

### SM1 — moving trains

- **Story.** `arcs/main-story.md` (Act 2, Act 5b), `arcs/western-family.md`
  (diagnostic ride), `worlds/western.md`, `arcs/western-railway.md`.
- **Story need.** A long train moves through the Western map. Bodies
  stand and fight on its roof and fall off it. On one ride a character
  asks the locomotive to change speed, and a car shakes in one speed
  range. Locomotives are characters, not props. Later, several trains
  run on a cyclic line.
- **Engine now.** Moving platforms carry riders inside one room. The
  frontier rail belt draws cars as props over stationary decks. No
  platform crosses a room edge. K5 path-following platforms have no
  customer. The [frontier first slice](techno-western-frontier-first-slice.md)
  stages the robbery: one outlaw fights, the trestle is one room, the
  player drops through the planks, and no train passes under the
  bridge.
- **Build in cuts.**
  1. **T1, one room.** Land K5 with the train as its first customer: a
     chain of car platforms on one authored path that passes under the
     trestle. A knock-back from the bridge lands a body on a car;
     riders keep their position relative to the car.
  2. **T2, across rooms.** A train and its riders cross a room edge as
     one unit through
     [cross-room travel and custody](../../systems/live-rooms.md#crossings).
     A body that falls off lands in the room under the point where it
     fell.
  3. **T3, speed.** A speed command that a script or the locomotive
     character sets, and a condition on speed that content can use for
     a shaking car.
  4. **T4, a timetable.** Trains that are not in a live room advance on
     a timetable at dormant cost. This is the base for SM17.

  Every cut uses the "unstoppable train" motion authority from queue
  CRUSH and supports a portal mounted on a car.
- **Done when.** T1 and T2: a headless test puts a body on a moving
  train, crosses two rooms, knocks the body off, and finds it in the
  room under the fall point. A portal on a car carries a straddling
  body.
- **Owner.** [kinematic world objects](../engine/kinematic-world-objects.md).
  This is the largest Phase 1 item; start T1 first.

### SM2 — story knockout and wake elsewhere

- **Story.** `arcs/main-story.md` (Act 2).
- **Gap.** A body can be beaten without death (`Beaten`) and the
  power-off picture exists, but no beat moves the player to another
  room after a defeat.
- **Build.** One authored operation: knock out a body, play the
  Act Zero "loss of consciousness" presentation, then place the body at
  a named anchor in another room with an authored amount of time
  passed. The next scene owns recovery. The same operation serves an
  NPC.
- **Done when.** A test loses a scripted fight, the player wakes at the
  anchor, and a save and load during the black screen does not repeat
  or lose the move.
- **Owner.** [mortality and death styles](../../systems/mortality-and-death-styles.md);
  presentation in [Act Zero](act-zero.md#act0-power--scouts-picture-and-sound).

### SM3 — teachers grant abilities

- **Story.** `progression.md` (capability catalog, D20 teachers),
  `arcs/western-family.md`.
- **Gap.** Abilities are inventory items, and `give_item` can grant
  them. Dash starts in the bag. No item grants double jump. Possession
  is not an ability item.
- **Build.** Remove dash from the story start (SM0). Add a double-jump
  item and a neural-link item that enables possession. A teaching scene
  grants an item to the body the player controls, not to the party.
  Write down which abilities belong to the body and which are
  knowledge, as
  [runtime equipment](../engine/runtime-equipment-and-character-composition.md)
  proposes.
- **Done when.** A teacher scene grants dash; save, load and possession
  of another body keep it on the right body. Without the neural-link
  item, possession does not start.
- **Owner.** [ability loadout](ability-loadout.md).

### SM4 — player-led companions

- **Story.** `continuity.md` (D12 companion navigation), `arcs/fia.md`
  (fetch errand), `arcs/western-independence-and-aftermath.md` (rescue).
- **Story need.** "Scout leads navigation." A companion follows the
  player through edges and doors, fights beside them, waits, and
  catches up when left behind. A rescued captive walks with the player
  to a gate. A companion can suggest a destination. Companionship is an
  event, not the default state: no permanent escort.
- **Engine now.** `expedition.join` makes the player follow an NPC
  leader. `PartyTravel` moves player seats only. No follow verb exists.
- **Build.** A follow relation on the common actor, with any body as
  the leader, the player included. Use the autonomous travel planner to
  reach the leader's room. Combat uses `join_fight`. An authored beat
  or a player choice ends the relation. A suggestion is a map marker
  that the companion sets.
- **Done when.** A companion follows the player across three rooms and a
  door, fights on the way, and rejoins after the player leaves it two
  rooms behind.
- **Owner.** [autonomous character travel](../../systems/character-journeys.md).

### SM5 — per-character knowledge

- **Story.** `continuity.md` (knowledge and witnesses),
  `arcs/mallory-investigation.md`, and the private
  `authoring/dialogue-protocol.md`.
- **Gap.** `SocialBook.knows` is authored and fixed. Only harm and death
  are learned in play. Act Zero tracks news with global flags such as
  `alice_knows_dennis`, and its scenes copy news between NPCs by hand.
- **Build.** OBS3: a saved per-character fact store. A body learns a
  fact by witness, by dialogue, or from another body. Two characters
  who meet and share a relation exchange the facts marked as news.
  Yarn reads `knows(character, fact)`.
- **Sequence.** Do not change Act Zero's flags during its current pass.
  Move them to the store after Act Zero accepts its route review, as
  the store's first customer.
- **Done when.** Tell one character a fact; a second character learns it
  only after they meet, and dialogue for both branches on it.
- **Owner.** [world facts, observations and memory](../engine/world-facts-observations-and-memory.md).

### SM6 — deliberate rest and waiting; station restock

- **Story.** `progression.md#charging-and-waiting`, `continuity.md`
  (everyday schedules and access).
- **Already planned.** The station lock before Garrett's lesson and the
  single first night are Act Zero work ([§2, step 6](act-zero.md#2-make-the-first-ten-minutes-worth-replaying)).
  This item adds the general parts.
- **Gap.** A shrine gives full health, mana and a checkpoint, but it
  does not restock consumables. Time only jumps to the next named phase
  from a script (`world.advance_clock`).
- **Build.**
  1. Fast charge restores health, mana and an authored consumable
     stock, and never advances story time.
  2. A "rest or wait" choice for a duration or until a phase. It
     advances the day clock, lets scenes whose `starts_when` reads the
     time start, and lets offscreen residents catch up.
- **Done when.** Fast charge never starts a story scene; a long rest
  starts a scene that waits for evening.
- **Owner.** [persistence, settings and progression](../../systems/persistence-settings-and-progression.md)
  with `ambition_time`.

## Phase 2 — the Void and independence (story Acts 4–5)

### SM7 — erasure: remove and restore

- **Story.** `arcs/fia.md`, `arcs/western-family.md` (sample
  experiment), `arcs/art-colonization.md` (restoration),
  `continuity.md` (erasure is not death).
- **Story need.** A character's power removes bodies, objects, terrain
  and a single part of a machine. The story keeps erasure separate from
  defeat and from death. A later scene restores what was erased. A
  research scene throws samples into a stationary Void.
- **Engine now.** Nothing. Mortality has kill and death styles;
  breakables break by damage. No authored operation removes an instance.
- **Build.** A new outcome, `Removed`, beside `Beaten` and `Killed`. A
  removed instance keeps a saved tombstone that records what it was, so
  that an authored restore can put it back. A removal volume consumes
  thrown items and bodies that enter it. A machine can author removable
  parts; removing one changes the machine's state (for a gate, see
  SM8). Removal of a body that straddles a portal removes both halves.
- **Done when.** Remove an NPC, a crate and a wall cell; save and load;
  restore all three with their identity.
- **Owner.** A new engine page, `engine/erasure-and-restoration.md`,
  with [instance lifetime](../../systems/construction-and-session-lifetimes.md#lifetimes)
  for tombstones.

### SM8 — gate authority and gate sickness

- **Story.** `worlds/gate-network.md`, `arcs/western-independence-and-aftermath.md`.
- **Gap.** Dialing ignores authority by design ("no faction refuses a
  dial"). The `gateauthorization` item exists, but only dialogue and
  one test read it; the dial does not. Gate sickness is staged poses and
  dialogue.
- **Build.**
  1. A per-gate controller policy: who may dial out, which callers are
     accepted. A credential item is one input. A controller is a
     removable part (SM7) and an installable part.
  2. A checkpoint pass stays separate from dial authority.
  3. Gate sickness as a timed status effect on biological bodies, with
     per-character susceptibility in data. Robots are immune.
- **Done when.** A credential lets one body dial one address; replacing
  a controller makes that gate refuse an incoming call; a biological
  companion arrives unsteady and recovers.
- **Owner.** [gate network](gate-network.md).

### SM9 — guard alert and unobserved conditions

- **Story.** `arcs/fia.md` (night gate operation),
  `arcs/opening-handoff.md` (eavesdrop is a pitch only).
- **Gap.** Perception and sight lines exist. There is no alert state
  and no "unobserved" condition. Overheard scenes trigger on distance
  only.
- **Build.** An alert level per guard from the existing perception
  (calm, suspicious, alarmed), and a scene condition "no hostile body
  perceives the player". Keep it small: the story does not want a
  stealth game.
- **Done when.** A guard that sees the player raises an alarm; a talk
  starts only when no guard sees the player.
- **Owner.** [bounded perception and attention](../engine/bounded-perception-and-attention.md).

### SM10 — visible capture and rescue

- **Story.** `arcs/western-independence-and-aftermath.md`,
  `arcs/castle-godwin.md`.
- **Gap.** Capture is `stage_offscreen` at a fade. No enemy takes a body
  on screen, and the player cannot be captured.
- **Build.** A capture verb: a captor subdues a beaten body and carries
  or escorts it to a holding anchor, with held-item custody for a
  carried body. Rescue releases it; the released body follows the
  player (SM4).
- **Done when.** Enemies take an NPC out of the room on screen, the NPC
  is in a cell, and after release it follows the player to a gate.
- **Owner.** [item custody](../engine/item-custody-and-accounting.md).
  The [workshop raid](workshop-raid-simulation-and-staging.md) looters
  need the same carry; build it once.

### SM11 — region state and town defense

- **Story.** `arcs/western-independence-and-aftermath.md`,
  `arcs/art-colonization.md`, `worlds/western.md` (ranch night watch).
- **Gap.** Waves, factions and `form_up` exist. Occupation can only be
  expressed per placement with `present_when` flags. No encounter spans
  several rooms.
- **Build.** A region state (for example peace, invasion, occupied,
  liberated) that placements, shops, music and dialogue read through
  one condition. An invasion is an encounter that spans several rooms,
  with allied defenders that use the residents' own kits.
- **Done when.** Changing a region's state changes its population, shops
  and music in every room without per-placement flags.
- **Owner.** [world facts, observations and memory](../engine/world-facts-observations-and-memory.md)
  for the state; [enemy patterns](enemy-patterns.md) for the encounter.

## Phase 3 — travel, study and late power (story Acts 5c–6)

### SM12 — aura forms and combat modifiers

- **Story.** `progression.md#endgame-scout-forms`.
- **Gap.** Forms with their own look and kit exist. `NumericAttribute`
  has movement terms only (top speed, acceleration, gravity, friction,
  braking). The persistent aura field (R1) is open.
- **Build.** Add damage, defense and attack-recovery modifiers to the
  modifier composition. A form grants modifiers, a look, an aura and
  extra moves.
- **Done when.** Putting on a form changes damage dealt and taken in a
  headless fight, and removing it restores the values.
- **Owner.** [actor effects and modifiers](../engine/actor-effects-and-modifier-composition.md),
  [actor power presentation](../engine/actor-power-presentation.md).

### SM13 — survive-until and scripted loss

- **Story.** `arcs/art-colonization.md` (two-on-one encounter).
- **Gap.** `fight_to_yield` and `AllowDamage` exist. No encounter ends in
  a planned player loss.
- **Build.** An encounter objective "survive until a condition", and an
  authored loss outcome that hands control to a scene (SM2), not to
  game over.
- **Done when.** A boss with no damage path survives the player; an
  ally's scripted hit ends the fight; the loss scene plays.
- **Owner.** [boss encounter architecture](../../systems/boss-encounter-architecture.md).

### SM14 — learned portal techniques

- **Story.** `progression.md` (D20 teachers), `worlds/gate-network.md`
  (portal difficulty).
- **Gap.** The portal gun and move-held portals exist. No sword move
  opens a portal; no cost depends on the distance between the mouths.
- **Build.** A moveset hit that spawns a portal pair through the
  existing move extension. A cost curve over mouth separation, with a
  sweet spot, in data. Travel between simulation islands stays an
  authored transition.
- **Done when.** A slash opens a pair at a chosen distance, and its cost
  follows the authored curve.
- **Owner.** [portals](../../systems/portals.md). Portal work stays in
  the main session.

### SM15 — field recharge and remote messages

- **Story.** `progression.md` (D16 wireless candidates).
- **Build.** A charge meter with a fixed number of field refills that a
  station restores (SM6). Remote conversation: a Yarn call that opens a
  dialogue with an absent character when a coverage condition is true.
- **Owner.** [persistence, settings and progression](../../systems/persistence-settings-and-progression.md).

## Phase 4 — independent arcs and breadth

No story slice needs these soon. Build each one when its first
adventure is selected.

- **SM16 map writing and sources** (`progression.md` D8,
  `arcs/cartographers.md`). The map has visited rooms, survey charts,
  pins and NPC markers. Add: the map needs a map item (`fieldsurvey`);
  a map-writing capability extends charts by exploration; shops sell
  signed maps; a "reported point" pin kind. Owner: the map menu
  (`ambition_menu::map`) and [world layers](world-layers-and-travel.md).
- **SM17 railway service state** (`arcs/western-railway.md`). Build on
  SM1 T4 and SM11: route sections with a condition (running, degraded,
  closed) that trains, timetables and detours read. A collapse closes
  sections and makes foot routes matter.
- **SM18 continuous surface-to-space travel** (`arcs/stargan-voyages.md`).
  Needs gravity toward a body's centre (curved surfaces CV5), orbit
  motion, a pilotable vessel, and residency across a large continuous
  space. The [curved surfaces](../engine/curved-surfaces-and-local-gravity.md)
  page says not to build CV5 yet. Do a design spike before any code:
  one planet, one moon, one vessel.
- **SM19 small activities** (`adventures/lost-wedding-ring.md`,
  `composition.md`, `adventures/boss-dimension.md`). Metal detecting (a
  held detector that finds buried pickups), instruments a player can
  play, an optional rhythm encounter, and a short confetti burst that a
  cutscene can fire on one character. Owner:
  [minigame activities](../engine/minigame-activities.md).
- **SM20 economy breadth** (`progression.md` economy). Valuable items
  with a sale value, and a merchant that buys them. One currency stays.
- **SM21 mounts and flight cost** (`progression.md`, `worlds/western.md`).
  Bear and strandbeest mount classes in data; a fuel meter for flight
  and glide.
- **SM22 intended route and narrator** (`continuity.md`). Tag the
  intended choice in Yarn data so that a dev playthrough reads the
  route, not Rust constants. An optional narrator avatar that a scene
  condition on deviation can call. Neither blocks play.

## Choices this plan makes

These are reversible defaults. Jon can overturn any of them.

| Question | Default | Reason |
|---|---|---|
| The story defers a general day/night clock, but the engine has `DayClock`. Does rest use it? | Yes. Rest advances `DayClock`; no story beat waits on time of day unless a scene authors that. | One clock; the story only forbids a clock that decides story events. |
| Do forms stack? | No. A form takes one exclusive slot until a story form needs to stack. | Simplest rule that the existing `exclusive_slot` supports. |
| Space travel scope | A design spike only, then a decision. | The cost is large and no near story slice needs it. |
| Co-op progression | Abilities and forms per body; story facts shared. | Matches Q129 and the per-actor gate rule. |
| Act Zero knowledge flags | Keep them until Act Zero accepts its route; then move to SM5. | Do not destabilize the route under review. |

## Order and first cuts

1. **SM0**, then **SM3** and **SM6**: small, and they make the
   progression gates real, with their god-mode overrides.
2. **SM1** T1–T2 with **SM2**: the train fall is the next main-story set
   piece and the largest engine gap in Phase 1.
3. **SM4** and **SM5**: SM4 also gives Act Zero a real follow; SM5
   replaces Act Zero's hand-copied news after its route review.
4. **SM7** and **SM8** together: the gate operation needs both.
5. The rest of Phase 2, then Phase 3 in story order.

Before each item, re-read its story pages and check the engine status
again. This page reasons from source at one commit; a peer may have
landed part of an item since.
