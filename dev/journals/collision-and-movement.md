# Lessons: collision and movement

Each entry starts with the symptom. Search for the symptom words first.

## Wall-cling teleports the player to the wall top or far edge (`y=-23`)

**Symptom:** one frame moves the body hundreds of pixels on y with `vel=(0, 0)`,
`on_wall=true` and `cling=true`. Small arenas pass. The full room fails.

**Root cause:** the body touches a tall wall edge to edge, and its y range is
inside the wall's y range. The y sweep gets a `TOI=0` hit from the side wall and
snaps the body to the end of the wall.

**Fix:** reject a side contact before you accept a
y-sweep hit. Process one-way platforms before this guard.

**Takeaway:** "not strictly overlapping" does not mean "a valid contact for this axis".

## Flying along a wide ceiling teleports the player out its far X edge

**Symptom:** a body that flies LEFT along a ceiling jumps RIGHT, out of the
room, in one frame. The displacement opposes the velocity.

**Root cause:** the same defect on the other axis. A parallel graze gives a hit
that is not immediate, so a guard for immediate contacts did not run.

**Fix:** resolve on the other axis when the exit there is shorter, for immediate
and other contacts.

**Takeaway:** when you guard one axis of an axis-separated sweep, guard the
other axis too. A clamp to the world bounds is harmful: border walls are at the
edge, so the clamp puts the body inside the wall. Call the sweep directly with
the captured (pos, vel, size, dt); a high-level "fly around" test does not hit
the exact graze.

## The boss flew out of bounds and hovered above the arena

**Symptom:** a flying body moves in one tick to exactly minus half its height,
and x does not change.

**Root cause:** a penetration resolve had no limit. An oversized body with no
gravity always overlaps geometry, so the resolve sent it to a far face.

**Fix:** a contact resolve moves a body by its own half extent at most. Reject a
larger snap, and let velocity carry the body out of the near face.

**Takeaway:** a one-frame jump on one axis to plus or minus half a size is a
pushout, not physics. Look for the resolve with no limit beside a sibling that
has one. Make the recorder see every body, not only the player.

## Ledge grab puts the player above the world in a teleport loop

**Symptom:** the trace shows pairs of `CollisionCorrection` events with equal and
opposite deltas, and no input edges between them.

**Root cause:** the snap probe tested local clearance against blocks, but not
the world bounds.

**Takeaway:** each snap to a target (ledge, blink, mantle, teleport) must reject
a target outside the world in the same probe that tests block clearance.

## An enemy or NPC falls through, snaps, or collides unlike the player

**Root cause:** the body had its own collision code.

**Takeaway:** one sweep serves every body. Do not add a second sweep for an
actor type. A contact normal is geometry; "floor", "wall" and "stomp" are game
meanings that depend on the body's own frame.

## A crawler hangs in the air beside a wall, or its contact is wrong there

**Symptom:** floors and ceilings are correct. Vertical faces are not.

**Root cause:** the code asked "how long is the body along the surface?" and
read the world axes. A test expected the floor value on all four faces, so it
encoded the defect that its name denies.

**Takeaway:** resolve body extents in the frame of the surface. When a fix turns
a test red, read its expectation before you read its subject. A change to where
a body SITS is also a contact change.

## Knockback launches the body in the wrong direction, or attack fires behind

**Symptom:** you move left and attack, and the attack comes out as a back attack.

**Root cause:** the raw axis (+x is screen right) was read as a facing-relative
direction (+x is forward).

**Takeaway:** name the frame of each vector. Convert at one place.

## The grapple, dash or launch goes only a few pixels

**Symptom:** the impulse test reads the full launch speed, but in a full
simulation the body moves about one body width.

**Root cause:** drag removed the one-shot impulse in a few ticks. The unit test
examined the velocity after one tick, not the distance.

**Takeaway:** assert the distance that the player gets, in the composed simulation.

## One room takes seconds for each frame while a body crosses a portal

**Symptom:** a refused movement keeps its velocity, and the next tick repeats
the same refused search until it reaches `WorkLimit`.

**Root cause:** each body received every portal link in the room. A refused step
froze the body and kept the state that caused the refusal.

**Takeaway:** give a query only the links that the body can reach. A refusal must
change the state that the next tick starts from. Do not turn a refused query into a miss.
