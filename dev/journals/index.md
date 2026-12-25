# Journal index

Find the symptom, then open the page. Each page holds short entries in the shape
Symptom, Root cause, Fix, Takeaway. If the table does not help, search:

```bash
rg -n -i "<symptom words>" dev/journals dev/benchmark-candidates
```

| Page | Symptoms |
|---|---|
| [`rollback-determinism-and-schedules.md`](rollback-determinism-and-schedules.md) | green but does nothing at runtime; "written and wiped every frame"; not restored after a rewind; effect plays again; "down_pressed every frame"; gesture lost; reads the previous frame; `.before(X)` loses a press; flaky `app.update()` count; replay drift; result changes between runs; frozen but `Riding` |
| [`collision-and-movement.md`](collision-and-movement.md) | wall-cling teleport, `y=-23`; ceiling graze out the far X edge; boss flew out of bounds; ledge-grab teleport loop, `CollisionCorrection`; crawler wrong on walls; attack fires behind; dash or grapple too short; portal stall, `WorkLimit` |
| [`rendering-camera-and-ui.md`](rendering-camera-and-ui.md) | 120 to 20 fps, `llvmpipe`; second camera black; menu z-fight; highlight never shows; `Pointer<Click>` never fires; "renders for one frame, then vanishes"; bosses render the generic sheet; blank sprite; coloured quad; camera jumps at a portal or a camera zone; `B0001`; `is not a Bundle` |
| [`ldtk-assets-audio-and-platforms.md`](ldtk-assets-audio-and-platforms.md) | `LoadingZone.target_room`; mid-air door; IntGrid squares; `cWid`, staircase smear; `world_x` drift; wrong character art; quality tier and memory; room flashes squares; two music sources audible; boss music silent; SFZ octave; Android APK, `android_main`, `Path not found`, suspend |
| [`build-and-tooling.md`](build-and-tooling.md) | `unexpected argument`; `KeyCode` or winit in an isolated build; module split, `E0364`; tuple `.chain()`; missing resource panic; `Too many open files`; slow compile; `mold` undefined symbol; disk full, ENOSPC; stale checkout or overlay reverts work; empty commit; run stops early |
| [`checks-that-agreed-with-the-bug.md`](checks-that-agreed-with-the-bug.md) | a poison passed; the test has the same wrong id; green for another reason; mechanic never occurs in a match; sweep with false positives; lint misses the common spelling |
| [`blind-checks-2026-09-03.md`](blind-checks-2026-09-03.md) | numbered records of checks that ran and could not fail |
| [`code_smells.md`](code_smells.md) | open smells and unfinished merges |

`2026-11-17-procedural-backends.json` is raw data for the procedural authoring
report. It is not a lesson.

## Add an entry

Add it to the topic page, not to a new dated file. Write the symptom in the words
that you would search for BEFORE the diagnosis. Keep it to a few lines, and add
the symptom words to the table above. If the lesson is a rule that work must
follow now, put the rule in `docs/concepts/` or `docs/recipes/`.
