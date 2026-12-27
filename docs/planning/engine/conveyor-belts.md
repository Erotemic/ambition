# Conveyor belts that move you

**Status:** open. Not started. (Jon, 2026-12-26: the belts in Springtime do not move you. "We need real conveyor belts.")

**Method:** read from the source on 2026-12-26. Nothing was built.

**Owner:** [kinematic world objects](kinematic-world-objects.md).

## Cause

There is no belt in the engine. The three belts of the Flower Works (`evil_springtime_works`) are a moving picture
(`springtime_belt`) over an ordinary one-way ledge that draws nothing (`covered("belt_n", ...)` in the generator). Confidence: 99%.

The other shipped belts are pictures too:

| Room | Picture | Place |
|---|---|---|
| `evil_springtime_works` | `springtime_belt`, three | x 612, 1132, 1752; top y 448 |
| `business_records_processing` | `business_records_conveyor` | 170, 926; 1001 x 34 |
| `business_slop_works` | `business_slop_belt` | 1930, 1012; 480 x 96 |
| `authority_concourse` | `authority_baggage_conveyor` | 300, 984; 820 x 40, with cases that are separate props |
| `orbital_station_gate_dock` | `orbital_conveyor` | 640, 912; 480 x 48 |
| `frontier_clinker_yard` | `infra_belt_steel_off` | stopped on purpose; leave it |

## The rule

**A belt that is seen to move moves you, at the speed that is seen. A belt that does not move you is still.**

## The mechanic

`Block::velocity` is the move of a solid **and** its drag on a rider. A belt has drag and no move. If a belt used `velocity`, the
sweeps would treat its box as a moving solid, and a ledge hang would slide. So the drag is a second fact.

### 1. The engine

1. `Block` (`crates/ambition_platformer2d_core/src/world.rs`) gets `#[serde(default)] pub drag: Vec2`: **px/s**, along the world's axes, zero
   for all but a belt. It is not per tick, because a room's blocks are made before a tick has a length. Correct the comment on
   `velocity`, which describes the split as if it existed.
2. Add `World::drag_of(&self, source: &ContactSource) -> Vec2`: the drag of the block with that `GeoId`, else zero. Do not add a
   field to `Contact` or `ContactSource`: more than twenty places make one.
3. **The carry,** `movement/integration.rs`, "The admitted support supplies platform motion": add `world.drag_of(&support.source) * dt` to
   `surface_step`. `dt` is already the part of the tick that this step covers. The existing code then removes the part along gravity
   and sweeps the rest, so a wall stops the rider.
4. **What a jump keeps,** `movement/support_frame.rs`: `surface_run` adds the drag along `frame.side()`. It is already px/s there, so do
   not divide it by the tick. A body that jumps from a belt keeps the belt's speed, as it does from a train, in a game with
   `keeps_support_motion`.
5. **The two rules for still ground** skip a block with `velocity != 0`: `movement/grounded_path.rs` and `movement/paired_support.rs`. They must skip
   a belt too. Without this a rider on a belt beside a slope or a portal is not carried.
6. **A crawler** (`movement/adhesive_crawler.rs`, the still branch) adds the drag times the step's seconds.
7. Leave `moving_under`, `follow` and `goes_on_under` as they are. A body in the air over a belt is not held by it.
8. The Sanic movement (`surface_momentum`) reads `velocity` in its own places. No Sanic act has a belt. Leave it, and say so on
   the field.

A walk is already relative to the support, so no code is needed for a walk with or against the belt. Each body uses the
same movement, so enemies and residents ride too.

**Tests** (core, no art, down gravity unless stated):

| Test | Result |
|---|---|
| Stand on a belt of 100 for 60 ticks | the body is 100 px (within 1) along it and still on the ground |
| Walk against a belt of 100 at 250 | 150 px/s over the ground |
| Stand still at a wall at the end of a belt | it stops at the wall; no hit, no crush |
| Jump from a belt with `keeps_support_motion` | it keeps 100 px/s until it lands |
| Hang from the end of a belt | the hang does not move |
| Gravity up, body on the lower face | it moves the same world way |
| A room with a slope and a belt | it is carried (this is item 5) |
| Run 60 ticks, rewind 30, run again | the same position |

### 2. Authoring

1. `OneWayPlatform` and `Solid` get a Float field **`belt_speed`**: px/s, positive to the right. `crates/ambition_platformer2d_ldtk/src/surfaces.rs`
   reads it into the surface spec, and the block gets `drag = (belt_speed, 0)`. Refuse a value that is not finite, and refuse it on
   any other kind of entity.
2. Add the field's definition to `evil.ldtk` and to each map that uses it. A write of an undefined field is refused.
3. In the generator of Springtime, `covered(...)` for the three belts gets `belt_speed`.

### 3. Loose items

An item that lies on a belt must ride it. `crates/ambition_held_items/src/motion.rs` has its own support carry. Find where it takes the
support's velocity and add the drag there. Test: a dropped item goes 100 px in a second and falls from the end.

### 4. The picture agrees with the push

`flower_belt` in `springtime_props.py` (sprite renderer) draws two speeds. The slats go 28 px in each loop of 0.88 s (32 px/s) and the buds 56 px
(64 px/s). Both go right.

- Change the slats' `t * 28` to `t * 56`. The slats are 28 apart, so the loop still closes.
- Change `frame_ms` from 110 to 70. A loop is then 0.56 s, and the belt moves at **100 px/s**.
- Set `belt_speed: 100`. Tune by eye after that, but change both numbers together: `belt_speed = 56 / (8 * frame_ms / 1000)`.

Publish the sheet on a machine that has the art.

### 5. The other rooms

For each room in the table: find the walkable top under the picture, read the picture's speed as in part 4, and set `belt_speed`.
Where there is no walkable top, no push is needed. The cases in `authority_concourse` are separate props that do not move, so either
use still pictures of the belt there or make the cases part of the moving art. Do not push the player past still cases.

## Done when

The headless room run stands on each of the three belts of the Flower Works and is carried to its end, and a capture shows that the slats
stay under the same foot. Then delete the "Conveyor" row in the owner page and this page.
