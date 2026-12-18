# Scenery edge-visibility audit — calibration experiment record

Experiment for [docs/planning/game/scenery-edge-visibility-audit.md](../../../docs/planning/game/scenery-edge-visibility-audit.md).
Python-only: no Rust changes, no authored-content changes. LDtk worlds,
`prop_sheets.ron` and the map-asset submodule are read-only here; all
annotations live in the sidecar `annotations.json`, and captures are
git-ignored artifacts under `captures/`.

## What was built

| module | role |
| --- | --- |
| `sea/ldtk.py` | read-only LDtk reader: SceneryCard/Prop entities, fields, IntGrid |
| `sea/room.py` | room records via the sanctioned `scene_authoring.room_geometry` (world-space quads, published frames, terrain overlay) joined with authored `cover`/`core` metadata |
| `sea/driver.py` | audit renderer driving `scene_preview`'s compositor (`Camera`, `_fragment`, `_compose`) with exact LDtk-box corners; returns the per-pixel pick buffer; viewport culling and `hide` |
| `sea/check.py` | region projection + pick-buffer classification (self / other card / terrain / clear) |
| `select.py` | candidate census + camera-invariant structural gap screening → `candidates.json` |
| `annotations.json` | sidecar marked regions per kind (attach band, gap probe, edge regions) |
| `audit.py` | camera sampling + three-outcome classification → `audit_report*.json` |
| `capture_overlay.py` | annotated `capture_scene` screenshots (production perspective view) |
| `view_heights.py` | per-room gameplay view height from engine art snapshots |

## Projection facts established (verified against source + engine snapshots)

* Desktop production renderer is `perspective` (`game/ambition_app/src/app/cli.rs`):
  `SideOn` mode (yaw 0, pitch 0) + perspective projection, fov 22°, fronto-parallel.
* Eye distance `D = view_height / (2·tan(fov/2))`; a point at depth `z`
  (positive toward the viewer) magnifies by `D/(D−z)` relative to the play plane.
* Screen mapping in room coordinates (y down): `sx = W/2 + (x−cx)·k·m`,
  `sy = H/2 + (y−cy)·k·m`, `k = f/D`, `f = (H/2)/tan(fov/2)`.
  Verified against a capture: y-down colour overlap 0.186 vs 0.058 for the
  y-flipped convention and 0.065 for a shifted baseline.
* `PLAY_PLANE_Z = 0`; camera center and visible world size come from the
  capture's art snapshot (`views[0]`) — ground truth, not reimplemented policy.
* Gameplay view height is camera-policy output: 320 world units × effective
  zone zoom (floor 1.0). Measured: 368 for five calibration rooms, 320 for
  reedwater (authored zoom 0.9 floored to 1.0). `view_heights.json` holds the
  per-room values. Slatepine's authored zone zoom 1.23 did not appear in its
  snapshot (presented 1.0) — zone-zoom application is not a flat formula;
  snapshots win.
* Under a fronto-parallel camera, panning shifts nearer cards more than
  farther ones (perspective parallax), so occlusion verdicts do depend on the
  camera center; the audit samples a 5×4 grid of clamped camera centers.

## Outcome vocabulary

* `attached_geometric` — attach band touches terrain in world space (gap ≤ 2).
* `attached_apparent` — no 3D contact, but the probe meets ground-like art
  (`floor|verge|bank|meadow|ground|grass|path`).
* `floating_visible_gap` — the probe shows background: separation is visible.
  This is the bad outcome the audit exists to find.
* `floating_concealed` — no contact and the seam is covered by arbitrary nearer
  art (not ground).
* `uncertain` — none of the above; needs human review.
* `probe_offscreen` — the card is on screen but its seam probe is not, so this
  camera cannot judge attachment; excluded from the verdict, not "uncertain".
* `never-on-screen` (verdict) — no camera sample frames the card at all.
* Per-sample visibility notes: `attach_visible`, edge hidden/self fractions.

## Results

17 calibration placements across 6 fantasy rooms, 20 clamped camera samples
each (5×4 grid), per-room gameplay view height from engine snapshots.

| verdict | count | placements |
| --- | --- | --- |
| attached | 10 | valley walls (geometric), ceiling root drapes (geometric), reedwater oaks (geometric), brackenford turf fringes (apparent — seam buried under valley-floor/verge cards) |
| floating_concealed | 2 | mountain_shelter root drape (gap 128.6, seam hidden behind `cave_granite_eroded_roof` at 20/20 samples); hobford_lane turf fringe (gap 22.0, 1/20 on-screen) |
| never-on-screen | 5 | all five sit **entirely outside their room's bounds** (negative x or past room width): brackenford `short-turf-2@1`, mountain_shelter `hanging-2`, gate_clearing `oak-right@2/@3`, hobford_lane `east-wall@3` |

Findings:

* **29% of the sampled placements are invisible.** Five of seventeen fringe /
  tree / wall / drape placements lie wholly outside the room rectangle, so the
  clamped follow camera can never frame them. The structural gap screen cannot
  see this; only the viewport check does. Authoring value: these are candidates
  for removal or relocation, independent of edge visibility.
* **The hidden-vs-visible distinction works.** The mountain_shelter drape is
  geometrically floating (gap 128.6) yet its seam is fully concealed by a
  nearer cave-roof card at every camera — `floating_concealed`, not a visible
  gap. The checker separates the two.
* **Apparent attachment is real.** Brackenford fringes have no 3D contact
  (gap 31.3) but their seam probe meets valley-floor art (ground_fraction 1.0)
  — they read as attached on screen.
* **No naturally floating-visible placement exists.** `floating_sweep.py`
  framed and probed all 36 in-bounds fringe/tree/drape cards across every
  fantasy level: zero floating candidates. The authored content is clean —
  every visible separation is either attached or concealed. This is itself a
  result: the bad class does not occur naturally, so the calibration set needs
  a constructed control rather than a found one.
* **The classifier is validated against constructed truth.**
  `synthetic_witness.py` builds a tiny in-memory scene (terrain + three tree
  quads + one nearer cover card) and checks each verdict against its geometry:
  planted → `attached_geometric` (probe meets terrain, ground=1.0); floating →
  `floating_visible_gap` (probe empty=1.0, clear space); concealed →
  `floating_concealed` (probe covered by the nearer granite-roof card,
  ground=0). 3/3 match. The witness uses opaque quads on purpose: it tests
  projection, depth ordering and occlusion, not art.
* Projection model verified against an engine capture (y-down colour overlap
  0.186 vs 0.058 flipped vs 0.065 shifted baseline).
* Camera clamp: all six rooms use the default `RoomBounds` clamp, so the
  out-of-bounds verdicts hold; no calibration room uses `ZoneBounds`/`None`.

Reproduce:

```bash
python3 view_heights.py                     # per-room view heights (engine snapshots)
python3 audit.py --room <room> --tag _<room>  # one process per room, parallel
python3 floating_sweep.py                  # search all levels for a floating case
python3 synthetic_witness.py               # known-truth classifier check (3/3)
```

## Divergences and limitations

* The audit renderer is the authoring preview's compositor, not the engine's
  GPU card view: lighting, haze and the parallax backdrop are absent. Depth
  ordering and projection match; photometric detail does not. Calibration
  against `capture_scene` renders is the cross-check.
* Camera sampling is a 5×4 clamped grid, not the player-reachable set; zones
  with `target_offset_y` (hobford_lane "lookout") shift the engine camera off
  the player and are not modeled per-sample.
* Terrain occluders are the Collision IntGrid run-length solids; the engine's
  textured terrain skin mesh may cover slightly different pixels.
* Room-transition visibility (cards seen from an adjacent room during a
  loading-zone handoff) is out of scope for the first pass.