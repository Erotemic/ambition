# Capability progression and world gating

**State:** OPEN, waiting on customers. Route gating is established, and
open items 1, 3 and 4 are done. Item 2 waits until a world-mechanism,
social/knowledge or soft-pressure fact has an owner to publish it; it is
not a mechanism to build ahead of one.
**Blocked by:** a customer. Item 2 needs a fact that game content publishes,
and Jon's 2026-12-11 direction is not to manufacture gameplay customers to
close a frontier (Q55 says the same for demo content).

Acceptance was checked against the source on 2026-12-11:
- One mechanism, the prepared line on `LockWall`, decides every authored
  gate.
- `project_body_abilities` is the only production writer of
  `BodyAbilities`. Every other `&mut BodyAbilities` is a test fixture or the
  sim harness's test helper.
- Subject forms make a gate per actor.
- Durable facts have named owners: the save's boss defeats, world values
  and the occurrence ledger.

## Goal

Make exploration and progression primarily emerge from **what the controlled body
can do, what it carries/equips, and what the world has physically become**.
Explicit story sequencing remains available, but it should not be the default
representation for mechanical progression.

The engine owns reusable facts and queries. Ambition content owns which abilities,
items, characters and world events carry progression meaning.

## Current route-gating model

Authored lock walls use one prepared condition line. A bare `gated_by` value keeps
the compatibility meaning `world.flag_set <value>`; a qualified line can select a
published condition such as `body.can`, `body.fits`, `inventory.holds` or
`world.switch_on`.

`ConditionCatalog` is the extension boundary. A new gate family should normally
publish a fact/question into that catalog rather than add another wall type or a
parallel route-gating interpreter.

The physical gate result is the world collision overlay. Body collision,
projectiles and rendering consume that same gate geometry, so the authored
condition must decide one mechanical wall state rather than three independent
consumer states.

### Gate families

- **body capability:** climb, fly, morph, blink, portal use, attack/tool ability;
- **body property:** size, mass class, locomotion type, damage/resistance facts;
- **item/equipment:** physical key, tool, wearable or held capability source;
- **world mechanism:** bridge repaired, machine powered, door/switch state;
- **soft systemic pressure:** danger, traversal difficulty, hostile population;
- **social/knowledge:** cooperation or durable learned information;
- **story gate:** explicit authored sequencing when story state is the real fact.

A family does not need a route predicate before it has an authoritative fact to
read. Do not create placeholder facts merely to complete this list, and do not
make demo content only so that each family has a customer (Q55, 2026-10-04).

## Body capability authority

The current body capability layers are:

| layer | current owner | role |
|---|---|---|
| authored defaults | character/gameplay authoring | source used to construct the body |
| `AbilityBase` | body component | intrinsic authored capability set |
| `BodyAbilities` | body component | effective set read by movement/gameplay |
| `AbilityContributions` | body component | keyed lends and ceilings, one key per source |
| admitted developer mask | mechanical edit domain | a ceiling contribution on controlled bodies |
| participant progression | none | not currently a separate authority |

`AbilityBase` exists so restrictions do not destroy the body's authored identity.
`BodyAbilities` is the runtime projection, recomputed every tick by
`ambition_platformer2d_core::project_body_abilities`:

```text
effective = (base ∪ every lend) ∩ every ceiling
```

A source owns one key in the body's `AbilityContributions` and never writes
`BodyAbilities`. The current sources:

| key | source | contribution | lifetime |
|---|---|---|---|
| `dev.editable_ability_mask` | `ambition_dev_tools::contribute_editable_ability_mask` | ceiling | while an admitted mask exists |
| `dev.god_blink` | developer God Blink toggle | temporary lend of blink, precision aim and unrestricted placement | while admitted and controlled |
| `portal.transit` | `portal::withhold_wall_verbs_during_transit` | ceiling without the four wall verbs | while `PortalTransit` |
| `room.withheld_verbs` | `ambition_abilities::room_ceiling::withhold_the_rooms_verbs` | ceiling without the verbs the body's room withholds (the level field `withheld_verbs`, `RoomMetadata::withheld_verbs`) | on a player's body, while its room withholds any |

Acquired and equipped tiers stay in their own source data. An override must not
save a tier and write it back later. It adds or removes its contribution. The
projection reads the current sources, so an upgrade made during an override is
retained when the override ends. God Blink is a developer contribution, not an
inventory item or a progression unlock.

Sources write in `WorldPrepSet::BeforeIntegrate`; the projection runs between it
and `Integrate`. The contributions are declared rollback-derived: each source
rewrites its key from its own state every tick.

A grant that belongs to an activation rather than a live situation (Morph Ball,
the Ambition game's grant to its home body) is folded into `AbilityBase` when the
session is set up, through `HomeBodyAbilities`, and is not a contribution.

## Body gate semantics

### `body.can(verb)`

Reads the effective body capability set. It asks whether a body is currently
granted the named verb. This is a capability question, not an observation of the
current animation/action.

### `body.fits(height)`

Asks whether a stance the body can take fits (Q58: the body family reads
capabilities and properties, not the current action; done 2026-12-11,
`shortest_stance`). The stances are its standing box and each smaller form its
abilities grant (`crouch`: the crouch; `morph`: the morph ball), from its
`BodyForms`, at its scale, in its own frame. A body that can crouch fits a
crawlspace while it stands; a body squashed for a tick that cannot crouch does
not. Crawling and sliding have form boxes but no mechanic enters them, so they
are not stances a body can take yet. A gate that means "is crouching now" is
the distinct action-predicate mechanism, not designed until a gate needs one.
Witness: `a_body_that_can_crouch_into_the_opening_fits_it_standing`.

## Gate subject: per actor (Q54)

A body or capability gate is evaluated per actor (Q54, see
[`maintainer-decisions.md`](../maintainer-decisions.md)). A wall that needs worn
Phase Boots is open for the actor who wears them and solid for one who does not.
A party never opens one shared wall.

A condition can publish a subject form (`SubjectConditionEvaluator`,
`ConditionCatalog::ask_for`); `body.can` and `body.fits` publish one. A wall
with a subject form stands in its room's `gate_solids`, and the publisher writes
a `GatePass` for each body that satisfies it. Body steps read
`ComposedRooms::solids_for(collision, room, body)`. A projectile, a dropped item
and any reader that names no body meet the wall as solid. A wall gated on a
population fact (`world.flag_set`, `inventory.holds`) has one answer for every
body. A brain asks its movement and floor queries of the same per-body walls as
its body (queue `GATE-PER-ACTOR`, done 2026-10-03). Its line of fire and its
awareness stay on the shared walls.

## World-mechanism facts

A gate can only ask about a world mechanism that publishes a durable/current fact.
For example, `world.switch_on` has a named switch authority. A broken arbitrary
breakable is not automatically a durable progression fact merely because its ECS
component is rollback state.

When a design needs "this mechanism is in state X", first decide the semantic
owner and lifetime of that fact. Then publish a condition over it. Do not persist
every transient object in order to make a gate expression possible.

## Item/equipment and progression

Item possession is queried through the published item and custody facts. A
unique capability item may behave as an entitlement during engine development
(Q45); the game distinguishes an unlock from a physical item occurrence when the
item model is reworked.

Permanent participant-level ability progression does not currently exist as a
separate authority. If the game needs it, prefer a grant that contributes to the
controlled body's effective capabilities rather than a second parallel answer to
"can this body do X?". Possession/body switching then becomes a defined grant
transfer rule instead of reconciliation between body and participant capability
stores.

## Compound requirements

The route gate prepares one condition line. It is not a general boolean
expression language. Dialogue can compose boolean conditions in its own language;
that does not imply route gates can or should do the same.

**Landed 2026-12-10, both halves.** A condition line may join its questions
with `and` or with `or` (one of the two per line: there are no parentheses)
and put `not` before a question (`ConditionCatalog::prepare_line`). Every
consumer of a prepared line gets it, and the gate's leading `not` is now that
same word, so one reader decides what it means. A part that cannot be answered
does not pass an `and`. Witness:
`a_line_joins_its_questions_with_and_or_or_and_denies_with_not`.
The first compound customer chose the derived fact instead: GNU-ton's arena
asked "his clear and GNU2's", and the boss domain now publishes
`boss.encounter_won <boss>`, the fight that starts at a boss (it and each boss
that wakes after it, `RoomSet::boss_succession_from`). The giants he fights
beside are not members. Prefer such a fact where one owner can say what
the compound means.

## Conditions asked in a room

A question can answer differently in two live rooms: a room holds its own
writes until they settle (`HeldSaveWrites`), and a rewind of that room takes
them back. `ConditionCatalog::ask_in(room)` asks each question that publishes
a room form (`publish_room_condition`) as that room reads it, and the others
as the world does. `boss.cleared` and `boss.encounter_won` answer in a room
from the room's held defeat, as GNU-ton's native arena gate read it
(`HeldSaveView`); asked with no room they answer from the committed save.
Lock walls ask in their room.

## Conditional geometry

A `LockWall` with `gated_by` stands until its line holds. Its `locks` says
what it keeps shut: `Solid` (its box, the default) or `Climbing` (no ladder
in its box can be climbed; only a gate locks climbing). GNU-ton's arena exit
is two such walls waiting on `boss.encounter_won hall.gnu_ton`; its native
gate system (`gate_gnu_ton_arena_ladder`, its room-name match and member list)
is deleted. Witness: `defeating_him_opens_the_arena_and_his_body_going_does_not_close_it`.
Remaining native geometry gates are listed under Open work.

## Social/knowledge and soft gates

Transient perceptual memory and durable social knowledge are different facts.
Perception already owns short-lived belief/observation state. Durable facts such
as "this character knows X" need a persistence owner before a route condition can
read them.

Likewise, a "soft gate" matters only when a route planner/navigation consumer can
reason about traversability cost. Do not build a soft-gate taxonomy before that
consumer exists.

## Engine/game boundary

Prefer typed engine facts and queries when multiple systems need the same
mechanical meaning. Keep story names, character identities and progression design
in game/content layers.

Do not turn every gate into a generic quest condition. Conversely, do not let
collision, AI, UI and authoring independently infer the same capability when one
published fact can serve them all.

## Open work

1. Done 2026-12-11: `body.fits` asks whether a stance the body can take fits
   (above). A predicate over the current action (crouching, dashing,
   attacking) is a different mechanism; design it when a gate needs one. Do
   not add a generic query over arbitrary actor state.
2. Add world-mechanism, social/knowledge or soft-pressure conditions only after
   the authoritative fact they read exists. Rechecked 2026-12-11: switches
   (`world.switch_on`) and breakables (`breakable.broken`) have their
   conditions. No authored gate asks about a door, a lift or a social fact,
   so none is added (Q55).
3. Compound lines exist (above); a new compound rule that one owner can name
   is still a published fact first.
4. Surveyed 2026-12-10: after the arena, no native system gates one room's
   geometry on a condition. The remaining overlay writers are mechanisms that
   remove their own blocks when broken (Sanic's monitors, Mary-O's bricks and
   power-ups); a breakable's outcome is a fact for conditions to read, not
   a gate to author. That fact exists since 2026-12-11:
   `breakable.broken <occurrence>` (room form too), from the live body or its
   terminal ledger row.

## Acceptance

- one route-gating mechanism consumes published facts rather than bespoke per-game
  wall logic;
- `AbilityBase` remains intrinsic authority and `BodyAbilities` remains the
  effective projection consumed by gameplay;
- new restrictions/grants cannot permanently erase intrinsic capability;
- the gate subject is the actor (Q54);
- durable progression facts have a named owner and lifetime;
- route conditions do not become a second source of truth for the state they
  query.
