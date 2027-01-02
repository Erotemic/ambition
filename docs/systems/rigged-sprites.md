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

### Motion between frames

A track moves smoothly to its next draw when the part is the same. It also moves
when the next part is the same picture drawn again (`same_picture_redrawn`): one
size within a pixel, one angle, one scale, and a step no longer than the picture.
A part that turns or flips is another picture, and it holds until its frame. A
longer step is a cut, and it holds too. The renderer has the same rule
(`part_flipbook.tween_draws`). Change the two together.

### Paint and looks in other colours

Characters that share a shape share its pictures. `part_paint.wgsl` puts the art together,
on premultiplied values in the space of the art (sRGB). It paints the four texels round a
point and then blends them. The other order draws a bright line where two colours meet.

- **Shared body, own paint.** A part has a neutral picture and a mask with three paint
  slots (red, green, blue): `art = neutral + mask.r * A + mask.g * B + mask.b * C`. A table
  gives the colours in `paints`. `PAINTED_BODIES` in the renderer's `wardrobes.py` names the
  characters. The publisher refuses a picture that does not come back within its bounds.
- **A look in other colours** (Jon, 2027-01-01) is not drawn or stored as its own pictures.
  It publishes masks and a short list of colours: `art' = art + mask * (new - old)`. A part
  can have two masks, so six colours. `RECOLOURED` in `_cast/swaps.py` names the characters.
- A look with other clothes, and an older form, keep their own pictures. So do portraits.
- **A character that is not drawn from named colours** uses `color_shift` on its catalog
  row. It has no art, and no render: the shader changes the colours of the finished body,
  and of its portrait. `swaps` change one colour each (`from`, `to`), and the ranges of hue,
  saturation and value keep the skin, the hair and the outline out. `hue_degrees` turns all
  the colours. The `*_palettes.ron` files have the looks of the Smash fighters.
- Use `swaps` first for a new palette. Use masks when two things that must differ have the
  same colour in the art.
- Each paint of a part is a material, so painted parts batch less than sprites. Measure
  before a crowd uses them.

### Shared wardrobes

A chargen file that names a standard body in `wardrobe:` shares its pictures and movements.
The publisher puts what two or more characters have in `wardrobe_<body>`. The table of each
character holds the rest. The game joins them when it loads (`Published::dressed`). Sharing
is by content, so a character with another skeleton is still correct. A part with two
colours must be two parts.

A **headwear look**, such as Wren's hood, publishes only its own head art (Jon, 2026-12-22:
reuse the other parts). `over` in its table names the base, the tracks that it hides, and
the track that each new part follows. Its landmarks are those of the base, so a look cannot
change the simulation.

## From one pose to the next

`ClipRequest` is a list of `ClipCandidate`s in order of preference. Each candidate owns its rows, its clock, its legs
mask, its occurrence and its end rule. A missing upper candidate leaves the lower one whole. `AMBITION_CLIP_TRACE=1`
prints the requested chain and the row drawn.

- **A row is not an event.** A new hit restarts the recoil through its occurrence count. A render request alone
  restarts nothing.
- **The picture has its own lifetime.** A landing picture can go on after control returns. A shorter defense window
  does not end a recovery picture.
- **The sheet says if a row loops.** A phase from the owner of a move wins over the sheet clock.
- **Carriage poses blend** (`CharacterAnim::blends_in`, `CLIP_BLEND_SECONDS`), from the pose that was drawn last. A
  hit, a strike, a dodge, a hard landing and a death stay sharp. Do not hide a missing pose behind a blend.
- **Planted ends stay.** `CharacterAnim::planted_contacts` names the hands that hold a ledge. They stay on it while
  the body comes up.
- **Follow-through** (`CharacterAnim::follow_through`) swings the arms and the head after a landing, a brake or a
  blow. A strike drops it at once.
- Advance a blend and a follow-through on the clock of the pose, not on the raw render time.
- A sheet can name one pose in two ways, such as `hit` and `hurt`, or `idle` and `rest`.
  `SheetRecord::first_bound_row` binds both.

Each character gets the reaction poses and the turn (Jon, 2026-10-31: "everyone really"). A new pose needs a new shape,
not a copy of another row. `scripts/measure/campaign_sheet_gaps.py` lists the sheets that miss one, and
`devtools/clip_alias_audit.py` in the sprite renderer finds the copies.

### The source time of a retimed move

A game can change the clock of a move. The art keeps its own beats.

| Reader | Time that it uses |
| --- | --- |
| Playback, active and cancel windows, events | The selected gameplay seconds |
| Hurt keys from the source move | The source seconds, mapped one time (`SourceMotionMap`) |
| Clip, rig, landmarks, live strike, strike forecast | The source clip phase (`MoveSpec::clip_phase_at`) |
| Charge budget, loop duration, external lease | The duration of its owner |

A live strike and its forecast read the same phase at the entry of the window. A charge keeps its source pose while
its own budget runs. Do not retime every field that ends in `_s`. A picture that is missing never selects a different
damage shape.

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
