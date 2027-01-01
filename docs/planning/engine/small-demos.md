# Small demos for the web

**State:** both demos build and play in the host. OPEN: the checks in a browser and the pigeon report. Jon asked for them on
2026-12-29. Do not advertise or deploy them: Jon decides when they are usable.

Use [the web build recipe](../../recipes/web-build.md#small-ambition-demos) to build, serve or inspect a selection. The demos use the
Ambition host and have separate output directories.

## What each demo contains

- [Hylbert's Hotel](../../../game/ambition_content/slices/hylberts_hotel.ron)
  starts in `math_hotel_square`. The 40 rooms include the five templates of
  the shifting wing. The hotel can still make rooms from their numbers.
  Four exits to the rest of the Math dimension have bars. The return from
  the spectral treasury starts the end card.
- [The Adventures of Roo Badely](../../../game/ambition_content/slices/roo_badely.ron)
  starts at `pirate_port_docks`. The 30 rooms include the voyage, the rival
  captains, the Shadow Clan and Tad Small. The two exits to the central hub
  have bars. The local rings can dial each other. Completion of
  `beagle_voyage` starts the end card.

The outer selection sets the title, the entry room, the bag and the end card.
Both bags contain the sword stance. The player keeps control after the card.
The text of each card is provisional.

One cutter selects the levels and their scenery. The finder follows the room contents, cast, moves, dialogue, cutscenes,
encounters and music, and keeps a shared asset when it cannot assign it to one room. The library and the server use the same list of
files. A door to a missing room has a lock and no transition. An omitted character can still be named: look for `slice: no sheet`
in the log if one enters play. The release check compares required scenery, texture sizes, music and lift cues with the library. An
absent file gives no HTTP error, so zero errors in a browser prove nothing.

## Browser cost

See the [measurement report](../../../dev/ambition_dev_measurements/summaries/small-demos-20261230.md)
for the settings, memory, cache and full game comparison.

| Demo | WASM data | Gzip code | Cold transfer | First room |
| --- | ---: | ---: | ---: | ---: |
| Hotel | 104.01 MB | 51.15 MB | 55.17 MB | 17.2 s |
| Roo | 117.64 MB | 53.26 MB | 69.74 MB | 19.8 s |

The compressed program is most of each transfer. Use these numbers to compare the next changes.

## Open

### Recover control after talking to the Homing Pigeon

A player reported a lock after talking to the pigeon in Hotel room `25521`. The demo report has the character, the portraits and the
[dialogue](../../../game/ambition_content/assets/dialogue/sandbox/math.yarn#L611). The cause is unknown. The headless test
`the_pigeon_gives_control_back_after_each_reply` passes, so look at the presentation and the focus first.

1. In Chromium, trace the room instance, speaker, participant, dialogue node, choices and input owner. Compare the simulation with the
   visible panel and the focused choice. `scripts/measure/measure_web.cjs` needs the `playwright` package and a Chromium.
2. Repeat with a delayed portrait. Check whether it blocks the panel.
3. Correct the first point of failure in the shared dialogue, presentation or input. Keep the generated room on the normal conversation path.

### Check both demos in a browser

Use a fresh build, with cold and warm visits. Record the renderer, quality, device and cache state.

- **Picture:** the square, lobby, corridor and spectral wing of the Hotel, in the perspective view at Medium. Roo's docks, the tavern film
  and the voyage. An absent required layer or cue names its owner.
- **Sound:** follow the [browser audio check](../../recipes/web-audio-manual-test.md), with blocked audio, slow downloads, a full lift trip
  (the start and stop of the motor, one chime) and a room change. The current track continues until its replacement is ready. One run had
  a gap of 11.6 s. If the sound is distorted, look at audio scheduling and underruns before you preload more.
- **Controls:** change between keyboard, gamepad and touch in play. Rebind an action. The shown action and the real input agree at the lift,
  in the pigeon conversation and after it.
- Measure the time to control apart from the time to audible sound.

### A library build with only the served view

The build script (`embed_library_selection`) makes both `EMBEDDED` and `SERVED`. The full web build wrote an intermediate library of
993 MiB. Measure the build time and disk space with only the requested view.

### Smaller parts

- **Declare the dependencies of a room source once:** its address domains, template rooms and possible cast, for the game, the map tools
  and the slice finder. The seats of room 58008 also need the members of a gathering from `npc_lives.ron`.
- **Publish the texture limit with the asset selection**, before the first sheet loads.
- **Give an unavailable exit a reason.** A lock cannot supply a prompt. The interaction and map views can read one optional reason from it.
- **Load an item image when the item enters play.** The held item manifest asks for each image at startup.
- **Publish which product owns each logical sheet**, and the links between sound cues and their moves, effects or interactions. The finder
  can then leave out more.
- **Validate the selected media with the content compiler of the game** before the browser starts.
- **Show the effect name in renderer errors**, with the uniform budget of the device.

## What to check after a change

Use the cutter test for a change to room selection. The on-demand `dev_checks::small_demos` check enters the rooms, resolves internal
exits, checks the locks and moves the body into the encounter triggers. It does not show that a player can walk to the exit or win a
fight.

Not part of this work: saves between editions, a public site, and loading more regions during play.
