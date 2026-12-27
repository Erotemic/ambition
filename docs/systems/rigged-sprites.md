# Rigged sprites, body rigs and landmarks

A character can draw from parts, and it can have a gameplay rig. The two are
separate, and a character can have one without the other.

| Value | Kind | Use |
| --- | --- | --- |
| `RiggedSpriteAsset` | Presentation | A part atlas and a draw table for each frame (a transform flipbook) |
| `BodyRigDefinition` | Simulation, prepared | Joints, attachments and simple hurt parts |
| `BodyRigPose` | Simulation, derived | The joints of this tick. Rebuilt after a restore. |

Part drawing is on. `AMBITION_RIGGED_SPRITES=0` turns it off. Body rigs are off,
except for a fighter in a match whose platform-fighter facet states
`pose_hurtboxes: true`: its seat gets the rig, and its hurt parts follow its pose.
The same character in a room keeps its one box.
`AMBITION_BODY_RIGS=1` turns them on for a trial. A rig is part of the content
identity of its character, so the switch is read where a cast is registered.

## Draw from parts

- The publisher makes the flipbook. Python, SVG and vector deformation stay
  offline. See [sprite publication](../tools/sprite-publication.md#characters-that-draw-from-parts).
- `CharacterAnimator` selects the row, the frame and the facing. Parts only draw
  that frame. Do not add a second animation vocabulary, and do not select parts
  or baked art with a runtime rule.
- Parts draw in the world, in published order. A part-only character holds
  `NO_BAKED_IMAGE`. A mixed character loads only the baked pages that its baked
  rows use.
- A body changes to its parts when all the part pages are ready, in one frame.
  During a change of quality it keeps the old parts until the new ones are ready.
- A baked sheet stays correct for art that costs less that way.

### One picture of the body

Some effects need the body as one image: a hit flash, a portal piece, a warp, a
fade. A reader declares the body in `ComposedBodyDemand` in each frame that it
reads it. The body then takes a cell of a shared atlas, and it returns to direct
parts after the last read. `AMBITION_PART_PRESENTATION=impostor` composes every
body, for comparison only.

- Direct and composed bodies blend in one law (`WORLD_COMPOSITING`). Do not
  change the color space of only one camera. An sRGB world camera broke the
  windows with several cameras.
- Every pixel of a composed body must be in its cell. A pose that does not fit
  draws direct.
- A page draws only the cells that changed. The source pass and the finish pass
  (opacity, color, warp) have separate dirty regions, and each region stays
  dirty until the GPU has drawn it.

### Read a part

`PartSetRequest` asks for named tracks of a root. `PartSetDraws` gives them as
placed parts. Each reader has its own named lease. When the producer retires, its
answers go away and the requests stay on the root. A held item, worn gear and the
barrier of cosmic Mary-O use this road. An item follows the posed hand of the
part, and the volume of its strike stays in the simulation.

`PosedParts` binds tracks to the joints of a body rig, and `PartPose` lets
another source supply the joints. A physical pose would use the same road.

## Body rig

- Preparation checks the joints, parents and values once. Nothing finds a joint
  by name at runtime.
- `BodyPoseClock` carries the gait from simulation facts.
- For hurtboxes, an authored move override is first, then the rig, then the
  authored pose profiles and the default. There is one winner and no blend.
- A rig does not replace movement, stance collision or the coarse body box.
- Damage belongs to the actor. There is no health for each limb.

## Landmarks

A landmark is a named point on a body: a hand, a foot, the head, the eye, a
saddle, a seat. Projectiles, held items, petting, riders and similar contacts use
landmarks, not sprite bounds and not a fixed offset (ruling Q41). A move can add
its own offset to a landmark.

`BodyLandmarks` (`crates/ambition_combat/src/body_landmarks.rs`) is the one query.
The rig answers first. If there is no rig, the published art table answers, at the
drawn scale of the body. If neither answers, the caller states its fallback.

- Every input is a simulation fact. Do not read a render transform.
- The tables are part of the content fingerprint.
- A track point is the pivot of its part: the wrist, or the point that the head
  turns about. For a different contact point, author an offset
  (`petting.contact_offset`).
- `HandNear` comes from the `near_`, `front_` or `right_` tracks. The hand that a
  gesture uses is authored (`gesture_hand`). No rule finds it: the near hand, the
  track family and the idle pose each gave a wrong hand for some characters.
- `Eye` is authored: the part table publishes it for each frame. A held ray starts
  there. A missing eye point does not use a guessed offset.
- `FootNear` is a name. It does not state which foot is in front.
- A mirrored row is not read. The points of its source row are mirrored about the
  feet.
- A body must state its drawn scale (`ActorRenderSize` or a posed body). Without
  it, the package cannot answer.

## Rules

- The renderer reads the pose of the simulation. Gameplay never reads a renderer.
- Quality changes pixels only. It never moves a joint, a hurt part or a landmark.
- Publish the paint order. Do not derive it from part names in Rust.
- Near and far are places in one view. They are not the identity of a limb.
- A body takes its rig and flipbook from the prepared generation. A reload does
  not edit a live rig.
- There is no entity, portal relation or physics body for each limb.

## Boss sheets

A row in `boss_sheets.ron` names its published row (`source`). The binding is by
name, not by position. The simulation reads timing from the spec, because a
headless host has no art. A row with its own timing says `retimed`. A test
compares every other row with the published one.

## Measure

`scripts/measure/rig_packet8_gpu_bench.py` compares direct and composed parts on
a hardware GPU. `scripts/measure/measure_rigged_parity.py` compares parts with
baked art in the engine. The part of the work that is open is in the
[runtime plan](../planning/engine/runtime-rigged-sprite-animation.md).
