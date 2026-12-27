# Rooms with a painted window

**State:** LIVE. The rule (Jon, 2026-12-26): a window is an opening. It shows
the scenery that stands behind the building, with depth. It is never a picture
of a view.

**How this list was made:** a scan of the wall art that each interior places,
for art code that draws a window. Nobody has looked at each room. Look at the
room first: a window can already be an opening, or be dark on purpose. Fronts
of buildings that you see from the street are not here.

## How to change one

1. In the wall's art, leave the panes empty. Draw the frame, the bars, a thin
   shine and the curtains. `associates_office_bay`
   (`business_associates_props.py`) and `interior_window_bay`
   (`fantasy_country_props.py`) are the examples.
2. Give the room a `backdrop`: a recipe of `room_themes.json` that shows what is
   outside. Keep its `parallax_theme`: that is the skin of its floors, and an
   outdoor theme brings rain and the light of the hour into the room. The
   `window_*` recipes place each layer so that its horizon is in the window.
3. A wall is behind the play, so the view shows a little past its edges. Take
   its outer bays behind the ceiling and the side walls (`back_wall` in
   `country_houses.py`), or light shows round them.
4. If walls stand side by side, make each drawing one unit wider on each side
   and keep its `body`.

The view does not follow the hour yet. The veil of the hour covers a whole
sunlit room, and an indoor room has none. A veil behind the walls only is a
change of the engine (`rendering/daylight.rs`).

## Done

| Rooms | What is outside |
|---|---|
| Sybil's lobby and offices | the city (`business`) |
| The 18 houses of Hobford, the hill road and Brackenford (`WINDOWS` in `country_houses.py`) | the hamlet, pasture, the palisade, or the firs and peaks |
| `primeval_jeans_parlour`, `primeval_jeans_bedroom` | the jungle (`window_jungle`) |
| `ninja_village_morinu_house` | bamboo and cedars at dusk (`window_bamboo`) |
| `magical_pond_cottage` | the starlit garden (`window_starlight`) |
| `pirate_port_tavern` | the harbour (`window_harbour`) |
| `eureka_patent_office`, `eureka_coil_lab` | the institute (`window_eureka`) |
| `mara_tavern` | the unfinished land |
| `business_trading_floor`, `business_the_loop`, `business_college_lecture_hall`, `business_surprise_supplies`, `business_loading_dock` | the city (`business`) |
| `math_cafe` | the terraces (`window_terrace`); the café has a wall of its own now |
| `orbital_station_spoke`, `orbital_station_tether_terminus` | space and the planet (`orbital_truss`, `window_orbit`) |
| `evil_springtime_academy` | the Avenue: the art is open, and its theme is already the capital's |

## Looked at: nothing to do

- **Open already:** the saloon, the inn, the workshop and the lobbies of the
  Western, `intro_wake_room`, `unfinished_site_office`,
  `eureka_elevator_station`, `eureka_elevator_climb`, the rooms and corridors
  of Hylbert's hotel, `orbital_station_service_deck`,
  `orbital_station_observation_deck`, `orbital_station_damaged_spur`.
- **No window with a view:** `castle_godwin_complaints`, `eureka_qed_studios`,
  `ninja_village_tea_room` and `ninja_village_dojo` (paper and a grille),
  `noodly_sanctum` (stained glass), `business_slop_works` (tall lights),
  `evil_springtime_cellar`, `math_gate_hall`, `military_tower`,
  `frontier_belt_capital_freight` (the cellar of the post).
- **A front seen from outside:** `eureka_quad`, `frontier_clinker_works`.

## Left: a map edit in `evil.ldtk`

`evil_bellows_cottage` and `evil_crumb_cottage` have open windows, but the
inside of Castle Godwin stands behind them. Give each room the level field
`backdrop: "window_moor"` and keep its theme. The recipe is in
`room_themes.json`: the dead ridges of the moor and the roofs of the hamlet. The
field is defined in `evil.ldtk` already.
