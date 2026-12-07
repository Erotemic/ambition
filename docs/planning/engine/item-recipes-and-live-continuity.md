# Item recipes and live continuity

**State:** IR1–IR4 done (2026-11-24), rechecked at source `c903d99e8c2e`,
2026-11-29. Preserve those receipts. The
one bounded follow-up below, that a rebuilt creator must not reuse the
sequence of an item retained after its last checkpoint, landed 2026-11-30;
its crossed-road acceptance has not been run.

**Owners:** [A7 item custody](item-custody-and-accounting.md),
[construction](construction-and-reconstitution.md), and
[OW3 residency](open-world-runtime-and-residency.md). The
[queue](../queue.md#a7--make-item-occurrence-authority-explicit-where-it-carries-a-real-invariant)
records IR1–IR4 and the remaining follow-up. This page owns recipe and
continuity work; it does not replace those domains' identity, retention or
publication contracts.

## Decision

Retain the item recipe selected when an occurrence is created. Use that
recipe for both room construction and custody reconstruction. Keep a live
item's current pose in its body owner. Capture dormant and durable state at
the accepted lifecycle boundary. Save rows are an output of those native
facts, not the only native store from which a dormant recipe can be read.

These facts have different meanings and change rates:

| Fact | Meaning | Owner and change boundary |
| --- | --- | --- |
| Content definition | Held/use behavior and authored physical form | Admitted content generation |
| Occurrence recipe | The selected definition and required instance choices, including canonical geometry | Item owner; selected at mint or explicit migration |
| Identity and disposition | Which occurrence exists, its custody and its room | Existing occurrence/custody owners; accepted transitions |
| Current pose | Where a live body is now | `BodyKinematics` in that room's simulation |
| Held exit context | Where and how the occurrence can re-enter the world if its holder ends | Item custody; binding, accepted transfer and selected retention cuts |
| Dormant state | The fields retained when a room gives up live ownership | Existing residency/retention boundary |
| Durable export | The retained facts at one accepted save or checkpoint cut | Session coordinates; domain owners supply their records |

With the same admitted content and retention policy, create → retain →
reconstruct must preserve each retained field. This does not require saving contact
solver state, velocity or every ECS component. The policy must name what it
keeps. Provenance says who created an item; it cannot supply physical inputs
that the creator did not retain.

## Source findings

The two findings below were the 2026-11-21 inputs to the completed IR1–IR4
work. They are historical causes, not current implementation gaps.

### Reconstruction discards the original geometry

Before IR1, the mint retained provenance and a held-item ID but lost its
canonical extent. Room and missing-custody reconstruction used a universal
36 × 36 body. The shipped regrown coconut had a 14 × 11 body, and an ordinary
actor weapon drop had a 32 × 32 body. Identity survived while geometry changed.

IR1 retained the selected half extent and made both reconstruction roads use
it. The end-to-end coconut receipt below covers the shipped authored input.
Keep the explicit pre-v12 fallback; a save that never held the original
extent cannot recover it exactly.

### Live motion invalidates dormant recipe work

Before IR2–IR4, moving an item updated the whole occurrence map, invalidated
recipe conversion and encoding, and could request a full save each confirmed
frame. Room preparation also read recipes back from save rows.

The native recipe owner, shared allocations and checksums, and pose capture
at accepted lifecycle cuts removed that feedback loop. `placed_in` now uses
the existing room placement index. The confirmed host pose overlay and
one-second output interval preserve live positions without making every
moving frame change the rollback save. The receipts below state their
measured scope. They do not make a full file write independent of population
or make every lifecycle change constant-cost.

## IR1 — retain the recipe chosen at mint

**Standing contract:** the item owner retains the recipe selected at creation.
Both room and missing-custody reconstruction use that recipe, including
canonical half extent, stable spec reference and provenance. Identity and
custody remain with their existing owners. Do not recover extent from a
sprite, an ID spelling, a transformed world box or a universal default.

Construction uses the selected content and continuity inputs. An admitted
content change follows the current preparation and migration contract; a
stable ID does not authorize an unrelated live registry read. Keep the
retention table below explicit. Initial hang policy, remaining flight state
and holder-derived material do not become durable merely because extent is.

Use the established save admission policy for older rows. The pre-v12 row
keeps the default at which that format reconstructed it; no original extent
was recorded. Preserve the non-default coconut through both native
reconstruction roads. This packet is complete.

### IR1 first slice done (2026-11-22)

Commit `ecbcd50a` made canonical extent part of the occurrence's
recipe. `GroundItem::half_extent` is the extent its mint chose (every mint
goes through `GroundItem::released`, which already took it), the capture
copies it into `MintedItemDescription`, the checksum includes it, and
`PersistedMintedItem` carries it as exact `f32` bit words (save v12), and
writes no words for the default extent, which is what an absent field reads
back as. That keeps the round trip stable: a row from an older save is
rebuilt at the default and written back unchanged. (Writing the default as
words changed every loaded save once, and the refused-candidate fixture in
`an_edit_reaches_the_shipped_game` caught the extra candidate cycle.) Both
reconstruction roads, the custody restore in `pickup` and the room
construction in `publication`, build at `description.half_extent`; the
universal `MINTED_ITEM_HALF_EXTENT` survives only at the mint sites that
choose it and as the stated value of a pre-v12 row, which never stored its
extent and was rebuilt at that default. Witness:
`a_mint_keeps_the_extent_it_was_made_at` (a 7 × 5.5 coconut, its persisted
words, and the pre-v12 row). The rollback codec shape is unchanged (the item
and baseline roll back by clone).

### IR1 done (2026-11-24)

Commit `21a52828` supplied the **end-to-end witness**:
`a_regrown_coconut_keeps_its_extent_through_both_reconstructions`
(app_it, `the_primeval_trail`). The trailhead palm regrows
`primeval_trailhead_coconut_1` at its authored extent (not the universal
one). The room road: the trailhead unloads (the entity is gone in the hub)
and its build places the occurrence again at that extent. The custody road:
the coconut is banked in hand at a checkpoint, left in the hub so its
entity goes with that room, and a death rebuilds it in the hand from the
checkpoint's description at the same extent.

**What a reconstruction retains, by owner:**

| Fact | Retained by | Note |
| --- | --- | --- |
| Identity (`SimId`) and provenance (`SpawnOrigin`) | the minted description | the rebuilt object is the same occurrence, visible to the next capture |
| Item spec (`held_item`, a catalog reference) | the minted description | resolved at restore; a spec edited out of the catalog is reported, not guessed |
| Canonical extent (`half_extent`) | the minted description | save v12 words; a pre-v12 row keeps the default it was rebuilt at |
| Custody (held by whom, or in the world) | the custody baseline | unchanged by IR1 |
| Where an in-world occurrence lies | the occurrence ledger | unchanged by IR1 |

**Not retained, deliberately:** a rebuild is at rest.

- **Hanging state** (`HangingItem`): both the remaining timer and the
  placement's initial hang policy. The policy belongs to the authored
  placement and applies to a fresh growth. A rebuilt grown apple rests
  where its row places it and does not hang again.
- **Flight state:** velocity, `SettledItem` and the release kind
  (`ReleasedAs`, which arms a thrown bomb's fuse).
- **Holder-derived material** (`HeldMaterialBasis`): re-derived from the
  holder at the rebuild.

Making any of these durable is a separate decision with its own owner. Do
not add it to the description by default.

## IR2 — read native item continuity

**Standing contract:** the native owner keeps a selected recipe for every
retained minted occurrence, including those whose live entity is absent.
Current recipes, checkpoint recipes and replay inputs have distinct horizons.
Sharing an allocation does not make the latest recipes a checkpoint.

Decode durable rows at adoption. Room preparation, checkpoint capture,
missing-custody construction and boss-defeat retraction read native recipes.
Export occurrence, custody and recipe families from one accepted cut; a file
must not retain a recipe without its occurrence. The shared `Arc` records and
memoized checksums avoid repeated clone/hash work for an unchanged family.

A restore retains the recipes of the occurrence population it actually
keeps, including a spared room. Preserve the dormant-recipe witness below.
The [REL4 held exit context](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)
and admitted custodian succession remain separate work. A sufficient physical
recipe does not supply a missing orphan-release location.

### IR2 done (2026-11-24)

Commit `d038977c` supplied **the native owner**. `RetainedMintRecipes`
(`ambition_platformer2d_items/src/pickup/minted_horizon.rs`) holds the
recipe of every live mint and every dormant mint the ledger still has:
placed in a room that is not live, or carried by a body that is not. It
is rollback state on the session root (`resource.retained_mint_recipes`,
schema 539) and has one writer, `retain_mint_recipes`. That writer applies
the existing ledger rule to the live mints and to the earlier and
checkpoint recipes. A recipe goes when the ledger ends the occurrence
(consumed, spent) or forgets it (a restore retracts it).

**Decoded once.** A load decodes the saved family into the checkpoint
baseline (`adopt_checkpoint_baselines_from_save`). A candidate decodes it
into its own baseline (`CandidateDurableHorizon::from_save`). The retained
recipes take those rows from the baseline, so no second writer adopts them.

**Readers moved.** Room preparation (`RoomContinuity`) pins the native
recipes. Boss-defeat retraction reads them for dormant mints. The save's
minted rows are an export of them (`MintedItemRows`), encoded only when the
retained allocation changed. No simulation reader calls
`minted_baseline_from_save`.

**Checkpoint selection.** The capture selects the retained population at
the cut, including dormant mints. A restore that places a mint again after
it was taken up and used finds its recipe in the checkpoint, and the
retention writer returns it to the owner.

**Shared records.** `MintedItemBaseline` holds an `Arc` map. Checkpoint
pins, prepared inputs and snapshot clones share it instead of copying rows.
Its checksum is computed once per allocation and kept with it. The save's
minted rows had that memo (`RowsChecksum`); without it, the retained
recipes and the widened checkpoint baseline would hash every dormant
recipe on each checksummed frame.
The prepared-input digest (`ContinuityDependencies`) now covers the
recipe's extent as well as its provenance and spec.

**Witnesses:**
`a_dormant_recipe_is_retained_by_its_owner_and_returned_by_its_checkpoint`
(items lib) and the durable-horizon FI9 fixtures (session lib). The FI9
fixtures now seed their dormant recipes by the load road. Their idle-tick
and rollback-load timing bounds still hold with 10,000 dormant mints.

**Not done here:** the held exit context is
[REL4](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)'s.
IR3 removed the ordinary motion invalidation described by the earlier
receipt. A real retained-population or lifecycle-cut change can still rebuild
the recipe merge; that cost is outside the unchanged-motion result.

## IR3 — stop active motion from copying dormant state

**Standing contract:** `BodyKinematics` owns a live item's pose. The occurrence
ledger changes for creation, custody, accepted transfer and retirement, and
captures the current center at the cuts that need a retained position. A
missing entity during hidden construction or replay is not by itself a
dormant object. Keep the selected historical inputs on a restore.

Checkpoint, admitted reconstruction and room retirement must observe their
selected tick. Capture before accepted teardown removes the live owner.
Items retain their center; persistent authored bodies retain their own feet
convention and sparse population rule. Do not make the disk-output timer a
source of native construction state.

Preserve room-local rewind and retained occurrences in spared rooms. No live
motion enters the global world-operation queue. Keep the existing placement
index, unchanged-row equality, shared recipe allocations and checksum memos.
The native cost receipt below holds the live population constant while
varying dormant rows; it is not a full-save or all-lifecycle cost result.
Boundary capture, changed-family merges and full export may still visit the
selected retained population. Do not add a new partitioned collection without
a measured remaining customer.

### IR3 done (2026-11-24)

Commit `f43c3b0d` completed IR3 and IR4.
**The ledger no longer follows motion.** `record_placed_ground_items` writes
an item's `Placed` row on the tick it comes to rest out of a hand (or is
admitted as a mint) and not again while it moves; the live pose stays in
`BodyKinematics`. `capture_resting_item_poses` (held items) writes the live
center into each live room's placed rows at the cuts that read them, and
writes only a row whose pose changed:

- **Checkpoint commit:** in `CheckpointCapture`, after item physics and
  before the ended-mint compaction and the baseline copy.
- **Room retirement:** `RoomTransitionApplication::stage`, the one operation
  both hosts call, runs the generic `RetainedPoseCapture` schedule ahead of
  the publication commands that despawn the retiring rooms. The transition
  still names no item type.
- **Admission:** before `capture_room_preparation_inputs` pins an admitted
  operation's inputs (`an_admission_awaits_its_inputs`), so a reset that
  rebuilds a live room builds an item where it is.
- **Save:** the simulation's save mirrors the ledger's cut values, so motion
  changes no rollback value. Where a placed item is now reaches the file
  host-side, at output (IR4, below).

**Cost evidence** (release, one placed item moving beside dormant `Placed`
rows, a rollback-style snapshot clone and the peer checksum each tick,
median of 300 ticks; the probe is recorded here and was deleted): before,
4.3 µs with no dormant rows and 2.43 ms with 10,000; after, 3.1 µs and
3.5 µs. The ledger is not copied or rehashed by motion, and
`retain_mint_recipes` (keyed on the ledger) no longer rebuilds its O(M)
merge on a moving tick.

**Witness:**
`a_placed_item_keeps_its_row_while_it_moves_and_a_cut_captures_its_pose`
(held items lib): the row holds the rest point through five moving ticks,
and the cut writes the live pose. The cross-room, checkpoint and save app
tests hold the reconstruction side.

**Still open, and whose:** persistent authored bodies keep their 32 px refresh
(`WHEREABOUTS_REFRESH_DISTANCE`) and their feet convention. The checkpoint
restore's spared-room merge copies a spared room's rows as they stand: that
room stays live, so its retirement cut writes the pose later.
`verify_restored_domains` is unchanged: no capture runs between the pinned
ledger's install and its check. A candidate session of the experience that
plays reads the simulation's save, so an item in a live room is built at its
last cut there; that candidate is no longer discarded on every frame an item
moves (the residual `the_save_of` names). The held exit context is REL4's.

## IR4 — select durable output without changing gameplay state

**Standing contract:** persistence writes accepted semantic changes at the
first eligible confirmed opportunity and coalesces pose-only changes with
`POSE_ONLY_OUTPUT_INTERVAL`, currently one second. It is a maximum interval,
not a trailing debounce. Continuous motion cannot postpone it forever.
A prompt write includes the eligible current pose and satisfies that output.

The host clock schedules output and does not decide simulation state.
Keep confirmation, save-owner selection, unsupported-file protection and
failed-write handling. A deadline cannot authorize speculative output.
Switch and graceful-quit flushes belong to the outgoing owner and retain
ordering through teardown. A crash or abrupt browser close has no flush.

This is disk freshness, not a new checkpoint or a change to dialogue banking.
The pose delay is bounded while confirmed captures and successful writes
are available; prediction, storage failure and suspension can postpone it.
Every full file write still traverses the exported population. Separate
native maintenance, capture, encoding and actual output when measuring it.

### IR4 done (2026-11-24)

**Output policy, in persistence.** The autosave writes a change to the save
itself at the first confirmed opportunity, and a change only to where objects
lie in a live room at most once per `POSE_ONLY_OUTPUT_INTERVAL` (one second):
a maximum interval measured from the last write, so continuous motion still
reaches the disk. Every write joins the current poses, so a prompt write also
carries the pending pose. The interval uses `Time<Real>`, outside rollback and
checksums; with no host clock it does not hold anything back.

**Where the poses come from.** `publish_durable_pose_overlay` (the item
domain's `ItemCheckpointHorizonPlugin`, `Update`, confirmed frames only) publishes `DurablePoseOverlay`: each placed
item in a live room, in the file's integer pixels, tagged with the save owner
it was read for. `AmbitionGameSaveData::with_placed_positions` joins it into a
copy at output; a row is changed only where it is `Placed` in the named room.
A prediction never reaches the overlay, so a deadline never writes one.

**Graceful ends.** An experience switch goes through `SaveHandover`
(`hand_over_the_save`): on a confirmed world it writes the outgoing owner's
cut with its poses and parks the joined save, so the experience gets the
poses back if it plays again in this process; on an unconfirmed world it
writes nothing. A graceful quit runs `flush_the_save_on_exit` in `Last` on the
frame `AppExit` is written. A crash or an abrupt browser close gets no flush;
the interval bounds what it loses. Unsupported files (`SaveFileWritable`) and
the refused-state memory are kept; the refusal now remembers the poses with
the save.

**Witnesses** (persistence lib):
`a_pose_only_change_waits_for_the_interval_and_a_semantic_change_does_not`
and `a_switch_writes_the_outgoing_pose_and_parks_it` (with its unconfirmed
control).

**Limits:** every write still serializes the whole file; an incremental
format is a separate decision if frame-by-frame pose durability is ever
required. Other save families keep their own output demands.

## Reseed a rebuilt creator from the admitted item horizon

**Follow-up, source rechecked 2026-11-29 (seed landed 2026-11-30, below).** A physical item can remain
reconstructible while the creator of its identity loses its sequence state.
The item recipe is sufficient; the rebuilt creator's next mint is not.

**Native path:**

1. `apply_hand_requests` selects the participant's current
   `DrivingParticipant`, so a possessed authored body can equip a bag item.
   The ordinary throw road sees no physical object behind that hand and mints
   `SimId::spawned(creator, counter.next())` with matching `SpawnOrigin::Dynamic`.
2. The throw's item is admitted to `AuthoredOccurrences`; its recipe enters
   `RetainedMintRecipes`. If no checkpoint commits, the earlier
   `MintedItemBaseline` does not contain that descendant.
3. Release possession and retire the room. Ordinary `RoomContinuity` pins
   the current retained recipes, so room construction can rebuild the item.
   Construction also rebuilds the authored creator as a fresh root with the
   same `SimId`. `SimId` requires a default `SimIdCounter`; the ordinary
   `CharacterBody` constructor does not recover the retired counter.
4. `start_counters_past_remembered_mints` raises new counters only from
   `MintedItemBaseline`, the checkpoint/load family. It does not read the
   ordinary room construction's retained horizon. A second accepted bag
   throw by the rebuilt body can therefore reuse the surviving child's ID.

The second throw allocates a new entity; it does not find and return the
first item. Two live physical roots can then share one semantic `SimId`.
`record_placed_ground_items` already remembers that key and admits no second
occurrence row. `live_minted_descriptions` collects into a map keyed by the
same ID, so it cannot retain both recipes. Distinct item specs make that lost
authority visible. This is a source-supported composition, not an observed
native duplication or replay failure.

**Customer and fixture:** the shipped authored-body route is already exercised
by `a_character_released_in_another_room_is_there_when_you_come_back` and the
authored-enemy possession fixtures in `carried_item_crosses_rooms`.
`death_restores_the_checkpoint::mint_a_dynamic_item` uses the real quantity,
equip and throw road. Compose those roads with an authored possessible body
whose hand can equip the item. Keep the first item alive and uncollected,
and require actual parent and item entity retirement before returning. The
current tests cover reconstruction and throwing separately; this review did
not run their crossed case.

**Replacement:** at admitted reconstruction, seed the rebuilt creator's mint
sequence from the same selected retained item horizon that construction uses.
Retain any constructor-reserved descendants and an existing greater counter.
The item owner supplies typed parent/sequence facts; construction must not
parse descendant ID strings. Keep the selection and its dependency evidence
with the existing prepared operation. Do not write the current recipes into
the checkpoint to make the seed see them.

The seed is boundary work for newly materialized creators, not a per-tick
walk of all retained recipes. An already-live or rollback-restored counter
remains its current authority. Keep cheap unchanged ticks. Do not scan
arbitrary live descendants during resimulation:
the existing seed's comments record a replay failure when a future child
raised a restored counter. A retracted child must not reserve a sequence in
the earlier selected horizon. No global minting registry is required.

**Acceptance:** mint after the last checkpoint, release the creator, unload
its room, and return. Verify the old creator entity ended, its rebuilt root
has the same authored identity, and the first item retained its own identity
and recipe. Re-possess, grant/equip a second quantity and throw from a clear
position. Require two distinct semantic IDs, two physical roots and two
correct recipe/disposition records, including after another unload/return.
A second item kind helps detect a recipe overwrite. Keep a checkpoint that
already remembers the child, an unchanged live creator, another parent,
constructor-reserved sequences and rewind-before-first-mint as controls.
No new performance result or native acceptance is claimed here.

**Crossed-road acceptance, 2026-12-04**
([`a_rebuilt_creator_mints_past_the_child_its_room_kept`](../../../game/ambition_app/tests/a_rebuilt_creator_mints_past_its_retained_child.rs)).
Alice possesses the hub's authored dog. Its hand is given a gun-sword by
`ItemEquipRequested`, and the throw mints `placement:NpcSpawn-6889/0`, with
no checkpoint since. She lets the dog go, and walks to the neighbouring room
and back. The hub rebuilds the dog as a new entity with the same `SimId`,
and rebuilds the child from its recipe as a new entity with its id and kind.
- She possesses the rebuilt dog again, and it throws a portal gun from 160 px
  away. The mint is `/1`: two semantic ids, two entities, and two retained
  recipes, each of its own kind.
- After another leave and return, the same two come back.

Not driven natively: the controls the acceptance lists (a checkpoint that
already remembers the child, an unchanged live creator, another parent,
constructor-reserved sequences, a rewind before the first mint).

**Landed 2026-11-30.** `start_counters_past_remembered_mints` still raises
every counter from the checkpoint baseline when that changes. A new counter
(a creator materialized again) now also starts past the mints
`RetainedMintRecipes` keeps of it, read from the typed
`SpawnOrigin::Dynamic` parent and sequence. Those are the recipes room
construction rebuilds the surviving child from. The seed runs before the
held-item set, and the retained recipes are written late in the tick
(`DurableHorizonSet::DomainMirror`). So it reads the previous tick's value,
which is what a restore brings back. A live or restored counter is never
raised from them. A temporary unit probe (not kept): a retained child
`creator/0`; a rebuilt creator's new counter started at 1, and an existing
counter set to 0 stayed 0. The app tests that cover thrown and carried
items, checkpoint restore, possession and sync-test rollback passed (67,
2026-12-01). The crossed-road acceptance below (possess, throw, release,
unload, rebuild, throw again) is not yet run.

## Delivery and limits

IR1–IR4 are completed receipts. Do not reintroduce per-frame ledger pose
writes, save-row simulation input, universal reconstructed extent or deep
clones of unchanged recipe records while completing the sequence follow-up.
The existing [REL4](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)
held-exit context remains its own boundary.

Reuse item, construction, residency and persistence owners. The current
follow-up needs an admitted sequence floor, not a universal prefab type, ECS
serializer or new collection library. A shared data-structure operation
requires the measured contract in [K1–K3](data-structure-kernels.md). The domain
still decides which state exists, who owns it and when it changes.

Do not use Bevy change flags as the sole evidence of restored state, let
cache presence decide existence, or widen persistence to every spawned
object. Preserve session-only match items, count-based bag semantics and
the distinct policies for actors, items and transient effects.
