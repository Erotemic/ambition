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

## The design (Jon, 2026-12-22)

> "I think space should be fairly large and open, and the different worlds
> should be their own LDTK files [...] anywhere where there's like a ceiling
> opening could be somewhere where you could potentially land. It's basically
> a transition from the sky of one world into space, and then from space into
> the sky of another world. [...] the camera can rotate pretty much freely
> when you're in space, and then it aligns to whatever gravity field of the
> world that you're in. So we would just really need to build the seamless
> transition between the sky and the space, and then the other sky."

- **Space is a world of its own:** one large, open level file. The time
  between worlds is part of the trip, and there are things to find in it.
- **Each world keeps its own level file and its flat ground.** A room whose
  sky is open can be left upward and entered from above.
- **A planet in space is a round body.** Its rim stands for the world's flat
  map: a place along the ground is a place round the rim. So where you come
  down picks where you land, and where you leave is where you come out.
- **The camera** turns freely in space and turns to the planet's down as the
  ship enters its pull. By the time the sky begins, down is the room's down,
  so no room has tilted gravity and nobody walks on a curve. CV3 and CV4 do
  not block this. `CameraReferenceFrame::SubjectFrame` already turns a view
  to its subject's down; start there.
- **Warp** shortens the long legs. The screen can not show where a fast ship
  is going, so (proposed) the player picks a destination first, the ship
  stands at the trailing side of a wide view, and warp ends by itself at the
  planet's pull.

## Second pass: the seam

Prove sky to space to another sky before anything else.

1. **One small space world** with two planets, one existing outdoor room of
   Science with an open sky, and one new small world with a flat landing.
2. **One plain vessel** the player boards, flies and leaves.
3. **The seam:** at the top of the open sky the room gives way to the rim of
   its planet, with the same place, speed, heading and screen angle on both
   sides. As the ship climbs, the view pulls back, the sky thins to stars and
   the ground's far edges bend down, so that the last picture of the sky and
   the first of space agree. Coming down is the same in reverse.

Rooms can already join with no fade (`LoadingZonePresentation::Continuous`),
and more than one room can be live. Not known: whether two rooms of
different worlds can be drawn at once over the seam, or whether one matching
picture is enough. Find that first; it decides the build.

It passes when a player boards, crosses and lands with no cut, no loss of
control and no hitch, from either side of a planet; a sync-test session with
a rewind across the seam stays identical; and the cost holds in a release
build. Film it, and let Jon fly it, before any voyage content.

After it: warp, things to find in space, more worlds with open skies.
