# `ambition_combat_port` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_combat_port** — The combat domain's extension ports, and the held-item ports of the [`wielded`] module.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`attachments`](src/attachments.rs) | The named points of a body's rig: a jaw, a saddle, a grip, a muzzle, a hand. |
| [`attack_mark`](src/attack_mark.rs) | The attack-mark port: a module shows where a blow will land, as light in its body's room. |
| [`blast`](src/blast.rs) | A blast: damage where a body is, credited to another body. |
| [`body_query`](src/body_query.rs) | Bounded body queries publish identified facts at a declared read cut. |
| [`contact`](src/contact.rs) | Physical contact facts and responses for a body's bound rules. |
| [`custody`](src/custody.rs) | The custody requests: a body takes an item lying in its room, or lets go of the one it holds (runtime authoring audit P4: the coconut swallows). |
| [`force`](src/force.rs) | A field of force a module holds over a region of its room: a wind, a tide, the low weight of space. |
| [`group`](src/group.rs) | The ports of a coordinated group: the bodies of one room that share a tag decide together, in one invocation (`docs/planning/engine/extension-domain-contracts.md`). |
| [`hold`](src/hold.rs) | A body held by another: seized, carried at a point, pummelled, thrown, released. |
| [`hud`](src/hud.rs) | A value that a script shows on the HUD. |
| [`intent`](src/intent.rs) | The buttons of a body whose brain is a module. |
| [`launch`](src/launch.rs) | The axes of an authored hit's launch direction. |
| [`ledge`](src/ledge.rs) | A body and the stage's ledges: the facts a move that reaches for a ledge reads, and the line the player sees while it does. |
| [`lightning`](src/lightning.rs) | Lightning a module shows, not one it strikes with: a bolt between two ends, and an aura on its own body. |
| [`module_entity`](src/module_entity.rs) | Module-owned entities: a module asks the world for an entity of a kind it names (a turret, a well), and the world ticks each such entity through the module, until the entity's lifetime ends. |
| [`motion`](src/motion.rs) | The body-motion ports of a wielded item: a body moves itself or sets its velocity, arms the shared movement cooldown, strikes where it is, and shows an effect or a hit mark. |
| [`place`](src/place.rs) | The words for a place and a direction that several ports share. |
| [`projectile_outcome`](src/projectile_outcome.rs) | Bounded facts from native projectile creation, interception and retirement. |
| [`ray`](src/ray.rs) | A ray: a strike along a line. |
| [`reaction`](src/reaction.rs) | The ports of a reaction to a hit: what a body does about how this tick's hits came out, decided by a module in `hit_reaction` (`ambition_extension_sdk::phases::HIT_REACTION`). |
| [`reception`](src/reception.rs) | Bounded batches of decisions from native hit reception. |
| [`ride`](src/ride.rs) | A body that summons something to ride, and the summon itself: the verbs a move that calls a mount needs, and the facts it reads to decide when the ride ends. |
| [`riding`](src/riding.rs) | A volume that rides its owner, and a burst of particles: what a conducted boss swings and shows. |
| [`slow`](src/slow.rs) | A slow on the bodies in a box: honey, glue, tar. |
| [`special`](src/special.rs) | The ports of a fighter's special: what a special move does when its fighter presses it, decided by a module in `technique_execution` (`ambition_extension_sdk::phases::TECHNIQUE_EXECUTION`). |
| [`status`](src/status.rs) | A body's statuses: state a module puts on a body and ticks there. |
| [`surroundings`](src/surroundings.rs) | What is near a body: walls, gaps, the floor and the ceiling. |
| [`targets`](src/targets.rs) | What a body may aim at: the facts a module's targeting reads. |
| [`technique`](src/technique.rs) | The trigger port of a technique a body's action scheme puts on a control slot: what pressing that slot does, decided by a module. |
| [`think`](src/think.rs) | The ports of a custom brain: a body whose brain is a `CharacterBrain::Custom` key that a module binds decides through `actor_think` (`ambition_extension_sdk::phases::ACTOR_THINK`). |
| [`whereabouts`](src/whereabouts.rs) | Where the things a scope's records name are (runtime authoring audit P5 step 3). |
| [`wielded`](src/wielded.rs) | The held-item domain's extension ports: a body uses the item it holds, pays for it from its resource bank, and is heard doing it. |

_32 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
