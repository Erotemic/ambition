# Act Zero from the workshop to Halfway Siding

**Open production plan.** The
milestone ends when Scout has left Fantasy, can move and save in Western,
and can find Alice and Bob recovering at Halfway Siding. A player should
understand why the three left, why they could not go home directly and
what to do next, even after a long break between sessions.

Use Act Zero here for the opening game experience. The story bible calls
the workshop Act 0 and Hobford Act 1. Keep those names in the bible.
The train, salvage yard, Fia, Western family plot and later bear encounters
belong to later work. Keep independent early travel possible.

Use the [continuity review](act-zero-continuity.md) for the choice paths,
companion travel and performance work. The forest road over Pine Ridge
links the workshop cliff to the meadow above the woods, and is open from the
start. The mountain path crosses the workshop's roof; the yard is open to the
sky under it, so a step off the eave falls past the waterfall into the yard.

## Regenerate the opening reel

Run [`scripts/dev/act_zero_reel.sh`](../../../scripts/dev/act_zero_reel.sh)
after you publish the graphics to the local asset library. On a new checkout,
run `scripts/setup/generated_content.sh` first. Use Bash and FFmpeg with
libx264. Install Xvfb and `xauth` on a Linux host without a display.

The script builds `capture_scene` and records 13 shots at Medium quality.
To reuse a build, set `CAPTURE_SCENE=target/debug/capture_scene` for the
command. Open `target/reels/act-zero/opening.mp4` to review the silent
21-second cut. A failed capture keeps its frames and logs in the printed
directory. The previous movie stays in place.

Edit the `shot` calls in playback order. Each call sets the room, camera
focus, frame count and number of simulation ticks between frames. Use
`player` to follow Scout or give a fixed `x,y` point. The first simulation
tick can vary with room load time. Check the jumps, door explosion and
bear impact after changes to geometry or timing.
The shots use staged inputs and story flags. Use the continuity review
for checks that follow one save through the opening.

## What to read and what to trust

- In the sibling `ambition_story` repository, start at
  `docs/storylines/arcs/opening-handoff.md` and `arcs/main-story.md`
  under the same story directory. Use the D18 map and first night revision,
  `worlds/hobford-valley.md`, `characters/hobford-community.md`,
  `adventures/barrows-and-hobford.md`, `characters/bear.md`,
  `continuity.md` and `progression.md`. Read the relevant character
  profiles and `authoring/approved-examples.md` before writing dialogue.
  This plan uses story revision `89a0e30` and Jon's joint boss and visible <!-- cite-ok: ambition_story commit -->
  dial damage direction. Keep private background knowledge out of the
  player's dialogue and recent log.
- [Level 1](level-1.md) maps the current rooms and facts.
  [Act Zero playtest](act-zero-playtest.md) holds observations, prior
  fixes and focused checks. [Hobford](hobford-polish.md) owns the town.
  Treat the [earlier route report](level-zero-report.md) as historical.
  This page owns the remaining work and the finish criteria.
- Follow [content decisions](../../authoring/content-decisions.md).
  Encounter timings, ally tactics, object designs and camera choices below
  are starting designs. Preserve approved story outcomes. Revise these
  designs when the game shows a clearer way to deliver them.

## Next production pass

Use the following list for the release review. Keep open checks separate
from changes that are in the game.

- **Tools and movement.** Save and retry are in `1fbef78ea6`. Directed
  doors share the passage clock. An edge hold advances the visible stride
  while the body stays safe (`05ced8f855`). The vanity preview loads the
  gifts and uses the same joint blend as play (`9f7c9a8bd7`).
- **Valley and cast.** `2661d090f7` includes the deeper river, clearer
  Falls, darker mine, crow, otter, meadow talk and Scout's fighter controls.
  It also changes the workshop meeting, gaol search and party response to
  a loss. A defeat could leave Bob unable to return from the vault. Alice
  and Bob can now recover from defeat. Keep death possible for the mine party.
- **Departure.** The drop interrupts the score. The impact waits for the
  landing. Each traveler has a separate recovery at the inn (`aabe19eb31`).
  Each dial follows its ring. Dialogue and history show the address
  marks (`2df217cfaa`). The travelers rest at the inn for the hour
  that Alice asks for (`4149e5a1c0`).
- **Navigation.** Alice could walk to the end of the viaduct and wait
  above the road to the woods. The planner now excludes legs through
  room edges (`ae097ae947`). The journey check follows her occurrence
  into the woods while Scout stays in the lane.
- **Review corrections.** A skip let Scout die while the brute still
  had to collect the case. Keep the named cast safe through the pending
  actions. The escort leaves at the start of the retreat. Keep Garrett
  in view until the fade (`c92ae9cb5f`). An open portal takes priority
  over speech inside its opening (`edb64d1d53`). Use the split-party
  reload check below if this order changes.
- **Presentation.** The startup question and the gate list now clear the
  controls on short displays (`f3ea75367c`). Repeated hits could hide
  warnings under speech. Ambition uses a lower chance of a spoken
  reaction. The bear can complete a swipe against a close group
  (`732083be00`).

- **Continuous run, 2026-12-25** (`cd1f11901f`, `act_zero_walk.sh`, route
  `delivery`, Medium, normal travel, game sound). 16 min 23 s from the vanity
  card to a reload at the Lie-Down Inn. The check passes. Inspected in frames,
  one each 8 s, and by its levels; nobody has listened to it or judged its feel.
  A room change is black for 0.15 s at most. The peak is -3.3 dB. An earlier
  run the same day led to these corrections: a dark backing for the money, the
  meadow sign clear of a ledge, the inn's furniture published, and the check's
  reload with the story start.
- **Corrected after that run.** The vertical streaks between the trees of `intro_high_meadow`: the
  game stretches a landform's last row down as ground, and the upland hills and mountains now end in
  one even tone (`_even_foot`, `ground_art`). Another world's landform that shows the same needs the same.

1. Record one continuous run with game sound, ordinary movement, normal
   offscreen travel and time to read. Keep the controls and camera that
   a player uses. Start at the vanity card and finish after a reload at
   the Lie-Down Inn. Mark the time of each stall, missed cue, late asset,
   lost input and unclear turn. Replay the same approaches after changes.
2. Fix passage and meeting behavior below. Use it for Alice's search,
   Bob's independent survey and the mine party. Review the raid and King
   with the starting kit before tuning the joint bear fight.
3. Do the local art, control and wildlife tasks as each area comes up.
   Start the [editor save work](../engine/in-game-room-editing.md#save-and-unsaved-changes)
   before the next large dressing pass. Room changes can proceed independently.
4. Teach the gate symbols before the failure. Review the fall, fight,
   damage, dial and sick travelers as one scene through the inn.
5. Finish the [route review](#route-review) at ordinary speed. Include
   partial help, withheld news, early victory alone and with Bob, a
   postponed crossing and saves during travel. Check the [craft criteria](#craft-review)
   with audio, controller, touch, small screens and lower graphics tiers.
   Keep the control and machinery review in each district.

### Passage and meetings

**Lead.** Keep the safe simulation hold at an open edge. Let the existing
actor view finish the exit. At contact, use the last visible pose, speed
and outward direction to carry the actor past the visible boundary.
Advance the gait with the distance drawn. Keep the whole rig, held items
and effects together. Stop drawing after the last part clears the view.
Keep the camera on the safe side. Do not move collision, create a second
actor, issue another crossing or advance the world to fill a loading delay.

Use the pending crossing identity to keep this motion through a readiness
retry. On success, hand off once to the arrival pose. On cancellation,
bring the view back to the safe body before returning control. Check a
run, a jump, a slow load, a retry and a refusal from both sides. Include
a second observer in the source room. Check for a held pose, moonwalk,
duplicate body, visible snap or fall.

**Lead.** A visible NPC must approach a door, turn, pass through the
opening and step out at the other end. Reuse the same passage stages and
door motion as a controlled body. Keep ordinary open edges distinct.
Follow a traveler, lead them, and watch each side with two rooms live.
Check a blocked threshold and a save between crossings. Offscreen travel
must preserve progress and identity when an observer arrives.

**Workshop.** Keep Alice's call to Garrett. In `intro.yarn`, the call ends
the current exchange. The workshop routine checks both bodies at the desk
before it starts the introduction.
If he is teaching, let him tell Scout they can resume later. Cancel the
active exercise and its prompts. Keep practice available. Let Garrett
walk while Alice waits. Start the shared exchange when he reaches her
and they face each other. Reuse the meeting condition for other speakers.
Do not hold movement in a blocking line that requires movement to finish.
Try a distant idle Garrett, an active jump or attack lesson, Garrett
already beside Alice, a blocked approach and Scout walking away and back.

### Local work in travel order

| Task | Change and review |
|---|---|
| Vanity card | Compare Scout in `preview_vanity_card`, the actual startup sequence and gameplay at the same poses. Trace part pivots, parent transforms, animation time and draw order. Fix the source of the mismatch. Check moving joints and attachments through the entire animation at two sizes. |
| Scout's controls | Remove the Smash Special action from Scout in Ambition. Check input dispatch, bound keys, gamepad, touch buttons, prompts and remapping. A hidden button must not leave a working attack. Keep ordinary Ambition moves and the Smash demo's Special. |
| Crow | Give `crow` a simple routine with the shared animal behaviors. Let it perch, watch, move to another safe perch and react to a nearby disturbance. Check idle behavior, obstruction and return after Scout leaves. |
| Western Falls | Review `hobford_western_falls` in motion from both directions. Move, resize or remove intrusive foreground cards in Scene Composer. Keep the cascade, Scout, bank edges and next landing clear throughout the camera move. Check the saved room after reload. |
| Salt mine | Make the interior substantially darker. Let daylight fall away at the adit. Use pools of light at lamps and work sites. Check the first rat's attack, ledges, return loop and far door at normal brightness and lower graphics tiers. Keep the way out readable. |
| Meadow conversation | Replace the kitchen and moved-house exchange in `meadow_survey` in `data/overheard.ron`. Let Widdershins point out a real local change that Bob can use. Give Bob a response that shows how he works. Keep the mayor's separate cartography joke. Join on each line and check the transition into `intro.yarn` and the history. |
| Canyon | Deepen the actual river beneath the bridge substantially. In `make_specs.py`, `fell()` gives the water only 72 pixels. Lower the bed, extend the water and rock faces, and give the deep channel a visible contrast with the shallows. Keep exits, divers' store, clam rock, pearl and dry salvage shelf usable. Drop in, swim, climb out on each side and return along the upper road. |
| River otter | Give the otters at the gorge and clam banks a response Scout can discover. For example, let one follow a curious approach, dive for a shell, surface and offer a brief interaction. Let it disengage and resume its routine. Check the interaction from land and water without blocking a route. |
| Expedition | Show preparations, useful jobs at the seam and the result back at the Plough. Use the [party review](hobford-polish.md#periodic-adventures) for joining late, leaving, injury, loss and return. |

Qwen4 can take one local task at a time. Start with the meadow dialogue,
Falls composition or mine lighting. Supply the current room or scene,
edit owner and comparison to make. The lead owns changes to the shared
rig, available actions, water traversal, AI, travel and save behavior.

## Order of work

Use the [valley section](hobford-polish.md#valley-geography-review)
and the [open edges](#act0-edges--open-the-full-side-of-continuous-rooms)
to check each change. Keep the [cart](#act0-cart--keep-scout-on-the-cart-in-motion)
in view during [power-on](#act0-power--scouts-picture-and-sound).
Apply the [first-contact review](#act0-names--establish-who-knows-scout)
to each district.

Finish one playable change at a time. Review it in its preceding and
following rooms. Start the art pass with the workshop control and the
dial. They show a repeatable action and lasting damage. Use the
same approach for the remaining objects as each district comes up.

| Order | Deliverable | First proof |
|---|---|---|
| 0 | [Reliable travel and visible arrivals](#0-fix-travel-before-adding-more-traffic) | Leave both buildings on one press and follow Duckworth from the workshop |
| 1 | [Physical controls and visual language](#1-give-every-action-a-physical-object) | Operate the charger and recognize the damaged dial with prompts hidden |
| 2 | [Workshop and first trip](#2-make-the-first-ten-minutes-worth-replaying) | A newcomer can practise, decline, explore and find the way home |
| 3 | [An inhabited valley](#3-give-the-valley-a-geography-and-a-daily-life) | Walk left into the cliff, follow the mine party past the rat and find the way back |
| 4 | [Bob's survey and the first night](#4-let-the-first-day-change-bobs-fate) | Beat the King before dark or leave him alive and see different outcomes |
| 5 | [Raid, loss and recovery](#5-make-the-raid-and-its-aftermath-convincing) | Fight beside Garrett, see the theft and bomb, then find a lead without a last instruction |
| 6 | [Rescue, news and reunion](#6-let-information-and-actual-arrivals-drive-the-reunion) | Reach a voluntary departure in every order, including no captivity |
| 7 | [Joint bear boss and damaged terminal](#7-fight-the-bear-together-and-break-the-dial-on-screen) | All three fight, the fall breaks the machine, the bear escapes alive |
| 8 | [First crossing and final review](#8-cross-and-give-the-player-a-place-to-stop) | Dial SIDING, travel, save, reload and regain control with the correct party |

Review the [route matrix](#route-review) and [craft criteria](#craft-review)
at the start of each task. The [work split](#division-of-work-and-completion)
lists assignments for a smaller model.

### 0. Fix travel before adding more traffic

- **Plough and cottage exits** (`d8f8df7b62`). A change to the destination
  used to cancel the crossing. Keep the request and cover while the game
  prepares the new destination. The [T0 check](../engine/room-transition-loading.md#t0--keep-a-valid-crossing-when-its-destination-changes)
  changes the destination twice during one request.
- **Duckworth at the mail tram** (`6b9d82ade0`, `7518124e0c`). A straight
  path between two levels could put a traveler under the hill. Use the
  body dimensions and the supporting surface for an offscreen sample.
  Run `duckworth_stays_above_the_hill` at the workshop exit to check the [arrival fix](../../systems/live-rooms.md#crossings).
- **Map** (`bcffaaa8f9`, `b3604145e0`). The chart collapsed several exits into one
  line between room centers. Keep each named landing and mark the path
  height. Check `two_passages_on_one_side_keep_their_own_landings`.
  The area title hid the map controls on arrival. Hide the title during
  pause (`9466f5fc28`). Open the map as soon as Scout enters Hobford.

- Walk every required threshold in both intended directions on cold entry,
  immediately after reset, after a save and with a companion nearby.
  Include the workshop edge, both mine entrances, inn, Pine Ridge, gaol and ring.
  Keep one-way exits deliberate. Check where Interact goes when a talker
  stands at a door. Verify cover, focus, camera, footing and return route.
  Keep the gate's explicit dial and subsequent crossing separate.
- Compare the graph with each endpoint in play.
  Trace exit to target, return exit or intentional exception, lock in each
  state, visible mouth and destination label. Inspect links across map
  regions and at different elevations. Show where a door goes without
  revealing an unexplored interior. A reciprocal edge alone proves
  neither a usable exit nor a readable map.

#### ACT0-EDGES — open the full side of continuous rooms

Follow the [level connection rules](../../concepts/level-connections.md).
The open sides use the height above the path for crossings
(`7e3457f331`, `2510895887`). A live traveler aims its center above the
path. An offscreen traveler aims its feet at the path (`3b7b5ba127`).
Alice and Bob can help an ally under attack on the fell, both meadows,
the east farm and the gate road (T903, maps `6bf68c2`). A journey
keeps its destination during a fight. Check that the checkpoint still
stops both travelers until it opens.

T549 covers the open paths in Noodle, Math Town, the port, the ninja
village, Dinosaur and History (maps `490377d`, `84d9ced`, `0a24927`,
`33eed8a`). Keep the ceilings, rock between paths and the sealed
amber vault. Pine Ridge already ends at the shared path limits.
The crossing checks included 60 live trips, the walk through Jean's
house and the mammoth steppe climb.

Keep the following checks for changes to the terrain.

1. Draw the connected terrain in world coordinates. For an open side
   with one destination, remove the artificial dirt wall from collision
   and scenery. Extend the side `EdgeExit` from the path to the top of
   the room. Cover the entire traversable edge in both directions.
   Continue the skyline and ground across it. Keep real ground, cliffs,
   roofs, deliberate barriers and the sides of enclosed rooms.
2. Separate trigger extent from arrival height **before** widening zones.
   In `ambition_platformer2d_world/src/rooms/spawn.rs`, check
   `edge_arrival` against the terrain. A walker must arrive
   with feet on the matching path. Transfer a jumper at the corresponding
   world height with the intended motion and clearance. Check the actual
   body size and destination solids. Give AI an attainable approach and
   landing for a dormant hop when there is no live crossing pose. Check
   `zone_point`, the map connector and camera against the same terrain.
3. The lane's west side leads to both the workshop and the ridge.
   Divide a shared side into unambiguous height ranges at real terrain
   breaks, or split the room. Never stack full-height triggers to
   different rooms. Keep the lower mine entrance aligned with its gallery.
   Keep doors for real thresholds and leave vertical exits distinct.
4. Walk, run, jump at the seam, cross near the apex, fall back through
   and reverse direction. Try a high crossing with a more capable body.
   Follow a CPU traveler. Check one crossing, no head impact against an
   invisible wall, no drop from the zone center, no route change in the
   air, no bounce and no map line to the sky. Check the view from both
   sides with the collision overlay off.

### 1. Give every action a physical object

The wheelworks used to draw a second lever at the axle. A prop can now
supply both the control and the sound of a press (`578a19f5aa`,
`b506c4fbb5`, `96b91722e5`). The bell, handwheel and crank use this setting. The
charger and gate office have their own controls (`f051bd3b24`,
`e6f8aab773`). Check the moving parts and the sound separately.

Review the `Switch` entities in the Fantasy project and the actual
rendered rooms. Include adjacent locks, lifts, shop counters, charge
points and scene controls. For each, identify what the person touches,
what moves, which fact changes and how someone returning later can tell.
Keep the existing interaction logic where it fits. Give each action one
visible control, one focus region and one response. Remove a duplicate
generic lever or bright button if the prop already provides that control.

| Current placement | Art and response to deliver |
|---|---|
| `workshop_overnight_rest` beside `workshop_recharge` | Make the control part of Garrett's charging dock. Connect the cable and cradle. Show unavailable, ready, charging and full. Give the first night a distinct confirmation. Keep the wake cart separate. Plan: [the workshop charger](workshop-charger.md). |
| `hobford_gate_reader` | Done (2026-12-23): the lever is gone. A GA reader (`ga_access_panel`) is a prop with an interaction on it. Its screen is red while the outpost is shut and green when it is open. |
| `hobford_gate_terminal` | Use the triangular console's own press plate. Show intact, impact, damaged idle, freight selection and engaged states. Preserve the hand position and the working part after impact. |
| `barrow_counterweight` and `barrow_sluice` | Inspect the existing gantry and handwheel art. Turn the correct wheel at its axle. Move the corresponding weight or water. Let the player see or hear what opened and trace it back. |
| `intro_freight_yard_fight_again` | Use a platform bell with a rope, swinging clapper and audible ring. Make the repeat encounter an explicit choice. |
| `high_pass_gallery_winch` if reached from this route | Show the crank, drum and taut cable moving the gallery obstruction. |
| Crypt, reward grille, survey checkpoint and inn doors | Show the matching lock, key or pass, bolt travel and usable opening. Make a closed door look different from a painted frontage. |

Use the map generator in
`game/ambition_map_assets/ambition_content/generators/intro/make_specs.py`
for generated placements. Follow the [connection rules](../../concepts/level-connections.md).
Use the sprite renderer's `targets/props/gate_network_props.py` and
`barrow_masonry.py` as starting points. Author reusable parts and pivots.
Publish through the existing asset system. Leave depth cards out of LDtk.
Share the authoritative state between appearance, sound, prompt, collision
and action. A saved state must draw correctly on its first frame without
replaying the action. Keep critical silhouettes visible at every quality.

Before moving on, approach from both sides, jump, use the object twice,
walk away, reload and come back. With text hidden, identify the usable
part and the effect. With sound muted or color absent, identify the state.
With prompts on, check the actual input glyph, legibility and reach.
Compare a wide shot and a close view. Reject sliding labels, floating
supports, competing prompts and a generic switch drawn over finished art.

### 2. Make the first ten minutes worth replaying

The wall slid behind the cart and the waterfall started at the door.
The [fixed wall](../../systems/parallax-backgrounds.md#draw-order-and-camera-movement)
now frames a yard below the cascade. The mine approach uses the full
frames of the roof and stone sections (`c96248d9d4`). Check the door
from both sides and center the camera on each joint under the hill.

1. Enter `intro_wake_room` with a fresh story state. Keep the development
   hub and starter bag available. Provide a repeatable opening start and
   test with the intended abilities and without bonus consumables.
   Preserve Garrett's approved greeting, identity and bow choices.
   Scout has a sword, one jump, jabs, tilts and aerials including pogo
   immediately. Require no projectile, dash, wall climb or double jump.
2. Let Scout move and spend time alone with Garrett. Offer practice once
   with a clear decline and a way back. Let the player land before the
   next jump cue. Give attacks a visible target and hit reaction. Advance
   on the action the player performed. Allow retries and do not talk
   over an unfinished input. Check fast, slow, missed and skipped actions.
3. Stage the cart, writing desk, fiction case, two seats and charger as
   one usable workshop. Alice walks in. Garrett promptly meets her.
   They face one another, turn to include Scout, and resume naturally.
   Start their exchange in view with normal portraits and text while
   Scout can move. Interact joins at the current thought. No repeated
   greeting. Let Alice sit with Garrett only after Scout has engaged
   enough to finish the introduction. Keep a clear path between them.
4. Explain the commission through the visit. Alice cannot send her survey
   from here. Alice gives Scout a local copy on first contact.
   Refusal leaves Scout with the map and no delivery obligation. Keep private discussion
   about Scout's objectives out of sight, captions and history. Give
   Alice and Garrett ordinary things to do while Scout stays.
5. At the meadow let Scout overhear and join Bob and Widdershins the
   same way. Let the mayor recommend the smithy and enjoy his own
   cartography joke. Merge actual survey coverage, add Temper's marker and open
   the upper checkpoint route. Leave unknown interiors blank. Distinguish
   a survey pass from authority to dial. Support a missed meeting and
   later delivery without summoning Bob back to an old mark.
6. On return, or after repeated refusals, finish the visit. Alice walks
   out. Garrett teaches the dock. Before that, no early sleep shortcut,
   checkpoint heal or save. After the lesson let Scout keep exploring.
   The first deliberate charge at the lab starts the night exactly once.
   Later fast charges restore and save. Extended rest is a separate choice.
   The ordinary clock must never decide the raid.

#### ACT0-POWER — Scout's picture and sound

The first wake and `scout_signal_loss` use the scene clock for the
screen and sound (`5a8cb4e23f`, `03554f7c82`, `8bd7f41983`).
Keep signal loss available for a later scene that needs it.

- **First wake only.** Once the lab is ready, start from black. Give
  the old television a relay click, a rising electrical tone and a thin
  line of light that opens vertically into the workshop. Let a little
  rolling scan noise settle into a clear view of Garrett and the cart.
  Bring up room sound as the picture locks. Give the first greeting its
  own quiet beat. Never hide a choice or start reading time under black.
  Trigger this from the first awakening, once per new story. Exclude
  returning to the workshop, ordinary loads, charging and respawning.
- **Loss of consciousness.** Author a separate reusable event for a
  story knockout. Let the image lose sync, break into brief white noise,
  collapse to a line and fade to black with a falling tone, a short
  burst of static and a switch click. End the sound cleanly. Leave the
  next scene in control of recovery. Demonstrate this in a development
  scene now. Do not invent an Act Zero knockout or use this on every hit,
  knockback, death, rest or gate trip.
- Use the camera-local screen pass in `ambition_render`. Inspect
  `screen_effects.rs` and `shaders/screen_effects.wgsl` for noise and
  scanlines. Drive transient shader parameters and authored SFX cues
  from one scene clock. Keep user filters intact. Scope the effect to
  Scout's view. A second viewer must retain control and visibility.
  Keep simulation progress independent of shader availability. Provide
  a simple fade with reduced motion or unavailable effects. Avoid full
  screen flashes, sustained high contrast noise and abrupt volume peaks.
- Check a normal start, immediate skip, pause, reset and reload during
  each effect. Check muted audio and filters on and off. Confirm one
  sound per cue, no repeated intro, no stranded black frame and no
  distortion after the scene. Record the first clear frame and first
  audible word together. Keep the later knockout available independently.

#### ACT0-CART — keep Scout on the cart in motion

The cart and its rails now follow the same camera plane as the rider
(`585847e991`). The render check covers both layers around a rider.

The generator builds `intro_cart` as a stationary one-way platform,
with a separate step and ramp. Check the cart with and without the wake effect. Start a Medium capture with screen effects off. Stand on each
end, walk down the ramp, jump back on, pan past and return from the lane.
Compare Scout's feet, the platform surface, painted bed, ramp joint,
wheels and floor shadow at the extremes of horizontal and vertical travel.
Compare a matching capture with the collision overlay on.

Trace the platform view, sprite pivot, support art, depth and camera
transform. Give every contact point the same projected motion as its
collision surface. Reserve relative motion for parts behind or in front
of that surface that do not touch it. Fix the first transform that drifts.
Do not shift the collision to fit one frame. Recheck with the wake effect
and at a narrow aspect ratio. The cart must stay assembled and grounded
throughout the shot.

#### ACT0-NAMES — establish who knows Scout

Audit first contact across the opening, including optional shops, the
mine, the gaol, the camp and Western arrival. Search Yarn, overheard
exchanges, barks, scene lines, quest text and recent dialogue for the
name, prior acquaintance, knowledge of the errand and news about Garrett.
Check Anvil in `hobford_anvil` before and after an introduction (`d2bdacf404`).
Also try meeting Bob in the crypt before the meadow conversation and
meeting Alice on the road. Treat a match as a lead. Garrett made Scout.
Another person may know the name from a credible earlier introduction.

For each questionable line record the speaker, listener, earliest route
to the line, and how the speaker learned that detail. Distinguish seeing
a robot, knowing a name, recognizing this individual and knowing a private
fact. A stranger can greet Scout without a name. Let a person ask, hear
an introduction, or recognize Scout from a specific prior report. Keep
a familiar variant only when it adds something. Use existing resident
memory and story facts. Store new knowledge only for the individual who
learned it. Do not set a town-wide acquaintance flag on room entry.

Try the shortest route, a skipped introduction, a conversation left
before the name was spoken, a witnessed introduction and a return after
saving. Check a second participant and someone who was out of earshot.
Review both blocking and overheard lines. A portrait label or the
player's history does not give the speaker knowledge. Keep useful clues
available when nobody has introduced Scout.

#### Sound for nonblocking dialogue

**ACT0-VOICE.** Nearby speakers use the dialogue voice rule.
A missing sound leaves the line on screen (`d2bdacf404`, `fd707e7894`). Trace `game/ambition_content/src/overheard.rs` from
`show_overheard_line` through its visible text. Compare
`ambition_dialog/src/systems.rs` and `ambition_cutscene_playback`.
Use the common `ambition_dialog::typewriter_blip` rule for newly
revealed characters, the speaker identity, style and existing
`dialogue_voiceprints.ron` catalog. Share the reveal and audio decision.
Do not add a timer per NPC or emit cues every time the UI draws.

Listen to Alice and Garrett, then Bob and Widdershins, while walking,
jumping and standing still. Check speaker changes, normal and fast text,
muted speech, pausing, leaving earshot, a room change and two listeners.
Respect room and listener scope. One reveal produces one audible stream.
Join in the middle of a line. Keep its place, avoid a second opening
blip and let the next speaker take over cleanly. Reading history, skipping
and resuming a paused line must not replay a burst of old sounds. Verify
the cue stream in simulation and listen to a recorded mix with music on.

### 3. Give the valley a geography and a daily life

Use the [valley review](hobford-polish.md#valley-geography-review)
for every district and interior. Start with Mutton's home and the
report of two Muttons. Fix other weak layouts, prop sizes and staging
as you find them. Compare the results in motion on the return trip.

- **Mountain and woods.** Frame the cave in the vertical wall below the
  workshop. Descend by readable ledges and steps. Show a safe landing,
  the lower forest road and the hollow oak return. Use a natural raised
  forest with climbable branches. Check parallax at the edges of jumps,
  post joints, wet surfaces, frog movement and the difference between
  immersion and damage. Give cloud sheep a readable kinetic response.
- **Meadow and town.** Distinguish the lower public road from the upper
  GA perimeter, freight line, lift and Pine Ridge. Make the triangle gate
  a landmark. Use the creek, mill and streets to lead to a compact upper
  town and inhabited underground downtown. Walk from a home to work,
  the inn, market, forge and back. Check ordinary access to the farm,
  pond, bridge, burial hills, gorge, clam beds and dry refuse shelf.
  Give homes, school, mayor, jeweler and trades recognizable places.
  Keep deeper branches and the proposed second mine outside required travel.
- **People.** Use the household and relationship briefs. Show the effects
  of gate trade in prices, imported goods, housing and short exchanges.
  Let Temper reluctantly sell laser swords alongside useful supplies.
  Show robots at work and charging stations that fit their location.
  Check shopping, purchases, funds, light and health upgrades against the
  actual inventory. At the Drover's Rest (`hobford_plough`), stage meals,
  the upstairs band, the adventurers' small celebration and a playable
  hand of [War](poker-stakes-and-hobford-war.md). Keep the cartographers'
  sleeping arrangements private. Give residents useful work, reactions
  and distinct ways to defend themselves. Preserve free passage in crowds.
- **The mine.** Join Sir Cumference, Caper, Duckworth, Cricket and
  Jean-Claude, ask for one guard, meet the party late, leave or go alone.
  Show a pause for courage at the arch. Let the party attempt the dungeon
  with their own moves, including Caper's fear of spiders, Duckworth's
  cover, Cricket's light and Jean-Claude's kicks. Let mistakes matter.
  Stage a few ordinary enemies, the large Puppy Slug, a sample and a
  modest renewable reward. Light helps. Keep the ground readable without
  a lantern. Show the replenishment state and prevent duplicate unique loot.
  Test the full loop, the guard's return, a setback and the supper account.
- **Independent discoveries.** Keep Eli outside the Barrows. Let Scout
  ignore or clear the eastern camp. Garrett's case is already gone.
  Keep the expert pogo route to the authorization device. Try a known
  classified address from a fresh start, without the errand, first night,
  dash or bear. Do not publish the secret address in a hint or force
  the normal departure onto this route. Keep dash acquisition for later.

#### ACT0-RIVER — restore the river canyon

The [valley section](hobford-polish.md#valley-geography-review)
shows the new route (`aaf7e750ea`, `6c9c59bf6b`). The falls feed the
Narrows, the mill race and the clam banks. Keep the brook and the farm
pond distinct. Check both vertical connections whenever the banks change.

1. Draw a section from the waterfall behind Garrett's workshop east to
   the gorge. Place the upper road, mine, mill, downtown access, bridge,
   banks and lower passages at compatible heights. Show the cascade from
   the opening mountain route and let the player see where it goes.
   Reserve the canyon's space before laying out the mine return loop.
2. Build one legible eastward flow. Continue water level, current cues,
   wet stone, bank shapes and sound across boundaries. Show the race
   driving the wheel and older flood masonry near the mill. Match
   collision, immersion, footing and splash cues to visible water.
   Use authored terrain and water volumes. A fluid simulation is unnecessary.
3. Let residents walk safely between downtown, the mill, Goose's home
   and the working banks. Put the clam beds below the bridge. Show a
   dry refuse shelf with a plausible cave route toward the Barrows.
   Keep waste out of the river and burial plots. Do not open a back
   entrance past the King's locks by accident.
4. Walk down from the bridge and climb back toward both farm and hills.
   Check a return into downtown. With later traversal abilities, follow
   the lower route from waterfall to gorge without going through town.
   Give the early traveler a visible limit and safe return. The ordinary
   upper road remains usable. Test both directions, the map, current,
   camera, rescue after a fall, and arrival after reload. Review a wide
   view at the source, mill and gorge. The same river must be recognizable
   in all three.

#### ACT0-MOUTH — enter the mountain from the side

**Right, down, left.** Walk right out of Garrett's workshop, descend
the exposed face by platforms, then walk left into the mountain. Keep
walking left inside the mine. The lower road continues right to the woods.
A player standing on the lower landing must see both choices at once.

```text
workshop  ──────────► upper landing ──► Pine Ridge
                         ▼
                       ledges
                         ▼
mine interior ◄── mouth ◄── lower landing ──► woods
      ╰───────── deeper return loop ────────► crag in Pine Ridge
```

The lower west edge now enters `intro_salt_adit`. The mine mouth and
the first gallery use side exits (`2510895887`, `6c9c59bf6b`). The far
end is a door on the raised forest's crag. With one jump it is only a way
out. Run `the_mine_opens_at_the_cliff_and_lets_out_in_the_forest` with
`AMBITION_WALK_EVERY_ROOM=1` to walk the six crossings.

The gallery under the workshop uses the `darkness` field on its cave
`LookZone` (T605, maps `2a0fdf6`). Check the lamps and the fade at the
mine mouth. Keep the road and barn outside the dark area.

Route the first gallery left, then down and back toward the woods. Check
world coordinates and map endpoints. Reposition the five rally stops
clear of the crossing. Update the guard, route hints, signs, lights,
spawn and retreat space, encounter order, sample, pogo chimney and
shortcut together. Keep the high road and upper ridge reachable. Inventory
room references, locks, generated ownership and map data before a split.
Compare semantic changes and walk the geometry in both directions.

**Proof.** From a fresh start, complete the descent and walk into the
mine by holding left without Interact. Turn back right through the same
opening, climb to the workshop, and take the public road separately.
Try jumping across the seam, stopping on it, coming out on the crag,
and following a party through in both orders. No hidden door prompt,
turnaround, drop through solids, bounce back or early group entry.
Walk from the lane into the adit and out on the crag in the forest.

#### ACT0-RAT — ordinary danger and real mortality

Sir Cumference could not use his low sweep in defense of the party.
The knight can now use Compass Sweep. The party reacts sooner
(`0ab3944a98`, `26dddcdd02`). In the mine check, the rat bit Duckworth.
The knight killed it without help from Scout. Use the
[home combat review](character-combat-quality.md#the-first-salt-mine-rat)
before tuning the slug or the bear. Keep real deaths possible. A healthy
party should normally handle a lone rat without Scout's help. Keep
injury, retreat, loss and grief distinct from successful completion.

### 4. Let the first day change Bob's fate

The public route opens before the raid. The first win keeps Bob free
even after a rematch (`36a0b281c2`, `13d100799e`). The survey uses actual
arrival facts (`3b0abfaee9`). Check both outcomes when the route changes.

- Give Bob a reason and a way to start his survey even when Scout ignores
  the meeting. Follow him from the outskirts through the hills into
  the dungeon. Let him inspect, fight and make progress while Scout
  follows, overtakes, falls behind or goes elsewhere. Keep a record of
  actual progress. Show a changed approach when he has cleared it.
- Replace the overnight locks with a route Scout can solve with the
  starting kit. Keep one public entrance. Open the other mound shortcuts
  after victory. Make the seals, wheels, bells, ward and crown keys
  distinguishable from the crypt lock. Keep the survey hatch useful to
  Bob. Do not require him to be present for Scout to advance.
- Make the King an approachable boss who enjoys his gadgets, minions and
  peculiar tribute. Teach one threat at a time through pose, sound and
  recovery. Fight solo and beside Bob. Make first victory permanent,
  independently of a repeat fight. Give the bomb bag a readable use and
  test with the development inventory removed from the scenario.
- At first night resolve the King's prior defeat once, including a win
  just before rest. If defeated, keep Bob free and let him return.
  Otherwise imprison him even if Scout accompanied him partway. Use
  the same decision for any pending capture, offscreen staging, search,
  rewards and reload. A safe Bob never needs the rescue key or a second
  copy of himself. Keep the same individual from survey to reunion.

### 5. Make the raid and its aftermath convincing

Use the [raid staging plan](workshop-raid-simulation-and-staging.md) for
body actions, camera, theft and bomb handling. Use Garrett in player-facing
text. Check the quiet workshop first so the loss has a visible cost.

- Alice has left. Show the change of light and the barred door. Let the
  blast breach it. Give raiders different jobs. Show Garrett fighting
  effectively beside Scout. Let attacks interrupt ordinary theft attempts.
  Put the case in view before the raid and show the same case leave its
  resting place in enemy hands. Let Garrett call out about his notes
  while play continues. Account for any other lost equipment.
- When one brute falls, the other throws the last bomb. Show its source,
  trajectory, impact and Garrett's wound, including when Scout stood at
  the far end. Keep the encounter fair. Do not issue a protection goal
  the player cannot fulfill. Allow a short final interaction or silence.
  Garrett gives no dying errand. Avoid a forced response from Scout.
- Leave the workshop changed. Check debris, door collision, absent case,
  Garrett's position, light, music and access to the charger on return.
  Supply a discoverable lead to Alice even if Scout skipped the map.
  Restore from before, during and after the raid. Skip speech, leave at
  the first legal moment and return. No repeated theft, death or night.

### 6. Let information and actual arrivals drive the reunion

Track who knows about Garrett separately from Bob's safety and each
person's location. Alice can hear the news, pause and set out to find an
overdue Bob. Let Scout follow, meet her at the entrance, or continue
alone. Alice follows the survey to the bars as soon as she reaches the Barrow.
The meeting flag comes from her arrival at the gaol.
Let her inspect the lock, try to help and stay with Bob while Scout
seeks the key. Let Scout talk to Alice outside the cell and to Bob through the bars.
If the way is blocked, let Alice work toward the obstruction and resume
when it clears. Check Scout arriving first, bringing the key on arrival,
leaving both there, and loading a save during the search. Let Alice
learn of an early victory or release and change course. If they meet
at the cell, acknowledge that meeting before the walk home.
Give nearby friends an appropriate response. Keep the camp optional.

For a captive Bob, show a credible cell before the King. Permit speech
through the bars. Let the King yield the unique rescue key. Show the key
turn, the lock withdraw and the door clear Bob's path. Keep the approved
cryptographer line, delivered seriously and without commentary. Bob walks
home himself. Let Scout stay in the dungeon.

When both are back, let them greet each other only if they have not met
yet. Let them share the news and react as Garrett's friends. They leave
early to seek help at HQ.
Neither knows a fact just because Scout knows it. When neither has heard,
allow a later report. Keep the offer open after exploration or a reload.

The Plough meeting starts the walk. Scout accepts or defers at the
gate after both arrivals (`36a0b281c2`). Keep the two decisions separate.
Check the late arrival after both cartographers have left the inn.

### 7. Fight the bear together and break the dial on screen

The landing at `gate_dial_impact` breaks the dial (`196cb1803e`).
The damaged console and the freight selector use the same saved
restriction (`8aada99a6d`). A timeout or an exit cannot break the dial.
The gate refuses use during the encounter, even with an existing link
(`f198fea2ae`, `c229d07e58`). The boss display and protection against
a fatal blow apply during the fight (`e195dba25e`).

Alice and Bob were too far away to see the bear. They run through
the open barrier before the fight. Scout could also hit both of them.
Each fighter now joins a side for the duration of the fight
(`ca51e6ab4c`, `728a84a008`). Run `the_party_drives_off_the_bear`
with `--ignored`. Check all three attackers, the survivors, the exit
and the end of the temporary team.

**Open direction for the next pass.** The combat check verifies hits.
Review the joke and the fight separately. Record the live encounter
with music from both approaches. Let the ordinary departure continue
until the shadow interrupts it. Try a short drop in the music, the crash
on contact, a beat for the ruined machine and the companions’ reaction,
then the boss theme as the bear recovers and turns. Tie the cues to
those events. A slow reader, skipped line or late arrival must not start
the music early or play the crash twice. Keep control loss brief.

Show the housing collapse under the bear and reveal the damage as it
moves off. Check the silhouette with effects off. Play the fight once
defensively and once aggressively. The player must see an attack coming,
make a useful dodge or rescue and find a chance to punish the bear.
Check that the team can break out of a pileup and that the bear can
threaten a different fighter. Tune attack choices and recovery before HP.

1. **Stage the departure.** Let the player see the intact dial and learn
   that the intended address leads home. Use the gate office and handle to
   get all three bodies into a reachable arena before combat. Check both
   barrier states and both approaches. After explicit consent, keep the
   dial interaction from racing the encounter. No bear on a routine visit,
   early independent crossing or deferred invitation.
2. **Drop onto the machine.** The fall is abrupt. Give just enough shadow,
   sound and framing to read the danger. The bear lands on the dial device
   in view, buckles the housing and rolls into the arena. Keep an escape
   lane for Scout. Show the bear, contact point and both companions in
   one readable shot. Do not explain the sky fall or use a different bear.
3. **Commit damage at impact.** Use a confirmed contact or an authored
   landing action with a verified end position. Drive the broken prop,
   available addresses, map status, audio and dialogue from the same
   lasting fact. Separate the bear's presence from the intact-dial
   condition in `make_specs.py`. Keep the bear until its departure. Early damage must not remove the boss. If the landing fails,
   recover staging safely. No offscreen smash on a timeout.
4. **Author the damaged machine.** Build on the intact bronze triangle.
   Bend a support, split the key bank, leave the freight selector and
   its cable visibly connected. Animate the crush, brief sparks and
   settling debris. Keep a distinct broken silhouette after the effects
   stop. Align the surviving press plate, prompt and contact area. Make
   the ring itself recognizable and usable. No permanent hit flash.
   Review intact, contact, broken idle, damaged selection and reload
   side by side at normal play size.
5. **Build a boss encounter.** Use the existing boss and combat systems.
   Give the bear a clear opening, readable swipes, a committed rush or
   slam, recovery windows and a retreat at a survival threshold. Let the
   bear change targets in response to threats. Tune damage, reach, hit
   pause, music and camera for three combatants and the starting kit.
   Show a boss health display that resolves when it flees. Avoid a lethal
   final hit, a corpse, repeat loot or a victory speech over an escape.
6. **Give Alice and Bob real jobs.** Use the shared actor, perception,
   movement, ally defense and action selection systems. Start with Alice
   evading the wind-up and striking from the open side. Let Bob intercept
   pressure on an ally and punish recovery. Swap roles when positions
   change. Use moves their kits actually support. Author missing moves,
   poses and contact frames in character content. Neither should idle,
   pile onto Scout, strike friends, pin the bear or win routinely while
   Scout watches. Let them call out in brief nonblocking lines.
7. **Protect continuity without making the fight cosmetic.** Both have
   small health pools and their deaths can persist. Give a hurt ally a
   visible retreat, guard and recovery objective. If necessary use a
   recoverable downed state for this encounter through the normal defeat
   policy. No permanent loss of a required traveler, global immunity,
   silent resurrection or automatic win. On defeat retry from a coherent
   checkpoint. Preserve the encounter phase with the matching dial state.
8. **Resolve and leave.** Show the hurt bear disengage and escape alive
   toward the freight track. Confirm the actual exit. Recover a blocked
   path without making damage depend on departure. Release combat control
   and let the cartographers inspect the damaged dial. Bob identifies the
   surviving freight address. Alice explains why Halfway Siding can get
   them to HQ. Give control back to Scout to dial it.

**Proof.** The existing
[departure test](../../../game/ambition_app/tests/the_cartographers_go_home_by_halfway_siding.rs)
directly damages the bear to exercise retreat. Keep a fast state check,
then play the actual fight without health writes. Observe each ally choose
and land a useful action, the bear respond, and Scout have openings to
act. Try retreating, standing back, burst damage across the threshold,
a wounded ally, a blocked exit and skipping speech. Reload before contact,
after impact, during combat and after escape at supported save points.
If a save is unavailable, verify the actual resume checkpoint instead.
No second impact, intact dial with broken rules, missing boss mid-fight,
duplicate party, or locked controls.

### 8. Cross and give the player a place to stop

Use the [dial and address presentation](gate-network.md#dial-and-address-presentation)
for both the intended trip and the fallback. Explain the lost direct route
at the console. Make SIDING discoverable without a code from outside
the game. Test a wrong address, cancel, leave the precinct, return,
dial correctly, then step through the ring. Dismissing the interface
must not consume the trip. Keep the damaged restriction local to Hobford.

The station ramp blocked the cartographers. Both can now reach
the inn while Scout stays at the station (`7831f11a5c`, `3b7b5ba127`,
`31655cee55`). The arrival check is in `c605e90ca6`.

The inn wall hid the charger. Draw the wall behind the charger
and direct Scout past the last cot (`652681b66d`, `5863e32a37`,
`ab764e3334`). The arrival check now restores both travelers, heals
Scout and checks the new save point (`cccd5ca09d`).

**Gate sickness.** Give affected travelers a readable world pose and
gait. Try a hand against the wall, an unsteady first step and a pause
before walking. Give Alice and Bob sick portrait expressions for the
arrival and recovery lines. Preserve their individual expressions and
mouth motion. Use the same recovery state in the world and dialogue.
Each has a `sick` portrait, and one check of the save selects it and the
pale world tint (`presentation/gate_sickness.rs`).
Check both travelers apart, seated and after reload. Clear the signs
when each recovers. Keep unaffected Scout responsive.

At `frontier_siding_station`, establish a remote Western rail halt through
the view, materials, sound and signage. Keep all three identities and
belongings. Alice and Bob suffer gate sickness again. Scout can act.
Show them finding the Lie-Down Inn at a credible pace. Let Scout follow
or explore. Verify the map, destination knowledge, checkpoint, heal,
save, quit and reload. Regain control with no repeated arrival dialogue
or Fantasy encounter. Stop before the train plot.

## How to accept the opening

### The hour in the valley

The valley's sky follows the day clock, so the raid comes at first light and
residents go to bed after dark. `day_cycle.rs` lists the themes that are
under the sky and how deep the night is in each one. The valley's night is
less deep than the town of the Math dimension, because its art is dark wood
and dark green.

### Route review

Both routes ran from the startup card to a fresh load at the Lie-Down
Inn at Medium quality. The delivery route took 46 crossings. The
rescue-first route took 35. Both used normal travel and allowed time
to read. Both found Alice and Bob at the inn after the reload.
The walks use keyboard input and the `story` start profile: the bag holds
the sword only, and god mode is off, because its Every Item opens each verb.
Flight, the shot, the shield, the roll and the grab are locked there too
([the locks](ability-loadout.md#the-locks-of-a-story-start)). They omit the optional lesson. Check that exercise separately with `intro_training`.

On Linux, select a new directory for each recording. The last command
starts with the party at the gate. It plays the fight with normal damage.

```sh
scripts/dev/act_zero_walk.sh .agent/actzero/delivery delivery
scripts/dev/act_zero_walk.sh .agent/actzero/rescue rescue
scripts/dev/act_zero_walk.sh .agent/actzero/bear bear
```

The recorder (`7c007282b2`, `46e6e19f7d`) uses the game camera, the
native game mix and a 60 Hz clock. It writes `walk.mp4` at 20 frames per
second. Use `video_seconds` in `scenes.tsv` to find each event. The final
reload has no audio. Software rendering can take longer than playback.
The two long recordings led to the corrections above. Use fresh clips
for the revised camera and bear. In the focused fight Scout, Alice and
Bob each struck the bear. The bear struck Scout and escaped alive.

The early King checks passed alone and with Bob. The camp checks
(`20a8ee1356`) kept Scout on the gantry in both directions and cleared
both waves on the ground in a separate run. The mine party returned
after a save and a loss. The split-party check resumed travel with one
cartographer at each end of the gate. Run these checks with the same
content throughout the session.

The rescue check (`3e5df74897`) starts after a partial survey. Bob
remembers the vault at the bars. On reload he finishes the walk home.
Neither cartographer learns of Garrett's death until someone tells them.
The adventurers use the name on the sign, the Drover's Rest. The room
ID remains `hobford_plough`.

The chimney check measured each jump separately. The independent
crossing check (`4c0139806e`) started Scout at the niche, collected the
device and loaded that save at the clearing. Scout dialed a known hidden
address and crossed without starting the raid or the group departure.
This checks access with the device. The device does not impose a new
restriction on other dials.

```sh
cargo test -p ambition_app --test app_it -- --include-ignored the_surveyors_chimney the_mine_traveler
cargo test -p ambition_app --test app_it -- --ignored bob_joins_the_early_fight the_barrow_king_approaches
cargo test -p ambition_app --test app_it -- --ignored the_gantry_passes scout_can_clear_the_freight_yard
cargo test -p ambition_app --test app_it -- --ignored the_freight_party_can_resume duckworth_stays_above
```

Use the [playtest guide](act-zero-playtest.md) and the shipped app. Start from fresh state for each incompatible branch.
Keep ordinary travel speed for the final runs. Cover the following
combinations across the runs. Reuse saves at real decision points.

| Play | Required observation |
|---|---|
| Start fresh, skip the wake shot, reload and return via the lane | Power-on plays only at the first awakening. The cart stays under Scout as the view moves |
| Visit town before introductions and after a witnessed introduction | Greetings and remembered facts reflect what each speaker learned |
| Follow Mutton home with both rooms active, then repeat after unloading the meadow | One shepherd crosses a door that fits him. No copy remains outside or answers from the wrong room |
| Follow the water from the mountain and inspect the gorge from both banks | One eastward river, safe local paths, a visible later route and no compulsory canyon crossing |
| Accept practice and errand, return, recharge, tell Alice first | Survey merges, raid happens once, Alice searches, Bob gets free and hears the news from Alice if needed |
| Skip practice, refuse delivery, leave Bob alone, rescue first | Keep Alice’s map without the delivery task, learn the dock, find the gaol without Alice, report to Bob, see him return and tell Alice |
| Help Bob halfway, leave, withhold news after rescue | Captured at night, signs of earlier progress, no premature departure, later report to either works |
| Beat King alone before night, then repeat beside Bob on a fresh run | No capture, key dependency, false search or crypt joke on either run. Repeat combat cannot change that outcome |
| Ignore the camp, then visit or clear it on another run | No case or mandatory revenge. Return to a coherent town |
| Join the mine trip late, leave, meet again, request a guard separately | Each person can finish a task and continue. Follow across Pine Ridge and walk back out of the inn |
| Postpone at the gate, explore and charge, then accept | Both wait. One joint fight, one damaged machine, one group arrival |
| Visit the precinct early, then use the expert bypass | No forced departure, raid or bear. Normal gate rules apply |
| Interrupt a journey, report, raid, boss or gate operation | Load the last legal save. Recover correct people, custody, doors, map, dialogue, wounds and controls |

Run focused checks as the work changes. Check that each filter matched
the intended tests. Existing entry points cover only part of this table.

```sh
cargo test -p ambition_app --test app_it -- a_changed_destination neighbor_prefetch_prepares_rooms
cargo test -p ambition_app --test app_it -- intro_training alices_reading_reaches_bob a_journey_over_rooms hobford_expedition
cargo test -p ambition_app --test app_it -- the_raid_brute_takes_the_case the_barrow_king_keeps_a_cartographer the_cartographers_go_home_by_halfway_siding
AMBITION_WALK_EVERY_ROOM=1 cargo test -p ambition_app --test app_it -- --ignored the_opening_is_played
```

To record the game mix on Linux, use a new output path. The bear check
stages the party at the gate. Use the opening filter for a longer recording.
Allow time for the build before you start the capture.

```sh
cargo test -p ambition_app --test app_it --no-run
AMBITION_OPENING_AUDIO=1 AMBITION_QUALITY_PROFILE=medium \
  python3 scripts/measure/capture_native_audio.py --out .cache/bear.raw --seconds 240 -- \
  cargo test -p ambition_app --test app_it -- --ignored the_party_drives_off_the_bear --nocapture
```

The short opening check places Scout near exits and speeds up unseen
travel. Use it during editing. For release evidence record which legs
were walked, accelerated, staged or skipped. Update the paths when the
story changes. Keep the assertions about outcomes. The full walk still
needs separate checks for alternate orders and visual quality.

### Craft review

The short landscape display let Select cover the dialogue. The reading
area now shares the space between the thumb controls (`d728d31c80`).
The area name clears during a blocking conversation (`1d65558cc8`).
Garrett's greeting cleared the controls at 640 × 360 and 854 × 393.
The [dial review](gate-network.md#dial-and-address-presentation)
includes the small Hobford display. Use `scripts/dev/act_zero_reel.sh`
for the short Medium review. The reel uses staged shots and has no audio.
It includes the door blast (`5726883765`).
The recorded opening had one power-on cue and four speech sounds
over the music. The mix did not clip.

The two full walks and the short bear recording decoded from start to
finish. The return to the workshop bench keeps Garrett in view through
the fall. Check the revised scene separately from the two long walks.
The input checks used software events for controller input, touch
controls and remapping. The quality checks changed the graphics tier
and checked character identity and page loading. The picture review
used Medium for both walks. Low checks at 768 × 432 showed the mine
signs, rat, damaged dial and meadow landings. Speaker playback, web
loading and checks on physical handheld devices remain open.

- **Picture.** Review Medium captures in motion from both directions at
  normal play size. Include the quiet and damaged workshop, forest jumps,
  Pine Ridge, shop, crowded inn, gaol, all boss encounters, dial and Western arrival.
  Mark the ground, next landing, speaker, threat and usable object in each
  shot. Fix ambiguous silhouettes, mixed art styles, clipping, lighting,
  feet, grips, layering, signs, camera snaps and repeated placeholder art.
  Check lower tiers for loss of critical art. Publish changed art through
  [the asset workflow](../../recipes/adding-an-asset.md).
- **Performance and sound.** Play each scene at reading speed and skip
  speed. Check eye lines, speaker portraits, pauses, talk range, recent
  history and interruption. Listen for footsteps by surface, working
  machinery, combat warnings, quiet after the blast and music transitions.
  Keep warnings audible under music and intelligible with sound off.
  Check cold starts and busy rooms for stalls, delayed art and lost inputs.
- **Control.** Use keyboard, controller, Deck-size display and touch.
  Check prompts, text wrapping, remapping, focus after menus, pause,
  accidental double presses and readable targets. Check web and mobile
  asset loading. Record unavailable hardware checks as open.
- **Judgment.** Review a continuous recording with no debug aids. Where
  does the player lose the route, wait with nothing to do, miss a change,
  or repeat an action without knowing why? Fix the cause and replay the
  approach. Collect a first-time player's reactions when available.
  Continue implementation and review without waiting for Jon to play.

### Division of work and completion

Give Qwen4 one bounded assignment at a time. Good first assignments are
to inventory the controls in one district, trace one pair of door and
map endpoints, capture the same room before and after an action, or
revise one approved prop or dialogue exchange. Supply the room IDs,
generator, art source, trigger, expected states and focused walk. Return
a short list of discrepancies, the focused source edit, the semantic
map diff when applicable and the observed result. No model download,
authoring benchmark or permanent duplicate catalog.

Keep lifecycle recovery, dormant and live arrival, first-night branching,
combat policy, boss staging and final visual direction with the lead.
For each change record the revision, route, result and open defects.
Use short receipts in the relevant owner. Keep clips and investigation
notes outside the queue. Close only after route, visual, sound and control
reviews agree. Distinguish automated results, recorded visual inspection
and actual human feedback. Do not use a passed route as approval of feel.
