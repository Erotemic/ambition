# A NEW CAR — Monty Carlo prize encounter

## Maintainer direction (2026-11-29)

Win the Monty Hall game, enter the room, and the boss name card reads exactly
**A NEW CAR**. Then fight the car. The punchline is the juxtaposition of the
ordinary game-show prize and Ambition's boss presentation, not a monster
transformation. Keep the car ordinary-looking and do not explain the joke in
Monty's dialogue or add a subtitle to the name card.

## Artwork delivered

`math_show_car` replaces the former flattened car in `math_show_prizes.py`.
The original prize actor (`npc_math_car`) remains registered and peaceful.
The new renderer shares chassis, four wheels, cockpit, lamps and gift ribbon
with `math_car` (parked prop). `math_car_plain` omits the detachable bow and
ribbon; register it as a prop, not as an enemy. Both parked props use the same
projected geometry as the actor. The boss should use this same sprite target.
The existing 420 x 208 frame and authored body box are retained as the initial
registration contract; inspect bumper and tire collision in the game before
finalizing boss combat dimensions.

| Row | Frames | Interval | Intended use |
| --- | ---: | ---: | --- |
| idle | 12 | 110 ms | unthreatening showroom car |
| walk | 12 | 55 ms | rolling |
| turnaround | 13 | 40 ms | facing reversal, no teleporting wheels |
| notice | 8 | 80 ms | lights/engine start |
| windup | 18 | 50 ms | 900 ms burnout and squat |
| attack_side | 12 | 50 ms | 600 ms committed ram, nose rises then dips |
| recover | 16 | 50 ms | 800 ms deceleration/settle |
| brake | 12 | 50 ms | separate 600 ms stop |
| hit | 6 | 45 ms | suspension recoil |
| death | 16 | 85 ms | 1.36 s collapse, flat tires, hood opens |
| death_idle | 12 | 110 ms | persistent wreck and steam |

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
`game/ambition_app/tests/hylberts_hotel.rs`. The dialogue currently exposes the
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

## Fight proposal

* The intact red convertible sits parked in the arena, with its gift bow.
  Entry wakes the boss and shows the title. Then the headlights turn on,
  engine revs, and rear tires spin. No hostile eyes, teeth, or monster limbs.
* 900 ms committed burnout/telegraph (`windup`); front bumper is the attack
  origin. Lock the travel direction before accelerating. 600 ms ram
  (`attack_side`) with a swept bumper strike, then 800 ms recovery (`recover`).
  Let the player jump over or otherwise evade the charge and punish the stop.
* After wall approach, brake, turn, and perform another announced charge.
  Use existing collision and motion semantics; never teleport through a wall
  or reverse toward the player halfway through a committed ram. Escalate with
  a second charge rather than invent a separate magic attack. Tire smoke is
  cosmetic, not a hidden hitbox. Initial tuning is open.
* Grounded, no magic flying or jump unless later requested. The car is a
  vehicle, so acceleration, stopping distance and wheel rotation should be
  coordinated with the simulated movement. Current art uses looping sampled
  rotation; tie the spin to distance when a vehicle motion channel exists.
* On defeat, it rolls to rest, tires deflate, bonnet opens, lights turn off;
  leave an intact wreck. Do not fade or explode automatically.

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
