# Lessons: rollback, determinism, schedules and input edges

Each entry starts with the symptom. Search for the symptom words first.

## The feature is green, tested and documented, and does nothing at runtime

**Symptom:** a slow-motion beat never reaches the clock. Music is "written and
wiped every frame". A control-frame blank "suppressed nothing".

**Root cause:** two systems write one shared slot, and the last one wins. A
system with no run condition writes its neutral value each frame, after the
one-shot. The tests asserted the message contents, or ran a bare `App` that did
not contain the second writer.

**Fix:** make the slot a reduction (the strongest request wins), or record which
writer claims it, so a writer releases only its own claim.

**Takeaway:** assert the effect, not the request. Test a shared slot in a
composed app. When two systems write one slot, order is not a design.

## The value is registered for rollback and is still not restored

**Symptom:** the coverage check is green, but a value differs after a rewind.

**Root cause:** `require_rollback` makes the entity take part in rollback. It
copies no component values. The coverage check accepted this anchor as coverage.

**Fix:** register the value itself, and let the check ask "will this VALUE be
restored?", not "is this type registered?".

**Takeaway:** a guard that accepts a weaker fact than its subject always passes.

## A latch or cooldown behaves differently after a rewind

**Symptom:** a press is ignored, or fires two times, only after a rollback.

**Root cause:** the latch was a `Local<bool>`, or a field on a component that
was documented as presentation data.

**Takeaway:** if a field can cause an input to be IGNORED, it is simulation
state. Put it on a registered component. Do not keep it in a `Local`.

## A phantom effect plays, or an effect plays again after a rollback

**Symptom:** a predicted hit leaves its sound, debris or explosion, or one
effect plays one time for each resimulated frame.

**Root cause:** the writer releases an effect when its frame runs, not when its
frame is confirmed. A gate for "this frame ran before" keeps the wrong effect
and drops the corrected one.

**Fix:** hold the external effects and release them at the confirmed-frame
boundary (`external_effects` in `ambition_platformer2d_runtime`).

**Takeaway:** "ran before" is not "confirmed". Use one release seam, not a gate
at each call site.

## "down_pressed every frame": the player blinks between Standing and Crouching at ~30 Hz

**Symptom:** you hold Down, and the sprite and the camera shake. MorphBall
starts after two frames. Single-frame tests pass.

**Root cause:** a `ControlFrame` writer calculated an edge field from a held
axis (`down_pressed = move_y > 0.5`). This defect shipped three times, in three
writers. In the third, the touch fold ran with no touch and overwrote the
keyboard edge.

**Fix:** the source sets each edge field one time. A touch source keeps its
previous axis value and reports only a threshold crossing. Each writer does
nothing when it has no input of its own.

**Takeaway:** an edge field is a contract, not a derivation. Test each new input
source with an axis that is held for 30 frames.

## A detected gesture never reaches the system that needs it

**Symptom:** a double tap starts fast-fall, but the body-mode driver never sees it.

**Root cause:** the gesture was written on `ControlFrame`, and the input
pipeline builds that resource again each frame.

**Takeaway:** do not put a derived signal on an input-boundary resource. Put it
on state that lives between frames, and consume it one time.

## A reader moved to a per-player component sees the previous frame

**Symptom:** interact arms one frame late. The diff is three lines and all tests pass.

**Root cause:** the mirror system copies the resource to the component at the
END of the input chain. A reader in the middle of the chain gets the old value.
The test ran the mirror before the reader, so it could not show the defect.

**Takeaway:** a mirror puts an order requirement on each reader. Find where the
mirror runs before you move a reader, and use the real order in the test.

## A probe presses the button hundreds of times and almost nothing happens

**Symptom:** a test writes the control each tick, but few presses arrive.

**Root cause:** the brain writes the same control later. `.before(X)` orders a
system only against X. It gives no order against the other systems that also run
before X.

**Fix:** state both edges: `.after(the writer you override).before(the reader)`.

## `cargo test` fails only in the full suite, and a counter is flaky

**Symptom:** a test that counts `app.update()` calls passes alone and fails under load.

**Root cause:** `app.update()` is a unit of wall-clock time, not a unit of
simulation. A loaded machine gives a different number of fixed ticks.

**Fix:** insert `TimeUpdateStrategy::ManualDuration`, or count simulation ticks.
The first tick can have a delta of zero.

**Takeaway:** when a flaky test guards a leak or an order, capture the assertion
message BEFORE you run it again. The intermittence can be the finding.

## The replay drifts by less than a pixel from frame 1

**Symptom:** a deterministic replay reports small `dx` and `dy` that accumulate.

**Root cause:** the trace records the state AFTER each step. The replay paired
the controls of one frame with the state of the frame before it.

**Takeaway:** bit-exact equality is the only acceptance criterion. Examine the
alignment of (controls, state) before you suspect float precision.

## Gameplay timing changes when you add a read-only system

**Symptom:** hit frames move between two builds, although the new system writes nothing.

**Root cause:** some system pairs have no explicit order. A different node set
gives a different topological order. One build stays deterministic.

**Fix:** add an explicit edge for each writer pair whose order matters.

**Takeaway:** a test that pins exact timing also pins accidental order.

## Which of two bodies takes the hit changes between runs

**Symptom:** a loop takes the first qualifying row of a query or a `HashMap`.

**Takeaway:** query order is archetype order, and `HashMap` order differs for
each run. Order the candidates by geometry or by a stable id before you pick one.

## The body is frozen but still `Riding`, with its velocity

**Symptom:** position and arc length are bit-identical from frame to frame, and
velocity is not zero.

**Root cause:** a fixed epsilon was smaller than one ULP at a large arc length,
so the step past a joint rounded back to the joint.

**Fix:** make the epsilon relative to the quantity that accumulates.

**Takeaway:** the scale of a fixture is part of its coverage. Use a long lead-in.

## A one-line sign fix turns an unrelated test red

**Symptom:** you correct mirrored air control, and a body then hovers at a lip.

**Root cause:** two defects held each other up. No airborne test held a direction.

**Takeaway:** do not revert the fix and do not relax the assertion. Print the
state for each frame. A symmetry test must not sit on a knife edge that rounding
decides: change the fixture, not the tolerance.
