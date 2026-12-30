# The workshop charger: charge, save, and end the first day

**Status**  The charger saves before it asks. The player can stay or end the day. The raid test uses the choice to turn in (`c714652948`, `0406264881`). Check the four lamp states and the later rest choices.
**Queue:** [story spine](../queues/story-spine.md), item 18.

Jon, 2026-12-29:

> The charger needs a clear multi-function purpose in the intro. It should have a special pre-condition to work as the trigger to ask if you are going to bed and give you that warning,
> and turn into a regular save / charge station later.

## What is wrong

| Fact | Where | Confidence |
|---|---|---|
| **One press ends the day, with no question.** With the condition met, the scene `intro_charger` sets `intro_rest_requested`. Night falls and the raid comes. Only Garrett's row "I'd like to rest." asks first. | `cutscenes/intro.ron` | 95% |
| **A player who still has Bob's map can end the day by accident.** The line "You still have Alice's map for Bob." comes only while `intro_recharge_ready` is not set. That flag is set when Garrett or Alice tells Scout about the charger. | the first `Branch` of the same scene | 95% |
| **Two things share one box.** `ShrineSpawn` `workshop_recharge` (heal and save) and `Switch` `workshop_overnight_rest` (the day's end) have the same rectangle. One press does both. The prompt says only "Charge". | `generators/intro/make_specs.py`, about line 653 | 97% |
| **Later it is only a shrine.** The switch goes when `act0.day` ends. The shared question "Rest for an hour / until evening / until morning" (`station_rest` in `rest.yarn`) exists, and nothing opens it. | search of `game/` and `crates/` | 95% |

## What the charger does

Each press charges: health and mana are full and the game is saved, at once, as now. What comes after depends on the story:

| When | Prompt | After the charge |
|---|---|---|
| **Day 1, before Scout has met Alice** | Charge | One line: "Charged. Alice is here to see Garrett. Say hello before you turn in." No question |
| **Day 1, after that** (the pre-condition) | Charge / turn in | **The bed question**, below |
| **Night and the raid** (`act0.night`, `act0.raid`) | Charge | Nothing. No rest is possible |
| **Every time after the raid** | Charge | The normal station: `station_rest`, with "Only a quick charge." first |

The pre-condition is `story.now act0.day and world.flag_set alice_met_scout`. An open errand does not close the question: it changes the warning. So a player is never sent away without a reason, and never ends the day by accident.

### The bed question

New node `intro_charger__turn_in` in `intro.yarn`. The lines are placeholders. The safe answer is first, because Confirm is easy to press twice.

```
<<if verdict("world.flag_set", "alice_errand_accepted") == "satisfied" and verdict("world.flag_set", "bob_map_delivered") != "satisfied">>
    Charger: Charged. You still have Alice's map for Bob.
<<else>>
    Charger: Charged.
<<endif>>
Charger: Turn in for the night? This ends the day. Anything left undone today stays undone.
-> Not yet.
-> Turn in for the night.
    <<command "world.set_flag" "intro_rest_requested" true>>
```

- The warning says what is lost and does not say what comes. Do not hint at the raid.
- Every open errand of the first day that the night closes gets a line of its own in place of the general one. Only the map is known now. Read the `replaced_by` and `facts` of `act0.night` and `act0.raid` in `milestones.ron` for others.
- Garrett's node `creator_intro__rest` says the same warning in his words, and both rows stay. Its answers: "I'll stay up a bit longer." goes first.

## Steps

1. **The question (small, no engine work).** Until a thing can talk (step 2), the scene `intro_charger` cannot offer choices, so do it with two presses: the first press gives the warning lines and sets
   `intro_charger_asked`. A second press while the flag is set ends the day. Clear the flag when Scout is more than 200 px away. Prompt on the second press: "Turn in for the night".
   Remove `intro_recharge_ready` from the condition: the map warning must come also when it is set. Take this step only if step 2 has to wait. With step 2 ready, go to it directly.
2. **A thing that talks.** Use `InteractionKindSpec::Talk` from [things are not characters](../engine/things-are-not-characters.md): a prop opens a dialogue with a name and no body. The charger is its second user. Do not place a hidden character here.
3. **One object.** In `make_specs.py`, remove the switch. The charger is one placement with the shrine, the prop `workshop_charge_station` and a talk. The shrine gets `after_rest: Option<String>`, the dialogue that opens when its checkpoint is
   committed. So the charge and the save come before the question, and "Not yet." loses nothing. The entry node `intro_charger` chooses by the table above and jumps to `intro_charger__turn_in` or `station_rest`.
   Delete the scene `intro_charger`, the flag `intro_charger_used` and its lines in `intro_training.rhai`.
4. **The other stations.** Three benches have only the shrine: the barrow tally vault, Slate Water and the Reed Ferry. Give each `after_rest: "station_rest"`, but not the vault: story time must not move while Bob is in the gaol.
   Correct the wording for a bench: "Only a short sit." in place of "Only a quick charge."
5. **The look.** Garrett's dock has four states: dim (before Alice), a steady lamp with a small moon (it can end the day), running (Scout is in the cradle), and a green lamp (a normal station).
   On "Turn in", Scout walks into the cradle and plays `sleep`, the lamp fades, and then `intro_nightfall` starts its black. Now the scene cuts to black from where Scout stands.
   Keep the wake cart apart from it. This is the row on the dock in [act zero](act-zero.md).

Traps:

- `intro_nightfall` starts when the workshop has closed. Do not advance the clock in the question: `world.wait_until` on day 1 passes the raid by. So the first day never shows `station_rest`.
- The raid can start only from `intro_rest_requested`. Garrett's row must stay as a second way to it.
- In co-op the question goes to the player who pressed. One yes ends the day for all, as now.

## Tests

- `one_press_on_the_charger_brings_the_morning_and_the_raid` (`a_journey_over_rooms.rs`) asserts the present behaviour. Rename it: a press and "Turn in for the night." bring them; a press and "Not yet." leave `act0.day`, with full health and a save.
- `the_opening_is_played_to_the_inn.rs` pulls `workshop_overnight_rest`: use the charger and its answer.
- With the map accepted and not delivered, and `intro_recharge_ready` set, the warning names the map.
- Before Alice there is no question. During the raid a press only charges. After the raid it offers the three rests, and "Rest until morning." moves the clock.

**Done when** nobody can start the raid without reading that the day ends, and the same machine is a normal station from the next visit on.
