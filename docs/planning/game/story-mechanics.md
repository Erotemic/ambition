# Story mechanics and their owners

Use [From story to playable systems](story-to-play.md) for the next
work and the source comparison at `f8518a6acb`. That pass uses the
private story revision `fe07fff`. <!-- cite-ok: ambition_story commit -->
See the private `docs/storylines/playable-handoff.md` for scene decisions.
This page keeps the SM numbers, the authoring vocabulary and the intended
behaviour of each mechanic. A working part can still need integration.

- **Original story source** — the sibling `ambition_story` repository at
  revision `860a9d3` (2026-12-21). Start at `docs/storylines/OVERVIEW.md`, <!-- cite-ok: ambition_story commit -->
  `arcs/main-story.md`, `progression.md` and `continuity.md`. Each item
  below names its other story pages, relative to `docs/storylines/`.
  Keep private plot details in the story repository.
- **Original engine audit** — source reading on 2026-12-22 at `1db01fbed9`, with a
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
| SM18 | the design spike, first pass: [continuous space travel](../engine/continuous-space-travel-spike.md), run 2026-12-22. A walker grounds only on a cardinal down, a whole-room down turn hands over smoothly, and a rider crosses a room edge at train speed. Each outdoor room of the Western opens on a sky that goes up to space over the round planet, and you land where you come down; from space you can go on to the aliens' little moon or a comet, at warp or through rocks that break (2026-12-23). Each dimension has its own space (2026-12-26) | a row of `PLANETS` in `sky.rs`; `sky/chart.ron` | the ship; the voyages |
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

## How to read the scene checks

The implementation table above gives the first version of each part.
The checks below describe the intended result. Use them to find the
remaining work in a scene. The original phase numbers group related
mechanics. They do not set the order of travel.

## Phase 1 — Western arrival and the family (story Acts 2–3)

Start with the [ride and repair](story-to-play.md#a-ride-a-separation-and-a-return).

### SM0 — story start profile and god-mode overrides

- **Story.** `progression.md` (starting kit), `arcs/opening-handoff.md`.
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
- **Done when.** A headless test puts a body on a moving
  train, crosses two rooms, knocks the body off, and finds it in the
  room under the fall point. A portal on a car carries a straddling
  body.
- **Owner.** [kinematic world objects](../engine/kinematic-world-objects.md).
  See also [the railway](seamless-railway.md) for the current room layout.

### SM2 — story knockout and wake elsewhere

- **Story.** `arcs/main-story.md` (Act 2).
- **Done when.** A test loses a scripted fight, the player wakes at the
  anchor, and a save and load during the black screen does not repeat
  or lose the move.
- **Owner.** [mortality and death styles](../../systems/mortality-and-death-styles.md);
  presentation in [Act Zero](act-zero.md#act0-power--scouts-picture-and-sound).

### SM3 — teachers grant abilities

- **Story.** `progression.md` (capability catalog, D20 teachers),
  `arcs/western-family.md`.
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
- **Done when.** A companion follows the player across three rooms and a
  door, fights on the way, and rejoins after the player leaves it two
  rooms behind.
- **Owner.** [autonomous character travel](../../systems/character-journeys.md).

### SM5 — per-character knowledge

- **Story.** `continuity.md` (knowledge and witnesses),
  `arcs/mallory-investigation.md`, and the private
  `authoring/dialogue-protocol.md`.
- **Sequence.** Keep the authored meetings. Use `resident.tell` for a
  deliberate report and `news.` only for facts that can spread freely.
- **Done when.** Tell one character a fact; a second character learns it
  only after they meet, and dialogue for both branches on it.
- **Owner.** [world facts, observations and memory](../engine/world-facts-observations-and-memory.md).

### SM6 — deliberate rest and waiting; station restock

- **Story.** `progression.md#charging-and-waiting`, `continuity.md`
  (everyday schedules and access).
- **Already planned.** The station lock before Garrett's lesson and the
  single first night are Act Zero work ([§2, step 6](act-zero.md#2-make-the-first-ten-minutes-worth-replaying)).
  This item adds the general parts.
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
- **Done when.** Remove an NPC, a crate and a wall cell; save and load;
  restore all three with their identity.
- **Owner.** [Selective changes](story-to-play.md#change-one-part-of-a-place) and [instance lifetime](../../systems/construction-and-session-lifetimes.md#lifetimes)
  for placement identity.

### SM8 — gate authority and gate sickness

- **Story.** `worlds/gate-network.md`, `arcs/western-independence-and-aftermath.md`.
- **Done when.** A credential lets one body dial one address; replacing
  a controller makes that gate refuse an incoming call; a biological
  companion arrives unsteady and recovers.
- **Owner.** [gate network](gate-network.md).

### SM9 — guard alert and unobserved conditions

- **Story.** `arcs/fia.md` (night gate operation),
  `arcs/opening-handoff.md` (eavesdrop is a pitch only).
- **Done when.** A guard that sees the player raises an alarm; a talk
  starts only when no guard sees the player.
- **Owner.** [bounded perception and attention](../engine/bounded-perception-and-attention.md).

### SM10 — visible capture and rescue

- **Story.** `arcs/western-independence-and-aftermath.md`,
  `arcs/castle-godwin.md`.
- **Done when.** Enemies take an NPC out of the room on screen, the NPC
  is in a cell, and after release it follows the player to a gate.
- **Owner.** Use [character journeys](../../systems/character-journeys.md)
  and the mount rules for a captive. Use [item custody](../engine/item-custody-and-accounting.md)
  for goods in the [workshop raid](workshop-raid-simulation-and-staging.md).

### SM11 — region state and town defense

- **Story.** `arcs/western-independence-and-aftermath.md`,
  `arcs/art-colonization.md`, `worlds/western.md` (ranch night watch).
- **Done when.** Changing a region's state changes its population, shops
  and music in every room without per-placement flags.
- **Owner.** [world facts, observations and memory](../engine/world-facts-observations-and-memory.md)
  for the state; [enemy patterns](enemy-patterns.md) for the encounter.

## Phase 3 — travel, study and late power (story Acts 5c–6)

### SM12 — aura forms and combat modifiers

- **Story.** `progression.md#endgame-scout-forms`.
- **Done when.** Putting on a form changes damage dealt and taken in a
  headless fight, and removing it restores the values.
- **Owner.** [actor effects and modifiers](../engine/actor-effects-and-modifier-composition.md),
  [actor power presentation](../engine/actor-power-presentation.md).

### SM13 — survive-until and scripted loss

- **Story.** `arcs/art-colonization.md` (two-on-one encounter).
- **Done when.** A boss with no damage path survives the player; an
  ally's scripted hit ends the fight; the loss scene plays.
- **Owner.** [boss encounter architecture](../../systems/boss-encounter-architecture.md).

### SM14 — learned portal techniques

- **Story.** `progression.md` (D20 teachers), `worlds/gate-network.md`
  (portal difficulty).
- **Done when.** A slash opens the selected end. A second slash moves
  that end until the holder selects the other end.
- **Owner.** [portals](../../systems/portals.md). Portal work stays in
  the main session.

### SM15 — field recharge and remote messages

- **Story.** `progression.md` (D16 wireless candidates).
- **Owner.** [persistence, settings and progression](../../systems/persistence-settings-and-progression.md).

## Phase 4 — independent arcs and breadth

Use the implementation table for the available parts. The examples
below describe their intended uses.

- **SM16 map writing and sources** (`progression.md` D8,
  `arcs/cartographers.md`). The map has visited rooms, survey charts,
  pins and NPC markers. Use the profile's map and writer rules.
  A reported point can appear without a visit. Try signed maps at a shop. Owner: the map menu
  (`ambition_menu::map`) and [world layers](world-layers-and-travel.md).
- **SM17 railway service state** (`arcs/western-railway.md`). Build on
  SM1 and SM11. Give each section a service state for the trains,
  timetables and detours. A collapse closes
  sections and makes foot routes matter.
- **SM18 continuous surface-to-space travel** (`arcs/stargan-voyages.md`).
  Follow the [continuous flight plan](../engine/continuous-space-travel-spike.md).
  Try one planet, one moon and one vessel. Use the
  [local gravity plan](../engine/curved-surfaces-and-local-gravity.md)
  where a walking surface changes direction.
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
| Space travel scope | Continuous flight. | See the [travel decision](../engine/continuous-space-travel-spike.md). |
| Co-op progression | Abilities and forms per body; story facts shared. | Matches Q129 and the per-actor gate rule. |
| Act Zero knowledge | Use SM5 and keep explicit delivery. | A meeting can change what each person knows. |
