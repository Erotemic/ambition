# `ambition_platformer2d_session` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_session** — Session construction, admitted lifecycle operations, restoration, and retirement.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`checkpoint`](src/checkpoint.rs) | A session's checkpoint: establishing one, and coming back to it (the startup resume and the death/retry reset). |
| [`death`](src/death.rs) | Actor death withdrawal and participant death consequences. |
| [`durable_horizon`](src/durable_horizon.rs) | Durable persistence for occurrence, custody, and minted-item checkpoint state. |
| [`fact_horizon`](src/fact_horizon.rs) | The world facts' checkpoint (Q164): the save's flags and quest steps go back with a death as the bag does, so a fact never stays while the object it came with is lost. |
| [`initial_body`](src/initial_body.rs) | Session startup body selection and its prepared resource bank. |
| [`join`](src/join.rs) | Start admits an unjoined participant and constructs its home body. |
| [`leave`](src/leave.rs) | A participant leaves the session: membership ends and its body retires. |
| [`lifecycle_commit`](src/lifecycle_commit.rs) | Room lifecycle admission and application receipts. |
| [`match_activation`](src/match_activation.rs) | Build, bind, and release the cast of an admitted match. |
| [`match_lifecycle`](src/match_lifecycle.rs) | Installation of match construction and lifecycle systems. |
| [`participants`](src/participants.rs) | Admitted session participants, independent of devices and controlled bodies. |
| [`party_travel`](src/party_travel.rs) | Group selection and agreement for native room admission. |
| [`reset`](src/reset/mod.rs) | New Game and the room-replay vocabulary. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback state owned by the lifecycle coordinator. |
| [`room_preparation`](src/room_preparation.rs) | Immutable room preparation inputs selected on the simulation timeline. |
| [`rooms`](src/rooms/mod.rs) | Data-driven sandbox room-set and loading-zone graph. |
| [`setup`](src/setup.rs) | Initial session bodies from prepared or live session inputs. |
| [`teardown`](src/teardown.rs) | Re-establish the process-global mirrors of live-session state at BOTH edges of a gameplay session. |

_18 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
