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

In play a thin envelope hugs her drawn picture
(`game/ambition_content/src/presentation/fia_aura.rs` and
`shaders/fia_envelope.wgsl`): her body image's own alpha, grown by a band a
few hundredths of her height wide that wavers and runs upward, pale next to
her and a grey veil at its outer edge. The room beyond it keeps its colour;
the void does not desaturate the stage. Check it over dark and light rooms
and during a flip, when the outline must still show how the head, arms, and
legs fold.
