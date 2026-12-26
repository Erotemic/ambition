# Chargen: the cartoon look, and a generator that can be maintained

Status: the look is built (2026-12-25). Springtime's six residents have it. The move of the others is not started.

Jon (2026-12-25): "the character generator isn't fantastic. It could be a lot better." And: "The unmaintainability of it is
certainly a problem as well." He has not judged the new residents yet.

## The cause

The two faults had one cause. No published character may change, so each improvement went in as one more setting with a
default that draws the old picture. The generator is 31,000 lines. A face has more than 70 settings. The settings changed
details, and the parts that make a person look stiff stayed: tubes for clothes, one outline for all heads, small differences
between builds.

## What is new

`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/toon/` draws a person in about 1,700 lines, with the pen
that draws the scenery (`authoring/toon_pen.py`). Its docstring has the rules of the look. It replaces the drawing only:

| Kept | Replaced for `family: toon` |
| --- | --- |
| the record, the skeleton (`body`), the motion, the faces' numbers, the rig, the publication | `draw`, `wear`, `headdraw`, the hair, hat, hand and face detail modules |

The seam is `draw.draw_view`: it returns the named parts of one view. A drawing package must give the same bones and channels.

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

Not done: the published game still has one copy of each picture for each character. The older looks can share pictures between
characters on one body (`data/wardrobes.yaml`, `dye`), and `toon` can not yet. Do this before a large group moves, or the game
gets larger.

## The rule for changes

**Improve a drawing in place.** Do not add a setting that keeps the old picture. When a drawing changes, publish the residents
that use it again and look at them. A setting is for a difference between two people, not between two versions of the code.

This rule is for `toon`. The older looks stay as they are until their residents move, and named cast members keep their own
art: this is not permission to redraw them.

## To move a resident

1. Set `family: toon` in its record. An error names each garment, haircut or hat that is not drawn yet: register it in the library.
2. Look at all five views and at the walk, the talk and a fall.
3. Publish it and look at it in its room.

What the 371 records ask for that the look does not have (counted 2026-12-25; some records have more than one):

- hats: brimmed, flat cap, cap, campaign hat, helmets, and about ten rare ones;
- hair: long, braid, afro, centre part, and four rare ones; full and long beards have one form;
- the kimono, geta, webbing and dog tags;
- the heads of animals (47 records), and the 160 records with an art overlay, which are named or special. Do these last,
  or not at all.

## Next

- Jon's judgement on the six.
- The 62 `crew` townsfolk, a place at a time, with the missing hats and hair.
- When a family has no residents, delete its drawing code. Measure what can go before you delete it.
