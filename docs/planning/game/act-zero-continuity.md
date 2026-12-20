# Review the opening across choices and room changes

Use this work list with [Act Zero](act-zero.md). Run the shipped scenes
without a human operator. Keep the paths short enough to compare on one
screen. A skipped visit must leave a coherent story.

## 1. Record one path through the live game

**Bounded task for Qwen4.** Start in
`game/ambition_app/tests/alices_reading_reaches_bob.rs`. Use the existing
`converse_from` input loop and the dev check in
`tests/dev_checks/the_opening_is_played_to_the_inn.rs`. Start with the
meadow meeting. Put the optional recorder in the test harness. Do not
write a Yarn interpreter or copy conditions from the scripts.

1. At a new line, menu, choice, scene start or scene end, sample the
   simulation tick, room, interaction target, speaker ID, displayed name,
   portrait clip, visible choices and selected label. Keep the last text
   of a line as it appears. Use a line occurrence to distinguish repeats.
   Record overheard lines before the player joins. Mark the handoff.
2. For each participant show the body ID, position, facing, pose, journey
   target and outcome if present. Mark an absent participant. Show changes
   to the map count and the world facts used in this scene. Keep ticks
   for waits and travel. Exclude frame logs and typewriter prefixes.
3. Print a compact table on request. Compare two recorded paths at the
   first different choice and at the next shared scene. On a timeout print
   the last event, movement order and room. Keep the trace local. Use a
   normal assertion for a confirmed gameplay defect.
4. Run the ignored check by full name. For example, use
   `cargo test -p ambition_app --test app_it -- --ignored the_opening_is_played_from_the_cart_to_the_inn`.
   Verify the test name and result. Run the Barrows-first path separately.

| Start and action | Evidence to inspect |
| --- | --- |
| Meet Alice during practice, before Garrett arrives | No distant voice. Garrett leaves the station. Scout can request the lesson again |
| Join at the desk through either person | The speakers turn toward the listener and resume their visit after the choice |
| Ask about the map, decline, then accept on a second visit | No map before acceptance. Exactly one after acceptance and after delivery |
| Approach the survey from both sides | The mayor offers her own answers. The map and survey options show Bob, including after a speaker change |
| Return to the inn and say nothing, then tell Alice | She stays until she hears the news. She searches only if Bob still needs help |
| Rescue Bob first or win before night | No duplicate rescue, false report or second journey |
| Dial SIDING and wait at the station | One body for each companion, with the same identity before and after transit |

## 2. Finish the travel and staging work

**Engine owner.** Record the last successful leg before changing navigation.
Use the route from the gaol to the inn and the route from the inn to the
ring. Compare following the traveler, waiting at the destination, and
leaving the region. Look for repeated changes of target, velocity sign,
ground contact and animation row at the same rock. Fix the first failed
movement or arrival condition in the shared journey code. Do not hide a
stalled live body with offscreen progress.

The station generator in `generators/frontier/make_specs.py` creates new
residents when `intro_departed` becomes true. The lane and meadow use the
inverse condition. Replace both ends together. Extend the journey leg to
use the actual open gate link and the same crossing admission as other
travelers. Hold companions clear of moving terrain until SIDING answers.
Cancel, close and redial before entering. A refused link must leave each
person in the source room with a retryable intention. Persist each crossing
through the normal occurrence record. Remove the station copies only when
the same bodies can reach their inn beds. Check a save before transit,
between travelers and after both arrivals. Include a second listener who
keeps the source room live. Keep the normal station-to-inn walk.

**Level owner after the route is stable.** The mail trams are temporary
playtest shortcuts. Remove them for release. Build a lower meadow with
jumpable steps and a continuous upper road through a staffed GA outpost.
Put a locked wall at each end of the outpost. Bob's survey pass opens both
directions. The player must still walk the road. Keep the lower route open
without the pass. Update the generator, camera, dressing, signs, NPC
routes, map endpoints and tests together. Trace all references to each
removed zone first. Check both approaches with the starting kit.

## 3. Finish the performance pass

**Bounded art tasks.** Check Garrett's grip on both sides through a turn,
strike, idle and injury. Add the draw and return motion at the hand socket
when the combat stance changes. Keep the wrench out of the seated pose.
Give the final face a distinct eye mark. Keep Alice's walking stick until
a seated fold has a clear silhouette. Compare Bob's walk and run to the
distance traveled per planted foot. Both Bob and the bear have part rigs.
Use the renderer's in-between comparison before changing the bear's walk
interpolation. Review the fall from the first visible frame through contact.

**Engine owner.** Use the existing camera, banner, sound and release beats
for a reusable boss entrance. Share the beat sequence at content compile
time if another entrance needs it. Bind the subject by role. Start the
cry on the windup, then return control before the first damaging frame.
Verify a skip, reload and re-entry. Give the bear its own cry and score.
Do not repeat the impact on a later wait. Keep the freight selector lit
while SIDING is active. Check both entrances with the camera at each
edge of the arena and the companions on either side of the impact.
