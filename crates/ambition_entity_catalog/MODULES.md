# `ambition_entity_catalog` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_entity_catalog** — Entity-contract + moveset vocabulary — the gameplay-truth schema.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`action_scheme`](src/action_scheme.rs) | Device-free character action vocabulary. |
| [`authoring`](src/authoring.rs) | The primitives a character's move table is written with, shared so that a new character does not start by copying another. |
| [`beats`](src/beats.rs) | The notes of a move that its player can press on ([`MoveSpec::beats`]). |
| [`brain_profile_ref`](src/brain_profile_ref.rs) | Naming a shared autonomous-controller policy, in the two forms an authored reference and a resolved identity need to be. |
| [`detonate`](src/detonate.rs) | The authored key of a move that ends its own mover in a detonation. |
| [`ground_ring`](src/ground_ring.rs) | The outline of the rings that open on the floor under a character. |
| [`hazard`](src/hazard.rs) | What an authored technique puts in the world that can hurt somebody, and the laws by which it gets there. |
| [`launch`](src/launch.rs) | The launch law. |
| [`mana`](src/mana.rs) | The main game's Mana, as authored data: its identity, its pool and its refill rate. |
| [`move_section`](src/move_section.rs) | The move family's own artifact section. |
| [`opening`](src/opening.rs) | When a move pays: the moment it is made for, read from what the move does. |
| [`placements`](src/placements.rs) | Pure authored placement schema lowered into runtime behavior by higher layers. |
| [`portal_cut`](src/portal_cut.rs) | Authored payload for a portal cut: a slash that opens one end of the body's own portal pair where it cuts. |
| [`prop_appearance`](src/prop_appearance.rs) | Appearance data shared by scenery and feature placements. |
| [`smash_bolt`](src/smash_bolt.rs) | Authored payload for the steerable bolt technique. |
| [`smash_bomb`](src/smash_bomb.rs) | Authored payload for dropping a bomb. |
| [`smash_butterflies`](src/smash_butterflies.rs) | Authored payload of the butterfly that multiplies: `smash.butterflies`. |
| [`smash_capture`](src/smash_capture.rs) | Platform-fighter capture vocabulary: grab, pummel, and throw. |
| [`smash_conceal`](src/smash_conceal.rs) | Authored payload for hiding a body for a moment. |
| [`smash_counter`](src/smash_counter.rs) | Authored payload for a counter stance. |
| [`smash_flight`](src/smash_flight.rs) | Authored payload of a flight along a drawn way: `smash.flight`. |
| [`smash_flyline`](src/smash_flyline.rs) | Authored payload for a flyline recovery. |
| [`smash_form`](src/smash_form.rs) | Authored payload for a special that changes its fighter's form: a fighter with two looks, each with its own kit and body (Oiler and his max-power form), swaps between them with a move, as a platform fighter's transforming character does. |
| [`smash_hit_grab`](src/smash_hit_grab.rs) | Authored payload for a hit-grab: a strike that seizes the body it struck. |
| [`smash_homing`](src/smash_homing.rs) | Authored payload for a homing dash. |
| [`smash_lifesteal`](src/smash_lifesteal.rs) | Authored payload for lifesteal: a strike that mends the body that struck. |
| [`smash_limit`](src/smash_limit.rs) | Authored Limit-meter fill policy and the technique that fills the meter directly. |
| [`smash_mark`](src/smash_mark.rs) | Authored payload for a delayed mark applied by a damaging hit. |
| [`smash_mine`](src/smash_mine.rs) | Authored payload for a remotely triggered mine. |
| [`smash_places`](src/smash_places.rs) | Authored payloads of two places that a move leaves behind: a point that pulls foes (`smash.gravity_well`) and two doors (`smash.two_doors`). |
| [`smash_portal`](src/smash_portal.rs) | Authored payload for placing a linked portal pair as a recovery. |
| [`smash_prism`](src/smash_prism.rs) | Authored payload of a pane that bends a shot into three: `smash.prism`. |
| [`smash_radical`](src/smash_radical.rs) | Authored payload of Radical Ascent: `smash.radical_ascent`. |
| [`smash_recoil`](src/smash_recoil.rs) | Authored payload for recoil: a strike that costs the body that struck. |
| [`smash_repertoire`](src/smash_repertoire.rs) | Standard Smash action grammar and repertoire bookkeeping. |
| [`smash_ride`](src/smash_ride.rs) | Authored payload for summoning and riding a mount. |
| [`smash_riposte`](src/smash_riposte.rs) | Authored payload for a body-anchored follow-up strike. |
| [`smash_seeds`](src/smash_seeds.rs) | Authored payload of two shots that part from each other: `smash.diverging_seeds`. |
| [`smash_seeker`](src/smash_seeker.rs) | Authored payload for the seeker: a shot that locks one foe and follows it. |
| [`smash_sleep`](src/smash_sleep.rs) | Authored payload for a temporary action lock presented as sleep. |
| [`smash_spring`](src/smash_spring.rs) | Authored payload for placing a temporary spring on the stage. |
| [`smash_stand_in`](src/smash_stand_in.rs) | Authored payloads for bodies that stand in for a fighter. |
| [`smash_teleport`](src/smash_teleport.rs) | Authored payload for teleport movement. |
| [`smash_tether`](src/smash_tether.rs) | Authored payload for reeling a fighter toward a ledge. |
| [`smash_time_dilation`](src/smash_time_dilation.rs) | Authored payload for temporarily slowing a body. |
| [`smash_trapdoor`](src/smash_trapdoor.rs) | Authored payload for entering and leaving the submerged body mode. |
| [`smash_vitality`](src/smash_vitality.rs) | Authored payload for changing the mover's own health. |
| [`verbs`](src/verbs.rs) | The verb ids of a moveset, and how an aim direction picks one of them. |
| [`wind_and_hold`](src/wind_and_hold.rs) | The volumes that move a victim and do not launch it: a gust and a hold. |

_49 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
