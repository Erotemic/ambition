# Western capital: street scale and entrance authoring

V7 is a scenery study based on V6. The city geometry is dilated by 2, including connected shelves and railway spans. Scout stays at the established preview scale of 0.82. The Authority compound and triangular gate equipment are retained at their original sizes and relocated together. The generic residential art uses a 216-unit door height and 112-unit opening width, with 268-unit ground floors and 232-unit upper floors. At the shared 0.82 preview scale, the visible source idle frames of Scout and Oiler measure about 83 and 177 units respectively. Runtime sprite scaling and collision still need verification.

- Any identifiable door on an accessible frontage must be an actual traversable entrance. Do not make decorative locked doors to imply unavailable content. Generic buildings can provide a lobby without exposing every floor.
- Doorless skyline cards are background scenery, not interactive buildings. If brought into the playable plane, author a real-size frontage and an entrance.
- `western_capital_street_entrances.json` inventories the new generic facade doors, with unique instance IDs, thresholds and a reusable lobby template. Each instance should have its own return address; the template is not a shared teleport destination with an ambiguous exit.
- The lobby study contains a return door and no fictitious upper-floor doors. Neither scene preview nor the JSON implements room transitions. Existing named venues, doors, station cars, stairs, lift clearances, and the Authority buildings still need a runtime-scale audit and real destination mapping. The saloon interior is unchanged.
- Embassy and Scout house plots remain vacant in the initial state; no new ownership or story timing is assigned.
