# Static code review, 2026-12-26

**Method: static only.** The findings come from a read of the diff and of the
source around it. Nothing was built or run. Each finding has a confidence and
the smallest test that confirms it or disproves it. Confirm a finding before you
fix it. When it is settled, delete it here; when all are settled, delete the
page. The review of 2026-12-24 (S1 to S72) is settled and is in Git.

**Read:** the game, engine and tool code of `f25f034085..5d44ab3297`, about
9,300 added lines in 306 files.
**Not read:** test modules, most data tables, dialogue, maps, generated art and
the submodules.

| ID | Severity | Confidence | State | Finding |
|---|---|---|---|---|
| S73 | medium | 88% | open | A rummy guest can be shown false cards and then be unable to play |
| S74 | medium | 75% | open | A rider who boards from a moving train keeps the speed of the train |
| S75 | medium | 65% | open | A route map that was evicted is built inside the tick again |
| S76 | low | 93% | open | The house rummy player puts the ace over the king |
| S77 | low | 92% | open | Rain falls through bodies |
| S78 | low | 90% | open | A thin ledge over a street takes away the puddles of both |
| S79 | low | 85% | open | A landing on still ground stops the kept motion for one tick |
| S80 | low | 65% | open | A fast editor edit can report success and not be written |

## Findings

### S73. A rummy guest can be shown false cards and then be unable to play

Static only. Confidence 88%. `game/ambition_tables/src/rummy.rs`
(`RummyRow::game`), `game/ambition_tables/src/hosted.rs` (`take_the_row`),
`game/ambition_cards/src/in_world.rs` (`rummy_beats`).

The host sends a step two times: in `TablesRow` with all hands hidden, and in
the `HandRow` of the seat with its own cards. They are two replicated entities,
so their changes can arrive in different packets. `RummyRow::game` shows a step
that has no own hand yet, with the hidden hand. `rummy_beats` shows each serial
one time, so the correct hand that comes later is not drawn.

**Scenario:** A guest draws a card and the packet with the `HandRow` is late. The
guest sees eight copies of one card. It must throw, the host refuses the false
card, and a refused move makes no new step. With a second player the house moves
after 60 s. A guest who is the only player has no such limit
(`RummyGame::advance`) and must leave the table.

**Direction:** Do as `PokerRow::game` does: when this machine has a seat, stop at
the first step that has no own hand, unless the hands are open. `take_the_row`
must also tell "a seat and no hands yet" from "no seat".

**Confirm:** Make a row with steps 0 and 1 and `OwnHands` with step 0 only.
`row.game(Some((0, &hands)))` must have one step. By this read it has two.

### S74. A rider who boards from a moving train keeps the speed of the train

Static only. Confidence 75%. `crates/ambition_mount/src/lib.rs` (`board`,
`sync_riders_to_mounts`), `crates/ambition_platformer2d_core/src/movement/support_frame.rs`.

`board` and the saddle pin set the velocity to zero, but not `support_run` and
`frame_run`. The pin clears the ground flag, so `reconcile` moves `support_run`
into `frame_run`. A seated body does not land, meet a wall, swim or climb, and
only those end `frame_run`.

**Scenario:** Board a mount from a train at 600 px/s and ride away. A shot or a
dropped item still gets the 600 px/s (`SupportMotion::of`). After a dismount in
the air the body is taken toward 600 px/s until it lands. Not confirmed: that a
shipped room has a mount in reach of a moving train.

**Direction:** Set both fields to zero when a pose hold is claimed. That also
covers the other holders.

**Confirm:** Set `frame_run = 600`, `board`, step some ticks, dismount in the
air. `frame_run` must be 0 and `vel.x` near 0.

### S75. A route map that was evicted is built inside the tick again

Static only. Confidence 65%.
`crates/ambition_platformer2d_actor/src/body/navigation.rs` (`AwaitedMaps::is_due`,
`RoomNavigation::graph_of`).

A question in `AwaitedMaps` does not expire, but the cache keeps only 32 graphs.
When a body asks again for a graph that was evicted, `is_due` says yes at once,
no order is pending, and `graph_of` builds the graph in the tick. The figures at
`map_ticks` are 0.05 to 1.5 s for a band and 2 to 15 s for a whole room. The
graph is the same on each peer, so this is a stall and not a desync.

**Scenario:** Cross the belt until 33 newer graphs exist, then let a body of the
first band ask again. How often the belt has more than 32 keys is not measured.

**Direction:** Make the question expire by a rollback fact, for example the tick
of its last use, and order the graph again. The rule must not read the cache,
which is not rollback state.

**Confirm:** Ask for a key until it is due, ask for 33 others, and ask for the
first again. That call must build no graph.

### S76. The house rummy player puts the ace over the king

Static only. Confidence 93%. `crates/bevy_rummy_core/src/house.rs` (`cost`).

`near` uses `rank.value()`, where an ace is 14. In `melds.rs` the ace is low
(`low`). So the house keeps an ace with a king, which can not become a run, and
sees no pair in an ace and a two. Its play is legal, but weaker than intended.

**Direction:** Use `melds::low` in `near`.

**Confirm:** With equal loose points, `cost` must be lower for a hand that keeps
an ace and a two of one suit than for a hand with no pair.

### S77. Rain falls through bodies

Static only. Confidence 92%. `crates/ambition_render/src/rendering/rain/cover.rs`
(`add_roof`, `under`), `rain/sheets.rs` (`draw_drops`).

A `Lands::Body` stop has `dry_to` equal to its top. As soon as a drop is under
the top of a head, `under` returns the next stop, which is the ground. So the
drop is drawn on through the body, and the splash that needs a drop under its
stop is never drawn on a head. The plan asks for a splash there
([rain and thunderstorms](engine/rain-and-thunderstorms.md), "Heads").

**Direction:** Give a body a dry part of its own height.

**Confirm:** `under` for a point 10 px below the top of a body must return
`Lands::Body`.

### S78. A thin ledge over a street takes away the puddles of both

Static only. Confidence 90%. `crates/ambition_render/src/rendering/rain/mod.rs`
(`wet_the_ground`).

`Cover::surface` gives the pieces lane by lane. Where a lane has a thin ledge and
the ground more than `LEE` (100 px) under it, the pieces alternate between the
two. A run grows only from the last piece, so each run stays one lane long, and
the filter of 100 px drops all of them.

**Direction:** Join a piece to the open run at its height, not to the last one.

**Confirm:** A cover with ground at 780 and a 400 px ledge at 300 must give runs
of 100 px or more at both heights.

### S79. A landing on still ground stops the kept motion for one tick

Static only. Confidence 85%.
`crates/ambition_platformer2d_core/src/movement/integration.rs` (the support carry).

On the tick of a landing the side sweep has moved the body with `frame_run`. The
carry then takes `lent * dt` off again. That is correct for a landing on the same
train, but a still support has no step of its own, so the body goes back by about
10 px at 600 px/s. `settle` keeps the speed, so the body then skids on.

**Direction:** Take off only what the new support carries. For a still support
that is 0.

**Confirm:** In `a_body_that_leaves_the_train_lands_at_its_speed_and_stops`,
assert that `pos.x` also grows on the landing tick.

### S80. A fast editor edit can report success and not be written

Static only. Confidence 65%: the path is certain and the time window is short.
`tools/ambition_ldtk_tools/ambition_ldtk_tools/dressing.py` (`_fast_apply`).

The edit changes the parse that `_working` returned. The write loop calls
`_working` again. If another program saved the world in between, that call
returns a new parse without the edit, and `stage.take` copies the new file, so
`refuse_a_changed_file` finds no conflict. The tool answers `applied`. This is
older than the range of this review.

**Direction:** Take each world into the stage before the first change, and write
the object that was edited.

**Confirm:** In `test_dressing.py`, let `_layout` also save the world file.
`fast_apply` must refuse.

## Leads

Weak points that were not traced to the end.

- 55%: Writers of velocity outside the movement kernel do not know `frame_run`: a
  move's `Impulse`, `SetVelocityPort`, `LaunchToucherPort` and the rebound pad. In
  the air over a train they write a velocity that is not relative to the train.
- 50%: `follow_the_hosts_day` (`ambition_hosted_world`) compares days for
  inequality. A guest that is a little ahead at midnight can change between two
  days for about 1 s.
- 40%: A body in hitlag in the air over a train is not carried.
- 40%: `swim_stroke` is not called for the `Fighter` arm of `brain_tick.rs`.
- 30%: `scripts/package/package_asset_guard.py` protects only the pages that files
  or folders named `sheets` load. A sheet projectile, slash or shrine whose target
  gets a parts table could lose its page on Android.
- 30%: `InRain` (`npc_lives/schedule.rs`) has no check of the climate name, and
  hours that go past midnight never match.
- 20%: If one of several `route-maps` threads panics in a build, `take_built` can
  wait for ever.
