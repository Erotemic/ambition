# Remaining items and code review from Jon's private list

**Source:** `untracked/todo.md`, a private list that is not in Git, as it was on
2026-12-24. **Read against:** `451e517bbd`, and the map and sprite commits that
it pins. **Method:** static. Seven reviewers read the source, the data and the
maps for each entry. Nobody built or ran the game for this page.

This page keeps what the list still asks for, and the defects that the review
found. An entry leaves this page when its work is in the source. When all the
entries are gone, delete the page. The [queues](queues/README.md) select work;
this page does not.

`T<n>` is the line of the entry in Jon's file. `R<n>` is a review finding.
Paths are at the read commit. "Owner" names a page that already has the work.

| Verdict | Parts |
| --- | --- |
| Done in source or data | 160 |
| Partly done | 57 |
| Open | 22 |
| Code is in, only a look, a listen or a device can tell | 71 |
| An idea, a principle or a heading | 22 |
| Replaced by a later decision | 8 |

The list has 297 entries. Some hold more than one ask, so there are 340 parts.

## 1. Code review findings

"Checked" means that a second reader confirmed the code path or the data.
"Traced" means that one reviewer followed it in the source. "Suspected" means
that a step is not confirmed. None was reproduced in a running game.

### High

- **R1. Bob can become impossible to rescue.** (T465, checked)
  `game/ambition_content/assets/data/cutscenes/intro.ron`, scene
  `bob_comes_to_the_bars`. A volume in the gaol starts the scene. Its only
  beats are in a branch for "Bob is held", but the scene sets its seen flag in
  every case. If Scout enters the gaol with the crown key on the first day and
  leaves the King alive, the scene is used up. After the raid Bob stays on his
  cot, out of talk reach, and only his dialogue opens the cell. The main route
  stops. A quick look after the raid can also lose it, because the scene ends
  before Bob arrives (suspected). Direction: start it from a condition, or
  better, do not count a triggered scene as seen when its condition is not met.
- **R2. A provoked NPC is not a foe to the player's targeting.** (T750, checked)
  `crates/ambition_combat/src/extension/targets.rs:78`. `foe_bodies_of` gives
  `combat_relation` a grudge of `None`. A provoked NPC keeps the `Npc` faction
  and holds a grudge, so Contextual Blink, the lightning jump and the seekers
  skip it. Direction: use the grudges in `foe_bodies_of`, not in each move.
- **R3. A crawler goes round the edge of a room and under the map.** (T207,
  T872, code checked) `crates/ambition_platformer2d_core/src/movement/adhesive_crawler.rs:323`.
  At an open room edge the last floor tile ends, and the convex corner step
  seats the body on its outer face. The crawler law reads no room size and no
  loading zone, and its brain is told of no walls. Rooms with a slug and an
  open edge: `intro_woods`, `math_fibonacci_meadow`, `math_fractal_woods`,
  `math_fractal_roots`. Direction: the room border and a loading zone are walls
  for a crawler that no player drives.
- **R4. A provoked flyer toggles flight on every tick.** (T906, checked)
  `crates/ambition_combat/src/brain/smash/mod.rs:332`. This is the winged kobold
  that sprays blue particles. A body that is born flying always reads as in the
  air, so near its foe the brain asks to land on each tick, and each toggle
  throws 12 particles. By their data, `surprise_elemental`, `danger_elemental`,
  `npc_robot_parcel`, `npc_robot_tonic` and `npc_robot_glyph` have the same
  fault. Direction: do not offer the toggle to a body whose own form is free
  flight, and let a character with its own combat profile use it when provoked.

### Medium

- **R5. Filled slopes are one-way lines.** (T694, code checked)
  `crates/ambition_platformer2d_core/src/movement/collision.rs:202`. Only a
  closed `Solid` chain blocks from each side. A `SurfaceChain` with
  `fill: true` looks like earth, but a body that flies or jumps in from the
  side or from below goes through. Seen in `intro_moor`,
  `intro_barrow_cairnfield`, `hobford_east_farm`, `hobford_iron_mine` and some
  `frontier_*` rooms. Direction: lower a filled line as a closed solid.
- **R6. Four boss copies in the Hall give story rewards.** (T231, checked)
  `hall_of_bosses.ldtk`: `gnu_ton_arena`, `flying_spaghetti_monster_arena`,
  `trex_arena` and `overflow_arena` do not set `practice`, and
  `crates/ambition_boss_encounter/src/assembly.rs:405` then drops the story
  ability and weapon. Direction: set the field, and let the Hall test find such
  a room from the data and not from a list typed by hand.
- **R7. NPCs with the `peaceful` kit turn hostile and never attack.** (T29, T133,
  T216, T314, traced) `game/ambition_content/src/character_catalog.rs:90` gives
  every character a provoked mind, and
  `crates/ambition_combat/src/brain/smash/action.rs:141` swings only with a
  melee slot. 260 rows wear `peaceful`. Placed examples: the news board, the
  aliens, Quison, the mine crew, the Hobford bards, `npc_moor_eli`. Direction:
  each row that can be provoked has an attack, or states that it cannot be
  provoked.
- **R8. Mary-O freezes when her fireball or shell hits something far away.**
  (T450, T753, checked)
  `crates/ambition_platformer2d_actor/src/body/damage/mod.rs:762`. The flash
  skips a carried hit, but the freeze does not. Other bodies skip both.
  Direction: one rule for all bodies.
- **R9. Heart of Gold is no stronger than Malice in Smash.** (T787, checked)
  The three `fighters/npc_mallory*.ron` files are the same apart from the id. A
  full Limit changes the art only. Owner of the numbers: Jon or the Smash queue.
- **R10. A death fee and its parcel can reach the next session.** (T329, traced)
  `crates/ambition_platformer2d_runtime/src/death_fee.rs:61`. `DeathFees` is
  only initialised. No session or New Game code resets it, so an old parcel or
  debt can move to a new run.
- **R11. A death parcel is lost on quit, but its fee is saved.** (T329, traced)
  The wallet is saved after the fee, and nothing saves the parcel. This is
  against the "you can get it back" design (Q174).
- **R12. A one-way zone that scene art draws has no warning.** (T210, checked)
  `crates/ambition_render/src/rendering/world.rs:1684` returns before it draws
  the one-way sign. Live case: `math_hotel_spectral_treasury_return`.
- **R13. Bob's sick tint can stay for the rest of the game.** (T638, checked)
  `game/ambition_content/src/presentation/gate_sickness.rs:12`. It ends only on
  the flag that his talk at the inn sets, and the story can go on without that
  talk. Direction: end the look with the sickness.
- **R14. A body with no back view climbs through doors.** (T892, checked)
  `crates/ambition_sim_view/src/passage_view.rs:72`. The fallback for
  `turn_away` and `walk_away` is `climb`. Bob's sheet source has neither row.
  Direction: fall back to `idle_back` and then `walk`, and draw the rows for Bob.
- **R15. Alice names the gaol before anyone knows that Bob is there.** (T894,
  checked) `dialogue/sandbox/intro.yarn:731`. She also says that she will follow
  the thread, and then waits until Scout holds the crown key.
- **R16. Bob follows Scout at 40 px/s over the trestle.** (T888, traced)
  `cutscenes/west.ron:36`. Scout runs at 200. `actor.follow` has no pace of its
  own and does not read the leader's.
- **R17. Overheard talk continues under the pause menu and is drawn over it.**
  (T513, T517, traced) `game/ambition_content/src/overheard.rs:118`. It uses
  `Time`, which the pause menu does not stop, so lines go past unread.
  Conversations already had this fix.
- **R18. Many Hobford talkers do not turn to the player.** (T506, T566, traced)
  A `stand_still` body keeps its facing in a talk
  (`crates/ambition_platformer2d_actor/src/body/talk_spacing.rs:206`), and about
  20 ordinary people in `fantasy.ldtk` use that brain. `TurnToVisitors` exists.
- **R19. A talker always takes the press from a chest or a mount.** (T250,
  traced) `crates/ambition_platformer2d_interaction/src/lib.rs:264`. With an NPC
  beside a chest, the player cannot open the chest. Direction: rank all kinds by
  distance, and use the kind only for a tie.
- **R20. Stings are not loaded before they are needed.** (T190, T761, traced)
  `crates/ambition_platformer2d/src/world_flow/music_preparation.rs:65` omits
  the tracks that a game claims itself, such as the death and flag cues, and
  they are dropped after each use. The death hold is exactly as long as its cue,
  so a late start cuts the end. Worst on the web.
- **R21. Math town music takes 6 s to return after a fight or a talk.** (T745,
  checked) `crates/ambition_platformer2d_audio/src/music/intent.rs:676`. The
  long fade is for a change of the time of day, but the test asks only whether
  the room has a time-of-day track.

### Low

- **R22.** Up that climbs a ladder or a wall, or swims, still counts as "hold Up
  to interact"; only flight is excluded. `control/input_systems.rs:228`. (T159)
- **R23.** The lever `hobford_barrier_lever` is public and opens both outpost
  barriers, so Bob's pass matters only for the lift. It can be a choice. (T577)
- **R24.** The bear's music stop and impact picture depend on one scene id and one
  sound name. A rename loses them with no error. `npc_lives.rs:211`,
  `gate_terminal.rs:186`. (T584, T630)
- **R25.** If the bear misses the dial, the next try starts with the bear already
  in the room. (T593, suspected)
- **R26.** Coulomba can speak in a joint talk between 8 and 10, when her hours
  have not started. `eureka.yarn:71`. (T254, suspected)
- **R27.** The Hall's Gram Reaper room still has the cut wall panels that the
  story room replaced. (T349, checked)
- **R28.** The blast and the halves of a mite are always on the enemy side, also
  for a mite that fights for the player. `body/death_effects.rs:31`, `:186`.
  (T239, T241)
- **R29.** The Hall of Bosses check skips each boss that is not a `PhaseScript`,
  with no failure. Nothing is missed today. (T231)
- **R30.** An area card can be missed in a new session that starts in the same
  area, or when the first load is slow. `area_card.rs:104`. (T229, suspected)
- **R31.** A castle rescue in Mary-O has about 4 s with no music. (T761)
- **R32.** A dead speaker can still hold an overheard talk while the body is in the
  room. `overheard.rs:221`. (T513, suspected)
- **R33.** Fia's three specials still play the explosion sound that was removed from
  grabs. `movesets/fia.ron`. (T789, T865)
- **R34.** Lava pieces in `magical_void_bridge` overlap, so faint seams are
  possible. (T469, suspected)
- **R35.** Two comments in Mary-O's data are now wrong: the flag cue in
  `music_registry.ron`, and the death hold in `room_rules.ron`.

## 2. Work that remains

### Opening, Hobford and the cartographers

- **The gaol needs no keys.** (T894, open) The gaol door is behind the bronze and
  crown seals. Move it before them, keep the cell's own key, and let Alice
  search and stay with Bob before Scout has the crown key (T626). Section 6 of
  [act zero](game/act-zero.md) assumes the present route.
- **Bob was caught while he watched a raven.** (T894, open) No line or bird says so.
- **Companions keep the leader's pace.** (T888, T586, open) A follower has a fixed
  speed. Most journeys walk at 150 and Scout runs at 200. A single traveler also
  does not wait for a player who follows; only a group trip does.
- **Alice and Bob fight on the way.** (T903, partly) This works in rooms marked
  `dangerous`. The fell, the meadows, the farm and the gate clearing are not
  marked, and no test has them on a journey. Near: item 6 of the
  [cast queue](queues/cast-and-combat.md).
- **People who know Scout too soon.** (T543, partly) Only Gordon is left:
  `intro.yarn:1008`.
- **The ridge sign still says Dennis.** (T528) `make_specs.py:529` in the intro
  generator of the map repository, and the built map.
- **Talkers face each other as a rule.** (T506, T566, partly) R18, plus: a third
  speaker does not turn, and a cutscene line turns nobody.
- **Outdoor room edges.** (T549, partly) Pine Ridge (`hobford_ga_viaduct`) has a
  solid column above both side zones. Review the outdoor rooms in Noodle, Math
  Town, the Pirate Port, Dinosaur and History. Owner for Act Zero only:
  ACT0-EDGES.
- **The canyon river is deep only at the fell.** (T611, partly) It is 184 px there
  and 56 px in the falls pool, the narrows, the mill race and the clam banks.
- **The first salt mine gallery is not dark.** (T605, partly) It is part of
  `intro_wake_room`, which has no darkness.
- **Sick people.** (T638, partly) No sick portrait expression, pose or gait. The
  tint names two characters in code.
- **"A Possible Morning" still plays in 11 rooms.** (T374, partly) East farm,
  freight store, lower meadow, eastern pass, western falls, narrows, mill race,
  clam banks, viaduct, cairnfield and mountain pass.
- **A tool that lists doors that a player cannot see.** (T530, open) No check asks
  whether a `SceneArt` door has art or a sign near it. Also list the eight links
  that do not return to the same door, with a reason for each.
- **Scout walks on past the edge of the screen.** (T615, open) The body is held at
  the exit, and nothing draws the walk. A presentation offset and walk clip for
  a held traveler would do it.

### Movement, portals and controls

- **Fit a portal to a flat wall.** (T37, open) Only a slope hit fits the opening.
  On a flat wall a shot close to the floor opens a portal that runs into it.
  `gun_projectile.rs:146` and `cut_adapter.rs:44` need one shared fit.
- **Feet on the ground.** (T692, open) No foot planting or tilt to the slope exists
  for walk and run. Measure the sole height of each frame first.
- **Long bodies on a sliver of floor.** (T1, partly) `Balance` fixes this and is
  opt-in. About 70 `Wide` rows do not have it. Consider it as their default.
  Owner: [collision profiles](engine/environmental-collision-profiles.md).
- **Geometry that moves through a portal.** (T732, open) No code carries a moving
  platform through an opening, and no rule refuses the placement. See question 4.
- **Choose between overlapping targets.** (T250, partly) The nearest target in front
  wins. No key steps through them. A ruling of 2026-07-29 asks for a design
  discussion before a redesign.
- **Slopes left in Hobford.** (T710, partly) `hobford_east_farm`,
  `hobford_iron_mine`, `intro_moor` and `intro_barrow_cairnfield`.

### Bosses, enemies and NPCs

- **Fight kits for every NPC.** (T29, T133, T216, partly) This is R7. Owner: item 6
  of the [cast queue](queues/cast-and-combat.md) and
  [combat quality](game/character-combat-quality.md).
- **The message board fights back.** (T314, partly) Its `slash`, `hit` and `death`
  art exists. It has no attack that uses it.
- **The giant punches with no portal at close range.** (T5, partly) His near arm
  hurts now, but `choose` in `choreography.rs:1385` returns only portal exits.
- **The Surprise Elemental.** (T729, open) It has one attack and no story placement.
  Jon asks for several forms, a small idle that is easy to miss, and growth
  when it attacks.
- **Boss rooms that hold you.** (T672, partly) Ruled in Q190: lock where it makes
  sense. Only `frontier_ore_corral` and `noodly_sanctum` do. Decide for the
  throne, tyrant hall, Gram Reaper, royal tomb, mine lode, GNU-ton, main stage
  and mockingbird sky.
- **Full Stack's speakers move with the music.** (T747, partly) The renderer exposes
  the tracks. No game code drives them.

### Smash and character art

- **Three-quarter view as the standard.** (T797 to T815, partly) Mallory, Eve, Fia,
  Alice, Bob, Oiler and Geppetto are done. What is left:
  - one written standard for Ambition and Smash, with the warning that a move
    with `geometry: Sprite` changes reach when its art changes;
  - residents: `walk_view` is `side` by default and 2 of 369 specs change it, and
    `run` has no such switch;
  - Scout, the polygons, the Director, Performer, Officer, Medic and the other
    hand-rigged fighters;
  - jump and fall, which Jon listed and the
    [Smash quality page](demos/smash-combat-quality.md) keeps in profile;
  - a list of the view of each row for each character (none exists).
- **Grabs.** (T890, partly) For 15 or so fighters `grab_dash` plays the standing
  grab. Owner: the Smash quality page.
- **Transform animations.** (T849, partly) Not found in source: Jeff Hinter's way
  back and the Wolfenstein inugami. Base to Malice in Smash has no beat on purpose.
- **Fia's hand rings while she is ready to fight.** (T908, partly) Only the touched
  look has them all the time.
- **The pool noodle's own swing effect.** (T913, partly) The red shape is gone; it
  now gets the generic pale crescent.
- **The Multi-Armed Bandit's words are mirrored.** (T885, open) It does not publish
  left-facing rows. `one_armed_bandit.py` has the same defect.
- **Victor looks like Ramen Nujan.** (T100, open) Change at least his coat and scarf.
- **The song id `liberated_dinosaur_libertarians`.** (T879, partly) The title is new
  and the id is not. Rename it in the score, its script and the map together.
- **Combat polish and the Smash CPU.** (T119, T791, partly) Open-ended. Owners: the
  Smash quality page, [Eve](engine/eve-combat-presentation.md) and
  [Mallory](engine/mallory-probability-techniques.md).

### Mary-O

- **The Void Star passes through other walkers.** (T184, partly) It has no
  `body_contact`, and three levels place it beside a slop or a snake.

### Rooms, art and interface

- **White overlay on characters in water.** (T448, T496, open) The water tint is
  drawn over bodies (`world.rs:819`) and is the main suspect. Hide it in a
  running game to confirm. Owner: WATER-HIT-LOOK in
  [render, animation and VFX](engine/render-animation-and-vfx.md).
- **Squeezed background in the gorge.** (T397, partly) The spectral wing is fixed.
  Three river bank rows in `prop_sheets.ron` need a `repeat_width`.
- **Terrain dressing and foreground.** (T15, T282, T289, T679, partly) All five parts
  exist. More rooms need them. Owner:
  [environmental composition](game/collision-guided-environmental-composition.md).
- **New math and magic scenery.** (T858, partly) Rooms with no cards: town street,
  tessellation commons, Zeno aqueduct, gate hall, Mobius mine, fractal roots,
  conjectures, Tower of Hanoi, observatory.
- **Oiler's workshop.** (T835, partly) Fia and Oiler are taller, but the camera zoom
  is only 1.1. No audit checks the size of props; the present ones check pixel
  density.
- **Menus in the other games.** (T708, partly) Standalone Smash, Twintrack and the
  pocket apps do not add the video or rebind page.
- **A tool that finds wrong draw order.** (T378, partly) The general rules exist.
  Wrong cases are still found by looking.
- **The Monte Carlo player who stays.** (T21, open) Not started.
- **The packing of 17 squares.** (T31, open) Not started.
- **Math downtown, left of the Towers of Hanoi.** (T738, open) Jon wrote
  "eventually".

## 3. Done in source, not seen in play yet

The code or the art for these is in. They stay here only so that Jon can look
when he plays. They block nothing.

- **Opening and Hobford:** tutorial pace (T521); cart parallax (T547); Garrett's
  injured and death poses (T563); salt mine as a dungeon (T488); Mutton's house
  (T557); general layout polish (T557); Western Falls foreground (T607); sheep
  animation (T463); following Bob to the inn (T586); Bob's walk (T588, T888).
- **Bear and gate:** his fall, impact, music and timing (T593, T630); his part-based
  motion (T595); the damaged dial (T598); Alice and Bob at the rock (T598).
- **Vanity card:** Scout's parts (T609).
- **Movement:** blink stays dissolved (T166); ledge catch and camera (T256); passing
  other people (T523, T524); the dog in the hub basement (T96); talk on the
  giant gnu's back (T92); the shark lift (T225); crouch with the laser (T202).
- **Portals:** backdrop size in the scale lab (T424); the new glow (T736).
- **Bosses:** the trim that marks where you can stand on the giant (T111); the
  inugami chase and fight (T18, T205); hit feel (T332); charge
  distance (T196); Full Stack's idle (T163).
- **Art:** halo and horns (T401, T421); the Head (T406); king cobra (T409); Charley
  Beagle (T649); Geppetto and Clause (T660); patent clerk (T642); Medic's stab
  (T716); rolls (T794); Fia's red effects (T865); Hylbert's walk (T917); robot
  stop (T372); puppy slugs on slopes (T684).
- **Smash:** portal recovery from below each lip (T338).
- **Mary-O:** slop landing sounds (T180); breakable and solid blocks (T186, T391);
  cosmic form (T393); feet under the pipe (T395); course clear times (T761).
- **Sound:** Math town night (T105); battle transitions (T745); music after a death
  (T190: search the log for `music_gap`).
- **Rooms:** platforms that read as platforms (T12); Math town light (T108); player
  highlight (T340); spectral wing seams and sconces (T342); map menu flicker,
  grid and cube (T429, T431); platform poles (T498); Gate Authority signs (T500);
  Noodle scullery hazards (T644); Hall background scale (T714) and spacing
  (T768); Monty's door and goat (T915); rocks on the pass (T743).
- **Needs a Steam Deck:** gate flicker (T151); GNU-ton's punch portal (T35); portal
  cost in the GNU-ton fight (T653); Hall frame rate (T705: start with the
  character wing, which has 444 actors).

## 4. Questions for Jon

None of these stops other work.

1. **R9:** what should Heart of Gold improve in Smash: damage, speed or reach?
2. **T374:** keep the new "A Possible Morning" in the 11 outer rooms, or use the
   goblin music there too?
3. **T577 (R23):** should the public lever open both outpost barriers?
4. **T732:** which portal is c147? The number is a debug label. If the case is a
   moving platform that meets an opening, refuse it or build it?
5. **T743:** which room is "the pass to bradford"? The review read it as the
   Hobford passes.
6. **T701:** right stick click opens Equipment, which is a page of the pause menu.
   Keep it or unbind it?
7. **T463:** should clouded sheep stay clouds after you leave the room?
8. **T865:** base Fia shows a red field while she attacks. You wrote "no aura". Is
   that field acceptable? The entry also ends in the middle of a sentence.
9. **T82:** is there a third blink type, or did you mean the three levels?
10. **T611:** should the whole canyon be deep, or only the fell?

## 5. Replaced or not an ask

- **Replaced by a later decision:** helmets on GNU-ton and the giant (T2; the space
  phase is gone); the gnu's armored transform (T54; Gnu2 is a second giant); two
  presses for a direction blink (T63, Q179); axe and whip stances and their
  placeholders (T83, T85); Down looks before it crouches (T235, Q171); Alice
  gives the map only for the errand (T570); Fia's forms as first listed (T789;
  T851 sets the list).
- **Ideas with nothing started:** cheap image generation with an asset store (T24); a
  beach dimension (T94); cloud sheep as a sequence break (T463); Alice's folding
  pole (T563).

Every other entry of the list is done in source or data.
