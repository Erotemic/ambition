# Breakable feel and severing

**Status:** Implementation in place. S1, S2, and S4 verified. S3's listening check remains open because the session cannot receive audio input.
The [measurement and capture record](../../../dev/ambition_dev_measurements/summaries/2026-12-04-breakable-feel.md) lists the evidence and the open checks.
**Source for the initial review:** superproject `02c512ba7c20` (source archive
`ambition-agent-source-20261204T152618Z-02c512ba7c20`). Section 1 describes
the code before the changes.

The [procedural fracture pilot](procedural-fracture-and-breakable-props.md)
owns the existing implementation and acceptance record. This project extends
[R9](render-animation-and-vfx.md#r9---debris-with-material-and-shape). Keep
the pilot's gameplay, ownership, composition, resource, and authoring contracts.
Do not repeat F0-F7 or treat their checked boxes as proof of this new work.

## 0. Task contract

Make ordinary scenery satisfying to strike during exploration. The player
must see the result of the strike on the object, not a generic explosion
with a different color. Grass must look cut, and a wooden sign must be able
to lose its support and fall with the lettering still on it. Pots, glass,
stone, wood, and bone must have distinct responses. Empty props must be fun
without loot, a health bar, global hitstop, or a camera shake.

Deliver the following together:

- A common textured subdivision operation used by production portal clipping,
  fracture, and severing. Retain their different policies and owners.
- A severable sign and all five existing vegetation looks, with recognizable
  pieces and rooted remains. Use the existing artwork and authoring tools.
- Better contact-driven motion, shape-aware ground response, resting debris,
  admission, material tuning, and local sound for ordinary breakables.
- A playable lab and an exploration route that show these changes, with
  measured bounds and inspected before/after motion and sound captures.

A new type, a synthetic geometry test, or an isolated first-frame image is
not sufficient. The implementing agent must run the real game witnesses and
review the results at the normal gameplay camera scale. Tune the effects.
Use this document as the work packet. Improve related defects found at the
same seams when useful. Record unrelated problems rather than expanding the
scope to fix them.

### Standing constraints

Read `AGENTS.md`, the original [task contract and composition
matrix](procedural-fracture-and-breakable-props.md#0-task-contract), and the
[verification recipe](../../recipes/cheapest-sufficient-check.md). Read the
[contact-driven hit presentation](contact-driven-hit-presentation.md) and
[portal parts contract](portal-parts-similarity-and-chirality.md) when you
change those seams. Use the existing part-first publication, content pack,
LDtk, material, and SFX tools. Do not write a new level editor or texture
pipeline. Keep normal prop artwork independent of breakability.

- Damage, rewards, collision, return policy, and gameplay-relevant attachment
  state have native simulation owners. The renderer never accepts a hit or
  grants a reward. Cosmetic debris cannot affect gameplay. Preserve ordinary
  prop opt-in, checkpoint, replay, progression, and paid consumption rules.
- The same room owns one presentation and motion state for all observers.
  2D, 2.5D, split-screen, and portal views use it. Headless and feature-off
  compositions retain their existing boundaries. The cheap motion backend
  is the normal path. Avian is optional; it must not be necessary for good
  grass, sign, or pot destruction.
- Subdivision does not require a new raster texture for each cut or each
  placement. Reuse actual displayed frame data and existing constituent
  part art. Publish extra reusable part art or geometry metadata only when
  the original source cannot express the desired separation (for example,
  overlapping grass blades). Keep quality tiers, pivots, and atlas residency
  coherent.
- Do not add a per-view simulation, a second damage or debris event stream,
  a second clipping algorithm, or a general structural/terrain solver.
  Prefer a small set of composable material, construction, and response
  policies over one handler per prop. No general physics rewrite.

## 1. Source navigation and baseline defects

Recheck the following against the assigned checkout. These are source
findings, not measured gameplay defects or a required list of new API names.

| Concern | Current seam and observation |
| --- | --- |
| Common clipping | `crates/ambition_geometry/src/polygon.rs::clip_half_plane` is generic over the scalar type. Portal material partitioning in `ambition_platformer2d_core/src/frame/thread.rs` and automatic fracture in `ambition_platformer2d_physics_debris/src/partition.rs` already use it. `ambition_portal2d_presentation/src/clip_material.rs::PieceMesh::clipped` has its own double-precision clipping loop and unit-quad UV generation. |
| Texture sampling | `ambition_render/src/rendering/fragment_source.rs::SourcePatch`, `SourceFrame`, `clip_mesh`, and `mesh_of` resolve displayed source geometry, atlas UV, flips, tint, and winding; they overlap the portal mesh operation. `ambition_sprite_fx` already has `sprite_frame_basis` and `anchored_quad_corners`. Keep the dependency direction toward shared presentation/geometry, not toward a consumer. |
| Accepted impact | `ambition_combat/src/events.rs::HitEvent` has `contact`, `volume`, portal `pieces`, `contact_for`, and source identity. `ambition_vfx/src/vfx.rs::BreakMotion::Strike` retains contact and inward direction; `BreakableImpact::blow` retains normalized strength and optional launch. Neither contact alone nor a hit AABB specifies an exact blade cut. |
| Grass | `game/ambition_content/assets/data/fracture_materials.ron` selects `ParticlesOnly` for `fantasy_moor_sedge`, `fantasy_rye_grass`, `hill_wild_grass_tuft`, `jungle_fern_clump`, and `noodle_durum_wheat_patch`. `ambition_render/src/fx.rs` emits generic dust and chips. `update_particles` sets square sizes (except streaks) and adds gravity to world Y. |
| Launch and motion | `ambition_platformer2d_physics_debris/src/motion.rs::DebrisMotion::from_fracture` uses center-based scatter, a fixed upward term of 115 for non-collapse, and a 1.15 s lifetime with a 0.28 s fade. `step` uses a swept ball and angular damping, not shape contact torque. `rigid.rs` uses a square proxy for fracture pieces. |
| Admission | `ambition_render/src/rendering/fracture_pieces.rs::DebrisBudget` and `room_bursts` bound pieces, but a burst consumes its limit before the next one. Admission can stop when the living cap is reached. The default scale 0.75 gives 63 living, 24 new, and 6 per burst if the particle cap permits. These are baseline arithmetic, not measured throughput. |
| Material | `ambition_vfx/src/fracture_material.rs::FragmentTuning` has dust, bounce and spin. The default partition uses the same jittered polygon construction across materials; `fx.rs` requests the same dust/chip counts for a destroyed source. Material sound selection already exists in the content pack. |
| Authored pieces | `fracture_pieces.rs` authored-presentation path sizes and positions trimmed frames with `fracture.bounds`, not the source visual transform. This can disagree with the intact sprite's size, offset, rotation, or scale. The Barrows bone heaps are a direct customer. |
| Partial damage | `ambition_render/src/rendering/fracture_damage.rs::internal_edges` orders by coordinates; `crack_strips` takes the first fraction by HP. Cracks do not start at the accepted hit. Depletion uses height order. |
| Audio and collapse | `ambition_breakables/src/simulation.rs` publishes material destruction audio. The nonfatal material override is limited to the robot slash impact cue; the branch requires a cue. The swept motion step does not emit landing audio. Stand-collapse uses an elapsed support threshold; review local warning presentation before collapse. |

## 2. S1 - Shared subdivision and visual continuity

First consolidate the existing clipping and source sampling operations.
Keep the portal clip's double precision, plane transforms, source-normalized
UVs, winding, empty/degenerate mesh handling, and buffer-lifetime guards.
Use the existing generic half-plane clip where it is sufficient. Do not
replace a robust portal operation with a float-only fracture-specific one.

Move only the common source-frame, textured subdivision, and mesh/pivot
operations to the existing shared presentation layer (inspect
`ambition_sprite_fx` and the planar mesh seams). Keep room lookup, atlas
selection, portal capture/material bindings, physics, and fracture patterns
with their current owners. A common operation must not make a foundational
crate depend on optional gameplay, Avian, or a renderer consumer. Document
why the selected dependency direction is correct. Delete superseded loops
when the migrated consumers work.

The common operation must partition source coordinates and preserve their
texture mapping. A straight cut produces complementary retained and detached
pieces, with independent pivots and the correct initial world positions.
A cut plane is in the source chart, not the observer's screen. Do not treat
transparent pixels as supports or detached material. For nonconvex art,
use the existing convex pieces or component geometry and retain disconnected
parts separately. Do not use fan triangulation of an arbitrary concave
outline. Bound slivers and repeated cuts; reject invalid inputs without
producing NaNs, duplicate geometry, or invisible source loss.

Fix the authored fracture transform at the same seam. Apply trimmed logical
frame offsets to the source's displayed transform, not collision extents.
Use the existing source tier and tint. An authored bone may intentionally
include material hidden under another bone; test visible continuity before
separation, not exact union of hidden pixels.

**Acceptance:** tests exercise atlas subrects, trimming, noncentral anchor,
flip X/Y, reflected and rotated sources, nonuniform scale, multiple planes,
plane-on-edge, empty and near-zero-area pieces. The union of complementary
pieces at the original pose reconstructs the visible source (within a
specified numerical/raster tolerance), with no gap or duplicate interior,
correct UVs and no reversed winding. Real portal presentation and existing
fracture fixtures still pass. Add a production test using the same clipping
operation for a portal, a fracture and a cut. Capture a rotated/offset
Barrows bone heap before and at separation; no size or position jump.

## 3. S2 - Severable scenery and attachment

Separate the way a source comes apart from its material response. A wooden
board can fracture, a post can be severed, and a crate can disassemble while
all three use wood contact tuning. Preserve existing `Automatic`,
`AuthoredCuts`, and `AuthoredPresentation` uses. Add the minimum typed policy
needed for severing. Do not introduce independent mandatory state on inert
props.

Use the accepted attack and recipient chart. Trace a native sword strike
through `HitEvent` and the breakable receiver before choosing the cut input.
If the producer has a swept cutting line/segment and orientation, retain
those facts through accepted reception. A portal-carried hit must use the
admitted piece and mapped trajectory in the recipient chart, once. If an
attack supplies only a volume or a contact, use a documented bounded cut
approximation from the available accepted facts, or the material's normal
fracture/disassembly. Do not claim an exact blade path for an AABB or infer
one from a trail sprite. A miss, rejected hit, or noncutting attack must not
make an unauthorized cut.

Represent attachments with only the source-local geometry/roots or joints
needed by the selected props. A severed region connected to a root stays;
a region with no root becomes a detached piece. If a second post still
supports a sign, do not pretend it lost both supports. Support membership
must not depend on fragment admission or graphics quality. For ordinary
one-hit scenery the retained stump can be a bounded cosmetic remnant keyed
to the native destruction/return state. If a sign remains interactable or
can be cut again with a gameplay effect, its retained shape and support are
native state, with the appropriate save/replay contract. Do not use a
cosmetic mesh to decide collision, navigation, sign text or rewards. Do not
break required route information or progression. Use nonessential signs
for the pilot. Repeated cutting of gameplay-relevant objects and structural
chains beyond these pilot supports are optional extensions, not blockers.

### S2a. Wooden sign

Select an existing nonessential wooden sign or a reusable stand-alone
variant of an existing painter. Inspect `castle_godwin.py::_sign` (board and
two posts), `evil_hamlet_props.py` (hanging bakery sign), and the registered
prop sheets. Do not convert an essential wayfinding sign or every sign
placement to damageable. For the first witness, a one-post sign is enough.
Cut its supporting post at two different heights. The top falls as one
piece with its board, lettering and attached post; the bottom remains on
the ground. Expose fresh wood at the cut, with a small number of splinters.
Use contact-driven translation and rotation. Also show a cut through the
board, which does not automatically detach the entire supported post, and
a noncutting impact that uses an appropriate wood response. The same source
art supplies all these outcomes; no hand-painted sprite per cut height.

**Staged cuts (2026-12-05).** A blade's blow on a `Sever` source cuts it and
the source can stand: `ambition_vfx::sever` holds the law, and
`BreakableFeature` keeps the cuts (rolled back with it). The cut runs along
the move's authored launch direction, or level along the attacker's facing
(the hit event has no record of the blade's own motion). What stands is
weighed by ink (the look's authored post and the board above it, else its
box): the source stands while 30% of its ink does, with at most four cuts,
spending no health and paying no reward, and later blows meet only the
standing part. The cut that leaves less breaks it, whatever its damage; a
noncutting blow shatters only what stands. The renderer draws a standing
source clipped from the published cuts (`SeverCutsView`), sheds each slice,
and splits a cut-off part larger than 28% of the picture as it falls. Open:
a per-move cut direction, so a chop splits a board vertically.

### S2b. Grass and other vegetation

Refactor the existing painters to expose reusable blade/stalk/frond geometry
or component art, local root locations and a meaningful cutting extent:

| Look | Painter under renderer `targets/props/` | Cut response |
| --- | --- | --- |
| `hill_wild_grass_tuft` | `hill_village_props.py::wild_grass` | Tapered clippings, rooted stubble |
| `fantasy_rye_grass` | `fantasy_country_props.py::rye_grass` | Blades and seed-bearing stalks |
| `fantasy_moor_sedge` | `fantasy_country_props.py::moor_sedge` | Bent leaves and seed stalks |
| `jungle_fern_clump` | `jungle_props.py::fern_clump` | Whole or cut fronds, rooted crown |
| `noodle_durum_wheat_patch` | `noodle_terraces_props.py::wheat` | Stalks with seed heads, short stubble |

The intact plant, retained part and severed pieces must derive from the same
botanical definition. Preserve the intact artwork where it works. Separate
blades even if they overlapped in the original raster; a single clipped
rectangular tuft is not an acceptable result. Do not manufacture random green
polygons as the main pieces. Retain their taper, curve, color and seed head
where applicable. Each clipping starts at its original pose. Let it bend
or flutter with damping, air drag and gravity in its room. It settles or
fades without bouncing like a rock. Remove the generic square-chip burst
as the main vegetation effect, including at Potato quality. Use a small
number of recognizable clippings at low quality, not a square fallback.
Intact brush response and subtle wind are useful optional refinements if
bounded and shared with the flexible-motion seam; they are not a new
simulation requirement. Missed sword swings can move a plant cosmetically,
but must not sever it without accepted contact.

**Acceptance:** real native sword hits on the sign and all five looks.
Capture original, first separated frame, mid-flight, landing and retained
remnant. Two cut heights and opposite swing directions must show different
results; the sign's letterforms remain intact on the detached region.
Verify a miss and a noncutting attack. Verify a portal-carried cut in the
recipient's chart and a rotated-gravity case. With no visual admission or
with two observers, gameplay/returns are unchanged. Reset and rollback
remove or restore remnants with their owning source and room. No per-look
Rust branching or bespoke motion loop. Register the minimal reusable
metadata in the existing content/publisher and validate its authoring path.

## 4. S3 - Debris feel and material response

Use the same motion and lifecycle for the S2 consumers, the original
fracture path, and the existing non-breakable debris customer. Do not make
all props use expensive rigid-body simulation.

1. **Launch from contact.** Use the accepted contact and available impulse
   facts, distance to the struck region, piece extent and material. A side
   slash, downward strike, strong impulse, stand collapse and scripted break
   must not all receive the same upward kick. Use coherent seeded variation.
   Heavy stone generally moves less than thin glass for a comparable strike.
   Collapse falls under gravity; a detached sign is not a radial explosion.
2. **Ground contact.** Derive a small support proxy from the actual polygon
   or authored bone/stalk geometry (capsule, oriented box, or bounded convex
   proxy). Use existing collision queries and local gravity. Apply torque
   and energy loss at contact as appropriate; long bones and splinters must
   tumble and settle without obvious hovering or floor penetration. Keep
   cheap sweeps and a documented fallback for unsupported geometry. Preserve
   moving supports, depth lanes and the optional rigid adapter's eligibility.
3. **Lifecycle.** Separate flight, settling, rest, and retirement. Keep
   settled remnants visible for several seconds when budget permits; this is
   a starting point, not a fixed lifetime requirement. Sleeping pieces cost
   little or no motion work. Revalidate when their support changes or moves,
   or retire them predictably; no permanent floating debris. Bound mesh,
   material and source-page retention. Preserve room freeze, replay retraction,
   session teardown and quality changes. Use local gravity for fracture
   accents too; correct the generic Y-only acceleration for the affected
   particle path without changing intentionally screen-space effects.
4. **Admission.** Within the existing total cap, give each feasible recent
   burst a recognizable representative before spending its full share.
   Balance rooms and simultaneous sources; prefer retiring old resting
   pieces to dropping every piece of a fresh break. Budget rooted remnants
   separately as needed, but their presence cannot change gameplay. A burst
   count greater than capacity has a deterministic bounded degradation rule;
   do not promise a piece for every arbitrarily large burst. Prefer actual
   source-shaped pieces to generic colored squares at low quality. Plan once
   per event, not per observer. Avoid mesh/material churn with bounded reuse
   only where the measurements justify it.
5. **Material and construction.** Extend the existing data-driven material
   profiles with the motion, particle, and sound facts the demonstrated
   consumers need. Tune ceramic (curved shards and hard clacks), glass
   (thin angular shards, bright edges and quick scatter), stone (heavy
   chunks and grit), wood (grain-aligned splinters), bone (complete bones
   and clatter), and vegetation (flexible clippings). Use existing authored
   presentation for Barrows heaps and authored geometry where it is a better
   structural description. Keep construction distinct from material. More
   exotic tear/deform policies, metal bending and volumetric fragments are
   not part of the required slice.
6. **Audio.** Reuse the current material strike/destruction cue selection
   and room listening space. Add local, energy/size-dependent landing or
   bounce cues for rigid pieces, with rate limits, coalescing and bounded
   voices. Use the existing procedural SFX authoring path for missing bone,
   ceramic/glass, wood and grass cut/rustle variants; reuse good existing
   sounds after listening to them. A soft cut should not play stone clatter.
   Resolve the nonfatal material response for supported attacks including
   those with no authored cue, while retaining intentional attack-specific
   sound and avoiding duplicate impacts. No extra sound per camera or replay.
7. **Damage and warning.** Reveal cracks from accepted contact along connected
   edges, not coordinate order; keep the plan stable as HP changes. Persist
   the minimum facts needed for reconstructible visual damage after restore,
   without making local debris authoritative. Keep deterministic fallback
   and existing depletion/reward accounting. Retain the intended mining
   order unless an authored policy selects another. Add bounded local
   recoil/strain, dust or creaking before a stand-collapse using its existing
   timer. Do not introduce a second health or collapse timer.

**Acceptance:** a normal slash, heavy strike, downward hit and stand collapse
produce visibly distinct motion without changing gameplay acceptance.
Glass, ceramic, wood, stone, bone and vegetation are distinguishable from
shape, motion and sound (not just tint). A long bone and thin shard land on
thin floors/slopes without obvious clipping and rest under rotated gravity;
use moving-support and removed-support fixtures. In the lab, destroy a row
of ten pots and a mixed cluster in quick succession at normal and low
quality. With feasible capacity, no recent source starves while one source
uses its full burst; report the exact admitted/retired counts. Measure the
quiet and resting costs, hard caps, active and peak allocation, and cleanup.
Show at least two hit locations for progressive damage and verify restore;
show the pre-collapse warning and the actual collapse. Listen to actual
material/collision cues, including overlapping sounds; record the result.

## 5. S4 - Product witnesses and handoff

Extend the existing Breakable Props Lab (`breakable_wall_lab`) rather than
make a second standalone game. Add a repeatable dense-clutter route with
ordinary pottery, glass, wooden crate or sign, bone heaps, a stone coffer,
vegetation, a thin floor/shelf, slope and one stand-collapse fixture. Use
existing Barrows props and the existing Votive Mound where suitable. Put
some plants and at least one nonessential cuttable sign in a real exploration
route; respect level authoring rules and do not convert all props by default.
Keep lab controls simple; prefer actual gameplay hits to synthetic triggers.

Capture the baseline before changing it if assets and the host permit. Use
existing capture/replay tooling (`capture_scene`, see the original plan
[commands](procedural-fracture-and-breakable-props.md#91-commands-and-fixture-navigation)).
Synthetic fracture and pure geometry witnesses help diagnose errors but do
not replace real accepted-hit witnesses. Inspect short frame sequences or
clips at the normal camera zoom, not just enlarged sprites. Include the
same room from two seats, two separate live rooms, a portal view, mixed
2D/card rendering, quality changes, replay/rollback, room exit and reset,
and cheap/no-Avian mode. Test optional Avian if touched, including fallback
when ineligible. Preserve all applicable original §2 and §9.4 witnesses.
No frame-time claim from a debug capture alone. On the same host and route,
record before/after median and tail frame times, work counts, active/resting
pieces, mesh/material and page residency, and audio voice counts; state
profile, backend, scene and capture method. Stress with bursts and at rest.
On hardware not available, report the gap and the command/route to reproduce;
do not claim Android, Web or Steam Deck performance from a desktop test.

Use `scripts/setup/target_bindmount.sh --status`, focused owning-crate and
renderer/SFX/content tests, `cargo check -p ambition_app`, and applicable
feature and app integration fixtures and required lanes. Reuse the existing
`combat_equipment_switch_and_breakable_survive_forced_rollback_identically`,
`breakable_respawn_across_rooms`, and `player_slash_shatters_a_breakable`
witnesses as applicable. Verify current names and features and record real
test counts, not a zero-test filter. Use the negative controls and dependency
absence checks from the original plan. Do not rerun every lane after each
edit. Commit verified milestones, including tool/map/measurement submodule
commits and pins when necessary, with the actual implementing model's
co-author attribution. Follow repository push rules.

### Completion gate

- [x] S1: shared subdivision exercised by all three production consumers;
  portal and authored-fragment continuity regressions pass.
- [x] S2: sign and five vegetation looks cut in real play; coherent supports,
  retained remains, transformed contacts, and noncut/whiff behavior verified.
- [ ] S3: directional material response, shape-aware contacts, inexpensive
  resting debris, bounded fair admission, audible contacts and local damage
  feedback implemented and tuned against the lab.
- [x] S4: inspect before/after clips for the real exploration route and lab;
  record measured counts, quality and cost, exact test commands/results,
  source commits, submodule pins and relevant composition/rollback checks.
- [x] All applicable original native reward, progression, feature-off, room,
  rendering and lifecycle guarantees remain valid. No added dependency
  cycles, duplicate owner, unbounded persistent state or per-view work.

Put concise evidence and capture paths in `dev/ambition_dev_measurements/`
under its existing policy. Update R9 and the original plan with the new
receipt; retain only actual remaining work in this owner. No large capture
binaries in the source repository. A hardware gap or pre-existing test
failure must be named separately from a failed product witness. If a true
blocker prevents a required slice, state the exact failure, preserve working
independent improvements, and do not mark the blocked gate complete.
