# Story mechanics: what the story needs that the engine does not have

**Open plan.** This page lists the gameplay mechanics that the story
requires after the opening, compares each one with the engine, and
gives an order in which to build the missing parts. It does not own
any single mechanic. Each work item names the owner document that
gets the detailed design when work starts.

- **Story source:** the sibling `ambition_story` repository at
  revision `860a9d3` (2026-12-21). Read `docs/storylines/OVERVIEW.md`,
  `arcs/main-story.md`, `progression.md`, `continuity.md` and the arc
  pages named in each item. The story repository is private. Keep plot
  detail there; this page names mechanics, not plot.
- **Engine audit:** source reading on 2026-12-22 at `1db01fbed9`. No
  build, test or game run was done. Status words below are
  **reasoned from source**, not measured in play.
- **Boundary:** [Act Zero](act-zero.md) owns the opening through
  Halfway Siding. This page owns mechanics that later acts need, and
  general mechanics that the opening only touches. When an Act Zero
  item already covers a gap, this page points to it and adds nothing.

## Design rules for every item

- One body, one path. A new mechanic is a capability, controller or
  authored data on the common actor, never a player-only system.
- Portal support is structural. A moving train, an erased body or a
  carried captive must behave correctly while it straddles a portal.
- All new durable state is rollback state and saves with the game.
- Named content goes in data. A Rust table that names a story
  character is scaffolding.
- Gates are per actor. A route that one body can use does not open for
  the whole party.
- **Every restriction has a god-mode override.** When an item makes the
  player start weaker or locks a route, the same change adds a switch
  on the developer God Mode page that lifts it. The switch changes what
  the body can do now; it does not write story flags or the save. A
  restriction without its override is not done.
- Distinguish a story outcome from a repeatable fight. A rematch, a
  room replay or a rest never undoes a unique story result.

## What already exists (content work only)

These story needs have an engine base. Use them; do not rebuild them.

| Story need | Engine base |
|---|---|
| Story flags, one-time scenes, durable fates | `world_facts.rs`, `save_data.rs`, scene `seen_flag`, `RespawnPolicy` |
| Nonblocking barks during a fight | cutscene `Say` beat, catalog bark pools |
| Resident work, meals, sleep; a day clock | [NPC lives](../../systems/npc-lives.md), `ambition_time::day` |
| Lantern soft gate in dark places | [dark rooms](../engine/dark-rooms-and-tunnels.md) |
| Keys, barred doors, shortcuts after a boss | `door_locks.rs`, `door_locks.ron` |
| Blink with range and wall tiers | `line_teleport.rs`, `BlinkWallTier` |
| Double jump, wall climb, dash tiers, grapple, Mark/Recall | `abilities.rs`, `items.ron` |
| Possession that keeps the target's own kit | `control/possession.rs` |
| Escalating enemy variants (Power Creeps) | five `power_creep` tiers |
| Texas hold'em with story flags | [poker](../../systems/poker.md) |
| Game-show stage | [Monty show](monty-show-exhibition.md) |
| Mounts and giant backs | ADR 0020, `ambition_mount` |
| Unequal abilities in co-op | [multiplayer](multiplayer.md), per-actor gates |
| A boss that flees undefeated; first victory versus rematch | `fight_to_yield`, `boss.cleared` |

**Dev defaults hide gates.** The developer map reveals every room,
every gate address starts known, the lantern and dash are starting
items. Story play needs a story start profile that removes these.
This is item SM0.

## Gap summary

Status: **M** missing, **P** partial. Phase is the build order below.

| ID | Mechanic | Story customer | Status | Phase |
|---|---|---|---|---|
| SM0 | Story start profile (no dev gifts) | every capability gate | P | 1 |
| SM1 | Moving trains across rooms | Western bridge fall, train fight, diagnostic ride, later callback | M | 1 |
| SM2 | Story knockout and wake elsewhere | thrown from the train, repair in a workshop | P | 1 |
| SM3 | Teachers grant abilities | dash from a teacher, later double jump | P | 1 |
| SM4 | Player-led companions | outings, fetch errands, rescued captive to a gate | M | 1 |
| SM5 | Per-character knowledge and its transfer | who knows a death, investigation leads, witnesses | P | 1 |
| SM6 | Station lock, deliberate rest and waiting | first charge, "rest until later", time skips | P | 1 |
| SM7 | Erasure: remove and restore | the Void power, sample experiments, removing a gate part | M | 2 |
| SM8 | Gate authority and gate sickness | credentials, sovereign controller, dial-in refusal | P | 2 |
| SM9 | Guard alert and unobserved conditions | night operation, optional eavesdrop | P | 2 |
| SM10 | Visible capture and rescue | an ally taken at the start of an invasion | P | 2 |
| SM11 | Region state and town defense | occupation, invasion, collective defense | P | 2 |
| SM12 | Aura forms and combat modifiers | late transformations, NPC transformations | P | 3 |
| SM13 | Survive-until and scripted loss | a two-on-one fight the player cannot win | P | 3 |
| SM14 | Learned portal techniques | portal study, a portal-opening slash | P | 3 |
| SM15 | Field recharge and remote messages | wireless receiver, wireless messaging | M | 3 |
| SM16 | Map writing and map sources | cartographers, map shops, reported points | P | 4 |
| SM17 | Railway service state | boom, overload, collapse, detours | M | 4 |
| SM18 | Continuous surface-to-space travel | the Ship of the Imagination voyages | M | 4 |
| SM19 | Small activities | metal detecting, instruments, delight burst | M | 4 |
| SM20 | Economy breadth | valuables, pawn shops | P | 4 |
| SM21 | More mounts; flight fuel | bear, strandbeest, flight cost | P | 4 |
| SM22 | Intended route and deviation narrator | dev route playthrough, optional narrator | M | 4 |

## Phase 1 — Western arrival and the family (story Acts 2–3)

These block the next story slice after Act Zero.

### SM0 — story start profile

- **Gap.** `DEVELOPER_MAP_BY_DEFAULT`, `start_known: All` and
  `starting: 1` on the dash and lantern items open every gate.
- **Build.** One authored start profile per mode (story, sandbox,
  developer). A new story game reads the story profile. Tests that
  need the dev kit name the developer profile.
- **God mode.** `GodMode` in `ambition_dev_tools` already has undying,
  full mana, overwhelming damage, phase-skipping shots, open locked
  doors and (with the master switch) unlock all abilities. Add the
  overrides that the story start needs: reveal the whole map, know
  every gate address, put every item in reach (lantern included), and
  pass every prepared `LockWall` condition. Later items add their own
  row to this table:

  | Restriction | Override |
  |---|---|
  | SM3 ability not taught yet | unlock all abilities (exists) |
  | SM6 station locked before the lesson | station always works |
  | SM8 no dial authority, gate sickness | dial any address; no sickness |
  | SM12 form not earned | put on any form |
  | SM15 field refills used up | refills stay full |
  | SM16 no map item or map writing | reveal the whole map |
  | SM21 flight fuel | fuel stays full |

- **Done when.** A story new game has no map, no addresses, no dash and
  no lantern, and the sandbox still has all of them. With god mode on,
  the same story game can reach every room and use every ability, and
  turning god mode off returns the story state unchanged.
- **Owner.** [systemic progression](systemic-progression.md).

### SM1 — moving trains

- **Story need.** A long train that moves through the Western map.
  Bodies stand and fight on its roof and fall off it. A ride where a
  character asks the locomotive to change speed. Several trains on a
  cyclic line. Locomotives are characters, not props.
- **Engine now.** Moving platforms carry riders inside one room. The
  frontier rail belt draws cars as props over stationary decks. No
  platform crosses a room edge. K5 path-following platforms have no
  customer.
- **Build.**
  1. Land K5 with the train as its first customer: a multi-car
     platform chain on one authored path.
  2. A train is a kinematic object with its own frame of reference.
     Riders keep their relative position while the train moves. See
     [frames](../engine/frame-awareness.md).
  3. Cross-room custody: a train and its riders cross a room edge as
     one unit, using
     [cross-room travel and custody](../engine/cross-room-travel-and-custody.md).
  4. A speed command that a script or the locomotive character sets.
  5. Offscreen trains advance on a timetable at dormant cost; only the
     train in a live room simulates.
  6. Crush policy: the train is high motion authority (queue CRUSH).
- **Done when.** A headless test puts a body on a moving train, crosses
  two rooms, knocks the body off, and the body lands in the room under
  the point where it fell. A portal on a car carries a straddling body.
- **Owner.** [kinematic world objects](../engine/kinematic-world-objects.md).
  Largest Phase 1 item; start it first.

### SM2 — story knockout and wake elsewhere

- **Gap.** A body can be beaten without death and the power-off picture
  exists, but no beat moves the player to another room after a defeat.
- **Build.** One authored operation: knock out a body, play the
  Act Zero "loss of consciousness" presentation, then place the body
  at a named anchor in another room with an authored amount of time
  passed. The next scene owns recovery. The same operation serves an
  NPC.
- **Done when.** A test loses a scripted fight, the player wakes at the
  anchor, and save and load during black does not duplicate the move.
- **Owner.** [mortality and death styles](../engine/mortality-and-death-styles.md);
  presentation in [Act Zero](act-zero.md#act0-power--scouts-picture-and-sound).

### SM3 — teachers grant abilities

- **Gap.** Abilities are inventory items, and `give_item` can grant
  them. Dash starts in the bag. No item grants double jump.
- **Build.** Remove dash from the story start (SM0). Add a double-jump
  item. A teaching scene grants an item to the body the player
  controls, not to the party. Write down which abilities belong to the
  body and which are knowledge, as
  [runtime equipment](../engine/runtime-equipment-and-character-composition.md)
  proposes.
- **Done when.** A teacher scene grants dash; save, load and possession
  of another body keep it on the right body.
- **Owner.** [ability loadout](ability-loadout.md).

### SM4 — player-led companions

- **Story need.** "Scout leads navigation." A companion follows the
  player through edges and doors, fights beside them, waits, and
  catches up when left behind. A rescued captive walks with the player
  to a gate. A companion can suggest a destination.
- **Engine now.** `expedition.join` makes the player follow an NPC
  leader. `PartyTravel` moves player seats only. No follow verb exists.
- **Build.** A follow relation on the common actor: leader = any body,
  including the player. Use the autonomous travel planner to reach the
  leader's room. Combat uses `join_fight`. Leaving the relation is an
  authored or player choice. A suggestion is a map marker the companion
  sets (SM16).
- **Done when.** A companion follows the player across three rooms and a
  door, fights on the way, and rejoins after the player leaves it two
  rooms behind.
- **Owner.** [autonomous character travel](../engine/autonomous-character-travel.md).

### SM5 — per-character knowledge

- **Gap.** `SocialBook.knows` is authored and fixed. Only harm and death
  are learned in play. "Alice knows" is a global flag, and scenes copy
  news between NPCs by hand.
- **Build.** OBS3: a saved per-character fact store. A body learns a
  fact by witness, by dialogue, or from another body. Two characters
  who meet and share a relation exchange the facts marked as news.
  Yarn reads `knows(character, fact)`.
- **Done when.** Tell one character a fact; a second character learns it
  only after they meet, and dialogue for both branches on it.
- **Owner.** [world facts, observations and memory](../engine/world-facts-observations-and-memory.md).

### SM6 — station lock, rest and waiting

- **Gap.** The shrine always heals and saves. Time only jumps to the
  next named phase from a script.
- **Build.**
  1. A prepared condition on a station that disables heal and save
     until a flag is set.
  2. Fast charge restores health, mana and authored consumable stock,
     and never advances story time.
  3. A "rest or wait" choice for a duration or until a phase. It
     advances the day clock and lets scenes with `starts_when` on time
     start. Offscreen residents catch up.
- **Done when.** Before the lesson the station refuses; after it, fast
  charge never starts a story scene, and a long rest does.
- **Owner.** [checkpoint restoration](../engine/checkpoint-restoration-protocol.md).

## Phase 2 — the Void and independence (story Acts 4–5)

### SM7 — erasure: remove and restore

- **Story need.** A character's power removes bodies, objects, terrain
  and a single part of a machine. The story keeps erasure separate from
  defeat and from death. A later scene restores what was erased. A
  research scene throws samples into a stationary Void.
- **Engine now.** Nothing. Mortality has kill and death styles;
  breakables break by damage.
- **Build.** A new outcome, `Removed`, beside `Beaten` and `Killed`. A
  removed instance keeps a saved tombstone that records what it was,
  so that an authored restore can put it back. A removal volume
  consumes thrown items and bodies that enter it. A machine can author
  removable parts; removing one changes the machine's state (for a
  gate, see SM8). Removal of a body that straddles a portal removes
  both halves.
- **Done when.** Remove an NPC, a crate and a wall cell; save and load;
  restore all three with their identity.
- **Owner.** New engine page `engine/erasure-and-restoration.md`, with
  [instance lifetime](../engine/instance-lifetime-provenance-and-persistence.md)
  for tombstones.

### SM8 — gate authority and gate sickness

- **Gap.** Dialing ignores authority by design ("no faction refuses a
  dial"). The `gateauthorization` item exists but nothing reads it.
  Gate sickness is only staged poses.
- **Build.**
  1. A per-gate controller policy: who may dial out, which callers are
     accepted. A credential item is one input. A controller is a
     removable part (SM7) and an installable part.
  2. A checkpoint pass stays separate from dial authority.
  3. Gate sickness as a timed status effect on biological bodies,
     with per-character susceptibility in data. Robots are immune.
- **Done when.** A credential lets one body dial one address; replacing
  a controller makes that gate refuse an incoming call; a biological
  companion arrives unsteady and recovers.
- **Owner.** [gate network](gate-network.md).

### SM9 — guard alert and unobserved conditions

- **Gap.** Perception and sight lines exist. There is no alert state
  and no "unobserved" condition.
- **Build.** An alert level per guard from the existing perception
  (calm, suspicious, alarmed), and a scene condition "no hostile body
  perceives the player". Keep it small: the story does not want a
  stealth game, only a night operation and an optional overheard talk.
- **Done when.** A guard that sees the player raises an alarm; a talk
  starts only when no guard sees the player.
- **Owner.** [bounded perception and attention](../engine/bounded-perception-and-attention.md).

### SM10 — visible capture and rescue

- **Gap.** Capture is `stage_offscreen` at a fade. No enemy takes a body
  on screen, and the player cannot be captured.
- **Build.** A capture verb: a captor subdues a beaten body and carries
  or escorts it to a holding anchor, using held-item custody for
  carried bodies. Rescue releases it; the released body follows the
  player (SM4).
- **Done when.** Enemies take an NPC out of the room on screen, the NPC
  is found in a cell, and after release it follows the player to a
  gate.
- **Owner.** [item custody](../engine/item-custody-and-accounting.md) and
  [workshop raid](workshop-raid-simulation-and-staging.md) (the looter
  role uses the same carry).

### SM11 — region state and town defense

- **Gap.** Waves, factions and `form_up` exist. Occupation is per-
  placement flags only. There is no invasion across rooms.
- **Build.** A region state (for example peace, invasion, occupied,
  liberated) that placements, shops, music and dialogue read through
  one condition. An invasion is an encounter that spans several rooms
  with allied defenders from the residents' own kits.
- **Done when.** Changing a region's state changes its population,
  shops and music in every room without per-placement flags.
- **Owner.** [open-world runtime and residency](../engine/open-world-runtime-and-residency.md).

## Phase 3 — travel, study and late power (story Acts 5c–6)

### SM12 — aura forms and combat modifiers

- **Gap.** Forms with their own look and kit exist. `NumericAttribute`
  has only movement terms. The persistent aura field (R1) is open.
- **Build.** Add damage, defense and attack-recovery modifiers to the
  modifier composition. A form grants modifiers, a look, an aura and
  extra moves. Forms can stack or exclude by slot.
- **Done when.** Putting on a form changes damage dealt and taken in a
  headless fight, and removing it restores the values.
- **Owner.** [actor effects and modifiers](../engine/actor-effects-and-modifier-composition.md),
  [actor power presentation](../engine/actor-power-presentation.md).

### SM13 — survive-until and scripted loss

- **Gap.** `fight_to_yield` and `AllowDamage` exist; no encounter can end
  in a planned player loss.
- **Build.** An encounter objective "survive until a condition", plus an
  authored loss outcome that hands control to a scene (uses SM2), not
  to game over.
- **Done when.** A boss with no damage path survives the player; an
  ally's scripted hit ends the fight; the loss scene plays.
- **Owner.** [boss encounter architecture](../../systems/boss-encounter-architecture.md).

### SM14 — learned portal techniques

- **Gap.** The portal gun and move-held portals exist. No sword move
  opens a portal; no cost depends on mouth separation.
- **Build.** A moveset hit that spawns a portal pair through the
  existing move extension. A cost curve over mouth separation with a
  sweet spot, in data. Cross-island travel stays an authored
  transition.
- **Done when.** A slash opens a pair at a chosen distance and its cost
  follows the authored curve.
- **Owner.** [portals](../../systems/portals.md). Portal work stays in
  the main session.

### SM15 — field recharge and remote messages

- **Build.** A charge meter with a fixed number of field refills that a
  station restores (SM6). Remote conversation: a Yarn call that opens a
  dialogue with an absent character when a coverage condition is true.
- **Owner.** [persistence and progression](../../systems/persistence-settings-and-progression.md).

## Phase 4 — independent arcs and breadth

These have no near story slice. Build each one when its first adventure
is selected.

- **SM16 map writing and sources.** The map exists with survey charts
  and pins. Add: the map needs a map item; a map-writing capability
  extends charts by exploration; shops sell signed maps; a "reported
  point" pin kind. Owner: the map menu (`ambition_menu::map`) and
  [world layers](world-layers-and-travel.md).
- **SM17 railway service state.** Build on SM1 and SM11: route sections
  with a condition (running, degraded, closed) that trains, timetables
  and detours read. Collapse closes sections and opens foot routes.
- **SM18 continuous surface-to-space travel.** Needs a field gravity
  toward a body's centre (curved surfaces CV5), orbit motion, a
  pilotable vessel, and residency across a large continuous space.
  The curved-surfaces page says not to build CV5 yet. Run a design
  spike before any code: one planet, one moon, one vessel.
- **SM19 small activities.** Metal detecting (a held detector that
  reads buried pickups), instruments a player can play, an optional
  rhythm encounter, and a short confetti burst a cutscene can fire on a
  character. Owner: [minigame activities](../engine/minigame-activities.md).
- **SM20 economy breadth.** Valuable items with a sale value, and a
  merchant that buys them. One currency stays.
- **SM21 mounts and flight cost.** Bear and strandbeest mount classes in
  data; a fuel meter for flight and glide.
- **SM22 intended route and narrator.** Tag the intended choice in Yarn
  data so a dev playthrough reads the route, not Rust constants. An
  optional narrator avatar that a scene condition on deviation can
  call. Neither blocks play.

## Order and first cuts

1. **SM0**, then **SM3** and **SM6**: small, and they make the
   progression gates real.
2. **SM1** with **SM2**: the train fall is the next main-story set
   piece and the largest engine gap in Phase 1.
3. **SM4** and **SM5**: they also fix Act Zero rough spots (reunion
   presence, news by hand).
4. **SM7** and **SM8** together: the gate operation needs both.
5. The rest of Phase 2, then Phase 3 in story order.

Before each item, re-read its story pages and re-check the engine
status. This page reasons from source at one commit; a peer may have
landed part of an item since.
