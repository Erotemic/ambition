# `ambition_breakables` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_breakables** — Destructible state, accepted damage, respawn, and collision publication.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`conditions`](src/conditions.rs) | What the breakables domain lets authored content ask. |
| [`construction`](src/construction.rs) | Lower authored placements into live domain state. |
| [`consumption`](src/consumption.rs) | Atomic consumption and inventory exchange from accepted movement contact. |
| [`creation`](src/creation.rs) | Checked runtime batches use the same placement recipe as authored destructibles. |
| [`extension`](src/extension.rs) | The breakables' extension ports: correlated results for native world-contact consumption (`world.consume_contact`, `world.consume_self`) and the destructible state a script observes. |
| [`hits`](src/hits.rs) | This tick's hits on breakables: which breakable each hit reaches, the repeat-hit rule of the swing that made it, and the strike. |
| [`observation`](src/observation.rs) | The breakables' geometry, for observation ( `docs/systems/developer-tools.md`): each breakable's impact bounds, with the causes that can strike it, inactive when broken. |
| [`overlay`](src/overlay.rs) | A breakable's part of its room's collision overlay. |
| [`returning`](src/returning.rs) | A solid that returns to an occupied place: it waits, or it moves what is there to the nearest free place (`ae::crush::SolidReturn`). |
| [`returns`](src/returns.rs) | Mirror live breakable state into the world ledgers: the due time of a respawning breakable, and the `Spent` row of one broken for good. |
| [`reward`](src/reward.rs) | Release a native pickup from the damage an object accepts. |
| [`rollback_registration`](src/rollback_registration.rs) | Register domain state for rollback. |
| [`simulation`](src/simulation.rs) | Per-frame tick for breakable feature entities: respawn countdown and the stand-to-break collapse trigger. |
| [`view_rows`](src/view_rows.rs) | The breakables' rows in the core's feature read models: the feature view index, the dynamic feature facts and the sever cuts. |
| [`volumes`](src/volumes.rs) | Publish the damage volume of each live breakable. |

_15 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
