# The map of the dimensions

**State:** LIVE. The map has one card for each dimension, not for each world
file. No icons stand on the map inside a dimension. Keep the moon and comet in Frontier, the voyage in Pirates
and Ninjas, the museum in Art and the halls in the Sandbox. The sandbox and
History are in one card, Development. See `the_dimensions_page_shows_one_card_for_each_dimension`
and [the manifest fields](../../../crates/ambition_menu/MODULES.md#notes).

The Mind is in Automaton. Keep both gate addresses.
`the_mind_joins_the_same_network_as_the_works` uses LATENT and CELLS.
`the_mind_joins_the_works_in_both_directions` checks the side exits.

The gate terminal uses the names and order in `gate_network.ron`.
Keep the rules for discovery separate from the rules for travel.
See `the_directory_groups_only_listed_gates_and_back_restores_its_position`.

## Development: the worlds that the released game can lose

Jon (2027-01-01): Development, Special Places and the old sandbox "should be
collapsed into something that can eventually be removed for the released game."

One card on the map and one row in the gate terminal, Development, hold them:
`sandbox`, `legacy_rooms`, `hall_of_characters`, `hall_of_bosses` and
`history`. Do not put story content in these worlds, and do not add a door to
them from the other worlds.

In `dc220640f0`, release builds use the `story` selection. The first world
is Fantasy. The story profile supplies the kit, map and gate knowledge.
The build omits the Development group and its children before it reads
the world files. It closes six doors back to the hub. The gate directory
keeps only destinations that still exist.

Debug builds keep Development. Set `AMBITION_SLICE=development` for an
optimized sandbox, or `AMBITION_SLICE=story` to check the release selection
in a debug build. Run the ignored app test
`dev_checks::small_demos::story_starts_without_development_routes` with
the story selection. Check the generated hotel exits when the selection changes.
