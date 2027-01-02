# Agent 5: engine, simulation, scripts and release

**In hand:** nothing.

**Result:** a save opens where it was made, an author can direct a scene from
scripts, and a friend can get a build.
**Writes:** session, runtime, rollback, navigation and port crates, script commands,
input, and packaging.
**Owners:** [script ports](../engine/script-ports.md),
[game rules in scripts](../engine/game-rules-in-scripts.md),
[story sequences](../engine/story-sequences.md),
[room loading](../engine/room-transition-loading.md) and
[public entry point](../engine/public-entry-point.md).

Sizes: S is hours, M is a day, L is more than a day.

## Saves and faults

1. **Open a session in the room that its save names** (P1, M; Jon 2026-12-25). A
   launch with a save shows the hub, runs it, then changes room. First hold the
   cover until the saved room is ready (S). Then build that room first. See
   [room loading](../engine/room-transition-loading.md).
2. **Payments and fines** (P2, S to M each): a rewind gives back a fine that never
   expires; two seats can buy the last item of a panel; two equal reports become one.
   See [triage](../triage/README.md).
3. **Small faults** (P2, S each): a malformed point of a path is skipped in silence;
   `holding_row` stands a crouched talker up; a second level of an area can lose its
   camera rule, because `RoomMetadata` copies some fields by hand. Read each one in the
   source first.

## Scripts and scenes

4. **`drive_platform` and `body_path`** (P2, M each; Jon 2026-12-27). A script
   runs a lift with many floors, and takes a body along a path.
5. **The place types and one `strike`** (P2, L; Jon 2026-12-27): step 4 of
   [script ports](../engine/script-ports.md). Then steps 5 and 6, one commit for
   each line.
6. **Less to write in a script** (P2, M): a standard library, and libraries for the
   scripts of a game.
7. **Own commands and dialogue words** (P2, M for each part). Move `buy_item`,
   `give_item`, `music` and the others out of `yarn_vocabulary.rs` and into the
   crates that own the effects.
8. **Events of the whole game** (P2, L): a room is entered, a body is defeated, all
   players are down. Agent 4 measures the cost of a script call first.
9. **Each run of a scene has its own identity** (P2, M), so that a second request for
   a playing scene gets a correct answer. See
   [story sequences](../engine/story-sequences.md).
10. **A resident asks for help on a journey** (P2, M). See
    [radiant planning](../engine/radiant-npc-planning.md).

## Release

11. **Start a release in the story, without Development** (P2, L). The game starts in the
    sandbox hub. Give a release build the `story` start, close the six doors into
    Development, then make its five worlds optional. The steps are in
    [map of dimensions](../game/map-of-dimensions.md).
12. **A game with no Rust code** (P2, L; Jon 2026-12-27): the player, the package command
    and the starter, in that order. Steps 9 to 11 of
    [public entry point](../engine/public-entry-point.md).
13. **A developer view of controllers** (P2, M; Jon 2026-11-03): devices, seats, claims and
    bodies, and why Start joins or pauses. See
    [participant actions](../engine/participant-action-system.md).
14. **Setup gaps** (P3, S): two checkouts share one tool environment, and a missing font
    shows as a read error. See [project build](../engine/project-build-and-distribution.md).

## Gated

- A command that moves one member of a party: when a scene needs it.

## Requests

- **Five red tests in `app_it`** (from agent 3, 2027-01-02; not caused by combat work).
  `rollback_coverage`: the two resource tests name `MotionKernels`, and the one for the shipped game also names 17
  resources of `ambition_dev_ui`. `rollback_exit_oracle`: the message `ambition_menu::MenuScrollDragged` has no clear,
  and `PartDye`, `LooseProp`, `PropTalk` and `AlternatePrompt` have a probe that sees only that they are there.
  `gnu_ton_fight::a_player_grabs_the_end_of_a_tilted_shoulder_and_climbs_up`: the player stands at (1062, 758) and
  does not hang from the lip at (980, 794). The movement code changed on 2027-01-01.
- **Red tests of the generated characters** (from agent 3, 2027-01-02; they were red before the cleanup of
  that drawing). In the sprite renderer, `tests/test_chargen_*.py`: `shoulder_saddle` (16; `LimbProfile` has no
  `shoulder_saddle` now), `hairdesign` (2), `workwear` (2), `face_identity`, `facial_features`, `midface` and
  `orbital_anatomy` (1 each). Delete a test whose subject is gone. In `test_chargen.py`: the hat tests stop at the hat
  `tricorne`, which only the cartoon look draws; three clip tests and the binding test find gaps between parts
  (`part_continuity_gap`); the geisha test looks for features that the cartoon look does not name. Also
  `test_chargen_applies.py` (`sleeve_band_mark`) and `test_chargen_toon.py` (`typed_page` of `art_ann_abel`).
- **Two red tests in the sprite renderer** (from agent 3, 2027-01-02; not caused by combat work).
  `test_patent_clerk_vfx_redesign.py::test_publish_preserves_every_pixel_and_centered_anchor`, and
  `test_person_rig_cast.py::test_side_frames_render_without_the_round_dependencies`:
  `authoring/recolour.py` imports `numpy` at its top, so a side frame needs it.
- **Four red tests in `content_it`** (from agent 3, 2027-01-01; not caused by combat work).
  Three are in `dialogue_lint`: `a_sell_lines_guard_and_its_sale_name_the_same_item` and
  `a_shop_lines_three_prices_agree` find too few shop lines, because the shops are panels
  now; `no_shipped_gate_reads_an_unanswered_question_as_no` names gates that ask `not
  condition(..)`. The other is `puppy_slug_forced_seat::a_body_that_cannot_jump_is_not_given_a_jump_by_the_stage`.
