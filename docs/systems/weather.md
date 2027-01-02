---
status: current
last_verified: 2027-01-01
---

# Weather: rain and thunderstorms

Rain changes the picture and the sound. It does not change how the ground feels,
and it does no damage. Residents can go indoors when it rains.

## When it rains

`ambition_time::weather` computes the sky and lightning from the day clock.
A guest gets the hour of the host. The rooms of a climate share the same sky.

- A **climate** is a row of `weather` in the rules of a game
  (`game/ambition_content/assets/data/ambition_rules.ron`). `themes` are the rooms under
  the sky. `roofs` are the indoor themes that hear the rain. The other fields give the
  chance, the hours, the strength, the share of storms, the side of the wind, and the
  first days with no rain.
- Each day has four parts of six hours. The dice of a part give its rain.
- A theme is outdoors when `daylight.under_the_sky` of `game_look.ron` lists it.
- A story holds the weather with `world.set_region weather_<climate> <state>`.
  Use `clear`, `drizzle`, `rain`, `storm` or `after` for an immediate change.
  Use `free` to release the hold when the scene ends or stops early.
- Use `drizzle_in` or `storm_in` to change the cloud cover first. Rain changes
  from its current strength to the selected strength. A normal storm has no set
  time for the first strike.
- Use `storm_intro` to start dry. Lightning comes first. Thunder follows before
  the rain starts. The flash setting still controls the light. A new selection
  cancels the rest of the sequence.
- The region flag keeps the selected state. A rewind also restores the start time
  and initial sky. A new session with a saved state starts at the selected weather
  and skips the introduction. Try each change in the [Rain Lab](../planning/engine/weather-on-pictures.md#sandbox-prototype).
- `world.weather <climate> <dry|rain|storm>` is the condition. A drizzle is rain.
- `in_rain` on a life in `npc_lives.ron` sends a resident to a place while it rains.
- `capture_scene --weather drizzle|rain|storm` changes only the picture.

## How it is drawn

`ambition_render::rendering::rain` draws it, in the plane view and in the card view. Rain
is at three depths: behind the houses, on the roofs, and before the player. Each drop ends
on the first thing that it meets. All of it is a few small meshes for each view, with the
plain colour material, so Android draws the same rain.

- **No rate depends on the weather.** Do not multiply the total time by a number that
  changes, because drops then move backward. Each drop has a constant rate. More rain
  makes more drops active, by a threshold.
- A drop is a function of its number and the time. There is no entity for a drop.
- `Cover` holds, for each lane of falling rain, the first thing in its way. It is built
  again for each view. It includes what is over the view, because that stops the rain.
- A thin ledge keeps the rain off for a short distance below it. Thick ground and a roof
  keep all that is below them dry.
- Houses are pictures. `rooflines.ron` states the roof of each kind: a line from the first
  frame of the art, or `Shelter`, which stops all rain.
  `scripts/regen/rooflines.py --add KIND` adds one.
- Eaves and puddles read `wet` and not `rain`, so they go on after the rain.
- `sways` in a prop sheet says how far a plant leans in the wind (`rendering/wind.rs`).
- A flash follows the player's flash setting. `Off` changes no light, and the thunder stays.
- The sound (`rain/sound.rs`) depends on what is over the ears of the first local view.

## Wet bodies in Ultra

In Ultra, rain breaks on the drawn shape of a body (`rain/on_bodies.rs`). The setting is
`RainOnBodies`. Android and the other presets keep the ordinary rain.

- One overlay covers each wet body or prop. Its shader reads the alpha of the current
  frame, because the CPU has no pixels of a sheet.
- What changes in each frame goes in the `MeshTag`. A uniform that changes makes a new bind
  group for each body.
- A body that is drawn from parts needs one composed image. Only the nearest bodies get it.
  The others keep the splashes on their box.
- Wetness is for the eye. It is not simulation state and is not saved. All the views of a
  body share one value.
- Never sample outside the frame: the next frame is on the same page.

## Pictures that rain washes away

The Rain Lab in the Sandbox has a chalk picture that loses its colour and a portrait under
glass. See [rain on a picture](../planning/engine/weather-on-pictures.md).

## Limits

- Far houses that are painted in the backdrop take no splash.
- A roof line is from the first frame. A roof that moves is not a `Roof`.
- Rain falls toward the bottom of the room, whatever the gravity is there.
- Moving platforms do not stop rain. Hanging signs do not move in the wind.
