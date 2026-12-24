# The queue — closed rows

**This page selects no work.** The pages in [`queues/`](queues/README.md) select
it. Agent 5 closed the old rows on 2026-12-24. Their detail is in Git history
(`git log -- docs/planning/queue.md`), and the open part of each one is at the
owner that its line names. Do not add a row here.

Links and checks use these headings, so do not change one without its readers.
`scripts/checks/check_blocking_set_names_every_gate.py` reads each
`**Blocked by:**` field. A heading with `✅`, `DONE` or `CLOSED` marks a closed
row for the consolidation checks. Run
`python3 scripts/checks/check_planning_anchors_resolve.py` after an edit.

## Rows closed or moved to an owner

### LOCAL-REASONABILITY — semantic ownership and reliable composition

Closed as a campaign 2026-12-24. Rows C1 to C5, B and D to G are done or measured. Row A (a ride or a capture that answers a command with its outcome) has no customer: the queue item that first needs one builds it. Contract: [native results](../systems/gameplay-effects.md#results-of-a-native-action).

### ARCHITECTURE-COMPOSITION — link owned facts and preserve causal boundaries

Closed as a row 2026-12-24. Each open slice is on its owner's page: [effects](engine/actor-effects-and-modifier-composition.md), [capability linking](engine/capability-linking-and-prepared-facets.md#bounded-implementation-slices), [world composition](engine/reusable-authored-world-composition.md#implementation-slices), [body anchors](engine/body-anchor-bindings.md#delivery-packets-and-proof), [story sequences](engine/story-sequences.md#own-each-admitted-playback-before-binding-its-roles), [body action](../systems/body-action-execution.md), [observation](engine/bounded-perception-and-attention.md#obs1--make-attention-the-native-evidence-admission-boundary) and [optional domains](engine/capability-and-runtime-composition.md#optional-domains-are-customers-of-the-core). Agent 5 takes a slice when a queue item meets the defect.

### DOOR-LOCKS — lock a door until a condition or a key

Built. A game's own look for each lock kind (DL5) waits for a game that draws its own locks. Owner: [door locks](engine/door-locks.md).

### GNUTON-POLISH — the GNU-ton fight, presentable (Jon 2026-11-21)

Done 2026-11-21, with a rollback check on 2026-12-04. Owner: [boss cinematics](game/boss-cinematics-gnu2-and-motion.md#gnu2s-finale-gnuton-gnu2-finale).

### ABILITY-VARIANTS — finish the authored loadout through shared capability seams

Built. The timing of Precision Blink and the remaining loadout work are at the [ability loadout](game/ability-loadout.md#open).

### ASSET-AUTHORING — edit owned sources and prepare the meaning once

Closed as a row. Open work: [asset library](engine/asset-library-editor-and-delivery.md), [sprite work](../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#remaining-work), [authoring tools A5.2](engine/authoring-and-tools.md#a52---carry-context-and-execution-results-across-clients) and [LDtk L4.1](engine/ldtk-authoring-and-world-tools.md#l41--prepare-the-complete-edit-before-writing-source).

### LEVEL-TRUTH — authored level data in the map submodule, one owner per room

Done. The map submodule owns the authored levels, and `level ownership status` names an owner for each room.

### POSE-CONTINUITY — one visual transition path after the completed base poses

Closed as a row. CLIP1 and CLIP2 are built. The geometry half of CLIP3 waits for an Alice sheet with Hash's track for each frame. Owner: [expressive poses, Phase 3](demos/smash-expressive-fighter-poses.md#phase-3---improve-continuity-and-body-weight-polish).

### LEVEL-1 — the lab raid and the first level after it

[Agent 2](queues/README.md) has the open part, with Act Zero. Design: [level 1](game/level-1.md).

### FINAL-BOSS — the bossofthegame on the shoulders of a giant

The session that has the final boss has the open part. Design and later work: [final boss](game/final-boss.md) and [note highway](engine/note-highway.md).

### CONTENT-AS-DATA — content still written as Rust

Closed as a row. When a queue item finds a value that the game reads only once at startup, give its schema a `Restater`. Owner: [fast iteration](engine/fast-iteration-implementation.md).

### TEST-LANES — keep required test lanes executable

Closed as a row 2026-12-24. New failures go to the requests of [agent 5](queues/engine-and-release.md#requests). Owner: [test-suite rationalization](test-suite-rationalization.md).

### AP14 — actor kernel decomposition

The last selected move, residents' daily life, is item 5 of [agent 5](queues/engine-and-release.md#items). The rules, the inventory and the later cuts are at the [decomposition plan](engine/actor-monolith-decomposition.md#what-the-kernel-keeps).

### I2/I3 — finish independent content authoring and safe reload

Built. Measure a wasm module's cost in a real room before you work on its guest stages again. Owners: [extension model](engine/extension-model.md) and [iteration evidence](engine/extension-iteration-evidence.md).

### MOUNT-RIDER-CUSTOMER — a shipped rider controls a shipped mount

Done: the robot commandeers a riderless shark, and the ride, its end and a rewind each have a witness. No NPC rider needs `MountedBrainCache`. Contract: [body relations](../systems/body-relations.md#ride).

### HOSTED-PLAY — a person plays a host and a guest

Built. A person can play it with `--host-world PORT` and `--join-world ADDRESS`. A problem that Jon reports goes to [hosted multiplayer](../systems/hosted-multiplayer.md).

### PORTAL-SIMILARITY — canonical parts and scaled mirror portals

P1 to P6 and R1 to R7 are built. Default for Q189 until Jon rules: the present behavior, an unmirrored view after a reflecting pair. Owner: [portal open work](engine/portal-parts-similarity-and-chirality.md).

### PRESENTATION-COMPOSITION — order appearances and add a 2.5D view

Built. Defaults: side-on perspective on the desktop, and the present default on each other device. A run on a physical device can change them: [device performance and defaults](engine/presentation-order-and-25d-rendering.md#device-performance-and-defaults).

### GNU-MOTION-PARTS — diagnose and fix non-smooth giant motion

Fixed and measured at 60 and 144 Hz (2026-11-18). A hitch that Jon sees goes to the [owner](game/boss-cinematics-gnu2-and-motion.md#the-giants-motion-gnu-motion-parts).

### LEADENSADDLE — the Frontier dimension and Marshal Gallus

[Agent 1](queues/western.md) has the open part.

### SIDING — the Frontier's first slice: Halfway Siding, the Number 9, Clinker Flats

[Agent 1](queues/western.md) has the open part.

### GATE-STARTUP-FLICKER — diagnose the wormhole at startup

Fixed 2026-11-11, and the desktop cold start was captured with no wrong frame (2026-12-14). A flicker that Jon sees on the Steam Deck goes to [startup rendering](game/gate-network.md#startup-rendering).

### MULTIPLAYER-SEAMS — make local multiplayer safe for netplay

Built, with a witness for each gate. A person at two pads has not played it. A problem goes to [peer rollback](../systems/peer-rollback.md#a-room-crossing-between-peers).

### ASSET-PREVIEW — local composition and release audit are separate operations

Done 2026-11-10. Contract: [packaged asset guard](../tools/packaged-asset-guard.md).

### ASSET-PRODUCT-LAYOUT — runtime roots by tier; editor products apart

Built (Q82, Q83). Plan: [asset preparation and residency](engine/asset-preparation-and-residency.md#products-are-laid-out-by-what-they-are-q82-q83).

## Receipts

Closed rows retained only where an open row, a script or an inbound link still needs their identity.

### NET-AUTHORITY-EXPERIMENT — compare hosted-world replication with GGRS

Done 2026-12-15. Ambition's multiplayer is a hosted world over
`bevy_replicon` and renet (`ambition_hosted_world`), with rollback per live
room on the host; Smash keeps GGRS. Each acceptance clause and its witness
are at the [experiment owner](../systems/hosted-multiplayer.md),
and guest prediction (HP1–HP5) at the
[prediction contract](engine/hosted-prediction-contract.md). The windowed
play waits as [HOSTED-PLAY](#hosted-play--a-person-plays-a-host-and-a-guest).

### SIMULATION-ISLANDS — room-level rollback inside a hybrid world

Done 2026-12-15. Rollback is per live room on the hosted host
(`ambition_hosted_world::room_rollback`); Smash keeps its single rollback
domain. Each acceptance clause and its witness, the checkpoint and restore
barriers measured 2026-12-15, and the history (ISL-1 to ISL-4, narrative
per room, review fixes) are at the
[owner](../systems/hosted-multiplayer.md).
The hosted half is
[NET-AUTHORITY-EXPERIMENT](#net-authority-experiment--compare-hosted-world-replication-with-ggrs).

### BRAIN — finish truthful fighter attack selection

Done 2026-12-16. Representative CPUs choose movement-compatible attacks from
their authored kits through attack admission, with no second rule, reach
floor or fighter exception. Roads 1–4 are done, measured, or have no shipped
customer. Three attack-choice changes were measured on 48–96 fresh matches
each and rejected; the last BRAIN item (late calls after an edge attack) had
one more measured attempt, which made the Admiral worse, and it waits in
[REC2](engine/fighter-brain.md#rec2--execute-the-policy-the-forecast-evaluated)
for an instrument of several hundred matches. The row's record is at
[the fighter-brain plan](engine/fighter-brain.md#queue-record-brain-closed-2026-12-16).

### SEMANTIC-AUTHORABILITY — make correct changes require less nonlocal knowledge

Done 2026-12-10: SA1–SA7 landed, each with a real customer: `./run_tests.sh --local`, the bounded task packet, draw/throw/fetch/walk answered at their real outcome, a move file with no Rust edit, `common::scenario`, durable save sections, and one crossing road. SA0/SA8 model evaluation not run (maintainer). Follow-ups at their owners.

### BOSS-CHARACTER — one character path for bosses — ✅ DONE 2026-11-21

Done 2026-11-21: a boss is an instance of its prepared character; each profile names its `character`, the pack refuses a name no row answers, the Hall shows every boss character, and the inspector bridge is deleted. Owner: [boss system](../systems/boss-encounter-architecture.md#boss-state-belongs-to-the-entity).

### RADIANT-NPC-HTN — authored NPC lives and replaceable planning — ✅ DONE 2026-11-17

Done 2026-11-14 (slices 1–7; closed 2026-11-17): Nikobolt and Coulomba follow text-authored HTN schedules, share the lab affordance, replan, and persist through departure, re-entry and save/load. Owner: [radiant NPC planning](engine/radiant-npc-planning.md).

### BOSS-CINEMATIC-COVERAGE — give every boss a Wolfenstein-class name intro — ✅ DONE 2026-11-17

Done 2026-11-17: every boss shows its name card after it wakes (the encounter's `BossNameCardCue`, or its conductor's), in each local view of its room, and bespoke intros are not doubled. Owner: [boss cinematics](game/boss-cinematics-gnu2-and-motion.md).

### GNUTON-GNU2-FINALE — summon a second GNU through a real portal — ✅ DONE 2026-11-19

Done 2026-11-19: GNU2 is called through a real portal pair and fights beside GNU-ton; the space phase is retired. Since GNUTON-POLISH (2026-11-21) GNU2 escorts GNU-ton without a bar of its own. Owner: [boss cinematics](game/boss-cinematics-gnu2-and-motion.md).

### MOVING-SUPPORT — retain a support's shape motion

Done 2026-11-25 for the no-portal scope: a changing support publishes its start shape (`SurfaceChain::shape_before`), and every native reader (carry, prior support, ledges, point velocity) uses it. The portal cases are PORTAL-SIMILARITY's SUP1. Owner: [slopes, feet and ride surfaces](../concepts/movement-collision.md#slopes-and-moving-supports).

### AUTHORED-PATHS — share geometry and retain movement authority

Done 2026-11-25 (PATH1): core's `PreparedPath` is the one path law (prepared geometry, a seeded phase, interval proposal and cut); hazards and platforms use it, and both old evaluators are deleted. Owner: [kinematic world objects](engine/kinematic-world-objects.md).

### ITEM-CONTENT — remove retired items without letting fixtures retain them — ✅ DONE 2026-11-17

Done 2026-11-17: the Javelin and the Sealed Note are gone from the item grid, `items.ron`, the intro dialogue and every test that granted them; their slots are reserved empty cells. Owner: [ability loadout](game/ability-loadout.md).

### CHARGEN-SPECIES — species parameters and asymmetric overlay views — ✅ DONE 2026-11-19

Done 2026-11-19: species heads expose their own parameters, and one-sided details keep their side in mirrored cells. Owner: [species knobs and overlays](game/chargen-species-knobs-and-2d-overlays.md).

### ASSET-SELECTION — one selected-file contract for runtime and tools — ✅ DONE 2026-11-17

Done 2026-11-10 (closed 2026-11-17): the Rust runtime reader and the Python packaging reader pass the same six selected-file cases, and the inspector finds music, the registry, the SFX bank and fonts through the selected set. Owner: [asset library](engine/asset-library-editor-and-delivery.md).

### ASSET-PUBLISH — selection does not audit old bundle payloads — ✅ DONE 2026-11-17

Done 2026-11-10 (closed 2026-11-17): accept is one copy-and-hash pass, publish checks only that a newly selected bundle has its members (1.1 s to 60 ms on 200 bundles), and deep payload inspection is the explicit `Store.audit()`. Owner: [asset library](engine/asset-library-editor-and-delivery.md).

### GEOMETRY-OBSERVABILITY — render the effective geometry behind gameplay — ✅ DONE 2026-11-17

Done 2026-11-17 (`ce8fbaf68`): F1 and headless JSON report the same effective collision, combat, interaction, portal and navigation geometry, with room, subject and tick context. Contract: [developer tools](../systems/developer-tools.md).

### ENEMY-NOTICE — complete first-sight beats on the existing brain paths — ✅ DONE 2026-11-18

Done 2026-11-18: skirmishers have the first-sight beat (`SkirmisherCfg::notice_s` from the profile's `tactics.notice_s`), the dilophosaurus and the pirate crew author it, and the crew's notice cues are new recipes. Owner: [enemy patterns](game/enemy-patterns.md).

### WORLD-LAYERS — fold the remaining long dimensions into connected regions — ✅ DONE 2026-11-18

Done 2026-11-18: the long Jungle and Magical worlds are folded into connected regions through the existing portal and gate machinery. Further arches wait for a traversal distance that warrants them. Owner: [world layers and travel](game/world-layers-and-travel.md).

### Music playback — owned handoffs and prepared entrances

Done 2026-11-23: music handoffs are owned and entrances prepared. The prior same-product continuation finding is closed by explicit continuation-use identity (`2fb366d1e`); retain the owner's native-capture limits. Owner: [music programs and owned playback](engine/music-programs-and-playback.md#a-continuation-use-is-distinct-from-its-scheduling-deadline); [diagnostics](../systems/music-playback-diagnostics.md).

**Gameplay follow-through:** MUS5–MUS7 landed 2026-12-01, and MUS8's first half
on 2026-12-14. The [music programs page](engine/music-programs-and-playback.md)
holds the receipts and their limits. The typed script request that remains is
in [tracks](tracks.md#combat-ai-and-behavior-reservoir).

### SCALE-FEEL — the same body behavior at a different scale

Done 2026-11-25 (SR1): the frame resolver converts each body's gravity response to its material scale, and an underivable response is a refused frame the kernel will not step. Owner: [scale-relative gameplay](../concepts/movement-collision.md#bodies-at-another-scale).

### DOOR-EDGES — outdoor joins that are still doors

Done 2026-11-16: every outdoor pair of the other worlds keeps its door, each with a stated reason ([verdicts](game/hobford-polish.md#door-census-of-the-other-worlds-row-5-2026-11-14)). Rule: [level design guide](../authoring/level-design-guide.md).

### SMASH-DEFECTS — select-screen, respawn and result lifecycle

Done 2026-11-10: SD-01 to SD-05 (off-page portraits drawn, default air jumps at respawn, a result clock that ran while paused, a stale mouse at route entry, invisible page controls), each with a headless test at its owner that a poison of its fix reddens. SD-06 (47 select-screen components marked changed on every idle frame, now 0) and SD-07 (one portrait resolution per occupied card per frame, now 0; a failed load restarted every frame, 8 ms a card on a VM missing two portraits) measured before and after; the windowed UI-layout saving of SD-06 is unmeasured and not claimed.

### NET-INPUT-WIDTH — remove idle room consensus from every frame

Done 2026-11-10: `PeerInput` is 80 bytes at wire identity 9 (was 168); the 96-byte verdict is an 8-byte token compared, never decoded, by each peer. All `two_peers` agreement cases pass. Measured link traffic fell only 0.5% in steady play and 4% across crossings, because GGRS already delta- and run-length-encodes inputs. Owner: [compact peer input](../systems/peer-rollback.md#input-payload).

### LOADOUT-AUTHORITY — equipment changes enter through simulation input

Done 2026-11-10: both menus turn an equip or a stow into a stamped host intent (`ItemEquipRequested`, and the new `ItemStowRequested`); the simulation applies an ability to the worn set (`apply_item_equips`) and a weapon or the portal gun to the hand (`ambition_held_items::apply_hand_requests`), on the body the requesting participant drives. The menu writes no body. Witnesses: `hand_request_tests` (own hand only, missing or ambiguous driver, portal pair kept), the menu parity tests through the real applier, and app_it `a_menu_equip_is_a_stamped_request` (equip and stow replay to one hand under the sync test). Schema 433. Owner: [ability loadout](game/ability-loadout.md#open-for-bombs).

### PARTY-TRAVEL-POLICIES — configurable group crossings and a leader view

Done 2026-11-04 (`4cb723b8c`, `5ed9bb73a`): independent/leader/any/all-member crossing policies, bidirectional gate idle timing, native body transfer and leader view are implemented. Default remains independent adaptive play; keep camera geometry out of travel authority. Owner: [game multiplayer](game/multiplayer.md).

### SHOT-END-REPLAY — a brain that saw its shot end replays differently — ✅ DONE 2026-10-11

Done 2026-10-11: the replay inconsistency was a stale body-motion read on rewind, not shot-end identity. See [integration audit](triage/2026-10-11-integration-source-audit.md).

### A4 — separate control authority from body execution on the real schedule — ✅ DONE 2026-10-09

Done 2026-10-09: accepted participant control is separated from body execution on the real simulation schedule. See [simulation authority](engine/simulation-authority-and-determinism.md).

### AUTHORITY-POLISH — one owner per mechanical fact, and no mirror in the rollback kernel — ✅ DONE 2026-10-09

Done 2026-10-09 (C11): no second mirror is retained as an authority for the surveyed mechanical facts. Reopen only for a concrete duplicate. See [consolidation plan](consolidation/consolidation-plan.md).

### SETTINGS-ROLLBACK — a settings change reaches simulation only at an admitted rebase — ✅ DONE 2026-10-08

Done 2026-10-08: settings reach simulation only through admitted rebase. Keep per-scope settings out of unvalidated mid-session writes.

### AUTHORED-INTERACTABLE-STATE — facing gates, per-chest and per-pickup persistence — ✅ DONE 2026-10-08

Done 2026-10-08: facing gates and chest/pickup state use explicit per-object persistence. See [authoring and tools](engine/authoring-and-tools.md).

### ID-PEER — remove host-local lineage from peer-stable mechanical identity — ✅ DONE 2026-10-03

Done 2026-10-03: peer-stable mechanical identity no longer inherits host-local lineage. Preserve the local/canonical identity boundary; consolidation ledger and checks depend on this closed row.

### A10 — candidate world / last-good-world publication — ✅ DONE, DEMOLITION CLOSED 2026-09-16

Done 2026-09-16: candidate-world and last-good-world publication are complete. A failed candidate cannot mutate the live published world. Keep this closed row for the consolidation-ledger guards.

### A12 — finish move-contact attribution and reflection identity — ✅ DONE 2026-09-19

Done 2026-09-19: move-contact and reflection attribution use occurrence identity; an outcome for another/no occurrence grants no move credit. This A12 is not the separate frontier A12 flow-validation task.

The `00bf92c22142` static review identifies a current body-strike
construction and early-overlap gap in that rule.
[CR1's construction follow-up](../systems/hit-reception.md#origin-of-a-strike)
owns the bounded correction. Preserve this historical receipt and reflection
work; the audit does not establish when the gap entered the source.
