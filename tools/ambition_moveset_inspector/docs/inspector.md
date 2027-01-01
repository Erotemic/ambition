# Moveset balance inspector

Frame data, hitbox geometry and cross-roster comparison for Ambition's smash
cast, without loading the game.

## Launch

```bash
tools/ambition_moveset_inspector/serve_inspector.sh --open
```

Serves the UI at <http://127.0.0.1:8777>. The bundle is a cache of the cast the
composed game resolves, not a second cast: the launcher re-exports it at every
start (about 7 s with a debug exporter), and the page's **Re-export** button
re-makes it after a content edit (`POST /api/export`). A failed or missing
export serves the previous bundle, and the page shows its date and whether a
newer exporter exists. `--no-export` skips the export for a quick restart.
Building is explicit rather than automatic:

```bash
tools/ambition_moveset_inspector/serve_inspector.sh --build --open
```

`--build` refreshes exactly the three binaries this inspector uses:
`moveset_export`, `moveset_takes`, and `moveset_render`. It pins the process to
the debug binaries that command just produced, so an older release binary cannot
win discovery. Without `--build`, the wrapper and Python server both choose an
explicit `AMBITION_MOVESET_*` override when present, otherwise the newest
executable under `${CARGO_TARGET_DIR:-<repo>/target}/{release,debug}`.

The wrapper prints the chosen path and build age for every binary. A missing
renderer is a visible GPU-evidence failure; a missing `moveset_takes` binary
prevents generating a new semantic take but does not remove prepared fighters or
moves from discovery.

## What it reads

`moveset_export` boots `build_visible_app` and reports what the **composed
host** resolves, not what an authoring file writes. Those differ whenever a
repertoire slot overwrites a move (`UpSpecial::into_spec` sets `gates.recovery`)
or a provider composes one fighter out of another's table — and the composed
answer is the only one a balance decision can be made against.

The bundle is generated, so it is gitignored. `check_bundle_contract.mjs`
asserts every field the UI reads is present; run it after changing either side.

## The five views

- **Roster** — every prepared fighter with a moveset, filterable, grid-only by default.
- **Fighter** — prepared repertoire table plus a selected-move runtime diagnostic.
  Startup/active/recovery, active gaps, travel, overlap/contact facts, spawns,
  reach bounds, exact hit/hurt geometry, and the frame scrubber all come from the
  canonical runtime take. Prepared damage/knockback/cancel information remains
  separately labelled as specification data.
- **Compare** — one prepared slot across the roster for broad balance comparison.
- **Engine takes** — the same canonical runtime take used by Fighter, with the
  shared exact geometry renderer and an optional matching GPU render beside it.
  If a scenario-addressed take is missing, selecting the move generates it rather
  than stopping at “no recorded take.”
- **Status** — server/binary/data provenance and cache state.

Both runtime views use one scenario object: subject, explicit target, target
behavior, verb, spacing, optional chain schedule, and the shared hold policy.
A request that names no target gets `sandbag_infinite`, the immortal training
dummy — the same default `moveset_takes` and `moveset_render` apply to
`--target`, so the viewer and the tools stage one fight and not two. One target
for every subject keeps a move comparable fighter to fighter, and its
`mortality: Survive` means a long grid run cannot end a take by killing the dummy. A mirror is still
an ordinary scenario, represented as `target == subject`; omission is normalized
at the server boundary, so CPU and passive mirrors have different scenario and
cache identities.

Interactive takes live under `data/takes/by-scenario/<scenario+hash>/evidence.json`.
The full `takes.json` corpus can still be generated in bulk. A row is promoted
to current interactive evidence only when both the scenario and recorded source/
generator provenance can be revalidated; otherwise the server regenerates it
when `moveset_takes` is available, or labels the matching corpus row stale.

## How the art gets there

`moveset_export` emits an atlas table (`sheets`) beside the fighters: frame size,
page images, the body rectangle, the feet pixel, and every row's per-frame
sub-rects with trim offsets. The server exposes the engine's own sprite directory
read-only at `/art/`, so nothing is copied and the page always shows what the
build would draw.

A take records `[sheet_key, row_index, holds_last_frame]` per body per tick. The
FRAME within the row is derived in the viewer by counting consecutive ticks on
that row — one clock (the sim tick the take was recorded at) instead of two that
can drift.

## What is REAL here and what is RECONSTRUCTED

This distinction is part of the evidence contract; "recorded from the engine"
does not apply to every visual detail.

REAL — observed from a running composed host:

- the simulation itself: real control frames, physics, move resolution, body
  positions, live hitboxes, summons;
- **all combat geometry**, from `CombatGeometryView`: live strike volumes in
  world space, effective hurtboxes, and which of the runtime's three damageable
  states produced them;
- **the move clock**: the authored window the move is inside, elapsed of
  duration, the facing the move committed to, whether it has landed;
- **who is who**: the scenario role of every body, strike and shot;
- WHICH MOVE is playing on each tick (`MovePlayback`);
- the art: the engine's own sheets, served from its own asset directory;
- WHICH ROW that move draws from — resolved through the move's authored
  `ClipBinding` and `clip_slot`, the same function and the same fallback chain
  the renderer walks.

RECONSTRUCTED — computed by the viewer, matching the engine's rules but not read
from it:

- **the frame cursor.** `CharacterAnimator` does not exist headless, so the
  viewer re-derives the frame from ticks-on-row. It follows the animator's rules
  (`duration_secs` is PER FRAME; a clip holds its last frame, a pose loops) but
  it is a reimplementation and can drift from the real one. See
  "Deleting the reimplementation" below for exactly what stands in the way.
- **⚠ every non-move pose.** The game picks from 56 semantic body states — walk,
  run, fall, land, crouch, shield, hitstun, tumble. This picks `jump` when
  airborne and `idle` otherwise. A fighter walking or in hitstun therefore shows
  IDLE, which is the largest fidelity gap in this view.
- **⚠ mirroring** uses `facing` alone. `authored_faces_left` is exported and not
  yet applied, so a left-drawn sheet may face the wrong way.

⛔ Two traps are already paid for here, and both cost a rebuild:

- **`CharacterAnimator` is the wrong source.** It is what the renderer uses, and
  the render layer only inserts it once a sprite ASSET has loaded — which never
  happens under `NoWindow`. Asking for it recorded 14446 bodies with art on
  exactly zero of them.
- **A summon wears no catalog character.** Joining the sheet on `WornCharacter`
  alone drew the pirate in full art and his shark as an empty box, which is the
  one pairing this view exists to show. `ActorConfig::sprite_character_id` is the
  fallback the renderer itself uses.

The viewer places a frame on the body's own centre (`feet_pixel.x`), not the
frame's. A sheet cell is sized by the widest pose and the art sits wherever the
crop left it — `projectile_polygon` is 17% of a 377px frame left of centre — so
centring the cell would reproduce, in the viewer, the exact defect the engine's
own sprite anchor had until 2026-08-27.

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes -- --characters npc_pirate_admiral
```

It drives the nineteen repertoire presses through the real control frame into a
real seated match — a **fresh match per take**, because `afford_recovery` refuses
a recovery whose airtime already spent one and an instrument whose answer depends
on what ran before it is not measuring the thing it names.

The recorder and renderer wait for a new gameplay session and both requested
fighters. A matching character name does not show that the new match is ready.

Read the report line. `MISMATCH: drove <id> but the engine played {...}` means
the press did not reach the move it is bound to, and that is a finding rather
than noise: it is how D252 (the back air is unreachable for the whole cast) and
D253 (`player_robot_v3` cannot throw any of its five specials) were both found.
The per-frame `gesture` field says what the engine understood the input to be,
which is usually the reason.

## Feedback

Every fighter and every move takes a 1–10 score, issue tags and free notes.
Reviews are durable authoring data under `reviews/<character>/<move>.yaml`, keyed
by the stable id rather than by the numbers — the point is that *"the pirate's
forward smash is too strong"* survives the next tuning pass. The numbers as they
stood when the note was written are recorded beside it as `snapshot`.

For an agent asked to *address the feedback on the pointed polygon*:

```bash
python3 -m ambition_moveset_inspector.server --report
```

prints every standing note that asks for a change (scored below 6, or tagged).

## Deleting the reimplementation

The frame cursor is the one part of this tool that duplicates engine logic, and a
duplicate drifts. `moveset_takes` prints a `[presentation]` census on every run so
the gap stays visible instead of being rediscovered; measured 2026-08-27 it reads
`PlayerVisual=0 CharacterAnimator=0 BodyPoseView=0`.

TWO blockers, and neither is "headless cannot animate":

1. **`BodyPoseView` is unavailable to a smash fighter in ANY mode.**
   `rebuild_body_pose_views` is filtered `With<PlayerVisual>`, and `PlayerVisual`
   is granted in exactly one production place — `session/setup.rs`, to the
   exploration player's avatar. A seated `MatchSeat` fighter never carries it,
   windowed or not. The pose read-model is simply not built for match fighters,
   so this was never a tooling limitation.
2. **`CharacterAnimator` needs a render app.** It is built by the render layer
   from a loaded `CharacterSpriteAsset`, and `NoWindow` sets `backends: None`,
   which omits the render app by design.

The route out is `OffscreenGpu` — it HAS a render app, and `capture_scene` already
runs it headlessly on this machine. Switching this tool's mode alone is NOT
enough: measured, it panics inside `bevy_pbr`'s skin batching, because
`capture_scene` boots through `build_visible_app_with` plus its own camera and
render-target setup. Giving `moveset_takes` that same boot is the bounded piece of
work that would let it read `CharacterAnimator::frame` directly and delete the
derivation here.

## The engine render (GPU, on demand)

`moveset_render` is the only GPU binary. The browser does not invent a second
render scenario: it POSTs the same canonical scenario document used to obtain the
runtime take. Chain scenarios are rejected until `moveset_render` can reproduce
the chain exactly.

Render coverage is derived from the runtime take length. With a 150-tick take and
stride 2, the browser requests coverage through action tick 149, producing 75
sampled images at ticks 0, 2, …, 148. An unsampled tick such as 41 displays “No
GPU sample for action tick 41”; it does not retain tick 40's image.

Cached manifests carry the canonical scenario, scenario hash, source identity,
renderer path/build timestamp, and sampled `action_tick` for every PNG. The
browser refuses a manifest whose scenario differs from the take it is showing.
`Regenerate Render` bypasses the current scenario cache. `Regenerate All`
regenerates the semantic take first, then GPU evidence for that take's horizon.

```bash
cargo build -p ambition_app_tools --features game --bin moveset_render
target/debug/moveset_render --character projectile_polygon --verb attack \
    --out /tmp/a --frames 24 --stride 2
```

## Numbers, without reading 150 ticks of geometry

```bash
python3 tools/ambition_moveset_inspector/moveset_report.py --takes tools/ambition_moveset_inspector/data/takes/takes.json \
    --character npc_pirate_admiral --verb attack --out /tmp/inspection
```

Writes `report.json` (the machine-readable authority) and `summary.md` (a short
causal read) from what the runtime published: authored window ticks, first live
volume, max reach from the body origin, attack extents, travel before and during
the active window, spawns, launch speed, and both kinds of contact claim.

**Geometry overlap and resolver contact are separate claims.**
`target_overlap_*` uses the engine-published exact `CombatVolume::intersects`
answer when present and records its source. `aabb_overlap_*` independently keeps
the broad-phase bounds measurement. Old takes without exact overlap data use an
explicit `aabb_fallback`. Resolver contacts remain a third fact: what gameplay
actually accepted after overlap, team/intangibility/hit-once and other rules.

With `--out` it writes the whole bundle — `report.json` (the authority, carrying
provenance: the source recording, its timestamp, and all three schema versions),
`summary.md`, `trace.jsonl` (one line per tick, for the question the report did
not anticipate) and `filmstrip.svg`.

### What can this move cancel into?

The Fighter view's move panel shows every `Cancelable` window: its frame range,
its condition (`always` / `onhit` / `onwhiff`), the AUTHORED rule, and the moves
that rule actually admits for this fighter.

Measured on the pirate admiral's `ranged`:

```text
Cancels (always)   0–14f → jab, tilt_forward, tilt_up, tilt_down,
                           smash_forward, smash_up, smash_down,
                           air_neutral, air_forward, air_back, air_up,
                           air_down, pirate_admiral_dash_attack, attack
                   [authored: attack, smash, any_attack]
```

⛔⛔ **THE EXPORTER RESOLVES IT, NOT THE BROWSER.**
`MovesetContract::cancel_targets` matches on the same verb-class names the
trigger road matches on (`cancel_names_for`, beside `CANCEL_CLASS_NAMES` in the
catalog). Teaching the browser that vocabulary would be a second copy of it, and
two copies that must agree are one copy plus a bug — the same rule this whole
tool is built on.

⚠ A rule that resolves to NO move is shown as such rather than hidden: it names
moves this fighter does not have.

⚠ This is the AUTHORED graph — which moves a rule NAMES. Whether a cancel is
reachable in play is a different question, and the A → B probe below is what
measures it: a window being open is not the same as a press arriving inside it.

### Does A chain into B?

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes -- \
    --characters npc_pirate_admiral --verbs attack --spacing 40 \
    --chain attack --chain-at 14
```

`--chain-at` is when B is REQUESTED. The engine decides whether it is accepted,
and the gap between the two is the measurement — so sweep it. Measured on the
admiral's jab into itself:

```text
- A `jab` first contact: tick 3
- B `jab` requested at 14, ACCEPTED at 18 (15 ticks after A connected)
  — the press was BUFFERED for 4 tick(s); the request is not the acceptance.
- B first live volume: tick 21 · first contact: tick —
- B geometry reached the target: yes
  — ⚠ B's box overlapped and the runtime resolved NO hit.
```

⛔ A press the engine never played is an ANSWER (requested at 8, with A still
playing until 17, produced nothing), not a missing section. And none of this is a
combo verdict: whether the target could have escaped depends on a ruleset this
report does not model.

### Why a hit resolved the way it did

The chain above says WHAT changed. WHY — `ignored` / `blocked` / `armored` /
`wallet_shielded` / `damaged` — is the engine's own vocabulary and it travels on
`BodyHitResolved`, behind the default-off `causal` feature. Record with it and
the take carries the inspector's facts:

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes --features causal -- \
    --characters npc_pirate_admiral --verbs attack --spacing 40
```

⛔⛔ **A DAMAGE DELTA CANNOT TELL `Blocked` FROM `Ignored`.** Both leave HP
unchanged, and so does a windbox that authored no damage. The report reads the
resolution or reports nothing; it never infers one — and a recording made
without the feature says so where the answer would have been, so an absence of
evidence cannot be read as a decision.

⚠ A seated fighter's causal subject is its SEAT (`seat:1`), not its `SimId`:
`body_subject` prefers `SubjectKey::Seat` for any body a participant drives.
Joining on the id alone finds nothing for exactly the two bodies an inspection
scenario is about.

Before and after, for a tuning change:

```bash
python3 tools/ambition_moveset_inspector/moveset_report.py --takes after.json --against before.json \
    --character npc_pirate_admiral --verb attack
```

```text
startup        13 → 11  (-2)
max reach px   52 → 61  (+9)
first contact   6 → 4   (-2)
```

⛔ A diff whose two scenarios differ — a different target, a different behaviour —
says so at the top instead of presenting the mixture as a change in the move.

## A picture with no rasterizer at all

```bash
python3 tools/ambition_moveset_inspector/render_take_diagnostic.py \
    --takes tools/ambition_moveset_inspector/data/takes/takes.json \
    --out /tmp/sheets --character npc_pirate_admiral
```

One SVG contact sheet per take: subject and target labelled in words, cyan
hurtboxes, strike volumes in their real shapes, projectiles, and the move/pose/
clip and authored window of each tick. **No WGPU, no sprite decode, no browser.**

⭐⭐ **THE CELLS ARE THE TICKS THAT MEAN SOMETHING**, not a stride: opening pose,
last startup, first live volume, first contact, max reach, spawns, last active,
end of recovery — each labelled with why it was chosen. ⛔ An even strip samples
the CLOCK rather than the move, and a jab is live for five of a hundred and fifty
ticks, so twelve evenly spaced frames usually miss every one of them and show a
fighter standing still. `--select even` restores the old stride for an old take.

⛔⛔ **IT SAYS ON ITS FACE THAT IT IS DERIVED.** An ENGINE RENDER is what the
production Bevy graph drew (`moveset_render`); a DIAGNOSTIC RENDER is derived
from a recorded take. This page is careful never to pass one off as the other,
and an exported file leaves the context that made that obvious — so the
distinction lives on the picture.

⭐ **SVG RATHER THAN PNG**, because geometry is what a take records. Rasterizing
would need the sheets decoded and a compositor, which is the work this avoids.

## Framing: what is in the picture, and one tick at a time

⭐⭐ **NEITHER PANEL SHOWED THE FIGHTERS AT A READABLE SIZE, and for two different
reasons.** The diagnostic drew the take's recorded `view`, which is the STAGE
(the platform union, padded) — so a pair of ~50px bodies sat inside a 480×96
rectangle whose shape did not match the canvas, and the fighters came out 76px
tall in a 430px panel. The engine render used the gameplay camera, which frames
what a PLAYER sees: 568 to 1600 world px across by the zoom preset.

- **The diagnostic fits the ACTION**, not the stage: bodies, their volumes, and
  anything either fighter put on the stage, unioned over EVERY frame of the take
  and expanded to the canvas's aspect. Measured on the cached corpus, that is
  1.35× to 1.85× closer, and the picture is centred rather than pinned to a
  corner. Over every frame, not the current one — a per-frame fit re-frames the
  world under the scrubber and makes a fighter crossing the stage look
  stationary while the stage slides past.
- **`moveset_render --view-width PX`** (default 320) frames the pictures the same
  way: centred between subject and target, widened up to 2× to hold both, and
  `0` hands the frame back to the gameplay camera. Each shot records the world
  rectangle it was taken in as `view: [x0, y0, x1, y1]` — the same vocabulary a
  take's `view` uses — so the PNG and the diagnostic beside it can be compared as
  pictures of the same patch of world rather than by eye.
  ⛔ The framing is written EVERY frame, after `camera_follow` and before
  `sync_parallax_layers`: `capture` services the GPU with zero-duration pumps and
  each pump runs `Update`, so a camera set once before the shutter is overwritten
  by the policy inside the capture.
- **`+` / `−`** zoom both panels together, 1× (the fit) to 6×. Zoomed in the
  frame follows the SUBJECT, because shrinking about the fit's centre walks a
  travelling fighter out of the picture.
- **`←` / `→`** (or `,` / `.`, or the ◀ ▶ buttons) step ONE tick. Whether a
  strike is live on the tick the bodies touch, and whether the launch is on the
  contact tick or the one after, are the questions this view exists for; Play at
  60Hz and a drag-scrubber are both the wrong instrument for them. Stepping stops
  playback, and it clamps rather than wraps.

## The two panels show ONE fight

⛔⛔ **THE SCENARIO TRAVELS WITH THE RENDER REQUEST.** The engine render sits
beside the diagnostic canvas, and a render staged from across the stage next to a
take recorded at 40px is two different fights presented as one. `/api/render`
takes `target` and `spacing`, the browser sends the ones the TAKE was recorded
with, and the render cache is keyed by them — so a scenario change cannot be
served from another scenario's pictures.

They are still two executions with no shared origin, which is why they are
synchronised by `action_tick` (how far into the exercise a frame is) rather than
by absolute `sim_tick`.

## Why the engine render is or is not available, BEFORE anybody asks for one

`/api/status` carries `render_capability`, and the Status page shows it:

```text
vulkan loader     libvulkan.so.1
vulkan ICDs       lvp_icd.json, radeon_icd.json, …
software adapter  lvp_icd.json
offscreen capture likely
```

```bash
python3 scripts/measure/render_capability_doctor.py          # or --json
```

⛔⛔ **IT EXISTS BECAUSE THE QUESTION WAS ANSWERED WRONG.** `/api/render` returns
its `503` only after composing the whole game, which is minutes late and blames
whatever the driver reported. A 2026-08-29 review read one such message,
concluded this machine had no Vulkan adapter, and recommended installing a
package that was **already installed** — on a machine where `moveset_render` then
produced real engine PNGs.

⭐ **LAVAPIPE ALONE IS ENOUGH, AND NO XVFB.** `VisibleRenderMode::OffscreenGpu`
creates no window and disables winit; it needs an adapter that can render to a
texture, not a physical GPU and not an X server.

⛔ **IT REPORTS, IT DOES NOT PROVE.** An ICD on disk is necessary and not
sufficient — a driver can still refuse — so the verdict is `likely`, never
`available`, and the tool says it created no adapter. An engine render
succeeding is the authoritative answer.

⛔ EVERY FAILURE IS A JSON ANSWER. No GPU, no built binary, a driver that will not
start — the route returns `503 {available: false, reason}` and the viewer falls
back to the derived sprites, saying `sprites: derived — engine render unavailable
(…)`. A view that silently swapped between the two would be one whose fidelity
nobody could trust.

⚠ The render is currently a whole-scene capture of a fighter standing in
`hall_of_characters`; it is not yet driven per MOVE. Driving `--press` from the
move's verb is the next step and is why the route already takes a frame count.

## Combat geometry: whose, where, and can it be hit

Every volume in this view comes from one place: `CombatGeometryView`, the read
model the production developer overlay draws. The recorder does not resolve a
volume, the browser does not, and the SVG exporter does not —
`ambition_sim_harness::combat_observation` serializes the view and every consumer
reads that.

**Both halves of the interaction are drawn.**

| drawn | colour | what it is |
|---|---|---|
| strike volume | red (subdued when it is not the subject's) | a live hitbox, in world space |
| hurtbox | cyan | where this body can actually be struck this frame |
| SUBJECT / TARGET | blue / amber, and the word | the scenario role, recorded not inferred |

An attack volume shown alone cannot answer the question people open this view
with. A strike passing through a fighter may be passing through a frame in which
that fighter is INTANGIBLE, or through a silhouette much narrower than the
sprite, and the picture is identical either way. So the recording carries the
runtime's three-way damageable rule and the view says which one it was:

- `published` — a publisher named volumes for this body;
- `body_fallback` — nothing published, so the coarse body box stands in;
- `intangible` — published and EMPTY, on purpose. Drawn as the word
  `INTANGIBLE`, because an empty list and a missing recording look the same.

⚠ `published` does not distinguish an authored silhouette from the default
publisher's coarse envelope: `refresh_body_damageable_volumes` publishes the body
box as a single volume when a character has no `ResolvedHurtboxes`, and the view
cannot see which of the two it received. Telling them apart needs that component,
which lives above the read model's crate.

### Roles, not seats

A take seats two fighters and may seat the SAME character twice, so neither the
character id nor a seat index names the thing being inspected. Every body,
strike and shot carries one of `subject`, `target`, `subject_owned`,
`target_owned`, `other`, and the take names its subject and target at the top.
`subject_owned: false` used to be the only answer available and covered the
target, the target's summon and a stage hazard alike.

### The target stands still by default

`--target-behavior passive` seats the opponent on the stand-still brain preset: a
real, seated, damageable fighter that makes no decisions. It is not a frozen
body and nothing mutates its components — a CPU seat naming no brain profile is
refused at preparation on purpose. `--target-behavior cpu` restores the live
duelist, which is a different measurement, and the take records which one it was
beside `opponent_output` so a zero there reads as the scenario rather than as
evidence.

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes -- \
    --characters npc_pirate_admiral --target projectile_polygon
```

### Measure where an attack can connect

Use `--target-offsets` to sample target positions for one move. Each pair gives
the target center in pixels from the attacker. Positive values go forward and
down. The target can move and fall after placement. The report shows the result
at each sampled starting position. The JSON also gives the contact positions,
the active intervals, and the result from the target's damage receiver.

```bash
target/debug/moveset_takes --characters npc_alice --target pointed_polygon \
    --verbs attack --target-offsets '16,-4;32,-4;16,-16;32,-16' \
    --out /tmp/alice-coverage/takes.json
python3 tools/ambition_moveset_inspector/moveset_report.py \
    --takes /tmp/alice-coverage/takes.json --coverage --out /tmp/alice-coverage
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_render \
    --character npc_alice --target pointed_polygon --verb attack \
    --target-offset 32,-16 --view-width 0 --overlay on --out /tmp/alice-coverage/render
```

### Shapes

Strikes are drawn as the shape they ACTUALLY are — convex polygon, disc, rotated
box — not as the axis-aligned box around them.

⛔⛔ THE BOX AROUND AN ARC IS NOT THE ARC. `moveset_takes` originally recorded
`Hitbox::world_aabb`, which sits directly beside `world_volume` in the same impl.
Measured on this cast: 405 of 481 recorded hitboxes are convex, and their real
area is a median **55%** of the bounding box they were drawn as — the box
overstated the strike by a median 1.8x and up to **5.3x**. A reach diagram that
wrong is worse than none, because it is confidently wrong.

The AABB is still recorded beside the shape: it is the broad phase the engine
itself uses, a viewer can draw it knowing no geometry, and a take made before the
shape existed still renders. `check_bundle_contract.mjs` prints the shape census
and warns if a recording carries none.

## "I pressed Art and nothing happened"

⛔⛔ REBUILDING THE BINARIES DOES NOT RE-RECORD THE TAKES. A `takes.json` made
before a field existed keeps not having it forever, and the Art button then
toggles between "sprites" and "boxes" with no sprites to toggle to — which reads
as a dead control rather than as missing data.

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes -- --characters <id>,<id>
```

The Status tab reports it directly — `14390/14445 bodies with art, 481/481
strikes with geometry` — and flags a recording that carries neither. The Engine
Takes label says it too, where the button is.

## Only one fighter in Engine Takes?

Not any more, and the reason it used to happen is worth keeping: the picker
listed the fighters found in `takes.json`, so a fighter existed in this view only
once somebody had recorded a bulk take for it.

**The roster now comes from the prepared bundle and bulk takes are only a cache source.**
Every prepared fighter and bound move is selectable immediately. A missing
scenario-addressed take enters `loading -> generating -> ready`: `/api/take`
runs `moveset_takes` for that one canonical subject/target/behavior/verb/spacing
scenario, derives the report, and caches the evidence under its scenario hash.
The bulk `takes.json` corpus remains useful for overnight coverage but is no
longer an interactive prerequisite.

```text
PIRATE ADMIRAL · 19 bulk takes
PROJECTILE POLYGON · generate on select
```

After the take is ready, the GPU request uses its action-tick horizon. With a
stride greater than one, unsampled action ticks explicitly show that no GPU
sample exists; the panel never leaves an earlier image painted as the current
tick.

The fighter picker follows the fighter you were reading in the Fighter view when
you switch tabs. Status names coverage too.

Or record the whole grid:

```bash
cargo run -p ambition_app_tools --features game --bin moveset_takes -- --characters grid
```

⚠ MEASURED 2026-08-27: **~1m17 per character**, so the 21-fighter grid is about
**27 minutes**. (It was 7m08 until `settle` stopped serialising a whole frame to
read three booleans.) Every take settles a real match between presses and there
are 19 verbs. This is a background job, not a click — which is why the default
records one fighter and the take view shows coverage (`21 prepared · 2
recorded`) while interactive selection can still generate one scenario at a time.

## Checks

```bash
node tools/ambition_moveset_inspector/check_bundle_contract.mjs   # the data
node tools/ambition_moveset_inspector/check_draw_path.mjs         # the drawing
node tools/ambition_moveset_inspector/check_takes_discovery.mjs   # who is listed
node tools/ambition_moveset_inspector/check_runtime_contract.mjs  # runtime/scenario/sync invariants
```

⛔⛔ `node --check` SAYS A FILE PARSES, NOT THAT ITS IDENTIFIERS RESOLVE. A call
to `drawHitboxShape` once shipped with no such function in the file and
`node --check` passed; in the browser `drawTake` threw the instant a strike
appeared, which killed the playback timer. The Jab's first hitbox is on frame 3,
so Play ran for exactly three frames and stopped — with the error only in a
console nobody had open.

`check_draw_path.mjs` draws every frame of every recorded take against a stubbed
canvas and fails on the first exception. Run it after touching `app.js`.

`check_takes_discovery.mjs` drives the real discovery functions against
synthesised bundles and asserts the thing that was wrong for a long time: a
bundle of five fighters offers five with zero takes recorded, and two recordings
do not shrink the picker to two.

## Generating the whole corpus, with or without a GPU

```bash
python3 tools/ambition_moveset_inspector/moveset_visualizations.py --out /tmp/moveset_viz
```

Two paths, one command, and the pick is stated on stdout and in `index.json`:

- **engine render** — needs a WGPU adapter (Lavapipe counts). Real art with the
  real runtime volumes over it.
- **diagnostic sheets** — need nothing at all. Same geometry, as SVG, and they
  diff as text.

The sheets are drawn either way because they are free; the pixels are drawn when
an adapter exists. `--no-gpu` forces the second path. The verdict comes from
`scripts/measure/render_capability_doctor.py`, which the Status page already uses — one
detector, not two.

⛔ IT DOES NOT RECORD TAKES. The diagnostic path reads a `takes.json` and
recording the grid is a ~27 minute job of its own, so a missing recording is
reported with the command that makes one rather than run behind your back.

## Why the corpus is fast now, and what was actually slow

⛔⛔ **THE PIXELS WERE NEVER THE COST.** Measured on this VM with the arms
interleaved (run-to-run noise here is ±0.7s, so a single pair of runs proves
nothing):

| frames rendered | mean wall |
|---|---|
| 1 | 3.21s |
| 32 | 3.33s |

31 extra frames cost 0.12s — about **4ms a frame** at 480×360 on llvmpipe. A
lower resolution would save around 1% and was the first thing everybody
reached for, including me.

⭐⭐ **THE COST WAS THE APP BOOT, PAID ONCE PER MOVE.** `moveset_render` renders
many pairs in ONE app now (`--characters`, `--verbs`), the way `moveset_takes`
always has:

| | per render |
|---|---|
| one process per move | 3.20s |
| batched, 19 verbs of ONE fighter | **0.57s** |
| batched, the whole grid | **1.02s** |

⚠ The two batched numbers differ because a character CHANGE costs more than a
verb change — a new roster loads new sheets. Quoting the one-fighter figure for
a grid would have under-promised it by half.

**Measured end to end: 399 renders in 411.6s — 6.9 minutes, 0 failures**, against
~21 minutes before. The binary-load theory was wrong too, by the way: the 816MB
debug binary starts in 0.01s.

⭐ The corpus writes `<character>__<verb>/` — the layout the inspector server
already caches by — and each manifest stamps the binary that drew it
(`renderer_mtime`), so an overnight run IS the browser's cache and still goes
stale honestly when the renderer moves on:

```bash
python3 tools/ambition_moveset_inspector/moveset_visualizations.py \
    --out tools/ambition_moveset_inspector/data
```

⭐ And a grid is an INSTRUMENT, not just pictures. This one reported 396 of 399
reaching their intended move, and named the three that did not:
`npc_pirate_admiral special_air_down` and `npc_oiler special_air_down` UNBOUND,
and `pugnacious_polygon attack` MISSED — a press that played something other
than the move it is bound to.

⛔⛔ **A BATCH RE-SEATS EVERY PAIR, AND THAT IS NOT NEGOTIABLE.**
`afford_recovery` refuses a recovery whose airtime already spent one, so a move
rendered after another one in the same match can photograph a move that produced
nothing — the recorder learned this as three separate false findings. Batching
trades an app boot for a re-seat; it does not trade away the isolation. The
verdicts prove it: a batched sweep of the admiral reports 18 of 19 reached and
`special_air_down` UNBOUND, which is exactly what `moveset_takes` reports.

⚠ **BATCHED AND SINGLE-SHOT PIXELS ARE NOT BYTE-COMPARABLE.** Two single-shot
runs are byte-IDENTICAL, so the renderer is deterministic; the same pair drawn
inside a batch differs on 0.26% of pixels by at most 6/255 — presentation state
carried across the re-seat, not a different fight (manifests, ticks and moves
match exactly). The manifest records `batched`, so a visual diff can compare
like with like instead of chasing it. Regenerate both sides the same way.

## The move renderer (`moveset_render`)

It draws the engine's own combat overlay over the real art by default, so one
PNG carries the actual rendered character, the actual target, the actual VFX
**and** the actual runtime volumes — from ONE execution, with no browser-side
transform between two coordinate systems. Nothing in the tool draws a box; the
production `draw_combat_geometry_view` does.

It also frames what it photographs — `--view-width PX`, default 320, centred
between the two fighters — because the gameplay camera frames a stage and this
is a microscope. See **Framing** above.

The layers are independent, because the questions are:

```bash
--overlay on                  # art + hurtboxes + strikes (the default)
--overlay off                 # the plain render
--overlay hurtboxes           # why did this MISS?
--overlay strikes             # how far does this REACH?
--overlay hurtboxes,strikes   # geometry alone, no sprite under it
```

Whether a volume sits inside the sprite needs the art; where it reaches is
easier to read without it; why an attack missed wants the hurtboxes without the
strikes drawn over them. The manifest records `overlay_layers`, so a reader
looking at a PNG with no cyan on it can tell "this body had no hurtbox" from
"hurtboxes were not drawn".

⭐ Measured on one tick of the admiral's jab: `--overlay hurtboxes` paints 815
cyan pixels and 33 red; `--overlay strikes` paints 12 cyan and 445 red. ⛔ Both
manifests record the SAME one live strike on that tick — a layer toggle changes
what is drawn, never what is measured.

Beside every PNG the manifest carries that shot's `observation`: the same tick's
bodies, roles, hurtboxes, strike volumes and move clock, in the same schema the
recorder writes. It is sampled BEFORE the shutter, for the same reason `move` and
`grounded` are — the zero-duration pump loop keeps running `Update`, so anything
read after it describes a different moment than the picture.


The GPU path renders a fighter **performing a selected move**, one PNG per exact
simulation tick.

```bash
cargo build -p ambition_app_tools --features game --bin moveset_render
target/debug/moveset_render --character npc_pirate_admiral --verb special_up \
    --out /tmp/upb --frames 24 --stride 2
```

`/api/render?character=<id>&verb=<verb>` drives it and caches on **character and
verb** — it used to take a character alone and photograph a fighter standing, so
every move of a fighter shared one cache entry of somebody doing nothing.

⛔⛔ IT DOES NOT REUSE `capture_scene`, and the reason is concrete: that tool calls
`App::run()`, so the RUNNER owns the loop and a driver cannot decide what a frame
costs. Its `--frames` cadence shows the cost — `request_capture` returns early
while a readback is pending but the app keeps updating, so shots are spaced by
`stride + however long the GPU took`.

⭐ SIMULATION TIME AND GPU TIME ARE SEPARATE HERE. The sim advances only at the
canonical manual period; a readback is serviced with `ManualDuration(ZERO)`,
which runs the schedules and moves no clock (measured: 3 pumps per shot). So the
manifest can say the frames are at ticks 31, 33, 35 … and mean it.

⛔⛔ A PRESS IS A REQUEST, AND SUCCESS IS THE INTENDED MOVE APPEARING. The
manifest carries `intended_move` (the composed host's own verb binding),
`observed_moves`, and `reached_intended_move`. A mismatch is reported and the
browser REFUSES the sequence, showing the reason and the diagnostic canvas —
it briefly declared success whenever ANY move played, which would have filed a
forward air under `attack_air_back`.

⭐ TWO PANELS, NOT ONE PICTURE. The engine render is a whole-scene shot in the
CAMERA's space; the diagnostic canvas is in the TAKE's world space. Compositing
them put a strike nowhere near its fighter. They sit side by side and synchronise
on `action_tick` — two separate sessions share no absolute `sim_tick`, but they
share how far into the exercise each frame is.

⛔ AND `--frames` / `--stride` CHOOSE WHAT IS OBSERVED, NEVER WHAT IS PERFORMED.
The hold was `shot < frames / 4`, so asking for more pictures charged a smash
differently: 24 frames at stride 2 held ~12 ticks, a 12-frame run ~6, the
recorder ~37. `HOLD_TICKS` is now a shared constant and the exercise is a tick
schedule both binaries execute.

⚠ Capture-state verbs (pummels, throws) are deliberately absent from the shared
exercise: they need a grabbed opponent, which it cannot set up, and listing them
would promise a capture that would only ever report a mismatch.

## Rules of combat inspection

- The runtime is the authority. Do not write a second combat evaluator, hit
  resolver or move driver in a tool. If the runtime does not show a fact, make it
  show the fact.
- `CombatGeometryView` is the only source of attack and hurt geometry. Compare the
  art with it; never find combat geometry from the art.
- `move_exercise` is the one authority for "perform this move".
- A recorded take is evidence, not content. A missing take must not hide a fighter.
- **Overlap is not contact.** `overlap_ticks` says that boxes meet. `contacts` is the
  hit-once memory of the runtime.
- A layer switch changes what is drawn, never what is measured.
- A consequence is the difference between states that the runtime published. Do
  not calculate it from a knockback formula. `--features causal` adds the
  resolution of the engine.
- The press of `--chain-at` is an input to sweep. It does not wait for the first
  move to connect.
- The default target is `sandbag_infinite`. Three places must agree:
  `ambition_demo_smash::INSPECTION_TARGET`, `DEFAULT_SCENARIO_TARGET` in the
  server, and the same constant in `web/app.js`.
- A report names its recording and its schema versions. `--against` refuses two
  different scenarios. An old render stays marked as old.

## Not built

- **Agreement of art and geometry in pixels.** First define the anchor, the
  tolerance and the zoom. Then measure with the camera that drew the frame
  (`Camera::world_to_viewport`), not with a copy of the projection.
- Traces of status effects, visual effects and sounds.
- The frames of `moveset_render` are not copied into the `render/` directory of
  the report.
