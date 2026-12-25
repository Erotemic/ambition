# Actor effects and modifier composition

**Scope:** source-owned contributions to a body, their application lifetime, and
their typed projections into actor semantics. Resources and payments stay with
[actor resources](composable-actor-resources.md). Immutable contribution definitions
use [capability linking and prepared facets](capability-linking-and-prepared-facets.md).
**State:** PARTIAL. Holds, poses, numeric applications, ability terms and the quasar
interval have owned lifetimes. The open work waits for customers.
**Priority:** [the work queues](../queues/README.md).

## Current authority

| Domain | Storage | Projection and rule |
| --- | --- | --- |
| Control holds | `HoldClaims`, keyed by `ApplicationKey` | `ControlHold::Claimed` clears with the last claim. Native authorities keep their own bits |
| Poses | `PoseClaims` | `ActorAnimOverride` is the winner: highest priority, then lowest key. Losing claims stay and can show again |
| Numeric values | `BodyEffects`: one `EffectApplication` for each source, with one interval for all its terms | Add terms, then multiply terms. The attribute owner applies clamps |
| Abilities | `AbilityContributions`: `set_terms` gives a source several terms that end together | Union the lends, intersect the physical ceilings, then apply access permission |
| Timed grant | One native interval supplies defense, contact and music. `PocketQuasar` in Mary-O is the example | `Empowered` has one slot for each body |

`ambition_platformer2d_core::applications` owns the identity. An `Issuer` is a native
name or an attachment occurrence with its module. A submission with no session or
occurrence identity is refused. Two entries of one attachment share an issuer. A remade
object is another issuer.

## Rules

- Keep these facts separate: effect definition, issuer, lifetime owner, application
  key, refresh key and contribution channel. The issuer is provenance. It does not own
  every lifetime.
- A source-bound claim (a script hold or pose) ends when its live source releases it or
  retires. A granted interval moves to the target body, and the end of the pickup, the
  caster or the script does not end it.
- Never overwrite an intrinsic value and restore a saved old value later. Do not keep a
  timer for each output.
- Preserve the refresh policy of each customer. A second pair of Speed Shoes refreshes
  its own pair; two script attachments hold separate claims.
- The ownership protocol is shared. The reduction laws stay typed, and each domain
  owns its own. ⛔ No central enum of mutations, `Any` registry, attribute map, effect
  language or common message bus. Core gains no dependency on combat, sprites or the
  extension host to interpret a term.
- Validate all contribution facets before publication. A facet that cannot bind
  rejects the whole application.
- No portable key contains an `Entity`, a component ID, a time stamp or an insertion
  order.
- Simple derived facts (submersion, permanent form traits, a saddle relation) do not
  need an application object.

## Activation, clocks and read cuts

An application advances one time on its declared clock, and consumers only read it. A
transform beat uses the unscaled step, so its own slowdown does not extend it. A held
move's sustain keeps its contribution, but its cadence spends only the
[action interval](../../systems/body-action-execution.md#time). A stopped body clock is
not the lifetime authority of an effect that is stored on the body.

All readers of one application see the same live or retired decision at the next
declared read cut. A hold affects the next brain read; a pose can affect the current
drawn tick. Do not move those cuts silently.

Rollback keeps the application key, issuer, lifetime and the prepared meaning that
interprets it. The claimed bit and the winning pose are derived, and they restore
atomically with their claims. The claim helpers are their only writers. If a row for a
projection leaves the snapshot, rebuild the projection before its first reader; an
identical new claim returns early and is not a rebuild.

## Withdraw a situational capability when control leaves its body

A derived source must withdraw its own term when its predicate becomes false. A query
that selects only the current beneficiaries hides the bodies that need the withdrawal.
`withhold_the_rooms_verbs` visits each body with contributions and clears only
`room.withheld_verbs` from a body with no driver. Equipment, portal and developer
terms stay. Guard: `a_body_that_stops_being_driven_leaves_its_rooms_ceiling`.

## Open work

1. **Several empowerments on one body.** The second granter keeps the traits of the
   first. Add a typed contribution set when a second real granter exists.
2. **One key for numeric terms.** `EffectSource` is a hash of a static name, and
   `ApplicationKey` uses an `Issuer`. Fold them when a script or an attachment issues a
   numeric term. That customer also decides how a native name decodes from bytes.
3. **Portable detach.** No operation detaches a live behavior and attaches it again
   under the same key. When one is added, an old release must not reach the new
   attachment.

## Acceptance

One real-path scenario must separate: two issuers against one refresh key; two terms
of one application against two applications; one owner's release against another
owner's claim; the end of one interval against a concurrent grant; a rewind before
application against a rewind before retirement; and source-bound detachment against a
granted interval that survives its issuer. Add no source-text guard, global census or
all-buff matrix.
