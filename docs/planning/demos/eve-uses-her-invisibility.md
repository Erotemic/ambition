# Eve uses her invisibility

**Status:** steps 1 to 6 are built (2026-12-30): `smash.conceal`, *Slip Past*, *High Step*, *Left You an Image*, *Prism*, and a hidden body that a CPU loses from sight past 60 px. The image is `npc_eve_image`, made by `smash.stand_in` (`ambition_fighter_specials::stand_in`). The rest of 4 s between images (`rest_s`), the prism that bends a shot into three (`smash.prism`) and the stronger strike from hiding (1.25) are built too. A blow that finds her does 1.2 times the damage. The pane is `eve_prism_pane`, and *Slip Past* has poses of its own. Open: the pose of the image's break. Eve has no protection while she is hidden. (Jon, 2026-12-29.)

> Eve needs to incorporate her invisibility into moves. A down b that turns invisible does nothing in a smash game. Some variant of the clause side-b would be good.

**Cause** (99%). `npc_eve_special_down` changes her skin to `npc_eve_camouflage` and back. "Concealment is optical only" (`movesets/eve.ron`): no speed, no protection, no hit, and a CPU
sees her as well as before. The other three specials are a push of 95, 210 and 780 px/s with one plain hit of 3 or 4.

This replaces "no automatic reveal" and "no blind AI" in [Eve's combat presentation](../engine/eve-combat-presentation.md). The art and the shader stay
([optical camouflage](../engine/optical-camouflage.md)).

## The idea of the kit

**You lose sight of her for a moment, and she uses it.** Each concealment is part of a move, is short, and ends with her in view. She never fights hidden for a long time: on one shared screen that is
annoying and not clever.

**The rules of concealment, for every move:**

- It lasts at most 1.2 s. It ends when she strikes, when she is hit, or when the move ends for any reason.
- **There is always a sign.** The shader bends the picture behind her, and her feet raise a little dust when she runs or lands. A careful player can follow her.
- It gives no protection. A blow that finds her hits, and does 1.2 times the damage.
- Her name tag and the arrow over her go too.

## The moves

| Button | Name | What it does |
|---|---|---|
| **Side B** | Slip Past | She fades (0.12 s), goes **through** the foe and comes into view behind them with a palm. See below |
| **Down B** | Left You an Image | She steps out of her own picture. The picture stays and stands there; she is hidden for up to 1.2 s and can move |
| **Up B** | High Step | She goes up hidden and shows herself at the top, with the hit there. The path is not visible, the glints at the start are |
| **Neutral B** | Prism | A pane of bent light before her: a shot that meets it turns up or down at 45° and is hers. A foe who touches it is pushed, as Keep Back does now |

### Side B, in numbers (all tune)

- 0.00 to 0.12 s fade out. 0.12 to 0.32 s hidden, not touchable for the first 0.1 s, and moving. 0.32 s in view. 0.36 to 0.43 s palm: damage 7, launch forward and up. End at 0.80 s.
- **With a foe within 220 px in front:** she arrives 34 px behind them, turned to them. Use `smash.teleport` with `behind_nearest_foe: true`, as Clause does.
- **With no foe:** she still goes, 150 px forward. This is the difference from Clause, whose step refuses. `teleport.rs` (about line 479) returns when there is no foe: add `else_forward: f32` to
  `TeleportParams`, 0 for Clause.
- **Hold B:** she stays hidden for up to 0.5 s more and can choose the side: stick back comes out in **front** of the foe, not behind. So a foe who always turns and strikes is wrong half the time. This
  choice is what makes it hers.
- **The answer to it:** a shield, a jump, or a blow on both sides. A miss leaves her open for 0.37 s.
- Works in the air one time before she lands. It stops at a ledge on the ground.

### Neutral B: it must be a sight

(Jon, 2026-12-29: "it should also have some sort of visual interesting effect".)

- A tall pane of glass opens from her palm in 0.1 s, like a fan, and stands for 0.35 s. **Through it you see the world bent and split into colours**: the camouflage shader does this now for her body. Use it on the pane.
- A white line goes in on one side and leaves as a fan of six colours on the other. This is the hit: it pushes, damage 5.
- A shot that meets the pane goes in white and comes out as three thin coloured shots, spread by 20° round the 45° turn. Each does a third of its damage.
- At the end the pane breaks into flakes that catch the light for 0.4 s. Its sound is a glass note, higher for each shot it has bent.
- On the Low quality setting the pane has the colours and the flakes, but does not bend the picture behind it.

### Down B, in numbers (all tune)

- 0.15 s: the image is made, in the pose and facing that she had. It stands, breathes and turns to the nearest foe for 1.5 s.
- She is hidden and can walk, jump and strike. Her first strike ends it. A strike from hiding does 1.25 times the damage.
- **A foe who strikes the image** breaks it: a flash of glass, and that foe cannot act for 0.35 s. A shot only breaks it.
- One image at a time. The next is possible 4 s after the last one ended. If she presses B again while it stands, she changes places with it: a second trick, and the end of the hiding.

## How to build it

Each step is one commit.

1. **`smash.conceal`**, params `(seconds, end_on_strike, bonus)`. A module `conceal.rs` in `ambition_demo_smash_modules` and one request port, `ambition.body.conceal`. The state is a component `Concealed { ticks, .. }` on
   the body, in the rollback registry. The look comes from the state: while it is there, the body is drawn as `npc_eve_camouflage` is now (the look `eve_camouflage`). Do not use `change_form` with a toggle for it: a
   move that is cut off would leave her hidden. **Test this first:** a blow in the hidden part, a grab, a death, a rewind: she is in view after each.
2. **Side B**, with `else_forward` and the held choice.
3. **What a CPU sees.** `PerceivedActor` gives it her place. While she is concealed and farther than 60 px, give the place where she was last seen, moved on with her last speed for 0.2 s. Higher CPU levels
   shorten the distance error, not to zero. Without this step the kit works only against people.
4. **Down B.** The image is a made body with her sheet, no brain and 1 health. It counts as no fighter: it has no seat, no stock and no camera weight, and a CPU's target can be it. [Sybil](sybil-fighter.md)
   uses the same part (`smash.stand_in`): build it once.
5. **Up B and neutral B.** Neutral uses the window tag `ReflectProjectiles`, as Clause's great refusal does; the turn of 45° is a new field.
6. **CPU use. BUILT** (2026-12-30): a move can have an `Opening` (`ambition_entity_catalog::opening`), the moment that it is made for. A CPU gives it more worth then. Her side B is also an approach, one time in five (`APPROACH_EVERY_S`). The plan was: side B when a foe is in the last part of a missed move, and as an approach one time in five; down B when a foe runs at her from more than 150 px; never two in a row.
7. **Art:** a fade pose, the palm from behind, the break of the image. Use the present clips `special_side` and `special_down` until they exist.

**Outside Smash:** the kit is the same in Ambition's fights. A conversation that hides her (`hall.yarn`) keeps the skin with `<<transform>>` and is not changed.

**Tests:** side B through a foe, at a ledge, with none, and held both ways; a shield beats it; the image breaks and holds the foe; a CPU at a middle level strikes the image more often than her in 20 seeds; every end
of a move shows her. Delete the test that only checks the toggle (`smash_change_form.rs` keeps the ones for Oiler and the Officer).
