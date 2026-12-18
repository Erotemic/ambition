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

In play a second aura rides over the authored one
(`game/ambition_content/src/presentation/fia_aura.rs` and
`shaders/fia_envelope.wgsl`): black quads with glowing white edges rise off
her. Each is the unit square under a map R·diag(s1, s2)·R; as it rises its
rank falls, s2 to 0 (a glowing line), then s1 to 0 (a point), and it is
gone into the null space. On the void forms they stream off her whole
outline. On the touched look the void is in her hands only, as in the Art
Dimension pages: the quads are born at her hands and broken white rings
turn about each fist. The room keeps its colour. Check it over dark and
light rooms and during a flip, when the outline must still show how the
head, arms, and legs fold.
