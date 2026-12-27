# A character that leads you keeps your pace

**Status:** not started. Read from the source on 2026-12-26; nothing was run. Numbers with "tune" are first guesses.

Jon (2026-12-26): "when you're trying to follow characters, they often move much, much slower than you do. [...] They need to rubber band somehow.
Like when you are closer, they will move faster at a rate that you can keep up with, and you're not going to somehow overtake them easily. [...] And if they
start to get too far away from you, they slow down so you can catch up."

## What happens now

Scout's top speed is 200 px/s in his character file. A character that is sent somewhere walks at the fixed pace of its brain preset
(`brain_presets` in `character_catalog.ron`):

| Preset | Pace | Used for |
|---|---|---|
| `keeps_to_its_tasks` | 40 | Most walks in `west.ron`: Fia, Oiler, Galwah. **One fifth of Scout's speed** |
| `unsteady_walk` | 47 to 58 | Alice and Bob, hurt after the train |
| `goes_on_its_way` | 150 | Bob's survey, Geppetto's tour |
| `runs_where_sent` | the body's own top | Raiders with loot, urgent runs |

No code compares that pace with the player's. The opposite case is built: a body with `actor.follow` that is more than 144 px behind goes at its leader's
top speed (`FOLLOW_CATCH_UP`, `body/follow.rs`; `catch_up_speed` in `NavAdvice`). This plan is the other half.

## The rule

A body is **leading** when it goes somewhere, a player goes the same way close behind it, and it is not hostile to that player. While it leads:

- It matches the player's speed and keeps a small lead.
- If the player comes near or passes it, it goes a little faster than the player can.
- If the player falls behind, it slows to its own walk. Then it stops, turns round and waits.
- If the player does not come, it goes on. A character's day never stops for a player who went elsewhere.

## The numbers

`gap` is how far the body is ahead of the player along its heading, in px. It is negative when the player is ahead. `S` is the player's top speed
(`unboosted_top_speed`, with the material scale, as `catch_up_speed` has it). `v` is the player's speed along the same heading, not below 0. `walk` is the preset's pace.

```
want = v + 2.0 * (LEAD - gap)
pace = clamp(want, walk, 1.15 * S)     while it does not wait
```

| Constant (all tune) | Value | Meaning |
|---|---|---|
| `LEAD` | 130 px | The gap it settles at while you run |
| `WAIT_AT` | 300 px | Farther ahead than this: stop, turn to the player |
| `GO_AT` | 180 px | Go again when the player is this near |
| `NOTICED` | 240 px behind, same way, for 1.0 s | Begin to lead |
| `WAIT_FOR` | 8 s | Then go on at the preset's pace, and do not wait again for 20 s |
| `LOST` | 600 px, or 2 s the other way | Stop leading |

A player who stands still sees the body walk on to 300 px and wait. A player at full speed has it 130 px ahead. A player who passes it is passed again,
slowly. Check that 300 px is inside the player's view at each zoom of the rooms used below; if not, use a smaller number.

## Steps

**Step 1: authored paces. Small, do it first.** In `cutscenes/west.ron` and `dialogue/sandbox/frontier.yarn`, change `keeps_to_its_tasks` to `goes_on_its_way` in each
`actor.travel_to`. Keep it for `actor.walk_to` inside a scene (a few steps on a stage). Leave `unsteady_walk`: they are hurt.

**Step 2: the state.** Add `body/lead.rs` beside `follow.rs` in `ambition_platformer2d_actor`: a component `Leading { player: SimId, waiting: bool, ticks: u32 }` and one
system that runs before the navigation advisor.

- It can begin only on a body with a pending `Journey`, or a pending `Visit` that has no scene's reply ticket.
- It cannot begin on: a body hostile to the player, one in a fight, one with `Leaving` and loot (a raider must get away), a `follow:` journey, a journey with a
  `commitment` (a party walks together; later), or while a scene holds the player's controls.
- With more than one player in the live room: the nearest that qualifies, ties by `SimId`.
- It is simulation state. Register it for rollback, with a checksum, beside `Visit`.

**Step 3: the pace.** Add `lead_pace: Option<f32>` to `NavAdvice` beside `catch_up_speed`, and set it in the same place (`body/navigation.rs`). In `tick_roam` a `Some` replaces the
result of `pace(far)`. It changes only the walk between take-offs, as `catch_up_speed` does: run-ups and jumps keep the speed that the route was planned with.

**Step 4: the wait.** A body waits only on the ground and between legs. The advisor has that branch for `Visit::paused`; ask `Leading::waiting` there too.
Do not write `paused` from here: the party owns it. A waiting body faces the player.

**Step 5: a leader with short legs.** `tick_roam` cannot go over the body's own top speed. Bob has 200 and the `hall_walk` people 210, so they can match
Scout but not pass him, and slower people cannot keep up. While a body leads, scale its ground speed so that it reaches `1.15 * S`, at most 1.4 times its own top (tune).
Do it where the slow effect scales it (`body_step.rs`, `locomotion.scale_speed`). Do not scale during a run-up or a jump. If a walk looks like a slide, the run
row must start: check `gait_cycle_px`.

**Step 6: doors.** When a leading body gets to a door or an edge and the player is more than `GO_AT` away, it waits there before it crosses, at most
`WAIT_FOR`. In the next room it waits beside the door for the same time. The unseen part of a journey keeps its speed (`travel_pace`).

**Step 7: a guide who waits for you.** Add `actor.lead <who> <room> <place> <brain> <fact>`: `actor.travel_to`, but it leads from the start, and `WAIT_FOR` has no end while
the player is in the room or the one before. Use it for Geppetto's tour (`dialogue/sandbox/art.yarn`, eight lines). Do not use it for Bob's survey: he must finish it alone
if nobody comes ([Act Zero](../game/act-zero.md)). Generate the operations reference again.

## Tests

In a flat room 3,000 px wide, a leader with top speed 200 and a player with 200:

- The player holds right: after 3 s the gap stays between 90 and 170, and the player is never ahead for more than 1 s.
- The player stands: the leader stops between 280 and 340 px and faces the player. It goes on after 8 s and arrives.
- The player turns back: it stops leading in 2 s and goes at 150.
- The player walks at half speed: the gap stays below `WAIT_AT`, with no stop and go.
- A leader with top speed 120 stays ahead of a running player to within the cap, and its jumps land where they did before.
- A raider with loot and a body in a fight never lead. A rewind over the start of a wait gives the same path.

**Done when** they pass and these are played or filmed at the player's camera: Bob from the meadow to the barrow, Geppetto's west wing, and Fia
through the capital. The leader stays on screen for all of each walk while the player follows.
