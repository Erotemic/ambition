# Chargen: the cartoon look, and a generator that can be maintained

**State:** the generated cast has the look. 404 of the 444 records state `family: toon`.

Jon (2026-12-25): "the character generator isn't fantastic. It could be a lot better." And: "The unmaintainability of it is
certainly a problem as well."

## The look

`chargen/toon/` in the sprite renderer draws a person, with the pen that draws the scenery (`authoring/toon_pen.py`). Its
docstring has the rules. It replaces the drawing only. The record, the skeleton, the motion, the rig and the publication are
shared. The seam is `draw.draw_view`: a drawing package gives the same bones and channels.

- A form has one contour, flat colour and one hard shade.
- 3D says where a thing is; the outline is a 2D drawing.
- There is one head (`Head`), and all five views are turned from it. A nose, an ear and a bun have one place. A haircut has one
  edge round the head (`Shell`). Before, the three-quarter view was a guess between a front and a side drawing, and did not
  match them (Jon, 2026-12-25: "a lot of the side profiles and the 3/4 profiles don't look like they match"). Never give a view
  its own place for a thing.
- Builds are exaggerated (`Proportions.exaggerate`).
- A hat is measured on the head that wears it, and hair goes under its band (Jon, 2026-12-25: "Make sure that hats sit
  correctly on people's heads"). A test checks each hat on four heads from all sides. State the `band` of a new hat when you register it.
- From the side, one line goes over the forehead, the nose, the lips and the chin (`Head.profile`). The settings of the nose,
  the jaw, the chin and the lips move its points, so the profile and the front are the same person.
- What the look does not have is an error that names what it has. There are no silent substitutes.

## Parts and settings

Jon (2026-12-25): "make sure things parameterize well and shared parts can be reused across different characters that assemble
them."

- `toon/library.py` has the parts by slot: top, outer, bottom, shoes, hat, hair, beard, accessory. A record names its parts.
  A part gets its size from the body and its colours from the record, and knows nothing about the person.
- A new part is one registration. Garments that differ in facts (lapels, a pocket, sleeves) share one drawing.
- `READS` in the library lists the settings that the look reads. A record that states another one is an error, so a setting
  is not lost in silence.
- The tests put each part on four builds in five views, move each setting from one end of its range to the other and require a
  change, and check that a garment is the same drawing on two people of one build.

## The rule for changes

**Improve a drawing in place.** Do not add a setting that keeps the old picture. When a drawing changes, publish the residents
that use it again and look at them. A setting is for a difference between two people, not between two versions of the code.

Named cast members keep their own art. This is not permission to redraw them.

## To move a resident

1. Set `family: toon` in its record. An error names each garment, haircut or hat that is not drawn yet: register it in the library.
2. Look at all five views and at the walk, the talk and a fall.
3. Publish it and look at it in its room.

## Decided

- **People do not share pictures.** Measured on 2027-01-02: the 462 `toon` records have 340 different bodies, and their
  pictures are 321 MB of the 5.9 GB of runtime art. No two of them have the same picture now. Shared pictures would save
  about 2% of the art, and only if many people took the same build. Different bodies are worth more.
- **The old drawing has only what a record uses.** `clause`, `wren`, `dr_strangecharm`, the seven `*_first` copies and the
  `cast`, `void`, `dwarf`, `gnome` and `pinniped` records still use it. So do the old looks in `data/lineage_variants/` and
  `peyote_lean_v1`, and `toon/drawn.py` measures clothes with it. `spec.OLD_HEADS` lists its heads. Before you delete more,
  draw every record, not only the published ones: an old look must draw from the code in the tree (Jon, 2026-11-20).
