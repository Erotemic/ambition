# Modular character rendering, equipment, and cartoon animation

**Question:** How can a character change its equipment, anatomy, expression,
pose, and viewing direction without publishing a complete animation atlas for
every combination? What must the representation retain to produce correct 2D
and 2.5D cartoon art?

**Status:** Related work, not an accepted architecture or implementation plan.
External references checked 2026-12-02. Ambition source inspected at
`0d59e3965472` (sprite-renderer pin `6baf9c6`). Source observations refer to
that snapshot; they do not depend on subsequent dwarf or brute-family overlays.

## 1. The Ambition problem

A character can wear a helmet, exchange a sword for a spear, change direction,
and continue the same action. The item must remain in the correct hand. The
fingers, hair, clothing, armor and other body parts must cover one another
correctly. A dwarf and an oni can use the same item design, but need not have
the same proportions, posture, motion or garment fit. A character can also
have a fixed authored costume or a body part that is not removable. Both
cases should use the ordinary character presentation path.

The game also has an optional 2.5D presentation direction. This does not mean
that the simulation becomes three-dimensional, or that all existing 2D assets
must become meshes. See [Presentation order and 2.5D rendering](../planning/engine/presentation-order-and-25d-rendering.md).
The cartoon character's appearance can depend on the viewpoint. A flat image
cannot supply a missing back view, and a geometrically correct 3D projection
can still have the wrong cartoon silhouette.

### What exists in Ambition

| Contract | Source evidence | Remaining question |
| --- | --- | --- |
| Held-item custody and actions | [Held-item domain](../../crates/ambition_held_items/src/lib.rs) owns pickup, use and release. | How should equipment supply a compatible pose, including an offhand contact, without another custody system? |
| Worn equipment | [`EquipmentRow` and `WornEquipment`](../../crates/ambition_characters/src/equipment.rs) provide exclusive slots, modifiers, grants, hit rules and move rebinding. | How does a worn row identify appearance without making texture residency or rendering part of the simulation? |
| Posed hand | [`posed_hand.rs`](../../crates/ambition_render/src/rendering/posed_hand.rs) reads the hand transform and depth from the rendered parts. Tests cover the mirrored row and anatomical hand identity. | What happens when a weapon requires a new grip, two hand contacts, or a different hand shape? |
| Item art | [`held_item_art.ron`](../../game/ambition_content/assets/data/held_item_art.ron) registers visual dimensions and grips. | Can a richer fit and contact contract serve both held and worn items? |
| Weapon motion | [Shared weapon poses](../../tools/ambition_sprite2d_renderer/docs/authoring/chargen_weapon_poses.md) describes solved arm poses and grip-specific motion. The grip is a generation parameter; the runtime does not switch the pose library on equip. | Can shared motion and a small set of constraints replace many separately published grip-specific rows? |
| Part realization | [Rigged character format](../../crates/ambition_sprite_sheet/src/character/rigged.rs) and [part-set reader](../../crates/ambition_render/src/rendering/actors/rigged/part_set.rs) separate part draws and transforms. | Which track names, insertion points and part boundaries need to remain stable across equip changes? |
| Authoring and atlas reuse | [Rig document](../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/rigdoc.py), [part flipbook](../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_flipbook.py), and [part-page sharing experiment](../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_page_sharing.py). The latter compares exact RGBA rasters by size and digest and packs common and private pages. | Can independent anatomy and equipment assets reuse parts and atlas pages while preserving the required draw order? |

The [part-first publication plan](../planning/engine/part-first-publication.md)
and [semantic parts and ragdolls](../planning/engine/semantic-part-rendering-and-ragdolls.md)
own existing publication and part-identity concerns. Do not create a second
source of truth for these contracts. The [asset authoring and delivery](asset-authoring-caches-and-delivery.md)
and [asset addressing and profiles](asset-addressing-runtime-profiles-and-publication.md)
related-work pages cover broader content delivery.

One important boundary: the rendered item position is not a damage volume.
The weapon-pose documentation distinguishes visual contact from live move
windows and body-local hit regions. Sharing or fitting motion does not prove
that collision and damage are correct. Gameplay must not read a presentation
texture or interpolated render pose as the authority for a simulation result.

## 2. Terminology and separations

The names in this table describe responsibilities, not proposed Rust types.
The systems below use different words for some of the same responsibilities.

| Term | Meaning in this comparison |
| --- | --- |
| Equipment slot | A gameplay relation that permits or excludes items, such as a worn head item. |
| Rig / motion track | A named moving part or transformation channel, independent of its image. |
| Socket | A named coordinate frame or contact point on a body, item or mount. |
| Render slot / attachment | A place in the appearance composition, and the art that occupies it. |
| Appearance map / skin | A mapping from stable render identities to selected art, including visibility changes. |
| Fit profile | The geometry and rig requirements that determine which body can use an item. |
| Pose family | Motion with common intent and constraints, such as a one-handed cut or a two-handed thrust. |
| Coverage | A rule that hides, replaces, clips or changes other art when an item is present. |
| Corrective | Additional geometry, pose or ordering data for an interaction that independent parts cannot represent correctly. |

One equipment slot can supply several render attachments. One socket can
serve multiple item designs. The item's gameplay identity must not become a
part index in a specific atlas. A render slot is also not the same as a
mechanical depth plane, an entity's position, or its room membership.

## 3. Separate the motion from the art

### Wido: body parts and frame timing

Clément Pavageau (2015) describes how the Wido team made separate body parts and
changed their rotation or scale to make animation frames. The team tested
how many frames each action needed, then adjusted the timing of the
keyframes. The article shows a jump and a forward roll. Use these examples
to study the sequence of poses and the time between them.
[The characters animations](https://medium.com/wido-rifts-of-destiny/19-the-characters-animations-29a457520d3e)

### Spine: slots, skins and attachments

The [Spine skins guide](https://esotericsoftware.com/spine-skins) and
[runtime skins guide](https://esotericsoftware.com/spine-runtime-skins) describe
skin placeholders. At runtime a skin maps a slot and placeholder name to an
attachment. Animations can select the placeholder rather than the particular
image. Multiple selected skin contents can form an appearance. A skin can
also group several attachments, and include bones and constraints.

This is close to Ambition's moving parts. A cuirass can supply a chest plate,
back plate and two shoulder plates while sharing the body's motion. An
animation need not name the iron cuirass. It must preserve the semantic
attachment identities that let the cuirass find its tracks.

**Limit:** A mapping is not a fitting algorithm. An attachment that does not
match the rig, pivot or deformation requirements will still look incorrect.
Spine's approach also does not imply that all skins can share one texture or
one draw call. See Section 7.

### Spriter and Unity: explicit replacement and compatibility

The [Spriter Pro 1.4 manual, Activating and Stacking Character Maps](https://www.brashmonkey.com/spriter_manual/activating%20and%20stacking%20character%20maps.htm)
describes maps that replace or hide sprites and can be active together. This
is a useful precedent for small independent appearance changes rather than
one skin for each complete costume. It motivates explicit conflict resolution
when two maps affect the same part, such as a shirt and chest armor.

The [Unity 2D Animation 9.0 Sprite Swap documentation](https://docs.unity.cn/Packages/com.unity.2d.animation%409.0/manual/SpriteSwapIntro.html)
uses libraries of categories and labels, with resolvers that select sprites.
For skeletal animation, it requires matching skeletons for the swapped
sprites. It also describes conflicts when different animation clips both
control the sprite selection. The equivalent issue in Ambition is authority:
which choice comes from the pose, which comes from equipment, and which
comes from anatomy or an authored exception? Establish one resolution rule.

### LPC: the cost of a frame-based compatibility standard

The [Universal LPC generator](https://liberatedpixelcup.github.io/Universal-LPC-Spritesheet-Character-Generator/)
combines selectable body and clothing art, filters for supported animations,
and exports both complete sheets and split assets. Its
[repository README and terminology](https://github.com/liberatedpixelcup/Universal-LPC-Spritesheet-Character-Generator/blob/master/README.md)
record that later extensions added body bases and animation types that some
older assets do not support.

This is direct evidence of a maintenance cost, not just a storage cost. An
item compatible with one set of frame layouts may need new art when another
body or motion is added. The standard allows modular pixel-art authoring,
but a new animation can add work across the wardrobe. Ambition can use this
as a baseline comparison. Where rigid parts or deformable geometry suffice,
new motion should not require new raster art for every compatible item.

## 4. Held items, motion families and contact constraints

### Diablo II: composited animation and weapon classes

[OpenDiablo2's COF decoder](https://github.com/OpenDiablo2/cof) is a third-party
reimplementation, not Blizzard's internal implementation. Its
[`cof.go`](https://raw.githubusercontent.com/OpenDiablo2/cof/main/cof.go)
decodes direction and frame counts, speed, layer records, frame events and a
priority table indexed by direction and frame. Each
[`CofLayer`](https://raw.githubusercontent.com/OpenDiablo2/cof/main/cof_layer.go)
contains a composite type and weapon class. This is source-level evidence for
a layered animation description with weapon-dependent information and dynamic
order. It is not evidence that the original game used skeletal retargeting or
shared individual rigid weapon rasters.

For Ambition, the useful distinction is item design versus motion class.
Swords, hammers and axes may share a one-handed cut if their handle geometry,
reach and desired action are compatible. A long spear needs different contact
and clearance from a short sword. A guard pose, thrust or two-handed cut may
use a different motion family, without requiring one full animation library
for every individual weapon.

### Retargeting: preserve the contacts, not only the joint angles

Michael Gleicher, *Retargetting Motion to New Characters*, SIGGRAPH 1998,
pp. 33–42. [DOI](https://doi.org/10.1145/280814.280820),
[author's publication page](https://graphics.cs.wisc.edu/Papers/1998/Gle98/).
The method adapts motion between figures with the same articulated structure
but different segment lengths. It uses constraints and spacetime optimization
to preserve significant properties of the original motion.

[Unreal IK Rig Retargeting](https://dev.epicgames.com/documentation/en-us/unreal-engine/ik-rig-animation-retargeting-in-unreal-engine)
provides an engineering precedent for mapping limb chains between rigs with
different bone names, counts or orientations, and optionally preserving hand
and foot contacts.

These references do not require Ambition to use a full spacetime solver or a
3D skeleton. They show why copying joint angles alone is insufficient. For a
two-handed polearm, choose which pose controls the item, transform its grip
sockets into the body's pose space, and solve both contacts with the correct
elbow branch and wrist limits. If one hand controls the item, the other hand
can target the second socket. A weapon-led action can instead give both hands
targets. The method must handle unreachable contacts, changes of grip,
release, and floor clearance. Measure contact error throughout the interval,
including interpolated frames. Do not silently stretch an arm to reach an
incompatible weapon.

Retargeting should preserve intentional differences in motion. The troll's
hunched gait, the dwarf's short stride and a giant's heavy swing are not
errors to remove. Shared intent and contacts allow different motion profiles.

## 5. Wearable items, fit and occlusion

### Terraria: ordering depends on the pose and the equipped item

The [tModLoader `PlayerDrawLayers` reference](https://docs.tmodloader.net/docs/stable/class_player_draw_layers.html)
and [layer definitions in the 1.4.5 branch](https://github.com/tModLoader/tModLoader/blob/1.4.5/patches/tModLoader/Terraria/DataStructures/PlayerDrawLayers.tML.cs)
show a practical character composition system. There are separate draw layers
for back hair, headgear, accessories, the arm over the item, and front and rear
mount art. The held item can move among different locations in the draw order
according to the selected weapon-order policy. A robe can suppress the usual
leggings layer.

This is a closer precedent than a global list of equipment slots ordered by
fixed numeric depth. A shield can cover a torso from one view but be behind it
from another. An item can be behind some fingers while remaining in front of
the palm or body. A mounted character also occupies a position within another
appearance. Keep local composition distinct from world order, as the existing
[presentation-order plan](../planning/engine/presentation-order-and-25d-rendering.md)
already requires.

### Starbound: explicit hair masks and segmented clothing

The community-maintained [Starbounder armor format reference](https://starbounder.org/Modding:Items/Armors)
describes frame maps and aliases, separate chest and sleeve images, and a
headgear mask that controls which hair pixels remain visible. The documented
mask affects hair, not arbitrary face or body geometry. This is a useful
specific technique, not a universal clothing solver.

A helmet over a braided hairstyle is a good Ambition test. A simple hat may
only need an attachment; a close-fitting helmet may require hair coverage;
a closed helmet may replace or hide face and ears. Horns, protruding ears,
large beards and braids can require different fitted geometry, not just a mask.
Clipping hair that physically intersects a helmet is not always equivalent
to tucking it inside the helmet.

### Cataclysm: DDA and Flare: appearance follows state

[Cataclysm: DDA's tileset reference](https://docs.cataclysmdda.org/TILESET.html)
documents overlay identities for worn and wielded items, mutations, effects
and movement modes, optional variants and overlay ordering. Its
[sprite contribution guide](https://github.com/CleverRaven/Cataclysm-DDA/wiki/New-Contributor-Guide-Sprite)
separates an item's world, worn and wielded representations. An equipment
item need not have one image that serves all uses.

[Flare's attribute reference](https://github.com/flareteam/flare-engine/wiki/Attribute-Reference)
defines `render_layers.layer` as an ordered list of slots for a direction and
`animation_slots.slot` as an animation assignment for an enemy or NPC.
This supports the distinction between appearance composition and the existence
of a player inventory. Fixed-costume NPCs should not require a separate
presentation implementation from characters that can change clothes.

### OpenMW and DRAPE: compatibility and body-dependent fit

[OpenMW-CS character tables](https://openmw.readthedocs.io/en/stable/manuals/openmw-cs/tables-characters.html#body-parts)
describe separate character and wearable body parts. Its
[race documentation](https://openmw.readthedocs.io/en/stable/manuals/openmw-cs/tables-characters.html#races)
also describes an alternate animation set and equipment restrictions for
beast races. Compatibility limits are a valid design tool when anatomy differs;
that is preferable to pretending all hats fit all heads.

Peng Guan, Loretta Reiss, David A. Hirshberg, Alexander Weiss and Michael J.
Black, *DRAPE: DRessing Any PErson*, ACM TOG 31(4), article 35, 2012.
[DOI](https://doi.org/10.1145/2185520.2185531),
[project and abstract](https://is.mpg.de/en/publications/drape2012).
DRAPE learns clothing deformation from physics-based simulations and separates
variation due to body shape from variation due to pose. The resulting
factorization approximates cloth behavior rather than reproducing all physics.

Ambition has procedural anatomy and garment geometry. It can investigate a
simpler separation: fit a garment to a body profile, then deform or articulate
that fitted garment with the pose. A broad dwarf breastplate can share its
design with a human breastplate but use different fitted outlines. The fitted
geometry can be generated at publication or on demand. A close-fitting sleeve
needs joint-aware deformation or replacement geometry; a long robe needs
additional motion and coverage. DRAPE is evidence for the separation, not
proof that a particular 2D fitting method will work for arbitrary creatures.

### Composition operations to distinguish

| Operation | Example | What it must preserve |
| --- | --- | --- |
| Attach rigid art | Hat, backpack, held axe | Socket and transform; no baked animation copies. |
| Add articulated art | Pauldrons, hanging pouches | Parent tracks, moving seams and local depth. |
| Substitute a part | Gauntlet, boot, sleeve | Joint continuity, dimensions and contact geometry. |
| Suppress or mask art | Hair under a helmet | Correct coverage in the active view and pose. |
| Deform a surface | Robe, cape, flexible garment | Shape, joint correspondence, silhouette and temporal continuity. |
| Add a corrective | Thick glove around a wide handle | Specific interaction, without unrelated combinations. |

These are distinct operations, but do not necessarily require six separate
runtime subsystems. Their requirements provide tests for a common composition
model. No combination should depend on a fragile naming convention or
accidental drawing order.

## 6. View-dependent cartoon art and sparse deformation

### Live2D Cubism: factor independent controls

The [Live2D Blend Shape manual](https://docs.live2d.com/en/cubism-editor-manual/blend-shape/)
represents shape changes relative to a base and describes avoiding multiplication
of parameter combinations. The [parameter documentation](https://docs.live2d.com/en/cubism-editor-manual/parameter/)
recommends consistent parameter IDs to share motion across models. The blend
shape manual also warns about simultaneous changes to the same properties.

For example, 5 head directions, 8 mouth shapes, 3 eye states, 5 brow shapes and
3 cheek states produce 1,800 enumerated combinations. Separate controls have
24 listed states before corrections. This is a count of control states, not a
claim about image count or byte cost. Head rotation changes the projection of
the mouth and eyes; independent shape changes are only an approximation.
Store interactions where they are necessary, such as a smile in extreme
profile. Do not create a complete table for every independent parameter.

### 2.5D cartoon models: authored views without a conventional solid model

Alec Rivers, Takeo Igarashi and Frédo Durand, *2.5D Cartoon Models*, ACM TOG
29(4), article 59, 2010. [DOI](https://doi.org/10.1145/1778765.1778796),
[MIT author-manuscript record and abstract](https://dspace.mit.edu/entities/publication/5f707aa6-c1ee-4d0b-aa5e-06916c13a971).
The work uses vector drawings of a cartoon from several views to construct a
representation that synthesizes intermediate views. Its stylized appearance
need not correspond to a physically possible 3D solid.

Tsukasa Fukusato and Akinobu Maejima, *View-Dependent Deformation for 2.5-D
Cartoon Models*, IEEE Computer Graphics and Applications 42(5), pp. 66–75,
2022. [DOI](https://doi.org/10.1109/MCG.2022.3174202),
[bibliographic record and abstract](https://pubmed.ncbi.nlm.nih.gov/35544514/).
The work extends this direction with view-dependent deformation that blends
user-authored key-view shapes. It addresses cartoon features whose preferred
projection cannot follow from a fixed real 3D position.

These are relevant to the procedural authoring tool because it can expose
corresponding anatomical landmarks, contours and surfaces instead of inferring
all correspondence from rendered pixels. The question is whether a compact
representation can preserve the current authored side and three-quarter views
and synthesize intermediate views of both body and equipment. It must also
handle changes of visibility and contour topology; linear interpolation of
arbitrary raster pixels or non-corresponding curves is not a solution.

A possible decomposition for investigation is:

```
shape + fit + articulated pose + view -> projected appearance
                                     + necessary local corrections
```

A weapon or garment should use the same viewpoint and body pose as its owner.
It may have its own view-dependent shape, depth relation or corrective. A
2D backend can select sparse prepublished view art; a 2.5D backend can evaluate
spatial geometry with view-dependent deformation. They need not share the same
low-level representation. They do need compatible semantic contact, attachment
and coverage contracts. This is a design inference from the references, not
an implementation already present in either backend.

The paper comparisons here are based on the linked abstracts and publication
records. A full algorithm review, including their view correspondences,
visibility handling and limits under articulation, is still required before
selecting a method or estimating its cost.

## 7. Storage, residency and rendering cost

### Storage growth

Let `B` be the number of fitted body profiles, `V` the number of authored
views, `F` the total number of sampled poses across all clips, `S` the number
of independent equipment slots, and `n_i` the options for slot `i` (include an
empty option when the item is optional). For a fixed compatible set, the
number of complete outfits is `product(n_i)`. The following are approximate
counts of independently stored appearance records, not bytes:

| Representation | Count under simple uniform assumptions | Remaining cost |
| --- | --- | --- |
| Fully baked character flipbooks | `B * V * F * product(n_i)` | Complete image sequences and packing overhead. |
| Layered equipment flipbooks | `B * V * F * (1 + sum(n_i))` | Body sequence plus per-item sequences. Shared identical frames can reduce this. |
| Articulated raster parts | `B * V * (P_body + sum(P_item * D_item))` plus shared motion records | Each item has parts and necessary deformation states. A single rigid part can have `D_item = 1`; flexible items can need more. |
| Parametric geometry and materials | Source models and sparse fit/pose/view corrections, plus shared motion | Geometry evaluation, tessellation, texturing, visibility and caches. There is no universal count formula. |

`P_body` counts the body's reusable parts and `P_item` is the number of parts
for each item; the last sum is over non-empty individual items. The articulated
estimate assumes the same number of views for each part; real parts can share
some views or require more. Shared motion can depend on the body profile and
pose family. It is not necessarily one motion table for the entire cast.
Cross-slot interactions can add correction records. If every item requires a
special correction for every pose and every other item, the product returns.
Avoid that case by defining fit and coverage contracts, limiting incompatible
combinations, and storing sparse exceptions.

Illustration for one fitted body, four slots with ten non-empty choices each
and no empty option in this example, five views, and 20 clips of 12 samples:

| Quantity | Count |
| --- | ---: |
| Complete outfits | 10,000 |
| Complete baked character frames | 12,000,000 |
| Item flipbook frames, plus base body frames | 48,000 + 1,200 |
| Item view bundles, before parts and deformation states | 200 |

A view bundle is not a single image. It can contain several rasters and
metadata. The counts assume all choices are compatible and all frames are
separate; they are not measured Ambition results. Some views may have fewer
motion samples. Color remapping or a shared palette can sometimes remove the
need for duplicate rasters, but not if shading or silhouette differs.

### The cost of drawing modular characters

[Unreal Engine's modular character guide](https://dev.epicgames.com/documentation/unreal-engine/working-with-modular-characters-in-unreal-engine)
compares a leader pose, separate copied poses, and runtime mesh merging. Pose
sharing can avoid duplicate animation work without eliminating component draw
cost. Merging reduces draw cost at a cost in setup and available features.
This is a 3D example of a trade-off between flexible parts and consolidated
render products, not a measurement of Bevy or Ambition.

The [Spine Unity runtime guide](https://esotericsoftware.com/spine-unity-main-components#runtime-repacking)
describes repacking used texture regions to reduce material switches, destroying
previous repacked textures, and loading atlas textures on demand. Those are
important warnings: reducing published disk assets does not necessarily reduce
peak resident memory, and making a private atlas for every unique outfit can
reintroduce the combinatorial problem in the cache.

Ambition already has a [part-page sharing experiment](../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_page_sharing.py).
It compares full published page cost with shared and private pages and checks
that packed rectangles preserve exact RGBA samples. The next comparison should
include many individuals and items, not assume that a two-form experiment
establishes a general wardrobe system.

Distinguish these costs in measurements:

* Source and shipped bytes, including metadata, atlas padding and duplicate
  texture regions; count unique content, not only filenames.
* Decoded CPU pixels, GPU allocation, mip levels, resident shared and private
  pages, and peak memory during upload, fitting or repacking. Uncompressed
  RGBA8 without mip levels costs `4 * width * height` bytes per page; PNG size
  is not a measure of this allocation.
* Authoring and publication time, peak worker memory, and incremental rebuild
  scope after changing a single item or motion.
* Animation evaluation, contact solving, draw submissions, texture switches,
  GPU time, and worst-frame latency. Account for overlapping parts and views.
* Cache hit rate, eviction, and memory after repeated equip/unequip and after
  unloading rooms. Distinguish a shared image handle from a shared GPU page.

Do not set numeric budgets from these references alone. Measure the existing
part renderer first, with the same character population, animation demand,
quality tier and camera conditions as each prototype. Android and web memory
and frame-time costs are particularly important. A renderer may choose to merge
rigid art, but an optimization must not remove a boundary required for
independent equipment replacement. Measure the cost of preserving that boundary.

## 8. Cases that should inform the planning document

The following are proposed evaluation cases, not a task queue. They cover
separate failure modes and do not presume a final data model.

| Case | What success must demonstrate | What to measure or inspect |
| --- | --- | --- |
| Dwarf exchanges a hammer, sword and spear | The same individual uses compatible pose families and holds the actual item. A two-handed grip stays on the handle. | Hand-to-socket error, elbow branch, ground clearance, motion continuity, added asset bytes for a new item. |
| Helmet over braided hair | Open and closed headgear cover the correct regions; removing it restores the original hair. | All views, mask/geometry seam, hair and beard visibility, no per-hair/helmet full-character sheet. |
| Oni equips a helmet and cuirass | Horn placement and body width affect fit. Incompatible gear is rejected or gets an explicit alternative. | Chirality, horn clearance, shoulder movement, shared versus fitted parts. |
| Human, dwarf and troll use a common armor design | The design is recognizable but follows each character's anatomy and posture. | Joint seams, visible gaps, fit generation cost, authoring edits per new body profile. |
| Shield and asymmetric sash during a turn | Correct anatomical side survives the front, rear, profile and mirrored views. The shield crosses the body's order when necessary. | Depth transitions, no sudden mirrored identity changes, no alpha seam or sorting flicker. |
| Witch walks and crouches in a long robe | Flexible garment motion follows multiple joints and preserves the cartoon silhouette. | Knee visibility, hem and body intersection, sparse correction count, interpolated motion. |
| Knight rides a horse | Two independent rigs compose with seat, hand and stirrup contacts and the correct front/rear layers. | Contact error, rider/mount motion independence, dismount and portal/view transitions. |
| Crowd with many unique and repeated outfits | New items and individuals do not create a full baked atlas for every combination. | Cold and warm loads, peak and steady CPU/GPU bytes, cache eviction, draw cost, frame time. |
| Same scene in 2D and optional 2.5D | Common semantic pose and equipment state, without changing simulation outcomes. | Contact and occlusion in each renderer, viewpoint transitions, visual parity where intended, rollback/headless invariants. |

Useful correctness tests include left/right identity, deterministic resolution
of competing coverage rules, stable part names through publication, and exact
restoration of an appearance when removing an item. Include interrupted
attacks and equip changes during transitions. A cache key must include all
inputs necessary for correctness; a cache entry must not become simulation
state. A visual fallback must not alter custody, combat or collision.

## 9. Findings and remaining design pressure

The external systems establish that motion/appearance separation, layer maps,
per-pose ordering, compatibility profiles, contact-aware retargeting and sparse
shape corrections are established techniques. The more specific opportunity in
Ambition is to exploit procedural source geometry to fit and generate reusable
parts rather than author every pair of body and garment by hand. Whether that
opportunity reduces actual storage and cost is an empirical question.

The comparison changes the questions for the future plan:

* Resolve gameplay equipment, appearance selection, motion intent and geometry
  fitting separately. Use existing state and part identities where they have
  the right meaning.
* Do not require all characters to use one skeleton or all equipment to fit all
  bodies. Define compatibility and preserve species-specific motion and art.
* Treat view dependence, contact and coverage as primary representation
  requirements. A fixed draw order and a texture swap are insufficient alone.
* Share art at the part and material level before considering per-outfit
  repacking. Evaluate bounded cache behavior and incremental publication as
  well as package size.
* Prefer a common semantic interface to the 2D and 2.5D presentations over a
  mandatory shared low-level asset format.

No architecture decision or implementation change is made by this page.
The remaining work is to decide the minimum stable attachment and fit contract,
what motion data must remain available after publication, whether contact
corrections are evaluated at runtime or prepared ahead of time, how local
visibility constraints compose, and which publication boundaries must be
protected from merging. The prototypes above should supply evidence for those
decisions before extending the system to the whole cast.

## Source notes

All external links in this page were checked on 2026-12-02. The Spine,
Spriter, Unity, Live2D and Unreal manuals describe their own products. The
LPC, Cataclysm: DDA, Flare, tModLoader and OpenMW sources are public project
references. OpenDiablo2 is a reverse-engineered format implementation and
Starbounder is a community modding reference. The academic references provide
publication metadata and the cited methods at the level described in their
abstracts. This survey does not audit licenses for code, art or runtime
redistribution, does not benchmark external engines, and does not propose
copying their implementation. Recheck the original source and terms before
adopting any specific code or asset format.
