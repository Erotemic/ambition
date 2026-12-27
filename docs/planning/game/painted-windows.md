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
   shine and the curtains. `associates_lobby_bay` and `associates_office_bay`
   (`business_associates_props.py`) are the examples.
2. In the room, set `parallax_theme` to the theme that is outdoors there.
   `OPEN_WINDOWS` in the Business generator is the example.
3. If walls stand side by side, make each drawing one unit wider on each side
   and keep its `body`. Without this, the sky shows as a thin line between them.

## Done

`business_associates_lobby`, `business_associates_offices`.

## To look at

| Dimension | Rooms |
|---|---|
| Business | `business_trading_floor`, `business_the_loop`, `business_college_lecture_hall`, `business_slop_works`, `business_surprise_supplies`, `business_loading_dock` |
| Evil | `castle_godwin_complaints`, `evil_bellows_cottage`, `evil_crumb_cottage`, `evil_springtime_academy`, `evil_springtime_cellar` |
| Science | `eureka_patent_office`, `eureka_coil_lab`, `eureka_qed_studios`, `eureka_quad`, `eureka_elevator_station`, `eureka_elevator_climb` |
| Mathematical | `math_hotel_guest_room`, `math_hotel_corridor`, `math_hotel_floor`, `math_gate_hall` |
| Primeval | `primeval_jeans_parlour`, `primeval_jeans_bedroom` |
| Magical and Brackenford | `magical_pond_cottage`, `brackenford_cooperage`, `brackenford_cottage`, `brackenford_inn` |
| Pirate and ninja | `pirate_port_tavern`, `ninja_village_morinu_house`, `ninja_village_tea_room`, `ninja_village_dojo` |
| Western | `frontier_belt_capital_freight`, `frontier_clinker_works` |
| Space | `orbital_station_service_deck`, `orbital_station_observation_deck`, `orbital_station_spoke`, `orbital_station_damaged_spur`, `orbital_station_tether_terminus` |
| Other | `intro_wake_room`, `mara_tavern`, `military_tower`, `noodly_sanctum`, `unfinished_site_office` |
