# Small demos

Use [the web build recipe](../../recipes/web-build.md#small-ambition-demos)
to build, serve or inspect a selection. The two demos use the Ambition host.
They have separate output directories. Neither demo is advertised or deployed.

See [web demo readiness](web-demo-readiness.md) for the reported Hotel
problems, proposed fixes and checks for both demos.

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

## How the pieces fit

- `a155d7f28f` adds the selections and the input report. One cutter selects
  the levels and their scenery. The finder follows the room contents, the
  cast, moves, dialogue, cutscenes, encounters and music. It keeps shared
  assets when it cannot assign them to a single room.
- `525e86e61a` uses that selection in the host. The normal start profile
  supplies the room and the bag. A door to a missing room has a lock and no
  transition. The gate network, quest starts and expeditions use the selection.
  The title has one game. A cutscene shows the end card once.
- `012e18694d` packages the demos. The embedded library and the
  server use the same list of logical files. The browser uses Medium or smaller textures. The
  sound bank keeps shared cues and the selected boss cues. The small text
  catalogs keep their names. An omitted character can still be named.
  Look for `slice: no sheet` in the log if such a character enters play.
- `a750043b58` selects the music and equipment before the first request.
  `650ed7e196` shares the prop list with the room loader. This includes
  breakable cases and the rope on the docks. `7fb98c4b71` keeps the
  fallback boss image. `9cd9c33e18` follows a conversation on a prop.
  `41cf476594` follows the contents of a breakable object.
- `3b6096a1de` groups effect parameters in a uniform buffer per material.
  A WebGL2 pipeline at the docks needed 17 buffers. The device allowed 14.
  Use `measure_web.cjs URL OUTPUT --launcher`. Check both visits for missing
  files and renderer shutdown.

## Browser cost

See the [measurement report](../../../dev/ambition_dev_measurements/summaries/small-demos-20261230.md)
for the settings, memory, cache and full game comparison.

| Demo | WASM data | Gzip code | Cold transfer | First room |
| --- | ---: | ---: | ---: | ---: |
| Hotel | 104.01 MB | 51.15 MB | 55.17 MB | 17.2 s |
| Roo | 117.64 MB | 53.26 MB | 69.74 MB | 19.8 s |

The first estimates were 25 and 32 MB on the wire, 15 and 20 MB of static
data and eight seconds to open a room. Both builds exceed those estimates
on this machine. The compressed program alone exceeds each transfer estimate.
Removing the other games saved 1.90 MB of gzip transfer in the Hotel.
Use these measurements to compare the next changes.

## What to check

Use the cutter test for a change to room selection. The on-demand
`dev_checks::small_demos` check enters the rooms, resolves internal exits,
checks the locks and moves the body into the encounter triggers. A transition
check does not show that a player can walk to the exit or win a fight.

For a browser review, try the lift with a large room number, the ballroom,
the haunted wing and the Gram Reaper. For Roo, try the film, the rival's
ship, the Mockingbird and Tad Small. Check the pictures and the music.
Measure the cost of a frame separately from startup.

Keep saves between editions, a public site and loading more regions during
play out of this change. The full web game can use the same dependency
report to load regions on demand.

## Other composition work

- **Declare the dependencies of a room source.** Give each source its address
  domains, template rooms and possible cast. Use the same declaration in the
  game, the map tools and the slice finder. The hotel uses five
  `math_shifting_*` templates outside `math_hotel_*`. The seats of room
  58008 also need the members of a gathering from `npc_lives.ron`.
  Today `room_sources.ron` lists domains and templates in two separate lists.
- **Select a whole world by file when the world is the unit of play.** The
  pattern `pirate_*` also selects `pirate_sky_arena` in `legacy_rooms.ldtk`.
  Use the two world files for Roo. For a future split of a world, give a
  group of rooms a stable name in the world manifest.
- **Give the library a served-only build.** The build script makes both
  `EMBEDDED` and `SERVED` for the web. The full web build wrote a 993 MiB
  intermediate library. Measure the build time and disk space with only the
  requested view. Do not count this intermediate file as browser traffic.
- **Publish the texture limit with the asset selection.** The package tool
  checks for smaller pages. The settings code must know the same limit before
  the first sheet loads and after a settings change. Carry the limit with the
  library so a new host can use the same selection.
- **Give an unavailable exit a reason.** A lock has a condition or a key.
  The name of a loading zone can show the reason for a closed exit, but a
  lock cannot supply a prompt. Let the interaction and map views read one
  optional reason from the lock.
- **Publish the dependencies of a sheet.** A wardrobe publishes many looks
  together. Each look can need the same page of parts. A gate can use a ring
  whose target name differs from its sheet name. Let the publisher state
  which product owns each logical sheet and which pages it shares. This also
  lets the finder separate character art from effects without file suffixes.
- **Give the host a list of startup assets.** The launcher selects a track
  in the host. The finder must also know it. Use the audio profile and the
  title scene as inputs to a common declaration. Include the backgrounds,
  fonts and interface sounds.
- **Validate the selected media before the browser starts.** The full
  package can pass its file audit and then fail when the game reads the
  adaptive music descriptions. Check the embedded view with the same
  content compiler as the game. Distinguish a product that the selection
  omits from a required product that the producer did not make.
- **Identify the art validator by its schema.** A local validator can be
  older than the renderer and reject a current part table. Use the checker
  that the host builds and report the supported schema before a long render.
- **Share a body rig between costumes.** Four robot looks each publish
  almost the same quantity of rig data. Compare their joints, sockets and
  motion data. Give the common data one address. Let each costume name
  its changed parts. Keep each look available when the actor changes form.
- **Load an item image when the item enters play.** The held item manifest
  asks for every image at startup. The slice now supplies a shorter list.
  A common loader could use the equipped items, visible pickups and open
  inventory pages as its inputs. This would also reduce work in the full game.
- **Give sound effects an owner.** The bank can omit the cues of absent
  bosses. Most cues have no link to a move, effect or interaction. Publish
  these links with the cues. This lets a small game select fewer shared sounds.
- **Give a conversation one place in the room data.** A person, a sign
  and a television can all start a conversation. Provide one iterator
  over those starts for the finder and the interaction inspector. The
  finder currently reads both the placement and the LDtk field.
- **Show the effect name in renderer errors.** The docks can open before
  the browser finishes the first effect pipeline. A label such as
  `alpha_blend_mesh_pipeline` cannot identify the effect. The card
  pipelines now give the material type. Use the same labels in the
  graphics diagnostics and show the uniform budget of the device.
- **Hotel renderer check.** `bcc0202543` reserves the lamp handle until a
  standing lamp needs it. An empty mesh caused two copies to unallocated
  slots on entry. Medium perspective went from the square to the courtyard
  and back without a slab error. Keep hidden meshes out of the upload
  queue until they have vertices.
