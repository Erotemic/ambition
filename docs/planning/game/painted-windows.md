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

`business_associates_lobby`, `business_associates_offices`, and the 18 houses
of Hobford, the hill road and Brackenford (`WINDOWS` in `country_houses.py`).

Looked at, and already open: the saloon, the inn, the workshop and the
lobbies of the Western.

## To look at

| Dimension | Rooms |
|---|---|
| Business | `business_trading_floor`, `business_the_loop`, `business_college_lecture_hall`, `business_slop_works`, `business_surprise_supplies`, `business_loading_dock` |
| Evil | `evil_bellows_cottage`, `evil_crumb_cottage`, `evil_springtime_academy`, `evil_springtime_cellar` |
| Science | `eureka_patent_office`, `eureka_coil_lab`, `eureka_qed_studios`, `eureka_quad`, `eureka_elevator_station`, `eureka_elevator_climb` |
| Mathematical | `math_hotel_guest_room`, `math_hotel_corridor`, `math_hotel_floor`, `math_gate_hall` |
| Primeval | `primeval_jeans_parlour`, `primeval_jeans_bedroom` |
| Magical | `magical_pond_cottage` |
| Pirate and ninja | `pirate_port_tavern`, `ninja_village_morinu_house`, `ninja_village_tea_room`, `ninja_village_dojo` |
| Western | `frontier_belt_capital_freight`, `frontier_clinker_works` |
| Space | `orbital_station_service_deck`, `orbital_station_observation_deck`, `orbital_station_spoke`, `orbital_station_damaged_spur`, `orbital_station_tether_terminus` |
| Other | `intro_wake_room`, `mara_tavern`, `military_tower`, `noodly_sanctum`, `unfinished_site_office` |
