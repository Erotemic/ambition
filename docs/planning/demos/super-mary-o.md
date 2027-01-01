# Super Mary-O, the classic platformer demo

**State:** built: worlds 1 and 2 (1-1 to 1-4, 2-1 to 2-4) and a secret warp room. It runs standalone, in Ambition and on
the web ([recipe](../../recipes/web-build.md#standalone-mary-o)). The levels after 1-2 are not played by a person yet.
Crates: `game/ambition_demo_mary_o` (content) and `game/ambition_demo_mary_o_app` (standalone shell). If the game gets
multiplayer, it is one level with a finish gate for all players
([ADR 0036](../../adr/0036-synchronization-is-an-optional-game-capability.md)).

## Purpose

Prove that the conventional axis-swept AABB platformer is a simple customer of
the same engine that supports momentum and relativistic mechanics. Classic
behavior is authored through engine seams, not through a privileged "normal
game" path.

Engine capabilities it stresses: the `AxisSwept` motion model and its authored
tuning; item and equipment pickups (equip on touch, forms, armor rows); posed
body geometry (`BodySource::SpriteAuthored`, `posed_body_geometry`); durable
block-contact identity (breakable bricks, ?-blocks); room transitions
(`ambition_platformer2d_runtime::room_transition`) and `transit_body` warps
(ADR 0024); forward-only camera policy; the provider-declared HUD seam; the
shared economy; LDtk authoring of levels, loading zones and pipes.

The home game's tall form is `mary_o_tall_classic`, with the
`mary_o_v2_tall_classic` sheet. It uses the platformer pose set: running uses
walk frames and falling uses the jump frame. Other games keep `mary_o_tall`
and its fighter clips. Both forms use the shared body and animation paths.

## Standing rules

- ⛔ Zero `coyote_time` and zero `jump_buffer` are deliberate (Jon). The classic
  games grant no ledge forgiveness and no pre-landing buffer. Do not "fix" them.
- ⛔ Lives go negative and play continues forever (Jon: *"for now, let's allow
  lives to go negative ... so no game over screen yet"*). There is no run
  restart.
- Charge a life from `ActorDiedMessage`, the engine's attempt-lost fact. Do not
  use `BodyLifetime.resets`: a room replay also bumps it.
- A reset restores engine-owned state only. Body size and facing come from their
  authority (`ResetFacing::{Keep, Toward}`), not from defaults.
- A `WorldItemArt` id that names a missing texture fails silently: the item is
  collectible and never drawn. Every item art id needs a generator target.
- The level end is "flagpole grab → slide → walk-off → score tally". The camera is a "one-way forward scroll + no-backtrack
  clamp", an authored `CameraScrollPolicy`.
- Only living walkers that opt in share solid walking contact. Do not bring back a walking-contact rule for the whole
  room.
- Keep loading and body feedback in the engine, so that each host has them.

## Levels

- Each level has a script, `game/ambition_demo_mary_o/tools/author_mary_o_*_ldtk.py`. `mary_o_level.py` is their tile
  language. `--check` and `--apply` look for a way from the start to the goal by safe jumps (`way_through`).
- 1-1 is edited by hand, and it stays as it is (Jon, 2026-10-11).
- Do not grow the levels that code builds. A missing authoring concept goes into LDtk and its tools.
- A moving platform names its art in `visual`. A lift that goes in a line is `one_way`, so that rock does not crush its
  rider.
- A new level gets a pipe in `LEVELS` of `author_mary_o_warp_ldtk.py`. The way into the warp room is over the view of 1-1.
- No loading zone of Mary-O has a picture.

## The castle and the void

Jon, 2026-10-11 and 2026-10-12. The void took the castle, and Mary-O fights it with the powers of a magical girl.

- The castle has no pole. A switch is past the bridge. She takes it, the planks break one by one, the lava takes the
  boss, the gate opens, and the robot says a line (`castle_end::CastleBeat`).
- The pits and the bars of fire are red, so the field of a void thing has a colour to take.
- A void thing has a field about it: the picture loses its colour near it (`VoidAura`, `void_field.rs`). A quasar or the
  cosmic form is a ward against it (`VoidWard`).
- A black thing with a white edge is an enemy. Do not draw the void in the air where the play is.
- The boss of 1-4 is the Void Lizard. "Void lizard is a working title." Jon wants no fire lizard and no name near to
  that of the other game's boss. It must evoke the void: white highlights, very desaturated.
- A device with no budget for shaders draws no glow and no field.

## Eternal Cosmic Mary-O

Jon, 2026-10-11: her ultimate form, and a tool to move through a level in a test. The Utility control puts her in it and
takes her out.

- She is not hurt, she harms what she touches, and she can jump in the air again and again. The form is off her ladder of
  forms. She comes back to the form that her equipment gives.
- Three layers of light: a glow under her, a barrier on the border of her hair and figure, and the quasar overlay only
  while she holds a quasar.
- A hit stops the world for 0.02 s at most in the form.
- Not decided: what gives her the form in the game.

## Ownership

`ambition_demo_mary_o` owns its levels, rules, lives, score, coins, timer,
equipment rows, enemy and content rows, shell prop, flag sequence, HUD, title
and results. The run (clock, lives, score, card) is the mode owner's
`MaryOLevelState`. The end of a level is its live room's (O5, 2026-12-11):
each live room root carries its own `FlagSequence`, with the seat that took
its goal and its own tally dwell, so two live castles end apart and a second
player cannot take over another's ending. The trip out is the room's too:
each root's own engine `Departure` moves its taker's body from that room.
Warp pipes still ask the mode owner's departure for the primary player. A need found while authoring becomes engine work only when it is a
reusable missing seam.

## Open acceptance

- **The beacon of 1-1** (Q46, [maintainer decisions](../maintainer-decisions.md)). The level does not show the player how
  to get the beacon. 1-1 has three `Power` blocks, and the third (x 1920) is over a pit. Add a fourth one that a
  player can reach over solid ground, and keep the one over the pit. The engine does not compensate. The world is
  `game/ambition_map_assets/ambition_demo_mary_o/worlds/mary_o.ldtk`. Then write the fire arm of
  `weaker_form_refusal.rs`, from the ground. Only one entity changes in the map.
- No enemy, coconut or orb has a sound of its own.
- 1-2 is hard for a first world. Jon: "We can always make that a world 2-2 or something later and swap in an easier 1-2."
- A level has no checkpoint. Jon did not ask for one.

## How to run

```bash
./run_game.sh mary-o                         # windowed standalone shell
./run_game.sh mary-o --headless -- --ticks 600
cargo test -p ambition_demo_mary_o -p ambition_demo_mary_o_app
cargo run -p ambition_demo_mary_o_app --features capture --bin capture_mary_o \
    -- OUT.png [WIDTHxHEIGHT] [--room ID] [--warmup N] [--walk N] [--at X,Y] [--no-ui]
```
