# What a broken thing leaves

**Status:** open. Start at step 1.
**Jon asked (2026-12-30):** make the packed suitcases breakable; let them "break into their cubes"; the cubes can be breakable too; "I think we can author the way things break".
**Method:** read from source at `6556962752` and the pinned renderer. Nothing was built or run. A percentage is the confidence in a statement. A number marked **tune** is a first guess.

## What can be authored now

`game/ambition_content/assets/data/fracture_materials.ron` holds it, by look:

| Part | What it does | Limit |
|---|---|---|
| `profiles` | material: dust, bounce, spin, sounds | none that matters here |
| `look_patterns.cuts` with `AuthoredCuts` | cuts the picture along authored polygons | 12 pieces at most, and they must cover the whole frame (`fracture_pattern.rs`) |
| `AuthoredPresentation` | the sheet has a `fracture` row, one frame for each piece, each at its place in the picture (pots, glass; renderer `authoring/fracture_art.py`) | 8 pieces for one break at the best quality (`DebrisBudget::burst`) (95%) |

All of these pieces are drawing only: nothing can hit them, and they go away.

**Pieces that are real exist in one place.** The rocks of the Western sky (`game/ambition_content/src/sky/rocks.rs`, `leave_the_pieces`): a large rock leaves two smaller breakables,
each of which can be broken. It is Rust for one kind of thing. The general form of it is what is missing.

## Step 1. The cases break, and the squares fly out (drawing only)

Small. It needs no new rule in the simulation.

1. **Art.** In `targets/props/math_packing_luggage.py`, each of the eight targets gets a second row, `fracture`. Frame 0 is the case with an empty tray (`SquarePacking(side, ())`, as
   `tests/test_math_packing_geometry.py` draws it). Then one frame for each square, alone, at its place in the tray. Draw them from the `squares` of the packing; do not cut the picture with `partition_fragments`.
   A closed case has the same squares behind its cover, so a blow shows what was in it.
2. **Data.** In `fracture_materials.ron`: material `fabric` in `look_defaults` and `AuthoredPresentation` in `look_styles`, for the eight looks.
3. **Budget.** 17 squares and a shell are 18 pieces, and one break may draw 8. In `spawn_debris`'s budget, a look with authored pieces may draw `budget.burst * 3` (24 at the best quality), as the cellular break
   does now. The limits for one frame and for all live pieces stay. At a low quality some squares are not drawn; that is correct.
4. **Maps.** Place the cases with `kit.breakable_prop(name, look, hinge - 50, floor, 128, 104, max_hp=1.0, respawn="OnRoomReload")`. That helper puts the bottom of the box on `floor`; the feet are at 100 of 104, so
   give it `floor + 4`. The places are in [Hylbert's Hotel](../game/hylberts-hotel.md#packed-suitcases-in-the-spectral-wing-open-jon-2026-12-30). The box is the whole picture, so a blow 40 px left of a closed case also
   hits it. Accept that, as the cart's cases do.

**Look at it:** `capture_scene`'s fracture preview (`fracture_preview.rs`) for each packing. The squares must start exactly where they were packed. That first moment is the point.

## Step 2. A break can leave real things, by data

**Needs** step 2 of [things are not characters](things-are-not-characters.md#2-a-breakable-can-be-loose) (`Loose`: a breakable that falls and rests). Do that first; do not write a second motion.

A new data file `break_remains.ron`, by look. It is a rule of the simulation, so it is not in `fracture_materials.ron`, which is about looks and sounds:

```ron
( remains: {
    "math_luggage_bidwell17_open": (
        frame: (128.0, 104.0),
        throw: (out: 150.0, up: 190.0, blow: 0.35),   // tune
        pieces: [
            (look: "math_packed_cube_cream", at: (60.5, 37.5), size: 12.0, turn: 0.0),
            // one row for each square; `at` is its middle in the picture
        ],
    ),
} )
```

- **When.** On the tick on which a breakable with remains breaks, after `BreakSlot`, one call of `create_breakables` with the broken thing as its root, as `leave_the_pieces` does. Key: `<name>.<index>`. Take the broken things in the order of room and
  name, so each peer makes the same pieces. Make them once: when the keys are there, do nothing.
- **Where.** `at` and `size` scale from `frame` to the box of the thing, and mirror with `flip_x`.
- **Speed.** `out` along the line from the middle of the tray to the piece, `up` against gravity, and `blow` of the speed of the blow. No random number is necessary: the places are all different.
- **What.** `collision: None`, `trigger: OnHit`, `health: 1`, `respawn: Never`, `loose: (mass: 0.2, bounce: 0.25, gravity: 1.0)` (**tune**). A piece never stops a body, so a heap cannot block a door.
- **Turn.** A tilted square must start tilted. `PropAppearance` gets `turn: f32` (radians, drawing only). While it flies, the drawing spins; when it rests, the drawing goes to the nearest quarter turn in 0.1 s, so a cube lies flat. The box
  stays upright: the simulation has no turned boxes for breakables.
- **Checked at load:** a look that does not exist, a frame that is not positive, more than 32 pieces (`max_breakables`), and remains that lead back to the same look (a loop). Each is an error that names the row.
- **The room is full** (`max_room_breakables`, 512): the thing breaks, leaves nothing, and logs one warning. The break itself is never refused.
- **It goes with the room.** The case returns at the next visit (`OnRoomReload`) and its cubes are gone.

**The cubes.**

- **Art:** `math_packed_cube_<colour>` for the six colours of the cases (cream, brass, teal, sky, sand, rose). 24 px frames, drawn at about 12 to 17 px. In the tray they are flat squares; the loose one has a thin side and top in a darker tone,
  so that it is a cube when it lands. Keep the front face the same, or the first frame jumps.
- **The rows are not typed by hand.** The renderer already has the numbers. Add `--remains` to `math_packing_luggage.py`: it prints the block for each of the eight looks from `tray_place`, `CaseStyle.size` and the colour rule in `tray`. Put the output in the data file.
  The recipe for coverage rows works in the same way (`docs/recipes/adding-an-asset.md`).
- **Breaking one:** material `wood`, style `Automatic`: a small pop and a few chips. No coins, or a player must break 17 cubes to be polite to their purse.
- **The case then draws only its shell.** Take the squares out of the `fracture` row when the look has remains. If not, each square is there twice.

**The sky rocks** keep their own rule for size and shape, but call the same function that makes the pieces. Remove their copy of the once-only and ordering code.

## Step 3. Other things that should leave something

Only data and art, when somebody works on the room. Good first ones, because the inside is already a joke or a fact: the sock from the hotel's open case, the apples of a crate, the other luggage of the baggage hall. Do not give remains to
ordinary crates and pots: drawn pieces are cheaper and look the same.

The four cases of the Gate Authority's baggage hall (`generators/authority/props.py`, `math_packing_case`) become breakable with the same look rows. They stand on the belt line at y 984, so that y takes the place of the floor.

## Tests

- One blow on `math_luggage_bidwell17_open` leaves 17 breakables at the authored places, once.
- They fall, rest, and do not stop a body. One blow breaks one of them, and it leaves nothing.
- A rewind over the break gives the same 17 with the same paths.
- A second visit to the room has the case whole and no cubes.
- Broken sky rocks give the same pieces as before the change.

Use small rows made for the test for the loader's errors. Do not test the numbers of the shipped file.

**Done when** a player breaks the 17 and sees the packing fly apart, can break each cube, and an author adds remains to another prop with data only. Add one paragraph to `docs/recipes/adding-an-asset.md`, after the part on authored cuts.
