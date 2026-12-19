# Act Zero workshop and first trip

This is the work order for the [Act Zero playtest](act-zero-playtest.md).
Start with the time that Scout spends with Garrett and Alice. Keep each
change small enough to play on its own. Use the same actor systems for
all three bodies. Keep named choices and lines in the game content.

## Order and owners

| Order | Work | Owner |
| --- | --- | --- |
| 1 | Rest choices and practice prompts | Qwen4 can tune the lines after the first playthrough |
| 2 | Passing other bodies, then journey pace | Larger model on movement. Qwen4 can isolate the fault |
| 3 | Greeting, facing, and joining a conversation | Larger model on the shared behavior. Qwen4 can stage the scene after that |
| 4 | Map, recharge and the night | Larger model on progression. Qwen4 can revise the lines with the facts in place |
| 5 | Recent dialogue | Larger model on delivery and history. Qwen4 can work on the view |
| 6 | Signs and platform supports, then the desk and chairs | Qwen4 on the authoring tasks below |
| 7 | Water and wildlife | Qwen4 on diagnosis and local data fixes |
| Separate | Doors and map endpoints | Qwen4 already owns the audit |

Finish one row before changing the next system. A door that blocks the
route takes priority over set dressing. Give Qwen4 one task below at a
time. Return the first failing example, the command to repeat it and
the before and after evidence. If the fix needs a new shared contract,
stop at the example and pass it to the larger model. Judge the change
by game behavior. Never require a model benchmark or a model download.

## 1. Give Scout time to act

Use `game/ambition_content/assets/dialogue/sandbox/intro.yarn`,
`assets/data/cutscenes/intro.ron` in the same pack, and
`game/ambition_content/rhai/intro_training.rhai`. Keep the wake line
and the option to decline practice. Let Scout ask again. Keep moves
available with or without the lesson.

Check both Garrett menus, including the one after questions at the bench.
His offer to rest must wait until Scout has spoken to Alice. Arrival
alone does not count. Check that Scout can refuse the errand and rest.
The separate charger switch can still start the night. See step 4.

Give one instruction, let Scout act, then respond. Land on LOAD TEST,
miss the bag, then hit it once. Leave time to see the impact. Try an
early jump while Garrett approaches, a late jump, stopping the lesson,
and Alice arriving during practice. If the landing goes unseen while
Garrett walks, separate detection of the action from permission to speak.
Keep the real landing and hit as evidence. A timer cannot pass a lesson.

## 2. Let bodies pass and keep a steady pace

**Qwen4 investigation.** Record the first stalled step for Garrett and
Alice, two Strandbeests and two controlled bodies on level ground.
Find the `strandbeest` forms in `generators/frontier/rail_belt.py` in
the map asset pack.
Repeat with one body alone. Record the desired axis, actual velocity,
ground and wall state, current route leg, conversation hold, and contact
pair. Check both the component and room rules in
`ambition_platformer2d_actor/src/body/actors/update.rs` under `crates/`.
The contact snapshot can be empty. Check talk spacing and occupied
route targets before attributing the stop to Smash.

**Larger model.** Fix the first system that cancels valid movement.
Keep firm contact where a match requests it. Keep damage, walls and
deliberate conversation spacing independent. Show that the pairs can
exchange sides in their rooms and that Smash fighters still resist.
Run `cargo test -p ambition_demo_smash_app` after movement changes.

Then follow Bob across a flat stretch, a jump and a door. Compare the
requested pace, speed and animation at each change. In
`crates/ambition_characters/src/brain/state_machine/`, `roam.rs` selects
the pace and `nav_follower.rs` measures distance to each leg approach.
Check whether Bob slows at every approach. If so, keep the journey
pace through intermediate points. Slow for a necessary manoeuvre or
the final stop. Use the same pace estimate for unseen travel. Preserve
ordinary patrols and short walks. Follow Alice across a room boundary
and check for jumps in position, missed doors and duplicate arrivals.

## 3. Meet Alice at the door

**Larger model.** Use Alice's physical entry to cue Garrett's approach.
The flag `alice_at_the_workshop` records the end of her journey. Waiting
for that flag to start his walk can leave him standing while she crosses
the room. Give him a reachable place on her near side. Resume after a
lesson or a held conversation. Cancel the approach if she leaves.
Keep both bodies present and followable.

Build on [dialogue continuity](../engine/dialogue-continuity.md),
`ambition_conversation::ActiveConversation` and the existing
`body/talk_spacing.rs`. Resolve the speaker and addressee by live
occurrence. Let the pair face each other when they can turn safely.
When either addresses Scout, turn toward Scout. Release the request
on separation, a hit, departure or the end of the exchange. Preserve
movement facing during travel and respect poses that cannot turn.

**Proposed interaction.** Garrett and Alice exchange short public lines
while Scout can move. Use the game's view of the pair for each local
observer. Check visibility when the pair meet and when Scout comes
into view later. Invite Scout once. Keep the invitation available in
talk range after the line ends. Interact on either speaker joins the
same exchange at its next choice. Only the participants take the usual
dialogue hold. Consume the press once. Do not advance the first choice
with it. Keep one record of the exchange across the change of view.

**Qwen4 scene task.** Once these operations exist, use the workshop
marks in `game/ambition_map_assets/ambition_content/generators/intro/make_specs.py`
and the intro scripts. Move the public introduction out of the repeated
errand prompt. Keep `alice_met_scout` tied to direct conversation.
Try Scout already present, returning late, walking past, and joining
mid-line. Re-enter and reload. Check that the greeting and its effects
occur once. Reserve private talk for actual absence. A camera pan or a
second observer leaving the room cannot establish privacy.

## 4. Keep the map and make rest deliberate

Alice gives Scout a digital map to keep even if Scout declines the trip.
Bob adds the survey. Keep the survey pass separate. Check the item,
map access, dialogue, journal and later inn fallback together. Remove
the paper and tracing instructions when the new grant works. Existing
coverage in `alices_reading_reaches_bob.rs` assumes an empty bag until
delivery. Exercise both routes and a reload without a second grant.

Use one story decision for Garrett and the charger. Teach recharge
after the return visit or a clear repeated refusal. Preserve a route
to night without an errand. Give Scout a clear choice before extended
rest. Keep ordinary charging separate. Update the direct switch in
`make_specs.py` and the route in `tests/common/walk.rs` together.
Check Alice walks out before night, the raid starts once, and later
charges do not replay it. Preserve the rescue-first route.

## 5. Let a listener read recent lines

Record a bounded list per listener for the current session. Start at
delivery of a line, before text reveal. Include heard public lines,
joined dialogue, cutscene lines and chosen replies. Omit unseen choices
and private lines. Use the occurrence and line sequence to remove
duplicates from reveal, join and rewind. Keep genuine repeats.
Read the list without executing commands. Clear it on a new session.
Qwen4 can add the read-only list to an existing menu once the data
exists. Show speaker and text. Check scrolling, wrapping and return
to the same choice with keyboard, controller and touch.

## 6. Qwen4 visual tasks

Use the medium quality profile. Confirm it in the log. Compare the same
view at rest, at the top of a jump and after landing. Keep captures out
of Git. Follow the [spatial authoring guide](../../concepts/llm-spatial-authoring-discipline.md).
Edit the producer, regenerate the affected rooms and inspect the
semantic diff. Keep depth cards outside LDtk.

1. Check the gate signs during a real jump. The gate office and fence
   labels now use the panel centres (map assets `9a00e55`). Compare
   `intro_gate_clearing` at camera targets `1240,650` and `1240,510`
   at 960 × 540. Check the order and offsets of both lines. The test
   `sign_lines_keep_their_order_and_position_as_the_camera_rises`
   covers overlapping signs in `ambition_render`.
   If the offset varies, trace the board and label transforms and pass
   the pair to the renderer owner. Fix a constant offset in the shared
   sign helper only after both parts follow the same camera. Check a
   workshop sign and a second viewport size.
2. Find one pole, connector and deck that separate. For generated
   supports, start at `tools/ambition_ldtk_tools/specs/district_kit.py`
   and follow `supports` to `area/structure.py` and the Structure layer.
   Record the parent, anchor, depth, parallax and draw order. Compare
   a good assembly. Make attached pieces inherit the assembly transform
   in the common producer. Preserve intentional foreground overlap.
   Check another room and verify that collision has not moved.
3. Find a writing desk and two seats in the prop catalog. Place them
   within talking distance with a clear approach. Preserve the repair
   bench, raid case, door path, practice block and charger. Move the
   writing mark and references to it together. Check both seated poses,
   facing, standing up and walking away. If poses or props are missing,
   report the missing capability before adding art or a new action.

## 7. Qwen4 wildlife tasks

1. Compare `woods_brook_frog_*` with `millstream_frog_*` and another
   submerged species. Track tint, damage flash, immersion and the water
   layer across entry, idle and exit. Find the first persistent change.
   Verify normal colours in water and that a real hit still flashes.
   Escalate a shared damage or render defect with the frame pair.
2. Check the live brain, disposition, support, movement request and
   displacement. The catalog already assigns `patrol_peaceful` to
   `wild_frog`. Check whether a patrol can start in the brook. Use
   existing movement and rest behavior for suitable animals. Preserve
   peaceful behavior. Watch more than one cycle on land and in water.
   Escalate missing swim or hop support to the movement owner.

## Door audit and final playthrough

Use [room inspection](../engine/room-inspection-and-relocation.md).
Report the source room and zone, target room and arrival, activation,
and return path for each intended pair. Identify deliberate one-way
links separately. A return may use a different zone. Compare map
endpoints with the edge-connected region and room discovery state.
Door-only links can cross regions.

Walk into the salt mine from the lane on a fresh start and after reset.
Turn around and exit without warping. Compare a delayed run. Record
door art, light, selected interaction, prompt, input and crossing result.
Include the landing gap and trace on a failed crossing. A valid link
does not prove a visible door. Keep the map, interaction and transition
findings separate until a trace links them.

Run affected app tests from the repository root. Check the names and
counts. Use the full routes after the progression changes.

```sh
cargo test -p ambition_app --test app_it -- the_creator_answers_each_confirm intro_training a_journey_over_rooms alice_survey_map_reaches_bob
cargo test -p ambition_app --test app_it -- --ignored the_opening_is_played
```

Finish with a fresh playthrough. Check whether Scout has time to try
each action, can see Garrett notice Alice, can join or walk away, and
understands when resting will end the day.
