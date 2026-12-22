# Continuous surface-to-space travel: the design spike

**State:** First pass RUN 2026-12-22; second pass OPEN (story mechanics SM18,
[`../game/story-mechanics.md`](../game/story-mechanics.md)). No code is
selected by this page. The findings below answer the experiment's first
question with the engine as it is; the decision table then points to the
"walking fails" row.

**Customer:** the story's Ship of the Imagination voyages: a learned
technique that manifests a small vessel and flies it from a planet's
surface, through the sky, to another planet in the same dimension, with
no loading zone in between. The story asks for a smooth, consistent
crossing, not a literal astronomical simulation.

## What exists

- Per-body gravity and directional gravity zones
  (`ambition_platformer2d_shared_tangle::gravity`). A zone is a box with
  one fixed direction.
- One static circular world is planned as CV4 in
  [curved surfaces and local gravity](curved-surfaces-and-local-gravity.md);
  that page says not to build CV5 (a named surface field) or moving
  planets yet.
- Free flight (`AbilitySet::fly`) and the TwinTrack spacecraft, which is
  permanent free flight with no gravity.
- Rooms and edges: open-world residency keeps more than one room live,
  and a "Continuous" room exit changes only how a crossing looks.
- A space layer that the space elevator reaches through a room crossing
  ([world layers](../game/world-layers-and-travel.md)).

## The question

Can one long, continuous region carry a body from standing on a planet,
through a gravity transition, into free flight, and down onto a second
body, while rooms stream in and out under it, without a visible crossing
and without breaking rollback, portals or the camera?

## The spike

Build it in a throwaway branch, in one development room set. Measure,
then delete the branch and keep the findings.

1. **One planet.** A circular body (CV4) whose gravity points to its
   centre while the body is within its well, as a gravity source rather
   than a box zone.
2. **One moon.** A second, smaller circular body at a fixed position,
   with its own well. Where the wells meet, the stronger pull wins; a body
   between them falls toward one of them.
3. **One vessel.** A mount (ADR 0020) with free flight and thrust. A body
   that boards it in a well rises out of the well under thrust and flies
   free outside both wells.
4. **Streaming.** The region is several rooms joined by continuous edges.
   The vessel crosses at least two of them on the way.

## What to measure

| Question | Pass |
|---|---|
| The walker on a curved surface | A body walks once round the planet with its feet on the surface and its pose upright to the local down, at 60 Hz, with no stall or tunnel. |
| The handover between wells | A body that leaves one well and enters the other changes down smoothly; no frame has two downs. |
| Rollback | A sync-test session with a rewind across the handover and across a room edge stays bit-identical. |
| Streaming | The vessel crosses two room edges at full speed with no hitch the player sees, and no body is left behind in an unloaded room. |
| Camera | The camera turns with the local down without a snap. |
| Cost | The region's sim time per tick at 144 Hz on the VM, with Tracy off. |

## The decision it informs

- **All pass:** select CV5 as a gravity-source field, a pilotable vessel
  form for the Ship of the Imagination, and a continuous-region room
  layout. Write the work as numbered cards on this page.
- **Walking or rollback fails:** keep planets as authored set pieces
  (a room per orbit, crossings dressed as a continuous flight), and say so
  to the maintainer before any voyage content is authored.
- **Only streaming or cost fails:** keep the planets and the vessel, and
  put a short dressed transition where the space leg crosses rooms.

The maintainer decides between these with the measurements in hand.

## Findings, 2026-12-22

The spike ran against the engine as it is: no circular world exists (CV4
in [curved surfaces](curved-surfaces-and-local-gravity.md) is unbuilt, and
it needs CV3, the continuous-down walker). Each question was measured with
a throwaway app test in the sandbox (debug build, 60 Hz fixed step); the
test was deleted after the run, as this page asks.

| Question | Measured | Result |
|---|---|---|
| The walker on a curved surface | A room's ambient down turned 20 degrees off vertical, the player walking on a flat floor for 120 ticks: on the ground 0 of 120 ticks; it slid 595 px. At 45 degrees: 0 of 120, 684 px. Control, vertical down: 117 of 120, 403 px | **Fails.** The walker grounds only on a cardinal down, as the curved-surfaces page predicts (CV3) |
| The handover between wells | The room's down flipped from +y to -y mid-air: the body's height stayed continuous and turned smoothly (229.99 at the apex, no jump), and each tick had one down | **Passes** for a turn of the whole room's down; a per-body field between two wells is not built |
| Rollback | Not run across a gravity handover. The rewinding schedule restores a room's ambient down (`BaseGravity` logs each turn for a rewind) | **Not measured** |
| Streaming | The train lab ([story mechanics SM1 T2](../game/story-mechanics.md)): a rider carried across a room edge at 200 px/s arrives on the same car | **Passes** at train speed; a vessel's speed is not measured |
| Camera | Not measured | — |
| Cost | 12.2 ms a step in the debug build (opt-level 0, the lab room); not comparable to the 144 Hz release budget | **Not measured** in release |

**Outcome:** the walking question fails, so the decision table's second
row applies: keep planets as authored set pieces (a room per orbit, the
crossings dressed as a continuous flight) unless the maintainer chooses to
build CV3 and CV4 first. A later pass repeats the table after CV4, with a
release build and a sync-test session across the handover.

**Decision (2026-12-22, Jon):** the flight is continuous. Authored set
pieces with scripted crossings, this table's second row, are rejected: they
are the loading zones the story asks to avoid.

## Second pass: a flat-ground prototype

Only walking round a planet failed, and the voyages do not need it. The
prototype keeps each planet's ground flat with an ordinary vertical down.

1. **Two planets** and the space between them, as rooms joined by
   continuous edges.
2. **One vessel** a body boards on the ground, flies up and steers with no
   change of control, then lands and leaves on the other planet.
3. **The view** changes with height: the sky thins to space, the planet
   below becomes a body with an edge, and the destination grows from a point.

It passes when a player boards, crosses and lands with no cut, no loss of
control and no hitch at the room edges, a sync-test session with a rewind
across an edge stays identical, and the cost holds in a release build. Open:
how the ground becomes a round planet seen from space, and how the pull
turns when the destination is not below. Round planets to walk on (CV3, CV4)
can follow and do not block this.
