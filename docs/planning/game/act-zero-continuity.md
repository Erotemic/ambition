# Check the opening across choices and room changes

Use this guide with [Act Zero](act-zero.md). Run one path per trace file.
The checks use the shipped scenes and the player's input. By default they
start near some exits. Set `AMBITION_WALK_EVERY_ROOM=1` to walk every room
and use normal travel time for companions outside the current room.

## Compare two paths

Run these commands from the repository root. Each Cargo command must report
one test with the specified name. Keep the traces outside Git.

```bash
scene=dev_checks::the_opening_is_played_to_the_inn
AMBITION_SCENE_TRACE=/tmp/errand.tsv cargo test -p ambition_app --test app_it -- \
  --ignored --exact "${scene}::the_opening_is_played_from_the_cart_to_the_inn"
AMBITION_SCENE_TRACE=/tmp/barrows.tsv cargo test -p ambition_app --test app_it -- \
  --ignored --exact "${scene}::the_opening_is_played_the_barrows_first"
python3 scripts/compare_scene_traces.py /tmp/errand.tsv /tmp/barrows.tsv
python3 scripts/compare_scene_traces.py /tmp/errand.tsv
```

The first choice is the map errand. At the charger, Scout must have one
map on both paths. Only delivery gives Scout the survey pass. The two paths must
reach the Lie-Down Inn. Check the first difference and the next shared
scene before you change the dialogue.

The table shows the simulation tick, room and event. The TSV also shows
the interaction target, speaker, portrait clip, facts and cast. A body ID
identifies the same traveler across rooms. An absent body can still have
a journey in the save. Check the last travel order and its outcome if a
scene waits too long.

## Focused checks

Use `cargo test -p ambition_app --test app_it -- FILTER`. Add `--ignored`
before the filter for the last four rows.

| Filter | Check |
| --- | --- |
| `the_lesson_waits_for_a_landing` | Restore an active lesson. Land on the block, miss the bag and hit it under rewind. |
| `scout_can_meet_alice_during_practice` | Scout can meet Alice before Garrett arrives. Garrett leaves the practice station and can teach again. |
| `the_creator_offers_optional_practice_before_the_raid` | Garrett offers the lesson again. |
| `alices_reading_reaches_bob` | Join the workshop and survey conversations. Check the two voices, the mayor, Bob's portrait, refusal, acceptance and delivery. |
| `the_barrow_king_keeps_a_cartographer` | Report at the inn, free Bob first, win early and reload on the road home. |
| `the_cartographers_go_home_by_halfway_siding` | Cancel the dial, reload and dial again. Compare the two identities at the inn. |
| `the_freight_party_can_resume_between_crossings` | Save with one traveler on each side. Keep the source room live with a second player. |
| `the_meadow_oak_and_terraces_are_walked_to_the_clearing` | Reach the gate from the oak without a pass. The lower exit must not take Scout back to the ford. |
| `the_survey_pass_opens_the_high_road` | Walk both roads from Bob to Garrett. The lift and Pine Ridge must take less time. |
| `the_party_drives_off_the_bear` | Scout, Alice and Bob each land a blow. Check the dial and the companions after the fight. |

## Changes

- **Survey** (`8c54fc4730`, `801eb5991c`). Scout used to lose the map on
  refusal. Alice now gives the map before the choice. Bob adds the eastern
  survey. Check the flag at his meeting place and the flag at Temper's
  shop. A survey must not count as a visit.
- **Valley** (`801eb5991c`). The climb to the office could send Scout
  back to the ford. Keep the terrace landings connected. Check the climb
  and the return trip separately. A pass opens the lift and both barriers.
  The gate terminal still checks its own authorization.

- **Choices** (`514eb3dc99`). The test harness records the lines and
  choices that the game presents. Use the two paths above. Keep the
  dialogue rules in the game.
- **Practice** (`c3ec5de0c3`, `8a1ee9239e`). Garrett could leave before Scout could
  answer him. He now waits for Alice to approach the desk. Meet Alice
  during practice, then ask Garrett to teach again. The lesson sends
  Garrett back to his station even when a save skips the invitation.
- **Public road and viaduct** (`711b97d1a1`, `91f9993a2b`, `7922eed900`). A solid bank
  could hide a way up through an adjacent platform from the route planner.
  The planner now tries the jump and checks the motion. The mail trams
  are gone. Walk the lower road without the pass. With the pass, walk
  through both gates at the staffed outpost.
- **Gate travel** (`e026b78824`, `91f9993a2b`). The station used to make
  new companions. Alice and Bob now wait for the correct link, cross it
  and walk to the inn. Check their identities before and after a save.
  A closed ring must leave the order pending.
- **Movement** (`5af8fa9071`). Garrett draws and puts away the wrench at
  his hand. Check his grip in both directions and his empty hand when
  seated. Keep Alice's stick. Bob's foot motion sets his gait. Interpolate
  the bear's walk. Keep the authored impact poses.
- **Entrances** (`89cd9d42f6`, `91f9993a2b`, `aeb568e155`). The King and the Mauler use
  the same camera and title sequence. Each has a cry. The bear has its
  own score. The bear used to start on the floor. The live entrance
  now starts at the authored height. Check contact before dial damage,
  one impact and the lit
  selector while SIDING is active. A return visit must resume the fight
  without a second impact.
