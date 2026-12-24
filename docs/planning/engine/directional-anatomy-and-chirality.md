# Directional anatomy and chirality

**Status:** Partial authoring implementation; goblin migration and shared
semantic attachment work are proposed. Source review: 2026-11-28 snapshot
`b8df65317c59`, with the goblin directional anatomy v2 overlay. The first
slice adds alternate-facing publication to procedural generators. It does
not change Rust runtime behavior or enable the new path for goblins.

Related owners: [sprite renderer](sprite-renderer.md),
[articulated body rigs](runtime-rigged-sprite-animation.md),
[semantic parts and attachments](semantic-part-rendering-and-ragdolls.md),
[body anchor bindings](body-anchor-bindings.md), and
[presentation order and 2.5D](presentation-order-and-25d-rendering.md).
The [work queues](../queues/README.md) select delivery order.

## Goal

Keep the identity of a limb, ear, weapon, scar, armor plate or other part
when a character changes facing. Draw the correct view of that part. Use
its projected depth to determine occlusion and shading. The pose clock,
action identity, collision body and damage rules must not change because
a different view of the pose is drawn.

The goblin is the first enemy and a Smash fighter. Use one rig and one
motion vocabulary for both. Enemy policy can select a subset of the moves.
Develop the combat at the challenging baseline before difficulty tuning.
Do not create a second goblin skeleton for platformer enemies.

## Existing contract

| Owner | Source fact |
| --- | --- |
| `ambition_sprite_sheet::SheetRow::mirror_of` | Associates an alternate row with its original row. It is a visual variant, not a new action. |
| `crates/ambition_sprite_sheet/src/character/sheets/mod.rs` | Builds `mirror_slots` after it checks the original row, alternate row and frame clock. A malformed pair prevents sheet admission. |
| `character/animator.rs` in the same crate | `face()` selects the alternate row instead of requesting a sprite flip. `drawn_row()` selects its art; `authored_slot()` remains the original. `current_render()` reflects the feet anchor. |
| `crates/ambition_render/src/rendering/actors/rigged.rs` | Uses the selected row to obtain part draws. Blend decisions use the authored row. Existing tests cover reflected feet-anchor parity between baked and part paths. |
| `crates/ambition_render/src/rendering/posed_hand.rs` | Held-item presentation uses `right_hand` and `left_hand` when the rig supplies them. Older rigs use the view-local near/far or front/back tracks and the selected row. |
| Renderer `targets/characters/player_robot_v3.py` | Publishes the other side of Scout through paired rows, including the antenna and weapon. |
| Renderer `chargen/sheets.py` | Selects the original or other-side rig document, then reflects the result through `rigdoc`. Composed turns use both sets of documents. |
| Renderer `targets/characters/oiler.py`, `_house_dog.py` | Other existing paired-row authors. |
| Renderer `authoring/sheet_build.py` | Accepts an explicit `mirror_of` mapping and writes it into the sheet record. |
| Renderer `targets/characters/goblin_side.py`, `_goblin_moves.py`, `_goblin_direction.py` | Author side/front/quarter geometry. The current canonical turn changes the weapon side before reflecting the first two views. Other rows still assume the weapon is on the near arm. |

Renderer paths are relative to the `tools/ambition_sprite2d_renderer`
submodule. Rust paths are relative to the superproject.

The runtime already supports alternate-facing art. Do not add a second
sprite renderer, a new facing-specific character type, or a second action
clock. The first open defect is in authoring. Another defect is the use of
camera-depth labels as identities in the rig and attachment interfaces.

## Separate the facts

Use these as distinct inputs to a pose sample. Names below are proposed
semantic concepts, not a requirement for new Rust types or a new file format.

| Fact | Meaning |
| --- | --- |
| Anatomical part | Stable identity on the character: right arm, left ear, tail, shoulder plate. Does not change on a turn. |
| Action role | Weapon hand, support hand, planted foot, striking limb. An action binds the role to an anatomical part. A deliberate handoff can change the binding. |
| Viewing side and yaw | Side, front quarter, front, rear quarter or back. A view gives projected attachment points, part art and draw order. Head and chest can use different yaw. |
| Depth | Near/far or ordered depth for the current projection. This is a result of the view and pose, not an identity. |
| Material map | Accepted physical scale, rotation and reflection, including portal transit. Apply it once, independently of the authored facing selection. |

Example: a right-handed goblin holds the sword in the right hand in all
views. In one profile the right arm is near the viewer. In the opposite
profile it is far. In the front view both shoulders are lateral; both legs
use the same base skin palette. The sword grip and thumb belong to the
right hand, not to the near arm. A cast or attack can change depth without
changing anatomical identity.

Maintain an identity-based pose and resolve the projection before the
rendering pass. Derive shoulder positions from the chest geometry; derive
wrist and weapon points from the same arm solution. Use the existing IK
solver for the second hand on a hammer. Do not create a new solver or
flatten the body into a unique texture for each sampled pose.

An alternate-facing sample can be implemented by drawing the figure from
the other side in the canonical drawing direction, then reflecting the
result through `rigdoc.mirrored_canvas` at the appropriate reduction seam.
The resulting **published** row must already face the other way. A flip of
the ordinary picture alone cannot preserve asymmetry. Authors can instead
produce the final other-side projection directly.

## A. First slice: generator publication

The incremental overlay adds `authoring/facing_rows.py` and a small
opt-in interface on `CharacterGenerator`:

- `publishes_alternate_facing` is false by default. A generator that sets it
  true must support the alternate art for every configured row.
- `publication_rows(selected)` expands the existing configured row names.
  `FacingRows` owns the generated `~mirrored` names and `mirror_of` pairs.
  Each pair has the same frame count and frame duration. The configuration
  selects canonical animation names only.
- `render_alternate_frame(spec, animation, frame_index, size, job)` receives
  the original animation name. It returns a final other-facing frame at
  the same source size. The default raises an error. It does not silently
  flip the original.
- The procedural `sheet.py` uses that plan for painted and part-first
  sheets, and for the part-flipbook rebuild from a written sheet. It
  annotates the same row records that the existing RON writer reads. The
  frame-source query uses the same dispatch. Alternate rows share the
  source row's locomotion interpolation policy.
- Chargen locomotion uses the same cubic transform phase on both
  facings. In 39 measured rows, 20 linear samples exceed the
  held-frame margin. All 936 samples pass with the published cubic
  phase. See the
  [authoring measurements](../../../dev/ambition_dev_measurements/summaries/2026-12-01-sprite-authoring-architecture.md#facing-and-transform-interpolation).
- The alternate row is not a mechanical pose. `body_metrics.animations`
  remains keyed by canonical animation names. No additional hit event or
  mechanical action is produced.

For the current runtime anchor convention, a paired sheet must preserve
its source frame reflection plane. If its source width is `W` and the
crop removes `l` pixels from the left and `r` from the right, the source
reflection plane remains at the center of the cropped frame only if
`l == r`. The procedural publisher extends the crop to retain equal
horizontal margins. Per-frame packing/trim remains independent. This
prevents an offset introduced by asymmetric sheet-wide cropping; it does
not establish that a specific generator's feet anchor is correct.

Tests use a small asymmetric procedural character. They exercise actual
YAML and RON emission, part-first and painted publication, part-flipbook
reconstruction, shared body raster reuse, frame-source dispatch, selection
and timing, symmetric default behavior and refusal of missing alternate
art. SVG rendering is not exercised. Recheck all producers' anchor and
pixel-center conventions before applying the crop rule to other authoring
paths. Do not change Scout's existing output without a parity test.

No production generator opts in yet. The v2 goblin turn therefore still
has its known mismatch with mirrored idle. This slice is infrastructure,
not a fix for that mismatch.

**Chargen adoption, 2026-12-01.** The 11 one-sided resident recipes use
`FacingRows` to select the same tween policy for both sides. All 19
new tween rows pass the midpoint check. The keyframes, atlas pixels,
and draw order match the previous publication.
[Authoring evidence](../../../dev/ambition_dev_measurements/summaries/2026-12-01-sprite-authoring-architecture.md#facing-and-transform-interpolation)

## B. Goblin migration (next delivery)

**Shared layout, 2026-11-30, renderer `03bfd65`.** The shoulder fit, limb
art and effects read the same projected layout. The weapon hand and support
hand use named roles in the layout. Base Goblin, raider and brute matched all
234 sampled frame rasters. The probe made 514 chest projections instead of
1,186.

**Paired turn trial, 2026-11-30, renderer `4fef8fa`.** The other profile
keeps the weapon and support joints in their canonical pose. It puts the
limbs on the opposite camera planes. The leftward turn uses the same five
views in reverse order. Both rows use the published feet anchor from the
idle reference. All four endpoints in the Raider part table match the
corresponding idle image after alignment. The trial kept 44 row pairs,
their clocks, and the attack windows. Production still uses the original
rows. Complete the corpus and runtime checks before enabling the pairs.

**Corpus and native trial, 2026-12-01.** Fourteen configured Goblin targets
completed trial publication in isolated stores. These builds used successive
revisions of the trial. The latest projection keeps the weapon wrist, support
wrist and earring on their physical sides (renderer `1fef617`). The 234
canonical sample frames still match. A Raider fixture with the latest tracks
passed the published-draw comparison for 168 frames each on the direct and
composed Vulkan paths in software. The three reduced-density products keep
the row pairs, their clocks and their part name order.

The runtime and publisher validate explicit row pairs (`f87b627f5`, renderer
`5d7feae`). The runtime rejects broken relations and keeps the canonical
action clock. Eight posed-hand tests passed. The sprite sheet suite passed
158 tests with two ignored. Actual gameplay transitions, a full corpus
review and device costs remain required for rollout.

**Part tiers and turn interruptions, 2026-12-01.** A quality tier checks
part labels in draw-index order. If a stale tier changes the order, the
loader uses its existing fallback. The shared turn clock clears when a
move, pinned pose or airborne pose takes over. The old turn cannot resume
on the next free tick. The sheet, asset and simulation-view checks passed
416 tests with six ignored.

**Raider readbacks, 2026-12-01.** The direct and composed full-density
paths passed the published-draw check at the feet and center anchors.
The half, quarter and potato part tiers each drew the same 168 samples
on both paths. The four turn endpoints at each tier match the idle
reference within one color channel step on the direct path and two on
the composed path. Direct and composed alpha differ
by at most 2 at half and 6 at quarter. At potato, up to eight pixels per
frame differ by more than 20 alpha levels. These captures used Vulkan
software rendering.

**Live takes, 2026-12-01.** The takes used the medium profile and Vulkan
software rendering. The intro freight fight drew the paired Raider in both
facings. The observed rows include `run~mirrored` and `running_cut~mirrored`,
with live strikes. A separate action take compared the Raider's home
attack in paired and unpaired builds from one source. In each facing,
all 54 captured ticks matched in move, pose and combat geometry within
0.0002 world pixels. The strike was active from exercise tick 21 through
tick 27. The products have all 44 original row clocks, the same collision
box and all 33 strike polygons. The inferred `hit_mid` box differs by one
sheet pixel, and `turnaround` has new art bounds.

The paired Smash Goblin reached its jab and forward tilt in each facing.
The dash exercise reached forward tilt with both library selections. The
full paired Raider has 755,520 packed texels, up from 637,056 in the installed
bundle. Its maximum draw count is 33, up from 32. The paired Smash Goblin
has 2,519,552 packed texels and draws at most 36 parts in one frame. These
are product counts. Device costs and gait entry and exit alignment stay open.

**Reversal during a turn, 2026-12-01.** In the live walk and run takes,
the second change of direction used to restart the row at frame 0. The
shared turn clock now selects the corresponding view in the opposite row.
The Goblin moved from frame 1 to frame 3 in both takes. The five pairs of
turn frames pass the raster comparison at the feet anchor. The attack and
jump interrupted the turn. All 84 body snapshots matched across versions.
The simulation-view suite passed 182 tests with three ignored.

**Gait handoff, 2026-12-01, renderer `9c4e357`.** The paired turn keeps the gait clock and
uses the left and right limb tracks across views. The blend uses the
current view's feet anchor. A live take for each of the Goblin and Raider
exercised walk and run in both directions. Across all 16 entries and exits,
neither foot pivot moved by more than 0.000002 world units in body
coordinates on the row change. The Goblin reversal take kept all 84 body
snapshots. The two trial builds kept all 2,550 frame rasters, draw counts
and packed texel counts. The native handoff test also checks that the walk
resumes at the correct frame and fraction.

The live takes used Vulkan software rendering at the medium profile.
Within the five stepped views, foot motion reached 14.53 world units in
one tick. The five-view contact review stays open.

**A turn draws its own pose, 2026-12-05.** A row change that also changes
the drawn row's hand no longer slides each part from the old pose. Slid,
Scout's side-on arms crossed his chest on the way to the turn's front view
for the four ticks of the blend, and a scale lerped through zero folded
him flat. A turn in the gait now draws the turn clip's pose whole, moved
by the change of feet anchor and eased back over the blend, so the body
does not jump. Each foot pivot then moves only by the turn's own pose
(3 to 9 sheet pixels at the native test's walk). A blend in one hand
still slides part by part.

**Turn steps, 2026-12-01, renderer `78c23b6`.** The paired turn samples
15 poses from its five view keys. The row still takes 300 ms before the
live turn clock scales it to 220 ms. Joint angles follow the physical hands
through the change of camera plane. One foot moves at a time about the
measured idle axis. The pelvis can lower to keep both knees in reach.
Six configured looks kept both leg lengths over 199 samples each. Across
the frontal change of camera plane, both wrist positions agree within
0.000011 design units.

The production path matches all 234 reference rasters. The Raider trial
matches all four earlier turn endpoints. It matches 644 of the 650 other
paired frames byte for byte. The other six pass the replay tolerance.
Packed texels increased from 755,520 to 793,920. The Goblin and paired
publication test suites passed 121 tests.

In the Raider's live walk and run, all 120 body records match. The
largest foot movement in one tick fell from 14.31 to 11.31 units in the
body frame and from 18.81 to 10.34 units in the world frame. Row entry and
exit agree within 0.000001 world units in the body frame. These takes used
the medium profile and Vulkan software rendering. The 60 Hz game clock
skipped one sample near the middle of the swing. Foot motion in world
coordinates at the gait handoff still needs review.
The direct and composed paths use the same poses and foot positions in
26 live samples. The compositor drew all 14 turn samples in that take.

All 14 configured targets built at this renderer revision. The 574 row
pairs contain 8,360 part frames. The six targets with turns passed all 24
endpoint comparisons against the idle poses. The Goblin's packed texels
increased from 2,519,552 to 2,546,432. Its other 1,880 paired frames pass
the replay tolerance, and 1,870 match byte for byte.

The Goblin's 204 live records match the earlier trial in bodies, action
and strike state. During walk and run, its largest world-frame foot step
fell from 19.03 to 10.02 units. At a reversal, the foot positions agree
within 0.000002 units in the body frame. One cancellation into `jab`
moves a foot by 2.76 units, up from 1.26. Check that transition with the
next revision of the turn samples.

**Turn spacing, 2026-12-01, renderer `25f82fb`.** The 300 ms row uses 12
samples and sets both feet down before its last view. The 220 ms live
clock visits every sample at 60 Hz. `TurnClock` keeps the last gait when
speed passes through zero, so a moment in idle can finish the gait blend.
Across 324 live records, body, action and strike state match. The largest
world-frame foot step fell from 10.02 to 7.43 units for the Goblin and from
10.34 to 7.04 for the Raider. The step into `jab` fell from 2.76 to 1.26.
One reversal continues an active blend and moves a foot by 1.69 units.
The medium Vulkan software capture gives the same foot positions on the
direct and composed paths through the Raider's run reversal. In 14 turn
images, the mean color error in the actor's crop stays below one level.

All 14 targets built again. The 574 pairs have 8,324 part frames and
pass all 24 turn endpoint checks. The Goblin keeps its 1,880 non-turn
frames byte for byte. It uses 164 fewer draw records and 57,344 more
packed texels. A Forest Spear build in an isolated store passed the Rust
metadata and deep checks for its 22 files and reused the same bundle on
the next run. Its recipe records the paired source and motion hashes.

**Wall and blink, 2026-12-01.** The medium Vulkan software captures
draw `wall_jump` and its mirror for 17 ticks each. Wall land still uses
the idle fallback on both sides. Across both blink directions, all 110
records match the prior trial in bodies, strikes, row and frame. The
Goblin still has no `idle_look_up` row for a layered head turn.

**Wall contact and head look, 2026-12-01, renderer `3bdd9cc`.** The three
Goblin skins share a wall landing and hold. The free hand braces the body
and the weapon stays in the right hand. The contact pose at the end of the
landing is the first pose of the hold. A climb uses its own row because the
body faces the wall. Six Goblin targets publish a look row from their own
idle pose. The row measures a 22 degree upward pitch in either facing. The
existing head layer applies that pitch over the walk.

The six paired products match all 7,516 earlier images byte for byte.
They retain their body measurements and row clocks. The 132 new frames
add 7,232 packed texels, 10 rasters and 3,498 draw records in total.
All 24 turn endpoints still match their idle views. An isolated Forest
Spear publication passed the native metadata and deep checks and reused
its 22-file bundle. The recipe records the motion and paired source hashes.

The medium Vulkan software captures visit all five landing samples and
all six climb samples in both facings. The landing and slide agree at the
foot pivots. All 34 wall-jump samples match the prior row and foot pivots.
The player body and strike records match across 342 landing, climb and look
samples. During 16 walk ticks in each facing, two head draws turn through
22 degrees. The rest of the draw transforms and the foot pivots agree
with the same walk while the head stays level. On the rightward walk, the
composed and direct paths agree at the foot pivots and animation frames.
The mean error in each color channel stays below 0.5 in the body crop.

**Moving turn contact, 2026-12-01.** In the Goblin walk and run captures,
the smaller of the two foot-pivot steps reaches 4.53 world units in one
tick of the same turn row. The body moves 4.5 units in that tick. On the
matching Raider route, the smaller step reaches 4.5 units. The authored
support stays in the turn frame and moves with the body in the world.

**Smash combat, 2026-12-01.** Fresh paired and unpaired Goblin products
from one source have the same body box, feet point and all 133 original
row clocks. In source coordinates, the turnaround is the only pose
envelope that changes. Five aerials and the grab ran in each facing.
All 576 samples match in move, pose, bodies, strike volumes and contacts.
In each facing, the live Smash route caught an opponent and used the
forward, back, up and down throws. The paired and unpaired takes have
the same throw frames and the same body and strike state within 0.000004
world units over 480 samples. The back throws use aim on the attack
press. The takes used Vulkan software rendering at the medium profile.

Use the existing `_goblin_moves.py`, `_goblin_direction.py`, `_goblin_look.py`,
`goblin_side.py` and `_goblin_enemy_motion.py` as the owners. Keep all looks,
including the parameterized eye anatomy. Work in one family, not a second
renderer.

1. Assign stable right/left limb and attachment identity. Define the
   canonical projection's near/far mapping explicitly. Separate the
   dominant hand binding from the support grip. Audit the meaning of `nu`,
   `nl`, `fu`, `fl`, `nleg`, `fleg`, `fz`, `grip` and `wa` before changing
   their interpretation. These are existing authored pose keys; do not
   silently swap the meanings of weapon and free-arm curves.
2. Sample pose roles in the selected view. Use the same chest landmarks
   for the painted contour and shoulder origins. Preserve the current
   side-view appearance where possible. Derive the other profile's weapon
   arm from the weapon pose trajectory, not merely from the free-arm
   trajectory. Solve the reach with existing joint math. Preserve the
   two-handed rigid grip at both wrists. Change palm/thumb art and armor
   side with anatomical identity; change shading and z order with depth.
3. Use the same pose sampler for the five-view turnaround and normal
   locomotion. For a rightward turn the first frame equals the
   left-facing idle and the last equals right-facing idle, at the same
   normalized idle phase. The leftward turn is the inverse sequence of
   physical viewing directions, not a reflection of the rightward turn
   with the weapon on the other hand. The frontal pose has the same
   physical weapon hand in both turns. If a two-handed grip is released,
   author the release and regrip without a wrist jump. If a turn begins
   during run or walk, audit the foot pose and phase transition as well.
4. Keep attack intent and active-frame timing the same. Test each selected
   enemy and Smash move, including grab, throw, weapon-hidden moves,
   teleport, wall poses, upper/lower-layer playback, and cancellation.
   Use the same source pose for weapon art, strike FX and authored weapon
   geometry. Audit `_strike_points` and `attack_hitboxes`. The current
   runtime mechanics use the canonical row and facing transform. Preserve
   the mechanical attack lane in the alternate view. If a valid alternate
   weapon trajectory cannot match the canonical mechanical envelope,
   resolve the mechanical geometry contract before enabling that row;
   never let selected pixels choose a different simulation hitbox.
5. Implement `render_alternate_frame` and opt in only after all configured
   rows pass. Publish the base goblin, raider, squat, intro raider, brute
   and other uses of the generator (inventory the current configs at HEAD).
   Preserve the explicit enemy timing overrides. Do not duplicate the
   character catalog or manually list twin rows in YAML.

Use `moveset_render` and the intro fight for review. Test both turn
directions, repeated direction reversals and weapon movement under a
committed attack. Review the actual part sequence rather than a concept
image. Test the canonical and alternate rows at the same frame phase.

## C. Shared semantic interface (after B)

A correct goblin publication is another customer of the existing
asymmetric art contract, not justification for a new universal skeleton.
Scout, chargen, Oiler and procedural characters can use different art
construction methods. The shared boundary should describe what a prepared
view can answer, not mandate how it was constructed.

- Consolidate the row naming, pair validation and crop/anchor rules into a
  common authoring helper. Migrate existing module and rig-document
  producers incrementally. Keep existing runtime `mirror_of` until there
  is a demonstrated need for another view selection dimension.
- Define stable anatomical track/landmark identities and explicit view-local
  aliases for legacy near/far tracks. Do not use `right_hand` as a permanent
  alias for `near_hand`. Evaluate how `GestureHand`, held-item attachment,
  `PartSetDraws`, landmarks, layered body poses and the existing
  `BodyRigDefinition` / `BodyRigPose` express the same hand. Reuse the
  prepared landmark/attachment authority. Prefer one resolved hand binding
  per pose over multiple ad hoc mirror swaps in consumers.
- Do not make rendered transforms authoritative for simulation. Simulation
  samples the canonical mechanical pose at its tick. Presentation samples
  visual parts at the presentation cut. Both use the same stable semantic
  binding and stated coordinate conversion when they need a common point.
  Follow the existing body anchor and portal material contracts; a portal
  material reflection is not a facing change.
- At asset preparation, validate the paired row relation (source exists,
  unique alternate, matching clock, no chains/cycles), the required
  attachment coverage, compatible frame/anchor basis and complete clip
  coverage for an explicitly asymmetric figure. A missing required view
  must be a diagnostic, not an unnoticed wrong-hand fallback. Preserve
  ordinary mirroring for symmetric figures. Check mixed baked/part
  realization and quality-tier derivation.
- Reuse the existing named part draw and attachment surface in the 2D and
  future 2.5D presentation paths. Do not introduce a second physical
  skeleton for the renderer. Do not require an actual 3D mesh to author
  directional 2D contours.

## Acceptance and cost gates

| Gate | Evidence required |
| --- | --- |
| Identity and pose | Asymmetric marker, grip point, palm and shoulder armor stay on their anatomical side in both profiles and both turn directions. Symmetric frontal shading. No disconnected joints. |
| Continuity | Both turnaround endpoints match the corresponding idle or locomotion reference and anchor. No double reflection on facing change, gravity flip, portal parity or held-item rendering. Test interruption and reversal. |
| Gameplay | Matching canonical action, clock, active events, hurt/body dimensions and mechanical lane on both facings. Weapon reach and visible strike agree with the attack geometry. Intro and Smash remain on one body path. |
| Runtime | Use actual `CharacterAnimator::face` and the selected row on baked, part and composed paths, with off-center and trimmed anchors. Exercise held-item attachment, layered animation, hit flash, quality tier and rewind. Retain Scout's existing parity test. |
| Publication | No clipping or silent baked fallback. Validate the full selected corpus in both orientations, the installed manifest and the selected part clips. Preserve motion and asymmetric detail at reduced texture density. |
| Cost | Measure packed texels, unique rasters, total draw records, max draws per visible frame, generation time and runtime CPU/GPU/residency on desktop and Android. Two rows increase clip data, not the number of actors drawn. Share symmetric textures where the existing packer can. Keep the measured art/flipbook policy; no unmeasured claims of savings. |

A future physical mirror portal might intentionally reflect a material
body. That is a separate design case. First prove ordinary facing changes
and the existing material transform compose without duplicating or
cancelling either operation.

## Next check

Reduce the support foot's world-space travel during a moving turn. Check
held items, portals and local gravity with the paired clips. Keep the trial
separate from the installed products until the acceptance gates pass.
