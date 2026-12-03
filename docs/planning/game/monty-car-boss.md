# A NEW CAR — Monty Carlo prize encounter

## Maintainer direction (2026-11-29)

Win the Monty Hall game, enter the room, and the boss name card reads exactly
**A NEW CAR**. Then fight the car. The punchline is the juxtaposition of the
ordinary game-show prize and Ambition's boss presentation, not a monster
transformation. Keep the showroom car ordinary-looking. After the reveal, its headlights become
expressive eyes, the grille becomes its mouth, and its suspension conveys effort.
Do not explain the joke in Monty's dialogue or add a subtitle to the name card.

## Artwork delivered

`math_show_car` replaces the former flattened car in `math_show_prizes.py`.
The original prize actor (`npc_math_car`) remains registered and peaceful.
The new renderer shares chassis, four wheels, cockpit, lamps and gift ribbon
with `math_car` (parked prop). `math_car_plain` omits the detachable bow and
ribbon; register it as a prop, not as an enemy. Both parked props use the same
projected geometry as the actor. The boss should use this same sprite target, with a distinct role and animation
selection; the parked prop and peaceful NPC must retain neutral eyes/lamps.
The existing 420 x 208 frame and authored body box are retained as the initial
registration contract; inspect bumper and tire collision in the game before
finalizing boss combat dimensions.

| Row | Frames | Interval | Intended use |
| --- | ---: | ---: | --- |
| idle | 12 | 110 ms | unthreatening showroom car |
| walk | 12 | 55 ms | rolling |
| turnaround | 13 | 40 ms | facing reversal, no teleporting wheels |
| notice | 8 | 80 ms | lights wake into eyes; engine starts |
| boss_idle | 12 | 110 ms | alive, breathing through suspension |
| boss_turnaround | 13 | 40 ms | expressive front-arc turn |
| windup | 18 | 50 ms | two throttle blips, then sustained high rev; rear wheels spin against stationary front wheels |
| attack_side | 12 | 50 ms | 600 ms committed ram, nose rises then dips |
| recover | 16 | 50 ms | 800 ms deceleration/settle; wide eyes and open grille |
| brake | 12 | 50 ms | separate 600 ms stop |
| hit | 6 | 45 ms | suspension recoil |
| donut | 24 | 55 ms | 1.32 s per full sampled revolution, with steered front wheels and tire smoke |
| death | 16 | 85 ms | 1.36 s collapse, flat tires, hood opens |
| death_idle | 12 | 110 ms | persistent wreck and steam |

The idle, turn, windup, ram, recover, brake, hit and donut boss rows each
have `_damaged` and `_critical` variants with identical frame counts and
intervals. The encounter must select the condition suffix as a persistent
function of health, rather than briefly playing a damaged hit row and then
returning to undamaged artwork. Start with no suffix; use `_damaged` after
crossing two thirds HP and `_critical` after crossing one third HP (provisional
thresholds). The first damage stage sheds the gift bow and adds scuffs, a dent
and cracked headlamp; the critical stage adds a larger dent, windshield cracks,
a partially open hood and steam. Tires remain functional until the death pose.
The `death` row assumes critical condition and advances to a permanent wreck.
Do not use `idle`, `walk`, or `turnaround` for an awake boss: those remain the
ordinary prize's neutral rows.

Opposite-facing rows are explicitly authored. Motion of the actor across the
arena is engine-owned. A sprite animation does not create a damaging hitbox.

## Proposed encounter (not yet integrated)

Use one durable encounter ID `math_hotel_new_car` and a boss behavior ID
`math_new_car`. Set the encounter name to `A NEW CAR`, with no subtitle; the
existing `show_boss_name_card` uppercases the encounter name already. Reuse
`npc_math_car` as the character if the boss catalog accepts that composition;
if a distinct role row is required, give it the same manifest and keep the
peaceful car unchanged. Do not register a second copy of the art.

Existing sources: `math.yarn` (`hotel_monty_carlo__deal` and `__reveal`),
`math_town/make_specs.py` (`hotel_ballroom`, `hotel_closet`),
`game/ambition_app/tests/dev_checks/hylberts_hotel.rs`. The dialogue currently exposes the
actual car on both wins and losses and opens the money case only on a win.
A 480-wide closet is cramped for a 200-wide car, so expand the winning space
or use one separate arena reachable only from the winning closet. Prefer a
single arena so all three winning doors resolve to the same boss progress key.

`NpcSpawn.present_when` is supported; `convert_boss_spawn` does not consume
that field. Do not place an unconditional boss in each closet or assume
`present_when` will gate it. One viable content-only topology is a physically
sealed inner arena doorway in each closet, opened by a per-door claim flag.
The reveal sets exactly one `monty_claim_car_N` on a win and none on a loss;
reset all three at the next deal. Verify loading-zone activation cannot bypass
the gate. Decide whether a pending claim survives a new round; do not silently
spawn or erase a live encounter. Leave the existing cash prize behavior alone
until the maintainer chooses otherwise. The reward and repeat-fight policy are
open (initial recommendation: single durable clear with an optional later
practice match). A losing player may still look at the ordinary prize but
cannot wake the boss.

## Fight proposal: dodge and punish

The car must communicate what it is doing using the face, engine, wheels and
suspension; it must not require monster limbs or a supernatural transformation.
The initial title card still reveals an ordinary prize.

### Attack and recovery contract

* **Wake:** complete the name card first. In `notice`, the headlights wake into
  expressive optics; the engine starts. The boss then uses `boss_idle`.
* **Charge:** `windup` is a 900 ms commitment warning: two throttle blips, then
  sustained high rev, rear-tire spin with stationary front wheels, body squat,
  focused eyes and a clenched grille. Coordinate sound pitch and volume to those
  throttle blips. Lock direction before the warning ends, then accelerate into
  the `attack_side` ram. The front bumper is the damaging region, not the smoke.
  The 600 ms art is an initial timing, not a license to teleport across the arena.
* **Punish:** brake into `recover` (800 ms initial window), with suspension
  rebound, wide worried eyes and open grille. Do not immediately cancel the
  vulnerable period into another hitbox or home toward the player. A missed ram
  should reliably give the player time to approach and land a counterattack.
  Prefer immunity only during committed active moves if needed; never make the
  recovery invulnerable. A wall stop must preserve the punish opportunity.
* **Donuts:** add a later attack that warns with a rev and steering commitment,
  sweeps a small controlled circular path, then brakes into a longer vulnerable
  recovery. The 24-sample `donut` row rotates through all 360 degrees; sample its
  yaw from actual motion/steering phase rather than playing a visual spin while
  the collision moves on an unrelated path. Make the swept hazard and safe
  space clear; tire smoke is cosmetic. In a side-on arena, represent the orbit
  as a bounded lateral movement with a coordinated yaw sequence or use an arena
  layer that genuinely supports that maneuver. Do not claim 2D physics has a
  literal circular ground-plane path if it does not. No damage during the
  announcement or the post-spin recovery. Bound repetition to one or two turns.

### Escalation and readable condition (provisional)

| Condition | Visual | Behavior |
| --- | --- | --- |
| Intact (> 2/3 HP) | Bow, clean body, confident face | Single committed ram, ample recovery |
| Damaged (1/3–2/3 HP) | Bow gone, scuffs, cracked lens, frustrated eyes | Introduce donuts and occasional second announced ram |
| Critical (<= 1/3 HP) | Dented panels, cracked windshield, rattling hood, steam, strained face | More urgent revs and mixed patterns; preserve or lengthen the recovery after the longest sequence |
| Defeated | Deflated tires, open hood, dark lamps | Persistent wreck, no active damage |

Use the same health threshold state across all actions and both facings. A
phase threshold crossed by a punish hit must not erase the remaining punish
window. Keep the charging pattern dodgeable at the intended challenge baseline;
choose timings by playtesting, not merely by reducing every warning as HP falls.
The damaged stages are authored as persistent condition rows, not yet wired to
health selection or a boss conductor. Wheel rotation and engine audio should
follow actual simulated movement/RPM where possible; current art samples these.

The existing boss movement vocabulary (AnchorSway, AirSwoop, StationaryGiant)
contains no committed ground-ram model. Check whether a content-owned
conductor can express the ram with the current movement and strike APIs. If
not, add a reusable grounded charge action rather than make a per-car engine
exception or present an anchor sway as a real charge. The boss profile,
encounter, sheet-row aliases and pack registration, audio cues, map generation
and actual damage need implementation and gameplay validation.

## Acceptance

- Existing Monty Hall odds, goat reveals, ordinary car, and statistics still
  work. Neither a loss nor the host's preliminary goat reveal starts the boss.
- A win through each of the three doors reaches the same encounter; the title
  is exactly `A NEW CAR`, after arrival, not before. Reentry respects the
  encounter's persistent clear policy. No duplicate actors or reward grants.
- Damage begins only in active ram windows and follows the bumper, including
  under frame-step and during a collision with the arena wall.
- Recovery offers a readable punish window; charge never homes after commit.
- Verify both orientations, turn transition, grounded wheel contact, collision
  box, proper part rendering, corpse persistence, and room-exit behavior.
- Showroom and ordinary NPC remain non-anthropomorphic. The boss keeps eyes,
  mouth and current damage condition through every action; no reset of scratches,
  hood damage or expression after a hit, turn or donut.
- Rear wheels visibly spin during burnout, front wheels stay put, and rev
  audio increases with the warning. A donut has a correct rear view, synchronized
  collision/heading, a defined safe area, no unavoidable homing, and a punish
  window after braking. Test phase changes while vulnerable and after wall stops.
