# Sanic, the momentum demo

**State:** built: three acts in a cycle. No queue selects new features here.
Crates: `game/ambition_demo_sanic` (content) and `game/ambition_demo_sanic_app` (standalone shell). If the game gets
multiplayer, it is one level with a finish gate for all players
([ADR 0036](../../adr/0036-synchronization-is-an-optional-game-capability.md)).

## Purpose

Prove that a second movement identity can coexist with classic AABB platforming
in one engine, selected per body by authored data. Prove that a new provider
gets input, simulation, presentation, camera, audio and hosted lifecycle without
editing engine internals.

Engine capabilities it stresses: the surface-momentum kernel (chains, attached
loops, filled ground, route junctions, `GravityZone` ceilings); `MotionModel`
selection per body; frame-aware input through the standard `ControlFrame` road;
world IR and LDtk conversion for chains, loops, ramps, boosters and routes;
`Departure` (a level asks to leave, the engine resolves `next_room`); the shared
economy and contact/combat pass for rings and badniks; `SimView` for HUD and
agent observation; provider-owned character, action, sprite, audio and world
catalogs.

## Ownership

`ambition_demo_sanic` owns its worlds, mode-scoped rules, ball-dash technique,
ring and drop policy, boosters and springs, enemy rows, act completion, result
sequence and HUD. These stay content even when they expose a reusable engine
gap.

## Rules

- ⛔ Jon: *"the sanic level should not offer super form. at all. There is a key for it."* Do not add a super-form monitor.
  The Utility action is the only way in.
- Each act's script (`tools/author_*_ldtk.py`) writes its map, and its docstring is the map of the course.
- A hit with rings costs the rings (`BodyHitResolution::WalletShielded`) and scatters them. A hit with none is fatal.
- A badnik kind is a row in `assets/data/character_catalog.ron` and an entry of `BADNIKS` in
  `tools/author_highway_ldtk.py`.
- The acts state `foreground_treatment: none`: nothing is drawn in front of the course.
- After the goal the course takes the controls, so he cannot coast off the level.
- The demo app has no `ambition_app` dependency and no input system of its own.

Authoring rules learned on this demo:

- A `ReboundPad` mostly along a riding body's surface only adds speed. A
  launcher must be a spring.
- `area create` lowers `Solid`/`OneWayPlatform` into the IntGrid and drops their
  names. Add a block that a rule finds by name (a monitor, a breakable wall)
  afterwards with `entity add`.

## Open acceptance

- **Sanic does not turn in a jump.** The human producer gives no facing in the air
  (`crates/ambition_characters/src/brain/player.rs`), and `step_surface_momentum` in
  `crates/ambition_platformer2d_core/src/movement/kernel.rs` turns only on a given facing. The axis-swept model already
  falls back to the stick when `holds_facing_in_air` is false (`movement/abilities.rs`). Give the momentum model the same
  rule. Smash sets `holds_facing_in_air: true` and must keep its facing in the air. A neutral stick changes nothing.
  Check it with `standard_input_path.rs`.
- Rings are collected on an overlap (`collect_ecs_pickups`), so a fast body can pass through one. `cast::aabb_path_contacts`
  is the correct road.

Only if Jon asks: a test that the high route of act 1 is faster, the ring's `collect` row, a super form that wears off,
and rewards at 50 and 100 rings.

## How to run

```bash
./run_game.sh sanic                          # windowed standalone shell
./run_game.sh sanic --headless -- --ticks 600
cargo test -p ambition_demo_sanic -p ambition_demo_sanic_app
cargo run -p ambition_demo_sanic_app --features visible --bin capture_sanic \
    -- OUT.png [WIDTHxHEIGHT] [--warmup N] [--walk N] [--act N] [--no-ui]
```

`--act N` on `sanic_demo` and `capture_sanic` starts at that act.
