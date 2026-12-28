# Script-first Ambition gameplay

**State:** open capability frontier. **Scope:** what a new gameplay author can
make with Rhai or portable Rust in a built host. It is not a migration of
existing games. The [work queues](../queues/README.md) select work. The author's
reference is the [script SDK](../../sdk/README.md); it states each installed
contract.

## Rulings

- Jon, 2026-11-17: the aim is new gameplay, not a port of old gameplay. Native
  engine work and refactoring are in scope when they give a cleaner general
  capability. A current game consumer is not required for a capability that has
  clear meaning and plausible use.
- Jon, 2026-11-19: complete an island-local reactive model over native
  capabilities: stable occurrences, private behaviour state, named methods, an
  addressed inbox and authoritative results. It is an interface over ECS
  domains, not a new object tree.
- Jon, 2026-12-11: this stays open as an ongoing frontier. It closes on what
  authors can express, not on a count. Do not manufacture gameplay customers to
  close a row. New rows land when a real customer (a game, a scene, a module)
  needs a missing native owner.

GDScript is the reference for expressiveness. It is not a feature list.

## Current authority

| Fact | Owner |
| --- | --- |
| Ports, requests and results | [Domain contracts](extension-domain-contracts.md) |
| Calls, outcomes and native subscriptions between objects | [Addressed behaviour inbox](addressed-behavior-inbox.md) |
| Cancellation and completion of native actions | [Native action completion](../../systems/gameplay-effects.md#results-of-a-native-action) |
| Consequences between rooms | World values and world posts, through [causal world commit](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room) |
| Backends and their rules | [Extension evidence](extension-iteration-evidence.md) |
| Playable example with several objects | [`bridge_warden`](../../../examples/projects/bridge_warden/README.md) |
| Example on three backends | [`pulse_forge`](../../../examples/projects/pulse_forge/README.md) |

An author can observe bodies and objects, hear native facts, request actions and
hear their results, create and retire objects, keep typed state, and change the
world for other rooms. Rhai, WASM and linked Rust use the same contracts, so a
Rhai prototype can move to another backend without a change to its content or its
state meaning. The other way is not always open: 56 engine ports have no Rhai
name ([R3](architecture-review-2026-12-27.md#r3--a-script-has-the-ports-it-needs)).

## How to add a capability

1. Try the authored data and the installed operations in a built host first. If
   they express the feature, do not add a port.
2. Name what an author can express with the new capability, and the native domain
   that owns it.
3. Define scope, identity, read cut, admission, results, state lifetime, replay,
   bounds and cost.
4. Give the same contract to Rhai and to portable Rust.
5. Prove it through a loaded script in the real host: an accepted case, a
   refused case and a replay.

An installed descriptor, an alias or a codec test is one part only. A port with
no installed trigger or no result is not usable.

### Customer-driven authorability (SA4)

A new character, move file or scene must not need a Rust edit in a list or a
count. If it does, remove the list. Existing game plans own encounter design and
feel; do not change a product requirement to fit an evaluation.

## Open work

The ordered work, with a design for each step, is
[lane B of the architecture review](architecture-review-2026-12-27.md#lane-b-scripts).
These gaps are known and are not in it, or only in part:

1. **Presentation.** `sound`, `effect`, `play_cutscene`, `held_ray`, `drawn_row`,
   `camera_policy` and `camera_intent` work, but not each one in each phase (R1).
   The HUD, screens and new looks are not Rhai contracts (R5, R8, R10). Do not
   expose a general rendering or UI mutation API.
2. **Births of placed objects.** A script cannot subscribe to the birth of an
   object that the room places, because its reference does not exist before the
   birth. This needs a new source kind (the room, or a placement locator). A
   script today finds the object after publication with
   `resolve_authored_objects`.
3. **Subscriptions.** There is no live replacement of a subscription and no
   general discovery of objects.
4. **Actors that outlast their room.** A created actor lives with its room. What
   must outlast it is a world value. A script-created body that is saved as an
   occurrence is outside the contract.
5. **Persistent identity of the home avatar.** The home body has no durable
   identity, so a body-durable record does not return to it.
6. **Music.** An SFX request is not control of a music program. Prepared state
   selection is owned by
   [MUS8](music-programs-and-playback.md#mus8--select-prepared-music-states-through-authored-gameplay).
7. **Targets.** Scripts load from the file system or from the compiled game. The
   browser and Android project loader is in the
   [extension model](extension-model.md#open-work).
8. **Cost.** Contact collection with many subscribers has a local benchmark. No
   release or device budget is verified.

Faction authorization for a gate is a product decision of the gate owner. It is
not a missing capability.

## Acceptance

- An author adds or changes a script and its content binding in a built host,
  and sees the change or a refusal that names the file.
- Two consumers that compete for one object: one succeeds, and the object, its
  collision and its art agree.
- A refused or cancelled request leaves the script's state as if the action did
  not occur.
- A room unload or an interrupted scene leaves no callback that changes later
  play.
- A replay does not duplicate an item, a payout, an actor or a result.

## Rules and forbidden regressions

- Do not migrate working Mary-O, Sanic or Ambition gameplay to Rhai to show
  coverage. A migration needs its own benefit and an acceptable measured cost.
- Do not run a story entry on each tick for a room's setup. That is the dominant
  cost of a scripted room. Use `story_began`.
- No raw ECS mutation, no private setter for health, geometry or custody, and no
  second physics, inventory or rollback authority.
- No game-named operation in the SDK.
- A native fact is published only after its owner commits it. A presentation
  effect is not evidence of an event.
- A wake-up can be lost. A mechanism reconciles from state; it does not depend on
  a notification alone.
- A restart of a body uses `restart_body`. A hand change uses
  `ambition_held_items`. A script or game crate does not copy the owner's steps.
- No visual scripting system, no Rhai-to-Rust compiler, and no universal event
  bus.
