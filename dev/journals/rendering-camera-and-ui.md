# Lessons: rendering, camera, menus and UI

Each entry starts with the symptom. Search for the symptom words first.

## The frame rate falls from 120 to 20 fps, in every binary

**Root cause:** the GPU went off the bus, and the host used `llvmpipe`, a CPU
rasterizer. The new code was not the cause.

**Takeaway:** find which adapter rendered the capture before you read one symbol.
Then compare the same binary before and after in the SAME environment.

## The laptop frame is slow, but the desktop profile says the GPU is idle

**Root cause:** a display scale of 2 gave four times the pixels, and MSAA
multiplied that again. A result from a large GPU does not transfer.

**Takeaway:** read the real framebuffer size (fragment shader invocations) before
you read a time. A CPU rasterizer gives pictures, never timings.

## Boot decodes hundreds of MB for one decorative prop

**Root cause:** `page_count()` returns the highest page index plus one. The
loader read the full span, not the sparse set that is used.

## A second camera renders black, purple, or only gizmo lines

**Symptom:** the meshes exist, but a new `Camera3d` over the 2D game shows nothing.

**Root cause:** the follow and parallax systems query `With<Camera>`, so they
moved the new camera too.

**Fix:** narrow each query to a marker or to `With<Camera2d>`.

**Takeaway:** when "nothing renders", print `ViewVisibility`, the camera's
`GlobalTransform` and the entity count BEFORE you touch materials, MSAA or the
pipeline. Cameras that share a window must have the same `Msaa` value. A second
camera can also take the implicit default UI camera, so the HUD vanishes.

## A `bevy_lunex` face is empty or has zero size

**Root cause:** the face had no `UiLayoutRoot::new_3d()` and no `Dimension`, so
its children resolve against nothing.

## Menu layers flicker when the cube turns, or glyphs become solid squares

**Root cause:** `AlphaMode::Blend` writes no depth, so layers in one plane sort
in an unstable order. `Opaque` on everything draws the transparent texels too.

**Fix:** `Opaque` for solid planes, `Blend` for textured planes, and a different
depth band for each layer.

## The menu cursor highlight never shows, although the logic is correct

**Root cause:** a rebuild ran after the writer, or the `Changed<T>` reader ran
before it. The unit test used the correct order, so it passed.

**Takeaway:** when correct logic shows nothing, suspect order and change
detection. Test the real registration order.

## Hover works, but `Pointer<Click>` never fires

**Root cause:** a click needs press and release on the SAME entity. The menu
builds its controls again on hover, so the pressed entity is gone.

**Fix:** store the action at press, and run it at release.

**Takeaway:** a press event also goes to each ancestor under the cursor. Do not
clear the stored action for a target that is not interactive. Bevy UI nodes give
no pointer hits without the `bevy/ui_picking` feature.

## "Renders for one frame, then vanishes"

**Root cause:** a second backend used the marker component that the first
backend uses to despawn its own entities.

**Takeaway:** this is a DESPAWN symptom, not a render symptom. Search each
`despawn` whose query matches a component of the entity. Two presentations of one
model must not share the markers that either one despawns by.

## All bosses render the generic sheet

**Root cause:** a boss is also an actor. Two systems could claim the entity, and
the first one inserted an animator that made the correct one skip it.

**Fix:** decide ownership from identity before either system runs. A different
order, or a `Without<T>` filter, only moves the race.

**Takeaway:** a silent fallback that looks plausible becomes permanent. Log it.

## The sprite is blank, or a character is invisible

**Symptom:** the sheet is transparent, and `body_pixel_bbox` has `w: 0`. No tool complains.

**Root cause:** an SVG path was absolute or missing, so each part drew nothing.

**Takeaway:** a sheet with no opaque pixel is never intentional. Examine the
picture, not only the manifest.

## A sheet panics on the first frame, or animates the wrong row

**Root cause:** the sheet has no `idle` row, and the runtime falls back to `Idle`.

## The game draws a coloured quad, or a round comes from the wrong place

**Symptom:** a missing asset that looks like a code defect. "It works on my checkout."

**Root cause:** generated art is not in Git, and the resolver falls back silently.

**Takeaway:** presence and freshness are different checks; a file that does not
exist cannot be stale. A symmetric quad cannot show a wrong flip. A probe that
samples after `app.update()` reports one tick of TRAVEL as the spawn offset.

## The body jumps on screen by the portal separation at a transit

**Symptom:** `body screen-space continuity: got …, expected …`, and the delta is
the distance between the two portals.

**Root cause:** no order edge between the system that publishes the body view
and the system that makes the presented pose from it. The camera used one
presented pose and one simulation pose.

**Takeaway:** do not mix the presented (frame-clock) pose and the authoritative
position in one calculation. "Two clocks, so it is structural" was the wrong
diagnosis; look for the missing edge first.

## The camera moves during a jump at the edge of a camera zone

**Symptom:** an ordinary roof jump moves the view by a large part of its height,
although `active_camera_zone` stays `None`.

**Root cause:** a zone had a weight in a band OUTSIDE its area. The diagnostic
label showed only the largest weight.

**Fix:** activation, composition and response are separate policies now. The
zone samples the feet and has an exit margin.

## Bevy panics at startup with `B0001`

**Root cause:** one system has two mutable queries over `Text`, `Visibility` or
`Node`, and Bevy cannot prove that they are disjoint. `cargo check` does not see it.

**Fix:** use one query with a role marker for each widget, or `Without<T>`
filters. `ParamSet` alone did not correct it.

**Takeaway:** start the app after a change to a UI system. The first panic can
hide a second one.

## `is not a Bundle` for a complete spawn tuple

**Root cause:** one element is not a component in this Bevy version. For
example, `BorderRadius` is a field of `Node` now.

## The menu costs a frame-rate cliff while it is open

**Root cause:** `is_changed()` was the rebuild test. Host systems take `ResMut`
while the player only navigates, so the test was true on each frame.

**Fix:** compare values.

**Takeaway:** two suspects were measured and are false: `bevy_lunex` does not lay
out idle faces each frame, and the settings clone has no heap allocation.

## A test finds the wrong text, and a dependency looks load-bearing

**Symptom:** you remove a plugin that nothing uses, and a title test fails.

**Root cause:** the test found the title by its words. Two entities had the same
words, and the plugin changed the archetype order.

**Takeaway:** a bisect proves correlation. Select an entity by role, and assert
that the match is unique.

## Touch buttons say `E`, or a menu ignores touch

**Takeaway:** a touch label names the action, not a key. Menus read
`MenuControlFrame`, and gameplay reads `ControlFrame`. A new touch button needs
the layout, the hit test and the edge fold.
