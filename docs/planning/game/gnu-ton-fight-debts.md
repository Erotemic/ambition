# GNU-ton's fight: what is not elegant

**State:** the fight works. These are debts of its engine side. Jon: "if there is anything
inelegant that you've added, log it in docs/planning for refactor later." GNU work has low
priority. The design is in [bosses](bosses.md#gnu-ton--standing-on-shoulders).

## The debts

### 3. A line that is a look ends at once

`PortalLightLine` shows a portal line that takes nothing through. It opens as a portal
does, but it goes in one frame. Give it the dissolve of a portal.

### 4. The place, the length and the angle of each line are typed by hand

`choreography::arms` has the numbers, so they do not follow a change of the drawing. Each
line is upright or flat, and it stays still when the giant bucks. The art should state a
line for each row and frame, as in
[the art says where a body stands](../engine/the-art-says-where-a-body-stands.md).

### 5. The fists are bodies when they are on the arms

In phase 1 the giant's sprite shows the fist, and the conductor hides the fist body. A limb
should have a state "on its host", with no body in the world.

For the first ticks of the room the two fists are at their homes.
`entering_the_arena_the_fists_are_on_the_giants_arms` is the bound.

### 7. A pinned row does not loop

On the actor road a pinned row plays one time and holds. So the giant's rest has two equal
rows, `armed_rest` and `armed_rest_b`. The actor road should read `looping`, as the boss
road does.

### 8. Two sets of rows for one body

`armed_*` is the same row with whole arms. With an SVG rig, the arms are a state of the rig.

### 9. Whether the arms are on is found from signs

The conductor sets `loosed` in its record. `BossConduct` gives the phase now, so the
conductor can read it. A punch that plays when the clamp starts is cut in one frame.

### 14. An effect is stretched, and it fades from its start

An effect sheet with trimmed frames can be stretched to a square (`draw_effect_clip`). Most
sheets fade for all of their life (`FxFade::OverItsLife`), so a spark is at half strength
halfway. Move the sheets to `InItsFrames`, hit sparks first, and compare captures.

### 16. A stranded scholar's two roads up cross

On the floor he has two pairs up to the giant: his recovery pair, which stays 4.5 s, and
the route of a stomp, which closes sooner. If the stomp route is open beside it, the
recovery pair overlaps it and fizzles. Make the recovery pair wait for the route, or keep
away from it. `stranded_on_the_floor_he_returns_and_the_player_can_follow` holds each road
to what it promises now.

## Paid

### 12. The portal and trail names omit the encounter

Paid. The portal domain owns each pair (`ambition.portal.held_pair`), and the rows of a view
are for one live room.

### 13. The exit gate reads a corpse, not an encounter outcome

Paid. The gates ask `boss.encounter_won`. A corpse is not the evidence.
