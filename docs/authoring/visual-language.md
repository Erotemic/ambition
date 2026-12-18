# Visual language

## Void

Use black cuts, white edges, and clear space between shapes. Give a dark
area a thin white edge where it crosses a dark background. Let sections
of the edge break apart into sharp fragments. Use a small number of large
shapes so the player can still read the body, its hands, and its motion.
Keep the effect black and white. See `ambition_story/docs/storylines/worlds/metaphysics.md`
for the story meaning of removal and absence.

Fia's touched look carries the change in her hair and hands. The powered
look adds a quiet field. Full Void has a stronger field, and Descent has
wider cuts. The fragments rise in short paths and fade near the ends.
The field is authored in her sprite sheets, follows the displayed form,
and reads with every shader off. The transformation row supplies its own
shroud and eases the field in and out.

The room answers her with the void field pass
(`crates/ambition_render/src/void_field.rs`, `VoidAura` + `VoidRend`): the
picture about her goes to black-and-white ink, slides in narrow columns
with white streaks running up them, and loose blocks shift and go black,
as in the Void Form pages of the `fia-mallory-clause-encounter` comic. The
pass only moves and tones the picture; it draws no shapes, and a core
about her body is left whole. Tune its levels in
`game/ambition_content/src/presentation/fia_aura.rs`. Check it over dark
and light rooms and during a flip, when the outline must still show how
the head, arms, and legs fold.
