---
status: current
last_verified: 2026-12-23
---

# Portals

Portals connect room-space apertures through similarity transforms. The
simulation owns crossing, collision, and persistent physical state. Rendering
observes that state; it cannot change admission or traversal results.

## Ownership and composition

- `ambition_portal2d` owns paired openings, transit, cooldowns, the portal
  shot simulation, and the portal-specific schedule.
- `PortalSimulationPlugin` installs simulation without a portal gun.
  `PortalGeneratorPlugin` adds the generator's gestures and its pair's life.
  The combined `PortalPlugin` installs both for callers that need them.
- A portal generator opens its ends by shot (the portal gun) or by cut
  (`PortalOpens`). A move's `portal.cut` effect opens the selected end of a
  generator where it cuts; Ambition's `cut_adapter` places it.
- `ambition_platformer2d_runtime` supplies host schedule and input adapters.
  A game that does not install portals still uses the ordinary body movement
  authority.
- `ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission` is the
  general external-pose admission interface. `body::geometry::BodyGeometry`
  publishes material and portal geometry for supported queries. Gameplay code
  must not import a portal-specific pose API just to move a body.
- `ambition_platformer2d_core::frame` owns `Sim2`, `BodyMaterial`, canonical
  material partitions, and typed numerical refusal behavior.
- `ambition_portal2d_presentation` owns aperture glow, view windows, and
  carried-body capture/presentation. It does not own physics.

`PortalRooms` resolves installed portal capability by live room. A
multi-game host can include the portal crates for one game while another
room uses no portal systems. Keep queries and state scoped to the room and
session that own them.

## Crossing and material geometry

A `PlacedPortal` retains its authored opening length. Linked openings can
have different lengths; `opening_half_length()` no longer reduces both ends
to the smaller opening. `Sim2` composes translation, rotation, scale, and
reflection between room charts.

`BodyMaterial` records the body's persistent material scale, orientation,
and parity. A crossing carries that material into the destination chart.
The material model can describe parts of one body in multiple spatial
regions before and during a center crossing. Root motion and outside pose
requests use the movement authority and its refusal results.

Portal-aware casting is also used by projectile, hurt, strike, and
articulated-body contact paths. Check which path a consumer uses before
introducing another collision representation. Failed numerical or
partition queries must not be silently treated as valid misses.

One rule holds for every consumer: a portal changes where material is, and
does not create another gameplay owner. The parts of a body, limb or attack
cover the source shape without overlap, each with one composed map and its
path through the pairs. Several parts that meet one target are one hit. A
world box selects candidates only; the exact part decides contact. A part
that cannot be computed within the hop, piece, scale or work budget is a
typed refusal, never an uncut whole shape and never "clear".

Consumers share the maps and the cuts, not one shape or one selection rule:

| Query | Rule |
| --- | --- |
| Body material | A finite body goes through an opening only whole. The ends of the opening are contact (`frame/material_cast/rim.rs`). |
| Owned reach (a strike) | The wedge from the owner through the ends of the opening |
| Ray | Reach is spent in the first chart: each leg spends its world length divided by the cumulative scale |
| Water, climbing, physical touch | The admitted parts, by strict overlap; one body gives one response. A ladder met through a map that turns its up is touched but not climbed. |
| Sight | The eye and facing of the observer, not the camera centre |
| Teleport | A new admitted place with no path between |

An authored portal is anchored to its wall face by the LDtk adapter when a
matching face exists. Shots and cuts use `seat_on_surface` when they hit a
surface. The opening slides to the nearest center that fits. Adjacent
flat tiles form one face. A gap, a projecting ledge or the end of a
slope limits the space. A short face rejects the opening. Portal
IDs are authored/content identities; Bevy entities are runtime handles.

## Connections, channels and held pairs

- `PortalConnection` is made when two ends first name each other. It keeps
  its map convention for its whole life, whatever its hosts or the gravity
  do later. Each end states a `PortalConventionPolicy` (LDtk field
  `convention`): rotation is the authored default, and a gun's pair is
  automatic. There is no global convention; `PortalTuning` has a developer
  override only.
- `resolve_portal_links` gives each link group of a live room a channel pair.
  The group keeps that pair, and each end keeps its end, while the group
  lives. A change to one pair never renumbers another. Color is only a look.
- A module holds a pair through `HeldPortalPairPort` and reads what became of
  each slot: the state of the connection (`HeldPairOutcome`) and whether the
  latest ask was taken (`HeldPairRequest`) are two facts. A refused update
  keeps the accepted ends. A narrower opening waits while a body straddles
  the pair.
- The held record keeps the room of the ask, apart from the ends. A holder
  that changes rooms leaves its pair closed behind it and opens a new one.
- A pair with a body in it is not closed on that body. It drains first, also
  when its holder is gone. Each road that closes a pair ends the transit
  cooldowns that name it, because a later pair can reuse the channel.
- A portal reset clears only the room that it names. A New Game clears all.
- A publication during a room replay replaces only the replayed room. It must
  not erase the links, straddles or budgets of the rooms that are hidden.

## Motion through a pair

The movement owner takes the crossing; the portal phase only publishes it.
`step_motion`, loose items and projectiles each step up to the crossing, move
the root there, and spend the rest of the tick in the exit's chart under
their own law. `portal_transit` publishes the crossings that the step took. It
finds no crossing of its own and moves no body.

- A crossing step commits completely or not at all. A refusal restores the
  state from before the step, and the retry uses the narrowed portals for
  that whole step. A later reader keeps the step's restriction.
- A step reads the pairs that it was admitted against (`AdmittedPortals`),
  not the portals as they are later in the tick. An opening that is made
  after motion did not exist earlier in that tick.
- Contact readers use the legs before each crossing and the arrival leg, each
  over its own part of the tick. No reader draws a segment across a crossing
  or a relocation.
- Velocity follows the moving frames: `v_exit = u_exit + scale * Q * (v_entry
  - u_entry)`. An aperture publishes its rate per shared second; a body's
  stored speed is on its own clock. `ClockRate` converts at the crossing and
  the contact. Do not mix the two rates or divide by a stopped clock.
- A portal on a moving host follows the motion that the host was accepted to
  make. A host that may stall first tests its move against the part of a
  body that is through the pair. A portal on a changing line binds to a
  segment and fraction, not to a distance along the line.
- Candidate selection can only include too much. A link that was visited by
  one path can still be reached by another path in a different region, and a
  full turn is not a still aperture.

## Rendering

The portal presentation crate draws the opening, the mapped view, and
portal-carried body material. It publishes visual occupancy before a body's
root crosses, and it uses physical material transforms for scale and parity.
A capture is a derived image of a view, not an alternate motion authority.

Every presentation reader uses one sample of the body: its drawn place and the
material, eye and side of the leg that it is drawn on. An opening is drawn at
the same time (`PortalPresentedTime`). The camera folds each transfer once, in
order, and only when the body is drawn past that crossing. A rewind gives an
abandoned transfer back. A path with more legs than the presentation keeps is
an explicit cut. Portal rules resolve for the room that a view frames, not for
one active room.

A window belongs to one observer. An open window captures every presented
frame at every quality tier, with the view's pixel density; a tier may only
cap how many windows are open. A window over the cap shows no view, never an
old picture. All wanted windows are ranked together before capture storage is
given out.

Independent bodies must keep their own partition and depth semantics even
when presentation shares capture resources. Window resolution, recursion,
and carry capacity are renderer budgets rather than gameplay rules.

## Invariants

- A rejected movement or transit does not partially commit body motion,
  movement history, or dependent gameplay state.
- Passage geometry comes from canonical material, not an unrelated sprite
  envelope or player-specific collision path.
- Crossing composes scale, rotation, and reflection deterministically.
- Reset, room replacement, and restore do not retain foreign-room links,
  transit latches, or cooldown state.
- The active portal capability is optional. Portal-free providers must not
  import portal-specific gameplay interfaces.
- Headless and visible apps compute the same authoritative physics.

## Finding the current implementation

```bash
python scripts/agent_query.py "portal simulation transit material"
python scripts/agent_query.py crate ambition_portal2d
python scripts/agent_query.py crate ambition_portal2d_presentation
```

For behavior, use the real portal lab with an unequal-width pair, a body
whose pose shows reflection, and physical contact on both sides. For
regressions, use focused simulation/headless acceptance, then inspect a
rendered capture for alignment. Do not add a second proxy geometry model or
expand unit tests solely to grow coverage.

Active incomplete work and acceptance criteria live in
[`../planning/engine/portal-parts-similarity-and-chirality.md`](../planning/engine/portal-parts-similarity-and-chirality.md),
not in this evergreen system description. For a body near an opening, inspect
`body.material`, `body.regions` and `portal.apertures` with the
[geometry observers](developer-tools.md#authoritative-geometry-observations).
