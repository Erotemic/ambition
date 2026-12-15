# Ambition Combat Lab — V1

A local Python/browser authoring workbench for Fia and Mallory animation and combat FX. It does not run Bevy, Rust, a game simulation, or an image-generation service. It uses the actual procedural character and effect generators installed in your checkout, and reads the selected fighter's move file on startup (Fia by default).

## Run

From the Ambition root, in the same Python environment used by the sprite renderer:

```sh
python scripts/dev/combat_lab/lab.py
```

Open `http://127.0.0.1:8765/` in a browser. Use `--port 8766` if the port is occupied. Ctrl-C stops the process. The server binds only to loopback, and serves the workbench and generated PNG/JSON endpoints, not arbitrary repository files.

The earlier Fia combat-FX overlay supplies `fia_strike_fx` and `void_combat_fx`; the pose-polish overlay supplies the Descent form and its aura controls. The tool reports missing artwork instead of silently substituting a different effect. Neither overlay is bundled or overwritten by this tool. Restart the lab after changing Python or RON source; no sprite publication or Rust build is needed. Native SVG rasterization is preferred, with the existing renderer's CairoSVG review fallback if necessary. Frame preparation is lazy, with a shared-view rig cache for Mallory and per-row/facing rigs for Fia. The first pose may be slower; subsequent review uses cached frames. No persistent cache is reused after a restart.

## Review workflow

1. Select a form and an explicit move. The move list shows its requested or declared fallback clip, and reports missing published rows. (The parser, timeline and effect editor are shared by both fighter adapters.)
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

These save a GIF and an active-edge PNG. Default review playback is half speed; `--speed 1` gives nominal real time. `--fps 30` reduces review size. `--native-clock` uses native sprite timing rather than fitting frames to the move duration. `--catalog-only` prints the parsed moves and clip coverage without rendering. `--root`, `--renderer`, `--moves` and `--entity` allow pointing at another checkout or move file for diagnosis; select `--fighter mallory` for Mallory.

## Scope and limits

- The move parser accepts the RON subset used by Fia's explicit move file (16 moves in the recovered revision). It rejects unsupported syntax. Mallory supports her direct same-file borrow, ID rename, overlay and ordinary-volume damage overrides; other derived contracts are not supported. The lab does not resolve Smash routing or evaluate gameplay gates. Declared Rect and Circle volumes and event times are read from the actual source. Sprite-derived volumes are marked as authored fallback geometry. This is an artist's body-local approximation, not collision adjudication or a Rust oracle.
- Strike artwork uses an approximate oriented bound derived from the declared offset and dimensions; runtime uses the resolved SwingShape, and may differ. Fia registration uses the current uncropped body box and 64.3-unit standing-height calibration; Mallory uses the rig draw scale, authored height and 67.7-unit catalog standing height. Runtime body size, per-frame origin and hitbox resolution may differ. The lab deliberately exposes this calibration rather than claiming exact placement. One-shot FX uses the runtime's 56-unit default size and authored scale. Unknown effects and unhandled volume shapes are reported.
- Active-window FX follows a continuous preview phase, then releases on its own frame clock; real hitstop, time dilation, charge holds, collision, physics/impulses, root movement, camera, gravity rotation and shaders are outside V1. No contact-only hit confirmation is fabricated. The animation preview is at a fixed origin; for launch/drop attacks the character pose is shown without flight trajectory.
- The tool does not yet edit rig keyframes interactively, compare two independent actors simultaneously, write tuned settings back into RON or perform a hot code reload. These should be added as distinct authoring features rather than building a second combat engine in Python.
- Tested against the recovered move/renderer baseline and Fia pose/FX overlays: RON parsing, coverage, Python compilation, JavaScript syntax, loopback HTTP catalog/clip/frame/FX endpoints, native jab and headless GIF export. Interactive browser testing was blocked by the sandbox's navigation policy, and no gameplay was run. CairoSVG was used locally, so native resvg publication pixels may differ.

## Mallory (three forms)

```sh
python scripts/dev/combat_lab/lab.py --fighter mallory
python scripts/dev/combat_lab/lab.py --fighter mallory --form mallory_malice --review npc_mallory_malice_smash_forward --no-boxes --out /tmp/malice_smash.gif
```

The form selector displays each form's own move IDs and its direct same-file borrowed moves, including the authored home-game damage overrides. This is not Smash damage-scale or verb routing resolution. The default Fia adapter remains unchanged. Mallory uses the actual CharGen targets and strike/special frame producers, with a shared-view rig cache and aura toggle. Geometry placement, fixed origin and detached FX remain authoring approximations. Restart the lab after source edits.

## Mallory probability-effect candidates

The Mallory draft effect picker also includes `mallory_probability_vfx` rows.
Place a gather, launch, split, impact, or redirect on a move's timeline, and
export the draft exactly as with the original effects. The existing move
files are unchanged. The field and ward loops appear for one preview cycle
in this picker; it does not simulate a persistent field, reflect a shot, or
select a release tier from a charge clock.

For independent visual review of the real generator at fixed scale:

```sh
python scripts/dev/combat_lab/probability_review.py --out /tmp/mallory-probability.png
python scripts/dev/combat_lab/probability_review.py --kind travel --tier 5 --out /tmp/seed.gif
python scripts/dev/combat_lab/probability_review.py --kind split --out /tmp/split.gif
python scripts/dev/combat_lab/probability_review.py --kind field_loop --out /tmp/field.gif
python scripts/dev/combat_lab/probability_review.py --kind ward_loop --out /tmp/ward.gif
```

Use `--form malice` or `--form heart`, `--background '#d8d7cd'`, `--zoom 1`,
`--anchors`, and `--speed 0.5` to review color, scale, origin and movement.
The projectile review uses a fixed authored origin, not a simulated flight
or collision box. The art has five tiers; the gameplay charge fraction will
be continuous. See `docs/planning/engine/mallory-probability-techniques.md`.

### Probability choreography review (V2)

```sh
python scripts/dev/combat_lab/probability_choreography.py --kind all --out-dir /tmp/mallory-techniques
python scripts/dev/combat_lab/probability_choreography.py --kind ward --miss --left --out-dir /tmp/ward-miss
python scripts/dev/combat_lab/probability_choreography.py --kind seed --form heart --tier 2 --hold-ms 150 --out-dir /tmp/seed-tap
python scripts/dev/combat_lab/probability_review.py --kind held --tier 5 --out /tmp/held.gif
```

The choreography tool renders four new candidate CharGen rows using native rig
poses and hand grips, with the separate procedural probability art. It shows
staged charge/release, branch, ward/redirect or field lifecycle beats, not
physics or hit detection. Use `--board-only` for key poses, `--fps` / `--speed`
for animation preview, `--background`, `--no-aura` and `--left` for readability.
The actual move files still bind the old melee specials. These unbound candidate
rows are intended for the next runtime implementation. Tier and hold time are
independent review settings; do not infer a gameplay charge ladder from them.

## Oiler (caster and max power)

```sh
python scripts/dev/combat_lab/lab.py --fighter oiler
python scripts/dev/combat_lab/lab.py --fighter oiler --review oiler_pressure_burst --zoom 2.4 --no-boxes --out /tmp/oiler-pressure.gif
python scripts/dev/combat_lab/lab.py --fighter oiler --form oiler_buff --review max_smash_forward --zoom 3.4 --no-boxes --out /tmp/oiler-momentum.gif
```

The selector reads both Oiler move files and direct SVG rig frames, including
left-facing views and view changes in the brawler clips. The fixed body origin
and scale come from the neutral rig and catalog standing height. The smaller
default zoom gives space for distant caster attacks. The `--zoom` option
changes the headless review scale. The two shared vent cues resolve to their
original sheets. Both strike sets and detached effects are available.

The geyser review does not integrate the upward impulse or follow an actual
world trajectory. It does not test terrain contact. The Cog Toss event is
visible on the timeline, but its seeker flight is not simulated. The lab does
not simulate charge holds or captured opponents.
