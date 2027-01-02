# Runtime equipment and character composition

**State:** OPEN design. Separate headwear art and shared wardrobes are built: see
[rigged sprites](../../systems/rigged-sprites.md#shared-wardrobes). Independent equipment art, and
people who are composed while the game runs, are not built. No queue selects this page now.
Background: [related work](../../related-work/modular-character-rendering-and-equipment.md).

## Goal and limits

A dwarf can put on a helmet, pick up an axe, use it, exchange it for a spear,
and remove the helmet. Another body with compatible anatomy can use the same
item design. The characters retain their distinct proportions, faces, posture,
motion and clothing. Scout, an enemy and an NPC use the same equipment path.
Changing a texture cannot change a hit, a move clock or an item's custody.

Support three kinds of visual composition:

- **Attach:** an item, hat, lantern or backpack follows a named frame.
- **Cover:** a breastplate, visor or pauldron covers part of the body.
- **Replace:** a sleeve, boot or glove supplies the artwork for a moving
  anatomical region. The region retains its identity and motion.

A garment can use all three. A robe can have its own moving hem. A helmet
can require a shorter hair shape rather than just hide a hair layer. A body
can have permanent clothing, natural armor, horns, a built-in weapon or a
costume that cannot be removed. Do not require an inventory for fixed art.

The same authored anatomy, equipment identities, contact roles and appearance
rules must support ordinary 2D sprites and the optional 2.5D presentation.
Do not require identical low-level realization formats. Preserve intentional
cartoon silhouettes and explicit asymmetry. A projection of a geometrically
accurate model is not necessarily correct cartoon art.

**Non-goals for the first delivery:** a new inventory or combat system; arbitrary
items on arbitrary bodies; arbitrary concurrent hand occupancy; runtime Python
or SVG rendering; a general cloth solver; a required 3D mesh for every asset;
a complete wardrobe UI; or a cast-wide conversion before a pilot proves the
contract. Do not change simulation dimensions, collision planes, move rules or
physical scale to repair a picture. Do not replace the distinctive standalone
cyclops, troll or other authored rigs with a generic humanoid for convenience.

## Owners and the existing boundary

| Concern | Existing authority and source | Equipment work |
| --- | --- | --- |
| Held item, transfer, physical occurrence | [`HeldItem`](../../../crates/ambition_combat/src/held_items.rs), [`ambition_held_items`](../../../crates/ambition_held_items/src/lib.rs), [item custody](item-custody-and-accounting.md) | Read the admitted hand and item; keep the existing pickup, drop, throw and restore paths. |
| Worn state, modifiers, grants, hit consumption | [`EquipmentRow`, `WornEquipment`](../../../crates/ambition_characters/src/equipment.rs), [ability loadout](../game/ability-loadout.md) | Resolve appearance from actual worn rows; do not add an appearance-owned equipped set. |
| Action admission and prepared repertoire | [Prepared facets](capability-linking-and-prepared-facets.md), [body actions](../../systems/body-action-execution.md) | Resolve the semantic action and its permitted equipment before presentation. |
| Semantic pose, named row and clock | [Runtime rigged animation](runtime-rigged-sprite-animation.md), [`rigged.rs`](../../../crates/ambition_sprite_sheet/src/character/rigged.rs) | Use the current semantic-row binding and sample path. Select compatible visual motion without adding another action clock. |
| Attachment points and accepted material | [Points that meet](../../systems/body-relations.md#points-that-meet), [directional anatomy](directional-anatomy-and-chirality.md) | Extend the existing point/frame contract. Keep anatomical identity, view and physical reflection separate. |
| Presentation facts | [`HeldItemView`, `HostileWieldedItemsView`, `ItemHolder`](../../../crates/ambition_sim_view/src/facts.rs) | Project the admitted worn/held identity and any required contact roles to the reader. Do not make the renderer query or mutate inventory. |
| Held art | [`HeldItemArtEntry`](../../../crates/ambition_platformer2d_shared_tangle/src/held_item_art.rs), [provider art data](../../../game/ambition_content/assets/data/held_item_art.ron), [`posed_hand.rs`](../../../crates/ambition_render/src/rendering/posed_hand.rs) | Extend the existing provider/renderer binding. Generalize the grip frame only where the current normalized image-x grip is insufficient. |
| Part identity, drawing and composition | [Rigged sprites](../../systems/rigged-sprites.md), [`PartSetDraws`](../../../crates/ambition_render/src/rendering/actors/rigged/part_set.rs) | Add resolved attachments to the same appearance; preserve readers, ordering, effects and retirement. |
| Authoring, publication, quality | [Sprite publication](../../tools/sprite-publication.md#characters-that-draw-from-parts), [sprite tool rules](../../tools/generated-visual-tools.md#authoring-families-and-renderer-rules), [asset preparation](asset-preparation-and-residency.md) | Prepare fit variants and shared pages. Retain swappable part boundaries. |
| 2D and optional 2.5D | [Presentation order and 2.5D](presentation-order-and-25d-rendering.md) | Add equipment to the shared sampled appearance, not a new scene-order or view authority. |

Facts that constrain a first delivery:

- `WornEquipment::equip` replaces an exclusive row in place, and armor can become a lesser row.
  Appearance follows the result. It does not sort the worn set.
- `ability_in_effect` reads a row for which `changes_nothing()` is true as a possible intrinsic
  action. So that predicate does not tell if a cosmetic helmet is worn. Do not give a cosmetic item
  a dummy modifier.
- `MoveBrandishedItem` remembers the item that a move displaced. A drawn item must not stay after
  a cancel.
- `HeldItemArtEntry` has one definition of each grip and size. Do not copy it to a character. Old
  art keeps the 24-degree rest convention of `posed_hand.rs`.
- A part or page index in `RiggedSpriteAsset` is local. Bind by name to a prepared generation.

## Composition contract

### Separate identities

Use the following distinct concepts. These names describe roles, not required
new Rust types or file formats.

| Concept | Stable meaning |
| --- | --- |
| Equipment identity | The admitted item spec, worn row, or fixed costume element. May refer to a physical occurrence through its existing owner. |
| Anatomical identity | Right hand, left hand, chest, scalp, right shin, tail, etc. Does not change on a turn. |
| Motion track | A named animated transform or deformation channel in the admitted rig. Several art draws can follow it. |
| Contact role | Primary grip, support grip, shield hand, boot sole, seat or other role bound to an anatomical point by the action/relationship owner. |
| Socket | A named point and local basis on a part or item. It can have a view-dependent projected realization. |
| Render attachment | A replaceable or added art contribution with a track binding, local transform, coverage and ordering rule. |
| Fit contract | Required anatomy, sockets, dimensions, allowed deformation and motion range. |
| Pose family | Motion with the same intent, contact roles and clock meaning. Item identity is not itself a pose family. |
| Prepared realization | Validated bindings, art references and any needed corrections for a fit/profile/view. Page and part indices are local to the realization. |

A gameplay slot can supply several render attachments. A weapon may use two
hand sockets but still be one item and one custody relation. A hand can be
visible with no equipment. A worn row can modify abilities without any
art. A color variant can change art without changing the mechanical item.

The simulation knows the equipment and the action, and not a texture. Preparation resolves names to
indices one time. Presentation resolves contact, coverage and order at the same cut as the pose. No
drawn pose feeds damage, custody or collision, and none of this enters a rollback snapshot. A
missing required fit is a content error at preparation, not a guess in play.

### Held items

- In one space, with a hand frame `H` and a grip frame `G`, the item is at `H * inverse(G)`. Include
  the material and the display scale of the item before you align the grip. Do not apply a
  reflection twice.
- Keep a small library of pose families (one-hand, polearm, two-hand, shield, aim). An item does not
  bring its own motion for a whole character. Do not publish a sheet for each item.
- A support hand is a contact and not a second item. If it cannot reach, use another declared pose,
  or refuse the pair at preparation. Do not stretch an arm.

### Coverage

| Operation | First example | Rule |
| --- | --- | --- |
| Add | Hat, backpack, brooch | Keep underlying art; insert the new part at an explicit local order point. |
| Hide | Closed visor hides face or ear | Suppress only declared parts/regions while the item is present. |
| Replace | Boot or glove | Substitute the compatible moving art while retaining anatomical and motion identity. |
| Clip | Helmet edge covers part of hair | Evaluate a declared mask in the correct local coordinate basis and view. |
| Correct | Braids tucked into helmet, horned helm | Select authored alternate geometry with the affected anchors retained. |

- A declaration states which regions it covers and which tracks it supplies. The base keeps the
  regions that an unequip must show again.
- Resolve conflicts with declared layers, and not with equip order, a name or a page index.
- Local order depends on the pose and the view. One z value is not sufficient for an item that
  goes round a body: split its art or use a local mask.
- Fit at authoring time, from the anatomy of the generator. Scaling is right only when the contour
  and the contact stay correct. Incompatible is a valid answer.

### Storage

Do not publish full outfits. Four slots with ten choices each would need millions of frames.
Publish parts for each item and fit, shared motion, and small corrections. Work in play depends on
the visible parts and not on the number of registered outfits.

### Lifetime

| Transition | Required result |
| --- | --- |
| Equip, stow, throw or drop | One admitted item relation; art updates to the accepted fact. No duplicate baked weapon. |
| Armor downgrade/removal on hit | The old attachment and coverage disappear; replacement armor follows the new row. Uncovered regions return. No stat change from visual load. |
| Brandish, interruption and recovery | The admitted move's weapon and remembered displaced item appear at the correct cuts. No new render timer. |
| Re-wear/form/rig replacement | Re-prepare bindings by name against the new generation. Refuse missing required points; no old index or old page. |
| Room transfer, portal or material reflection | Existing occurrence/relationship and material owners choose the admitted chart. All appearance fragments and attached art follow the proper image/path and clipping. |
| Rewind, replay, save/restore | Equipment facts agree with the normal simulation path; derived appearance re-resolves without replaying presentation events. No duplicate items or retained old grip. |
| Asset reload and delayed page | Coherent compatible binding or explicit loading state; late generation discarded. |
| Unsupported body/view/clip | Explicit diagnostic and declared fallback; not an implicit near-hand substitution, disappearing weapon or clipping body. |
| Body death/ragdoll (later) | Keep the same semantic part identities and declared equipment lifetime; physics/gameplay owners decide removal or continued attachment. |

## Delivery packets

Each packet is a narrow customer. None is selected.

- **EQ1, one-handed item.** One axe and one other item with a different grip. Pick up, carry, attack,
  drop and interrupt, on both facings, with the hand at the grip.
- **EQ2, removable helmet.** Worn through the present wear owner, with one hair replacement. A second
  hat for one person needs a list in `shared_part_pages`, which accepts one companion for each base.
  Two independent choices, such as a hat and a coat, need a join of more than one look.
- **EQ3, second grip and shield.** One item owner. Offhand occupancy is a native admission change.
- **EQ4, fitted torso and layers.** One design on two compatible bodies and one clear refusal.
- **EQ5, both renderers and a bounded cache.** The same choice, hand, contact and coverage in each.
- **EQ6, the cast.** Migrate one family at a time. Remove a baked weapon only when a real item
  replaces it. A natural weapon stays a body part.

### EQ6b — background people made from a seed

Jon, 2026-12-22: many variants by mixing parts, with no separate render or file for each background
NPC, and in some cases a unique NPC constructed while the game runs.

- A person is a body profile, one choice for each region, and a palette. Only that list is saved. The
  seed gives the same list on each peer and after a rewind.
- Use a small set of profiles for the crowd. Most named characters have their own proportions: do not
  convert them.
- The game applies the colour. The generator states the colour role of each part, because the name of
  a track is not sufficient. A part with two colours is two parts.
- Clothes change the paint order of a body and not its motion. So a person needs a paint order and no
  motion table.
- A shared body holds its trunk, and lets the head change the height.
- A shared set must not depend on the rooms of one dimension. Start with one town.
- The joined table of a wardrobe already has what this needs: tracks, tints and swapped pictures.

**First town in use.** The pirate port gate plaza draws 20 people from the Tomas profile
(`07fe6e6a75`, `2a5eb2f5db`). Each person uses the same sheet and motion. The room seed
selects a dye and a set of visible parts. The cycle test checks all 48 combinations.
