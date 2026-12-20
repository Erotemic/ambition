# Workshop raid: simulation and staging

**State:** OPEN. Maintainer direction, 2026-11-24. This plan updates the workshop part of [Level 1](level-1.md). It also gives concrete customers for [story sequences](../engine/story-sequences.md). The reference source was `d49467d5b877`; the maintainer has since applied input and naming changes. Use the current actor crate name (`ambition_platformer2d_actor`) when working in the renamed tree.

Use the [Act Zero production plan](act-zero.md#5-make-the-raid-and-its-aftermath-convincing)
for the raid outcome and craft review. Older notes below use Dennis for
Garrett. Keep Garrett in player-facing text. The raid must show the case
theft, the brute's final bomb and the changed workshop on return.

## Scope and decisions

- The sandbox hub (`central_hub_complex`) is the intentional development entry room. Do not change it as an intro repair. Start `intro_wake_room` explicitly for development and tests. The release start is a separate decision.
- Dennis the Finch is Scout's creator. `npc_creator`, the existing content IDs, and the current dialogue speaker labels can stay until a deliberate content naming pass. Dennis is not the creator of the universe.
- The maintainer reports that the goblins stand around instead of fighting Scout, and Dennis also stands around. These are observed gameplay defects. A hostile profile in a catalog is not proof of a working fight.
- The goblins breach the barn door with an explosion. Dennis does not open it for them.
- Dennis fights the goblins with ordinary actor capabilities. Do not replace the fight with scripted swings or a second combat system.
- The brute wounds Dennis with a real, visible bomb. Direct the actors to make the hit reliable. If the bomb cannot hit, a visibly sourced javelin or arrow directed at Dennis is an acceptable fallback. The exact fallback, staging and timing are open content choices; do not make an invisible damage event the default solution.
- The case exists on Dennis' bench before the raid. The brute takes that object. Do not create a substitute in his hand.
- Important story actions must be visible. The camera follows the action, not a fixed point that assumes the player and actors stayed there.
- Preserve the short, playable intro. Improve the mechanisms first. A later cinematic polish pass can improve dialogue, timing, animation and shot composition without rewriting those mechanisms.

### A useful world rule: loose conservation of mass

Inside a simulation island, a physical object normally has a source, a continuous identity and one place or holder. A transfer changes custody, not object count. A throw releases an existing object. A bomb can turn into an explosion and debris; a door can break into fragments. Authored initial placements, encounter admissions, explicit creation, and intentional destruction are legitimate sources and sinks. This is a game design rule, not a requirement to model literal mass, every particle, or every offscreen journey.

Use existing item and actor authorities. Do not add a universal conservation framework, a generic story-object registry, or a second simulation. Record durable custody across unloaded rooms when a story depends on the object. Engine mechanisms stay in `crates/`; the workshop's objects, choreography and narrative rules stay in game content. Shared conventions can live in `opinions/` if they acquire real shared customers.

## 1. Restore real combat after the arrival scene

### Evidence and limits

`game/ambition_content/assets/data/cutscenes/intro.ron` temporarily gives each raider a `keeps_to_its_tasks` navigation preset through `actor.form_up`. `actor.release` then removes `Visit`, `Leaving` and `Posed` and sends `BrainCommand::restore_default`. `body/direction.rs::send` supplies an autonomous binding when an encounter mob has no binding. `body/brain_command.rs::apply_brain_selection` reconstructs the character's profile for that binding. It can refuse a command when the required character profile, identity, configuration, or authored context is absent.

The intended raider profile is `medium_striker` (Smash); Dennis' initial preset is `stand_still`. Dennis' automatic participation depends on `body/rally.rs::rally_allies_to_the_fight`: an enemy in range must be attacking an ally or already have a grudge against an ally, the room must be dangerous, and Dennis must have a combat kit and a resolved provoked profile. Thus one failure in the initial fight can explain both idle groups. It is not yet known which transition fails in the running game.

`ambition_platformer2d_runtime/src/cutscene.rs::project_cutscene_hold` separately suppresses actor controls during a scene. A pending `Visit` is exempt. The hold must disappear when the scene ends; a stale hold or another claim can still mask a valid brain. Do not remove all holds to fix one scene.

Target selection (`ambition_combat/src/targeting.rs::select_actor_targets`), the actor decision phase (`body/actors/update.rs`), and the Smash brain (`ambition_combat/src/brain/smash/`) are further points where a body can stop. Check the first incorrect fact, not just the last neutral control frame.

### Reproduce and isolate

1. Start a fresh workshop with the normal content and room rules. Trigger the arrival by walking to the door. Dismiss all lines; wait for the cutscene to end. Keep Scout within a clear path and melee notice range. Do not press Attack for the first observation interval.
2. Observe all three raiders, not the first entity that matches the character name. Record stable body identity and room, position, `BrainBinding` default and source, live `Brain` variant, `ActorPolicy`, `ActorAggression`, `ActorDisposition`, `ActorTarget`, `Visit`, `Leaving`, `Posed`, `ControlHolds`, dormancy, and relevant damage protection at the end of staging and after release.
3. Check whether each `RestoreDefault` is delivered and accepted. Check the prepared character's autonomous profile. Confirm that any temporary navigation state stops owning movement. Capture command refusals and the brain-command warning log.
4. If the live brain is correct, follow the target through perception and decision, then the published `ActorControlFrame`, action selection, movement, and hit path. A brain that emits movement but cannot move has a different fault from a brain that never decides. Use the existing causal and simulation observation tools where available.
5. Record whether Dennis rallies when combat starts. Check his faction relationship, retaliation policy, kit and target. If a raider cannot attack, do not conclude that Dennis' independent combat policy is broken solely because he does not rally.
6. Compare against a normal encounter using `medium_striker` without staging, and a minimal directed actor that returns to its default combat brain. Repeat the workshop via the conversation start.

### Structural repair

Fix the first demonstrated failure at its owner. A staged actor has an autonomous default and a temporary direction task. Completing or releasing the task must restore the correct autonomous behavior without reconstructing an unrelated mind from mutable live state. The transition must be visible to the next decision phase and survive rewind. Reuse the existing brain binding, control hold and direction systems. Do not introduce a `npc_lab_raider` or `npc_creator` exception in the engine. Do not make all NPCs hostile by default.

Once the normal transition works, author an explicit combat intent for Dennis at the confrontation-to-fight boundary if the automatic ally rally is too passive for this scene. The game can direct him to defend Scout against the raiders (use the existing `actor.fight` seam if its semantics fit, or a small general extension). This must not suppress the goblins' ability to attack Scout or pin either side to an animation. Dennis must try to defend, but he need not land a hit in every playthrough. The player's fast victory is a valid outcome. Preserve Dennis' survival floor until the fatal story sequence.

### Witness

Extend an existing workshop integration test or add one focused reproduction. After the final line, leave Scout idle within reach for a bounded simulation interval. Observe raider approach and actual enemy attack intent/move, with a real attack that can hit Scout. Observe Dennis' target acquisition and a defensive combat attempt while enemies remain. A controlled fixture may protect Scout from death during measurement, but must not change target eligibility. Exercise a directed hostile after release and an undirected hostile as a control. Do not accept a player-driven kill count as the only witness: `tests/common/walk.rs::through_the_raid` actively hunts and attacks the enemies, so it can defeat inert bodies.

## 2. Reliable breach, combat staging and injury

### Arrival

Keep the normal dialogue and spatial triggers. The door is currently a `LockWall` gated by `intro_barn_door_broken`; Dennis says he will lift the bar and the script sets that flag. Replace that action with a physical breach. Reuse the existing bomb and breakable infrastructure (`BreakablePlatform` has customers elsewhere in the intro generator). Inspect its damage admission before changing the door type. A generic targeted break command can be a last resort if the current breakable damage contract cannot express this scene, but the visible detonation must cause the break and update collision. Do not simply play an unrelated effect over an already-open door. Persist the broken state across reload and do not repeat the explosion on a completed scene.

The entrance bomb must have a source: a raider's carried item or authored finite supply. No bomb materializes in the middle of the door. The explosion opens the path; actors enter through it under normal movement. Keep Scout and Dennis safe from the breach by staging, distance or cover. Keep the second bomb (for Dennis) distinct from the spent door bomb.

The current formation starts at approximately x=1260 and adds +160 for each subsequent raider. The barn camera zone ends at x=1344. Choose three reachable positions inside the barn and frame them with Dennis before the confrontation. Adjust the generator in the map-assets submodule and regenerate `assets/worlds/intro.ldtk` through its normal authoring workflow. Do not edit only a generated world and leave the generator stale. Check the current source before changing either.

### Wound Dennis

The current brute scene orders both actors to `intro_bench_station`, then relies on Dennis still walking during a dialogue line. In `project_cutscene_hold`, a pending visit is both the movement exemption and the damage-invulnerability exemption. Arrival restores protection. Reading a line for longer can therefore change whether the bomb damages him.

Separate permission to move from permission to receive a directed blow. A scene should be able to hold a staged actor in position, suppress ordinary autonomous decisions, and explicitly allow the intended physical damage. Keep ordinary cutscene protection for other actors. The scene owns only its own temporary claims; release them on completion, skip, abort and reload. Do not clear unrelated invulnerability. Check combat standing as well as damage immunity.

Give the brute and Dennis distinct reachable throw and impact marks. Wait for both to arrive and settle. Direct the thrower to face Dennis. Verify line of flight and the real blast radius using the item body and actual collision geometry. `body/direction.rs::throw` currently uses `GROUND_ITEM_GRAVITY`, while `ambition_abilities/src/ranged/bomb.rs::BOMB_BODY` uses a gravity scale of 1.5. Correct the launch solver at the shared item-physics seam. Do not add a second bomb trajectory constant in the story script. The existing `actor.throw` also empties the hand and calls `throw_minted_item`; for a physical bomb use the existing `ambition_held_items::release::release_carried_item` transaction to retain its identity and custody.

Wait for an observed damage outcome from the actual throw or detonation, attributed to the bound Dennis and the specific attack/item. A timeout, a missing bomb, or unrelated melee damage is not a successful wound. If a correctly staged bomb misses, the game-owned scene may direct the brute to use a visible reserve projectile (javelin/arrow). Use ordinary hit resolution or an explicit bounded directed projectile trajectory. It must have a source and visibly reach Dennis. Do not silently apply the fatal wound behind an animation. Exact content and art for this fallback are deferred; use it only when available and needed.

Do not kill Dennis before the last lines. Record the wound as a story prerequisite. The final death can remain the existing scripted `Fall`, with the real injury established before it. A player who reads slowly, skips presentation, or has fought the brute in a different location must reach the same essential consequences.

## 3. The case and item custody

The `creator_case` held-item spec and art already exist (`ambition_characters/src/brain/action_set/mod.rs`, `assets/data/held_item_art.ron`). The workshop generator has a bench but no ground-item placement for the case. `actor.hold` creates a `HeldItem` from the registry without transferring a physical object. The freight chest currently grants a recovery flag. Replace those temporary shortcuts.

Use the existing `GroundItem` placement and stable `SimId` identity. Give the case a fixed authored placement on the bench, with support and collision that keep it there at rest. Decide how to handle Scout taking or displacing the case before the theft. The simplest first policy is to reserve custody of this particular story prop until the theft; alternatively, the brute can pursue its actual location or negotiate a transfer. Do not duplicate or teleport the case to satisfy the script. This policy belongs to the game.

There is already an NPC fetch mechanism: `body/errand.rs::Errand::fetch`, `settle_errands`, and `ErrandOutcome`. It goes to the identified item, checks same-room custody and reach and uses `ambition_held_items::take_ground_item`. The pickup is the same custody transaction used by the player. Use or expose this mechanism through prepared authored commands and conditions. A cutscene currently exempts pending visits from holding actors but not explicitly pending errands; account for the actual direction task so the new pickup can run. Do not add a bespoke case pickup system.

A successful theft changes the case's custody from world to the bound brute and projects the hand's appearance. The case must be absent from the bench because it was taken, not because a flag hid a duplicate decoration. If the brute's hand is full, resolve the existing object's release first. The script must verify the new custody before setting `intro_case_taken`.

The brute leaves through `workshop_to_lane` with the item. The existing item checkpoint/whereabouts ledger and room-transition code are starting points for preserving identity across departure. A continuous simulated journey to the freight siding is not required. The game can record the same case in offscreen transit, then place it in the siding's storage or chest. Only one representation can own it at a time. Recovery is a consequence of actual player custody/recovery, not an unrelated chest flag. Review the existing quest `intro_creator_case` when integrating this, and preserve its user-facing progression.

Separate the brute's permission to escape from Scout's permission to leave the story scene. Today the yard gate uses `intro_case_taken`, and `creator_final_fragment` also writes that flag. A successful case transfer, brute departure, final conversation and scene completion are different facts. Do not open Scout's exit merely to let the brute escape, and do not assert case theft from the final dialogue. Use existing actor-specific passage mechanisms if suitable; choose a game-owned exit policy if not.

## 4. Camera and interruption

Use the existing camera-pan and release mechanism first. For a fixed mark it can be enough. For the variable fight end, bomb flight, escape and final conversation, the required targets are the actual bound actors or item, not the coordinates of the bench. Extend reusable framing to targets/groups only if the existing camera API cannot express this. Use actor-relative framing and a bounded zoom with room limits. Check the current camera-zone clamp and split-screen behavior. Do not direct a different island's view.

The arrival should show the breach and all arriving goblins; the final fight moment should show the brute and Scout; the next shot should show the brute, Dennis and the bomb's path; the theft and exit should show the case; the final lines should show Dennis where he actually is. The camera returns to player control after the scene. Skipping may omit cinematic holds but must not omit the physical prerequisites.

Fix the skipped-wait issue at the sequencer owner. `CutsceneRuntime::tick_skipped` can traverse multiple beats while `tick_active_cutscene` supplies a single precomputed wait answer for the current beat. Commands are emitted as consequences and execute outside the stepper. Do not evaluate a later condition from the old answer or before a preceding command takes effect. A skip should cross presentation-only beats freely, but stop at causal boundaries until a new authoritative result is available. Required outcomes need a different timeout/refusal policy from optional staging. Use the existing command and condition catalogs, not a second story VM.

The two brutes enter on the same tick. The [room condition](../engine/story-sequences.md) `actor.group_count npc_raid_brute 1 @dennis` starts the theft in the workshop. Only the live brute can take the role. The damage system applies `last_survivor_at` for each hit in the encounter. Thus one brute survives even when both take lethal hits on the same tick. The surviving sword raiders leave through `workshop_to_lane`.

**A save inside the arrival (2026-12-12).** `intro_raiders_coming` is set inside the arrival scene and is the raid's started fact: the room's line starts the encounter from it. `intro_raid_arrival_seen` is the arrival's completed fact. A save taken between them came back with the three raiders built by the room and no arrival: the door trigger is behind the player, so the breach, the staging, the lines and the release never ran (measured: 4000 frames, scene never played). The workshop's lesson module now plays the arrival again whenever the raid is called or started and the arrival is not seen, so the scene stages and releases the raiders the room rebuilt. It re-binds the raiders that exist, skips a breach the door remembers, and mints nothing: three raiders once, one case on the bench (temporary app_it probe, removed).

**A save inside the brute's scene (measured 2026-12-12, no change needed).** A save taken after the brute took the case and before it shipped keeps the raid encounter `Untouched`, so the workshop comes back as the raid's start: three raiders, the brute to come, and the one case back on the bench (its custody is not saved while he holds it). `intro_dennis_wounded` stands, so the replayed scene does not bomb him again (`BeforeFact`). Fought again, the raid ends as before: the brute takes the one case, it ships, and the last words play. The policy is that an interrupted raid restarts at its first wave. `intro_case_taken` stays set across that restart while the case is on the bench; nothing outside the tests reads it, so it is a log of the first attempt, not a gate. (Temporary app_it probe, removed.)

Still open from this paragraph: Preserve other players' simulation and cameras.

## 5. Implementation order and evidence

| Pass | Deliverable | Evidence |
|---|---|---|
| A | Reproduce and fix inert goblins/Dennis at the shared authority | Actual attacks after staging, ordinary and directed controls agree |
| B | Repair required wait/command boundaries and actor direction/hold separation | Normal, slow-dialogue and skipped sequences give the same required effects |
| C | Real door breach and reliable injury | Detonation changes door collision; damage receipt names Dennis and the real attack |
| D | Bench case transfer and durable custody | Exactly one case before, during and after theft; no duplicate on reload |
| E | Room-scoped camera and narrative gating | Required subjects visible in relevant viewport; unrelated island unaffected; final conversation precedes Scout's exit |
| F | Content polish | Playtest variations; improve animation, shots, dialogue and combat pacing without new engine special cases |

Build on `game/ambition_app/tests/intro_training.rs`, `the_raid_brute_takes_the_case.rs`, and `tests/common/walk.rs`. The current raid test witnesses bomb flight and a health decrease, but does not attribute the damage to the specific bomb or require combat from Dennis. The current arrival test checks one raider. Improve the evidence in a few existing tests. Use a fresh explicit workshop start and both arrival routes; include slow confirms, skip, save/reload and rewind at causal boundaries. Test two live islands if changing scope. Record a rendered playthrough or inspect actual viewport projections for the camera assertions; a world-space distance alone does not prove on-screen visibility.

The first pass is a bug investigation, not a request to make the AI generally stronger. Improving AI can improve the fight later. The immediate goal is to make the real fight happen, and give a future story author reliable mechanisms for direction, damage, custody and framing.
