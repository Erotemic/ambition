# Render, animation and VFX — Engine 1.0 program

**State:** OPEN. The built-in semantic presentation road and the body-owned
drawable schedule are built. Selected work now includes shared appearance
order for the cart/body/effect customers and optional Bevy 3D presentation
beside the current 2D tools. Other emitters/providers still need a real effect.

## Scope

This page owns the boundary between simulation facts and visible presentation:

- sprite animation and authored visual clips;
- one-shot VFX;
- persistent body/world presentation derived from semantic state;
- procedural particles and optional richer providers;
- body-owned drawables such as hit flash and status clocks;
- portal-aware presentation;
- presentation quality policy;
- multiview and confirmed/external-effect constraints.

Asset preparation, quality-tier materialization, residency and first-use hitches
are owned by [`asset-preparation-and-residency.md`](asset-preparation-and-residency.md).
Runtime/frame-cost measurement is owned by
[`performance-and-iteration.md`](performance-and-iteration.md).
Characters drawn from reusable parts (transform flipbooks, on in the shipped
game) are owned by
[`runtime-rigged-sprite-animation.md`](runtime-rigged-sprite-animation.md).
Per-live-room drawing (each entity drawn in its own live room's band and view)
is owned by [`open-world-runtime-and-residency.md`](open-world-runtime-and-residency.md)
("The view half").

Selected 2026-11-21: [presentation order and optional 2.5D rendering](presentation-order-and-25d-rendering.md)
owns scene placement, named local slots and the second concrete rendering
consumer. Fix the cart in the current renderer first. Mechanical `DepthPlane`,
room visibility, appearance order and mesh thickness retain separate meaning.
Gameplay remains 2D and independent of either installed renderer.

[Generic ignition presentation](ignition-presentation.md) draws fire from
the current body frame. Content bindings and admitted Rhai requests use
the same effect. See the [authoring recipe](../../recipes/preview-ignition.md).

## Authority contract

### Simulation says what happened

Gameplay/domain code publishes semantic facts or requests. It does not depend on
particle entities, sprite materials, view-local clipping pieces, render layers,
or provider-specific components.

A visible host may omit the presentation consumer without changing simulation
outcome.

### Presentation owns representation, never gameplay state

Presentation may create, update and remove derived entities freely. Rewinding or
changing views may rebuild those entities from current semantic state.

Do not put ordinary render/VFX entities into rollback state merely to make them
survive a rewind.

A character- or weapon-specific look is legitimate authored vocabulary (Q42,
2026-10-04): the gauntlet fireball keeps its bespoke sprite
(`GAUNTLET_FIREBALL_VISUAL`, registered in `game/ambition_content/src/projectiles.rs`)
and is not collapsed to the catalog energy ball. It still travels the ordinary
projectile road (`RangedActionSpec::with_visual`); bespoke art never earns
bespoke simulation.

### One-shot and persistent presentation have different lifetimes

A one-shot request carries enough information to draw one effect.

A persistent visual needs:

1. stable semantic ownership (`PresentationOf` or an equivalent domain fact);
2. reconciliation from semantic state;
3. an explicit presentation lifetime/retraction rule.

Do not force persistent sources into a growing one-shot `ParticleKind` enum.

### Body-owned drawable geometry has one finalization boundary

Every body-owned drawable that a late consumer reads (the folded meshes, the
portal carry) must publish its **current-frame geometry/appearance** before
that consumer runs:

```text
body-owned drawable producer/update
    -> body-owned drawable geometry finalized
    -> folded meshes / portal carry
    -> draw
```

The boundary is the `BodyOwnedDrawableSync` set (`ambition_render::rendering`).
`folded_mesh::FoldedMeshSync` runs after it. A new body-owned drawable writer
joins the set. Do not order a new overlay against concrete foreign systems.

The selected appearance-order work adds an explicit earlier dependency:
resolve placement before part and effect realization. `BodyOwnedDrawableSync`
contains those writers; membership in the set alone does not order them.
Keep the finalization-to-folded/carry edge. Carry eligibility must also stop
depending on a drawable's numeric z when logical order lowering replaces it.

### A portal window is over the play plane

A portal's window replaces everything under it with the world the viewer will
see after crossing (PORTAL-CONE-LAYERING, 2026-11-13). It draws at
`PORTAL_WINDOW_Z` (`WORLD_Z_FX + 9`): over every drawable of the room's plane
(blocks, scenery, doors, signs, bodies, effects, nameplates and bars) and under
the atmosphere in front of it (front motes, the foreground parallax, the
daylight veil). One rule for every drawable: none is composited per pane.

That hides no near-side body. The window mesh is the wedge from the aperture
face back into the host surface, so a body on the viewer's side is outside it
whatever its z. The part of a body past the face is under it, and the carry
draws that part out of the exit, where the window's capture sees it.

Before 2026-11-13 the window drew at 9.5, under the cast, and a far-side
compositor redrew each body behind a pane as the part of it the opening did
not cover. It saw only bodies, so a door, a sign or a nameplate behind a
window drew a second copy over it; it is retired with the rule above.

`DeclaredFrame` is the reusable road for non-Sprite presentation that can be
reconstructed from a texture/UV/size/anchor/tint description.

### Quality is presentation policy

Visual quality may alter particle counts, expensive shaders, texture tiers,
trail density and similar visual cost, and may in time select a cheaper
implementation of a presentation-only system. Gameplay and simulation never
depend on the highest-fidelity presentation (Q84, see
[`asset-preparation-and-residency.md`](asset-preparation-and-residency.md#quality-is-a-presentation-policy-q84)).
How readable a reduced tier must be is set per product: a potato sprite may be
humorously small (Q69), and a UI product such as a portrait must still do its
job (Q84).

FX sheet tier selection now follows the shared quality authority. The narrow prop
loader that explicitly requests full-resolution art is an authored exception,
not an omitted quality road.

### Reference frames are explicit

Gravity-relative, surface-relative, facing-relative and world-fixed effects must
receive or derive the correct semantic frame. Do not reconstruct orientation
from world axes after the authoritative producer has lost that information.

### Providers are demand-driven

The built-in authored-sprite/procedural path is the default.

Do not add a universal VFX backend trait or a third-party particle dependency in
advance. A second provider must first have a concrete effect the current road
cannot express adequately on the supported targets.

## Current implementation state

The current engine already has:

- authored sprite effects and generic action FX;
- built-in procedural particle fallback;
- presentation quality/budget policy;
- explicit body-presentation ownership (`PresentationOf`);
- portal candidate publication and per-pane clipped pieces;
- non-Sprite frame declaration through `DeclaredFrame`;
- hit-flash presentation using the non-Sprite portal road;
- a generic body-clock read model and visible clock presentation;
- shared render-basis logic for sheet-authored player/actor sprites.

Player and actor presentation share one render-basis authority. A
presentation basis is chosen once, and only when the authored answer is
available: a sheet-backed presentation is final only once `BodyPoseView` exists;
before that the body is drawn provisionally. `capture_mary_o` in a headless
environment renders placeholder rectangles (no decode demand), so it cannot
validate a binding fix.

Normal presentation writes its desired visibility each frame, and portal
resolution reasserts `Hidden` after every other writer while a hide reason
stands. Witnesses: `a_clock_bar_is_composited_on_its_first_frame_and_follows_its_body`,
`a_flashing_silhouette_is_back_the_frame_its_body_returns_to_the_near_side`.

## Current work

### R3 — persistent emitter reconciliation, only with a real customer

When a semantic source needs a persistent particle/emitter representation:

- simulation owns source existence and parameters;
- presentation reconciles provider entities;
- removal follows source lifetime;
- rewind may rebuild representation from source state.

Do not create this abstraction without a current persistent source.

**First customer (2026-10-17): procedural lightning, then rays.** Jon asked
for an engine that can do procedural lightning: "a force lightning sort of
feel" and "a DBZ super saiyin 2 power lightning that can be a sort of power
up aura". Then: "The presentation should be separate from the attack
itself. And for portals, it should not be structurally possible to add
something into the game that doesn't work with portals." And: "we will add
different types of line or poly-line based moves and effects (e.g.
lasers)." What is built:

- **A ray is an attack** (`ambition.combat.held_ray`, `HeldRay`). The
  module gives a start, a direction, a reach, a width and a look name. The
  combat adapter casts it with `trace_through_apertures`: it stops at the
  first wall, goes through the pairs it enters, and its length is that
  distance unfolded. It is then an ordinary world hitbox, a band from its
  start, carrying `RayStrike`. The resolver cuts it through the portal pairs
  as it cuts any volume (`PortalPassages::pieces`). Its portal handling is
  therefore everyone's, not its own.
- **The look is presentation**, by name (`lines::LineLook`: the lightning
  looks, `laser`). It is drawn from the ray's published geometry
  (`CombatGeometryView`, `CombatRayView`). A new ray attack is a ray plus a
  look; a new look is one `LineLook` arm.
- **A decoration is a look with no attack**:
  - `ambition.feedback.lightning` / `lightning_aura`, lowered to
    `VfxMessage::Lightning` / `LightningAura`;
  - leased by key: asked again it holds and follows, unasked it fades;
  - nothing of it is in rollback.
- **CPU-built planar line/effect meshes use the shared folded writer**
  (`folded_mesh::FoldedMesh`). Their producers publish unfolded world-space
  triangles. The writer then:
  - cuts them where the room's pairs cut a volume and carries each part out
    of the other end (the same `pieces`, so the drawn line is where the ray
    hurts);
  - cuts out of each pane what is behind it from the viewer (`behind_pane`,
    the far-side rule for sprites).

  So a line effect cannot be added that ignores portals. The optional 3D
  adapter owns its separate mesh realization and joins portal capture/clip
  support through the [presentation composition plan](presentation-order-and-25d-rendering.md).
- **Quality:**
  - with no screen-shader budget, or on Android, only the white core is
    drawn: no halo, forks, aura or contact light;
  - the fork and arc counts follow the particle `spawn_rate_scale`;
  - a ray's core is drawn on every device: it is the tell.
- **Wolfenstein:**
  - the galvanize: three rays from the ceiling, `strike` look;
  - the arc lash: one ray from his neck, `force` look;
  - decorations: the transition bolt, the neck-bolt crackle, and the aura
    while he charges and while he is unleashed.

Open:
- a player power-up wearing the aura (the decoration ports are offered in
  `boss_conduct` only);
- the coils arcing into him at the throne;
- sprite and particle FX (`fx.rs`) are not yet on a structural portal road.

### R4 — optional rich provider, only after a capability failure

Reopen a provider spike only when a named effect cannot be expressed reasonably
by authored sprite + built-in particle presentation. Compare platform support,
compile/runtime cost, ownership and multiview behavior—not screenshot richness.

### R5 — multiview and confirmed external effects

View-local presentation consumes the same semantic state independently. No
camera's presentation entity may become authority for another view.

Irreversible external effects must use the confirmed-frame/netcode contract;
ordinary VFX stays derived and disposable.

## Asset/authoring contract

Effect identities and clips use the same catalog/preparation principles as other
assets. Runtime presentation consumes published clip/frame metadata rather than
maintaining a second hand-written copy of sheet geometry.

If art and collision disagree, establish which semantic coordinate basis is
wrong before editing both code and assets. Measurement tools should report the
logical frame, rendered frame, anchor and final drawable transform together.

### R6 - reconcile semantic screen-field sources by visual ownership

**What landed (2026-10-12):** Mary-O's `reconcile_void_auras` makes the
aura of each visual what its thing is now, each frame and both ways: one
pass over the bodies keyed by (live room, id), so a visual of another live
room of the same definition does not take a void body's field; an aura
follows a sprite's new size; it goes when its body goes or is not void; a
shot's aura follows its view's visual id. Witness:
`ambition_demo_mary_o void_look a_visual_has_the_aura_of_its_own_body_now`;
three poisons (id-only key, no removal, no update) each fail at their own
assertion. On the shipped spawn roads (drawn demo, 1-3), each void body's
visual has its aura: `mary_o_it --features visible`
`each_void_body_of_the_drawn_demo_has_a_visual_with_its_aura`; a body key
with no room fails it. Not done: the many-body scaling curve (the nested scan is gone,
so the cost is one pass over bodies and one over visuals). The text below
is the case as found.

**Real customer (Mary-O, 2026-10-11).**
`game/ambition_demo_mary_o/src/void_look.rs:65-88` scans every body for
*each* `FeatureVisual` without a `VoidAura`: `bodies.iter().any(...)` joins
`FeatureId` strings to the rendered id. In the unmarked case the cost is
O(visuals * bodies) each `Update`. The system adds the marker but does not
retract it when the source brain, bound visual, image size, or projectile
visual id changes. `ward_her_with_the_quasar` already shows the better
pattern: it inserts and removes its ward from current semantic state.

**Contract:** the authoritative body/projectile gives presentation a source
identity, its look/effect recipe and lifecycle. The realized visual declares
which source it presents. Reconcile the resulting `VoidAura`/`VoidWard`
from the current source and current visual size; update, remove or move the
derived effect when binding, form, quality, visibility or room changes. No
render system should search all bodies by a display id for each visual. The
source may be looked up once through a bounded index or an explicit binding.
It must not be a second copy of the gameplay brain table in the renderer.

`crates/ambition_render/src/void_field.rs` already makes the full-screen
pass opt-in per camera. Preserve that path; a theme-specific void shader is
not grounds for a universal field-simulation subsystem. Its current shader
budget is 8 sources and 4 wards per camera (`MAX_VOID_SOURCES`,
`MAX_VOID_WARDS`); excess sources are dropped by distance from view centre.
Specify this loss policy for consumers. Measure the gameplay case where a
ward or relevant aura falls outside the cap before altering its cost or
capacity. Do not silently convert render truncation into simulation logic.

**Tests:** a changed brain and worn form retract an old aura; a changed
sprite size updates its radius; projectile visual replacement removes the
source; two live rooms and two cameras show only their own eligible sources;
no visible host means no shader pass. Measure the body/visual population
curve in the supported visible host. Poison: restore the nested id scan and
show a many-body scaling regression, or leave a stale marker after rebind.

### R7 - full-screen field visibility must match the camera's render layers

**What landed (2026-10-12):** `sync_void_fields` gives a camera only the
auras and wards it draws: `drawn_through` is the renderer's own rule (no
`RenderLayers` is layer 0; `RenderLayers` does not go down to children, so
a thing's layers are its own). Witnesses: `ambition_render void_field`
`a_camera_has_only_the_field_of_the_things_it_draws` (two cameras on two
layers, auras and a ward at one pixel, a layer-0 control) and
`a_camera_that_draws_no_void_thing_has_no_pass`; poison (no layer test)
fails both. Not done: a room-scope filter (live rooms have their own layer
band, so no reuse is known), a quality-tier downgrade case, and nested
visuals (by the rule, a child's own layers decide). The text below is the
case as found.

**Direct code finding:** `crates/ambition_render/src/void_field.rs:158-191`
loops over all `VoidAura` and `VoidWard` entities for each `MainCamera`.
It checks `InheritedVisibility` and viewport projection, but **never**
compares each source's effective `RenderLayers` with those of the camera.
`world_to_viewport` does not express the renderer's layer filter. Two
live rooms can have identical world coordinates but distinct camera
layers, and one room's void could desaturate the other's picture. A ward
from the other room may also suppress the current room's effect. The
shader can therefore contradict the actual visible set of draws even
when there are fewer than 8 auras or 4 wards.

**Fix at the presentation owner:** use the **effective** render-layer
mask of each source/ward and each camera, including the established
inheritance policy, as well as the camera's visibility/frustum test.
Sources that could not render through that camera must not affect its
full-screen pass. A room scope may be a second necessary filter if
layer reuse makes independent live rooms share a layer. Do not add an
app-global `PrimaryPlayer` or compare authored room definitions as a
shortcut. The source-to-visual binding repair in R6 remains separate.

**Witness:** two main cameras with disjoint render layers and two auras
at exactly the same pixel coordinates; each camera receives only its
own aura. Repeat with wards, nested/child visuals, one source becoming
hidden, a quality-tier downgrade and two **instances** of the same
room definition. Poison: remove the layer intersection: both cameras
receive the other room's source. Require the same filter for every
future screen-space effect derived from a world entity; rendering in a
single camera is not enough evidence.

### R8 - portal fragment lifetime and measured render churn

**Current baseline, 2026-11-21:** retained fragment storage is already built.
`ambition_portal2d_presentation::clip_material::ClipQuadPool` reuses entities,
materials and meshes, replacing appearance/geometry assets only when changed.
Carry targets reuse same-size storage and retire idle images plus hidden
bindings. Window rigs update in place. Do not introduce a second retained
reconciler or claim that current carry spawns all pieces every frame.

The October 12 headless measurement observed the now-retired far-side
compositor: 1,200 pieces/material creations in 600 frames, at most four live
materials under ordinary asset lifetime tracking. It established churn,
not a leak or GPU bottleneck. Its implementation and numbers are historical
receipts, not the current work list. The
[November review](../../../dev/reviews/portal-correctness-and-cost-review-2026-11-10.md)
and [composed-image receipt](../../../dev/ambition_dev_measurements/summaries/portal-gnu-limb-render-20261111.md)
record the later independent-family, storage-budget and image-readiness fixes.

**Planned integration:** use the presentation slices in
[one transit, every view](portals-one-transit-for-every-mover.md#delivery-packets),
under the main [portal program](portal-parts-similarity-and-chirality.md):

- A complete per-observer presented chart drives window clipping, source
  capture, viewport density and parallax. Same-room views retain their own
  projections; different rooms cannot share channel-derived private masks.
- Fold ordered accepted crossing maps once, with scene/observer/branch
  lifetime. Continuous transport includes scale and parity; restoration to
  an unmirrored view is an explicitly selected cut/fade/reframe, never angle
  easing or a silent downgrade to Pop. Camera policy does not change input.
- A desired pane, allocated target and completed usable image are distinct.
  Bind only a matching ready picture. Every open window refreshes this frame;
  excess capture demand selects a declared non-view fallback. Stale or never
  rendered textures cannot masquerade as a live view. Retirement invalidates
  pending completions as well as visible fragments.
- Feed a proven complete local image through the existing material cut/map
  path. Keep universal family capture for every other drawable; image-source
  specialization cannot add object opt-in or lose children, gear or effects.
  Preserve independent roots, source depths and physical/art-domain differences.

Keep `BodyOwnedDrawableSync` and the carry's PostUpdate ordering before asset
extraction, camera updates and transform propagation. Reuse of source pixels
is distinct from reuse of placement/cut results: movement may leave appearance
unchanged, while an animation/material edit can change pixels at a fixed pose.
Use the source's existing appearance/dependency facts, not an authoritative
pose cache or a new rollback component. A branch/scene replacement cannot
reattach an old derived image to another live occurrence.

Cost attribution now concerns CPU clip recomputation/mesh uploads, image
demand, redundant raster passes and complete capture storage. Keep the
historical measurements qualified; hardware frame-time improvement remains
to be measured on the selected visible host. The pool's existence is neither
missing implementation nor proof that these other costs are small.

### R9 - debris with material and shape

The [procedural fracture plan](procedural-fracture-and-breakable-props.md)
specifies the proof for native breakage and its presentation.
The [breakable feel and severing follow-up](breakable-feel-and-severing.md)
adds shared source subdivision, a severable cider sign, and separate
components for five plants. Contact drives the debris motion. Long pieces
use a swept capsule proxy and rest on room collision. The
[measurement and capture record](../../../dev/ambition_dev_measurements/summaries/2026-12-04-breakable-feel.md)
lists the desktop evidence and the open listening check.
Accepted hits, stand collapse, and paid consumption now publish the health
change and source in one room effect. Material profiles in the content pack
set the sound and the fragment tuning. A Prop placement can enable breakage
and keep its sprite, flip, and position in the prop draw order. Automatic
pieces sample the displayed image. The crate and seam use authored cuts.
Their published sheets contain the intact frame at each quality tier.

**First slice implemented in `04ccd04f8`.** The Goblin Mob Lab kept each
death pose for the life of the room and ordinary deaths added rigid debris.
Ordinary deaths now use a short accent with a budget for each floor area.
The goblin and raider cast use the `Fade` corpse rule. The renderer draws
remains behind the live cast.

A break publishes the source, contact, tick, and seed in one room effect.
The Sandbox crate and the Elemental Mine seam use the
[breakable prop sheet recipe](../../recipes/adding-an-asset.md#breakable-prop-sheets).
Automatic cuts and authored fragments share the world-space motion and
the texture tier of the prop. The room supplies the current collision
geometry and gravity. A rewind removes pieces and dust made after the
saved tick in that room. The optional `physics_debris` feature installs
the Avian sandbox adapter for hosts that use it.

| Owner | Data |
| --- | --- |
| `ambition_breakables` | Accepted damage, return policy, and the amount a pickup carries. |
| `ambition_platformer2d_items` | Pickup provenance, launch, and collection. |
| `ambition_render::rendering::fracture_pieces` | Source texture samples, admission by room, and mesh bindings. |
| `ambition_platformer2d_physics_debris::motion` | Fragment position, rotation, fade, and retirement. |
| `PreparedPlanarMesh` | The same world geometry for plane and card views. |

The Breakable Props Lab starts in `breakable_wall_lab`. The Votive Mound
has ceramic vessels. The Old Sample Stope has a silver deposit. These
placements use the normal strike, room return, and pickup systems.

**Follow-up.** Use Mother Lode's shell when it needs separately authored
plates. Compare live support queries with the static room copy if an effect
needs a moving surface, gate or slope. Keep rewards and remains that
survive a revisit in game state.

## Acceptance for the first slice

- Show the two breaks in motion at normal camera scale. A viewer can tell
  the wood from the stone by the fragments and their motion. Compare
  breakup, landing and fade for High and Potato from the same events.
- Confirm that hitting and standing on a breakable still use the same
  break publication path. Check that a scripted break can select the
  same recipe. Check equal gameplay results with debris on and off.
- Check room isolation when two rooms use the same coordinates, cleanup
  on room exit, and one rollback across the break. Check the room seen
  through a portal if it admits the effect. Use the existing room and
  rollback fixtures.
- Compare cost and image demand for the first burst and repeated bursts.
  Include a quiet room and a low-capacity target. Change quality during
  play and check the next burst's tier and count. Use these results to
  decide the live body and particle budgets.

## Acceptance

This program is healthy for Engine 1.0 when:

1. gameplay emits semantic presentation facts without importing renderer
   backends;
2. built-in presentation covers common feedback and remains optional for
   headless/minimal hosts;
3. body-owned Sprite and non-Sprite drawables use one finalization -> portal
   publication -> compositing schedule;
4. portal behavior is correct for far-side, near-side, transit, disjoint and
   multi-pane cases;
5. persistent presentation has semantic ownership and explicit retraction;
6. quality changes visual cost without removing essential gameplay reads;
7. any richer provider is justified by a demonstrated missing capability.

## Standing prohibitions

- no global-z portal bandaid;
- no gameplay dependency on renderer/provider entities;
- no per-effect foreign private-system ordering;
- no hidden second copy of authored sprite geometry;
- no third-party provider added because a category called “particles” exists.

## Consequences of the ownership reassessment

Simulation/contact authorities publish facts; presentation interprets them.
Moving banners, camera effects or feel presentation out of combat must preserve
body ownership, clock semantics and the established portal publication order.
The presence of a presentation module inside `ambition_combat` does not make its
state combat-authoritative.

A9's render-absent profile still validates mechanical geometry and can step
simulation. It must not require device sprites merely to resolve hurtboxes or
construction. Asset quality, resident visual revision and authored physical size
remain separate. A new contact handoff under A2 must not duplicate damage policy
in VFX or reconstruct target identity from display strings.

## WATER-HIT-LOOK — reported immersion visual defect

**Open, maintainer playtest 2026-12-13.** Longstanding damage-like shader or
tint on entities in water, visible on wild frogs in the Woods. Cause and affected
render paths are not verified. Inspect the liquid membership facts, material
selection and hit/status presentation lifetimes. Do not assume liquid contact
causes damage or share a visual flag without evidence. Compare the same actor
dry, entering, immersed, leaving, and actually hit, in 2D and 2.5D where
supported. Include a non-frog actor. Acceptance: immersion does not produce a
damage-like effect unless an actual damage/status fact requires it; legitimate
water visuals remain independent, and hit feedback still clears normally.
Collect captures and a targeted regression. Defer until after the opening
progression blocker; no current root-cause claim.
