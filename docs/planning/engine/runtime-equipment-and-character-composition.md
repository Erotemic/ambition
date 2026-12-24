# Runtime equipment and character composition

**State:** Proposed delivery plan. No implementation or performance claim.
Source inspected at `0d59e3965472`, sprite renderer `6baf9c6`, with the
[related-work page](../../related-work/modular-character-rendering-and-equipment.md)
added separately. The dwarf and brute-family overlays motivate the examples;
this plan does not require those overlays to establish the engine contracts.
The [work queues](../queues/README.md) select execution order. This page is the owner of
open equipment-appearance work, not a second execution ledger.

## 1. Goal and limits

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

## 2. Owners and the existing boundary

| Concern | Existing authority and source | Equipment work |
| --- | --- | --- |
| Held item, transfer, physical occurrence | [`HeldItem`](../../../crates/ambition_combat/src/held_items.rs), [`ambition_held_items`](../../../crates/ambition_held_items/src/lib.rs), [item custody](item-custody-and-accounting.md) | Read the admitted hand and item; keep the existing pickup, drop, throw and restore paths. |
| Worn state, modifiers, grants, hit consumption | [`EquipmentRow`, `WornEquipment`](../../../crates/ambition_characters/src/equipment.rs), [ability loadout](../game/ability-loadout.md) | Resolve appearance from actual worn rows; do not add an appearance-owned equipped set. |
| Action admission and prepared repertoire | [Prepared facets](capability-linking-and-prepared-facets.md), [body actions](../../systems/body-action-execution.md), [binding resolution](binding-resolution-boundary.md) | Resolve the semantic action and its permitted equipment before presentation. |
| Semantic pose, named row and clock | [Runtime rigged animation](runtime-rigged-sprite-animation.md), [`rigged.rs`](../../../crates/ambition_sprite_sheet/src/character/rigged.rs) | Use the current semantic-row binding and sample path. Select compatible visual motion without adding another action clock. |
| Attachment points and accepted material | [Body anchors](body-anchor-bindings.md), [directional anatomy](directional-anatomy-and-chirality.md) | Extend the existing point/frame contract. Keep anatomical identity, view and physical reflection separate. |
| Presentation facts | [`HeldItemView`, `HostileWieldedItemsView`, `ItemHolder`](../../../crates/ambition_sim_view/src/facts.rs) | Project the admitted worn/held identity and any required contact roles to the reader. Do not make the renderer query or mutate inventory. |
| Held art | [`HeldItemArtEntry`](../../../crates/ambition_platformer2d_shared_tangle/src/held_item_art.rs), [provider art data](../../../game/ambition_content/assets/data/held_item_art.ron), [`posed_hand.rs`](../../../crates/ambition_render/src/rendering/posed_hand.rs) | Extend the existing provider/renderer binding. Generalize the grip frame only where the current normalized image-x grip is insufficient. |
| Part identity, drawing and composition | [Rigged sprites](../../systems/rigged-sprites.md), [`PartSetDraws`](../../../crates/ambition_render/src/rendering/actors/rigged/part_set.rs) | Add resolved attachments to the same appearance; preserve readers, ordering, effects and retirement. |
| Authoring, publication, quality | [Sprite publication](../../tools/sprite-publication.md#characters-that-draw-from-parts), [sprite tool rules](../../tools/generated-visual-tools.md#authoring-families-and-renderer-rules), [asset preparation](asset-preparation-and-residency.md) | Prepare fit variants and shared pages. Retain swappable part boundaries. |
| 2D and optional 2.5D | [Presentation order and 2.5D](presentation-order-and-25d-rendering.md) | Add equipment to the shared sampled appearance, not a new scene-order or view authority. |

Existing facts that constrain the first delivery:

- `WornEquipment::equip` replaces an exclusive row in place. Armor
  consumption can remove a row or replace it with a downgrade. Its order
  has mechanical meaning. Appearance must follow the resulting state,
  not sort or rewrite the worn set to obtain a drawing order.
- [`ability_in_effect`](../../../crates/ambition_items/src/lib.rs) treats a
  row for which `changes_nothing()` is true as a possible intrinsic action
  on an empty exclusive slot. Do not infer that a cosmetic helmet is worn
  from that predicate. Read actual membership. If a new appearance-only
  row exposes an ambiguity in intrinsic-slot semantics, separate those
  meanings in the existing equipment owner and test both. Do not give a
  cosmetic item a dummy modifier to work around the predicate.
- `MoveBrandishedItem` remembers the item displaced by a move and restores
  it when that move ends. A render-only hand item must not displace that
  state or leave an old weapon visible after cancel.
- `HeldItemFact` carries the item identity, admitted material, holder and
  aim/swing facts. `PosedHands` reads drawn hand tracks and their depth.
  Its existing fallback to another track or old placement is useful for
  older art but not proof of a required contact. A new contract with a
  required anatomical socket must validate that exact socket.
- `HeldItemArtEntry` currently specifies a path, world-unit size, optional
  normalized longitudinal grip and aiming flag. `posed_hand.rs` uses the
  24-degree rest convention and the hand transform. Keep one definition of
  each grip and size; do not put another copy in a character recipe.
- The [shared weapon pose library](../../../tools/ambition_sprite2d_renderer/docs/authoring/chargen_weapon_poses.md)
  already solves arm and wrist poses for several grip classes. It publishes
  the selected generation-time grip under ordinary `item_hold`,
  `item_hold_crouch` and `item_swing*` rows. Runtime equipment does not yet
  select among the authored grip libraries.
- `RiggedSpriteAsset` samples ordered `PartDraw`s (32-byte records in this
  source), with local raster indices, track indices, transforms, optional
  parent bindings and packed color. It has a fixed set of atlas page
  references. A part is not a globally addressable equipment attachment.
  Quality changes rects, not full-resolution size or pivot. Current
  `PosedParts` and the bounded planted-contact solve are starting points;
  they do not already implement arbitrary two-handed weapon IK.

The source is the implemented state; the following sections state proposed
contracts. Change names and representation when a smaller implementation
satisfies the same requirements. Do not promote an example schema to an API
without the customer and checks in Section 10.

## 3. Composition contract

### 3.1 Separate identities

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

### 3.2 Data flow and invalidation

```text
admitted body + form + held/worn facts + action/clock
                 |                       |
                 |                  prepared motion binding
                 v                       v
       base appearance + equipment contributions + sampled pose
                 |                       |
                 +--- fit, contact, coverage, local ordering ---+
                                     |
                        resolved sampled appearance
                           /                    \
                  2D realization          optional 2.5D realization
                                     |
                        existing whole-appearance consumers
```

Preparation resolves semantic names to indices in a retained definition.
Validate once at content admission/reload, not per part per frame. Resolve
appearance bindings when the body definition, fit, admitted equipment,
variant or provider revision changes. Sample the pose with the existing
clock, and resolve view-dependent contact, coverage, order and transforms
at the same presentation cut. Distinguish a stable attachment binding from
its current pose and from GPU page residency. Share immutable preparation
across bodies with the same compatible input. Do not intern every random
individual for the lifetime of a process.

The simulation knows the equipment and action, not a texture handle or
page. A prepared mechanical fact needed for collision, reach or action
admission belongs to the existing simulation owner and content fingerprint.
Rendering may evaluate a visual correction for that fact. No render pose
feeds damage, item transfer, support or collision. Presentation resources
are derived after rollback/restore and do not enter the rollback snapshot.

Use the existing `ambition_sim_view` boundary to expose the required
identity and placement facts. Establish the minimal projection for actual
worn rows, including the downgrade and the removed row, and use it for
all controllers. Do not infer equipment from an animation name or loadout
menu selection. Keep source resolution provider-owned, with data prepared
through the existing content/art binding path. The renderer cannot select
or instantiate gameplay items to fill a missing drawing.

### 3.3 Example of an authored contract

The following is illustrative YAML, not a selected serialization format.
Use the existing provider and publisher formats for implementation. A
rigid helm and a two-handed spear show different requirements.

```yaml
appearance: iron_helm
fit:
  requires: [head]
  profiles: [humanoid_standard, humanoid_broad]
  excludes: [unaccommodated_horns]
attachments:
  - {part: crown, track: head, socket: scalp}
  - {part: visor, track: head, socket: brow}
coverage:
  - {region: upper_hair, operation: replace, with: helmet_hair}
  - {region: ears, operation: mask, mask: cheek_guard}
```

```yaml
appearance: wood_spear
pose_families: [polearm_carry, two_hand_thrust]
contacts:
  primary: {socket: rear_grip, role: weapon_hand}
  support: {socket: front_grip, role: support_hand}
fit:
  requires: [weapon_hand, support_hand]
  grip_spacing: authored_from_item_geometry
```

Do not add these ids as engine enums. Declare capabilities and art in
provider data. Decide whether a specific incompatibility prevents a
mechanical equip, only prevents an art variant, or selects an explicitly
approved alternate realization. Do not use a visual loader failure to
prevent an otherwise legal simulation action. A required visual fit missing
at preparation is a content error, not an invitation to guess.

## 4. Held items and pose selection

### 4.1 One hand, one contact frame

Start with an existing axe or gun-sword. Use its current art, size, custody
and attack. Select the item pose family and its grip from the admitted item
and action; preserve the existing `item_hold` and `item_swing*` semantic
meaning where appropriate. Bind the role to the actual named source row at
preparation (not by building strings at every frame). Allow a character to
supply an explicit alternative compatible pose, not a universal sword
animation. A troll's trailing club, an oni's raised club and a dwarf's
shouldered tool are legitimate different carry styles.

Use named grip frames when an item needs more than the current x-fraction.
In a common presentation space, let `H` be the hand contact frame and `G`
the item's grip frame in the item's local space. For compatible coordinate
bases, the desired item placement is

```text
T_item = H * inverse(G)
```

`H` and `G` must use the correct units and orientation. In particular,
include the item's accepted independent material and declared display
scale before aligning its grip. If `L_item` is its chosen linear map and
`g` the local grip point, use `t_item = h - L_item * g`. Match the desired
axes without silently scaling the held item to the hand. Use the body-anchor
contract for the independent maps and the admitted portal chart. Do not
apply physical reflection twice, or equate near/far with anatomical left/right.

Keep the old 24-degree convention as the meaning of old art, not an extra
rotation on a new explicit contact frame. The same item geometry supplies
the ground and held view where they are compatible. Keep the grip from
handgen aligned with the anatomical hand, not just the image rectangle.
Fingers in front of a handle and palm behind it can need separate draws.
Use the existing hand geometry to derive this cut; do not paint the
weapon into the hand. Keep one visual occurrence in any presentation cut.
A drop or throw transfers the drawing road through the existing owner.

### 4.2 More than one grip library without texture multiplication

Keep a small library of pose families: one-hand carry/cut, staff or polearm,
tool, two-hand cut/thrust, shield and aim as customers require. Separate
idle/carry style from action. Select only supported families for a body.
A compatible item can supply grip dimensions and contact offsets without
adding its own whole character motion. Per-family motion and hand shapes
may be authored once per compatible body profile. If current transform
flipbooks require more rows, share their raster library and keep their
clock mapping explicit. Measure the extra draw-table bytes before adding
more pose rows. Do not publish a complete sheet for each item identity.

A given action retains its admitted meaning for its lifetime. The initial
pilot uses existing action admission and interruption rules; it does not
invent a visual mid-swing equip policy. If an existing action retains a
weapon source, follow that source until the existing authority changes it.
If it is interrupted, removed, or brandished, follow the accepted fact and
clock cut. Neither an unavailable texture nor a view switch may prolong an
attack or display a stale weapon as if it were still held. Review the
existing move-source policy with [body actions](../../systems/body-action-execution.md)
before adding a mechanical two-hand action.

### 4.3 Two hands and offhand occupancy

First prove a visual secondary grip for one admitted item, on one body.
Solve the primary pose, place the item using its primary contact, then
calculate the support target by mapping the item's secondary socket. Use
the existing two-bone solve/contact blending where it applies. The support
hand is not a second item or a second custody relation. One solution must
provide upper arm, forearm, wrist, finger contact and item pose together.
Do not solve each independently. Constrain elbow branch, wrist rotation,
reach and shoulder travel. Preserve the correct elbow branch under mirror.

The support contact is a constraint, not a reason to change item length or
stretch an arm. If the target cannot be reached, use a declared alternative
pose/grip spacing within its allowed range, or mark the pairing unsupported
at preparation. For a motion that deliberately releases a hand, state the
contact interval, release and return in the pose family. For more complex
motion, a weapon-root authored path can lead both hand targets. Do not add
an iterative whole-body solver until a measured customer needs one.

A secondary hand needed mechanically, dual wielding, a shield occupying a
hand, or two actors carrying one object must follow native admission and
custody/relationship rules. These are later customers, not automatic
consequences of drawing a second hand on a spear. The existing supported
carry fact and body-anchor owner are the starting points for shared loads.
Do not create a parallel general relation system for cosmetic grips.

## 5. Wearables, fitting and coverage

### 5.1 Fit the geometry at authoring time

Use anatomy parameters or named landmarks already present in chargen and
creature authoring, rather than infer the body surface from a flattened
sprite. A fit profile identifies compatible topology, semantic socket roles,
proportions and allowed shape range; it is not just a species label or a
uniform scale. An upright broad dwarf and a hunched troll can share a
cuirass *design* without sharing its exact fitted raster. The renderer must
be free to preserve species-specific head, posture, skin, gait and hands.

Produce the item from shared design geometry with the same individual or
quantized body-fit parameters used by the body. Use a small number of
compatible authored fit bundles where continuous adjustment is not needed.
Rigid scaling is valid only when the resulting contour, thickness and
contact remain correct. A shirt can need a fitted torso, two sleeves and
an elbow transition. A helmet with horn apertures needs corresponding
geometry; masking an intersecting horn is not always correct. Use an
explicit alternate design or incompatibility instead of stretching all
items to all anatomy.

For runtime 2D, publish the minimum distinct projected art and deformation
states needed for the admitted fit. The publisher may use vector geometry,
parts, clipped paths or local deformable meshes to create those rasters.
Use the existing authored views and correspondence. Store corrections for
specific interactions (for example, tucked hair or the raised-arm shoulder
plate) rather than bake the entire outfit for every pose.

Start with a rigid hat on a head with known hair geometry. Then add a
cuirass with separate breastplate/backplate and pauldrons. Add sleeves,
boots and gloves after replacement proves its motion and coverage contract.
Do not generalize garment simulation from a rigid armor pilot. A cape, skirt
or robe crossing several joints is a separate acceptance case. Begin with
an authored hem/fold track or sparse corrective states; introduce deformable
geometry only when these fail the stated pose and view envelope.

### 5.2 Coverage is a local appearance relation

| Operation | First example | Rule |
| --- | --- | --- |
| Add | Hat, backpack, brooch | Keep underlying art; insert the new part at an explicit local order point. |
| Hide | Closed visor hides face or ear | Suppress only declared parts/regions while the item is present. |
| Replace | Boot or glove | Substitute the compatible moving art while retaining anatomical and motion identity. |
| Clip | Helmet edge covers part of hair | Evaluate a declared mask in the correct local coordinate basis and view. |
| Correct | Braids tucked into helmet, horned helm | Select authored alternate geometry with the affected anchors retained. |

Resolve the whole set of active contributions, including the base fixed
costume. A garment need not hide the whole anatomical part. For example a
sleeve covers the upper arm, may include a cuff on the forearm, but does
not cover the hand. The declaration must state which regions are covered
and which moving tracks it supplies. The base must retain the replaceable
regions needed to reveal them after an unequip. Do not flatten them in a
rigid merge across equipment boundaries. Local internal merges remain
valid where a customer cannot independently select, move or hide a region.

Separate equipment exclusivity from render precedence. Use explicit region
ownership or ordered garment layers for overlaps (shirt under breastplate,
helmet over hair). Admit a deterministic order at preparation; reject
ambiguous conflicting writes unless a specific composition rule defines
how they combine. Do not use equip order, lexical item name or page index
as an accidental tiebreaker. Mask coordinates and masks themselves must
remain valid across quality tiers and alternate views.

### 5.3 Layer order and chirality

Extend the existing appearance local order contract rather than assign a
new world z-plane for helmets or weapons. The arm can pass in front of the
torso during a strike; a far pauldron can pass behind the torso; the shield
can occlude a hand in one view and reveal it in another. Order depends on
sampled pose and projected direction. Preserve the order when grouping
parts for drawing, batching, hit flash or another whole-body consumer.
Where a rigid item straddles several occluders, split its visual geometry or
use a local mask; a single scalar z is insufficient. Each split fragment is
part of the same item occurrence, not a new entity with custody.

Use anatomical left/right and explicit view projection as described in
[directional anatomy](directional-anatomy-and-chirality.md). Test an asymmetric
helmet or armor plate and a left-handed character in both profiles and
front/rear quarters. Do not mirror a painted scar, buckle, horn or grip
onto the wrong side to reduce atlas storage. A truly symmetric part can
share its reflected raster when the intended geometry and lighting allow it.

## 6. Shared 2D and 2.5D appearance

The [presentation plan](presentation-order-and-25d-rendering.md) owns the
shared scene ordering and optional 3D adapter. Feed it the same selected
anatomy, equipment, contacts, pose cut and local appearance constraints.
Keep renderer-specific realization behind that boundary.

| Realization | Permitted representation | Required agreement |
| --- | --- | --- |
| 2D direct parts | Tier-specific rasters, projected attachment variants, ordered draws, local masks | Same equipment, contact, region coverage and pose time. |
| 2D demanded composition | Existing composed image and group effects | Same complete appearance as direct parts, including carried/worn contributions within the consumer's declared scope. |
| 2.5D cards | The same sampled art with the existing card/mesh adapter | Same anatomical identities, local order and view selection. |
| 2.5D geometry (later) | Sparse view-dependent outlines, meshes, material groups and local deformers | Preserve authored contour, overlap, contact and intentional exaggeration. |

Use the side-on orthographic 2.5D view as the initial parity witness. Both
views must coexist for one body at one cut, with no extra simulation entity,
equipment state or animation clock. An oblique view can need additional
projected geometry or a selected authored view. Until the representation
supports it, declare the supported yaw range; do not rotate a flat sprite
and claim that it supplies an unobserved back surface. Do not require a
new continuous-yaw renderer as a prerequisite for swapping a 2D helmet.

When extending to continuous views, use a sparse set of corresponding
anatomical and equipment contours, sockets and region/layer rules. Blend
between compatible view shapes; account for occlusion changes and authored
step boundaries rather than blindly interpolate visibility or vertex
correspondence. Retain sparse corrective geometry for a cartoon silhouette
that cannot be reconstructed by rigid projection. Use the same semantic
attachment names and shape inputs in each renderer. The related-work page
has the 2.5D cartoon research and blend-shape precedents; this is the proposed
engineering direction, not an implemented interpolation algorithm.

## 7. Storage, preparation and residency

### 7.1 Avoid full combinations by construction

Let `B` be the number of admitted body fits, `V` the number of view samples,
`A` the number of action/pose families, `F_a` their sample counts, and
`n_s` the number of alternatives in equipment slot `s` (including empty
if supported). The count of full outfit combinations is

```text
O = product_s n_s
P = V * sum_a F_a
full_outfit_frames = B * O * P
```

This count is a hypothetical frame enumeration, not a byte estimate. A
layered flipbook avoids the product but may still store
`B * P * sum_s n_s` equipment layer samples. The desired factorization is:

```text
unique raster/geometry bytes = base_parts
                             + sum_items sum_compatible_fits item_parts
                             + sparse_corrections
motion bytes                 = sum_compatible_rig_profiles motion_families
binding bytes                = compatible fit/attachment declarations
```

The quantities on the right represent actual bytes, not equal-sized images.
`item_parts` includes the distinct view and shape states of its moving
pieces. Motion and corrections can grow with body fit, pose and viewpoint;
there is no promise of constant storage. An independently varying item must
not require new full character clips. An interaction that truly needs extra
geometry can add a small local corrective keyed by its relevant inputs. Do
not enumerate unrelated slots to represent that interaction.

Illustration: four slots with ten alternatives each, five views, twenty
clips with twelve samples each, one body fit. Full baking requires
12,000,000 outfit-frame combinations. Layered flipbooks would have up to
48,000 equipment layer samples before deduplication. An articulated
representation has 200 item/view bundles before additional moving pieces,
shape states and corrections; shared motion still needs storage. This is
not a 60,000-fold measured byte reduction. Atlas padding, crops, texture
format, motion records, the number of pieces and GPU allocation matter.

### 7.2 Publish independent resources and reuse existing paths

- Keep a shared immutable motion/track definition for a compatible rig
  profile. Avoid copying the entire ordered transform table merely to use
  different sleeve rasters. If additional pose rows reuse the same draw
  rasters, reference those rasters; share identical sampled motion only when
  the complete timing, track, placement and parent contract agrees.
- Extend the published format/preparation only enough to bind art by stable
  semantic identity across a body and item realization. Compile those names
  to indices relative to retained generation and provider revision. A local
  `part` or `page` index in `RiggedSpriteAsset` cannot serve as a global item
  identity. Do not bind by index after a different atlas or rig is admitted.
- Use the existing [part page experiment](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_page_sharing.py)
  as evidence for exact raster reuse, and [part-first publication](../../tools/sprite-publication.md#characters-that-draw-from-parts)
  for demand and crop rules. Pixel deduplication alone cannot remove a
  duplicated motion table or guarantee a compatible fit. Compare trimmed
  bytes, page bytes, draw metadata and GPU residency separately. Preserve
  edge colors, pivots, padding and tier-local texel scale.
- Material tint can share a neutral raster where it reproduces the intended
  colors and lighting. Do not replace deliberate material or highlight
  differences with an indiscriminate color multiplication. Use sparse
  color/shape variants where necessary. Retain one authored item design
  and lineage across fits, not manually cloned recipes.
- Do not make the optional whole-character composite a published default.
  Keep reference images generated on demand. Use the existing direct part
  path and demanded whole-appearance path, with composition padding that
  contains all admitted equipped overhangs and tween/pose envelopes.

### 7.3 Keep resident memory bounded

Use [asset preparation and residency](asset-preparation-and-residency.md)
for demand, quality, retirement and loading. The cache key for a fitted
art resource includes the prepared item/geometry revision, fit parameters
or fit id, realization/quality and relevant view/deformation state. An
appearance binding retains the resolved body and item generations. Pose
sampling and composition have different keys: they include only the inputs
that affect their result. Do not key immutable art by entity id or tick;
only genuinely instance-dependent geometry belongs in an instance cache.
Do not include unrelated equipment in the key for an individual helmet.

Share demand across bodies/views; release reader leases and page references
on unequip, body retirement, form change and room exit. Retain an older
resource only while an admitted reader still needs it. Prepare replacement
bindings once on change. If pages are not ready, a new body appearance can
use an explicitly approved neutral/loading representation or defer the
complete visual transition; it cannot show an obsolete held item that
contradicts current custody. Apply ready attachments/coverage as a coherent
bundle; do not temporarily hide hair while the helmet is absent. A quality
transition can retain the complete old-quality version of the *same*
appearance until the replacement is ready. Late results for a superseded
body/equipment generation must not resurrect it.

Any runtime composition cache must have a measured byte budget and retirement
policy, not just an entry count. Share identical inputs where justified;
avoid unique per-outfit/per-frame texture pages for a crowd. Do not add a
camera per body. No synchronous raster generation, disk read or full name
resolution in the steady-state pose loop. Runtime mesh/geometry updates,
if added later, must have a measured cost and bounded working set.

## 8. Lifetime, simulation and failure policy

Use the native action/loadout/custody commands for changes. Keep equipment
state across the same rollback, checkpoint, save, room-transfer and body
construction horizons as the current owners. A cosmetic effect must not
require a new durable item fact. A real wearable occurrence whose custody
is not represented yet is a separate native item-custody extension; do not
pretend that a worn ability row is already a physical helmet entity.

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

A fixed baked costume may remain on a legacy character during migration.
It cannot advertise a removable item that is painted into its body. A
rigged character's baked clip must either support the declared equipment
composition or be an explicitly unsupported clip for that visual contract.
Do not permit an action to switch to an ordinary baked row with the wrong
armor silently. A fixed authoring path can publish the same attachment
relations as a dynamic one without any runtime inventory.

## 9. Measurements and acceptance budgets

**Status:** No new benchmark has run for this plan. Do not treat previous
part-renderer measurements as equipment-system measurements. First record
matched baselines on the existing build. Keep measurements in
[`dev/ambition_dev_measurements/summaries`](../../../dev/ambition_dev_measurements/summaries/)
with exact commands, source/publisher revisions, asset hashes, hardware,
resolution, quality, view count, demand, warmup and sampling conditions.
The focused plan retains thresholds, outstanding work and links, not a
historical completion diary.

Use [runtime rigged animation](runtime-rigged-sprite-animation.md) and
[performance and iteration](performance-and-iteration.md) for existing
benchmarks. Extend the cheapest sufficient witnesses; do not add a new
benchmark framework. The existing entry points include
[`measure_part_flipbook_cost.py`](../../../scripts/measure/measure_part_flipbook_cost.py),
[`measure_rigged_parity.py`](../../../scripts/measure/measure_rigged_parity.py),
[`measure_composition_switch.py`](../../../scripts/measure/measure_composition_switch.py),
[`rigged_sprite_bench.rs`](../../../crates/ambition_render/examples/rigged_sprite_bench.rs)
and [`rig_packet8_gpu_bench.py`](../../../scripts/measure/rig_packet8_gpu_bench.py).
The asset inspector and moveset inspection path should display the resolved
body, equipped art and action; add diagnostics there, not a separate editor.

**Store size, 2026-12-23.** The authored part tables are text: 891 full-tier
tables hold 788 MB, and the full-tier part pages about 1,052 MB. A sample of
60 tables compresses 14.5 to 1 with zlib. The game can load a compiled binary
form (`ambition_sprite_part_format`), so the text size is a cost of the
working store and not of a shipped build. Measure the compiled tables before
a claim about a shipped size. Compression of the authored text is independent
of this plan, and does not need shared parts.

### 9.1 Structural gates (required regardless of hardware)

| Gate | Check |
| --- | --- |
| Factorization | Add one compatible item that uses an existing fit/pose family. Hash unchanged body art and shared motion. Only the new item parts/bindings and any documented corrections grow; no new complete character sheet per outfit. |
| Independent slots | Cross-product of at least 3 head, 3 torso and 3 held options. Publish the individual assets and compose the 27 outfits at runtime; no 27 published appearance atlases. Repeat with an added alternative and inspect the marginal bytes. |
| Stable names | Prepare on changed atlas packing and reordered tracks. Required names bind to their same meaning, missing names and conflicting coverage fail explicitly. |
| Correct contacts | Check analytic grip/socket residuals at key and interpolated poses, mirrored views, scale and material parity. Required points coincide to numeric tolerance; report screen-space error separately. No stretching to reach. |
| Layering | Capture reference scenes for hair, armor overlap, hand/weapon layering, shield and turn. Check pixels and visual continuity through crossings; require human review of silhouettes and seams. |
| Complete appearance | Direct/composed and side-on card views include the same declared fragments. Check tint, whole-group fade, hit flash, portal images and off-cell bounds. |
| Lifetime | Repeated swaps, downgrade, rewind, form/room change, late load and retirement: no stale attachment, duplicate draw, orphan lease or monotonically growing owned cache. |
| Authority | Matched headless simulation/replay state with presentation absent or enabled, different renderer/tier/asset readiness, and existing action and custody witnesses. No simulation dependency on render assets. |

Numerical contact tests use the units and tolerance of the existing point
and part math. During the pilot choose and document a screen-space tolerance
at the reference camera (proposed starting goal: no more than one output
pixel at native reference zoom for a rigid grip). Report the worst sample
and authored exceptions. Do not treat a pixel threshold as proof of a
correct mechanical hit or an aesthetically correct silhouette.

### 9.2 Cost matrix and proposed pilot budgets

Measure these costs separately:

| Area | Record |
| --- | --- |
| Publication | Wall time, peak process RSS/HWM, total PNG/geometry bytes, metadata/clip bytes, unique cropped part pixels, page count and allocated texels. |
| Load | Time to complete visible appearance, asset requests, upload/prepare bytes, peak and steady CPU/GPU memory. |
| Steady presentation | Pose/sample CPU, appearance resolution CPU, draw/instance counts and GPU time, including direct and composed demands. |
| Changes | Equip/unequip latency, work on the first visible frame, page churn and invalidation scope, cache hit rate. |
| Lifetime | Retained bytes after repeated changes and retirement; distinguish live demand, delayed retirement and leaked ownership. |

Run matched cases: naked/fixed-costume baseline; one equipped body; 24
identical equipped bodies; 24 bodies with mixed fits and equipment;
24 bodies with distinct combinations of a shared library; a 100-body
stress case; and repeated equip/unequip during locomotion and attack. Use
one and two views, 2D and the side-on 2.5D adapter where supported, direct
and a demanded whole-body consumer, and representative quality tiers.
Measure on desktop, Android and web before cast-wide enablement. Steam Deck
is also a supported target. Host-only software GPU data is a diagnostic,
not proof of the mobile budget. Use the existing residency policies for
inactive rooms and bodies; test visible and churn cases independently.

Proposed initial guardrails, not measured limits or maintainer rulings:

- For an unchanged unequipped body, preserve the baseline source/part
  realization and avoid new steady-state work proportional to the number
  of registered equipment choices. Use the existing cheap no-demand path.
- For equipped bodies, work must scale with sampled visible parts, active
  attachments and needed correction work, not all possible outfits. No
  full-sheet bake, asset generation or texture allocation every pose tick.
- On each matched hardware case, investigate a repeatable increase of more
  than 10% in steady p95 frame time for the *unchanged* scene. For equipped
  scenes report absolute and per-actor incremental cost; accept only after
  allocating the cost within the existing platform frame/residency budget.
  Do not apply a desktop percentage blindly to a CPU-bound Android scene.
- Set numeric page/cache byte ceilings and change-latency limits from EQ0's
  measured device budgets before expanding beyond the pilot. Report peak
  and retained bytes separately. Assert a finite plateau and retirement to
  the baseline live demand (with the documented retirement grace) in the
  repeat-swap test. Do not silently raise a budget to pass a benchmark.

These provisional gates force comparison and stop a multiplication failure
without inventing memory or frame-rate measurements. Record budget decisions
and their evidence before wider migration.

## 10. Delivery packets

The packets below define dependencies, actual changes and a proof for each
unit of work. They are not selected queue entries. Advance a narrow customer
through preparation, native state, presentation, verification and measured
cost before adding another general abstraction. Keep ordinary decisions
reversible and continue to the next admitted check rather than requiring a
maintainer answer for every format detail. Preserve known intentional
mechanical behavior. A new requirement for mechanical gear, rather than
visual equipment, must go to its existing authority.

### EQ0 — Establish the pilot and measure the baseline

**Inputs:** current supplied source, latest available chargen/character art,
existing held-item and body/render tests. Depends on no new renderer.

- Inventory which candidate body has an actual named left/right hand,
  usable `item_hold`/`item_swing*` rows and complete part publication.
  Use a dwarf if its applied overlay is present and ready; otherwise use an
  existing chargen human with an axe. Do not block the plan on a new dwarf
  game placement. Use Scout/pirate as held-item regressions.
- Inspect the native equip/wear path, prepared source binding, part format,
  effect/portal/alternate-view consumers and asset demand. Trace current
  held art to its hand and mechanical attack source in a real scene.
- Measure the baseline in Section 9, including compiled motion-table and
  allocated atlas bytes. Choose the reference camera and pilot device
  budgets. Record commands and measurements in the measurements submodule.

**Exit:** a reproducible held-item scene and inspector/capture, a baseline
cost record, named source rows and exact native owners. No speculative
format or inventory refactor. Select a narrow EQ1 customer in the queue.

### EQ1 — One-handed independent weapon and pose family

**Depends:** EQ0 and the existing named source-binding path.

- Select one compatible axe and another item (for example the gun-sword
  or a tool already registered in the content) with different grip art.
  Expose supported pose-family binding through prepared item/character data.
  Author distinct needed grip poses in the renderer; do not copy the
  character atlas per weapon. Reuse the existing handgen and arm solve.
- Extend the held-art manifest/binding only as needed for a real grip frame.
  Keep the old grip convention for old art. Place the item with the selected
  posed hand; split finger/palm art only if required. Preserve `aims`,
  supported carry, material, world-item drawing and native move behavior.
- For one formerly baked weapon (an oni club is a candidate), remove the
  duplicate art and use a real admitted item only if its native action,
  custody and drop semantics are already compatible. Otherwise start with
  the axe and defer that migration to EQ6. A fixed natural weapon remains
  a body part. Do not change enemy disarmability as an art-only fix.

**Exit:** real pickup/equip, carry, attack, drop/stow and interruption on
both facings, with correct hand/weapon contacts and old weapon absent.
Native headless/rollback witnesses plus direct/composed and side-on card
capture where already supported. Additional item does not duplicate body
art or motion for a compatible pose family. No new inventory.

### EQ2 — Removable helmet and prepared appearance contributions

**Depends:** EQ0, EQ1's contact/appearance binding lessons. This does not
require a generic physical wearable occurrence. Use a real worn row for a
first head item through the existing wear owner. If a purely cosmetic row
conflicts with intrinsic-action semantics, resolve that first in that owner.

- Publish helmet artwork as an independent asset for the pilot's fit;
  use explicit head/scalp and hair region names. Add the minimal provider
  binding and worn-fact projection needed to resolve it. Validate names,
  generation, fit, coverage and order in preparation.
- Implement attachment, hide and at least one actual hair replacement or
  mask if the chosen hairstyle needs it. Keep the original hair available
  on unequip. Use the existing part draw and appearance order paths.
- Exercise complete ready bundles, delayed/failed loads, quality swap and
  change/retirement invalidation. Expose the resolved item, fit, covered
  regions and source generation in the current inspector.

**Exit:** helmet on/off over hair in both facings and all authored turns,
plus closed-visor/hair coverage if supported. Test armor removal/downgrade
or actual row replacement, rollback and form change. The no-helmet baseline
looks the same; no full-body baked atlas per hat. The item uses the same
fact source for NPC and participant-driven bodies. Verify the structural
storage/lifetime gates before EQ3.

#### First customer: Wren's hood (done 2026-12-23)

Jon, 2026-12-22, about the hood: Wren needs only separate head art, and must
reuse the other parts. Wren has two published looks from one recipe:
`npc_wren` (hair and feathers) and `npc_wren_hooded` (hood up). The hooded
look publishes only its headwear. The game joins it with the base table when
it loads the two.

| Full tier | `wren` | `wren_hooded`, complete | `wren_hooded`, as a look |
| --- | --- | --- | --- |
| Part page | 840,346 B | 659,138 B | 55,998 B |
| Authored part table (RON) | 3,578,406 B | 2,096,673 B | 124,867 B |
| Parts | 294 | not recorded | 13 |

How it works:

- **The publisher finds the difference.** `authoring/part_look.py` compares
  the two rigs. It refuses a look with another frame, skeleton or motion. The
  hood adds `wren_hood`, `wren_hood_inside` and `hood_nape`, and removes
  `wren_crest`, `wren_ears` and `wren_ruff`.
- **The table says where each part goes.** `over` names the base, the base
  tracks that the look does not draw, and for each added draw the base track
  that it follows. The hood has parts behind the head and in front of it, so
  one layer on top is not sufficient.
- **The game sees one complete table.** `Published::over` joins the tables in
  `PartTables::prepared`. The two looks use the same body page. The landmarks
  of a look are those of its base, so a look cannot change the simulation.
- **One publication owns both.** `shared_part_pages` pairs the two targets, so
  a changed body publishes both looks.

What a second hat needs: `shared_part_pages` accepts one companion for each
base. A beret or a cap needs a list there. The binding exists: a life in
`npc_lives.ron` states the look its resident `wears`, and `WornSkin` carries it.
A look here is still a whole headwear choice. Two independent choices (a hat
and a coat) need a join of more than one look, with a rule for tracks that both
change.

### EQ3 — Second grip, shield and contact transitions

**Depends:** EQ1; EQ2's general appearance binding is useful for offhand art.

- Select a spear or two-handed tool with actual primary/support sockets.
  State the allowed contact intervals and reachable fit range. Use one
  item owner. Extend the existing constrained pose sampling only to the
  extent needed for this customer. Provide an explicit unsupported-pair
  diagnostic.
- Test two-handed idle, walk, turn, thrust or swing, interrupted release,
  and recovery with the real item dimensions. Add a shield/aiming case for
  changing local order. Mechanical offhand occupancy is a separate native
  admission change if the shield actually requires it. No second item
  merely because two hands contact it.

**Exit:** sampled and interpolated contact residuals within agreed
thresholds, elbow/hand chirality and no unreachable/through-body pose.
Mechanical action clocks and collision remain owned by simulation. The
same pose library serves a second compatible item without baking it into
new rows. Measure extra motion metadata and sampling cost.

### EQ4 — Fitted torso, articulated layers and replacement regions

**Depends:** EQ2. EQ3 can proceed independently where it needs no garment work.

- Publish a cuirass/backplate, two pauldrons and a simple undergarment
  from the existing chargen surface parameters. Fit one design to human
  and dwarf profiles; test a brute body (oni or troll) as a deliberately
  different anatomy. Do not require every design to fit every creature.
- Add a boot or glove to prove region replacement across moving joints.
  Preserve replacement boundaries through raster merges. Validate layer
  conflicts; support clothing under armor and intended joint crossings.
- Test a helmet with horns, hair or beard. Supply the required alternate
  geometry or explicitly refuse unsupported visual fit. No erased horns
  or floating gear. Use the 27-outfit structural test and the quality-tier
  matrix. Fixed costumes use the same local relation wherever appropriate.

**Exit:** at least two compatible fitted silhouettes and a clear
incompatible case; no clipping joint/seam across supported poses and
views. Base motion/part art shared where actually compatible. Equipment
add/remove, coverage restoration, group effects and atlas budgets pass.

### EQ5 — Multi-view and 2.5D parity; bounded caches

**Depends:** EQ2 and EQ4 for the layered test. Coordinate with the existing
presentation-composition owner instead of implementing another 3D adapter.

- Present the same body/equipment state simultaneously through 2D and the
  supported side-on 2.5D path. Preserve the complete appearance through
  existing local order, demanded image, portal and fade consumers. Test
  asymmetric equipment and independent view placement.
- Evaluate a small additional-view pilot with authored key views and one
  intermediate sample if RV work supports it. Compare raster-view bundles
  against sparse view-dependent geometry on a helmet, weapon and head.
  Record contour/contact error, bytes and frame cost. Keep the ordinary 2D
  path valid. A continuous geometry pilot is conditional on evidence, not
  a gate on ordinary equipment.
- Run the varied-crowd and swap/residency matrix. Reuse prepared bindings,
  pages and pose samples; improve grouping/caching only for measured
  bottlenecks. Enforce the selected byte/latency budgets. Test unload and
  retirement to ensure fitted art is not retained indefinitely.

**Exit:** same selected equipment, handedness, contact, coverage and
clock in both supported views; no multiplied simulation state or unique
per-outfit atlas; complete appearance effects and bounded memory. An
unsupported oblique view is clearly declared, not silently rendered with
invented surfaces. Record measurements and the representation decision.

### EQ6 — Migrate the cast by compatible family

**Depends:** EQ1/EQ2 for simple migration, EQ3/EQ4 for their required
contacts/garments, EQ5 cost and parity gates before broad enablement.

- Inventory baked weapons, separate rigid weapon parts, permanent body
  weapons, authored costumes and dynamic costumes. Migrate one family at
  a time; preserve the target ids, appearance lineage, attack clocks,
  hand roles and distinctive silhouettes unless the maintainer requests a
  redesign. Prefer authored reusable contact/garment components rather than
  one generic body. Dwarves, humans, oni, trolls and cyclopes are distinct
  fit/profile candidates. Use only the portions of the original rigs that
  are genuinely compatible.
- For each migrated item, confirm which art is now external and remove the
  baked duplicate from the relevant authored rows. Include NPC spawn and
  game placement/loadout registration through the normal content path.
  Preserve intentional fixed weapons and mechanical item ownership. Remove
  obsolete paths once the replacement is proven rather than keeping two
  equip systems. Do not convert existing ability progression into a
  cosmetic wardrobe by accident.
- For a body with unsupported clips or fits, document the remaining
  customer and its dependency. No silent universal fallback or mass
  regeneration. Publish only affected targets and shared resources; review
  source changes before regenerating the whole cast.

**Exit:** a repeatable family migration recipe, art/animation parity for
unchanged designs, native combat/custody witnesses and measured marginal
cost. The target can be reviewed and changed in the normal asset inspector.
Keep open migrations with the owning document; retire completed items to
short receipts and measurement links.

### EQ6b — Background people made from a seed

**Depends:** EQ2 for heads, EQ4 for clothes. Requested by Jon, 2026-12-22:
many variants by mixing parts, with no separate render or file for each
background NPC, and in some cases a unique NPC constructed while the game
runs.

- **A body profile is shared, and a person is a short list.** A person is a
  profile, one choice for each region (head, hair, top, bottom, held item)
  and a palette. Only that list is saved. The seed gives the same list on
  each peer and after a rewind.
- **Proportions are the limit.** Of 347 character generator recipes, 267 have
  different body proportions (2026-12-22). A sleeve fitted to one does not
  fit another. Start with a small set of profiles made for the crowd, from
  the generator's 8 base builds. Do not convert named characters: they keep
  their own proportions.
- **Color is applied by the game** where one neutral raster reproduces the
  intended result (section 7.2).
- **Compatibility is declared, not guessed.** A list that names an unsupported
  pair is refused when it is prepared.

#### First population: the History residents (measured 2026-12-23)

Jon, 2026-12-23: many people of the History dimension can use much less space
if they share parts. The 147 `history_*` residents are the first population:

| Today | |
| --- | --- |
| Published files, all tiers | 252.6 MB |
| Part pages, all tiers | 77.8 MB |
| Part tables (RON) | 142.3 MB |
| Residents with the same 27 rows | 137 of 147 |
| Bases in use / different body settings | 7 / 126 |
| Part area with the same pixels as another resident | 0% |

Then each recipe was given the standard height and age of its base, and the
shapes of the side view were compared (145 residents; two overlays name a part
that a standard body does not draw). The area that stays, as a part of the
area today:

| Region | Part of all area | Stays, color applied by the game | Stays, colors baked |
| --- | --- | --- | --- |
| Bare body and head | 39% | 12% | 41% |
| Fitted clothes | 35% | 25% | 82% |
| Outer clothes, belts, hats | 14% | 49% | 97% |
| Hand-drawn extras | 7% | 100% | 100% |
| Hair | 3% | 75% | 91% |
| Faces | 1% | 52% | 82% |
| **All** | | **31%** | **70%** |

So color from the game is most of the gain. A draw already has a `tint`, which
multiplies the raster. In a comparison of eight residents (today, standard
body, standard body with neutral rasters and tints) the three are almost the
same. World size comes from the placement (`npc(spec, x, floor, h)`), so a
standard height does not make all people equally tall.

Consequences:

- A named resident can use a standard body when its look survives. The
  hand-drawn extras carry the identity; they stay private parts.
- A tint needs to know which recipe color a part takes. The track name is not
  sufficient: the sleeves of a robe are `__top` parts in the robe's color. The
  generator must state the color role of each part.
- The shared motion must be one table for each body. The size of a resident's
  own table is not measured yet.

**Exit:** a room with at least 20 different people from one profile, with one
copy of the body motion and rasters in memory; the cost of one more person is
measured.

**One skeleton for each standard body.** Measured 2026-12-23, with one
resident for each pair of body and jaw (23 builds, 147 residents). Residents on
the same standard body get the same joints, except where the jaw changes the
height of the head: 130 residents share their body's main skeleton and 17 do
not (16 with a long jaw, one slim woman with a square jaw). The generator keeps
the total height, so a taller head makes the trunk shorter. A shared body must
hold its trunk and let the head change the height.

In six men on one body, clothes changed only the paint order of the clips, not
the motion. A person thus needs a paint order, and not a motion table.

A part with two colours must be two parts. If not, the tint of a robe also
colours its border.

A shared set must not depend on the History rooms. Any dimension can place
these characters.

**Built 2026-12-23: wardrobes.** A resident file names a standard body in
`game.wardrobe` (`data/wardrobes.yaml` of the sprite renderer has seven). The
generator then draws the resident in neutral colours, with a tint for each part.
The wardrobe stage of the publisher compares the finished tables of all
characters on that body. A picture or a movement that two or more have goes to
the table `wardrobe_<body>`. The table of each character holds the rest: its
face, its extras, its paint orders and its tints. The game joins the two when it
loads them (`Published::dressed`, part schema 10).

- Sharing is by content. A track that agrees with no other stays with its
  character, so a character with another skeleton is still correct.
- To put any character on a shared body, add `wardrobe:` to its file. There is no
  list to change.
- To state how a garment is cut on a body, use `cut` in `data/wardrobes.yaml`. A
  resident with an overlay on the halves of a robe states `outer_drape: legged`.
- Not built: characters composed while the game runs (a body, clothes and
  colours from a seed). The joined table already holds what this needs: tracks,
  tints and swapped pictures.

### EQ7 — Later customers, conditional on a demonstrated need

A flowing witch's robe (joint-crossing deformation), mount and rider
(independent pose owners, seat/foot alignment and ordered fragments),
armored ragdoll, or more than one occupied hand can require a new
capability. Each must name the unmet contract, owner and narrow witness
before extending the representation. In particular a mount uses the
[body anchor binding](body-anchor-bindings.md) and accepted relation owner;
its equipment cannot be solved by one character's wardrobe alone.

Start each later case with the existing shared semantics and sparse
correctives. Add local procedural deformation or contact solving when it
reduces storage or improves quality with acceptable measured cost. Reject
fully baked outfit multiplication as the default. A carefully authored
special case is valid when its interaction cannot be factored; constrain
its scope and do not make it the required path for other characters.

## 11. Open design questions and decisions by evidence

| Question | Default until the pilot supplies evidence | Resolve at |
| --- | --- | --- |
| Should motion and raster libraries be split into separately versioned files? | Keep the current format where possible; extend the prepared binding seam first. Split only if duplicate bytes or rebuild cost justify it. | EQ1/EQ2 storage report |
| How are mechanical pose families and visual alternatives selected? | Preserve the admitted semantic move and named source-binding owner. Use data-driven visual alternatives only for compatible action/clock/contact meaning. | EQ1/EQ3 native/capture witnesses |
| How many fit profiles are necessary? | Start with a few actual anatomies and fit them in authoring. No universal fitting requirement or random unbounded per-body atlas. | EQ4 fit review and marginal bytes |
| Which coverage representation is sufficient? | Named hide/replace and explicit ordering first; local mask or alternate geometry for a concrete intersection. | EQ2/EQ4 overlap witness |
| When is continuous 2.5D geometry worth its cost? | Support existing cards first; compare sparse view-dependent geometry with a raster bundle for a concrete intermediate view. | EQ5 view experiment |
| What are the native semantics of physical wearable items, offhand occupation and disarm? | Keep existing worn rows and held custody; add native relation only for a mechanical customer. | EQ2/EQ3/EQ6 with custody/action owners |
| What may be cached and how much? | Shared prepared resources, direct parts, demanded composites with bounded lifetime. Select byte budgets from target hardware evidence. | EQ0/EQ5 |

No format name, exact slot vocabulary, universal yaw representation or
performance ratio above is an accepted maintainer ruling. The stable goal
is one semantic character/equipment composition contract with independent
artwork, correct contacts, cartoon views, bounded storage and common
simulation authority. Deliver the smallest complete slice that proves it.
