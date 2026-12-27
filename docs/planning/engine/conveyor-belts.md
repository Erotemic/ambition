# Conveyor belts that move you

**Status:** built, and `evil_springtime_works` is made again. Left: ride its three belts.

**Owner:** [kinematic world objects](kinematic-world-objects.md).

## The rule

**A belt that is seen to move moves you, at the speed that is seen. A belt that does not move you is still.**

## How a belt is made

- `Block::drag` (px/s, along the world's axes) is what a belt does to what stands on it. `Block::velocity` stays the move of the
  block itself. A walk, a jump, a crawler and a loose item all take the drag. The Sanic movement does not read it; no act has a belt.
- In a map, the Float field `belt_speed` on a `Solid` or a `OneWayPlatform`, positive to the right. A surface with this field
  stays an entity (`entity_to_intgrid_value`): a cell has no speed.
- Set it to the speed that the picture draws. `springtime_belt` goes 56 px in 8 frames of 70 ms, which is 100 px/s.

## Left

1. **Make `evil_springtime_works` again** when no other agent writes `evil.ldtk`: `springtime/make_specs.py --apply
   --rooms=evil_springtime_works`. The generator already gives the three belts `belt_speed: 100` and adds the field to the map. The sheet
   is published. Until then those three belts move in the picture and do not carry.
2. Stand on each of the three and ride to its end. The slats must stay under the same foot.

## The other belts, read on 2026-12-26

| Room | Why it needs nothing |
|---|---|
| `business_slop_works` (`business_slop_belt`) | It moves, and has no top to stand on |
| `business_records_processing`, `orbital_station_gate_dock` | The belt is a still picture |
| `authority_concourse` | The belt is still, and so are the cases on it |
| `frontier_clinker_yard` | Stopped on purpose |
