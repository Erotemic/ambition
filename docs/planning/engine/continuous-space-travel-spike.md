# Continuous surface-to-space travel: the design spike

**State:** OPEN design spike (story mechanics SM18,
[`../game/story-mechanics.md`](../game/story-mechanics.md)). No code is
selected by this page. It states the one experiment that must answer
before any space-travel code, and the decision that experiment informs.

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
