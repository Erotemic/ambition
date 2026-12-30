# Non-Smash handoff, 2026-12-30

Jon cleared the broad goal. This page is a starting point for the next
assigned task. It does not assign work. Use the [queues](queues/README.md)
and the [December 29 list](playtest-2026-12-29.md) for scope. Some rows
on that list have only verification or art work left.

## What to keep

- Use 2.5D perspective by default. Keep 2D as an option. Use Medium for
  visual checks unless the plan needs a different profile. Verify the
  profile in the log. A build ID alone cannot tell you which renderer,
  settings or local asset files the game used.
- Jon accepted the subtle scenery tint for now. **Shade the copy that does
  nothing. Keep the copy that responds at full contrast.** A remote control
  can refer to a prop by name. A pickup in front of a wall does not make
  the wall usable. See the [two bells](engine/things-are-not-characters.md)
  and `3f2edc80da`. The artist's role in the inspector (`3eb405547f`)
  does not decide what an individual placement does. Jon has not selected a
  second visual cue. Compare it on similar props with different uses.
- For a terminal user, give a local path to visual comparisons. The
  comparison pages under `screenshots/` are local files. Do not rely on
  them in a build or commit the images. Open `screenshots/scenery/index.html`
  for the Medium comparison and `screenshots/rain/index.html` for ten Ultra
  captures. Only the two close views use the latest highlight change.
- Work on the assigned checkout on `main`. Check the submodules before
  interpreting an empty asset directory. Run the producer for a missing
  asset. Inspect target storage before a large build. The bound local
  volume had little free space during this pass.

## Where to resume

1. **[Salt mine](game/salt-mine-trip.md).** Start with the receipts at
   the top of each December 29 section. The earlier single-room layout
   is obsolete. Follow the key, chain, drop, three carrots, bars, wage
   and forest exit. Keep the boss-clear condition for the party and the
   exit. Keep renewal local to the rooms the party left.
   `company_costs_no_time_on_the_road_to_the_seam` plays the same inputs
   twice with the chain open, the boss cleared and the vermin removed.
   It checks pacing. A full run past live enemies remains separate. Check
   defender spacing during a strike and a late arrival at the pit.
   A temporary probe set the boss to cleared and joined the party at
   the mine. Duckworth offered five coins. The dialogue helper timed
   out on that line. Check the wallet and the receipt before and after
   a second talk and a reload. The timeout does not establish a game bug.
   See the [fight measurements](../../dev/ambition_dev_measurements/summaries/slug-carrots-20261230.md).
2. **[Guards](game/guards-and-jail.md).** Use the individual who caused
   the event. The nearest listener can be the other player.
   `the_authority_keeps_the_law` covers this case, witnessed theft,
   payment, resistance, custody and escape. Check release from possession,
   a held item, a second player's clock, forgiveness and a rewind over
   settlement. Keep Mae's bill independent. Do not give Hobford a law.
3. **[Developer requests](engine/ways-to-start-a-system.md).** The host
   request reaches the same command in a visible or headless session
   (`dea3cc12a7`). The inn band, the mayor's handover and table 58008
   responded in integration tests. Still exercise the menu itself with
   a local seat and a remote peer. Rewind over a request and check for one
   effect. Try a missing musician and the other two bands.
4. **[Surface rain](engine/rain-on-sprites.md).** Check a shared view
   and split views on a hardware GPU. Pay attention to the softness of
   composed characters at close zoom. The CPU probe excludes composition
   and draw time. Do not vary a drop's speed with wetness.
5. **[Badely's ship](game/badelys-ship-flies.md).** This pass made no
   changes to the voyage. Start with the single raid room. Put both decks
   and the plank in that room. Check both crossings, the boarding fight,
   the scenes and the return to the ship. The generator is in
   `game/ambition_map_assets/ambition_content/generators/voyage/`.
   Use the LDtk semantic diff before publishing.
6. **[Cast and combat](queues/cast-and-combat.md).** The dog stride and
   turn work is in the renderer. Check a patrol turn under the NPC
   controller. For a new robot, check joint travel and planted feet
   before changing run speed. See [feet that fit the ground](engine/feet-that-fit-the-ground.md).
   Keep the difference between a character, a mount and a prop in
   [Things are not characters](engine/things-are-not-characters.md).

## Regional law and map notes

Read the story pages under `../ambition_story/docs/storylines/` before
changing a story window. The Western references are
`characters/western-sheriff.md`, `worlds/western.md` and
`adventures/western-frontier.md`. For Brackenford use
`worlds/fantasy.md` and `adventures/barrows-and-hobford.md`. For the
castle use `worlds/fascist.md` and `adventures/supreme-leader.md`.

- **Capital** (`778c63b` in the map repository). Keep Crook's existing
  placement windows. After independence Crook stands at the checkpoint
  in the civic hall room. A shop owner can report an unpaid bill when
  it reaches the limit. Payment of the fine must leave the bill intact.
- **Dry Dock** (`bd48b6e`). Main Street has a deputy and a fire bucket.
  The law has no cell. The deputy uses the sheriff sheet at a different
  height. A distinct appearance is still desirable. The Ore Corral
  fight is outside the law. Defeat of Gallus ends enforcement.
- **Alder Arms** (`883e77d`). The original watch warden lives in
  Hobford. The Old Watch on the road is a place. The inn now has a
  warden and a separate guard in the cellar. Both use `dwarf_guard`.
  The innkeeper reports an unpaid bill at eight coins. The watch adds
  a separate six-coin fine. Do not charge for the same damage twice.
  Old Watch has dialogue about sleep. A sleep animation is still open.
  Keep the six schedule marks and the innkeeper's travel brain when
  regenerating. The marks moved to the label layer at the same positions.
- **Castle Godwin** (`3f5fa9f`). Quill is a prisoner. The lever and
  trapdoor remain available. Check the kitchen generator before a full
  rebuild. It enlarged several existing prop boxes beyond the level
  bounds on this checkout. The LDtk entity tool added only the jug to
  the live room. Compare the semantic diff and retain the stair tiles.
- The current schema uses `cell: Some((...))` or no cell. Build tools
  against the same schema as the content. A stale executable can refuse
  the pack before it opens a window.

## Other checks to keep separate

- [Map controls](engine/map-for-keys-and-gamepad.md) are shared by Grid
  and Cube. Check a gamepad and pointer separately. See `269b79d19d`.
- For [the train](game/trains-that-feel-right.md#open-seen-in-play),
  capture the leading engine, light and smoke together before changing
  direction logic. Keep the departure and arrival times with the capture.
- [Conversation facing](engine/people-who-talk-look-at-each-other.md)
  uses the shared body rule. Head motion has its own art requirements.
- Medium and Ultra are different visual checks. Two Medium captures on
  llvmpipe logged `bevy_render::slab_allocator` errors about a copy to
  an unallocated key. Surface rain is off in Medium. No cause was proved.
  Repeat with a current capture tool and check the log as well as the image.

```sh
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene intro_hobford \
  780,1180 /tmp/hobford-storm.png 1280x720 --renderer perspective \
  --weather storm --hour 13 --at-tick 100 --player-at '780,1240@1'
```

## Verification scope

The December pass used filtered tests. The run before the regional laws
passed 698 selected library tests and 21 selected app integration tests.
It included the return of the yardmaster, a challenge with two players,
the developer commands and the rollback schema. The owner tests covered
nested portals, painted page release, walking pickups and trace correction.
The confirmed static review findings are closed. [Review leads](review-coverage.md#leads-for-the-next-review)
remain unconfirmed. These counts do not cover the full workspace or a new
build after the regional changes.

The final run for `05767d7169` passed six app tests before the merge of
the Shift+F11 changes. They cover the four regions above, the choice of
offender with a closer listener and preparation of developer requests.
The regional tests send a hit and use commands after the challenge.
They do not exercise the dialogue menu. A separate Authority test passed
with a save and reload in custody.
