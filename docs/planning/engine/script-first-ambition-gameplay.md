# Script-first Ambition gameplay: SDK capability program

**Direction:** Maintainer, 2026-11-17. **Scope:** new gameplay authoring, not migration of existing games. **Execution selection:** [`queue.md`](../queue.md), scripting priority 0b.

**Current status (2026-11-20):** the program's [completion gate](#completion-gate-and-handoff) is met: slices C1–C7 of the [completion plan](#completion-plan-2026-11-20) are done, and the [handoff](#completion-handoff-2026-11-20) gives each gate item its evidence, separating what was run from what is reasoned. The capstone is a playable project ([`examples/projects/bridge_warden`](../../../examples/projects/bridge_warden/README.md)). Later work extends the census rows; it does not reopen the gate.

**Ruled 2026-12-11 (Jon):** script-first stays open as an ongoing
capability frontier. It closes on what authors can express, not on a count:
do not manufacture gameplay customers to close a census row. New rows land
when a real customer (a game, a scene, a module) needs a missing native
owner.

## Product goal

Rhai should be an effective way to **invent, implement, and iterate on new gameplay in Ambition**, using a prebuilt engine and authored content. Mary-O and Sanic may reveal missing general engine capabilities; neither is a porting target. The same domain contracts must be usable by portable Rust modules built as WASM or linked natively, so successful prototypes may be promoted selectively without changing their content bindings or state semantics.

The completed [first-class procedural authoring acceptance](first-class-procedural-game-authoring.md) proves the three-backend promotion, parity, and desktop packaging workflow for Pulse Forge. It does **not** establish that the SDK is expressive enough to author an arbitrary new Ambition mechanic. Treat A1-A10 as a retained capability and closed receipt, not work to repeat.

Measure progress by the gameplay that authors can express and the engine changes that subsequent ideas no longer require. Playable examples can show this progress. Port counts, script size, and native migrations do not establish capability completeness.

## Reactive capability direction

Maintainer direction, 2026-11-19: complete an island-local reactive authoring
model over native capabilities. Keep stable occurrences, private behavior
state, named methods, the addressed inbox and authoritative domain outcomes.
An object can observe native facts, react to typed notifications and request
native actions. This is an interface over ECS domains, not a new object tree.

A capability supplies read-only facts, typed transitions and typed actions with
actual outcomes. Organize coverage by these contracts and by what an author can
build. The census locates missing native owners; it is not a port checklist.

Direct behavior calls stay within one rollback authority. Cross-island effects
belong to committed world-domain transactions. Do not implement arbitrary remote
methods, cancellation futures or foreign callback forwarding as a completion
requirement. Keep the deferred inbox in `actor_think`; use existing synchronous
domain hooks for decisions that must affect the current physics/combat phase.

The next playable proof is a switch, a door and an actor in an Ambition room.
Use native interaction selection and `InteractReach`. Resolve authored names
within one explicit live room instance through native object identity. Do not
add a script proximity solver or discover placements by guessing coordinates.

Native state and transaction outcomes must remain recoverable. Notifications
can wake a behavior under a declared bounded policy, including coalescing or
loss when reconciliation remains possible. A transient occurrence that cannot
be reconstructed needs retained native evidence or reliable delivery. Capture
occurrence and simulation-scope provenance before source retirement.

The authoring layer must reduce repeated callback and request-number wiring.
Start with Rhai libraries and declaration preparation. Keep the typed lower
level available. Do not add a language, coroutine runtime, universal sequencer,
generic ECS setter or unbounded event log.

## Gameplay expressiveness requirements

Maintainer direction, 2026-11-18: use GDScript gameplay expressiveness as a
reference. Keep Ambition's domain model, authoritative simulation, rollback,
movement rules, and native performance. API count does not measure success.

1. **Address meaningful objects.** Scripts can identify important bodies,
   props, items, and room objects, inspect relevant state, and use their domain
   operations. References have explicit scope, validity, and retirement rules.
2. **React to important events.** Damage, death, pickup, interaction, entry,
   exit, animation completion, and state changes can start authored behavior.
   Native owners report authoritative domain transitions. Global confirmation
   remains a separate world boundary. Delivery has defined ordering,
   bounds, lifetime, and replay behavior.
3. **Create and compose objects.** Authors can create enemies, interactive
   props, and systems of several objects from reusable building blocks.
   Creation reports actual outcomes and identities. A predefined weapon
   request alone does not establish this capability.
4. **Define reusable script abstractions.** Authors can define, parameterize,
   and combine gameplay components, object behaviors, and systems in the
   scripting environment. A new variation must not require a Rust adapter.
   Shared behavior and persistent instance state must remain distinct.

The fourth requirement guides the other three. A set of unrelated operations
is insufficient if authors cannot build and reuse higher-level behavior with
it. Check shared functions or libraries, behavior parameters, independent
instances, object references, event routing, and state ownership together.
Use a prebuilt host to change an abstraction and a separate use of it, with
clear load errors and replay-safe state. Record missing mechanisms in the
[census](script-first-capability-census.md); do not infer support from the
scripting language alone.

This direction does not require raw ECS access, a Node tree, inheritance, or
a universal prefab format. The separate
[world composition plan](reusable-authored-world-composition.md) records open
structural choices. Those choices must not block reusable script behavior.

## Non-goals and performance rule

- Do **not** migrate working Mary-O, Sanic, or Ambition gameplay to Rhai to demonstrate API coverage. A migration needs its own concrete product/iteration benefit, a separately selected customer, and acceptable measured cost.
- Do **not** make Rhai the default implementation of a performance-critical mechanic merely because the SDK supports it. Keep native code where it is a good fit. Measure actual workload costs; promote specific scripts to WASM/linked Rust when warranted.
- Do not expose arbitrary Bevy ECS mutation, directly write private health/geometry/custody state, or duplicate the engine's physics, inventory, combat, rollback, or world authority.
- Do not invent game-named SDK operations such as `break_mary_o_brick` or `swallow_take_coconut`. Ports describe reusable semantics, even when prompted by a particular feature.
- Do not build a generic visual scripting system, compiler from Rhai to Rust, or a broad compatibility framework before a real gameplay author needs it.

## Requirements discovery: cross-game capability matrix

Use a **read-only audit** of current Mary-O, Sanic, and Ambition systems to find required *capability families* without changing those systems. For each representative mechanic record:

| Question | Evidence to capture |
| --- | --- |
| What authored data already expresses it? | Concrete catalog/schema, LDtk entity, command or prepared value |
| What starts the logic? | Event, contact, input, timer, room/lifecycle transition, or public invocation phase |
| What does the algorithm need to know? | Bounded observation, scope, identity, ordering, coordinate frame, lifetime |
| What does it need to change? | Reusable domain request, admission/refusal and eventual outcome |
| What state survives? | Body, room, occurrence, session or durable record and rollback semantics |
| What is available now? | Rhai alias; typed portable port with no Rhai descriptor; native/data-only owner; genuinely absent service |
| What is the generalizable gap? | A capability usable independently of the named mechanic, or a reason no new API is needed |

Keep the inventory short, evidence-linked, and prioritized; do not exhaustively enumerate every system or demand a port per operation.

**Candidate families to audit (not an implementation checklist):** scoped spatial/world observations; body and geometry contact facts/results; actor/control intent; interactive authored world-object state and collision changes; object and item creation/lifetime; equipment/form/grant transitions; accepted travel and room transitions; character/room/session state and gameplay events; progression and reward transactions; audio, camera, cutscene and HUD presentation requests; game-defined content/LDtk schema and bindings. Distinguish already data-authorable cases from missing scripting capabilities.

## Capability work

The [addressed behavior inbox evaluation](addressed-behavior-inbox.md) defines
the shared delivery seam for calls, outcomes and future native subscriptions.
It also records the open confirmed transaction and local construction work.

The maintainer clarified the scope on 2026-11-17: a current game consumer is
not required. Implement capabilities that have clear semantics and plausible
expressive value. A mechanic can supply an example. It does not limit the
capability program to the smallest interface needed for that example.

1. Use the census to select a coherent capability family. Describe what an
   author can express with it and which native domain owns its authority.
2. Check existing data, composition, and typed ports. Complete the shared
   contract instead of adding a special adapter for each game idea.
3. Define scope, identity, read and consume phases, admission and results,
   state lifetime, rollback, bounds, cost, and optional availability.
4. Supply the same contract to Rhai and portable Rust. Keep physics, combat,
   inventory, travel, and world changes in their domain services.
5. Validate composition through a supported host. A focused fixture is valid
   when no game uses the capability yet. Use real gameplay when a suitable
   feature exists. Do not migrate working native mechanics to create demand.
6. Document the authoring interface and measured cost. Check that an author
   can combine it with other capabilities using a prebuilt host.

A new native service is in scope when a portable adapter cannot supply the
semantics. Implement that service once and expose its supported operations.
Do not offer private component setters as a substitute.

## Acceptance and open work

*Re-evaluated 2026-12-11.* The first slice and SA1-SA8 are closed
([semantic authorability](semantic-authorability.md) is DONE). The census's
P0/P1 gaps are closed. The program stays open by its own rule: the next
step is a new gameplay customer, and none is selected. The first slice's
receipts were re-run on the merged tree (02ed84700) in the same 116-test
FI5-FI8 run, all passing: `the_boss_stage_has_scripted_pyro`,
`a_script_module_runs_without_a_build`, `a_scripted_lever_spends_its_barrier`
and the scripted suites.

The first slice below is a closed receipt. The capability program remains
open. Success means that an author can implement substantial new gameplay
without first adding game-specific Rust or a special engine adapter.

Use these capability groups to assess coverage:

- Scoped, bounded world and target observations with stable identities.
- Controller-neutral contacts and accepted combat outcomes.
- Authored world-object state and consume/reward transactions.
- Creation, custody, equipment, form, travel, and lifetime operations.
- Body, room, and session records plus accepted gameplay events.
- Composable combat, motion intent, status, camera, audio, and HUD services.
- Game content schemas, bindings, diagnostics, and a complete edit loop.

For each group, distinguish existing data, described native services,
services that need an adapter, and missing native authority. An available
request does not prove that its trigger or result is available. Preserve
explicit refusals and unsupported cases in the census.

There is no required port count or demonstration count. A feature slice
proves its own composition. It does not prove that these groups are complete.

### Customer-driven authorability (SA4)

The [semantic authorability campaign](semantic-authorability.md) selects the
next actual gameplay composition task, not a renewed census. The later
[capability census](script-first-capability-census.md) records its original
P0/P1 gaps as closed. Keep completed mechanics and acceptance. For a new
customer, first try the existing authored data and native operations through
the prebuilt host. Where the feature needs a reusable missing operation,
complete it at the native owner and compose it through the established
interface. If already expressible, do not add a Rust adapter or another port.
Measure whether the customer can be authored without unnecessary engine
changes, with actionable rejection and actual native outcomes. Existing game
plans own encounter design and feel; do not change product requirements to
fit the evaluation. No port or schema count is an acceptance criterion.

**Landed 2026-12-10: a new move file needs no Rust edit.** Of the recent
commits that added a character with a move file (the treant, the Barrow
household enemies, the dragon family, Automaton's bugs), each also edited
`moves_are_content.rs`: its check that the game builds each file's table
held a hand-kept list of the characters allowed fewer than 20 moves, and a
new turret or one-strike creature failed it. The check already asserts that
the built table equals the file's, so the count is the author's choice; it
now asserts only a non-empty table with real timings, and the list is gone.

### Consumer sweep (2026-12-12)

Production game code (`game/ambition_content`, the demos; tests and tools
excluded) was searched for writes to another domain's state: body position,
velocity and size, health, combat timers, engine component removals, and
health read as an outcome. Each hit was read in its context.

- **Moved to the owner.** Sanic's roll wrote his standing box itself,
  skipping the clearance every other shape change has. The stand-up now asks
  `try_resize_feet_planted` (`e3a49153f`). Probed in the shipped demo with a
  ceiling slab placed before the roll, old and new code behave identically:
  the momentum solver seats the riding ball against the ceiling, and he
  stands where the box already fits. That commit's "would have grown into
  it" is reasoning, not a reproduced case.
- **The owner already decides; the consumer applies content policy.** Smash
  ends `RespawnGrace` under its own rules (the removal hook clears the
  invulnerability). Sanic raises the invulnerability window on a wallet
  spend. The versus round refills health at its own reset. Twintrack's
  orbits are relativity worldlines in coordinate time, a mechanic of that
  demo alone.
- **Moved to the owner (second pass).** Sanic's dropped rings inserted
  the items domain's `PickupCollectLock`, counted their own lock time and
  removed it. The lock now takes a duration
  (`PickupCollectLock::for_seconds`), and the items domain lifts it before
  the magnet, counting the pickup's room freeze. The ring keeps only its
  flight and its life, and a `lock_seconds` of 0 no longer leaves rings
  locked forever.
- **Invariants moved to their owners (third pass).** Smash's sudden-death
  tiebreak inserted `FighterEliminated` and removed `ActiveCombatant`,
  copying the stock spend; the marker's insert hook now takes the
  combatant, so either eliminator writes only the fact. The move owner now
  answers `BodyRestarted` (`end_moves_on_restart`), as combat already did
  for the ranged refire: before, a living body reset by a room replay or a
  hazard respawn played its move on at the new place and kept a banked
  charge. Versus rounds and the Smash respawn keep their same-tick cancels,
  which a respawn protection later in that tick depends on.
- **Kept, with its ordering checked.** Mary-O's cosmic form clamps her
  `hitstop_timer` in `GameplayEffects`. Every writer of that timer runs
  earlier: the reaction, guard and armor writes in the damage path, and the
  finishing-blow freeze in `CombatSet::Settle`. So the clamp sees the
  tick's final value. A native cap would add a field to the rollback-coded
  `BodyCombat` and route seven writers in four crates through it, for this
  one consumer. Build it when a second consumer needs a cap, or a writer
  moves after `GameplayEffects`.
- **Lifecycle moved to Bevy.** Three overlay families (the FSM's sauce quad,
  the Puppy Slug's deep dream, Mary-O's quasar) each kept a two-way
  source/overlay link and a cleanup system that repaired it in both
  directions. Each pair is now a one-to-one `linked_spawn` relationship: the
  source's despawn takes its overlay, and a lost overlay removes the source's
  target so `attach` rebuilds it. The three cleanup systems and their
  run conditions are gone. Checked by the content and Mary-O lib tests and a
  `capture_scene` of `proving_grounds` showing the slug's dream drawn.
  Mary-O's cosmic barrier followed, removing its `RemovedComponents` orphan
  sweep. The renderer's own drawables (`PresentationOf`) were measured and
  left alone: each is a reconciler that despawns any drawable with no fact,
  so a gone body is its ordinary miss path, and a carry string fades on
  after its holder by design.

- **Room entry moved to the room owner (fourth pass).** The quest producer
  and the entry-cutscene trigger each kept their own memory of the live
  room ids on the session root (`LastQuestRoom`, `LastCutsceneRoom`), each
  sorted, deduplicated and diffed them to find the rooms entered, each kept
  the memory while no room was live, and each was gated off room replays
  because only the replayed room is live then. The world crate now keeps one
  `RoomEntries` record on the session root (`session.room_entries`, checksummed):
  `note_room_entries` names the rooms that became live this tick, with the
  first live room of each id, and names none during a replay. Both readers
  only read it (`require_room_entries` installs the writer once), and the two
  memories, their rollback rows and their replay gates are gone. The memory's
  tests (rewind, a second live room, a new session in the same room) moved
  to `rooms::entries`. Two consumers left unchanged after reading: the
  GNU-ton conductor and the boss pattern's `OnHitTaken` read a hit as a fall
  in health since the last tick, a stated policy with no failing case.
  Twintrack's three opposite-gated presentation sweeps moved to the mode
  owner: `ModePresentation(mode)` marks a mode's drawables, and
  `retire_mode_presentation` despawns them on the first frame no current
  room is in the mode, the question `in_mode` asks, so at the title screen
  too (the simulation's `ModeScopedEntity` sweep keeps a mode through a tick
  with no live room, which is why it did not fit). Twintrack's four marker
  types require the tag, and its sweeps are gone.
- **A restart's reaction clear is the owner's (fifth pass).** Each caller
  of `reset_body_clusters` that starts a body again had to know to clear its
  combat reactions too, and they disagreed: the sandbox reset, versus rounds
  and Smash training called `BodyCombat::reset`; the hazard respawn cleared
  four fields by hand, so a frozen, asleep, buried, paralysed or slowed body
  that touched spikes came back still held, with its landing lag and a
  hitlag displacement it then paid at the safe position (a temporary probe
  showed all four kept; fixed in `917e5bcb6`); and the Smash respawn and
  the actor's in-place revive cleared nothing, relying on the timers having
  decayed during the interval. `ambition_characters::actor::restart_body`
  now does both halves, and all seven production restarts call it; a
  caller writes its respawn protection or flash after. Room arrival keeps
  `arrive_body_in_room`: a body that walks through a door keeps its
  reactions.
- **The shipped Rhai scripts (sixth pass, 2026-12-13).** The four boss
  scripts latch on the native beat start (`frame.started`) and keep no
  reconstruction of their own. `new_car`'s crossing counter reads the held
  pair's own count of its holder's crossings (`7195d340b`). `switch_lab`'s
  half-second `reconcile` stays: it is how a mechanism survives a dropped
  wakeup, and its second witness sets the history to zero to prove that.
  Delivering activation outside the bounded inbox would give level facts
  and edge facts (defeat, break, take, crossing) two delivery rules, which
  is more for an author to know, not less.

## First-slice receipt (2026-11-17)

- The new flagship feature is the Boss of the Game's encore stage jets
  (`31443e23b`). The script owns the warning, alternating pairs, and pulse
  limit. Existing native boss moves remain in place. Lightning is a second
  new inventory skill in the same change.
- The missing Rhai surfaces were descriptions of the existing boss-special
  trigger and authored effect request (`ec483e1ac`). Native and portable Rust
  use the same contracts. No new game-specific engine verb was added.
- The [coverage census](script-first-capability-census.md) records the
  read-only cross-game audit and the next useful capability gap.
- The assembled `the_boss_stage_has_scripted_pyro` and
  `lightning_is_authored_in_rhai` witnesses cover real collision/damage,
  rollback state, cancellation/refusal, and live source edits. The
  [recipe](../../recipes/scripted-stage-attacks.md) describes the prebuilt
  host loop. The [measurement](../../../dev/benchmark-candidates/scripted-stage-entry-cost.md)
  records the scenario and cost: keep this bounded stage sequence in Rhai.
- The longer-term usability goal remains open. Do not infer a migration
  mandate or complete engine API coverage from this first slice.

## Active follow-on: finish the gameplay authoring capability (2026-11-17)

**Maintainer clarification:** This is a gameplay and engine capability task, not a documentation-only audit or a Rhai-alias-count task. **Native engine work, including structural refactoring, is in scope and is preferred when it creates a cleaner general capability.** The engine is pre-release. Do not preserve an awkward boundary or create game-specific glue to avoid changing it. Keep Bevy, physics, collision arbitration, inventory, travel and rollback authority in their domain owners. Rhai, WASM and linked Rust must use the same semantic contracts where procedural access is appropriate.

The finite first slice and Pulse Forge receipts are historical milestones. They are **not** the exit criteria for this active follow-on. The next agent should implement the missing capability families, exercise them through loaded authored fixtures or new Ambition gameplay, and record limitations from source and runtime evidence. A shipped consumer is not required. Do not stop after identifying a blocker, adding a descriptor, or writing a proposal for future engine work when the blocker is within this task's engineering scope.

### Required authoring experiences

These are the user-facing capabilities the completion review must cover. A capability can be supplied by existing authored data instead of a Rhai call **if an actual authored example demonstrates that path**; otherwise it needs a general domain-owned procedural seam. Never claim a capability from a plausible API name alone.

| Authoring need | Minimum observable behavior | What does not count |
| --- | --- | --- |
| React to gameplay, not just poll every tick | A new scripted rule reacts to a domain-confirmed event or contact, with scoped subject and stable provenance; it works for the relevant body/controller kinds | Polling every entity every frame to guess an event; presentation effects as event evidence |
| Know whether a requested action happened | The script can correlate a submission with a typed accepted/refused/applied outcome at the domain's defined read cut, including eventual completion when needed | Logging a refusal only in Rust; treating submission or queueing as success |
| Interact with authored world objects | New content can define an interactive or breakable object, detect legitimate interaction, consume/alter it through the world owner, update collision/art as appropriate, and grant a reward once | Game-named engine callbacks, raw collider setters, a second inventory or room-state store |
| Select relevant targets and respond to combat | Bounded, room-scoped observations with stable identities; accepted hit/contact results, not guesses from overlaps; no cross-controller special cases | Unbounded ECS scans or spatial coordinates without identities where a later action needs a target |
| Change gameplay inventory, entities and progression | Reusable authoring can request spawn/despawn or item/equipment/progression changes through existing domain owners and observe their outcomes, with correct lifetime | A script mutating health, ECS entities, save flags and inventory as an uncoordinated sequence |
| Follow travel and room lifecycles | A script can react to confirmed arrival/exit, failed travel or owner/room retirement when a selected mechanic needs them; gate-specific mechanics stay with the gate owner | Treating a requested portal as actual arrival or retaining references to an unloaded room |
| Iterate without rebuilding the host | An author can add or modify the new game's script and its declared content bindings in a running/prebuilt Ambition host and see valid changes or actionable rejection | A test-only script that needs a new hand-edited Rust game adapter for every use |

The first four rows are **immediate high-priority gaps** in the census; the next two must receive an end-to-end coverage decision and working proof rather than being silently declared out of scope. Presentation is a supporting capability: use current sound/effect/cutscene/data paths, and add a typed camera/HUD contract only for a real new gameplay customer. Do not turn this into an instruction to expose every Bevy or rendering API.

### Engine work is allowed and sometimes required

Use the **domain owner** as the place to improve mechanics, then give it script and portable-Rust bindings as needed. Examples of legitimate native work:

- Add a small typed gameplay event/result service, or improve existing domain event publication, so occurrences and outcomes are replay-safe and available at declared phases. A universal unbounded event bus is **not** a requirement. Prefer a few coherent typed streams over duplicative per-game bridges.
- Refactor contact, authored-object consumption and room collision overlays to share identity, first-winner admission and rollback semantics. If a new common domain service is simpler than another adapter around Mary-O bricks or Sanic monitors, build that service. Keep their existing gameplay working; do not migrate those implementations for a port-count target.
- Improve target observation, actor creation, item grant or travel services when their current shapes prevent a reusable, safe script contract. Use authored schemas/selectors for named content, not embedded game-specific Rust branches.
- Remove provisional duplicate paths or incompatible APIs when a unified pre-release design is better. Do not add compatibility scaffolding for consumers that do not exist.

An agent must not report "requires engine changes" as the final answer for a necessary capability. Identify the owner, make the architectural change, wire the common port, and prove the feature. Escalate only an actual product decision (for example, whether gate authorization is a shipped rule), not ordinary engineering ownership decisions. Work in the assigned checkout; do not create or switch worktrees.

### Build the missing seams in a useful order

1. Secure local calls and outcome delivery. Refuse unsupported foreign work.
   Define local lifetimes, recoverable state, notification policy and source
   retirement. Keep the existing deferred read cut.
2. Complete the playable room interaction. Reuse native activation arbitration,
   add scoped authored-object resolution and useful domain inspections. Author
   switch/door/actor behavior in content and Rhai. Check acceptance, refusal,
   state changes, duplicate live rooms, hot reload and rollback.
3. Add authored signals and essential lifecycle transitions through the same
   inbox. Keep signals distinct from native facts. Start with activation,
   accepted defeat, retirement and relevant authored-object state changes.
4. Demonstrate one confirmed world-domain bridge. A speculative source cannot
   mutate B. A confirmed, identified transaction enters B's deterministic input
   model, survives its rewind and applies once. Include source retirement and
   recipient travel. This is not a general remote-call service. Done
   2026-11-19 for a transient post (`post_world_signal`,
   `a_world_post_crosses_rooms_once_and_only_when_confirmed`); a persistent
   world-domain store waits for a customer.
5. Finish authoring ergonomics and domain coverage through useful variations.
   Check equipment, custody, spawning and travel outcomes. Extract mixed
   actor/prop construction only when a real atomic composition requires it.
   Show edits in a prebuilt host and the intended portable path.

### Failure cases the witnesses must distinguish

Choose a small set of **high-value** focused tests/recorded replays; do not manufacture a broad testing program. Reuse existing domain and game tests where possible. Cover these cases when the corresponding domain is part of the new gameplay:

- Two simultaneous consumers compete for the same world object: exactly one domain grant succeeds; the object, collision and rendering agree.
- A script requests an invalid command, nonexistent entity or inactive room: it receives the correct refusal or terminal outcome, not a silent log-only failure; its own state does not advance as if the action applied.
- A projectile is blocked, reflected or misses: contact and actual damage outcomes differ correctly; source credit follows the resolved hit.
- A spawn request is accepted for processing but construction fails or its owner expires: the script does not receive a phantom body ID and cleans its pending state.
- A room unload, interrupted cutscene or canceled crossing removes or finalizes pending operations; no orphan callback changes later gameplay.
- Rollback/replay does not duplicate an item, payout, actor, cue or result consumption; phase and identity ordering are deterministic.
- A script/content edit can be applied or rejected without rebuilding the game executable or corrupting the last valid generation.

### Completion gate and handoff

**Do not mark script-first gameplay complete merely because** Pulse Forge parity passed, the encore/Lightning examples run, a census was written, all easy port descriptions were added, or one cross-domain feature was demonstrated. These are valid receipts but not general gameplay authoring readiness.

The active program can be marked complete only when:

1. All four gameplay expressiveness requirements and the required authoring experiences above have **real implementation evidence**, or a justified, demonstrated data/native-authoring equivalent. A high-priority family cannot remain a known blocker with no working path.
2. Normal content and scripts implement a mechanism with several stateful objects, a character that reacts to native combat/world events and handles actual action outcomes, and a persistent consequence between rooms through confirmed world authority. A variation combines existing capabilities without a new Rust adapter. Include the playable room, the normal edit/reload loop, rollback and the intended portable path.
3. Engine changes, if needed for those semantics, are implemented cleanly in owning domains and used by Rhai and portable Rust; no gameplay-specific SDK hacks, raw ECS exposure, parallel simulators or unbounded scans are left as the normal authoring path.
4. A prebuilt-host editing cycle, relevant replay/state/cancellation evidence, and measured cost are documented with commands and observed results. Verification claims distinguish executed checks from static reasoning; do not require a full four-hour suite for a local scripting change.
5. The census records the capability contracts and evidence that support those authoring experiences. A required capability without a working path keeps the program open. Do not substitute port counts for these acceptance conditions or require general remote RPC for theoretical completeness.

When time or dependencies prevent full completion, commit the finished coherent improvements and report **partial progress**, the remaining blocking capability, its owner, and the next executable step. Never call the full plan finished while a gate above remains unsatisfied. A request to "complete these plans" authorizes the necessary engine work; it is not an instruction to ask for permission at each ordinary engine refactor.

## Completion plan (2026-11-20)

Maintainer, 2026-11-20: finishing this program completely is the top
priority. Measured against the completion gate above at `8d74f01d7`, these
are what remain. Each slice lands with a loaded Rhai witness through the real
host, rollback health and its guide section, and updates the
[census](script-first-capability-census.md) row it closes.

| Slice | Gap (source checked 2026-11-20) | Owner |
| --- | --- | --- |
| C1 | Custody requests (`ambition.item.take`, release) are refused by a warning and dropped; a script learns the result only by polling the next observation. Give them action outcomes (applied, refused with a reason) through the action contract. **Done 2026-11-20** (`scripted_custody_outcomes`). | `ambition_held_items`, `ambition_abilities::group` |
| C1b | Equipment: no script request equips a bag item into a body's hand or worn set, or stows it. The native road is the stamped `ItemEquipRequested`/`ItemStowRequested` of a participant, applied by the hand and by the worn set; give it a script request with outcomes. **Done 2026-11-20** (`scripted_equipment_outcomes`). | `ambition_held_items::apply_hand_requests`, `ambition_platformer2d_items::narrative` |
| C2 | Travel and room lifecycles: no confirmed arrival, departure or refused crossing reaches a script, and a room's retirement tells no subscriber outside it that its sources are gone (the retirement fact the 2026-11-19 row left waiting). **Crossings done 2026-11-20**: `object_crossed` and `object_crossing_refused` (`scripted_crossing_facts`, both hosts); a void crossing on a sync test now rebases as a peer's does, because the ring restored the cleared intent and began it again. The room-retirement half moved to C6: a room's teardown is one owner of the same object retirement fact. | room transition commit; room lifecycle |
| C3 | Persistent consequence between rooms: `post_world_signal` is transient. Gate 2 needs persistent world state written through confirmed transactions, saved, readable in every room and observable on change. **Done 2026-11-20**: [world values](../../sdk/world-values.md) (`set_world_value` with an expected revision, `add_world_count`, the `world_values` observation, `world_value_changed` at the session), kept in the save and applied on a tick no room can replay (`scripted_world_values`, including a write from a room that rewinds alone). A script's own session record written from a room is still not retracted by an island rewind; recorded in the island census. | the committed world road (`world_posts`) and persistence |
| C4 | Authored object state beyond destruction: a door or barrier a script locks and unlocks through its native owner, with outcomes, and inspections of that state. **Done 2026-11-20**: world values are authored conditions (`world.value_is`, `world.count_at_least`), so a `LockWall`'s `gated_by` (and any route or dialogue condition) follows a value a script writes with outcomes; `lock_walls` reads the room's gated walls and whether each stands ([guide](../../sdk/world-values.md#open-and-shut-an-authored-gate), `scripted_lock_walls`). | interaction and loading-zone owners |
| C5 | The remaining action outcomes: cutscene play, portal requests and summons. **Cutscenes done 2026-11-20**: `play_cutscene` with a reply hears `cutscene_queued`, `cutscene_started` and terminal `cutscene_ended` from playback, or a refusal (`scripted_cutscene_outcomes`); the pending asks are rollback state on the asking scope (GGRS schema 518). **Summons and portals done 2026-11-20**: `summon_ride` has isolated valid/refused outcome coverage (`scripted_summon_outcomes`, GGRS schema 519); mixed-producer allocation and native construction completion remain open under [AC1](native-action-completion.md#ac1--complete-summons-from-the-construction-receipt); `held_portal_pair` is a Rhai request and `held_portal_pairs` reads back each held slot, open or spent (`scripted_held_portal_pair`). **C5 receipt retained; composition completion is open under AC1 and [SS7/SS8](story-sequences.md#own-each-admitted-playback-before-binding-its-roles).** | cutscene, portal and summon owners |
| C6 | Actor lifetime: a body's retirement as a fact (other than defeat), and retiring a script's own creation through its owner. A room's retirement publishes the same fact for each subscribed source it takes with it (from C2). **Done 2026-11-20**: `object_retired` is published at the tail of the first tick a subscribed source no longer resolves, once per subscriber (what each subscriber heard is rollback state on it, GGRS schema 520), so a creator's retirement, an owner's despawn and a room taken down behind a body are one fact; `retire_creation` retires an object whose provenance names the caller (`scripted_retirement`). | actor lifecycle; construction; room lifecycle |
| C7 | The gate's mechanism: several stateful objects, a character that reacts to combat and world events and handles outcomes, and a persistent consequence between rooms. Add a variation with no Rust adapter, portable parity, a measured cost, and the census rewritten to current source. **Done 2026-11-20**: the bridge warden ([project](../../../examples/projects/bridge_warden/README.md), [witnesses](../../../game/ambition_app/tests/scripted_bridge_warden.rs)): a room's script makes a warden and two posts, the warden hears native defeats, counts them in the world, lowers the bridge with an expected revision and hears every outcome; the caller retires the fallen posts and the warden hears them leave; the next room's authored gate opens on the confirmed value and that room's script reads it. Variations: a gate on the count alone (no warden write), and the warden's methods as a portable WASM module (`fixture::bridge_warden`) with the same outcomes in the same order. Played by a runner's own strikes on a sync-test host; edited live (published 155 ms after the save); [cost](../../../dev/benchmark-candidates/bridge-warden-cost.md); [census](script-first-capability-census.md) rewritten to current source. | content and Rhai |

## Source follow-up (2026-11-22)

The earlier receipts prove their named fixtures. Review at production source
`f41218979625` finds bounded gaps when those capabilities compose:
[AC1/AC2](native-action-completion.md) binds summon results to completed native
construction and permits cancellation with a full pending mailbox.
[CR1/CR2](combat-reception-and-injury.md) keeps hit reception, move confirm and
routed limb injury consistent. These extend existing native owners; no new
script backend or general event framework is selected. The queue and those
owner pages define the work. Do not treat C5's isolated test as proof of a
mixed summon batch, or native cancellation as proof of its saturated adapter.

## Completion handoff (2026-11-20)

Each item of the [completion gate](#completion-gate-and-handoff), with its evidence. **Run** means a check executed on 2026-11-20 at the commits named; **reasoned** means my reading of the source, not a check.

1. **Expressiveness and authoring experiences.** Run: every P0 and P1 row of the [census register](script-first-capability-census.md#active-gap-register-and-acceptance-evidence) is `implemented`, each with a loaded Rhai witness through the real host (C1 `scripted_custody_outcomes`, C1b `scripted_equipment_outcomes`, C2 `scripted_crossing_facts`, C3 `scripted_world_values`, C4 `scripted_lock_walls`, C5 `scripted_cutscene_outcomes`, `scripted_summon_outcomes`, `scripted_held_portal_pair`, C6 `scripted_retirement`, C7 `scripted_bridge_warden`, beside the earlier object, contact, hit and creation fixtures). Of the seven required experiences, *react* is the warden hearing native defeats; *know whether it happened* is every C-slice's outcome; *world objects* is the toll mechanism and the gated wall; *targets and combat* is `body_query`, `hit_receptions` and `projectile_outcomes`; *inventory, entities and progression* is custody, equipment, creation, retirement and world values; *travel and room lifecycle* is the crossing and retirement facts; *iterate without a build* is item 4.
2. **The mechanism.** Run: `scripted_bridge_warden` (five arms, all pass): the capstone in `blink_run`/`portal_bridge`; the count-gate variation with no warden write; WASM parity; the project played by the runner's own strikes (sync-test host, rollback healthy); the live edit. The project is the playable room. Before the runner could strike, the same walk stopped at the standing gate: the gate is the value's, not the test's.
3. **Clean engine changes.** Reasoned: each C-slice added its port to its owning domain (the item owner, the hand and worn set, the room transition commit, the world domain, the interaction owner's gated walls, cutscene playback, the summon executor, the portal owner, the construction owner), installed through the shared action contract and used by Rhai and portable Rust alike. No raw ECS access, no parallel simulator, no game-named engine entry. The capstone needed no engine change.
4. **Editing cycle, evidence and cost.** Run: the project's script edited in the running host is published 155 ms after the save and lowers the bridge on the next fallen post ([README](../../../examples/projects/bridge_warden/README.md#edit-it-while-it-runs)); every C-slice witness runs on a sync-test host with rewinds; refusals and cancellation are the [cancellation receipt](script-first-capability-census.md#native-cancellation-contract-receipt) and the C-slice refusal codes; cost is [bridge-warden-cost.md](../../../dev/benchmark-candidates/bridge-warden-cost.md) (a story entry run every tick is the dominant cost; the reactive methods are 0.3 ms a call in Rhai, 0.76 ms as WASM, debug build). A sync-test host refuses a reload, by design.
5. **The census.** Run: rewritten to the source of 2026-11-20 (the alias list read from `script_ports()`; each row with its state, owner and witness). What stays outside a row's contract is named there: durable dynamic actors, faction gate rules (a product decision), camera/HUD contracts (P2).

Follow-up the capstone found, not a gate item: a once-per-visit room trigger, so a room's setup does not run a story entry every tick. Done the same day as `story_began` (queue.md, SCRIPT-ROOM-ONCE).

## Existing owners and references

- [Extension model](extension-model.md) defines the three tiers, authority and backend independence.
- [Domain contracts](extension-domain-contracts.md) specifies port semantics, refusals, time and lifetime.
- [First-class procedural authoring](first-class-procedural-game-authoring.md) is the completed desktop/backend promotion receipt.
- [Fast iteration packet catalog](fast-iteration-implementation.md) holds prior port migrations as history, not a current migration mandate.
- [Public SDK](public-sdk-1.0.md) covers portable game consumers and capability boundaries.
- [Runtime authoring audit](runtime-authoring-audit-2026-11-14/execution-plan.md) covers P1-P6 implementation and lifecycle work.
- [Rhai port reference](../../sdk/script-ports.md) is generated from installed port descriptions.
