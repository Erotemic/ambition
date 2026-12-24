# Portals: open work

**Scope:** what is left to do for portals. How portals work now, and the rules
that a change must keep, are in [the portal system page](../../systems/portals.md).
Do not start a new portal feature without a request from Jon
([work that no queue selects](../queues/README.md#work-that-no-queue-selects)).
Correct a defect when other work meets it.

**Authority:** [PORTAL-SIMILARITY](../queue.md#portal-similarity--canonical-parts-and-scaled-mirror-portals)
is the row; the ruling is the 2026-11-06 row in
[maintainer decisions](../maintainer-decisions.md).

## Reflection is a policy boundary, not an angle

After a reflecting pair, a camera with the continuous mode keeps the body in
place on the screen but shows the far side unmirrored, with no stated cut. What
the window showed mirrored swaps left and right at the crossing.
`CameraChartTransit` carries only a roll, and `camera_roll_for_portal_transit`
returns zero for reflecting wall pairs.

A reflection changes the sign of the camera basis. No easing can bring the sign
back, because the basis would have to go through zero. So the choice is between
two policies: the view keeps the mirrored chart until another crossing or a
stated reframe, or it returns to the unmirrored chart by a named cut or fade.
The question is [Q189](../awaiting-maintainer-decision.md#q189--after-a-reflecting-portal-pair-does-the-camera-show-the-mirrored-world-or-cut-back-to-an-unmirrored-one).

- Keep the `Pop` mode for an intentional cut. Do not make a request for the
  continuous mode fall back to it without saying so.
- The camera never mirrors the controls or the body.

**Acceptance:** a reflected scene with an asymmetric landmark shows the selected
policy at the crossing, and the physical and input state do not change with it.

## Defects and identity debt

| Item | Current source | Wanted |
| --- | --- | --- |
| Checksum of a held pair | `HeldPortalPairs::encode_cursor` omits `phase` and `closes_on_use`. A rewind restores both, but two peers that differ in them have equal checksums | Encode both, and raise the rollback schema version |
| Lifetime of a generator's pair | `despawn_orphaned_portals` compares pair numbers over all rooms. A generator with the same number in another room keeps an orphaned pair open | State what owns the pair (an item, a body's capability or a shared network) and in which room, and compare that |
| Channel as identity | `PortalTransit`, `PortalBackside` and the cooldown name a pair by its channel, which a later pair can reuse. The known roads clear them when a pair closes | A latch names the connection. `PortalConnection` already names the partner end |
| Authored link names | `PortalSchema.link` is hashed as it is written. Two copies of one assembly in a room make one group of four ends, which is closed at run time | Preparation binds local names to the [assembly's occurrence](reusable-authored-world-composition.md) and refuses a malformed pair with its source |
| `channel_index` of an authored move | `smash_portal.rs` refuses a value under 8, but the value is only a look now | Remove the refusal when the field becomes a look in the data |
| Stamp of a loose item's or a shot's record | The body systems stamp `SweepSample::tick`; items and shots leave it 0, so their readers cannot reject an old path | Stamp them, then move their readers to `of_step` |

## Presentation work with no selected customer

- **Reuse of a finished picture.** The carry captures each family again, also
  when a composed image of the whole family exists. Feed that image to the same
  cut and map only when it holds the complete family: children, gear, glow and
  materials included. All other drawables keep the capture. Independent bodies
  keep their own roots and depth.
- **Partly covered opening.** `compute_cone` reduces the sight rays to one
  fraction. An opening that is covered on its left and one that is covered on
  its right can get the same window. More rays do not help, because the
  positions are dropped. Keep the visible intervals if a scene needs it.
- **Unused view map.** `view::map_viewpoint_frame` has no caller and ignores
  scale and parity. Delete it, or replace it when Q189 lands.

## Known limits

- A resize of a held pair is a cut at the start of the tick, not a continuous
  change of the opening.
- One body in the openings of two adjacent pairs: the roll of the first is not
  carried into the second.
- A host that may stall reads one pair and a fixed exit, and does not read the
  finite ends of the opening. The motion of the exit's own host is not read.
- Recovery from a squash and ejection test a pose against solids directly, not
  through the pose admission.
- Within a step that crosses, solid boxes are at their place at the end of the
  tick, and the carried acceleration is not turned for the rest of that step.
- A line that stretches along a turning opening uses the rigid fit.
- Frame time on a GPU is not measured, on a displayed host or on a device. A debug-build count found that a cache of
  prepared cells would save about two percent of a step, so none was built. Do
  not add one without a profile that shows the cost in a release build.

## Forbidden regressions

The rules in the [system page](../../systems/portals.md) are the contract. In
particular, do not bring back:

- a transit phase that moves a body or finds its own crossing;
- a position fix after the step for a body that does not fit the opening;
- one visit per link in candidate selection;
- a global map convention;
- a stale or blank picture in an open window;
- a branch in the portal code for one character or one kind of drawable.
