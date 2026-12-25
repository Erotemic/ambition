# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

S1 to S69 are settled, and so are their leads. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. Agent 3 has it in hand.

## Findings

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S71 | medium | 95% | traced | A mount is stopped dead at each edge of a room, and its rider is not |
| S70 | low | 95% | traced | A creature that flies still maps the air of the whole room, and again in each band |
| S72 | low | 90% | traced | The count and the sounds of 52 Pickup come from every live room |

**S72 was read against** `f25f034085`: the code that changed after `962bc6e357`, about 2,440
added lines in 92 files, with one reader. Most of it is 52 Pickup, the card tables, Mara Town,
the sleep of far wanderers, and the fixes for S42 to S69. No fault was found in those fixes.
Data tables, generated art and the submodules were not read. S70 and S71 are not changed.

**S69 and S70 were read against** `962bc6e357`: the code that changed after `414339e0b3`,
about 3,300 added lines in 138 files, with one reader. Much of it is the fixes for S42, S47,
S48, S50 to S55 and S62 to S64, and stages of the
[belt plan](engine/belt-frame-cost.md). No fault was found in the fixes for the findings.

### S71. A mount is stopped dead at each edge of a room, and its rider is not

Static only. Confidence 95%. Traced. Severity: medium.

`crates/ambition_mount/src/lib.rs` (`arrive_attachments`), called by `apply_staged_arrival` in
`crates/ambition_platformer2d_publication/src/transaction.rs`

**Scenario:** a player rides a horse at speed through a side exit, or flies a ship up into a sky. The
crossing keeps the rider's velocity (`ArrivalMomentum::Preserve` or `Turned`). The mount is moved with
`TransitVelocity::Zero`, and the mount is the one that travels, so the ride starts again from rest. A ship also
loses its warp: `warp()` returns 1.0 below 200 px/s.

**Direction:** step 1 of the [flight plan](game/unbroken-space-flight.md#step-1-the-ship-keeps-its-speed):
give the mount the same momentum as its rider.

**Confirm:** ride through a side exit in a headless run, and compare the mount's velocity on the tick before and the tick after.

### S70. A creature that flies still maps the air of the whole room, and again in each band

Static only. Confidence 95% that it occurs; the time is not known. Traced. Severity: low.

`crates/ambition_platformer2d_world/src/navigation/graph.rs:491`, `flight.rs` (`FlightMap::build`)

**Scenario:** in a wide room a route map now has links only in the band near the body (`NavBand`).
The links obey the band. The flight map beside them does not: it has a cell for each 8 px of the
whole room, which is 7,168 columns in the belt. The band is part of the key, so the map of the
whole room is now built again in each band, where before it was built once for each kind. It also
makes one more list of that size for each closed solid outline. The bench of a belt crossing saw no
such map built, so this is not the cause of the slow crossing.

**Direction:** give `FlightMap::build` the span of the band, or keep the flight map apart from
the band so that the bands share it.

**Confirm:** `hall_bench --route-maps` prints the time of a flyer (`crow`) in a band. Time
`FlightMap::build` alone. Close this if it is under 1 ms in a release build.

### S72. The count and the sounds of 52 Pickup come from every live room

Static only. Confidence 90%. Traced. Severity: low.

`game/ambition_cards/src/floor_cards.rs` (`count_the_floor_cards`, `draw_the_floor_cards`)

**Scenario:** two rooms are live on a host, and a guest throws a deck in the room that the host is
not in. The line "52 Pickup: N to go" is on the host's screen, because the count is that of the first
live room with a deck. With a deck in each room, one of the two players reads the wrong count. The
sounds of the shuffle, of each card and of the win use `SfxEmitter::Global`, so the host hears them
too. The win and the shuffle are decided from the cards of all rooms together: when the last card
of one room is picked up while another room has cards, no win sound plays.

**Direction:** count the deck of the room that the local view frames. Decide the sounds for each
room, and give each one the room it is from, as was done for S53 and S54.

**Confirm:** a headless app with two live rooms and a `ScatteredDeck` in the second one. The view is in the
first. No `CardsLeft` line must exist.

## Leads

Not followed to the end. Confirm one before you fix it.

- 35%: `attach_lives` (`crates/ambition_npc_lives/src/life.rs`) takes `Life` off a person who is
  `away_between` two flags, but leaves the `Visit` that the life made (`VisitOwner::Life`). The
  body can go on to the place of its old routine until a scene directs it. Only Fia has this field.
- 30%, no shipped case: `start_star_falls` (`rendering/star_fall.rs`) finds the picture of an
  actor by its feature id and does not compare the live room. Two live rooms with one id can show
  the wrong fighter.
- 25%: when the place of a returning solid is cleared by `Push`, a pushed living body's
  `SweepSample` is not moved with it, only an item's (`returning.rs`). Bodies use `Wait` by default.
- 60%, very small: two of one item that go into a well in one tick both set the flag for the first
  one, because the save is read before either flag is set (`wells.rs`).
- 40%, low: a card of 52 Pickup that has come to rest is not looked at again
  (`game/ambition_tables/src/fifty_two.rs`). One that lies on a moving platform or on a breakable stays in the
  air when that goes, and one on a ledge or in a pit that no body can reach keeps the game open.
