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

None open.

### Low

- **R23.** The lever `hobford_barrier_lever` is public and opens both outpost
  barriers, so Bob's pass matters only for the lift. It can be a choice. (T577)

## 2. Work that remains

### Opening, Hobford and the cartographers

- **Companions keep the leader's pace.** (T888, T586, partly) A follower
  (`actor.follow`) more than 144 px behind now goes at its leader's top speed, up to
  its own. A single traveler waits and resumes. See the
  [guide routes](engine/leading-the-player.md) for the remaining checks.
- **The canyon river is deep only at the fell.** (T611, partly) It is 184 px there
  and 56 px in the falls pool, the narrows, the mill race and the clam banks.
- **"A Possible Morning" still plays in 11 rooms.** (T374, partly) East farm,
  freight store, lower meadow, eastern pass, western falls, narrows, mill race,
  clam banks, viaduct, cairnfield and mountain pass.
### Movement, portals and controls

- **Geometry that moves through a portal.** (T732, open) No code carries a moving
  platform through an opening, and no rule refuses the placement. See question 4.
- **Choose between overlapping targets.** (T250, partly) The nearest target in front
  wins. No key steps through them. A ruling of 2026-07-29 asks for a design
  discussion before a redesign.

### Bosses, enemies and NPCs

- **Fight kits for every NPC.** (T29, T133, T216, partly) A body with no attack is not provoked now
  (2026-12-25). To let one fight, draw its swing and give its row a kit. Owner: item 6
  of the [cast queue](queues/cast-and-combat.md) and
  [combat quality](game/character-combat-quality.md).

### Smash and character art

- **Three-quarter view as the standard.** (T797 to T815, partly) Mallory, Eve, Fia,
  Alice, Bob, Oiler and Geppetto have individual views. See the
  [shared rules and report](../tools/generated-visual-tools.md#character-views-in-ambition-and-smash).
  Cricket uses `front_3q` for both `walk_view` and `run_view`. The
  sprint stays in profile. The locomotion and landmark checks pass.
  Anvil, Cumference, Goose, Mara, Roan and Sable use both views like
  Cricket (renderer `640e6bf3`). The walk and run review and all six
  quality checks passed.
  Renderer `b0be5c0f` lists the source views for Scout, the polygons,
  Director, Performer, Officer and Medic. The review of idle, walk,
  run, jump and fall showed the same angle for each of these five
  actions on each body. The SVG rigs use one drawing per part.
  Keep the jumps and falls. Add profile drawings for the fast moves.
  Review the other residents in groups.
- **Grabs.** (T890, partly) The three polygon fighters use a running
  grab in both forms (`deddff6f26`, renderer `1f74dd27`). Ramen and Sanic use a
  separate reach (`d99a713922`, renderer `0f29153d`). Dennis and Geppetto
  use the new reach (`ae152e32ba`, renderer `660de1ac`). The 15 sheets
  passed the quality check. The clerk, Stargan, Noether and GNU-ton
  now reach in stride (renderer `0314de47`, `93a86efd`). All four
  sheets passed the quality check. The three oni leader sheets passed
  with a separate reach (renderer `c306b0ea`). Mary-O and the cellular
  automaton reach in stride (renderer `8cdc7c24`, `aa8bbd2f`). All seven
  sheets passed the quality check. Galwah also reaches in stride on
  all six sheets (renderer `76e6c2e1`). The admiral passed the same
  check (renderer `4fbd8e5a`). The robot and the demo duelist use
  the running grab (renderer `72455fc6`). All five sheets and four
  atlas tiers passed. The three goblins use the running reach
  (renderer `3d51ebd9`). Only Oiler still uses the standing grab.
- **Combat polish and the Smash CPU.** (T119, T791, partly) Open-ended. Owners: the
  Smash quality page, [Eve](engine/eve-combat-presentation.md) and
  [Mallory](engine/mallory-probability-techniques.md).

### Rooms, art and interface

- **Terrain dressing and foreground.** (T15, T282, T289, T679, partly) All five parts
  exist. More rooms need them. Owner:
  [environmental composition](game/collision-guided-environmental-composition.md).

### No specification

- **The Monte Carlo player who stays (T21).** Only this title survives
  in `86e30cb29a`. Jon could not recall the request on 2027-01-01.
  Leave it aside until there is an example.

## 3. Done in source, not seen in play yet

- **Math and magic scenery (T858).** The gate hall has its frame and
  banners. Keep the chalk diagrams in Conjectures and the count marks
  behind the disks in the Tower of Hanoi. The telescope pointed at the
  wall. Renderer `ab64fcd8` and map `befab28` open the shutters along
  its axis. The floor and gallery views passed at Medium in perspective.
  The size of the dome was the only change to the room.
- **Transformations (T849).** `451362a4a9` and renderer `e98cbd71` let
  Jeff take the armor off and let Wolfenstein use both arrival rows.
  Both changes passed in the Hall on one body per character. Keep
  the instant switch from base to Malice in Smash.
- **Pause pages (T708).** `ab6d1de6cb` shares Video and Rebind across
  the four standalone hosts. `4596bd93b9` repairs the Twintrack map
  input. Both pages loaded in offscreen Smash and Twintrack. Pocket
  is a provider test fixture. It has no standalone host.
- **Downtown (T738).** Map `eea0cb0` and game `2547688fe9` connect
  the Doubling Exchange to Hanoi. A base kit walk crossed the west
  exit, climbed to all three roofs and returned to the tower.
- **Draw order (T378).** `8d7c956467` reports overlaps that reverse
  source depth. See [the capture check](../tools/asset-inspector.md#check-draw-order).
  Check the image for mistakes that both views share.
- **Surprise Elemental (T729).** Both forms had only a forward attack.
  `6443b93074` adds a paper drop. See
  `a_diver_waits_for_vertical_reach_and_aims_below`. The creature in
  the closet used the drop when Scout stood below its box.

The code or the art for these is in. They stay here only so that Jon can look
when he plays. They block nothing.

- **Opening and Hobford:** tutorial pace (T521); cart parallax (T547); Garrett's
  injured and death poses (T563); salt mine as a dungeon (T488); Mutton's house
  (T557); general layout polish (T557); Western Falls foreground (T607); sheep
  animation (T463); following Bob to the inn (T586); Bob's walk (T588, T888).
- **Gate sickness (T638).** See the [arrival checks](game/act-zero.md) for `ec9ea3f0e5` and `ec842f65e6`.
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

1. **R9:** answered 2026-12-25: more damage. Done.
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

- **Primeval cue (T879).** Renderer `16026bc` and maps `468db66` use
  `liberated_dinosaur_stomp`. The eight room references match the
  published registry. Use `music --registry-only` after a cue rename.
- **Victor (T100).** His blue coat and yellow scarf looked like Ramen
  Nujan's clothes. Renderer `7905ecc7` gives him a burgundy coat,
  brass buttons and a mint scarf. The quality check passed.
- **Bandit lettering (T885).** Both slot cabinets have separate facing
  rows in renderer `6928c78b` and game `1ae120614e`. The left-facing
  One-Armed Bandit reads JACKPOT on the sorting car.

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
