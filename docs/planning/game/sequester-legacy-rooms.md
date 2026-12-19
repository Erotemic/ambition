# Move six legacy rooms out of Fantasy

Completed 2026-12-19. The six rooms now use the optional world
`legacy_rooms.ldtk`. The map groups them separately from Fantasy.
The hub door and the gate network still reach the gate stack.

| Change | Commit |
| --- | --- |
| Move `under_town_pipes`, `drain_alley`, `combat_calibration_lab`, `first_system_boss`, `gate_stack_lower` and `pirate_sky_arena` | Map assets `04b16bc` |
| Register the pack link and world | `1a4d823516` |
| Restore the six ownership records and route generator writes to the current world | Map assets `a770f89`, engine `af8f4f7cfd` |
| Exclude scratch copies from the level roster | `c47de47376` |

The [move procedure](../../recipes/ldtk-authoring.md) keeps scenery outside
LDtk. Both generated rooms reproduce without changes. The gate stack to
pirate sky round trip and the hub door work in the simulation. The gate
facility retains its existing `fantasy` network label. The map uses the
registered world of the room.

The move did not change the salt mine or its door. Both directions worked
with Interact in a headless check. The intermittent report remains unconfirmed.
