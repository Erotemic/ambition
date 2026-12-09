# Smash combat mechanics: Melee and modern fighter references

## Teleport and the shared view

In local Melee revision `cf1955f4c`, Mewtwo's Special Hi has separate
startup, travel, and return states. Startup reduces velocity. The lost
state hides the fighter, advances his position, and counts down its travel
frames. The return restores visibility and stops movement before the exit
pose. `ftCamera_UpdateCameraBox` keeps the subject at the fighter's
position. `Camera_80029AAC` eases toward the subject's center, and
`Camera_80029C88` eases the camera position. Zelda and Sheik also have
separate departure and return actions.

Smash opens the two visible apertures before the body can cross. Both
apertures affect the target of the shared camera during this time. Scout
uses the destination that his existing blink preview gives the camera.

**Question:** Which mechanical relationships make a platform fighter's
movement, attack, defense and recovery work together? How can Ambition
use them without reproducing the older game's limitations?

**Source checked 2026-12-07:** supplied Melee source archive, commit
`cf1955f4cc84b60289d83509cea5031749318946`. The archive metadata identifies
`/home/joncrall/code/melee` as its source repository. The implementing
agent often has this checkout. The source paths and symbols below refer to
that revision. Read the local version before making a claim about it.
The archive has no original game data in `orig/GALE01/files/` or
`orig/GALE01/sys/`. It cannot establish all fighter attributes, animation
command timelines, hitbox data or exact frame values. No Melee executable
or original game was run in this review. The decompilation is a reference,
not a library to incorporate. No permission to reuse the game implementation
is established here. Implement the behavior independently.

**Ambition owners:** [fighter quality campaign](../planning/demos/smash-combat-quality.md),
[body action execution](../planning/engine/body-action-execution.md),
[combat reception](../planning/engine/combat-reception-and-injury.md),
[Smash inventory](../planning/demos/smash-parity-inventory.md), and
[Ultimate fighter reference](smash-ultimate-fighter-reference.md).

## Find the local source

```sh
MELEE=/home/joncrall/code/melee
if [ -d "$MELEE/src/melee/ft/kinds/ftCommon" ]; then
    git -C "$MELEE" rev-parse HEAD
    ls "$MELEE/src/melee/ft/kinds/ftCommon"
fi
```

Paths in the next sections are relative to `src/melee/ft/` in that checkout.
`C/` means `kinds/ftCommon/`. Use the specific files for the selected
behavior. Follow callers and command data when available. Do not assume a
symbol with an unknown name has a particular effect. The reference checkout
is optional; its absence must not prevent an Ambition build or packet.

## Source observations and questions for Ambition

These observations come from reading the named functions and table entries
in the supplied archive. They are not claims that Ambition lacks the same
mechanics. Verify the effective behavior in the current build.

| Melee source and symbol | Observed distinction | Question for Ambition |
| --- | --- | --- |
| `ftmotionstates.c`, entries `ftCo_MS_Dash`, `ftCo_MS_KneeBend`, `ftCo_MS_AttackAirN` | The common motion states have separate animation, input interruption (IASA), physics and collision callbacks. | Can action permission, execution time, motion, collision and pose each use their correct owner? Does the pose end control too early or too late? Use ACT1/ACT2 and CLIP1–CLIP3. Do not copy the motion-state architecture. |
| `C/ftCo_Dash.c`, `ftCo_Dash_CheckInput`, `ftCo_Dash_Enter`, `ftCo_Dash_IASA` | Dash admission uses stick direction and timing; entry accounts for ground velocity; permitted actions depend on the dash phase. | Are starts, reversals and attacks out of movement responsive without losing the intended momentum and commitment? Compare actual trajectories and the next accepted action. |
| `C/ftCo_Dash.c`, `C/ftCo_Run.c`, `C/ftCo_AttackS4.c`, `C/ftCo_AttackHi4.c`, `C/ftCo_AttackLw4.c` | A dash attack has its own input and transition tests. The three smashes check stick direction and age or the C-stick. | Support the running attack on an ordinary press. Keep a dedicated smash press and keep the direction and strength through the buffer. |
| `C/ftCo_Run.c`, `ftCo_Run_Phys` | The run calculates a speed target and reduces drive acceleration as speed approaches it. It also supplies ground friction to the shared solver. | Use the resolved stick to set a speed target. Use ground traction when the body slows. Keep hardware dead zones in the input layer. |
| `C/ftCo_RunBrake.c`, `ftCo_RunBrake_Phys`; `C/ftCo_TurnRun.c`, `ftCo_TurnRun_Phys` | Letting go enters a brake. A run reversal has its own physics and drive out of the turn. | Measure release and reversal separately. In Ambition both can use ground traction to stop the previous movement, then use the run acceleration for the new direction. |
| `C/ftCo_KneeBend.c`, `ftCo_KneeBend_Anim`, `ftCo_KneeBend_Check_ShortHop`, `ftCo_KneeBend_IASA` | Jump startup, detection of a released jump input and actions permitted during startup are distinct. | Can the player select a short or full jump and the desired aerial without accidental input loss? Test the modern control scheme rather than copy the input conditions. |
| `C/ftCo_Run.c`, `ftCo_Run_IASA` | Each check can take the transition. The dash attack returns after it takes the run state. Jump squat admits an explicit up smash. | Let the CPU emit one stance change per plan. Keep authored transitions that combine jump and attack under the input rules. |
| `C/ftCo_AttackAir.c`, `ftCo_AttackAir_EnterFromMsid`, `ftCo_AttackAir_Anim`, `DO_IASA`, `ftCo_AttackAir_Coll`; `C/ftCo_LandingAir.c`, `ftCo_LandingAir_EnterWithLag` | Aerial entry clears the interruption flag. The input callback checks permission separately from animation completion. Floor contact selects ordinary landing or an attack-specific landing interval from command state and fighter attributes. | Is a landing an intended commitment or an accidental extra lock? Does the same aerial have useful early and late landing cases? Test the first accepted follow-up on hit, shield and miss. Do not require the older game's manual lag reduction. |
| `C/ftCo_Damage.c`, `ftCo_Damage_CalcAngle`, `ftCo_Damage_CalcKnockback`, `ftCo_Damage_OnEveryHitlag`, `ftCo_8008E5A4`, `ftCo_Damage_OnExitHitlag` | Ground and air affect launch angle; posture, charge, scale and armor can affect knockback. Input during hitlag can move the victim; the exit callback adjusts position and launch direction. | Can attackers plan follow-ups while defenders have useful influence? Check the order of accepted reception, hitlag, launch, stun, floor contact and return of control. Test in local gravity, not global up/down. |
| `C/ftCo_Guard.c`, `ftCo_Guard_IASA`, `ftCo_Guard_Phys` | Guard has distinct input transitions (including catch) and physical/collision work. | Is there useful shield pressure, an escape or grab, and a real punish? Compare action availability and actual contact rather than shield animation lengths. |
| `C/ftCo_FallSpecial.c`, `ftCo_FallSpecial_Phys`, `ftCo_FallSpecial_Coll`, `ftCo_80096D28` | A special fall can permit drift and still lead to a separate landing commitment. | Fia can steer after Kickstart. The move spends her recovery charge and can leave her helpless until landing. Account for available actions when comparing movement that ends near the opponent. |

## Attack coverage and motion-following geometry

In the same checked revision, `ftaction.c` (`create_hitbox` command handling,
near the `HitCapsule` setup) selects a joint using a bone index, sets the
hitbox's size and local offset, and independently sets damage, launch and
target flags. `ftcoll.c::ftColl_8007AD18` transforms the attached offset by
the joint and stores the preceding position on subsequent updates;
`ftColl_8007AE80` visits the fighter's hit capsules. This supports studying
motion-following gameplay shapes with sizes that can differ from the limb
contour. `src/melee/lb/lbcollision.c::lbColl_80007ECC` passes the previous and
current hit positions and the two hurt capsule endpoints to `lbColl_80006E58`.
The shield path uses the same calculation with a fixed point for both shield
endpoints. These paths test the movement between hit positions. The archive
lacks the original character hitbox commands for a numerical comparison of
coverage or timing.

For the [FQ1 coverage and spacing slice](../planning/demos/smash-combat-quality.md#41-attack-coverage-and-engagement-spacing-fq1-priority),
compare how the chosen action's contact region is represented, moves,
changes over time and interacts with the target. In Ambition, inspect both
`MoveStrikeBody::hitbox` and `authored_coverage_of`: sprite samples are
resolved at active-window entry, with authorable segmented windows and
explicit native shapes. The rollout uses the bounds active at its sample
time. Evaluate how a rotating limb moves during one active window.
Improve the shared owners
with real contact probes and retain useful counterplay. A convincing
Melee-inspired attack need not copy its radius, bone layout, frame counts,
art or underlying implementation.

## Other source entry points for selected work

These are navigation candidates, not completed audits. Read their behavior
when the corresponding fighter or scenario needs it.

| Topic | Files or directories |
| --- | --- |
| Ground movement and ordinary attacks | `C/ftCo_Run.c`, `C/ftCo_Turn.c`, `C/ftCo_Jump.c`, `C/ftCo_Attack1.c`, `C/ftCo_AttackS3.c`, `C/ftCo_AttackHi3.c`, `C/ftCo_AttackLw3.c`, `ftcmdscript.c` |
| Attack geometry and motion | `ftaction.c`, `ftcmdscript.c`, `ftcoll.c`; inspect collision consumers of hit capsule positions and command timing. |
| Hit resolution, tech and getup | `ftcoll.c`, `C/ftCo_Damage.c`, `C/ftCo_DamageFall.c`, `C/ftCo_Passive*.c`, `C/ftCo_Down*.c` |
| Defense, capture and throw | `C/ftCo_Guard.c`, `C/ftCo_Escape.c`, `C/ftCo_EscapeAir.c`, `C/ftCo_Catch*.c`, `C/ftCo_Throw.c` |
| Offstage, ledge and recovery | `C/ftCo_FallSpecial.c`, `C/ftCo_Cliff*.c`, `kinds/ftFox/ftfoxspecialhi.c` |
| Fighter-specific special behavior | `kinds/ftMars/ftmarsspecial*.c`, `kinds/ftLink/`, `kinds/ftSamus/ftsamusspecial*.c` |
| Mary-O: close Mario reference | `kinds/ftMario/` and the common fighter states; compare Mario's modern control and movement too. Study action purpose and motion without copying art or source. |
| CPU actions | `ftcpuattack.c`; keep the Ambition brain and native input road as the implementation owners |

### Mario's fireball and cape

In the local Melee checkout, `kinds/ftMario/ftmariospecialn.c` releases a
separate fireball when the animation script sets its release flag. The
thrower's action continues after release. The ground and air transitions
carry the animation time. Mary-O now uses a timed release and a bouncing
spark in her fighter kit.

`kinds/ftMario/ftmariospecials.c` uses a separate animation flag to open and
close a cape reflection volume. Its air action limits how often the cape
can change the vertical motion. Mary-O's Cape Spin now has a timed
reflection volume in front of her. The air boost remains a separate
motion question.

## How to compare with a modern target

Use Melee as evidence of a successful mechanical design, not as an exact
specification. Use the checked [Ultimate fighter reference](smash-ultimate-fighter-reference.md)
and the existing `fighter_motion` tool for quantitative movement comparisons.
Select a relevant archetype. Compare acceleration, stopping, jump height
and time, air control, landing and the time to the next useful action in
normalized stage units and seconds. Compare actual trajectories, not only
attribute values. Use the effective Smash rules and Ambition's actual time
and spatial units. Do not assume that a Melee animation frame is an
Ambition simulation tick. If the data needed for a numerical comparison is
missing, record the mechanical comparison without inventing a value.

For combat, use an equivalent input and situation where possible: a dash
into a poke, a short hop into an aerial, an early or late landing, a shield
into a grab, a hit into a follow-up with a defender response, or a recovery
that reaches support. It is more useful to explain a successful or failed
exchange than to match a single frame count. Use a measured or source-checked
reference when claiming what another game does; do not imply that Melee was
run merely because its source was read.

Record a short disposition in the relevant existing review or commit:
reference revision and symbol, the desired gameplay property, the actual
Ambition result, adopt/adapt/retain/defer and why, and a before/after
scenario if code or data changed. Prefer the modern control solution when
it preserves the useful choice or commitment and removes an unnecessary
input burden. Keep intended differences for portals, arbitrary gravity,
time effects, AI and environmental creatures. Do not implement a feature
solely because another game has it.

**What this review changes:** the first fighter quality packet now includes
a focused source comparison as part of its baseline and implementation.
Subsequent mechanical changes use the same method. The review supports
Ambition's existing separation of action permission, time, motion and pose;
it does not establish that a new engine abstraction is necessary. The
remaining question is whether the effective combinations produce good real
fights. The fighter campaign owns that proof. Do not start a separate Melee
parity project.
