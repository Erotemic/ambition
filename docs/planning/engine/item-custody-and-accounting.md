# Item custody and accounting

**2026-10-26 object extension:** Item occurrence and custody contracts are useful starting
points for persistent carried/placed objects, but weapon-specific `GroundItem` and held-item
combat are not by themselves the general prop ontology. Evaluate a solver-neutral object
identity and transfer contract before consolidating item crates or making Avian mandatory; see
[ADR 0038](../../adr/0038-persistent-objects-and-optional-physics.md) and [architecture
reassessment](architecture-reassessment-and-composable-multiplayer.md).
**State:** OPEN / NARROW. Physical custody, the instance/count boundary and
persistent occurrence behavior across residency and restore are built and
guarded. The atomic durable-horizon write is done (2026-11-21). This page owns A7
(separate item custody and accounting from lifecycle orchestration) in the
[frontier](actor-monolith-work-frontier.md).
Source rechecked at `c903d99e8c2e`, 2026-11-29. IR1–IR4, the A7 exchange rule and CW2's pressure/retirement
corrections are implemented. The held-exit and scoped succession work landed
as REL4 (2026-12-01 and 2026-12-04; see the table under Open work). The later [cross-room review](cross-room-travel-and-custody.md), at
`fd607443742c`, adds native carried-item membership and disposition for an
autonomous holder. These reviews read source and existing fixtures; they
ran no native simulation, replay or performance test.

## Scope

This page is the **pressed** half of items: a `GroundItem` taken with a
deliberate `Attack` press. That is `ambition_held_items`. The **touched** half
(a `WorldItem` you walk into) is `ambition_world_items`; see
`crates/ambition_world_items/MODULES.md`. Both are "items" and "pickups".
`ItemPickupSet` belongs to the pressed half only.
This page also owns the accounting boundary over stored quantities. A shop
exchange does not, by itself, transfer a held physical occurrence.

## Goal

Keep these concepts separate:

```text
item definition
    != physical item occurrence
    != fungible quantity
    != body inventory
    != participant entitlement/unlock
    != current custody/equipment
    != durable occurrence disposition
```

A body may hold or inventory an item without that fact becoming a
participant-wide entitlement. A participant may unlock a capability without a
particular physical manifestation being indestructible.

## Current shape

| Fact | Owner |
| --- | --- |
| `GroundItem`, `ItemCustody`, held specs, pickup/use/throw/physics/residency chain, `ItemPickupSet::CoreHeldItems` | `ambition_held_items` |
| `WorldItem` and the touched pickup | `ambition_world_items` |
| `ItemCatalog` (content-defined rows, `Item` = row index), `OwnedItems` (session `Resource`), `BodyInventory` (a body's own goods), `Inventory { bag, in_hand, hand_is_stored }`, `ItemCategory` | `ambition_items` |
| The three-variant `ItemPickupSet` `.chain()`, `restore_custody_to_checkpoint`, `minted_horizon` | kernel (`ambition_platformer2d_items/src/pickup/`) |
| The held-item registry | one table, `HELD_ITEMS` (`ambition_characters::brain::action_set`), read by `held_item_by_id` and `held_spec_by_id` |
| Durable whereabouts | `AuthoredOccurrences` and `OccurrenceWhereabouts` (`shared_tangle/src/lifecycle/continuity.rs`) |
| The starter roster | one insert, in `AmbitionContentPlugin` (`game/ambition_content/src/plugin.rs`) |

- **The hand is the record.** `item_in_hand` projects a body's `HeldItem` to
  a catalog `Item`. The menu reads the primary player's
  hand. `Inventory` answers count, has and is-equipped over the bag and the
  hand. There is no process-global "equipped" mirror.
- **`GroundItem` is sealed.** It is `#[non_exhaustive]` with two constructors,
  `at_rest` and `released`. This is a component-construction seal. It does not
  give `ambition_held_items` authority over the occurrence: callers such as
  `drop_held_weapon`, the Smash bomb and mine, and the match spawn still mint
  the identity, room scope, provenance and attempt state.
- **Custody durability is a field.** `InCustodyOf` carries a required
  `CustodyDurability { Restored, SessionOnly }`. Item pickup and custody
  restore write `Restored`. Riders, limbs and possessions write `SessionOnly`.
  The durable custody rows read the field.
- **Death drops.** A death drop that becomes an object carries
  `SimId::death_drop(parent, kind)`. Drops that grant a quantity stay
  anonymous, because `OwnedItems` is their durable record.
- **Unloaded rooms.** A `Placed { room, at }` row crosses the durable horizon.
  Construction reinstates the item in the room it lies in and suppresses it
  elsewhere (`outlook_for`). A runtime mint enters the ledger in the tick it
  appears (`AuthoredOccurrences::admit_mints`).
  `republish_placements` refuses an id whose row is not `InCustody` or
  `Placed`, and returns the refusals `#[must_use]`. Position is kept at integer
  pixels.
- **The portal gun is an ordinary held item** (`portal_gun`, 2026-11-11). It
  lies in a room as a `GroundItem` (an LDtk `PortalGunSpawn` lowers to one),
  takes the occurrence road like the axe, and is put down with
  `Shield + Attack`. The portal crate knows only `PortalGenerator`: the
  portal adapter (`game/ambition_content/src/portal/inventory_adapter.rs`)
  makes whatever holds the gun a generator, and the gun lying in the world
  one too, so its pair's portals stay open. Q45 (entitlement behavior is
  acceptable during engine development) still covers the starter bag.
- **Seat-keyed entitlement.** A placed mine (`game/ambition_demo_smash/src/mine.rs`)
  keys detonation to a seat (`PlacedMine { owner_seat }`) while the object is
  an ordinary `GroundItem`. An opponent can hold it while it remains the
  placer's to set off.
- **The shared bag across rooms that rewind alone (CW2).** A
  cell grant or cell use on the implemented ordinary path is a proposal
  (`ambition_platformer2d_items::committed_bag`). The bag decides it once
  its tick is confirmed, and spends an allocated cell in the body's room at
  that tick. See [causal-world-commit](causal-world-commit.md#cw2--one-native-shared-item-operation-uses-the-committed-road).
  The [pressure correction](causal-world-commit.md#cw2-follow-up--preserve-authority-under-pressure)
  is implemented by `aa041dd7`: typed admission selects the authority before
  submission, per-room credits bound proposals, and an allocation reserves
  its settlement row before debit. `0cd04db9` retains that obligation when
  the source or recipient room retires. Refusal does not fall through to an
  eager grant, spend or refund. These are the cell/narrative-grant receipts;
  they do not put every merchant or world-facing exchange on the committed
  road. Keep those wider authority questions at the causal-world owner.
- **Possession moves the driver, not the goods.** `OwnedItems` is session
  scope and the hand is body scope, so possession transfers nothing.

## Inventory overhaul (2026-12-08)

The decisions of the content-defined catalog, the stated hand and body goods.
Source: the commits named "Make items content-defined and say what a hand
holds" and "The intro's goblins draw their bombs from their pouches".

| Decision | Where | Why |
| --- | --- | --- |
| An item is a catalog row named by `id`; `Item` is its `u16` row index | `ambition_items::{Item, ItemCatalog}` | The grid no longer sizes the catalog. A game adds an item by adding a row. |
| A revision keeps each surviving id's index; a removed id's index is retired | `ItemCatalog::revised`, `publish_item_catalog` | A content reload keeps the live bag and hands valid without a remap. |
| The bag is counts by index, grown on the first grant; equality and the checksum ignore trailing zeros | `OwnedItems` | Cheap counts; one canonical value for peers. |
| The menu layout is presentation data | `data/inventory_grid.ron`, schema `inventory_grid` (`ambition_content_schemas`), `menu::model::ItemCells` | The engine does not know a grid. A game with no grid shows its equipment in catalog order. |
| A consumable's use and the development starting counts are authored per row | `ItemMeta::{use_effect, starting}` | No Rust names a catalog item. `ItemCategory::Reserved` and the empty slots are gone. |
| A hand states what it holds | `HeldItem { spec, source: HeldSource }`: `Occurrence`, `Stored`, `Own`, `Prop` | A release never infers ownership from a failed search. |
| One rule makes what a hand with no object lets go | `ambition_held_items::HandMaterials::settle` | A `Stored` hand spends exactly one bag quantity or the release is refused; `Own` equipment becomes an object with no store paying; a prop is never let go. The player's throw, the scene throw and the script `release` use it. |
| A stow pockets into the bag in the same change | `change_hand` grants; `pocket_objects` only ends the object | Two stows into the last free place cannot both be consumed: the second puts its object down. |
| A count is stored plus a carried object that is not one of them | `Inventory::{count, stored}`, `hand_is_stored` | Five stored bombs and a picked-up bomb read six; a bag-equipped bomb reads five. |
| A death drop is made only from the body's own equipment | `actor_hit` (`HeldSource::Own`) | A bag quantity or a prop in a dying hand is not duplicated as a world object. |
| A body's own goods are an optional component | `ambition_items::BodyInventory`; authored as the character's `goods`; resolved by `ambition_platformer2d_items::goods::stock_built_bodies` | An NPC's bomb is not the party's. Possession moves no goods. Session state: construction gives an authored body its goods again. |
| Scenes move items through native operations | `actor.give/draw/stow/hand_over/throw/throw_at`, `actor.holds/holds_item/carries` (`body/direction/items.rs`) | Each command names its accounting event. A draw makes the object directly in custody (identity under the body, `SpawnOrigin::Dynamic`, room, session, canonical extent), with no world placement. |
| A draw and a throw share one clock with their row | `ItemGesture`, `DRAW` / `THROW` timing, rows `item_draw` / `item_throw` | The grip and the release are at the row's beat; the renderer's goblin `item_draw` puts the grip at `ITEM_DRAW_GRIP_AT`. |
| A scene names the exact object it follows | cutscene `RoleCast::{FirstOf, HeldBy}` | The intro asks about the brute's bound bomb only; a role is never bound to another body or object after. |
| `actor.hold` is removed | — | It made spec-only hands with no stated source; `actor.give` + `actor.draw` replace it. |

Remaining limitations:

- Held forms (`HeldItemSpec`) are still the Rust registry `HELD_ITEMS`. An item
  whose catalog row names no registry spec cannot be held (the shipped keys).
  Moving held forms into the catalog is open; restore roads read them by id.
- A body's goods are not saved and are not dropped at death. An NPC's goods
  come back with its construction.
- The bag's throw spend is eager in the thrower's room (with its
  `BagSpendsSinceCheckpoint` row), as before; it is not on the committed-bag road.
- The gesture timing is one table for every character; a sheet whose
  `item_draw` row has another length keeps the same beat in seconds.

## Writer census (A7)

```bash
python3 scripts/measure/measure_state_writers.py --domain item --sites
```

Every number is a lower bound. A text scan cannot see a rollback codec, a
`serde` restore, or a helper that takes `&mut T`. To enumerate one family
reliably, seal the type and let `rustc` list the callers.

The finding: the monolith's checkpoint-baseline family has no writer outside its
own crate. `OwnedItems` is written from four crates, and most of its sites are
outside `ambition_items`. The separation A7 needs is between the crate that
defines inventory and the crates that schedule writes to it, not between session
and item. Custody is already where A7 wants it: nearly all writes are in
`ambition_held_items`.

Do not build a generic item-request bus to reduce the minting count to one.
Centralize occurrence minting only where it centralizes a real invariant
(identity, custody, provenance, rollback ownership).

### Occurrence creators and why each owns its mint (read 2026-11-21)

Found by every production `SpawnOrigin::Dynamic` site and every runtime
`GroundItem` or pickup spawn outside construction. The restore roads
(`minted_horizon.rs`, `publication/src/stage.rs`) rebuild from a
`MintedItemDescription`; they create nothing.

| Creator | Site | Identity | Provenance | Why it owns the mint |
|---|---|---|---|---|
| Authored placements | construction and publication (`AuthoredOccurrences`) | authored | `Authored` / `ProviderStaged` | the room's record is what rebuilds it |
| Death drops (coin, heart, ability pickup, weapon parcel) | `ambition_platformer2d_items::loot::spawn_death_drop`, the one road all four drop sites call | anonymous, except the weapon (`SimId::death_drop`, derived from its parent) | `Dynamic { parent, sequence }` | a quantity drop is settled by `OwnedItems`; a weapon becomes a carried object, and every durable road that gives it back is keyed by `SimId` |
| A thrown inventory item | `ambition_held_items::throw_held_item_system` | `SimId::spawned(thrower, counter)` | `Dynamic` | throwing turns a quantity into an instance, and an instance owes an identity; the edge of the open `ItemCustody` inventory leg |
| A regrown authored item | `ambition_platformer2d_items::regrowth`, through `loot::grow_ground_item` | a child of the authored source and its growth sequence | `Dynamic` | the growth rule selects the source's physical recipe and creates a new occurrence; its canonical extent can differ from an inventory throw |
| Match item spawns | `ambition_platformer2d_items::match_spawn::spawn_match_items` | `SimId::match_spawn(match ordinal, ordinal)` | none | the match's rules own the table; the identity is derived from terms two peers agree on, with no counter |
| Sanic's scattered rings | `ambition_demo_sanic::scatter_rings_on_hit` | one `SimId` per ring | `Dynamic { parent: the player }` | the game's ring-loss rule: a quantity it turns into instances it can take back |
| A summoned minion | `ambition_platformer2d_construction::summoned_minion_request` | spawned | `Dynamic` | an actor, not an item: construction owns it |

Reward policy only consumes outcomes: `collect_ecs_pickups` reads a pickup's
origin to record its `GrantSource` (`Mint { parent }` or `Authored`), and a
chest is an interactable whose opening grants what its encounter's outcome
names. Neither spawns an item occurrence.

One asymmetry: match items carry an identity and no `SpawnOrigin`, so a
provenance-keyed reader cannot see them. That is stated at the site as
session-only (2026-11-21): they end with the match's session, and no
checkpoint saves a match. Items are off in Smash by Jon's call.

The original census did not establish recipe sufficiency. [IR1 is now
complete](item-recipes-and-live-continuity.md#ir1-done-2026-11-24): a retained
mint description carries the creator's canonical extent, and the regrown
coconut witness crosses both room and held-item reconstruction. A rebuild
deliberately rests; flight and hanging state remain separate policy. Preserve
the recipe at its existing creator rather than centralizing unrelated mints.

## Invariants

- One live physical occurrence has one authoritative custody/disposition.
- Custody transfers are explicit and atomic at the item/body domain boundary.
- Room unload does not silently delete a persistent occurrence.
- Body despawn follows an explicit drop, transfer or retention policy.
- Pickup may merge into fungible accounting only when identity and provenance
  no longer matter.
- Drop or rematerialization mints or restores an occurrence by item policy, not
  by fabricating an unrelated replacement (entitlement items excepted, Q45).
- Save/load persists only relationships the durable road can reconstruct.
- Rollback reproduces live custody without becoming the durable save format.
- Participant entitlement and physical custody are not inferred from each other
  in the simulation. `MenuAction::Equip` grants custody from the roster; that is
  accepted for the demo inventory under Q45.
- An object the attempt reclaims (`SpawnedThisAttempt`) is not durable. An
  object made durable stops carrying `SpawnedThisAttempt`.

## Lifetime matrix (2026-10-22)

Each item lifetime, its owner and its phase. Paths: `AM` is
`crates/ambition_platformer2d_actor/src`, `HI` is
`crates/ambition_held_items/src/lib.rs`, `ST` is
`crates/ambition_platformer2d_shared_tangle/src`, `RT` is
`crates/ambition_platformer2d_runtime/src`. Durable families: **H** is
`set_durable_horizon` (occurrences and custody, `AM/session/durable_horizon.rs`,
`DurableHorizonSet::SessionMirror`), **M** is `set_minted_items`
(`AM/items/pickup/minted_horizon.rs`, `DomainMirror`), **I** is the inventory
(`AM/items/persist.rs`, `DomainMirror`).

| Lifetime | Owner | Phase | State written | Durable |
| --- | --- | --- | --- | --- |
| Authored room baseline | `construct_authored_ground_item` (`AM/construction/mod.rs`), planned by the room feature plan (`AM/features/ecs/spawn/mod.rs`) | Plan in `Update` (room-transition load); built at the commit, `RoomTransitionSet::Apply` | `GroundItem`, `SettledItem`, `ItemCustody::InWorld`; no occurrence row until first carried | H, once moved |
| Runtime mints | Producers: `throw_held_item_system` (`HI`), `drop_held_weapon` (`AM/features/ecs/damage_drops.rs`); admission `record_placed_ground_items` (`HI`); baseline `capture_minted_item_baseline` | `HeldItemStep::Throw`; `ResidencyStep::Record`; `CheckpointCapture` | `AuthoredOccurrences` (mint flag), `MintedItemBaseline`, `BagSpendsSinceCheckpoint` | M, and H's mint flag |
| Inventory | `OwnedItems` (`ambition_items`); capture, checkpoint restore and mirror in `minted_horizon.rs` and `persist.rs` | `CheckpointCapture`, `CheckpointDomainApply`, `DomainMirror`, `DurableRestoreSet::Domains` | `OwnedItems`, `OwnedItemsBaseline`, the primary `BodyWallet` | I |
| Equipment | Sim: `pickup_held_item_system` / `equip_held_spec`, `return_released_items` (`HI`). Menu and script: a stamped `ItemEquipRequested` / `ItemStowRequested` (`apply_menu_action`, `game/ambition_app/src/menu/effects.rs`), applied in the sim by `apply_hand_requests` → `change_hand` (`HI`) | Pickup and Release steps; the hand's requests on the tick they are stamped for | `HeldItem`, `ItemCustody::Held`, `InCustodyOf{Restored}` | H custody rows, for a hand backed by a ground item |
| Stock loss | `spend_fighter_stocks` (`crates/ambition_combat/src/stocks.rs`); elimination despawn in Smash | `FighterStocksSpent` | Stocks, health, markers; no item or bag state | none |
| Same-room replay | `apply_committed_checkpoint_restore` (`AM/session/checkpoint.rs`): `restore_owned_items_to_checkpoint`, then `restore_custody_to_checkpoint`; `retract_mints_of_retracted_boss_defeats`; `retire_the_previous_attempt` | `CheckpointRestore`, `CheckpointDomainApply`, `ContentRoomReplayResetSet` / `ReplayContent`, `RoomReset` | `OwnedItems`, wallet, `ItemCustody`, `HeldItem`, `AuthoredOccurrences`, grants and spends | H, M, I at the next mirror |
| Room exit | The commit's resident sweep (`RT/room_transition/commit.rs`); ledger producers in `HI` and `ST/lifecycle/continuity.rs`; `record_bodies_away_from_home` | `RoomTransitionSet::Apply`; residency steps | Residents despawned; carried items cross with their holder; Placed/InCustody rows | reads M at a door crossing |
| New session / durable restore | Fresh: `start_the_item_domain_fresh`, `begin_fresh_run` (`AM/session/reset/mod.rs`). Load: `adopt_occurrence_checkpoint_from_save`, `restore_inventory_from_save`, `complete_durable_restore` | `CheckpointDomainApply`; `DurableRestoreSet` Lifecycle → Domains → Complete | All baselines, `AuthoredOccurrences`, `SaveRestored`; a fresh run replaces the save | reads H, M, I; a fresh run clears them |

Gaps the matrix shows:

- **The save write is two setters in two sets (was three, 2026-11-21).** I is
  written in `DomainMirror`; H and M together in `SessionMirror`, by one call
  that keeps a minted row only beside its occurrence row (the atomic durable
  horizon row below).
- **Match items have no road back.** `spawn_match_items`
  (`AM/items/match_spawn.rs`) gives an item a `SimId` but no `SpawnOrigin`,
  so the minted baseline and mint admission do not see it.
- **Stock loss has an item owner (2026-11-17).** An item whose holder no
  longer exists is put back into the world by `return_released_items` where
  its body was stored when it was taken, under gravity. A death that mints
  its body's weapon (`drops_held_item`) mints nothing for a body that carries
  an object, so the object is never doubled.
- **Equipment has one road (re-read 2026-11-21).** The menu's Equip and a
  script's `equip` are stamped requests the sim applies through
  `change_hand`, so a rewind replays them. A hand holding a bag item has no
  occurrence and is session-only by statement: the bag is saved and the hand
  is equipped again from the grid (`ambition_platformer2d_items::persist`).
- **A door crossing reads M from the save**, not from `MintedItemBaseline`,
  so re-entering a room that holds an unattended mint depends on the save
  mirror (confirmed by the `f41218979625` source review; no new runtime run).
  [IR2](item-recipes-and-live-continuity.md#ir2--read-native-item-continuity)
  moves this reader and dormant-drop retraction to the native recipe owner.
- **Durable restore has two roads**: the in-sim `DurableRestoreSet` chain and
  the candidate road (`CandidateDurableHorizon`), which leaves out
  `OwnedItemsBaseline` deliberately.

## Open work

| Item | Work | Acceptance |
| --- | --- | --- |
| Atomic durable horizon | **Done 2026-11-21.** `set_minted_items` is gone. `set_durable_horizon(occurrences, custody, minted)` writes all three and keeps a minted row only when its occurrence is among the rows. The item domain still owns what a minted row means (`MintedItemRows`, a system parameter in `minted_horizon.rs`); the session's `persist_occurrence_horizon_to_save` asks it for the rows and writes them in the same call, behind the same change key. Witness: `no_minted_row_names_an_occurrence_the_save_does_not_hold` (persistence) | One write; the guard becomes a property of the writer, not only a fixture test |
| Sufficient mint recipe | **Done IR1 (2026-11-24):** the selected extent is retained and both reconstruction roads consume it; the [end-to-end receipt](item-recipes-and-live-continuity.md#ir1-done-2026-11-24) covers room retirement and banked-hand reconstruction | A non-default-size occurrence preserves identity and canonical geometry; rebuilding at rest is deliberate |
| Native recipe and continuity authority | **Done IR2/IR3 (2026-11-24):** typed recipes read while entities are dormant; live pose kept in the body; captured at checkpoint commit, operation admission and room retirement ([IR3 done](item-recipes-and-live-continuity.md#ir3-done-2026-11-24)) | One moving item does not decode dormant recipes or rebuild their save rows each tick; checkpoint, exit and rewind retain their selected cuts |
| Held exit context | **Done REL4 (2026-12-01):** the stored body is the one fallback, written at acquisition, at each accepted arrival (`arrive_carried_items`) and at a checkpoint rebuild (the holder's place, not zero); an orphan's release is admitted against its own room (`prepare_orphan_release`) and retried while refused | A missing held mint does not later release at zero; crossing does not reinterpret source coordinates in the destination |
| Scoped custodian handoff | **Done REL4 (2026-12-01, 2026-12-04):** a `CustodyHandoff` keeps the exact holder and otherwise strips only the one same-id body in the room it published into; checkpoint rows name the custodian as a `LiveBodyId` resolved within the restore's spared and rebuilt rooms. Stated limit: a restore that spares nothing while one room is live twice neither reinstates nor guesses | One publication cannot strip a same-ID, same-spec holder in another live room; legitimate replacement still works |
| Durable output selection | **Done IR4 (2026-11-24):** preserve prompt semantic writes and coalesce pose-only writes with a finite persistence interval | Continuous movement does not trigger full-file output each frame; confirmation, save ownership and checkpoint policy stay intact |
| Shop/native exchange | **Done A7 exchange (`cd82a041`, 2026-11-24):** one pure calculation serves offer checks and accepted exchanges over the selected bag and wallet | Subject-bound preview and acceptance share eligibility; exact payout and refusal leave no partial changes |
| `durably_held` width | **Decided 2026-11-21: it stays the component.** It matches `ItemCustody`, so it holds items lying on the ground too. An `InCustody` row for such an item only reaches the file while the ledger says `InCustody`, and the item domain can rebuild both variants, so the width costs nothing a load cannot answer. Narrowing it to `Held` drops rows, the direction that loses an item | Decided explicitly; dropping a save row is the dangerous direction |
| Lifetime matrix | **Done 2026-10-22**, above | Each row names its owner and phase |
| Orphaned holder | **Done 2026-11-17**: the item comes back where it was taken (`return_released_items`); a carrying body's death mints no weapon copy (`FeatureHitWriters::carries_an_object`). Witness: `an_item_whose_holder_is_gone_comes_back_where_it_was_taken` | An item outlives its holder in exactly one stated way |
| Match items | **Done 2026-11-21: stated session-only** at `spawn_match_items`. The item is spawned into the match's session and ends with it, and no checkpoint saves a match, so it has identity and no `SpawnOrigin` | A match item is either minted (described) or stated session-only |
| Menu equip | **Done (re-read 2026-11-21).** The menu writes a stamped `ItemEquipRequested`; `apply_hand_requests` applies it in the sim through `change_hand`, the road a script's `equip` takes. A bag-backed hand is stated session-only in `ambition_platformer2d_items::persist` | One equip road, or the menu's stated as session-only |
| Item carve boundary | See below | The proofs below |
| Agent surface | **Built 2026-11-21, over a save file:** `cargo run -p ambition_app_tools --bin item_report -- [--save PATH] where ID \| list [--room R] [--body B] \| audit \| explain ID`. It reports an occurrence's disposition, the body holding it, a mint's provenance and definition, and the bag's counts; `audit` names the rows a load cannot honour (custody without its row or held while placed, a mint with no minted row, a duplicate row) and exits 1. An authored item's definition is its room's record, which the report names rather than reads. A live-world view is not built | Reports definition, stack identity, occurrence, custody owner, provenance and disposition |

### Autonomous travel with a held occurrence

[XR1/XR3](cross-room-travel-and-custody.md) refine A7 at the actual transfer
cut. `ItemCustody::Held` is the physical relation. `InCustodyOf` is a
derived exemption from room retirement and is absent when the holder is
an ordinary RoomResident. CrossingCohort currently reads only that marker
plus native ride/limb edges, so it can omit the item an NPC actually holds.

The item owner must contribute the native carry edge, admitted destination
disposition and source suppression. Moving only the root leaves the item
in the source sweep; moving only the item's stamp can let source
construction author it again. Keep native membership, occurrence custody
and the later release consistent. A live suppression fact must not promise
a durable holder reconstruction that the selected road cannot perform.

Use [REL4](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)
for the destination fallback and its material basis. Keep that retained
exit context separate from a second per-tick hand-pose mirror. The current
same-room fixture in which the holder and item retire together remains
valid; globally making NPC-held items nonresident is not the correction.

Dormant departure first requires the complete group. The existing errand
`len() == 1` guard can miss a held item. Refuse unsupported reconstruction
with a result for the accepted travel owner before booking or retiring
the body. Keep the completed empty-hand dormant dog path. A terminal
scene exit has its own explicit goods disposition.

Landed 2026-12-04 for the dormant road: a lone holder puts what it holds
down at its arrival in the room nobody holds, when the ledger can remember
each item there, and is refused otherwise
([XR3](cross-room-travel-and-custody.md#xr3--settle-dormant-departure-before-retirement)).

**Acceptance:** native pickup in A, directed departure to live B, A's
retirement and re-entry, then native release in B retain one occurrence
and one owner. The dormant full-hand control either reconstructs the
supported whole result or leaves the source intact with a refusal. Compose
the live case with [XR4's hosted history cut](cross-room-travel-and-custody.md#xr4--publish-the-room-history-cut);
the existing whole-world sync receipts remain done.

### Held state must retain the next legal exit

**Planned, source `00bf92c22142`:**
[REL4](relationship-endpoints-and-transitions.md#rel4--retain-exit-context-and-authorize-endpoint-succession)
adds a continuation obligation beside the completed orphan and IR1 receipts.
Missing held-mint reconstruction uses a zero body position because hand pose
supplies the current view. Orphan release later uses that stored position.
A crossing likewise changes the carried item's room without changing that
fallback. Preserve same-room return-where-taken behavior, retain checkpoint
exit context, and prepare an explicit destination fallback at accepted
cross-room transfer. This is not another per-frame pose projection.

The same packet qualifies publication handoffs and checkpoint custodian
resolution by their admitted population. Bare authored ID lookup across all
live rooms can select a same-definition twin. A retained old `Entity` alone
cannot follow reconstruction either; native succession must authorize the
new endpoint. Keep handoffs publication-owned and discard only the refused
publication's effects. Spec equality is not evidence of occurrence identity.

### A7 exchange — one rule for an offer and its accepted exchange

**Done by `cd82a041`, 2026-11-24; source rechecked 2026-11-29.**
`ambition_items::transaction::InventoryExchange` owns the calculation used
by native and procedural exchanges, shop acceptance and the merchant offer.
The migration removed three disagreements: a full stack could pass the
offer, a held-only item could appear sellable, and an overflowing sale could
remove the item for a partial payout. The receipt below records the guards.

`inventory.holds` is a valid general possession question. It includes
physical hands and can see another driven body's held item. Do not change
its meaning to make it a sale check. A physical-object sale would need an
explicit custody exchange; that is not what today's bag sale does.

#### Shared calculation, separate acceptance cuts

Buy and sell lower into `InventoryExchange` terms through
`ShopTransactionRequested::exchange`. Catalog spelling resolves at its
adapter: `item_by_dialog_id` for dialogue, `item_by_id` for portable calls.
Typed `can_buy` and `can_sell` bindings carry the item and price without a
query-string encoding or offer registry. One private calculation serves:

- `check(catalog, bag, wallet)` reads current state and returns the existing
  `ExchangeRefusal` or success. It publishes no change.
- `apply(catalog, bag, wallet)` runs the same calculation against its current
  borrowed inputs, then immediately installs the result and returns
  `ExchangeApplied`.

The calculation retains the small fixed-bag copy. The preview does
not return a later commit token or reserve currency. Acceptance always
evaluates current state again. The payer is bound through
[O6a](authored-gameplay-logic-and-orchestration.md#o6a--bind-the-merchants-question-and-action-to-the-same-subject);
a correct exchange against the wrong wallet still gives the wrong offer.

Preserve the exchange order: validate and total repeated terms; require
payment before receipt; remove item costs before grants; require every grant
to fit. Do not net terms first. One owned item cannot fund a cost of two just
because the same operation grants two back. Five coins cannot fund a payment
of ten just because ten will later be received.

Keep `ItemChange { removed: u32, added: u32 }`. Catalog stack limits are `u32`
and have no unlimited sentinel. A signed `i32` quantity delta would narrow
that domain. Merchant supply is currently unlimited because neither road
has a merchant-stock leg; this packet adds no stock system.

#### State the policy changes

The completed migration follows the exchange law in these cases:

| Case | Selected policy |
| --- | --- |
| Payout overflows the wallet | Refuse the whole sale; no partial credit |
| Free grant to a body whose wallet is in debt | No positive coin cost means no funds requirement |
| Negative price | Refuse at the shared price boundary; remove the native sale's implicit clamp to zero |
| Reserved/placeholder catalog slot | Refuse through the existing `is_real` rule |
| Multiple reasons to refuse | Use the exchange owner's deterministic refusal order; do not keep a second shop order |

Both Yarn commands reject negative authored prices. The native signed-price
path also refuses them before producing unsigned exchange terms. Keep
whole-coin wallet semantics, including supported debt; this is not an actor
resource meter.

#### Keep history ownership with the caller

`platformer2d_items::narrative::apply_shop_transactions` records
`BagChangeRetention::NarrativeFacts`. The world-facing
`platformer2d_items::inventory::apply` records `RoomOwners` and has different
scope requirements. Share the pure exchange and actual change receipt, not
the complete world-facing wrapper. Each adapter keeps its provenance,
retention, application timing and row grouping.

The [CW2 cell road](causal-world-commit.md) has its own confirmed authority
and completed pressure handling. A7's pure rule does not, by itself, make
merchant or procedural exchanges causally isolated across independent room
histories. A future committed merchant operation uses this same rule inside
its selected authority boundary.

Preserve refusal before either owner changes, current-state re-evaluation
at acceptance and each adapter's history retention. The shared arithmetic
does not require one world-facing wrapper, offer registry or economy
framework.

#### A7 exchange landed (2026-11-24)

- **One calculation.** `InventoryExchange::check` and `apply` share one
  private `calculate` (validate and total; payment before receipt; costs
  before grants; every grant fits; never netted). `check` publishes nothing
  and reserves nothing.
- **The shop lowers to it.** `ShopTransactionRequested::exchange` (buy: pay
  the price, receive one; sell: give one, receive the price) feeds `check`
  and `apply`, which return `Result<ExchangeApplied, ExchangeRefusal>`. The
  separate `shop::{buy,sell}` arithmetic and `ShopTx` are gone. The policy
  changes above hold: a payout past the wallet refuses the whole sale, a
  negative price is refused (`invalid_quantity`), a full stack refuses the
  purchase (`stack_full`).
- **History stays with the caller.** `apply_shop_transactions` records its
  `NarrativeFacts` rows and room log from the receipt's `ItemChange`s, not
  from a before/after count.
- **The offer asks the same exchange of the same payer.** The typed shop
  binding is two Yarn functions, `can_buy("id", price)` and
  `can_sell("id", price)`, over `narrative::shop_offer(world, payer, ..)`,
  with the payer from `shop_payer` (O6a). The merchant nodes in `kernel.yarn`
  and `pirate_port.yarn` use them in place of `can_afford(price)` and
  `condition("inventory.holds", ..)`; those general questions are unchanged
  for their other callers. `dialogue_lint` reads the new guards and also
  checks the guard's item against the deal's.

Witnesses: `shop::tests::the_offer_and_the_deal_are_one_exchange` (full
stack, exact payout, negative price, a change between preview and deal
that the deal re-evaluates) and the two-seat merchant witness
`a_merchant_deals_with_the_seat_whose_conversation_it_is`, extended with
the offer asked of each payer. A body holding an item the bag does not
store cannot sell it: `shop_offer` reads the bag the sale consumes.

### Item carve boundary

Startup checkpoint restore belongs to session, not to
`ItemPickupSimulationPlugin` (A1b). A checkpoint-only composition resumes
without the item domain
(`a_checkpoint_only_composition_resumes_without_the_item_domain`). Do not move
it back with items, and do not move the room/session slot into
`shared_tangle`. `restore_custody_to_checkpoint` stays a kernel system that
reads the item crate's components: it is checkpoint policy, not item policy.

A later item carve identifies pickup verbs, held-item custody, equipment
capability and minted accounting separately. One generic item service that
receives all world, control and session context would make the crate smaller
without reducing what a change must know.

Prove: item-absent checkpoint restore, two-body interaction, duplicate pickup
suppression, failed construction and consumption, durable occurrence restore,
and rollback. A source guard that forbids an import is supplemental.

## Open design questions

- When do stack merge and split preserve provenance?
- What is the policy for unique-item destruction, recovery and reset?
- What is authoritative or predicted for item custody in online multiplayer?
- "Unique" names two properties. `ItemCategory::is_unique()` is a stacking
  property (all non-consumables clamp at 1). An entitlement's uniqueness is a
  lifecycle property (acquired once, never revoked). Do not classify items in
  terms of the one word.
- Q141 is ruled: durability is per-item and authored, and a runtime-spawned
  item may be durable when authored so.

## Relationship to session and possession

Possession does not make a physical item participant-owned. If a possessed body
carries an item through a room transition, the item travels because its custody
policy says so. A generic live relationship component is not written to the
durable save because another domain uses the same vocabulary. Persist it only
when the durable road can restore the relation.

## Checkpoint and construction boundary

Items own occurrence, custody, entitlement and minted-history semantics. Session
owns the save/replay boundary at which those domains restore or persist. Session
does not copy item fields itself. An owner installer registers known lifetime
work against published phases, without a universal callback service.

Atomic custody transfer means the accepted transition is indivisible to its
consumers. It does not make the raw-Commands construction interface undoable.
Failed construction and consumption have an explicit order and regression. Do
not grant or spend an occurrence because a construction request was made.

## Procedural callers and residency handoff

Modules request acquisition, transfer, cost or custody through the owning
transaction. No extension-owned inventory mirror exists. A submitted request is
not a receipt of acquisition. A paid action uses the owning compound
admission/reservation rule.

[Open-world residency](open-world-runtime-and-residency.md) requires exactly one
writer while a live occurrence becomes dormant or live again. A durable item
reference does not force a body to stay resident. A candidate reconstruction
attempt is not a new persistent identity. FI5/FI9 in
[acceptance](fast-iteration-acceptance.md) exercise refused and accepted
transfer and replay between submission and acknowledgement.

### Native object consumption and exchange

**Implemented; source rechecked 2026-11-29.**
[`ambition_breakables::consumption`](../../../crates/ambition_breakables/src/consumption.rs)
already joins one admitted object transition to the native inventory rule.
`consume_contact` admits current movement output in the caller's room and
session. `consume_self` admits the behavior's own destructible and an exact
local body. Both reach the same `commit` operation.

The owner prepares the object transition and checks its history and effect
services before applying the exchange. The inventory owner computes a full
result before writing the bag or wallet. A successful exchange is followed
by the already checked object change and, for a persistent authored object,
the spent-occurrence row. A refused exchange leaves the object available.
The runtime adapter publishes its terminal result after this operation;
the existing action owner handles correlated request retries.

Keep this composition. Item amounts and wallet policy belong to
`InventoryExchange`; object eligibility and spent state belong to the
breakable owner; each adapter retains its history and reply rules. Sharing
the pure rule does not require a central service with every room, custody,
session and interaction dependency.

The existing [loaded contact fixtures](../../../game/ambition_app/tests/scripted_contact_consumption.rs)
cover insufficient funds, competing claimants, a repeated correlated
request, one committed reward, collision withdrawal, replay and saved spent
state. A second customer purchases from an autonomous body's head contact.
The authored-price edit fixture reloads the script, then admits the cheaper
exchange without rebuilding the host. The [inventory fixtures](../../../game/ambition_app/tests/scripted_inventory_exchanges.rs)
also cover native/scripted exchange, refusal and the real checkpoint restore.
These fixtures were read, not rerun, in this review.

Those receipts do not close held-exit context, every independently rewound
merchant operation, or the [dormant world-event clock](open-world-runtime-and-residency.md).
Review each remaining boundary at its owner before adding another transaction
layer around this completed path.

## Forbidden regressions

- No second held-item registry.
  `every_catalog_item_with_a_held_form_resolves_in_the_one_registry` enumerates
  the population from the shipped catalog's items.
- No item enumeration in Rust: production code names an item by its catalog
  id, and a menu layout is presentation data.
- No mint from a hand whose `HeldSource` does not authorize it.
- No struct-literal `GroundItem` outside `ambition_held_items`.
- No process-global "equipped" mirror.
- A restore that displaces an item keeps the spec it displaced; it does not
  re-derive the spec from an id.
- An authored field that reaches a runtime representation must have a
  consumer, or be deleted. A comment that promises a consumer is worse than an
  unread field.
- A negative claim ("nothing authors this") needs an untruncated scan of every
  spelling (struct literal and assignment).
