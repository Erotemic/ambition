# Review the Gram Reaper fight

The Hotel fight is in `math_hotel_gram_reaper`. Scout enters from the
service landing. The treasury seal opens after the fight. The Hall of
Bosses has a practice copy at `hall_gram_reaper_arena`.

## Combat

- **The Reaper.** The Reaper closes the gap during breaks between attacks.
  He raises the scythe before Graph Cut and charges the crystals before Edge
  Volley. Graph Cut's hit shape is the drawn blade's, published with the
  sheet (`attack_side`'s hitbox): a stale sheet without it leaves the scythe
  harmless.
- **The basis.** His guard is the vectors from his gold core to the live
  crystals, measured where his core is drawn now: the sheet publishes the
  core of every frame (`points.core`), and the conductor reads it
  (`BossConduct::points`). It holds while the crystals and his core are not
  all on one line. Phase I raises three crystals, all breakable: one above
  his core's height and two below, laid out so that ANY two of them make a
  line that crosses his standing core height inside his roam (his glide
  range, within 85 px of the crystals), 90 px or more from both. Phase II
  raises five: two ANCHORED (one `gram_reaper_basis_anchor`, one
  `gram_reaper_basis_anchor_rise`) and three that break. The enrage raises six: a falling line of three anchored at its
  ends, and three crystals above it. Every crystal is within a jump of the
  floor. No three crystals are nearly on one line unless they are an
  authored line. `formation_fits` checks all of it for the hall at hand, and
  a smaller hall falls back to a narrower spread, then a smaller basis.
- **Anchored crystals.** They never break (health 9999; a blow only shows as
  a drop in it). A blow shoves one away from the player, and the conductor
  slides it there (`ambition.boss.place_summon`). The arrows on its setting
  show the ways it goes: level (blue, 44 px), up and down (violet, 30 px), or
  both (teal, `gram_reaper_basis_anchor_free`). Strike from below to raise,
  from above to lower. It stops at the hall's edges and short of another
  crystal. A short faint rail runs through each on its ways
  (`formation_axes`). With anchors, breaking down to one crystal is
  impossible: the way in is a line through them. Phase II's anchors start
  with a line too level to reach his core; raise the violet one and it tilts
  up into his reach, and the blue one moves the place where it crosses. The
  enrage's two go every way. The art of all four crystals is
  `_basis_crystal.py` in the sprite renderer.
- **Taught before the fight.** Three lenses in the wing use the same rule
  (`rhai/basis_lens.rhai`): see `docs/planning/game/hylberts-hotel.md`.
- **The basis, drawn.** Ghostly threads (the `ghost` line look, never
  lightning: lightning is the fight's attacks) run from his core to each
  live crystal: the basis vectors. A faint fan from his core fills the
  triangle of the two vectors that span the most area, the determinant; his
  guard aura thins with that area.
- **Rank deficiency.** When the live crystals (two or more) lie on one line
  he can reach (from his standing core height up 30 px of hover, inside his
  roam), that line emerges across the hall (`ghost_surge`: the same blue,
  roused, pulsing, growing out from its middle as it fades in, and fading
  when it goes). A line out of his reach is only a faint `ghost` line. His core crossing it (within 9 px) leaves the vectors dependent:
  the basis shatters and he opens. He crosses a line walking along it or
  rising out of a strike's recovery. Breaking all but one also opens him,
  at once, where no crystal is anchored.
- **The reward.** He stays open for 1.4 s when his basis was broken down to
  one crystal, 3.4 s when he crossed the line of two, 4.6 s when he crossed
  a line of three, and a line collapse shatters harder. He never breaks his
  own basis.
- **The opening.** He collapses (`exposed`), and his gold core beats like a
  heart (`exposed_beat`, looped: a strong swell, a weaker one, rest, about
  75 a minute) with a few gold sparks on each first swell. Attack him then.
  The growing marks show where new crystals will form. The guard returns
  when every new crystal is present and alive.
- **Phase locks.** The lock into Phase II plays `phase_shift` and the lock
  into the enrage plays `ascend` while the larger basis forms.

## Run and record

After a change to the renderer, publish the sheet and its quality variants.

```sh
./scripts/regen/sprites.sh --target gram_reaper
./scripts/regen/quality_variants.sh --sprites-only --target gram_reaper
python3 scripts/checks/check_quality_variants_are_fresh.py --target gram_reaper
```

```sh
./scripts/setup/target_bindmount.sh --status
cargo build --locked -p ambition_app -p ambition_app_tools \
    --features ambition_app_tools/capture \
    --bin ambition_game_bin --bin fight_discovery --bin capture_scene

AMBITION_QUALITY_PROFILE=medium target/debug/ambition_game_bin \
    --start-room math_hotel_gram_reaper

target/debug/fight_discovery --room math_hotel_gram_reaper --policy summons \
    --record --seeds 1 --out target/gram-reaper-review/summons
```

Use `--policy sentry` to approach and stand still. Use `--policy dodge` to
move away from windups and marked areas. Use `--policy ranged`
for charged shots and `--policy aggressor --aim-at-boss` to attack the guard
directly. Use `--policy random` for seeded movement and jumps. The summary
gives damage and the attack times. With `--record`, the tool also writes
the admitted inputs and one JSON record per tick with the boss state,
crystal roster, attack marks, active strike volumes, and hit results. The
row and frame fields show what the conductor asks the renderer to draw.

```sh
inputs=game/ambition_app_tools/fixtures/gram_reaper/full_fight.inputs.json
target/debug/fight_discovery --room math_hotel_gram_reaper --replay "$inputs" \
    --record --out target/gram-reaper-review/replay

AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
    math_hotel_gram_reaper player target/gram-reaper-review/hotel.png 864x486 \
    --input-stream "$inputs" --at-tick 180 --frames 52 --stride 9
```

The capture uses one output image per sampled tick. Add `--combat-overlay`
to show the volumes that can take or deal damage. Use the same profile,
view size and input for comparisons. An input stream does not store the
initial world. Use `fight_discovery` for exact comparisons with its own
recordings. Use `capture_scene` to inspect the same controls in the visible app.

The fixtures also include `node_punish.inputs.json`. It ends after the first
crystal break and the first attacks on the gold core. Add `--rollback` to
the headless replay to run the sync test on that sequence.

The scythe's active shape comes from the frame in the procedural sheet.
The conductor pins the frame, and the combat adapter reads its shape.
The same strike keeps its hit history as the blade moves.

## Baseline

At `e5e9c81ff6` with renderer `9a0636a135`, the visible room loaded and built crystals. Their
runtime spawn did not inherit the boss's room instance. The conductor
looked for the crystals in its own room and kept the guard down. In the
45-second sentry run it produced no dangerous volumes. Scout defeated it
in 10.03 seconds with melee and in 5.98 seconds with charged shots.

Capture the same pass from both builds at the medium profile. Use each
build's published sprite set.

```sh
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
    math_hotel_gram_reaper player target/gram-reaper-review/hotel.png 864x486 \
    --at-tick 180 --frames 52 --stride 9 \
    --player-holds right@30 --player-holds none@244 \
    --player-holds attack@321 --player-holds none@322 \
    --player-holds attack@362 --player-holds none@363 \
    --player-holds attack@407 --player-holds none@408
ffmpeg -framerate 20/3 -i target/gram-reaper-review/hotel.%04d.png \
    -c:v libx264 -pix_fmt yuv420p target/gram-reaper-review/hotel.mp4
```

## Results

The final combat changes are at `a593984cb8` with renderer `e7a7d965`.
The test captures used the published Reaper sheet `70bc927ea5f4`.
The input fixtures are at `090dfafe1e`. The [measurement record](../../dev/ambition_dev_measurements/summaries/gram-reaper-20261211.md)
gives the phase times and the results of each driver.

The revised sentry run took seven scythe hits and ended in 22.9 seconds.
Two consecutive sentry attempts in one session both returned Scout to
the entrance with full health after death. The dodge driver had no hits
in 32 seconds. The Hotel checks passed for guard collapse, re-entry, and
the treasury seal after victory.
The crystal-first run cleared all three phases in 15.9 seconds with 60 HP
left. It broke a crystal in each phase. The first two openings started
142 and 114 world units away from the Reaper. Scout landed a hit after
0.23 seconds in both openings. The third opening converted in one tick.
Scout dealt 12, 13, and 9 HP across these openings. The first two approaches
took about 7% and 6% of the time available before the phase changed.
The saved input stream reproduced all 956 observations. The shorter
node-punish stream passed the rollback sync test and dealt 3 HP during the
first opening.

A node kill stops the simulation for its impact beat. On the first tick
after the freeze, the conductor lowers the guard, releases the old cast,
and starts the exposed row. When Scout waits, the open beat and formation
give about 4.2 seconds before protection returns. A threshold hit can end
the opening sooner and start a phase change.

An early rendered run showed a damage pulse with no warning at phase
changes. The Reaper now uses a safe transition while the new crystals form.
The guard links use thin lines so Scout can still see the scythe and body.
The fixture run recorded no phase-lock damage. At 28 HP, a slower Phase II
replay let Transpose finish twice. Scout moved during the first transfer.
At 34 HP, the Reaper moved 315 world units during a completed Transpose.
The rendered sequence shows the destination glyph, the break in the body,
and the return of the silhouette while Scout moves through the room.
The earlier replay also reached both parts of Projection. Direct attacks produced
deflections and left 17 HP after 30 seconds. The random-input run reached
the west exit and left the room.

The haunted-wing check uses the lobby door to enter the current map. Scout
can walk to the service lift and enter the Reaper's room from that landing.

Two charged shots used to skip the last phase. The final health setting
allows the same shots to reach phase III. This driver took damage from
all four authored attacks there and timed out with 2 HP left on the boss.
In the fastest melee run, Scout broke the active formation before any
damaging cast could finish. Use the slower runs to review attack timing.
A live playtest can check how a new player reads the first break and
whether the sound cues are clear in the music mix.
