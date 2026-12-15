# Ambition Combat Lab — V1

A local Python/browser authoring workbench for Fia's animation and Void combat FX. It does not run Bevy, Rust, a game simulation, or an image-generation service. It uses the actual procedural character and effect generators installed in your checkout, and reads `game/ambition_content/assets/data/movesets/fia.ron` on startup.

## Run

From the Ambition root, in the same Python environment used by the sprite renderer:

```sh
python scripts/dev/combat_lab/lab.py
```

Open `http://127.0.0.1:8765/` in a browser. Use `--port 8766` if the port is occupied. Ctrl-C stops the process. The server binds only to loopback, and serves the workbench and generated PNG/JSON endpoints, not arbitrary repository files.

The earlier Fia combat-FX overlay supplies `fia_strike_fx` and `void_combat_fx`; the pose-polish overlay supplies the Descent form and its aura controls. The tool reports missing artwork instead of silently substituting a different effect. Neither overlay is bundled or overwritten by this tool. Restart the lab after changing Python or RON source; no sprite publication or Rust build is needed. Native SVG rasterization is preferred, with the existing renderer's CairoSVG review fallback if necessary. Frame preparation is lazy and per row/facing, with bounded Python caches. The first pose may be slower; subsequent review uses cached frames. No persistent cache is reused after a restart.

## Review workflow

1. Select a form and an explicit move. The move list shows its requested or declared fallback clip, and reports missing published rows. (The V1 adapter is Fia-specific; the parser, timeline and effect editor are intended to be reusable.)
2. Use Play, the scrubber, the Active button, or the previous/next pose controls. Slow playback and light/dark backgrounds help assess effects. The native-clock option contrasts the authored sheet's frame duration with a simple move-duration fit. Neither mode claims exact Rust animation playback.
3. Toggle body, aura, FX, authored hit volumes and anchors. Both facing directions use the procedural alternate rows where available. A fixed actor origin prevents changing sprite bounds from shaking the preview. Origin trim and zoom are review calibration controls.
4. Select an effect cue, then adjust artwork, start time, active end time, position, dimensions, scale or rotation. Add and remove draft cues without modifying the moveset. Multiple volumes and event cues can overlap. Export/import JSON to share your draft. Drafts are keyed by move, shared by the selected forms, and are not runtime content or a patch. The underlying Python pose and art sources remain the authoring authority.
5. Inspect the exact authored startup, active and recovery windows and move events. A charge hold is reported but not simulated.

## Headless preview (no browser)

```sh
python scripts/dev/combat_lab/lab.py --review npc_fia_jab --out /tmp/fia_jab.gif
python scripts/dev/combat_lab/lab.py --review npc_fia_haymaker --form fia_void --out /tmp/fia_punch.gif
python scripts/dev/combat_lab/lab.py --review npc_fia_jab --left --draft ~/Downloads/combat_lab_draft.json --no-aura --no-boxes --out /tmp/fia_jab_clean.gif
```

These save a GIF and an active-edge PNG. Default review playback is half speed; `--speed 1` gives nominal real time. `--fps 30` reduces review size. `--native-clock` uses native sprite timing rather than fitting frames to the move duration. `--catalog-only` prints the parsed moves and clip coverage without rendering. `--root`, `--renderer`, `--moves` and `--entity` allow pointing at another checkout or move file for diagnosis; the character adapter still loads Fia.

## Scope and limits

- The move parser accepts the RON subset used by Fia's explicit move file (16 moves in the recovered revision). It rejects unsupported syntax. It does not merge inherited contracts, resolve Smash routing, or evaluate gameplay gates. Declared Rect and Circle volumes and event times are read from the actual source. Sprite-derived volumes are marked as authored fallback geometry. This is an artist's body-local approximation, not collision adjudication or a Rust oracle.
- Strike artwork uses an approximate oriented bound derived from the declared offset and dimensions; runtime uses the resolved SwingShape, and may differ. Body registration uses the current uncropped Fia body box and 64.3-unit standing-height calibration. Runtime body size, per-frame origin and hitbox resolution may differ. The lab deliberately exposes this calibration rather than claiming exact placement. One-shot FX uses the runtime's 56-unit default size and authored scale. Unknown effects and unhandled volume shapes are reported.
- Active-window FX follows a continuous preview phase, then releases on its own frame clock; real hitstop, time dilation, charge holds, collision, physics/impulses, root movement, camera, gravity rotation and shaders are outside V1. No contact-only hit confirmation is fabricated. The animation preview is at a fixed origin; for launch/drop attacks the character pose is shown without flight trajectory.
- The tool does not yet edit rig keyframes interactively, compare two independent actors simultaneously, write tuned settings back into RON or perform a hot code reload. These should be added as distinct authoring features rather than building a second combat engine in Python.
- Tested against the recovered move/renderer baseline and Fia pose/FX overlays: RON parsing, coverage, Python compilation, JavaScript syntax, loopback HTTP catalog/clip/frame/FX endpoints, native jab and headless GIF export. Interactive browser testing was blocked by the sandbox's navigation policy, and no gameplay was run. CairoSVG was used locally, so native resvg publication pixels may differ.


## V2: headless combat authoring (agent-friendly)

`author.py` prepares a batch of requested clips in one native rig per form,
then renders the exact solved poses and independent FX. No web browser,
Bevy process, Rust compiler or generated game assets are required. It is
also usable on a remote/headless machine. Examples (run in the root):

```sh
python scripts/dev/combat_lab/author.py --form fia_void --out /tmp/fia_review --gif
python scripts/dev/combat_lab/author.py --form fia --move npc_fia_jab npc_fia_smash_forward --boxes --anchors --no-aura --out /tmp/fia_diagnostics
python scripts/dev/combat_lab/author.py --form fia_void --move npc_fia_haymaker --times 0 100 166.7 233.31 266.65 --out /tmp/fia_contact
python scripts/dev/combat_lab/author.py --form fia_touched --move all --left --no-fx --out /tmp/fia_all
```

Use `--renderer /path/to/another/renderer` and `--moves /path/to/fia.ron`
to compare revisions in separate processes; no Python module reloading or
manipulation of the game checkout is required. Default clock is the native
published sprite clock; `--clock fit` is the move-duration approximation.
The output contains per-move contact sheets, optional half-speed GIFs,
and `report.json` with the selected published row, actual frame count,
frame index and duration and solved grip, hand, foot, pelvis and head
positions relative to the explicitly calibrated body center. The report
exposes adaptive subdivision by the native rig solver. `--no-fx`,
`--no-aura`, `--boxes`, and `--anchors` isolate the layers of the action.

Edit actual pose source in `targets/characters/_fia_fighter.py`, rerun
`author.py`, and compare the results. The new `attack_clip` helper specifies
frame-index landmarks. The solver may subdivide a clip to avoid rapid
forearm rotations; compare actual published times after every change.
A V1 JSON effect draft can also be loaded with `--draft`; a headless-only
optional `anchor` field (e.g. `near_grip`) places the cue at the solved
pivot plus local offsets for artistic exploration. This is not a runtime
attachment contract and is not added to the browser editor or move file.

First pass: Tap Check, Press Brake, Flywheel and Bench Test have revised
pose keys and native timings. The body library now supplies the intended
fighter clips to every Fia form, while preserving distinct idle, speech
and locomotion poses. The poke/sweep art has been shortened and Bench Test
gets a new body-following compression gather effect. The persistent Void
field is dimmed on combat rows to give the attack effects visual priority.
The existing gameplay windows, damage, shapes and other events are not
changed. Generated animation-derived geometry and in-game timing must
still be checked in the actual game. The lab has no Rust physics or hitstop
simulation, and the browser UI is the previous V1 implementation.
