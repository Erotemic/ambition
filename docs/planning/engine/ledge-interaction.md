# Data-driven ledge interaction and recovery

**Status:** implemented 2026-12-14 (L1 to L5; each phase's **Landed** note
says what and what is left), not yet played. The values, the final
Adventure protection policy and exact Smash parity are still to be settled
in play (§8); every one of them is data now.
**Owner:** platformer movement kernel, with existing combat, authoring and
navigation owners at their respective boundaries.
**Related:** [unified movement kernel](unified-movement-kernel.md),
[scale-relative gameplay](../../concepts/movement-collision.md#bodies-at-another-scale),
[environmental collision profiles](environmental-collision-profiles.md),
[authored technique admission](authored-technique-admission.md),
[platformer navigation and reachability](platformer-navigation-and-reachability.md),
[Smash parity inventory](../demos/smash-parity-inventory.md).
**Scheduling:** the [work queues](../queues/README.md) are the execution ledger; this is the focused
owner document, not a second queue or a new binding ADR.

## 1. Product goal and decisions

Ambition's adventure is a Smash-derived platform fighter in the spirit of
Subspace Emissary. It shares combat and traversal vocabulary with the Smash
customers of the engine. Relax individual rules where they improve exploration;
do not replace that vocabulary with a separate Metroidvania controller.

The immediate defects reported during play:

- Intentionally dropping through one-way platforms can instead catch a nearby
  ledge, sometimes repeatedly on the way down. Dropping must be predictable.
- Holding horizontal movement can be sufficient to traverse a succession of
  raised ledges that ought to require jumping. Ledge assistance must not turn
  an intended jump challenge into automatic stair climbing.
- A genuine missed jump or falling recovery must remain forgiving. Do not fix
  the first two defects by globally disabling automatic falling catches or by
  reducing reach so far that fast falls miss reachable lips.

Preserve climb, roll, attack, jump and release as distinct Smash-style choices.
A held-toward pull-up or a direct mantle (catch followed by immediate pull-up)
may be selected by data; animation fluidity is not the current defect or a
prerequisite to repairing it. A future game may deliberately choose grounded
parkour, stricter directional grabs or mandatory mantles. The engine should
support those choices without recompilation of its movement logic.

Repeated catches may be penalized in either Adventure or Smash, independently
of whether catching grants protection. Exploration may not grant catch
intangibility at all; treat zero protection as a first-class setting, not as
an exception to the ledge ability. The initial recommendation is no intrinsic
catch protection in Adventure, retaining explicit getup defenses where desired.
A hard grab limit or loss of resources in Adventure is not yet a decision.

## 2. Source baseline and concrete findings

Static review of `ambition-agent-source-20261212T002251Z-12b7a8434ec3.tar.gz`
(commit `12b7a8434ec3`). The later cumulative source patch from this base to
`9a79dd69a00a` (2026-12-14) was inspected by file inventory; it contains no
listed overlay changes under `ledge_grab/` or the principal core movement files
named below. This is not a build or a complete audit of the later tree. Recheck
current checkout before editing and do not redo work that has landed.

| Owner / source | Observed behavior and implication |
| --- | --- |
| `crates/ambition_platformer2d_core/src/ledge_grab/runtime.rs`, `try_start_ledge_grab_clusters_in_frame` | Rejects a currently grounded body; requests a side on wall engagement or airborne horizontal input; falls back to both sides above `fall_snap_speed`, accepting the first side that succeeds. Neither the drop-through timer nor down intent is an admission veto. Do not describe the grounded defect as an unconditional grounded grab; transient loss of support or wall-state ordering needs a play trace. |
| `movement/simulation.rs`, `begin_drop_through`; `movement/integration.rs` | Both drop gestures share the platform-drop operation. It clears ground/coyote state and arms `drop_through_timer`; integration honors the timer. The later ledge probe does not. This explains a plausible and directly actionable conflict; confirm the actual reproduction. |
| `movement/mod.rs`, post-integration fresh-grab call; `ledge_grab/runtime.rs`, `probe_ledge_grab_in_frame`, `ledge_contact_at` | Current-position, head-relative query, even for airborne non-wall-contact paths. The comment that wall resolution always precedes the probe is not true for those paths. Per-side selection favors vertical distance from the head. The initial latch assigns the hang anchor and zeros velocity. |
| `ledge_grab/mod.rs`, `LedgeReach`, `LedgeContact`, `LedgeGrabQuality`, `LedgeGrabState` | Existing two-tier precise/forgiving classification, scale-relative reach, and stored hang/climb anchors. Extend these rather than inventing parallel contacts and getups. |
| `movement/tuning.rs`, `MovementTuning`, `TraversalAbilityTuning`, `AxisSweptParams`, `LedgeMomentumTuning` | A typed movement-parameter road already exists. Most ledge parameters remain module constants; the hang-limit comment explicitly anticipates migration when a second ruleset wants a different hang. That customer now exists. |
| `movement/model.rs`, `movement/mod.rs`, `movement/kernel.rs`, `movement/facts.rs` | Existing `ledge_grabs`, `time_off_ledge`, `ledge_invuln_timer`, `ledge_vulnerable_timer`; count resets on grounded processing and on hit; vulnerability gates the intangibility fact. Existing ledge grant and getup protection must be audited together when disabling catch protection. |
| `ledge_grab/runtime.rs`, `tick_active_ledge_grab_clusters_in_frame` | Existing getups, time limit, held-input climb, momentum boost and release cooldown; roll and attack assign their own protection to the ledge timer. Catch refreshes aerial resources through `refresh_movement_resources_clusters` with `RecoveryRefresh::Answered`. |
| `crates/ambition_combat/src/rules.rs`, `ledge_trump.rs` | Room-scoped `LedgeOccupancy::{Trump,Hog}`, `ledge_trump_pop` and `ledge_trump_lockout` already exist. Keep the combat owner and its deterministic arbitration. Do not add a second occupancy system. |

Baseline tuning, for migration and comparison only (canonical body units):

| Field | Current value |
| --- | --- |
| Forgiving up / down / horizontal reach | 28 / 30 / 10 |
| Precise up / down / horizontal reach | 12 / 18 / 4 |
| Falling automatic grab threshold | 45 units/s |
| Grab-intent stick dead zone | 0.25 |
| Getup stick dead zone | 0.4 |
| Maximum tilt | 20 degrees |
| Climb / roll / attack duration | 0.24 / 0.30 / 0.30 s |
| Held-toward delay / minimum climb delay | 0.045 / 0.06 s |
| Roll overshoot | 36 units |
| Voluntary-release / knock-off cooldown | 0.25 / 0.35 s |
| Hang limit | 5 s (0 disables) |
| Grab budget | 6; reset on ground or hit |
| Catch protection | 0.10 to 0.50 s, linearly earned over 1.20 s off ledge; multiplied by 1, 0.8, 0.5, then 0 for subsequent catches |
| Catch vulnerability | 2/60 s, delays rather than spends the earned window |

The legacy values are not calibrated recommendations. Preserve them in a
compatibility profile during migration; change behavior explicitly in authored
customer profiles. Do not conflate the existing off-ledge clock with true
airtime, or the existing catch-protection multipliers with exact Ultimate
getup-protection rules.

## 3. One shared mechanism, composed policy

```text
accepted movement and support/intent facts
  -> discover reachable physical ledge features along that movement
  -> evaluate eligibility, reach tier, obstructions and target admission
  -> rank eligible candidates deterministically
  -> arbitrate custody where required
  -> commit contact, resource changes and protection once
  -> catch / hang / getup / release through existing movement owner
```

Separate physical feature discovery from eligibility and from the effects of a
successful latch. A candidate is not a committed grab. A surface endpoint may
be grabbable, yet the character may be deliberately descending, in a move phase
that forbids grabbing, or unable to occupy the hang pose. No policies keyed on
`Smash`, `Adventure`, a character name or an input device inside the kernel.

### 3.1 Geometry and swept detection

- Use local gravity/material coordinates. Define a logical reach anchor on
  each reaching side of the body. It can initially be derived from the existing
  head/side convention, with an authored offset for different proportions. It
  is simulation geometry, not a renderer bone or an animated sprite extent.
- Use nested normal/assisted reach bands, with independent outward, above and
  below dimensions. A rectangular band is sufficient initially; do not require
  exact hand IK or a more complex shape to fix the mechanics. Constrain the
  candidate to the exterior of the supporting edge; a body already standing on
  the surface must not catch the edge from above or from inside the platform.
- Discover candidates from the actual admitted movement interval, not just the
  final sample. Intersect the swept reach with eligible lip positions; report
  contact time, physical miss distance, tier, approach and candidate identity.
  Classify precision at contact, not after the snap. Retain a stationary overlap
  case for a valid body already in reach. Use the existing world spatial index
  and inexpensive cardinal path; use a conservative broad phase and exact
  narrow phase, not the bounding rectangle of a diagonal path as acceptance.
- The kernel already records `SweepSample`, `CrossedTravel` and frame/material
  facts. Inspect the integration producer to obtain the accepted axis legs or
  appropriate contact witnesses before latch; do not assume `prev -> curr`
  describes a collision-resolved bent trajectory or is available at the needed
  stage. Do not sweep across teleports, portal chart changes or rejected motion.
  If a contact is accepted before the end of a step, do not publish impossible
  travel beyond it; preserve portal/contact chronology and residual-time policy.
  A moving lip must be compared in its corresponding contact frame/time; retain
  moving-surface carry and invalidation on disappearance or excessive tilt.
- Preserve the distinction between physical reach/roll distance/speed (body
  scale), dimensionless thresholds and numerical geometry join tolerances
  (world precision). Follow `BodyMaterial` scaling exactly once.
- Retain `ledge_contact_at` clearance and aperture admission guarantees; also
  reject snaps through blockers and validate the actual getup path and endpoint
  for the selected action. Do not let a ledge getup bypass the collision or
  portal authority. Evaluate using the existing admission gateway, including
  current room/world constraints and supported gravity frames.

### 3.2 Stable feature and contact identity

Give a contact a canonical lip identity independent of body scale or hang
anchor: supporting surface/feature, side, world/chart and relevant local
coordinates. Reuse existing surface identity and carry machinery where it
provides sufficient identity. Block and chain-end discovery must agree with
combat's notion of one occupied edge. Do not use an iteration index, body
center, renderer ID or fuzzy global position as persistent identity.

Store enough attachment information to update the hang anchor, recover the
same-ledge release lockout and identify the occupied feature after movement.
Invalidate a lost feature rather than attaching to an unrelated nearby one.
A change of gravity, scale or portal chart uses existing detach/rebase rules;
no indefinite stale cross-room contacts.

### 3.3 Eligibility and intent

The catch policy consumes simulation facts (including actual movement/support
history) instead of inferring intention solely from vertical velocity.

- `Grounded`: stable grounded movement; disabled for both Adventure and Smash.
- `Ascending`: true aerial movement, with explicit jump/recovery eligibility
  where requested; default Adventure allows toward-input catches.
- `Descending`: airborne descent after a jump, genuine walk-off or fall;
  neutral-input catches may be enabled. Ordinary falling is not intentional
  dropping just because velocity is large.
- `WallClimb`: physically engaged wall movement, directed toward the wall;
  keep as an independent rule.
- `Recovery` and `Hitstun/Tumble`: overlays on the ordinary phase. Distinguish
  actual control lockout from a fall with control restored. Ability rules may
  enable/disable catching or alter facing and reach in their authored windows.
- `DeliberateDescent`: a veto for automatic assistance, given by the committed
  platform drop, explicit ledge release or held down as selected by the profile.

Classify departure using accepted support, movement operations (jump, wall
jump, recovery launch, platform drop) and actual clearance/separation. A brief
loss of support at a seam, on a slope, or at a step is not a new jump. Do not
require a jump for every descending catch: stepping off a cliff and catching a
lower edge must remain possible. Avoid a global mandatory airborne grace timer
that denies close, genuine recoveries. Establish the walking failure with a
trace before choosing the simplest extra support-departure fact necessary.

Apply these gates before searching when possible. Resolve input in the local
gravity frame through `InputState` and existing contextual input machinery,
identically for controllers and AI. Down suppression must be evaluated for
both directed and automatic catch paths, not just the latter.

### 3.4 Candidate selection and latch transaction

Rank all eligible candidates across both sides; never prefer a side because
it happens to be first in a loop or because its chunk loaded first. A good
initial order is physically reachable before assisted, then earlier admissible
contact and smaller physical miss/snap distance, with intent and facing as
configured and a stable feature-key tie-break. Explicitly evaluate whether a
later precise catch may supersede an earlier assisted catch within the same
admissible interval; choose a consistent timing rule (do not rewrite accepted
past travel). For a true first-contact policy, time is primary and assistance
ranks ties. Avoid arbitrary weighted sums of unlike quantities. Expose a small
ranking enum only when customers need different ordering; deterministic stable
ordering is always required.

At acceptance, set contact and quality, capture incoming momentum, update wall
and pose facts, commit the grant and increment counters exactly once. Preserve
existing `MovementOp::LedgeGrab` and events used by presentation and navigation.
Occupancy may currently resolve after the kernel latch; inspect that ordering
and ensure refused contenders do not obtain a free resource refresh, count,
protection or recovery answer from a lost edge. Prefer a narrow admission or
commit seam with the existing combat authority; do not introduce a second
whole-tick simulation. A successful trump is a committed grab; the displaced
holder receives the declared pop and lockout. Use stable simultaneous ordering.

### 3.5 Attachment and exit

Keep one ledge state machine. Distinguish catch (optional timed phase), hang,
committed getup and release; a zero catch duration preserves the existing
immediate hang. Direct mantle is a configured transition from catch to climb,
not a second kinematic controller. Default input arbitration must permit
explicit roll, attack, jump or release instead of silently consuming them in
an automatic pull-up. Support held input versus a new/neutral-rearmed input,
using existing buffering where suitable.

Retain momentum rewards for precise grabs through `LedgeMomentumTuning`.
Let the profile choose durations, destination offsets, momentum retention and
per-action protection. A presentation clip follows the simulation contact and
phase; it does not decide physical reach or defense timing. Hang timeout ends
a hang, not an already committed getup. A successful stand must correspond to
admitted support, not just a flag set at animation completion.

## 4. Proposed authored data contract

Names below are conceptual, not an assertion of an existing serialized schema.
Use typed, versioned RON-compatible fields on the existing tuning road. Select
named presets in content/preparation; do not make the hot kernel interpret
names. Retain a compact concrete resolved representation and the existing
`Copy`/codec design where practical. Use bounded tables, enums and typed
curves rather than unbounded script evaluation in the movement tick.

| Group | Proposed fields and semantics |
| --- | --- |
| Geometry (character defaults, game-tunable assistance) | `anchor_offset`, `normal_reach { out, above, below }`, `assist_reach { out, above, below }` (additional nonnegative reach), `hang_offset`, `climb_inset`, `max_surface_tilt_deg`, `roll_overshoot`; canonical units except tilt. Physical reach is distinct from maximum allowed snap/admission path. |
| Catch context | `grounded`, `ascending`, `descending`, `wall_climb` each a `CatchRule { trigger: Disabled/Toward/Automatic, facing: FacingOnly/Either, reach: Normal/Assisted/AssistedOnIntent, min_approach_speed?, max_approach_speed?, suppress_away }`. Use signed local vertical velocity/approach components explicitly; zero/absent minimum permits slow genuine falls. Grounded parkour is an optional future consumer, requiring explicit clearance, not accidental airborne snap. |
| Intent | `toward_threshold`, `away_threshold`, `down_threshold`, `suppress_while_down`, `platform_drop_suppression: None/DroppedFeature/All`, `platform_drop_release: Timer/Clearance/Both`; first slice uses existing grace as minimum, later tracks cleared support if needed. |
| Release | `release_scope: SameFeature/All`, `release_cooldown`, `require_exit_from_reach`, reason-specific overrides for voluntary drop/jump, timeout, knock-off, trump. A same-feature geometric lockout requires actual exit from reach before re-entry; an optional timer is independent. |
| Getup | `catch_duration`, `min_hang_time`, `allowed_getups`, per-exit input trigger/buffering/neutral rearm, `auto_getup: Never/HeldToward/Always`, climb/roll/attack durations and destination offsets, existing momentum tuning. Explicit action priority before automatic getup. |
| Resources | `refresh_on_catch` resource mask/policy (air jumps, dash, dodge, recovery, as applicable), optional per-regrab restoration policy; distinguish answering a committed recovery from arbitrary grant of a movement resource. Disabled catch grant does not disable ordinary landing/hit refresh. |
| Hang limit | Optional constant or typed damage-dependent duration; disabled is explicit; evaluate/snapshot at catch or define a stable dynamic rule. |
| Repeat budget | Optional `maximum_grabs`, `reset_on` set of semantic events, saturating count, count accepted catches only. `None` is unlimited, not zero allowed. |
| Repeat modifiers | Separate schedules for catch duration/speed, catch protection, getup protection, hang duration, resource grant, each with independent reset policy when needed. First-grab index is 0 before increment; exhausted table uses last value. No penalties are constant identity schedules. |
| Protection | `catch: None` or typed earned-duration function, `delay` (including move/approach overrides), `refresh: Never/Replace/Max/FirstOnly` as applicable, `clear_on_release`, `getup` per-action windows, repeat modifiers, independent reset rules. In an unprotected profile, no latent catch grant survives into damage facts. |
| Occupancy | Keep existing room-scoped `CombatRules::ledge_occupancy`, `ledge_trump_pop`, `ledge_trump_lockout`; extend with shared occupancy only if a real nonexclusive customer needs it. No competing profile field. |

A stable physical profile is resolved together with game and character data:

1. Backward-compatible defaults supply omitted fields for existing content.
2. Game or mode selects the ledge rules in its existing authored defaults or
   match/room resolution path. Character supplies reach geometry and explicit
   supported overrides, respecting mode authority for competitive rules.
3. An ability may temporarily override catch eligibility/reach during an
   authored active window. It cannot silently override a global deliberate-drop
   veto, custody, capability absence or world admission. Resolve override
   conflicts explicitly; do not stack indefinite multipliers or install global
   mutable state. On interruption, completion, hit or ownership loss, remove
   the override through the normal action lifecycle.
4. The movement tick receives resolved typed values and facts. Freeze/pin the
   mechanical revision at the existing supported activation boundary. Replays
   and rollback peers must use the same rules. Any supported runtime changes
   must use existing revision/activation semantics, not unsynchronized hot
   mutation of active attachments.

Actual existing data roads to extend:

- `game/ambition_content/assets/ambition/platformer_defaults.ron` and
  `crates/ambition_platformer2d_assets/src/gameplay_defaults.rs`.
- `MovementTuning` -> `AxisSweptParams` in `movement/tuning.rs`, character
  `movement_tuning` and the existing match body/seat resolution in
  `crates/ambition_match/src/prepared.rs`. Audit partial `MatchBody` overrides so
  a character's full movement tuning does not accidentally erase the selected
  mode's catch/contest policies. Reuse the existing overlay semantics rather
  than introducing a rival precedence model.
- `game/ambition_demo_smash/assets/data/room_rules.ron` and combat's scoped rule
  projection for existing ledge occupancy. Inspect the actual Smash body/default
  pack data and every affected sibling when wiring the movement rules.
- Existing authored move windows/technique admission for recovery overrides;
  bridge to the kernel through typed resolved context. The movement core does
  not import combat, character catalog or a scripting runtime to read a move.
- Existing tuning inspector (`ambition_dev_tools/src/dev_tools/editable.rs`),
  serialization, canonical motion codec and rollback registry. New fields are
  intentionally an authored/wire revision; supply defaults and version/migrate
  explicitly, update all producers/consumers and reflect/hash the same rules.

### 4.1 Repeated catches and conditional values

History rules are not release lockouts. A release lockout says "do not catch
this again yet" to respect a control action; a repeat budget or penalty says
"this successful recovery is worth less" for balance. Make either available
without the other. Preserve hit knock-off and trump penalties separately.

Start with typed constant values, bounded piecewise-linear curves, indexed
multipliers and explicit event reset masks. Keep the existing counters and
clocks where semantics match; add a separate counter only for rules with a
meaningfully different reset. No generic event system or expression language is
required to ship the two present profiles. Damage, damage percentage versus HP,
true airtime and contact-relative time are distinct inputs; use only values
provided by their domain owner, with explicit units. If a ruleset needs damage
in a ledge formula, provide a small typed context from the actor/combat boundary;
never import combat state into the pure movement crate or substitute raw HP for
Smash percent. Count a real landing or specified hit event, not a one-tick
spurious support contact, and do not reset the budget merely by catching.

Audit all protection sources. Present catch, roll and attack share a ledge
protection timer; an unprotected catch profile should not globally disable
ordinary dodge, respawn, or authored getup protection. Separate window ownership
if necessary to express catch versus action grants, without adding a parallel
damage pipeline. Maintain the existing hazard-over-ledge ruling (Q43); no
inherent protection against environmental hazards follows from attachment.

## 5. Initial content profiles and Ultimate expressiveness

These profiles are proposed initial authoring choices, not constants asserted
as game canon. Keep a compatibility profile with the baseline values first.

| Choice | Ambition Adventure (initial recommendation) | Smash (initial recommendation) | Future mantle/precision customer |
| --- | --- | --- | --- |
| Grounded grab | Disabled; require a jump to ascend a raised ledge | Disabled | Can select explicit grounded parkour later |
| Ascending | Toward input on genuine jump/recovery; assisted on intent | Normally disabled or move-specific | Toward or automatic |
| Falling | Automatic within normal reach; assistance on intent; either side | Facing or move-specific, reliable recovery | Toward or automatic |
| Down / deliberate platform drop | Suppress both paths | Suppress both paths; preserve recovery exceptions only if explicitly wanted | Configurable |
| Voluntary release | Same feature until cleared, optional short timer; down can suppress all | Tune cooldown and scope to ruleset | Same feature or all |
| Getups | Keep current Smash vocabulary, held-toward climb available | Deliberate getups; retain current behavior until explicitly tuned | Catch-to-mantle or chosen actions |
| Catch protection | Proposed none | Existing earned/diminishing protection initially | Optional |
| Repeat penalties | Supported; start with control lockouts, decide other modifiers by play | Preserve six-grab budget and existing curve initially; tune independently | Optional |
| Hang timeout | Proposed unlimited initially, tune if needed | Preserve existing 5 s initially | Optional |
| Resource refresh | Preserve current catch refresh initially; expose selective penalty if infinite recovery becomes a problem | Preserve catch reset of recovery resources | Configurable |
| Occupancy | Existing room rule unless changed deliberately | Existing Trump; Hog supported for Melee-like game | Optional future Shared |

The model must be able to express Ultimate-like behavior without an engine
branch named after Ultimate. Existing source already implements a subset:
trumping, hogging alternative, exposed catch frames, off-ledge-earned
protection, a diminishing regrab grant, finite hang and a six-catch limit.
The Smash parity inventory also records tether and teleport recovery. Retain
those implementations and generalize their policy seams rather than build them
again.

For closer Ultimate behavior, the same vocabulary needs separate catch and
getup intangibility schedules, distinct counter reset events, damage/airtime
functions, conditional vulnerability windows, repeated-catch slowdown, and
ability-specific snap windows/directions. A damage-split hang duration and
true-airtime-based protection require typed context described above. Tether
acquisition/reeling is an existing alternative approach; it should use the
same attachment/custody contract at actual catch, not pretend its long-range
line is ordinary hand reach. Exact move exceptions, thresholds, frame-rounding,
reset events and damage formula must be verified against reference behavior
before labeling any preset frame-perfect Ultimate. Melee likewise is a target
profile, not an assertion of parity. Hornet-inspired mantle behavior is a
product reference, not a reverse-engineered Silksong algorithm.

## 6. Implementation sequence

Deliver playable increments. Each phase should stand on its own; no requirement
to finish a general policy framework before fixing observed controls.

### L1 — Intentional descent and unintended walking catch

1. Reproduce on a current playable Adventure room with adjacent one-way
   platforms, and a raised lip approachable by holding right. Inspect ground
   support and its transition, jump/drop operations, local input, ledge
   candidate and accepted reason. A targeted opt-in trace/overlay can show
   these facts; do not add perpetual logging or a separate harness.
2. Make both intentional drop gestures suppress both current snap paths while
   the committed platform drop is active. Respect held-down intent even when
   the platform timer expires; release down and clear the deliberate drop
   to resume normal falling grabs. Check wall-cling does not defeat the veto.
3. Preserve existing grounded gate. Repair the measured source of spurious
   airborne eligibility near a seam/step, using actual support-departure and
   jump facts as appropriate. A true walk-off still permits a catch below.
   Do not introduce an arbitrary jump requirement for every ledge grab.
4. Play the two original reproductions, plus a deliberately short jump and a
   hands-off falling catch. Fix the behavior before more tuning.

**Result:** intentional descents succeed; holding right against raised terrain
is not automatic climbing; real falls and attempted jumps remain recoverable.

**Landed (2026-12-14), not yet played.** `try_start_ledge_grab_clusters_in_frame`:
a deliberate descent (a platform drop in its grace, or the stick held down
past `LEDGE_DESCEND_SUPPRESS`, the drop's own threshold) vetoes both catch
paths, wall contact included. The resting-support check that only guarded
the falling snap now guards the directed reach too, so the tick of lost
ground at a seam or step no longer catches the lip the body walks toward.
A real jump or walk-off clears support and still catches. Checks:
`a_deliberate_descent_catches_no_ledge`,
`a_body_on_its_feet_does_not_catch_the_lip_it_walks_toward`.

### L2 — Move existing behavior into authored profiles

Migrate current reach, timing, intent, protection, repeat budget, release,
resource and getup parameters to typed tuning, with compatibility defaults.
Keep existing `LedgeMomentumTuning` and combat room authority. Wire one authored
Adventure profile and one Smash profile end-to-end through the existing
preparation and mode precedence. Set Adventure catch protection to none as the
initial recommended play candidate (leave getup defenses explicit); preserve
Smash protection and contest behavior. Keep unsettled values visibly editable.
Check that adjusting a profile in data and restarting/reloading at the supported
boundary changes behavior without rebuilding Rust. Revalidate affected old RON
and codec/snapshot registration, including canonical scale.

**Result:** working data knobs in both customers, not just structs/defaults.

**Landed (2026-12-14), not yet played.** `LedgeRules` (`ledge_grab/mod.rs`)
on `MovementTuning::ledge` / `TraversalAbilityTuning::ledge`, overridden per
match by `MatchBody::ledge` (the existing `over` precedence):
`max_grabs` (`None` unlimited), `hang_limit` (`0.0` none),
`release_cooldown`, `catch_protection` (`None` grants nothing; otherwise the
earned window, its regrab scales and its exposure), `fall_snap`,
`descend_suppress`. `LedgeRules::LEGACY` is the default, so unauthored
bodies play as before. Authored: Adventure in
`ambition/platformer_defaults.ron` (no catch protection, no hang limit),
Smash in `ambition_demo_smash/.../match_rules.ron` (the legacy rules,
spelled out). Editable in the tuning inspector (budget, hang, cooldown,
protection on/off). Wire: `GGRS_ROLLBACK_SCHEMA_VERSION` 600 -> 601.
Later the same day (wire 603 -> 604): the catch reach band
(`reach_up/down/out`, canonical units, scaled once by the body), the falling
snap's speed, the grab-intent dead zone and `refresh_on_catch` (off: a
catch answers a spent recovery and refills nothing). The inspector edits the
reach band and snap speed too. Still the engine's: the precise band (the
momentum reward's), getup durations, roll overshoot and the getup stick's
dead zone; no ruleset has asked for them.

### L3 — Sweep, stable features and selection

Use actual accepted travel to find lip intersections; respect local gravity,
material scale, temporal movement and portal chronology. Preserve legacy
endpoint behavior for stationary reach, use a cheap spatial broad phase, and
rank candidates jointly. Add canonical feature identity where needed and use
it for custody and release. Keep normal/assisted regions separate, with no
requirement that the old oversized band be the final geometry. Tune normal
reach and assistance with Scout and a representative differently sized fighter.
Inspect fast falling, rising short jumps, neighboring opposite-side ledges,
solid and one-way platforms, and moving/sloped support. Ensure the selected
latch cannot cross a blocker or aperture; continue to report real motion to
later contact readers. Do not build a second physics pipeline.

**Result:** forgiving catches when reach is genuinely crossed, with less
magnetic assistance and deterministic choice among nearby features.

**Partly landed (2026-12-14).** The falling snap ranks both sides (precise
reach first, then the shorter snap, then the side the body faces) instead
of taking whichever side the loop tried first. **Swept discovery:** the
kernel passes the tick's start position (`swept_from`); a fast fall whose end
sample is past a lip's whole reach band (58 units: at 20 fps, a fall of
1,160 u/s) probes back along the leg and catches the earliest lip it
crossed. Only a leg along gravity (sideways at most a quarter of the fall),
with no portal link in the admission, and not a landing. Identity: a lip is
its coordinate and side, matched within `LEDGE_LATCH_TOL`, which the carry,
the release lockout and the latch already share; a persistent feature key
waits for a custody customer that needs one. Not yet: the normal/assisted
band retune (play first).

### L4 — Release, getup and repeated-grab policies

Upgrade global voluntary-release cooldown to the selected feature/scope and
clearance rule; preserve real knock-off/trump commitments. Make resources,
catch and getup defense, catch duration, hang timeout and repeated penalties
independent. Reuse existing counters and add only those demanded by reset
semantics. Check the contested-latch transaction and avoid grants to refused
contenders. Add an optional direct catch-to-climb transition if a content
profile asks for it. Existing roll, attack, jump and drop remain first-class.

**Result:** Adventure can disable catch protection without disabling penalties
or all ledge actions; Smash can author repeated-catch limits and defense;
voluntary release is not an involuntary recapture loop.

**Partly landed (2026-12-14), not yet played.** `LedgeRules::same_ledge_lockout`:
letting go (drop, ledge jump, release, hang limit) holds THAT lip out of
reach of a catch until the body has left its reach or lands
(`BodyLedgeState::released_lip`/`released_side`); other lips catch once
`release_cooldown` runs. Adventure: lockout on, cooldown 0.1 s. Smash:
lockout off (the legacy global 0.25 s). Catch protection, the budget and
the hang limit were already independent (L2). Wire: 601 -> 602.
**Getups (wire 602 -> 603):** `climb_on_toward` (the held-toward climb,
on), `mantle` (a direct catch-to-climb with no input unless the stick drops;
off in both games) and `getup_protection` (a scale on the getup roll's and
attack's windows, 1.0). Explicit roll, jump, attack and release keep
priority over the mantle. **Contested catches:** a catch's grants (the budget
count and the resource refill) are paid on the hang's first tick
(`grant_the_catch`), not at the latch. `resolve_ledge_trumps` runs after
the kernel in the latch's own tick, so a body that loses the edge there
(Hog's newcomer, Trump's displaced holder this tick) never hangs a tick and
gets neither; its catch protection was already cleared by the knock-off. Not yet: repeat schedules for catch duration,
reset events beyond land/hit (no customer has asked).

### L5 — Targeted parity and ability overrides

Wire move-scoped eligibility using the existing authored technique route.
Pilot with one real recovery move and existing tether/portal cases rather than
migrating every fighter's moves at once. If exact Ultimate-inspired rules are
selected, add the needed typed damage/airtime and history modifiers and verify
reference timings separately; keep legacy behavior and Adventure unaffected.
A second game can select stricter recovery or automatic mantle without a new
collision implementation. Full frame parity and animation polish are separate
follow-ups, not prerequisites to a playable ledge fix.

**Result:** actual ability-window and profile variation in a running game.

**Pilot landed (2026-12-14), not yet played.** A move's `gates.ledge_catch`
(`MoveLedgeCatch`: `Rules` default, `Refuse`, `Snap`) reaches the kernel as
`InputState::ledge_catch` while the move plays, the same road as
`stops_at_ledge`; it is per-tick input, not snapshotted state. `Refuse`: no
catch. `Snap`: a lip in reach catches with no input at any speed. Neither
overrides the deliberate-descent veto, the catch budget or a release
lockout. `gates.ledge_catch_window: Some((from, until))` holds the gate
for that part of the move only (seconds from its start; absent, the whole
move). Pilot: Scout's teleport recovery (`phase_shift`) snaps from its
arrival (0.14 s) to its end, so pressing it beside a ledge still
teleports. Not yet: tether catches (no tether recovery in the current
roster's data), damage- or airtime-dependent modifiers (no ruleset asks;
§8 keeps exact Ultimate parity a later decision).

## 7. Verification and handoff

Feel is for Jon to report when he plays; it is not a gate. The following is a compact
acceptance checklist, not a mandate for a large new regression suite or fixed
assertions about changing content. Add inexpensive targeted checks where
algorithmic errors or rollback breakage would otherwise be hard to see; reuse
existing ledge, movement, scale, collision and Smash witnesses. Prefer semantic
invariants and current authored data over snapshots of arbitrary values.

| Scenario | What to observe |
| --- | --- |
| Drop through neighboring platforms using either supported gesture | No unwanted grab during the intended drop; held down keeps descending; releasing it restores catching when allowed. |
| Walk into a raised platform / across a small seam | No involuntary climb. Jumping near the same ledge works. |
| Walk off a cliff and fall toward a lower edge, no input | Genuine descent catches within normal reach; no jump prerequisite. |
| Fall fast / narrowly miss jump | A crossed reachable lip catches; outside the selected region or blocked path does not; no crossing a portal discontinuity. |
| Competing candidates and two fighters on one ledge | Stable chosen feature and correct Hog/Trump behavior; no denied-latch resource/protection gift. |
| Voluntary drop, catch another nearby ledge | Same-feature regrab blocked as declared; distinct edge remains available when policy permits. |
| Repeated catches and a real landing / hit | Configured budgets and modifiers reset only on the specified events; zero catch protection really grants none; ordinary getup/dodge defense is unchanged unless authored. |
| Moving/sloped lip, rotated frame, scaled body | Contact persists or releases correctly; reach scales once; getup has admitted clearance; no broken existing portal behavior. |
| Data edit and replay | Adventure/Smash select different rules without a Rust build; canonical resolved tuning and state agree across rollback/replay and prepared revisions. |

Record the actual playtest room, controls, accepted catch reason, relevant
profile values and remaining defect. Use a small reusable debug view (reach
bands, swept witness, candidates/refusal reason, support state, counter and
protection clocks) only if it materially helps tune the feel. No blanket full
suite, broad speculative regression campaign or large authoring rewrite as a
substitute for implementing and playing the game.

When changing canonical state, audit `motion_codec/axis.rs`,
`motion_codec/axis/state.rs`, `snapshot_impls.rs`, runtime rollback registration
and state reconstruction. New persistent identities, timers and counters must
be included in deterministic state, not kept in unsnapshotted presentation or
AI caches. Check that navigation/AI uses the same eligibility and reach facts;
do not duplicate magic constants in a planner. If the new behavior materially
changes reachability, remeasure affected routes rather than asserting a fixed
old graph. Preserve existing moving-platform, hazard, recovery, ledge-facing
and momentum semantics except where a selected policy explicitly changes them.

## 8. Decisions to revisit with play evidence

- Exact normal and assisted geometry for Scout and different bodies; how much
  directional assistance is needed without automatic stair climbing.
- Adventure catch protection (initial candidate: none), getup protection,
  timeout, hard repeat limits and whether resource or catch-speed penalties
  are worthwhile. Support all relevant knobs; do not impose competitive
  punishment in exploration by default just because the engine supports it.
- Best same-feature release clearance and neighboring-edge timing; minimum
  downward intent threshold across keyboard, controller and touch.
  Evidence (2026-12-14): with the Adventure `release_cooldown` of 0.1 s, the
  navigation graph of `fantasy_mountain_pass` has no route from the spawn
  to the closed gallery (the dev check
  `the_high_pass_winch_opens_the_lower_route_on_return_visits` fails at
  "drop from the shelves"). At 0.25 s the route is there. A drop leg's
  rollout catches a lip again after it lets go, and does not land. A player
  who walks off the same edge acts the same at both values. A follower that
  holds down for a drop is not a fix yet: the App walker's ArrowDown also
  fast-falls, but a brain's stick does not, so their falls do not agree.
  Pressing down only while a drop leg hangs (in the air, at a wall, at rest)
  repairs the High Pass route, but the App walker then stops hanging in
  `central_hub_complex` (529, 1228) on a route that it walked before.
  Navigation needs one deliberate-descent input that each leg driver
  expresses the same way, or a cooldown that the rollouts survive.
- Whether Adventure benefits from a distinct catch phase or direct mantle,
  versus retaining its already useful ledge roll and held-toward climb.
- How closely Smash should match Ultimate vs retain its own tuned rules.
  Exact parity is an explicit future decision, not a claim made by this plan.

Do not gate L1 on these decisions. The observed controls can be repaired while
keeping the rest of the system's tuning stable.

## 9. The vault, and the wait for the hands (2026-12-27)

A ledge must make movement smoother, not stop it. Both games use one mechanism;
each authors its own `LedgeRules`.

| Rule | Adventure | Smash |
|---|---|---|
| `fall_snap`: a fall with no input is caught | no | yes |
| `wait_for_hands`: the body's own motion brings the hands to the lip first | yes | yes |
| `vault_reach`: a body that holds toward a lip goes over it with no hang | 76 | off |
| `settle_time`: the body eases into the hang | 0.06 s | 0.05 s |
| `act_delay`, `toward_delay`: before a press, and a held stick, act | 0, 0.05 s | 0.06 s |
| `wall_climb_deadzone` (a movement tuning): up on the stick that climbs a wall | 0.5 | 0.25 |

- A rise that clears the lip is left alone. One that does not is taken over by
  the vault when it is no faster than the vault starts. The vault ends at the
  body's run speed.
- A fall faster than `vault_max_fall` hangs first. In Adventure this is the
  main way to a hang.
- A press during `act_delay` is held (`LedgeGrabState::queued`), not lost. A
  jump that leaves the ledge spends its press, so it does not also spend the
  air jump.
- The getup picture runs on `LedgeFacts::progress`, whatever time is authored.

Not authored, because the value is geometry and not feel: the hang's offset from
the lip (4 below, 1 across; the edge's identity is computed back from it) and
the tolerances that match a lip to its block.

`ledge_grab/feel_tests.rs` holds the approaches.

## 10. A vault keeps the speed that the body came with (Jon, 2026-12-29; plan)

> Mantling onto ledges when you are flying should preserve your x velocity. Or more generally we should not seek to slow the player down if they mantle in the x direction, it could even be possible to give them a short boost. Might want to make this a data driven number.

Read from the source (95%). Two things take the speed:

- **At the end.** `vault_exit_velocity` (`ledge_grab/runtime.rs`) gives back the run speed (270), or 0.85 of the speed at the catch up to 420. Free flight goes at 760, so a flyer comes out at 420.
- **During it.** The vault always takes 0.24 s, and its last speed is about the run speed. A flyer at 760 loses about 0.15 s.

**New fields of `LedgeRules`:**

| Field | Meaning | Ambition | Smash and the legacy rules |
|---|---|---|---|
| `vault_keep` | the part of the speed toward the platform that comes back | 1.0 | 0.85 |
| `vault_boost` | px/s added to it | 0.0 | 0.0 |
| `vault_speed_cap` | the most that comes back | 900.0 | 420.0 |

- The exit speed is `max(run speed, min(came_with * vault_keep + vault_boost, vault_speed_cap))`, toward the platform, while the stick is held that way. With no stick it is zero, as now.
  `ledge_momentum` stays for the ledge jump only.
- `came_with` is `momentum_at_grab` along the side axis. It uses the speed before the wall took it (`pre_wall_vel`) already.
- **The time follows the speed.** In `getup_progress`, a vault takes `vault_time * clamp(run speed / exit speed, 0.35, 1.0)`. Compute it from the state (contact, momentum, rules), and do not store a second clock.
- **A flyer flies on.** When free flight is on at the catch, the end of the vault does not set `on_ground`, so the ground does not brake it. A walker lands and runs as now, and slows to its run speed by the ordinary ground rule.
- A boost is a number to try, and not the default. Try 40 with the developer sliders (`editable.rs` has the vault fields already).
- Write the fields in `platformer_defaults.ron`, `match_rules.ron`, the codec (`motion_codec/axis.rs`) and the sliders. `vault_speed_cap` and `vault_boost` scale with the size of the body, as `x_cap` does.

Tests in `feel_tests.rs`: a flyer that meets a lip at 760 px/s with the stick held leaves it at 760 in 0.1 s or less, and still flies. A runner at 270 is as before, to the pixel. A dash at 500 leaves at 500. With the stick let go the body stops on the lip.
With `vault_boost: 40`, 270 leaves at 310. The Smash tests do not change.
