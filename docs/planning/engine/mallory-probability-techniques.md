# Mallory probability techniques: implementation handoff

Baseline: `77525f8245a5`, including Mallory V4 and Fia's Combat Lab. This is a
playable-development plan, not a mandate to build a second combat engine or
write a large regression suite. Current powered specials remain playable melee
moves until their replacements are actually connected. The approved sprite,
normal/smash/aerial kits, form IDs, up-special recovery policy, and existing
V4 aura are retained. Base Analyst remains a martial artist without an actual
chaos field. Malice and Heart of Gold use related mechanics; stronger narrative
power does not mean unbounded Smash advantages.

## Art available now

The renderer targets `mallory_attractor_seed` (projectile sheet, 20 loop rows: ten travel and ten held)
and `mallory_probability_vfx` (detached sheet, 18 rows) are authored sources,
not a simulation. Generate just these targets:

```sh
./scripts/regen/sprites.sh --target mallory_attractor_seed mallory_probability_vfx
```

`data/projectile_visuals.ron` contains dormant look IDs
`mallory_malice_seed_tier1` ... `tier5` and `mallory_heart_seed_tier1` ... `tier5`,
pointing to `malice_travel_tierN` / `heart_travel_tierN`. A logical 112x112 frame
has its nucleus at (56,56), with radii 6,9,12,15,18. VelocityAligned uses the
center pivot. The descriptor's BodyWidth factor is 112/(2*radius), so the live
body width sets the nucleus width, not the total luminous wake. The target
publishes whole frames to preserve that basis. Red is more turbulent, gold
more coherent. The two palettes are not separate simulation algorithms.

The detached target has a fixed (72,72) origin on 144x144 frames. In each row
below, substitute `malice` or `heart` for FORM. Source placement and directional
orientation are authoring hints, not guarantees of the one-shot runtime's
persistent lifecycle or rotation semantics. The art points +X forward.

| Row `mallory_FORM_...` | Clock | Intended emission |
| --- | --- | --- |
| gather | 16 x 50 ms, finite | Charge-start visual preview; do not run it as an irrevocable timer when charge is interrupted |
| release | 10 x 36 ms, finite | Successful projectile launch, at muzzle |
| impact | 12 x 38 ms, finite | Actual terminal body/world contact, not a second damage volume |
| split | 12 x 38 ms, finite | Actual parent-to-children transition, not two additional projectiles by itself |
| field_open | 12 x 50 ms, finite | Field creation at its world origin |
| field_loop | 16 x 55 ms, loop | World-owned field while alive |
| field_close | 12 x 50 ms, finite | Field retirement at the last valid world origin |
| ward_loop | 16 x 45 ms, loop | Source-local facing ward during a live interception window |
| redirect | 12 x 36 ms, finite | Actual successful interception, at contact |

Use `scripts/dev/combat_lab/probability_review.py` for fixed-scale still/GIF
review; see the lab README. The Combat Lab can place and time these rows as
*draft* effects without editing moves; a loop displays one cycle. Neither tool
simulates charge, flight, branching, collision or an interception. Do not infer
physics from a sprite's glowing area. All finite rows end transparent.

## P1 — First playable neutral special: Attractor Seed (Sensitive Dependence)

Make powered N-B a real chargeable ranged attack. Retain the existing displayed
name Sensitive Dependence for now; Attractor Seed is the technique/projectile
name. Keep Base N-B as its existing physical double palm. Use the new `probability_seed_cast` row and its hand gather and release, not
a generic cast. Its first held pose is at 16/52 of the clip and release at
19/52, corresponding to the existing 60 Hz move clock. The separate
`probability_seed_hold` row is an optional periodic body hold for a runtime
that can switch rows while holding; otherwise freeze the cast pose and animate
the held seed independently. Do not restart a cast or trigger release twice.
The original 0.266667 s hold and 0.316667 s release are a useful initial clock.
Keep the 0.8 s maximum hold; permit an ordinary tap and an air release. Start
with one seed and no split. Remove the old damaging melee window rather than
accidentally paying out both. Keep non-damaging startup/recovery motion windows.

This first slice should be achievable through the already shipped content and
ranged event path. Inspect `assets/data/movesets/projectile_polygon.ron` and the
`polygon_cannon` action preset in `assets/data/character_catalog.ron` as concrete
examples. Add two powered action presets that preserve Mallory's existing
locomotion/melee behavior and supply `RangedActionSpec` via `Weapon`. Update only
powered forms' action sources, and ensure that no unrelated attack starts firing
because the character now has a ranged source. Reuse `MoveEventKind::Ranged`;
`crates/ambition_combat/src/moveset/event_dispatch.rs` already resolves
`RangedUse.charge_fraction`, `shot_damage`, equipment, `at_charge`, and the
committed move instance. `RangedCharge` in
`crates/ambition_characters/src/brain/action_set/mod.rs` has damage, launch,
speed, size multipliers and a weak-to-strong look ladder. Do not add another
charge meter or make a second ranged dispatcher. Preserve the committed facing
or intentionally use the existing live aim route; align actual muzzle and art.

Initial tuning hypotheses, not fixed requirements: one forward seed per use,
no gravity, speed ~400-500 world units/s, lifetime ~1.5 s, modest growth in
speed and width, roughly 5-7 Smash percent at tap and 12-14 at full. Home-game
damage must stay on its own scale. Inspect fighter-facet projectile damage
lowering/override and `MoveSpec::shot_damage`; remove any obsolete melee slot
entries for the replaced move and preserve the other overrides. Use the same
initial Smash budget for both powered forms. Keep the existing one-recovery
per airtime logic untouched. Tune in Smash instead of treating these numbers
as a test oracle.

The release is a one-time event, not a loop. Emit the `release` row only on
successful launch, and use `impact` for real projectile outcomes when a suitable
outcome cue seam exists. Keep expiry separate from contact, and do not emit
both generic and custom bursts for one event. Existing projectile visual
registration is data-owned: `game/ambition_content/src/projectiles.rs` reads
`data/projectile_visuals.ron`. The new look rows are already present in the
art overlay. Keep `expiry_vfx` unset until the desired outcome behavior is
connected. Use the existing registered effect sheet path rather than adding a
renderer branch that checks for Mallory.

Potential compiled work in P1: generalize the held charge visual if necessary.
`crates/ambition_render/src/rendering/projectile_visuals.rs` currently has a
player charge path using fixed `CHARGE_LOOKS`. Prefer the resolved ranged
charge profile / muzzle and frozen charge fraction, not a new Mallory-specific
query. Use the same tier selection as the shot, handle cancellation/interrupt,
reflect/portal-facing and owner removal, and let the visual disappear when the
move is no longer holding. The current limb charge cue remains the fallback. The art now provides a
matching `mallory_malice_held_tierN` / `mallory_heart_held_tierN` registered
look for each travel tier: stationary, gravity-upright, with inward-moving
packets and no velocity wake. Choose the matching held/flight tier on the
same charge clock. The held preview uses the midpoint of solved `near_grip`
and `far_grip` sockets (with small art clearance); the authored rig is not a
source of authoritative damage or projectile birth. Select and calibrate a
real source socket/muzzle for the game before connecting the new move.

## P2 — Make bifurcation a real projectile behavior (compile job)

After P1 is playable, add a reusable bounded projectile branch policy. Proposed
first experiment: a sufficiently charged seed splits once after ~0.20 s of
flight into two weaker seeds deflected symmetrically by ~18 degrees in the live
flight chart. A tap is single; start by splitting only at tier 4/5. The split
should be legible and predictable: do not implement arbitrary random critical
hits, rerolls, or invisible random homing. Distinguish the story name from the
existing Down-B Bifurcation; keep its melee release until P3 is chosen.

Engine seams to inspect before changing: `crates/ambition_projectiles/src/entity.rs`
(`LiveProjectile`, `ProjectileSeq`, `ProjectileOwner`, `FiredByMoveInstance`,
`ProjectileLaunch`, `WeaponShot`), `crates/ambition_combat/src/projectile_spawn/`
(`ProjectileWriter`, spawn request and capture of birth context), and the
single unified stepper in `crates/ambition_projectile_combat/src/systems.rs`.
The current outcome port in `crates/ambition_combat_port/src/projectile_outcome.rs`
reports actual creation, contact, reflection, absorption, expiry, retirement.
Use an authoritative split operation (and an outcome fact if warranted), not a
presentation-clock timer and not a script that spawns children after seeing a
terminal hit. Prefer data-owned policy with bounded depth/count that other games
can use. No branch on Mallory's identity inside the engine.

Parent removal and child birth must be one resolved operation; choose the
ordering of split versus contact at the same tick consistently and avoid a
parent continuing to hit after retirement. Inherit live room/chart, current
credit/allegiance, valid move occurrence, remaining lifetime, source identity
policy and portal-relative direction. Reflecting a seed follows the existing
ownership transfer (`intercept.rs`); do not recapture the old shooter. Use
`ProjectileSeq` stable order and the ordinary spawn/collision lifecycle.
Do not let daughters split recursively. If necessary add a bounded shared
family-hit budget or tune the split's damage so hitting both is not a free
unintended double payout. Start with the two children sharing the parent's
damage budget, not each inheriting full damage. The exact budget, spread,
travel speed and contact policy can be tuned later. On actual split, emit the
short `split` row; children draw their own travel loops. Do not keep a ghost
parent or render fixed authored paths as if they predicted actual flight.

## P3 — Down-special experiment: interception first, field second

The current Bifurcation down-B is a two-sided melee blast. Keep it until the
candidate below can be compared in a real match; do not add three competing
specials to one binding. Proposed first replacement in powered forms is
**Weighted Outcome**, a brief forward interception window. It returns
projectiles rather than giving universal invulnerability or an automatic melee
counter. Use the existing `WindowTag::ReflectProjectiles { shape, speed_scale }`
in `ambition_entity_catalog` and the authored region consumed by
`ambition_projectile_combat/src/intercept.rs`. Existing counter/absorption
examples (Officer, Emmy) are useful architecture, but do not automatically
inherit their mechanics. Start with a short visible committed startup, ~0.15 s
reflection and punishable recovery, speed scale ~1.1-1.25. Never reflect a
friendly/own shot merely because a visual intersects it. Validate the actual
region and choose appropriate response to unblockable projectiles via existing
combat policy. Use actual interception outcome for `redirect`, current
interceptor credit and actual point of contact. Ward art is front-facing,
open behind. It represents the reflection window, not a damage or armor bubble.
Use the new `probability_ward_cast` clip for the proposed replacement. Its
open hand is presented from 20/57 through 29/57 of the nominal 57-frame
move (0.333 to 0.483 s), with recovery afterward. There is no baked hit flash
in that body clip, since the ward might miss. For prototype art, render one loop during the window; the persistent cue must
stop on interruption, not leave an invisible reflecting region or stale ward.

Alternate candidate (not committed to a binding): world-locked instability
field, one per caster, short bounded lifetime, visible perimeter, predictable
modification of projectile trajectories (e.g. one deflection per entering
opposing projectile). Start with projectile-only manipulation, no arbitrary
movement debuff, random chance of hit or teleport, and no continuous damage
from particle contact. If the interception is the better Down-B, the field
could be an adventure technique instead. For a compile job, express a reusable
area technique with explicit shape, lifetime, owner/allegiance, per-projectile
entry policy and actual effect; inspect the existing `MoveEventKind::Effect`
/ technique registration (`game/ambition_content/src/input_techniques` and
`crates/ambition_combat/src/technique.rs`) and room/round/session lifecycle.
Use native collision/frame semantics and deterministic source order, one
active field per owner, no repeated per-frame deflections or infinite loop.
Emit `field_open`, own `field_loop` for that exact field instance, and
`field_close` on retirement, subject to the live room still being present.
The candidate `probability_field_cast` pose row places the hands lower,
with onset at 20/57; it is not a promise that the candidate will become a
bound move. The preview circle is not a collision definition. Choose a field radius and
lifetime in simulation and scale art around its declared origin.

## P4 — Runtime power presentation and playtest

Use `actor-power-presentation.md` rather than invent a second effects engine.
Move charge/hold, aura deformation, sustained ward and persistent field should
share independent presentation time and simulation-owned lifetime/strength.
World-locked release trails and hit/reflect effects originate at actual event
position, while limb effects attach to the rig. Keep the existing authored
V4 fields until the runtime equivalents work; then ensure no duplicate glow.
Avoid encoding gameplay in a shader or in authored frames. Use the same
portal-aware geometry, actor lighting and effects registration conventions as
the rest of the game. Test 2.5DP first; retain 2D/2.5DO as supported modes.

Useful verification, not a gate requiring a large test campaign: build only
the relevant Rust packages when runtime changes are made; inspect one native
charged release in both directions, low/high tier, interruption, air release,
reflection, actual branch birth and reset/room transition. Review at stage
scale against dark/light scenery and in the Combat Lab. Fix the defects found,
then adjust balancing after playing. No requirement for exhaustive animation
regression fixtures or a maintainer sign-off before making progress.

This overlay contains no Rust modifications and claims no new gameplay yet.
The next agent should begin with P1, run the game, then implement P2/P3 in
separate incremental passes rather than land all hypothetical mechanics at once.

## Probability visual choreography (V2, incremental on V1)

Both powered forms publish four additional candidate side-view rows, including
actual alternate-facing rigs. Base Analyst and all currently bound attacks are
unchanged. The new rows use the existing limb illumination, field gathering and
heart channels; detached objects are not baked into the character.

- `probability_seed_cast`: gather between two open hands, aim, release, recover.
- `probability_seed_hold`: periodic cradle pose (0.60 s) for a future independent hold controller.
- `probability_ward_cast`: prepare, present a forward palm, recover; no guaranteed redirect.
- `probability_field_cast`: low two-hand placement gesture.

`python scripts/dev/combat_lab/probability_choreography.py --kind all --out-dir
/tmp/mallory-techniques` renders the actual rig poses and existing registered
effect frames into still boards and GIFs. The held seed is at the evaluated
hand midpoint, and the staged birth and ward centers use the solved rig grips.
The proposed branch uses two display trajectories, the opposing cyan probe is
review-only, and the field stays at its chosen display origin until retirement.
The tool does not run Rust, predict collision, validate live socket semantics,
or determine charge-dependent gameplay. `--tier` and `--hold-ms` are independent
authoring controls. `--left`, `--miss`, `--no-aura`, `--board-only`, and
`--background` support alternate visual reviews. No move or fighter bindings
are changed by this pass. P1/P3 should select the appropriate new clips when
the corresponding actual mechanics are connected.
