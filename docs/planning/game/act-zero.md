# Act Zero, from the workshop to Halfway Siding

**State:** the opening is in the game and it runs from the cart to the Lie-Down
Inn in both orders. This page owns its checks, its rules and its film. The rooms
and the facts are in [Level 1](level-1.md). The town is in [Hobford](hobford-polish.md).

Act Zero here means the opening of the game. It ends when Scout has left Fantasy,
can move and save in Western, and can find Alice and Bob at Halfway Siding. The
train and all later work belong to other pages. Use
[content decisions](../../authoring/content-decisions.md) to tell approved
details from provisional ones. The plot is in the private story repository.

## Rules

- The opening works with the starting kit: a sword, one jump, jabs, tilts and
  aerials with the pogo. It needs no projectile, dash, wall climb or double jump.
- Keep independent early travel possible. The public road to the Barrows needs
  no pass and no gate. Each order of rescue and news works.
- The errand, the practice lesson and the eastern camp are optional.
- Scout can move during a conversation that does not need an answer. Interact
  joins at the current thought.
- The ordinary clock never decides the raid. The first deliberate charge after
  the visit does, one time, and it asks first. A fast charge restores and saves.
- The first win over the King keeps Bob free. A rematch cannot change that.
- A person knows a fact only when they saw it or somebody told them. A stranger
  does not know the name of Scout.
- People travel on real roads. Do not put a spawn at a destination in place of a
  journey. No escort is mandatory.
- Bob and Alice keep one identity from the survey to Halfway Siding. They cannot
  be lost for good in the joint fight, and the fight stays a real fight.
- The dial breaks only when the bear lands on it. A timeout or an exit cannot
  break it. The bear escapes alive.
- Give each action one visible control. A prop that is the control needs no
  second lever. Its state must read with the sound off and with the text hidden.
- A saved state draws correctly on its first frame and does not play its action
  again. After a reload there is no second theft, death, night or impact.
- Water reads as one river from the falls behind the workshop to the gorge. Each
  fall into the canyon has a way back with the starting kit.
- `day_cycle.rs` lists the themes that are under the sky and how deep the night
  is in each one. The valley's night is less deep than that of Math Town, because
  its art is dark wood and dark green.

Keep the [level connection rules](../../concepts/level-connections.md) at each
open edge. An open side has one destination from the path to the top of the room.
A live traveler aims its center above the path. An unseen traveler aims its feet
at the path.

## An hour in Act Zero

Play the opening as it is made with `./run_game.sh --start-profile story`. The
development start lifts the limits of each room.

The main route is the workshop, the map for Bob in the meadow, the night and the
raid, the Barrows, and the report at the Drover's Rest. Around it, in any order:

- **Hobford by the clock.** Gherkin and his cabbage, Purl at her stall, Tuppence
  and Temper at eleven, Kit at Temper's counter at noon, and Mutton with his flock
  and his wool. In the evening the inn has the band and the adventurers.
- **Shops.** Temper sells a lantern and health plates. Tuppence sells health cells
  and bombs.
- **The salt mine.** It is dark without a lantern, and Cricket carries a light. A
  pogo climb hides the gate authorization device. See [the mine](salt-mine-trip.md).
- **The gorge.** The clam divers' store is behind a cracked seam that only a bomb
  breaks. There are a river pearl and otters.
- **The King's bomb bag,** behind the grave goods grille once he falls.
- **Small finds.** An egg at the farm, the crow's nest in the meadow oak, the
  magpie's hoard, the crate cache downtown and the oil of the watch house.

Look for a place where the player does not know what to do, a jump that reads
wrong, art that floats or covers a cue, a resident who stands still when the hour
says otherwise, and a scene that plays twice or not at all.

## Run it

Each walk uses keyboard input, the `story` profile and normal travel. Use a new
directory for each recording. `walk.mp4` has 20 frames per second. `scenes.tsv`
gives the video time of each event. The last reload has no sound.

```sh
scripts/dev/act_zero_walk.sh .agent/actzero/delivery delivery
scripts/dev/act_zero_walk.sh .agent/actzero/rescue rescue
scripts/dev/act_zero_walk.sh .agent/actzero/bear bear
scripts/dev/act_zero_walk.sh .agent/actzero/night-raid raid
```

[`scripts/dev/act_zero_reel.sh`](../../../scripts/dev/act_zero_reel.sh) makes a
silent cut of staged shots at Medium, in `target/reels/act-zero/opening.mp4`.
Publish the graphics first. On a new checkout, run
`scripts/setup/generated_content.sh` before it. It needs FFmpeg with libx264, and
Xvfb with `xauth` on a host with no display. Set
`CAPTURE_SCENE=target/debug/capture_scene` to use a build that you have. A failed
capture keeps its frames and leaves the last film in place. Edit the `shot` calls
in the order of the cut: a room, a focus (`player` or `x,y`), a number of frames
and the ticks between them.

### Compare two paths

```bash
scene=dev_checks::the_opening_is_played_to_the_inn
AMBITION_SCENE_TRACE=/tmp/errand.tsv cargo test -p ambition_app --test app_it -- \
  --ignored --exact "${scene}::the_opening_is_played_from_the_cart_to_the_inn"
AMBITION_SCENE_TRACE=/tmp/barrows.tsv cargo test -p ambition_app --test app_it -- \
  --ignored --exact "${scene}::the_opening_is_played_the_barrows_first"
python3 scripts/compare_scene_traces.py /tmp/errand.tsv /tmp/barrows.tsv
```

The table shows the tick, the room and the event. The file also has the target,
the speaker, the facts and the cast. Look at the first difference and at the next
shared scene before you change a line. By default the walk starts near some exits
and unseen travel is fast. `AMBITION_WALK_EVERY_ROOM=1` walks each room at normal speed.

### Focused checks

Use `cargo test -p ambition_app --test app_it -- FILTER`. A row with a star needs
`--ignored` before the filter.

| Filter | Check |
| --- | --- |
| `the_lesson_waits_for_a_landing_and_a_real_hit_under_rewinds` | The lesson waits for a landing and a hit, also under rewind |
| `scout_can_meet_alice_during_practice_and_resume_the_lesson` | Alice can come during practice, and Garrett can teach again |
| `alices_reading_reaches_bob` | Join both conversations; accept, refuse and deliver |
| `the_raid_brute_takes_the_case` | The theft, a skip and a reload |
| `the_barrow_king_keeps_a_cartographer` | Early win, rescue first, and a reload on the road home |
| `the_cartographers_go_home_by_halfway_siding` | Cancel the dial, reload, dial again, and the two identities at the inn |
| `the_freight_party_can_resume_between_crossings` * | A save with one traveler on each side |
| `hobford_expedition` | The mine party, its guard, a loss and a save |
| `the_meadow_oak_and_terraces_are_walked_to_the_clearing` * | The gate from the oak with no pass |
| `the_survey_pass_opens_the_high_road` * | Both roads from Bob to Garrett |
| `bob_joins_the_early_fight` * | The King with Bob before the night |
| `the_surveyors_chimney` * | The pogo climb to the device |
| `the_gantry_passes`, `scout_can_clear_the_freight_yard_and_leave` * | The camp, avoided and fought |
| `the_party_drives_off_the_bear` * | Each of the three lands a blow, and the bear leaves alive |

## Open

- No item is open here. The mine has [its own list](salt-mine-trip.md#open).
