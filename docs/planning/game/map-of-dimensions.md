# The map of the dimensions

The root showed one card for each world file. `b68d82dc7a` and
`c007eb392c` group the rooms by dimension. The developer map shows
16 cards. Keep the moon and comet in Frontier, the voyage in Pirates
and Ninjas, the museum in Art and the halls in the Sandbox. The sandbox and
History are in one card, Development. See `the_dimensions_page_shows_one_card_for_each_dimension`
and [the manifest fields](../../../crates/ambition_menu/MODULES.md#notes).

`f0237179df` put the Mind in Automaton. Keep both gate addresses.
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

To remove them from a release:

1. Change `entry_room` in `worlds.ron`, and make another world the first and
   the `required` one. The game starts in `central_hub_complex` now.
2. Close the doors that come from other worlds to `central_hub_complex`:
   `pirate_cove`, `ninja_dojo`, `noodly_narthex`, `gnu_ton_orchard`,
   `gnu_ton_shoulders` and `primeval_trailhead`.
3. Take away the five rows of `worlds.ron`, and the `development` facilities and
   their rings in `gate_network.ron`, `gate_directory.ron` and
   `gate_portals.ron`. The capital's terminal posts `TESTING`, the hub's address.
4. Move the tests that start in the sandbox, or keep the worlds in test builds.
