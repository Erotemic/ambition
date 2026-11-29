# Crushing, compression and motion authority

**Status:** Q187 is resolved at the architectural level (Jon, 2026-11-26).
The design below follows from the ruling; the numerical model and the
deterministic fallback were decided the same day (below). C0–C3 and C5 landed
2026-11-26, with C4's pinch report, compression and failure responses (receipts
under [Stages](#stages)). C4's `one_way_yields` input and per-body names, and
C6's policy and squash presentation, landed 2026-11-27, with C4's app-level
witness (death through the ordinary path, the same under a rewind). Every
stage is landed. Work: queue CRUSH.

## The ruling

Crushing and obstruction response is one engine system, not a portal
policy.

- **Displacement** when a body has room to escape.
- **Directional squish and flattening** of compressible bodies, which can
  damage or kill.
- **Bodies differ** in compressibility, durability and material failure.
  Some survive being flattened; incompressible bodies resist deformation.
- **Moving surfaces differ** in motion authority: drive strength, mass,
  momentum and resistance to obstruction. A surface stalls when it meets
  enough resistance. A high-authority surface displaces, crushes or ejects
  what obstructs it instead of stopping.
- **Velocity alone does not decide priority.** A slow hydraulic press can
  exert great force.
- **A portal on a moving train does not stop the train** because an
  ordinary object straddles the portal: the object is displaced, crushed,
  destroyed or ejected. A small force-limited platform may stop.
- **Constraints transmitted through portals** take part in the same
  resolution as ordinary local constraints. Closing the portal is not the
  default response.
- **Configurable by game, body and surface.** Mary-O keeps its behaviour:
  when a moving one-way platform raises the player into a ceiling, the
  player falls through the platform. Ambition generally crushes.
- **Not a gate on portal work.** M1, M2 and the other portal work proceed
  without the whole system ([portals are moving
  frames](portals-are-moving-frames.md)).

## The current state

The original report-only kernel is superseded. Source reviewed at
`c903d99e8c2e`, 2026-11-29; the receipts below record the implementation runs.
This review did not rerun them.

- The kernel reports opposing claimants as `AxisConstraintConflict`.
  [`TickObstructions`](../../../crates/ambition_platformer2d_runtime/src/obstructions.rs)
  publishes the body results in identity order. `respond_to_obstructions`
  applies the selected body's compression, damage, destruction or ejection
  response through native state and the ordinary hit path.
- [`platforms::obstruction`](../../../crates/ambition_platformer2d_world/src/platforms/obstruction.rs)
  admits a yielding or limited platform's proposed motion. The platform
  records its accepted delta, which also supplies rider carry. The default
  unstoppable path retains its direct advance.
- [`portal_world::carried`](../../../crates/ambition_platformer2d_runtime/src/portal_world/carried.rs)
  supplies the carried-material obstruction for the hosted-aperture pilot.
  Keep the pairwise scope and exit-host limitation stated in C5's receipt.
- [`Squash`](../../../crates/ambition_platformer2d_core/src/crush.rs) retains
  rest size and recovery rate. Compression changes `canonical_size`.
  `BodyMaterial` is a similarity with one uniform scale, so it cannot itself
  encode an independent squash on one axis.
- The one-way policy and Mary-O control have kernel witnesses. Ambition's
  named character/lift policies and squash presentation are installed. C6
  records the ordinary authored configuration.

These operations do not define whether a new static solid may appear over
an occupant. [W4](reusable-authored-world-composition.md#w4--admit-a-door-that-would-occupy-a-bodys-space)
owns the door's requested spatial change. Keep that pre-publication decision
separate from an accepted moving driver's response.

### Material-response followthrough

The `c903d99e8c2e` review found three remaining consumer corrections under
[portal R4](portal-implementation-review.md#r4--carry-exact-obstruction-evidence-through-response).
That review owns the numeric source witnesses and evidence limits. Preserve
C4's ordinary pinch/damage/recovery coverage, C5's yielding-host pilot and
the direct unstoppable path.

- **Compression coordinates and credited relief.** The obstruction axis is
  in the body's root chart; `respond_to_obstructions` uses that same index
  in `canonical_size` and credits the computed reduction. Turned material
  can therefore shrink a different physical extent. A response proposal must
  identify the material direction it changes and credit only admitted relief
  along the actual constraint. `CompressAxes::Vertical` must follow the
  body's own up. Keep `Squash`'s canonical rest-size ownership.
- **Exact hosted material.** `publish_carried_obstructions` clips
  `body.aabb()` by the mouth plane, maps it and publishes another AABB;
  `accepted_through` treats that envelope as physical contact. Its query
  accepts turned bodies without a specialization guard. Keep the envelope
  for candidates and carry the canonical subset, finite cuts, map and
  admitted sample to the precise decision. Retain cheap axis-box arithmetic
  where its preconditions hold. Unsupported or refused material requires an
  explicit proposal outcome, rather than disappearing from admission.
- **A limit is accumulated depth.** The remote `accepted_through` branch
  adds the full allowance on each call without subtracting existing depth.
  Use the same already-spent allowance meaning as local C3 and verify the
  residual in the declared chart/scale. This correction already belongs to
  the supported pairwise box case.

Extend the native C4/C5 witnesses with a quarter-turned compressible body,
a thin turned body's empty envelope corner and a limited host over several
ticks, including release and rewind controls. Keep the shape/pose proposal
admission explicit for compression, recovery and ejection; a canonical size
write or a local envelope clearance alone does not establish physical fit.
The first correction need not support chained bodies or an independently
moving exit. Prepare exact obstruction work only for host proposals whose
authority can stall, retaining immutable room/query input within that phase.

## Terms

- **Obstruction:** a body that a moving surface's proposed motion would
  put in a place no claiming surface admits. The kernel's
  `AxisConstraintConflict` is one obstruction on one axis.
- **Driver:** the claiming source that moved into the body this step.
  The driver is identified by relative motion (which surface closed on the
  body), but that only says *who* pushes; how hard it pushes is its
  authority, which is not its speed. A conflict between two still surfaces
  has no moving driver. That fact alone does not distinguish a body moving
  into the gap from a new solid being published over it.
- **Motion authority** (per surface): the implemented allowed overconstraint
  depth before its motion stalls, or an explicit unstoppable policy. This
  is the bounded model below, not a force/mass solver. A slow press can have
  more authority than a fast plank.
- **Resistance** (per body): its optional compressibility and failure
  response. The implemented policy does not model body mass.
- **Response:** what gives way. One of: the driver stalls (keeps the
  valid part of its move), the body is displaced along a free direction,
  the body compresses, is damaged, is destroyed or is ejected, or the body
  passes through a support that yields (Mary-O's one-way).

## How the existing parts fit

- **Movement models.** Every movement model ends in the same kernel sweep
  and axis repair, which already reports the conflict. The response reads
  the conflict, not the model, so a walker, a ball, a crawler and a flyer
  are crushed by the same rule. A model that has its own collision shape
  (a crawler's adhesive body) reports through the same conflict.
- **One-way surfaces.** A one-way support claims a body only from above
  its face. Whether a one-way support may give way under compression
  (Mary-O) or holds and crushes (Ambition) is a policy flag, decided in
  the response, not by removing the one-way's claim in the sweep.
- **Moving geometry.** Platforms, lifts, ferries, planks and changing
  supports (`shape_before`) are the drivers. Each motion law gains a
  proposal and an accepted prefix (stage C3); riders are carried by the
  accepted motion, so carry never disagrees with what happened.
- **Body collision shapes.** Directional squish changes the body's
  `canonical_size`; its material similarity still supplies scale and
  orientation. `Squash` retains rest size until recovery completes. Keep the
  shape and reference-frame contract explicit at each reader.
- **Portal frames.** A solid met through an aperture is a claimant in the
  same axis repair (to be witnessed in C1). A moving portal's host is the
  driver of the constraints met through it, with the host's authority:
  the train's portal crushes or ejects; a light platform's portal stalls.

## The numerical model and the fallback (decided 2026-11-26)

Decided under the autonomous-decision rules
([autonomous decision-making](../../concepts/autonomous-decision-making.md)),
because C4 could not start without them and neither changes a ruled
behaviour.

- **One unit: pixels of overconstraint.** A pinch's size is the conflict's
  `overconstraint()`, the depth of the empty interval along its axis, read
  from the step that met it. Authority and resistance are both depths in
  that unit, so they compare without a mass or a force, and every number is
  a sum or a minimum taken in a fixed order (bodies by `SimId`, movers in
  their set's order): the same on every peer.
- **Authority is the depth a surface will push past a body's room.**
  `Yielding` is 0, `Limited { max_overconstraint_px }` is its limit,
  `Unstoppable` has none. Speed never enters: a slow press with a deep
  limit crushes where a fast plank with a shallow one stalls. The force the
  first sketch carried (`max_force`) had no quantity to be compared with in
  this model, so it is gone rather than kept unread.
- **A stall against several bodies** keeps the smallest accepted fraction
  of the move over the bodies its leading face meets (C3's
  `accepted_fraction`, pairwise).
- **Resistance is spent in order.** A body takes a tick's overconstraint
  first by displacement when it has room (no pinch is reported then), then
  by compression up to `(1 - min_scale)` of its extent along the crush axis
  (less what it is already squashed), then by its failure response:
  `Damage` deals `per_px` per pixel left, capped at `per_tick_cap`, through
  the ordinary damage and death path; `Destroy` deals a lethal hit through the same path; `Displace`
  ejects it (the fallback's search); `Rigid` takes nothing.
- **Two unstoppable drivers** both keep their schedules; the body between
  them takes the whole response, as it would from one.
- **The deterministic fallback.** When the response leaves a body that
  may move overconstrained (a `Displace` body, a survivable body already at
  `min_scale`), it is ejected along the pinch's free axis (the axis across
  the conflict's): the nearest position, searched outward from where it
  stands in 1 px steps up to its own extent along that axis, the negative
  side before the positive at each distance, where it overlaps no full
  solid. If there is none, it is held where it stands and the pinch is
  reported again next tick, never moved into a solid. A `Rigid` body is
  held and reported (today's behaviour, and the default's). The search is a
  fixed sequence of probes against the same world the step read, so a
  rewind replays it exactly.
- **`one_way_yields`** stays a game rule: true (today's kernel, Mary-O)
  keeps a one-way support out of every reported pinch, and the body falls
  through it; a game that sets it false gets the pinch reported with the
  one-way as a claimant, and the body's resistance answers it.

## Design

### One resolution, wherever the constraint comes from

The obstruction is read from the kernel's own conflict, which already
names its sources. The axis repair reads its claimants through
`material_axis_hits`, which takes the body's material cells from
`MaterialCast` (`.cells(admission)`), the same cast that carries a body
across a portal ([accepted motion across portal
charts](collision-and-ccd.md#accepted-motion-across-portal-charts)).
The premise, read from source and not yet witnessed, is that a solid
met through an aperture is a claimant in that set, so it produces the
same conflict, with a source that names the far-side surface. C1's
portal test proves or refutes it; if it is false, C1 routes the mapped
claimants into the same set rather than adding a portal-side resolver.
The resolver below never asks whether a source is
portal-carried. What differs for a portal is only *who the driver is*:
the host's motion carries the aperture, so the driver of a constraint
met through a moving portal is the host. That is how the host's
authority reaches the body (stage C5).

### Policy, at three levels

The native policy resolves two independent values. Surface authority uses
the surface's own value, then its named value, then the game's lift/default
rule. Body resistance uses the body's own value, then its character's named
value, then the game default. A body value does not override a surface's
authority.

```text
GameCrushPolicy      default_authority, default_resistance, one_way_yields: bool
SurfaceAuthority     Yielding | Limited { max_overconstraint_px } | Unstoppable
BodyResistance       { compress: Option<Compressibility>, failure: FailureResponse }
Compressibility      { axes, min_scale (e.g. 0.35), recover_per_s, survivable: bool }
FailureResponse      Damage { per_px, per_tick_cap } | Destroy | Displace | Rigid
```

- `Yielding` (a cardboard lift, an elevator with a safety stop): the
  driver stalls on any obstruction.
- Authority uses the overconstraint model: a slow press can be
  `Unstoppable` or a high `Limited`; a fast light plank can be `Yielding`.
- `Limited`: the driver pushes until the overconstraint reaches its
  limit, then stalls.
- `Unstoppable` (the train, a crusher): the driver keeps its schedule,
  and the body takes the whole response.
- A body with `Compressibility` squashes along the crush axis before it
  fails: its material scale on that axis falls toward `min_scale`, and
  recovers at `recover_per_s` when the pressure lifts. While squashed it
  is a state other systems can read (presentation, abilities, a
  "flattened" pose). If `survivable`, reaching `min_scale` is not death.
- `FailureResponse` applies when the body cannot (further) compress:
  damage per pixel of overconstraint (capped per tick), destruction, or
  ejection. `Rigid` is an incompressible body: it does not deform.
- Before any of these, a body with room to escape is **displaced** along
  the free direction (out of the pinch, or off the driver's leading edge).
- `one_way_yields` is a game rule. Mary-O sets it: when a moving one-way
  platform raises a body into a ceiling, the body falls through the
  platform rather than being crushed. Ambition leaves it off.

The **response** is chosen by comparing authority against resistance (a displacement first, when the body has room), in the units of [the numerical model](#the-numerical-model-and-the-fallback-decided-2026-11-26):

| Driver | Body can compress | Body cannot compress |
| --- | --- | --- |
| `Yielding` | driver stalls | driver stalls |
| `Limited` under its limit | body compresses | body's failure response |
| `Limited` at its limit | driver stalls | driver stalls |
| `Unstoppable` | body compresses, then fails | body's failure response |

### The motion law takes a refusal

Stalling requires that a platform's motion law can be told no. Each
mover gains a proposal step: it proposes its delta, the obstruction pass
evaluates the bodies its proposal would overconstrain, and the mover
commits either the whole delta or the accepted prefix (the largest
fraction of the move that admits every body under its authority). The
accepted motion is the one riders are carried by and the one
`last_delta` records, so carry stays consistent with what actually
happened. A mover with no obstruction pays only the proposal: the pass
looks at bodies in contact with it, which the contact snapshot already
lists.

### Rollback and determinism

All resolution state is simulation state: the accepted prefix, a body's
compression and its recovery clock, damage dealt. Each is rewound with
its owner (the platform set, the body's material, its health). The pass
iterates bodies and movers in identity order; nothing reads a
presentation-only value.

## Stages

Each stage lands on its own, with its tests. Stages C0–C2 change no
behaviour.

**C0 — pin what exists.** Witnesses for today's behaviour, so later
stages are measured against it:

- a body between a descending block and a floor reports one Y conflict
  whose sources are the block and the floor, with `overconstraint()`
  equal to the overlap;
- Mary-O: a moving one-way platform raises the player into a ceiling and
  the player falls through the platform (find and name the mechanism;
  this becomes `one_way_yields`);
- a body walking into a still wall reports a motion refusal and no
  conflict (no driver, no crush).

*Receipt (2026-11-26, core `movement/tests/crush.rs`).* The pins found the
plan's first claim false for a full step:
`a_press_closing_on_a_standing_body_passes_through_it_unreported`. A press
descending 6 px a tick onto a body standing on a floor is met by the
gravity sweep as a head contact each tick; the body stays where it stands,
the overlap grows by the press's step (4 px, then 10, … 28 after five
ticks), and no step reports a conflict. Only the one-axis sweep called with
the gap already closed reports one (C1's witness). Mary-O's rule holds as
described: `a_one_way_that_raises_a_body_into_a_ceiling_drops_it_through`
(the lift raises the body to the ceiling, rises past its feet, and the body
falls through it; no conflict on any tick). The wall:
`a_body_walking_into_a_still_wall_reports_no_conflict`.

**C1 — the obstruction fact.** Turn each conflict into an `Obstruction`
{ body, axis, overconstraint, driver source, driver velocity, other
source }, with the driver chosen by relative motion (the claimant whose
surface velocity closes on the body). Published per tick, in identity
order. Tests: a still pinch has no driver; a moving block over a floor
names the block; the same pinch built across a static portal pair names
the far-side solid and produces the same numbers as the local pinch.

*Receipt (2026-11-26, core).* `AxisConstraintConflict` now records
`min_motion` and `max_motion`, each claimant's displacement this tick in the
root chart (from `step_in_root`, so a far-side claimant reads through its
portal), and `obstruction()` returns the `Obstruction` with `driver()`
choosing the claimant that closes on the body (stillness below 1e-4 is no
driver; a tie goes to the min side). Witness:
`a_pinch_names_the_claimant_that_closes_on_the_body` in
`movement/tests/wall_collision.rs`. Still open in C1: per-tick publication in
identity order, and the across-a-portal pinch witness.

*Receipt (2026-11-26, the rest).* Published per tick: the runtime's
`TickObstructions` resource, rebuilt after bodies step from every body's
reported conflicts, ordered by `SimId` (bodies without one last)
(`obstructions_are_published_in_identity_order`). Across a portal:
`a_pinch_across_a_portal_pair_is_the_local_pinch` builds the pinch with a
mouth where the ceiling was and a solid over its exit, and the far-side
solid claims the body with the local pinch's numbers; the rising platform
drives. **Still open, found by C0:** a full step does not report the
commonest crush, a press closing on a standing body (above). The step meets
the press as a head contact and lets it pass through, so the published list
is empty for it. C1 is complete for the conflicts the step reports; making
the step report this one (the press's head claim and the floor's support
claim as one empty interval) is the first piece of C4, since it is where the
body's response will act.

**C2 — policy data.** The three policy tables, with content loading and
validation. Defaults reproduce today exactly (no response). Tests:
merge order (body over surface over game); a policy that names an
unknown surface or body is refused at load.

*C2 receipt (2026-11-26, core `crush.rs`).* `SurfaceAuthority`
(Yielding, Limited, Unstoppable), `BodyResistance` (compressibility and a
`FailureResponse`), `GameCrushPolicy` and `CrushPolicy` (the game's rule and
the surfaces and bodies it names), with `authority`/`resistance` merging
own over named over game, and `validate` refusing an unknown surface or body
or a number out of range. Defaults reproduce today: unstoppable surfaces,
rigid bodies, `one_way_yields`. A moving platform's spec and state carry an
optional own `authority`. Loading the tables from content waits for C6,
which authors the first ones (the types are serde; the core has no RON).
Tests: `the_default_policy_changes_nothing`, `the_most_specific_level_wins`,
`a_policy_naming_an_unknown_surface_or_body_is_refused`.

**C3 — the driver stalls.** Movers gain the proposal step and the
accepted prefix. `Yielding` and `Limited` movers stall; riders are
carried by the accepted delta. Tests: a yielding lift stops on a body
under it, with the rider carried by the accepted delta and the body
untouched; a limited platform pushes until its limit, then holds; a
stalled mover resumes when the body leaves; all three under a rewind.

*C3 receipt (2026-11-26, world `platforms/obstruction.rs`,
`advance_moving_platforms`).* A platform whose authority allows a stall
proposes its advance: it reads the bodies its leading face would push, each
body's clearance against the room's solids (and a one-way only when pushed
onto its top along gravity), and keeps the part of its move that pushes no
body past its allowance (0 for yielding, the limit for limited, measured as
a depth so a limit is not spent again each tick). The accepted move is what
the platform records (`last_delta`), so riders are carried by it. An
unstoppable platform, the default, advances as before and the room builds
nothing for it. Pairwise and box-shaped: a body pushed into a body is not
chained. Tests in `platforms/simulation/tests.rs`:
`a_yielding_press_stops_on_a_body_under_it`,
`an_unstoppable_press_keeps_its_schedule`,
`a_limited_press_pushes_to_its_limit_then_holds`,
`a_stalled_press_resumes_when_the_body_leaves_and_a_rewind_replays_it`.

**C4 — the body gives way.** Compression (material scale on the crush
axis, recovery, the squashed state), damage, destruction, displacement,
and `one_way_yields`. Ambition's defaults turn on physical crushing.
Tests: a body with room is displaced out of a closing gap; a slow press
with high authority crushes where a fast weak plank stalls (velocity is
not authority); an unstoppable block flattens a compressible body to
`min_scale` and it recovers once released; an incompressible body with no
escape meets the deterministic fallback, the same on a rewind; a rigid body takes damage per pixel up
to its cap and dies at zero health through the ordinary death path; a
destroyable prop is destroyed; Mary-O's C0 witness still passes with its
game policy.

*C4 receipt, first slices (2026-11-26).* **The step reports the pinch.**
The axis repair met a press over a standing body one side at a time (the
press pushed the body into the floor; the next repair pushed it back under
the press) and never saw the empty interval. A one-sided repair whose move
would land the body in an opposing claimant (past numeric touch) now
reports the conflict and leaves the body where it stands; a one-way claimant
yields (`one_way_yields`, today's rule), and one pinch is one conflict per
step however many passes meet it. Witnesses (core `movement/tests/crush.rs`):
`a_press_closing_on_a_standing_body_is_one_conflict_of_the_overlap` (the
press drives, the overconstraint is the overlap, three ticks running) and
Mary-O's `a_one_way_that_raises_a_body_into_a_ceiling_drops_it_through`,
unchanged; Mary-O (123), Sanic (48) and the app's platform, lift, press,
moving and portal tests pass on it. **The responses** (runtime
`obstructions.rs`, after the publication): each pinched body answers its
deepest obstruction by its resistance (`OwnResistance`, else the game's):
damage per pixel capped per tick through the hit path, a lethal hit for
`Destroy`, the fallback's ejection for `Displace`, nothing for `Rigid` (the
default). Compression comes first: a compressible body squashes along the
pinch down to `min_scale` of its rest size, and only what is left reaches
its failure response (a survivable body is held flat; one that is not takes
a lethal hit). The squash is the body's canonical size, kept as `Squash`
(rollback state) with its rest size: the material is a similarity, one
scale on every axis, so it cannot hold a squash along one axis. Released,
the body recovers at its rate as far as it has room. Witnesses:
`a_pinched_body_takes_damage_per_pixel_up_to_its_cap`,
`a_displaced_body_is_ejected_to_the_nearest_free_place_or_held`,
`a_compressible_body_flattens_to_its_limit_and_recovers_when_released`.
`max_force` is removed (the model has no force).

*C4 receipt, policy input (2026-11-27).* **One-ways.** The step reads
`World::one_way_yields` (on by default); the runtime copies the game's
`CrushPolicy::game.one_way_yields` onto every live room's world at the
head of the tick (`apply_one_way_rule`, written only where it differs). A
game that turns it off has its one-way pinches reported like any other,
for the body's response. Witnesses: core
`a_one_way_that_does_not_yield_reports_its_pinch` (the lift and the
ceiling claim the body) beside C0's
`a_one_way_that_raises_a_body_into_a_ceiling_drops_it_through`; runtime
`the_game_one_way_rule_reaches_the_room`. **Body names.** The policy names
a body by the catalog character it wears (`CharacterForm`), between its own
resistance and the game's: `the_policy_names_a_body_by_the_character_it_wears`.
*C4 receipt, the running game (2026-11-27).* A ceiling dropped just above
Scout's feet in the calibration lab pinches it against the floor every
tick; the game's policy answers with capped damage through the hit path,
and at zero health Scout dies by an `ActorDiedMessage` whose cause is the
world (`Hazard`). Under a GGRS sync-test session (4 ticks rewound each
tick) the health on every tick and the tick of death are the same:
`a_pinched_body_dies_through_the_death_path_and_a_rewind_replays_it`
(`ambition_app` `app_it`).

**C5 — portal hosts.** `refresh_hosted_portal_frames` becomes a
proposal: the host's motion is admitted through C3, with the host as
the driver of constraints met through its aperture. Host, aperture and
material commit together, or the accepted prefix of all three. Tests:
a yielding host carrying a portal stalls while a body stands in the
portal and the far side would overlap a solid; an unstoppable host
crushes or damages that body by its resistance, exactly as the same
pinch without a portal would; the aperture never separates from its
host; the portal is not closed by default.

*C5 receipt (2026-11-26, runtime `portal_world/carried.rs`).* Before
platforms advance, the portal layer publishes `CarriedObstructions`: for
each body straddling a portal on a moving face, the part of it behind the
mouth's plane, mapped to the exit's chart, and the exit room's solids. The
host's proposal (C3) admits its move against them: the pair's map of the
host's `-delta` pushes that part, and a host that may stall keeps the part
of its move that part has room for. Host, aperture and part commit together
because the aperture follows the host's recorded (accepted) delta in
`refresh_hosted_portal_frames`. The portal is not closed. Test:
`a_yielding_host_stalls_on_a_body_whose_far_side_meets_a_solid` (a yielding
host keeps 2 px of its 4, moves on once the body leaves, and an
unstoppable host keeps its schedule; the aperture stays on its host).
Pairwise: only the straddled portal's host drives; an exit host's own motion
is not read. The unstoppable host crushing or damaging the body is C4's.

**C6 — content.** Author authority and resistance for shipped movers
and characters: the train (unstoppable), lifts (yielding), Scout
(rigid, damage), soft creatures (compressible, survivable flattened
pose). Presentation for the squashed state.

*C6 receipt (2026-11-27).* Ambition's policy is the `crush` section of
`assets/ambition/platformer_defaults.ron` (the game's defaults, installed by
the app as the `CrushPolicy` resource): movers keep their schedule (the
train, crushers); a lift that states no authority yields
(`GameCrushPolicy::lift_authority`, read after a platform's own authority and
its name: `a_lift_takes_the_games_rule_for_lifts`); Scout
(`player_robot_v3`) is rigid and takes a point a pixel, at most 4 a tick; the
puppy slugs and both sheep squash flat, survive it and plump back up.
`the_crush_policy_names_real_characters` refuses a name the catalog does not
have (it caught one). **Presentation:** `ambition_sim_view::squash_view`
publishes each squashed body's size over its rest size, and
`ambition_render::rendering::squash_visuals` draws the body that flat along
the squash and wider across it (the square root), by the body for a player
and by its feature id for an actor; a rigged body's parts are children of its
root, so they flatten with it. The pose-sized bodies
(`sync_sprite_posed_bodies`) wrote the pose's height back every tick and so
undid a pinch on the next; a `Squash` now owns the box until it has
recovered to rest. Witness in the running game: `capture_scene
central_hub_complex player out.png --squash 0.4@20` against the same capture
without it (Scout flat, wide, feet on the floor).

## Independence from portal work

M1, M2, SUP1's portal cases and P5/P6 proceed without this. Only the
admission half of driven aperture motion (C5) waits, and only on C1
and C3, not on C4 or C6.

## Not in scope

A general rigid-body solver, stacking forces through chains of bodies
(a body pushed into a body pushed into a wall is resolved pairwise per
step), and deformable geometry beyond a body's material scale.
