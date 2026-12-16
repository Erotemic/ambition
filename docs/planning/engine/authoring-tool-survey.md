# Authoring tool survey

Survey date: 2026-12-15. Source checked at `ccaad64d58`. The survey covers
the tools a game author uses to find, inspect, change, or publish content.
The linked tool guides give the commands for each operation.

| Tool | Inspect and preview | Edit | Publish |
| --- | --- | --- | --- |
| [Asset Inspector](../../../tools/ambition_editor/README.md) | Search current packs, assets, uses, source files, generation state, rooms, and reviews. Play published animation and audio. Inspect rooms on a world map. | Save reviews, reference tags, cast roles, and room music. | The preflight CLI can generate missing products through their owners. |
| [Scene Composer](../../../tools/ambition_editor/SCENE_AUTHORING.md) | Inspect source art, card placement, depth, and contacts. Show placed scenery and collision for a room. | Place, move, snap, and save cards in a study. The room view reads LDtk. | The LDtk scenery command applies a saved study to a room. |
| [LDtk and the LDtk tools](../../../tools/ambition_ldtk_tools/README.md) | Inspect room layout, entities, surfaces, links, and semantic differences. Draw room maps and collision views. | Edit the source in LDtk, or use semantic commands to plan, validate, and apply edits. | The game loads LDtk source. The scenery command writes the room's cards in that source. |
| [Chargen Studio](../../../tools/ambition_sprite2d_renderer/README.md) | Inspect live character views, expressions, sweeps, crowds, and source poses. | Change character parameters in a draft and export a spec. | The sprite renderer publishes sheets and metadata from authored sources. |
| [Godot pose editor](../../../tools/ambition_sprite2d_renderer/godot/pose_editor/README.md) | Inspect generated SVG rigs, poses, and native animation tracks. | Pose bones and change keys. Export changes and apply them to the Ambition motion library with the owner CLI. | The sprite renderer publishes the result. |
| [Moveset Inspector](../../../tools/ambition_moveset_inspector/README.md) | Inspect published move geometry, timing, hit regions, and recorded gameplay takes. | Save move reviews and prepare tuning proposals. | Move sources and game preparation own the applied values. Reports are review products. |
| [Music Review](../../../tools/ambition_music_renderer/README.md#interactive-authoring-tools) | Compare score renders, diagnostics, ratings, and versions. | Save review records and invoke owner render actions. | MusicIR commands publish the selected render. |
| [Stem Lab and Instrument Inspector](../../../tools/ambition_music_renderer/README.md#standalone-stem-lab) | Audition stems, note timelines, instruments, and effects. | Mix stems across renders for audition. Edit instrument probes and export YAML fragments. | Score sources and the music renderer own publication. |
| [SFX renderer](../../../tools/ambition_sfx_renderer/README.md#editing--auditioning-cues) | Inspect the cue source and render manifest. Audition the result. | Edit SFXIR YAML and render a new preview. | The audio build installs the sound bank. |
| [Sprite and scenery renderers](../../tools/generated-visual-tools.md) | Inspect target inputs, selected bundles, sheets, and review renders. | Edit the generator source or the registered spec. | The generation scripts publish selected runtime products. |
| [Runtime captures](../../recipes/headless-room-verification.md) | Capture the game's render, live room state, art selection, and playable behavior. | Set up a capture with an input script. | Capture files are review products. |
| [ECS architecture browser](../../../tools/ecs_architecture_browser/README.md) | Browse generated systems, components, usages, and source locations. | — | Builds an offline report for developers. |

The [Worldbuilding Lab](../../../tools/experimental/ambition_worldbuilding_lab/README.md)
compares theme and dimension proposals in an offline catalog. Keep it as a
planning tool. Use the Inspector to browse the current worlds and rooms.
The [procedural fit experiment](../../../tools/experimental/ambition_procedural_fit/README.md),
[Sprite3D experiment](../../../tools/experimental/ambition_sprite3d_renderer/README.md),
and robot component tool produce art studies and rig drafts. Use the registered
sprite renderer to publish character assets.

## Shared views and owners

The main overlap is in four views: asset discovery, published playback,
version reviews, and room context. Pose solving, move measurement, stem
routing, source rendering, and publication each have a clear owner.

- The Inspector can own search over current content, uses and source links,
  publication status, asset playback, and general reviews. It already has
  these views. Use the existing review records for music ratings. Keep the music
  tools' version comparison, stem routing, and instrument probes with their
  current owners.
- Show published character clips in the Inspector. Open Chargen Studio for
  parameter drafts, the Godot pose editor for keys, and Moveset Inspector for
  gameplay timing, collision volumes, and takes. These views use related
  character IDs. Their data answers different questions.
- Use the world map to enter the Scene Composer. The browser and CLI already
  use one scene edit contract. The room view overlays LDtk collision, but the
  overlay disappears when the author opens the editable study. The room view
  also labels every nonzero collision cell as solid. LDtk has one-way cells.
  Keep the room selected when the author opens the study and use the LDtk
  tool's surface names for the overlay.
- Use the Inspector's Tools page as the directory. Its command catalog
  supplies both the browser and agent tool discovery. It already links
  Moveset Inspector and has an ECS entry. Add the missing Studio, motion
  editor, Stem Lab, and Instrument Inspector commands there. Keep local
  service startup explicit.

## Room trial

The trial used `math/math_zeno_aqueduct`. The room contains 128 placed
cards at 13 depths and 79 one-way cells. Its source study is
`math_zeno_aqueduct_overview`. Both editors displayed the 143 study cards
with the same LDtk bounds and surface overlay. The green line above the
aqueduct marks a one-way deck from study X=1920 to X=3184 at Y=272.

In Scene Composer, select **Edit scenery with room collision** from the
room panel. The room overlay stays visible during edits. The trial moved
`zeno-near-reeds-2` from `[2640, -62.68, 110]` to `[2664, 245, 110]`.
At the new position the foreground reeds can cover the actor on the deck.
The overlay stays on the play plane.

Godot loaded the same data into native nodes with editable positions. A Godot
script moved the card and saved the scene through `PackedScene`. The exporter
returned one Scene Composer `set` operation. Applying it produced the same
scene geometry as the browser edit. The trial used drafts. The room's LDtk file
and the saved study kept their original values.

Use Scene Composer for this room workflow. On the tested edit it shows
the platform, the texture, and the placement in one view and uses the
existing draft and save controls. The Godot trial shows that native
gizmos could serve authors who need them. Adding Godot as a regular frontend
would also require support for more properties, the browser's visible-card
picking and support checks, and Ambition's placement and rendering rules.
The trial exports translation. It measures round-trip geometry and
shows the two previews. Interactive editing speed in Godot still needs
a human trial.

The repo has a pinned Godot 4.6.3 editor for the pose pilot. Godot's
native scene editor opens the generated study. See the
[Godot command line guide](https://docs.godotengine.org/en/4.6/tutorials/editor/command_line_tutorial.html)
and the [text scene format](https://docs.godotengine.org/en/4.6/engine_details/file_formats/tscn.html).

To make a new trial project, use the same Python environment as Asset
Inspector. Use the path to your installed editor for `godot`.

```sh
pilot=.agent/scene_previews/zeno-godot
mkdir -p .agent/scene_previews
python3 tools/ambition_editor/godot_scene_trial.py \
  math_zeno_aqueduct_overview math math_zeno_aqueduct "$pilot"
godot --path "$pilot" --editor res://study.tscn
```

Select a card's parent under **Cards** and edit **Transform → Position**.
Save the Godot scene, then run the export without the editor.

```sh
godot --path "$pilot" --headless --script res://export.gd
```

Open the study with its room context in Scene Composer. Paste the
`operations` array from `placement-ops.json` into **Agent operations** and
apply it to the draft. Use the Composer to review and save the result.

## Studio speed

The Studio pose link used to wait for the full set of character views
before it started the selected pose. It now requests its rig and frames
directly. A browser check opened Fia's roll without a request for spec views,
then opened **Spec views** and received all eight in one request.
