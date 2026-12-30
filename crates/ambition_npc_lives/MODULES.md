# `ambition_npc_lives` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_npc_lives** — The daily lives of residents: what each one plans for its hours, where it sits, sleeps and plays, whom it meets, what it knows, and the trips it goes on with others.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`activity`](src/activity.rs) | What a resident is seen doing: the row of an instrument or a task. |
| [`expedition`](src/expedition.rs) | Scheduled and requested group trips. |
| [`gathering`](src/gathering.rs) | A shared activity for bodies seated at the same table. |
| [`knowledge`](src/knowledge.rs) | What each resident learns in play, and the news that passes between residents who meet: the per-character knowledge of the story mechanics plan (SM5, `docs/planning/game/story-mechanics.md`). |
| [`law`](src/law.rs) | Each law keeps the debts of the bodies that witnesses could identify. |
| [`life`](src/life.rs) | A life: a body that follows an authored plan (RADIANT-NPC-HTN). |
| [`office`](src/office.rs) | An office that its holders pass on in person. |
| [`performance`](src/performance.rs) | Instrument activities use the body's furniture contacts and item custody. |
| [`property`](src/property.rs) | What a player breaks that belongs to somebody who sees it. |
| [`rollback_registration`](src/rollback_registration.rs) | The rollback state of residents' daily lives. |
| [`seating`](src/seating.rs) | Residents on furniture: the seats that they keep, a sleeper that a press wakes, and the instruments that a player can take. |
| [`social`](src/social.rs) | Authored relationships and the harm a resident witnessed. |

_12 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
