# Tracks — parked work and its triggers

**State:** live. Work that is worth keeping and that nobody does now. The pages in
[`queues/`](queues/README.md) select the work; this page does not.

A row has the claim, the trigger and the owner. Start a row only when its trigger
occurs. Before that, look if the thing is still missing in the source. Then put it on a
queue page with one result that a reader can check, and delete the row here. Do not put a
row here that only repeats an owner page.

When a queue is empty, take new work in this order, unless Jon says otherwise:

1. What Jon reports.
2. What Ambition needs, when it also gives the engine a reusable part.
3. Correct state, lifetimes and construction.
4. A measured problem of speed or build time.
5. Ownership and SDK work that has a real user.
6. A row below whose trigger occurred.

## World and content

| Claim | Trigger | Owner |
|---|---|---|
| Discovery start: a new player knows few gate addresses (`start_known: Discovered`) | a release build | [gate network](game/gate-network.md) |
| Tolls, freight bands, outage times and a checkpoint guard at the gates | a story that needs one | [gate network](game/gate-network.md) |
| A Life board that bodies stand on, and a live gun on the arena screen | a story or a room that needs it | [automaton](game/automaton-dimension.md) |
| War or poker in more places, and more card games | Jon asks | [card tables](../systems/card-tables.md) |
| A news report at QED-TV that reads facts of the world | a story that needs it | [world facts](engine/world-facts-observations-and-memory.md) |
| Springtime: the city at war, the residence and a boss | the story settles there | [springtime](game/springtime.md) |
| The capital, route, name and music of the Supreme Leader (Q182, Q183) | the story goes there | [bosses](game/bosses.md) |
| Kits of their own for Jem and Dill | Jon decides | [local multiplayer](../systems/local-multiplayer-and-views.md) |
| Beds of room sound | Jon approves the sounds; there is no channel yet | [audio and effects](../systems/audio-and-vfx.md) |
| The train as a room of its own | Jon takes it up again | [railway](game/seamless-railway.md) |
| More work on History | Jon asks: History is Development | [History](game/history-dimension.md) |
| Where Scout learns dash, air jump, blink, flight, shield, roll and grab | Jon decides, "for later" | [ability loadout](game/ability-loadout.md) |
| A wall that pushes or crushes a body when it comes back (`SolidReturn::Crush`) | a room with a trap wall. First find what lock walls do with a body in the way | [obstruction](../systems/collision-geometry-and-secondary-physics.md#obstruction-and-crushing) |
| Beams, wind, pendulums and falling rocks as hazards; the art of some exists | the mechanic exists: a real force zone, or a contact that turns | [LDtk hazards](../recipes/ldtk-authoring.md#hazards) |
| A strike that finds its place on real ground (`ground_strike`) | a second user, or a treant on ground that is not flat | `movesets/treant.ron` |

## Combat, characters and AI

| Claim | Trigger | Owner |
|---|---|---|
| An aura profile in data | a second character with the same list of parts | [power presentation](engine/actor-power-presentation.md) |
| Presets for repeated enemies, and character inspection | authors repeat the same rows | [character package](engine/character-authoring-package.md) |
| A body that looks for the nearest of many (crowd percept, watchlist) | a measured cost in a shipped room | [perception](engine/bounded-perception-and-attention.md) |
| The views of the world that a script brain asks for (OBS3) | a script asks for one | [agentic characters](engine/agentic-character-runtime.md) |
| Generated dialogue and model memory | Jon selects a provider | [reactive characters](game/reactive-characters-and-dialogue.md) |
| One contact memory for each strike pulse | a shipped move shows the fault | [combat model](engine/combat-model.md) |
| A wound that stays when the room retires (Q149) | a named rival or person needs it | [open world](engine/open-world-runtime-and-residency.md) |
| The goods of a person at death | an act needs it | [items](engine/item-custody-and-accounting.md) |
| Old looks of a character as skins, and the audit of eras (Q170) | Jon asks | [generations](game/character-generations.md) |
| Hurt shapes that follow the rig on each body, and ragdolls | Jon approves the shapes: damage changes | [rigged animation](engine/runtime-rigged-sprite-animation.md) |
| Helmets, grips and fitted armour | a character in the game needs one | [equipment](engine/runtime-equipment-and-character-composition.md) |
| Resource handles that are prepared, and more than one empowerment | a second Ambition resource | [actor resources](engine/composable-actor-resources.md) |

## Movement, portals and space

| Claim | Trigger | Owner |
|---|---|---|
| New collision profiles, paired feet on moving lines | a named body that rectangles do not serve | [profiles](engine/environmental-collision-profiles.md) |
| Curved planets to walk on | a scene needs more than the flat ring | [curved surfaces](engine/curved-surfaces-and-local-gravity.md) |
| Rules that take world +y as down: falling bodies, stand-to-break, ledge release, speech bubbles and others | a room turns gravity where one runs | [frames](../architecture/frame-awareness.md) |
| A portal on or in the way of a moving platform | Jon talks it over; new portal features need his request | [portals](engine/portal-parts-similarity-and-chirality.md) |
| A key that steps through targets that overlap | Jon talks over Interact (2026-07-29) | [interaction](../systems/interaction.md) |
| The choice between displacement and surface drag for a moving thing | a second user of `KinematicPath` needs it | [kinematic objects](engine/kinematic-world-objects.md) |
| A gravity plate to step on | a room wants one. It is an input to `BaseGravity` (Q137) | [gravity](../concepts/movement-collision.md) |
| A 3D world (Slower Light) | a real 3D game | [slower light](engine/slower-light.md) |

## Players, network and views

| Claim | Trigger | Owner |
|---|---|---|
| Transport, handshake, reconnect, spectators | Jon selects online play | [netcode](engine/netcode.md) |
| Gaps of guest prediction (HP1 to HP5) | online play is selected | [hosted prediction](engine/hosted-prediction-contract.md) |
| A pause of one live room, and a pause that peers agree on | online play, or two players in two rooms who ask for it | [pause](../systems/hosted-multiplayer.md#pause) |
| The orientation of a shared view, and prompts for each view | two players whose bodies have a different down | [multiview](engine/multiplayer-and-multiview.md) |
| A read-only view of devices, seats and claims | work on the controller menus (Jon asked for it) | [participant actions](engine/participant-action-system.md) |
| Two live copies of one authored room | a game needs them; Ambition joins the copy that is live (Q188) | [open world](engine/open-world-runtime-and-residency.md) |
| A phone screen: the inventory face, and a pause with the touch gamepad hidden | mobile work is selected (Q165, Q178) | [UI](engine/ui-localization-and-accessibility.md) |
| Rumble | Jon asks; stubs are fine until then | `ambition_input` |
| A guest at a hosted card table | online play is selected | [minigames](engine/minigame-activities.md) |

## Presentation and sound

| Claim | Trigger | Owner |
|---|---|---|
| Reflected view after a mirror portal | Q189 | [questions](awaiting-maintainer-decision.md) |
| Musical pickups, stingers and layers timed by samples | an authored piece needs one | [music](engine/music-programs-and-playback.md) |
| Two tracks inside one frontend route | a stage theme and a winner theme that two routes cannot give | [music](engine/music-programs-and-playback.md) |
| Speech-like sounds with no words | Jon opens it | [mumblespeak](engine/procedural-dialogue-mumblespeak.md) |
| Other languages, tweens, lights with normal maps, joints | a game asks | [vision](vision.md) |
| A body that a pose moves past its picture cell | a shipped body has a `PartPose` | [rigged animation](engine/runtime-rigged-sprite-animation.md) |
| Automatic quality, and a hard limit on memory (Q94) | work on the memory of pictures is done | [assets](engine/asset-preparation-and-residency.md) |
| Agreement of art and hit geometry in pixels | Jon defines the tolerance | [moveset inspector](../../tools/ambition_moveset_inspector/docs/inspector.md#not-built) |

## Engine, content road and SDK

| Claim | Trigger | Owner |
|---|---|---|
| Save and settings for other games | Jon says that saves matter | [entry point](engine/public-entry-point.md) |
| A version, tag or announcement of the SDK | Jon says that it is usable | [SDK](engine/public-sdk-1.0.md) |
| A prepared content artifact | Jon asks | [ADR 0040](../adr/0040-correctness-by-construction-and-permissive-composition.md) |
| A build with no rollback, and one table for save and load | the timing of the optimized build says so | [rollback cost](engine/rollback-composition-and-build-cost.md) |
| A tick rate other than 60 Hz | a target game | [tick rate](engine/simulation-tick-rate-compatibility.md) |
| Bosses, mounts, items and encounters out of the smallest closure | a small game that does not want them | [composition](engine/capability-and-runtime-composition.md) |
| A boss crate, a menu-host crate | a second user | [decomposition](engine/actor-monolith-decomposition.md) |
| Settings and game saves in two crates | the next work on either | `ambition_persistence` |
| The remaining session state in App resources | a test with two sessions shows a leak | [consolidation](consolidation/consolidation-plan.md) |
| Persistence or item identities that a provider owns | a second provider | [items](engine/item-custody-and-accounting.md) |
| Resolver branding | a second namespace with slots escapes its resolver | `ambition_binding` |
| A graph of references with safe rename and delete | an author must rename an id that many files use | [authoring tools](engine/authoring-and-tools.md) |
| Condition lines on camera zones | the first room that needs one | [LDtk authoring](../recipes/ldtk-authoring.md) |
| A technique that a game ships, from edit to session (A11c) | the first one. Do not make one for this row | [technique admission](engine/authored-technique-admission.md) |
| The ports `LimbPose`, `LedgeAhead`, `Wear` and others | a script needs one | [script ports](engine/script-ports.md) |
| Fast preview, pins and clean-up of old art bundles | old bundles fill a disk, or a release pins one | [asset library](engine/asset-library-editor-and-delivery.md) |
| The leafwing clash scan: return early for `PressAll` (`dev/patches/leafwing-0.20-pressall-shortcircuit.patch`) | a new version, or a measured cost that matters | `ambition_platformer2d_host` |
| Faster snapshots, and scripts that run in parallel | a measured cost | [performance](engine/performance-and-iteration.md) |
| Bevy 0.19: text gizmos, `Rem` sizes, its text entry, BSN | a tool or a screen that gains from one | [performance](engine/performance-and-iteration.md) |

## Other games

| Claim | Trigger | Owner |
|---|---|---|
| Hollow Lite; more of TwinTrack, Sanic and Mary-O | Jon selects the game | [demos](demos/README.md) |
| Smash parity: items, containers, presets, tags, stamina, records | Jon selects Smash work | [inventory](demos/smash-parity-inventory.md) |
| The TRUE and FALSE art of George Booul as a mechanic (Q81) | Smash work on George | [inventory](demos/smash-parity-inventory.md) |
| CPU throws, tactical intent, pairs that exchange seats | Smash work on the CPU | [fighter brain](engine/fighter-brain.md) |

## Deferred Smash semantics

Armour with a knockback threshold has no move that needs it. Damage armour and super
armour exist. When a move needs it, use a typed `HitKnockbackMagnitude`, not a number with no
unit. Owner: [inventory](demos/smash-parity-inventory.md).
