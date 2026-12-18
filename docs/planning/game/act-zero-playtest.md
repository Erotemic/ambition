# Act Zero: human playtest revision

**State:** open. Maintainer playtest, 2026-12-13. The user played the opening and
reported the defects below. The available source snapshot is `038930e96991`
plus the dialogue overlays. The current local build may be ahead of it. Inspect
the actual checkout, especially autonomous travel changes, before a fix.

This is the focused owner for the open Act Zero revision. The earlier
[Level Zero report](level-zero-report.md) describes automated route results,
not the current human experience. The [content decisions](../../authoring/content-decisions.md)
registry states what to preserve and what is freely revisable. Do not use the
older report as approval of geometry, sprite assignments or rewards.

## Valley rebuild order

Use the opening handoff, valley plan, sketches, and household baseline in the
story repository. Use the current content decisions for properties the
maintainer approved. Finish at the first playable arrival at Halfway Siding.

1. Connect the western workshop, woodland, lower meadow, town, farm, bridge,
   and Barrows. Add an upper meadow approach to the GA gate. Give downtown a
   pedestrian route to the mill and surface. Keep one public Barrows entrance.
2. Play the opening, rescue, reunion, and gate departure on these routes. Check
   Bob's arrival before the invitation. Check both orders of rescue and news,
   and load a save during travel. Keep the optional errand and side paths usable.
3. Connect residents to homes, work, and public places. Keep the inn's arrival,
   table, and seat names. Add a pond visit, keep the repair job, and give the
   party a modest mine trip with a visible activity and a return.
4. Play from a fresh save with normal inputs. Check travel in both directions
   with the opening abilities. Review traversal, story scenes, and daily life
   at Medium quality. Fix failures on the main route first.

## P0: rescue-to-reunion blocker (ACT0-REUNION)

**Observed:** The maintainer freed Bob, but Bob did not reunite with Alice.
The story could not progress. The exact save, room and source revision are not
available. This is a reported softlock, not a diagnosed cause.

**Next action:** Reproduce against the current game, not only a synthetic room
jump. Inspect the rescue scene `intro_bob_freed`, dialogue node `bob_crypt`,
actor travel/departure requests, occurrence persistence, and the current
placement conditions for the cartographers. In the older snapshot, the rescue
sets `bob_freed` after `actor.exit_through` and a wait that can also end on a
walk failure or refusal. This does not establish the root cause of the new
build. Do not conflate that flag with arrival. Use the autonomous travel work
rather than reintroducing a teleport to repair the story.

**Acceptance:** Observe Bob freed, leaving, traveling, arriving, and reuniting
with Alice. A completed rescue is not a completed reunion. If navigation
fails, make a recoverable retry or a truthful diagnostic; no progression flag
may claim arrival without its actual completion. Both know about the death
before arranging the trip to HQ. No mandatory escort. The player can complete
other rooms, save/load, and return later. Exercise Alice-first, Bob-first,
key-first, and rescue-without-news routes; report the news after reunion on
the latter route. Check live actor identities/positions and absence of
duplicates, not only flags. Run the existing
`the_barrow_king_keeps_a_cartographer` cases and the full-route checks with real
inputs. Include at least one end-to-end run that does not teleport or set
progression flags from the test harness. Record the first failing transition,
root cause and fix; verify on a human-playable build. Do not call this closed
merely because an old test passed.

## P1: level geography and encounter presentation

| Item | Next action and acceptance |
|---|---|
| ACT0-GATE | Make the gate precinct an identifiable GA installation separate from Hobford. Build a geographic transition, perimeter and service infrastructure. Provide a flat open arena with room for the falling-bear fight. Preserve usable independent Barrows access; the gate and barrier must not block that route. Test approach, return, bear fight and actual gate use. |
| ACT0-WOODS | Repair the ground plane and reconsider traversability, landings and camera. Retain wild frogs in the brook, not necessarily at the same coordinates. Review play-scale captures and traverse in both directions with the intended kit. |
| ACT0-BARROW-ACCESS | Inspect all existing external entrances. Leave one ordinary first entrance; only open other exterior shortcuts after dungeon completion. Test both early and post-completion traversal from both sides; avoid softlocks on reload. |
| ACT0-CONFINEMENT | Replace the unsatisfactory cage. Prefer Bob in a room before the Barrow King. Provide a clear key/lock interaction and a physical exit for Bob. Preserve the approved cryptographer joke, not current geometry. Keep a coherent early encounter order and the optional route choices. Integrate with ACT0-REUNION. |
| ACT0-CHESTS | Audit all current chest contents and placements as placeholders, not canon. Delete, move, or replace based on play value and visual clarity. Preserve access to required abilities/keys by their function, not their current chest. Check return routes and reward persistence. |

Edit canonical map sources in `game/ambition_map_assets` rather than an
exported LDtk copy. The snapshot did not contain that submodule's room files.
Use its current worktree and the existing level connection/validation rules.
Make executive decisions about geometry; do not postpone improvements merely
because old automated paths work. Keep the scope of the current autonomous
navigation campaign in mind and coordinate edits to shared room content.

## P2: dialogue, creatures and character assets

| Item | Next action and acceptance |
|---|---|
| ACT0-FROG-INTERACT | Keep the wild frogs. On ordinary interact they produce one short nonblocking `Ribbit` bubble. No Yarn menu, no player lock. Source implementation: the catalog `barks.on_interact` pool enables a short reply through the normal Talk selection, including bodies without conversation payloads. Explicit dialogue nodes take precedence. Explicitly peaceful placements without a provoked policy start passive instead of acquiring hostile targets. Verify repeated interactions, player movement and room changes in the current build. |
| ACT0-FROG-HIT | Frogs currently do not visibly react when struck (maintainer report). The peaceful-hit stimulus now reads an explicit `barks.on_hit` pool even without a conversation payload; the wild frog authors `Ribbit!`. Verify contact, flash and physical reaction separately from water rendering, on dry ground and in water. No new damage or retaliation behavior. |
| ACT0-CAST | Gherkin: friendly goblin look, not pink-eyed hostile one. Eli: small Barrow Boy ghost, not merchant. Duckworth: distinct from Richard Duckling. Widdershins: keep badger, add top hat. Cricket: reused Wizard of Odds is unaudited, revisit. Inspect sprite renderer source and generated manifests. Author or select appropriate assets, verify at play scale and retain actor abilities/defensive behavior. Do not assign another arbitrary placeholder to close the issue. |

In progress (2026-12-14), each still waiting for a person's play:

- ACT0-CONFINEMENT: Bob is in a barred cell in the king's gaol
  (`intro_barrow_gaol`), an interior whose door is in the tally vault past
  the crown seal: a room before the king, not his arena. The key is still
  the king's (with his grave goods); with it, Bob's talk opens the cell, he
  thanks Scout, makes the joke and walks out by the door and home. The
  checkpoint of the rescue is the gaol. Bob waits by his cot and comes to
  the bars when Scout comes near (`bob_comes_to_the_bars`). Told about
  Garrett in the cell, he asks Scout to get him out, to go to Alice and HQ.
  The rescue holds Scout only for its talk: it held the room until Bob was
  out of the gaol (up to 15 s; all of it when he stopped to fight the
  gaol's vermin), and Scout could not move. A body on its way does not
  join a fight (rally).
- ACT0-BARROW-ACCESS: the King's Barrow on the moor is the one way in. The
  cairnfield's two mound doors (votive, watch) are barred from both sides
  (`door_locks.ron`) until the king falls; then they are shortcuts.
- ACT0-GATE: the office and the barrier are 320 west, so the Gate
  Authority's precinct (barrier to the freight track) is flat and about 990
  wide. A wire fence with the Authority's notice, a floodlight and the
  ring's power cabinet mark it. The bear now fights: it lands in the
  precinct just past the barrier, goes for Scout (heavy swipes, 3 damage,
  armored while it rears, poise 3 so a jab does not stagger it, 16 health) and runs off down the freight track
  at half health, over the dial (`intro_bear_runs`). Landed on the dial,
  530 from Scout at the talk, it did not come for Scout: it stood still. Alice and Bob do not
  join in (their health is 4, and a death keeps): a provisional choice.
  The barrier still stands across the road, and its lever is on the road's
  side, so the way to the Barrows stays open.
- The wait at the gate: after the rescue, Bob walked home to the Plough
  (14 rooms) and then both cartographers walked back to the gate (4 more),
  while Scout walked 6 rooms to the gate and waited minutes there. Now,
  when Scout tells Alice about Garrett before Bob is free, she goes to
  wait for Bob at the gate clearing ("He'll come back that way"). Freed,
  Bob walks toward home and meets her there (`intro_reunion_at_the_gate`),
  about as far as Scout walks. When Alice did not hear the news first,
  Bob still goes home to the Plough, and the long wait stays on that route.
- ACT0-WOODS (the canopy only): the canopy ledges were planks in the sky.
  They are now the rangers' high walk: decks on posts (Supports), like the
  goblins' lookout beside them. The posts in the gully stand in the brook.
  Collision did not change. The published art has no forest boughs yet
  (`fantasy_forest_*` is not in the art publication); when it is, branches
  can replace some decks. The ground plane, the landings and the camera
  are not yet reviewed.
- ACT0-CHESTS (first step): of the 18 chests the intro generator
  (`generators/intro/make_specs.py`) places, 17 hold coins and 1 holds a
  key (the crown key), and there was nothing in Hobford to buy with coins. Tuppence, the
  Hobford trader, now sells health cells (10 coins) and quarry bombs (6
  coins). Dev check: `tuppence_sells_a_health_cell_for_coins`. Each Act
  Zero chest was captured at play scale (the yard's locked case, the
  meadow's crow's nest, the woods' magpie's hoard, the votive bowl, the
  watch's lamp fund, the king's grave goods, the crown key casket, the
  bone choir's two, the cistern warden's box): each reads as a chest on a
  plinth, ledge or shrine with its label. The crow's nest's bough (and the
  lane oak's, with its coin) stopped short of the trunk; both now reach
  it. The coin amounts are unchanged.

ACT0-CAST (2026-12-14): the residents wear the looks the
renderer authored for them (renderer commit `e74265ee`), now published and
named in the catalog: Gherkin `hobford_gherkin` (a friendly goblin, no
blade), Eli `barrow_boy` (a small ghost boy), Duckworth
`hobford_duckworth`, Widdershins `hobford_widdershins` (the badger in a top
hat). Captured at play scale on the street and the moor; Gherkin and
Widdershins still strike back (`hobfords_residents_defend_themselves_when_struck`).
Cricket, who wore the reused Wizard of Odds, has her own chargen look
(renderer `f87dc079`, `data/townsfolk/hobford_cricket.chargen.yaml`): the
adventurers' young wizard in a short green robe, a pointed hat and boots.
All five were captured at play scale (Cricket and Duckworth in the inn).

Civilian defense (the handoff's "each resident can defend themselves",
2026-12-14): the Hobford and valley residents have a provoked mind
(`hobford_civilian_defender`: a short, reluctant fight near home). Struck
past their patience, they turn on the attacker and swing back. Residents
whose look's kit had no strike of its own (Gordon, Purl, Kit, Jean-Claude,
Goose, Widdershins, Cricket) swing with `bare_hands` or `striker_swipe`,
existing kits, until they get their own (the handoff's pan, crook, hoe, cane
and so on). The dev check `hobfords_residents_defend_themselves_when_struck`
strikes each resident on the street: all seven turn and land a swing.
Alice and Bob are not in it: they do not fight back (a death keeps).

ACT0-FROG-INTERACT and ACT0-FROG-HIT (2026-12-14): in the shipped woods
the brook frogs were built hostile, so Interact offered them nothing. The
spawn rule started a peaceful placement passive only when its character
had no provoked policy, and the content provider gives every Ambition
character a default one (`provoked_combatant`). Now an explicitly peaceful
placement starts peaceful: passive without a provoked policy, and with one
it is an NPC that turns when struck past its patience (a peaceful body in
the Enemy faction took the player as its target at once). A limb its host
gave a faction keeps its old build. The dev check
`the_brook_frogs_ribbit_when_spoken_to_and_when_struck` walks Scout into
the brook: two Interacts give two `Ribbit` bubbles, no talk and no hold,
Scout walks on, and a strike lands and gets `Ribbit!`.

Done (2026-12-14): ACT0-DIALOGUE (the dying direction, the faerie and Eli
lines, the claim about Bob, HQ; Eli now speaks as a small ghost, not a
seller) and ACT0-INN-NAME (the inn's sign reads The Drover's Rest; the
cartographers say "the inn"; the room ID `hobford_plough` is kept).

## Art publication in the shared checkout (2026-12-14)

Captures in this checkout showed the Act Zero rooms without their composed
scenery: of the 160 SceneryCard kinds in the `intro_*` and `hobford*`
rooms, 151 were not in the local art publication
(`game/ambition_content_library/generated/art_publication`, not tracked,
last written 2026-12-11), so the woods had no trees. They are now
published here (one `scripts/regen/sprites.sh --target ...` run of the 151
targets, from the renderer's `origin/main`, `81511442`). The woods, the
meadow and the cairnfield show their scenery in captures.

The superproject pinned the sprite renderer at `2975c676`, which was not on
the renderer's origin; it now pins `f87dc079` (the renderer's origin/main,
with Cricket). Another checkout must publish the same targets before a
playtest, or its rooms will look bare.

## Independent engine defects (not new Act Zero prerequisites)

- [LEDGE-REACH](../engine/unified-movement-kernel.md#ledge-reach--reported-excessive-acquisition): too much ledge acquisition leeway. Review physical reach, not just animation.
- [WATER-HIT-LOOK](../engine/render-animation-and-vfx.md#water-hit-look--reported-immersion-visual-defect): damage-like visual applied to submerged entities. Longstanding, nonblocking report; diagnose separately.

## Closure

The previous build was functional by automated routes but the human playtest
was underwhelming. Verify actual traversal, spatial coherence, dialogue and
pacing. Keep the confirmed successes while revising bad implementation details.
When a patch addresses an item, re-measure on the live build and retire the
queue entry only after its acceptance evidence exists. Report untested branches
and remaining defects. Do not infer human approval from automated checks.
