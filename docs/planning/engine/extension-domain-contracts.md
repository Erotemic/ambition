# Procedural extensions and domain contracts

**Scope:** port, request and observation semantics for procedural extensions.
The [extension model](extension-model.md) owns the architecture. The
[state contract](extension-state-and-execution.md) owns extension state. No generic
replacement for Bevy, domain scheduling or combat arbitration is proposed.

## Place the behavior before adding an interface

| Need | Correct owner | Incorrect shortcut |
| --- | --- | --- |
| Compose a known move, encounter or interaction | Existing authored domain values and preparation | New script runtime for data the domain already expresses |
| Compute a graph, strategy, quest predicate or boss algorithm | Procedural module and its registered state | New core opcode for that named mechanic |
| Apply a hit, move a body, transfer an item or establish custody | Existing domain admission and reducer | Extension setter for health, velocity, inventory or relation fields |
| Add a fundamental geometry, movement or rendering service | Bevy-native engine plugin/domain | Reimplement the service privately in every module |
| Observe what an NPC knows | Perception/knowledge projection selected by its authority | Giving every brain an unrestricted world snapshot |
| Inspect authoritative state for tools or a game rule | Explicit read-only diagnostic/rule projection | Treating all observations as belief or all callers as omniscient |

Procedural power means arbitrary computation and new owned state. It does not mean
arbitrary mutation of other owners. A missing reusable service is engine work;
subsequent algorithms using that service remain module-only edits.

### Complete native operations (SA3)

The [semantic authorability campaign](semantic-authorability.md) selects
customer-driven improvements to this contract. A semantic operation must
encapsulate its mechanical invariants behind the appropriate native owner or
explicit cross-domain admission boundary. A caller should not have to assemble
a correct state by independently changing inventory, custody, entity identity,
combat state, room membership or presentation. A shared helper that leaves
those obligations to each caller is not completion.

Start with an actual authoring operation (for example, drawing and throwing
an owned item, or requesting a combat action). Trace admission, execution,
refusal, completion, lifetime and replay in source and native witnesses.
Determine which obligations are truly mechanical and which are orchestration
or presentation. Migrate overlapping input, AI, direction and procedural
paths to the same native execution where their semantics match. Distinct
semantics or genuine policy differences remain explicit; no universal command
bus is selected. Presentation observes admitted facts and owns depiction,
not inventory accounting or custody. Expose the operation using existing
ports/data/SDK, and prove a real caller no longer has to reproduce its hidden
protocol. Preserve the contract card below and existing positive, negative
and replay evidence where applicable.

**First customer, landed 2026-12-10: the item gestures and the fetch
errand.** A script's `story_command` carries an action reply, and the
command runner settled it `applied` when the command was accepted. For
`actor.draw`, `actor.throw`, `actor.throw_at` and `actor.fetch` that was
before anything happened: the hand changes at the gesture's beat, the item
is taken when the errand ends, and either can fail there. A script caller had
to poll `actor.holds` and guess at a failure, which is the scene's hidden
protocol (`WaitFor` then `Branch` on the same condition in both raid
scenes). Now each of these commands is `Queued` when it asks for a result,
and the native owner settles the ticket at the real outcome:
`item_drawn`/`item_thrown` with the object as subject, `draw_made_nothing`,
`throw_let_go_of_nothing`, `item_fetched`, the errand refusal's code
(`hand_full`, `no_route`, `item_gone`, ...), and `canceled`
(`errand_replaced`) when another direction replaces the errand. A canceled
gesture changes nothing at its beat and gives a draw's quantity back. A
command that asks for a result names one body. A fetch with a full hand is
refused when it is asked instead of failing at the item. The scenes'
commands, which ask for no result, behave as before: the 19 `app_it` tests
of the intro raid (played and skipped under the sync test), intro training,
the dog's errands and scripted action results pass, with a unit witness for
a draw answered at its grip.

**Second customer, landed 2026-12-10: `actor.walk_to`.** A scene that sent a
body somewhere polled `actor.arrived` or `actor.walk_failed`. Now a walk that
asks for a result names one body and is `Queued`. The visit keeps the ticket,
and `settle_visits` settles it when the walk ends: `arrived` (applied),
`no_route` or `execution_failed` (failed), or `canceled` (`walk_replaced`)
when another direction replaces it. `errand::cancel_replaced` cancels both
the errand's ticket and the walk's. `form_up` keeps its immediate answer: a
formation moves several bodies. (`leave_through` answered immediately here;
it now answers at its crossing, below.) A refused crossing now settles the errand's ticket too
(`no_room_to_arrive`, `cannot_leave_whole`), and a fetch whose body leaves
through the ledger is `canceled` (`body_left_live_rooms`); before this, both
left the caller waiting. The headless scenario asks the way a script does:
`Scenario::result_of` begins its request under an installed asker module's
entry. A reply from an entry that no module declares loses its authority at
the next cut, and the scenario's first try, made from an invented entry,
was dropped silently for exactly that reason. The hub dog's walk to the
basement's NPC door answers `arrived`
(`a_fetch_said_in_the_authors_words`).

**The production scenes use the results, 2026-12-10.** The intro raid
scenes polled a stand-in: `Command` a draw, `WaitFor` `actor.holds`, then
`Branch` on the same condition, and a throw followed by a six-second wait
whether it let go or not. A cutscene could not ask for a result, because
replies were for script modules. Now the cutscene beat
`Attempt(line, seconds_at_most, then, otherwise)` asks its line for a result
under a native caller entry (`native::cutscene/<script>`) in its room root's
mailbox. `action_results::NATIVE_ENTRY_PREFIX` exempts that entry from
source retirement, and delivery retires its rows as unbound, because no
module handles them. The beat plays `then` on `applied` or `completed`, and
`otherwise` on any other ending or on silence for its hold. The open request
number is kept in the cutscene's runtime (rollback schema 590), so a rewind
puts the question back with the mailbox that holds its answer. Both raid
scenes now draw, throw and (for the breacher) walk through `Attempt`, and
"He's got another one" is said only when he drew one.
Evidence: the cutscene witness (each answer, silence, skip, a choice that
ends the scene, the snapshot) and 35 `app_it` tests: the brute scene played,
skipped and with Dennis behind him, the barn door, the Creator's lines, the
rollback schema and scripted action results.

**Third and fourth customers, landed 2026-12-10: `actor.leave_through` and
`actor.fight`.** Both answered when they were accepted, so their callers polled
`actor.departed`/`actor.departure_refused` and `actor.beaten`. Each now asks
for one body and is `Queued`.
- **A departure** keeps its ticket on `Leaving`, not on the walk, so it does
  not answer `arrived` at the zone. It answers at the crossing: `departed`
  when the body went into a live room, a dormant room or out of the world;
  failed `no_room_to_arrive` or `cannot_leave_whole` when the crossing is
  refused; failed `no_route` or `execution_failed` when the walk to the zone
  fails.
- **A fight** inserts `Fighting { foe, reply }` (rollback row
  `actor.fighting`), and `settle_fights` answers `foe_beaten` when the foe is
  at its beaten floor or down, failed `fighter_beaten`, or canceled
  `foe_gone`/`fighter_gone`.

`errand::cancel_replaced` cancels all four answered directions
(`leave_replaced`, `fight_replaced`), and `actor.release` drops a fight.
Evidence: the actor's 572 unit tests and 227 `app_it` tests (departures,
fights, the boss stage, the raid, riders, gates, fetches, walks and
scenarios). Four Hylbert's Hotel tests first failed on a stale map
checkout; they pass with the submodule at its pin.
In the composed game, the hub dog's exit with the Blink (XR3) is asked
through the scenario harness's non-blocking `ask` and answers `departed` at
the crossing.

**What each operation answers, and what a cancellation does, declared where
it is published (2026-12-10).** A review found two gaps. The results a
command answers were prose in its summary, and the task packet guessed
"answers a result" from the word `reply` in the handler's body. And
cancelling an `authored.command` ticket was `PendingTicket` for every
command, which publishes `canceled` while the ticket is submitted or
admitted. A queued walk, departure, errand or fight is admitted the whole
time it runs, and its owner never checks the ticket. So a script's
`cancel_action` answered `canceled` while the dog walked on and later
arrived. A scene's `Attempt` that ran out took `otherwise` and left the work
running, whether the scene wanted that or not.
- A command whose work goes on after it runs is published with
  `publish_deferred_command(descriptor, run, Deferred { outcomes, cancel })`.
  `outcomes` are the `ActionOutcome`s its owner publishes. `cancel` is
  `DeferredCancel::PendingTicket` (its consumer checks the ticket before
  acting: draw, throw, `throw_at`, `world.set_flag`, the room-look cycle,
  `encounter.start`/`signal`) or `DeferredCancel::Owner(fn)`. A command
  published to answer at once that queues work is an error (logged, and a
  debug assertion).
- `authored.command` cancels through `cancel_authored_command`. A request not
  yet run is stopped. Queued work is offered to each declared owner:
  `cancel_directed_work` stops a walk, a departure not yet across or an
  errand. The body is sent to where it stands, with no one to answer, and
  its brain preset is started again (a new direction does the same, and the
  old preset was still on its route leg), so the walk ends there as if it had
  arrived. What the body does after that is its preset's, as after any
  arrival; it stays held by the scene until `actor.release`. It refuses
  a fight (`cancel_owner_refused`), because the provocation is the body's own
  and it fights on. Work no owner holds is in a ticket-checking queue, and is stopped.
- A caller that stops waiting does not cancel. The cutscene `Attempt` beat
  says what happens when it runs out: `if_late: Abandon` (the default; the
  work goes on and still answers its ticket) or `if_late: Cancel` (the
  playback cancels through the owner, then takes `otherwise`; an answer that
  came in the meantime decides the branch; a refusal is logged and the work
  goes on). The intro's draws, throws and the breacher's walk cancel, so a
  breacher who did not reach his mark throws from where he stands, and a
  throw that did not happen keeps the charge for the scene's stow. The beat's
  choice is in its snapshot (rollback schema bumped).
- Two more production scenes ask instead of polling: `boss_leaves_the_stage`
  asks the boss's departure (`Attempt`, answered at the crossing or refused
  at once), and the intro brute's last walk is an `Attempt` instead of an
  unbounded `actor.arrived` wait.
- Discovery reads the declarations: `operation_reference` (app tools)
  generates `docs/sdk/authored-operations.{md,json}` from the assembled
  game's catalogs, and the task packet reads that.

Evidence: `a_wait_that_runs_out_is_not_a_cancellation` (a cancelled walk
ends where the dog stood and answers `caller_canceled`, an abandoned one goes on to `arrived`, a
late cancel is refused, and a scene's `Attempt` leaves or cancels as it says),
the actor witness that a walk is cancelled and a fight is not, and the cutscene
witness that a cancelling `Attempt` holds for the cancellation, survives a
rewind, and then takes `otherwise`.

**A cancellation is settled by the operation that admitted it (fourth
iteration, 2026-12-10).** The review found two gaps in the paragraph above,
both confirmed in the source. A draw was `PendingTicket`: its quantity left
the goods when the command ran, the cancellation answered `canceled` at
once, and the quantity came back only when the gesture reached its grip.
So an `Attempt`'s `otherwise` ran while the bomb it might need was still
reserved. And `cancel_authored_command` offered the ticket to every
registered owner and treated "nobody claims it" as success.
- The mailbox's pending ticket records the operation that admitted it
  (`admit_action_into`, called by the command runner; rollback schema 593).
  `cancel_authored_command` dispatches to that command's declaration and to
  no other. An owner that does not hold the work refuses
  (`cancel_work_not_held`); nothing turns that into a success.
- A domain handler and a command owner answer the same type,
  `Result<(), ActionCancellationRefusal>`. `Ok` means the owner settled
  everything before answering. The refusals keep four cases apart:
  answered first (`cancel_already_terminal`, found by the mailbox), the
  irreversible part happened (`cancel_application_started`: an invoked
  object method, a gesture past its beat), the work goes on by itself
  (`cancel_owner_refused`: a fight), and lost work (`cancel_work_not_held`).
  An object method that was already invoked now says
  `cancel_application_started` rather than `cancel_owner_refused`.
- Draw, throw and `throw_at` have an owner, `cancel_item_gesture`. Before the
  beat it ends the gesture and puts a draw's quantity back in the goods
  before it answers. A throw's object stays in the hand. `PendingTicket` is
  now documented as being for queued requests that hold nothing:
  `world.set_flag`, the room-look cycle, `encounter.start`/`signal`.

Evidence: `a_cancelled_draw_gives_its_bomb_back_before_it_answers` (the bomb
is back when the cancellation answers and is drawn again at once; repeated
and late cancellations are refused; a cancelled throw lets go of nothing),
`a_scene_that_cancels_a_draw_is_settled_the_same_on_every_rewind` (a scene's
cancelling `Attempt` under the GGRS sync test), the actor witness
`a_cancelled_gesture_gives_back_what_it_held_before_it_answers` (it also
covers a gesture past its grip and lost work), and the authored-command
witness `a_cancellation_goes_to_the_operation_that_admitted_the_ticket`.

**The hand's mechanics moved to their owner, 2026-12-10.** A review found
the result protocol complete but the mechanics still in the caller. The
scene's draw (`make_drawn_object` in the actor's direction) allocated the
object's identity, spawned it into the session and room, recorded its
custody and refolded the body's repertoire. Letting go was written three
times, in the player's throw press, the ability group's release and the
scene's throw, and the copies differed on what a refused let-go does to the
hand. Now `ambition_held_items` owns both:
- `draw_into_hand(world, body, item)` mints an object straight into an
  empty hand, with identity, session, room, custody, material and
  repertoire set together, or returns a `DrawRefusal` that changes nothing.
- `HandLetGo::let_go(...)` is the one let-go. The hand's `HeldSource` decides
  what it makes: an object is returned, a stock is spent (and re-arms on a
  throw), the body's own equipment is minted, and a prop is not let go. A
  `LetGoFailure` names whether the hand emptied, and its codes are the ones a
  script's release reads (`nothing_held`, `no_room_to_release`).

The actor's direction now only times the gesture and aims the arc. The press
only reads the gesture, and the ability release only places the sling's
anchor.
Evidence: the held-items (63), abilities (64) and actor (572) unit tests,
and 142 `app_it` tests that throw, drop, draw, release, carry, stow and
fetch, including the intro raid scenes.

## Keep protocol dependencies small

The portable core supplies schema/wire primitives, checked call handles, execution
context and diagnostics. It does not import every domain's payloads. A domain owns
its pure port values in an existing dependency-light owner where possible. Extract
a leaf only when a real module consumer needs those values without the runtime.

```text
pure port values <--- module binding
       ^
       |
owner adapter ---> domain runtime
       |
       +--------> extension host executor

composition installs owner adapters; executor does not import composition
```

An in-process adapter may use normal typed Rust/Bevy APIs. Portable bindings lower
one versioned domain contract to bounded values. Avoid a closed central
`AllEngineRequests` enum, reflection-based `get_component(name)` API, generic
mutable property bag, or SDK feature that imports the entire facade. An adapter
crate is justified only by a dependency direction that needs it; not one per
message or one wrapper per existing function.

## What installing a port proves

Install descriptor, implementation, version, phase, access scope and failure
policy together. A module requirement matches that installed offer. The existing
`InstalledTechniques` / `TechniqueSupport` split is a model of handing plain data
into admission, not permission to move runtime authority into the pure catalog.

For each first port, the implementation packet must fill this contract card:

| Field | Required answer |
| --- | --- |
| Semantic operation | Domain action/fact, not a private component field |
| Owning implementation | Source symbol for validation, reduction and result publication |
| Scope and grant | Who may call, for which subject/instance, and who issued that grant |
| Time | Public phase, input cut, earliest consume point and result availability |
| Read model | Fields, units, coordinate frame, knowledge scope and absence behavior |
| Ordering | Selection/reduction rule and tie-break, including which owner defines it |
| Bounds | Input/output/allocation limits, overflow and pagination behavior |
| Lifetime | Cancellation, owner retirement, result retention and handle invalidation |
| Replay | Which inputs/queues/results/cursors restore; what is derived |
| Evidence | Behavior test plus deliberate faulty implementation that makes it fail |

Do not ship a row with `TBD` as an active callable offer. A missing port is
unavailable, not a no-op. Optional integration is explicit at module admission;
required mechanics cannot disappear behind `Option` or an empty resource.

## Link body techniques to installed execution

**Follow-up from the source review of 2026-11-29 at `c903d99e8c2e`; landed 2026-11-30 (below).** A valid
module and a valid character row can still name different actions. The
[project source watcher](../../../game/ambition_app/src/app/source_pairing.rs)
publishes changed code and content together. That establishes one candidate;
it does not establish that each required body technique has an executor.
Keep the completed paired-publication and
[L2](capability-linking-and-prepared-facets.md#l2--link-one-candidate-across-two-mechanical-owners)
receipts. Extend their selected-generation link with this missing relation.

Pulse Forge supplies the first counterexample. Its
[character row](../../../examples/projects/pulse_forge/content/characters.ron)
puts `Technique("pulse_forge")` on Projectile. Its
[module](../../../examples/projects/pulse_forge/modules/pulse_forge.rhai)
selects `pulse_forge` on `technique_use`. Change only that selector to
`pulse_forge_typo`. The module still has valid code, ports and state. The
character still supplies the same action to `derive_action_scheme`.
`resolve_control_slots` routes the edge and clears the ordinary projectile
verb, but `queue_technique_uses` filters it out because no admitted selector
matches. The source path has no candidate refusal for this relation. This
review did not run the edited project.

The existing `prepared::admission_refusals` is useful precedent: it checks
each authored move effect against `TechniqueSupport`, including nested
references. It does not check a body's `ActionGate::Technique` bindings.
`install_module_technique` also concerns move effects, not this control-slot
route. Do not treat those checks as proof that body actions have execution.

The owning execution route must supply its offer with its implementation.
For a module, use the selected admitted entry, trigger selector and phase.
For native behavior, install the offer with the systems that perform it.
Native routes are required: Sanic's `spin_dash`, MaryO's `run` and form
change, and possessed boss actions already use technique gates. MaryO's run
has coordinated readers; a possessed boss reads the press before the gate
and uses the gate to prevent a second move. Do not require a script selector
or exactly one system per technique. State the route's input and consume
point in the offer.

Link required character, equipment and ruleset bindings to these offers in
the complete selected candidate. Run that link at startup and for code-only,
content-only and paired edits. An invalid candidate keeps the last good
generation. Its diagnostic names the authored source, control slot,
technique and missing selected execution route. An unused module entry is
not an error. An intentionally optional action needs an explicit optional
binding; it cannot silently consume a required slot.

Use the same linked action definition for prompts, control admission and
execution selection. Recheck live body permission, cost and cooldown at
consumption. Do not cache those mutable facts in the content generation.
Do not add an independent string allowlist or make the runtime hide broken
bindings. The migrated route must remove the per-tick scan of all admitted
entries as its authority for whether an authored action exists.

**First proof:** run Pulse Forge with the valid pair; refuse the selector-only
rename while the old action still works; accept a matching binding and
selector rename in one candidate. Cover both startup and development reload.
Then preserve one native route, including its real read/consume order, with
no placeholder script. Completion deletes the migrated duplicate support
check and uses one linked offer for both the prompt and dispatch decision.
The [current review](implementation-review.md#link-authored-actions-to-their-executors)
sets this work beside the other implementation priorities.

**Slicing (2026-11-30).** The authored technique bindings as found:
- **Module routes:** `eye_laser`, `contextual_blink`, `contextual_blink_2`
  and `contextual_blink_3` are linked Rust module entries; `lightning` is a
  shipped Rhai script; `pulse_forge` belongs to the example project.
- **Native routes:** Sanic's `spin_dash` (the rules' `DrivenTechniques`,
  `ball_dash.rs`); MaryO's `run` (`mary_o_forms.ron`, `movement.rs`) and its
  cosmic transform (`cosmic.rs`).
- **Boss possession:** it builds its gates from move ids at runtime. It is a
  native route with no authored binding.

The slices:
1. A native route registry beside the action scheme, and the census of
   required bindings over characters, equipment grants and rules techniques.
2. The link on module staging (code-only and paired), so a selector-only
   rename is refused while the old action keeps working.
3. The same link at content admission (content-only and paired) and at
   startup.
4. `queue_technique_uses` and the prompt read the linked offer, and the
   per-tick scan of admitted entries is deleted.

**Slices 1–2 landed 2026-11-30.**
- **Native routes.** `NativeTechniqueRoutes` in
  `ambition_characters::action_scheme` is filled by
  `declare_native_technique_route`, called by the plugin whose systems read
  the edge. Sanic declares `spin_dash` and `transform`; MaryO declares `run`
  and `transform`.
- **Census.** `technique_link::required_technique_bindings` in the runtime
  collects the running content's bindings: catalog characters' techniques,
  every equipment row's technique grants (including levels), and every rules
  scope's `DrivenTechniques` (`DeclaredRules::declared`).
- **Host hook.** The host gained `reload::link_candidates_with`, run on every
  module candidate before it is staged.
- **The link.** `link_module_candidate` refuses a candidate that takes away
  the route of a binding the running generation serves. The diagnostic names
  the source, slot and technique. A binding no route served before does not
  refuse an unrelated code edit; the startup link (slice 3) owns that case.
- **Paired edits.** `source_pairing` stages modules that publish with a
  content candidate under `ModulesStagedWithContent`, so their link belongs
  to that candidate's admission (slice 3). A matching rename is accepted
  today.

A temporary probe (not kept) ran the Pulse Forge project. A selector-only
rename to `pulse_forge_typo` was refused, with the message `character
forge_keeper / Projectile / technique "pulse_forge": no selected module entry
executes it any more`. Nothing was published, and the old route stayed
admitted. A matching selector and binding rename (`pulse_forge_two`) in one
save published.

**Slice 3 (content admission) landed 2026-11-30.** `request_reload` runs
`technique_link::link_content_candidate` after it builds the candidate
character catalog, and before the cast is staged. The selected routes are
the native ones plus the staged module candidate's selectors, or the running
module set's when nothing is staged. A paired rename is therefore linked
against the code it publishes with. The same regression rule applies: a
candidate binding with no selected route is refused (`MoveReload::Refused`,
naming the source, slot and technique) unless that same source and technique
was already unserved in the running content.

A temporary probe (not kept) on Pulse Forge covered four cases:
- A content-only rebinding to `pulse_forge_typo` was refused, and the keeper
  kept `pulse_forge`.
- The control, rebinding to `run` (a native route), published within the
  same 120 frames.
- A selector typo saved with an unrelated content edit was refused as a pair,
  and nothing was published.
- A matching rename in both published.

**Item candidates landed 2026-11-30.** The content link reads the candidate
pack's item catalog (`wears` and every `levels` row), so a new item grant
with no route refuses the reload. A grant that was already unserved in the
running catalog does not. A temporary probe (not kept) added a
`probe_unserved` grant to the fireball row: it was refused, and the
unchanged catalog was accepted. Driven-technique rules are declared in
Rust (`DeclaredRules<DrivenTechniques>`), so they change only with a build,
and the startup link checks them.

**Startup link landed 2026-11-30.** `technique_link::link_at_startup` runs
once in `Startup`, after `ExtensionHostPlugin::finish` has admitted the
first module generation. It is not in the sim schedule: a whole-world reader
there conflicts with every writer, and the match-verdict ordering guard
counted that pair. With no last good
generation to keep, an unserved binding refuses the start, and the panic
names each source, slot and technique. A measurement before the change
found 9 bindings in the shipped sandbox and intro compositions, all served.
A temporary probe (not kept) started Pulse Forge with its binding renamed to
`pulse_forge_typo`. The start was refused, naming
`character forge_keeper / Projectile / technique "pulse_forge_typo"`.

**Slice 4 (linked dispatch) landed 2026-11-30.** The admission's prepared
dispatch (`PreparedDispatch::selectors_of` and `bound_to`, built once per
admission) is the one module route relation:
- `technique_module_routes`, which every link reads, takes the
  `technique_use` selectors in the `TECHNIQUE_EXECUTION` phase from it. An
  entry on that port in another phase is never triggered, so it no longer
  counts as a route.
- `queue_technique_uses` asks it whether a technique has a module route,
  and the per-tick scan of every admitted entry is deleted.

The prompt names each bound technique by its slot without a separate support
check. The link refuses any binding with no route, so a named technique
always has one. Permission, cost and cooldown are still checked live at
consumption.

## Installed ports

Each port's contract card is in the doc comment of its value type. The full
list, with witnesses, is in I4 of the [packet catalog](fast-iteration-implementation.md).

| Port values | Ports |
| --- | --- |
| `crates/ambition_boss_special_port` | `ambition.boss.special_cast`, `ambition.boss.summon`, `ambition.boss.conduct` and its requests |
| `crates/ambition_combat_port` | `ambition.combat.damage_box`, `ambition.combat.held_damage_box`, `ambition.combat.riding_hitbox`, `ambition.combat.slow_bodies`, the wielded-use and module-entity ports (with the module items: `ambition.world.spawn_module_item`, `ambition.world.item_state`, `ambition.world.owned_entities`, `ambition.world.end_owned_entity`), a flown module entity (`ambition.world.move_module_entity`, `ambition.world.spawner_body`, `ambition.world.toucher_credits`), a ledge ahead of a body, whether it stands and the line it shows (`ambition.body.ledge_ahead`, `ambition.body.on_ground`, `ambition.feedback.body_line`), the stick a fighter's move aimed with (`ambition.fighter.aimed_stick`), a summoned ride and what ends it (`ambition.world.summon_ride`, `ambition.body.ride`, `ambition.body.saddle`, `ambition.body.presses`, `ambition.body.tumbling`, `ambition.body.room`, `ambition.mount.dismount`, `ambition.body.hold_course`, `ambition.world.dismiss`), the contact ports (`ambition.body.contact`, `ambition.body.contact_bounce`, `ambition.body.contact_cue`, `ambition.body.contact_threat`, `ambition.body.control_hold`, `ambition.body.pose_pin`, `ambition.combat.kinetic_hazard`, `ambition.body.defeat`), a technique on a body's control slot (`ambition.body.technique`), the special ports (`ambition.fighter.special`, `ambition.combat.body_strike`, `ambition.combat.sleep_area`, `ambition.resources.refill`, `ambition.combat.parry_window`, `ambition.body.change_form`), the status ports (`ambition.body.hold_status`, `ambition.body.status_tick`, `ambition.body.time_scale`), the foes of a body (`ambition.combat.foes`), the reaction ports (`ambition.combat.parried`, `ambition.combat.answer_parry`, `ambition.combat.struck`), a blast and the credit that names a scope (`ambition.combat.blast`, `ambition.combat.credit`), a status's clock and the in-play fact (`ambition.body.status_clock`, `ambition.body.in_play`), a held field of force (`ambition.world.held_force`) |
| `ambition_projectile_spec::ProjectileSpawnPort` | `ambition.projectiles.spawn` |
| `crates/ambition_portal_port` | `ambition.portal.held_pair` (v2: an end's depth, and a pair that closes on use; offered in `boss_conduct` and `technique_execution`, its slots per module), `ambition.portal.light_line` (with the runtime's `portal` feature) |

Each port crate names only the SDK (workspace policies
`engine.ambition_boss_special_port-portable`,
`engine.ambition_combat_port-portable`,
`engine.ambition_portal_port-portable`,
`engine.ambition_projectile_spec-portable`). The owning domain installs the
adapter (`ambition_boss_encounter::extension`, `ambition_combat::extension`,
`ambition_combat::projectile_spawn::extension`, `ambition_abilities::extension` and
`ambition_abilities::ride`, `ambition_portal2d::extension`).
`extension_composition::install_ports` is the composition's offer list;
read the installed owner adapters rather than treating this summary as an
exhaustive current census. Production observation ports now exist, including
`WorldValuesPort`, body-query results and whereabouts. World-value and
body-query paths have loaded consumers; whereabouts has a native supplier
and the owner witness `each_reference_is_told_where_the_world_says_it_is`.
`BodyQueryResult` already carries observation tick, room, phase and
truncation; whereabouts explicitly reports where the world says a reference
is now. Their contracts are authoritative mechanism reads.

The SDK label `Observation` describes delivery, not evidence that an NPC
saw the value. `ActorThink.target` likewise currently gives the target's
live position. [OBS3](agentic-character-runtime.md#obs3--resolve-observation-demand-across-controller-providers)
selects a limited-knowledge controller route and resolves native/module
observation demand before acquisition. Keep scope, representation need and
decision timing explicit in that offer; the executor must not infer them
from a port's delivery role or build its own world snapshot.

## Source routes for further ports

| Customer | Start from existing owners | Required preservation |
| --- | --- | --- |
| Move-invoked technique (built 2026-10-18: `ambition.fighter.special` in `technique_execution`) | `crates/ambition_combat/src/technique.rs`; `crates/ambition_combat/src/strike.rs`; runtime `combat_schedule.rs` | Installed delivery mode, invoking move occurrence, target and contact credit |
| Body-control contribution | A4 in the [frontier](actor-monolith-work-frontier.md); shared `schedule.rs` | Accepted-control owner, body and proper-time units, one execution path |
| Contact rule (built 2026-10-12: phase `body_contact`) | `WorldPrepSet::AfterIntegrate` and `WorldPrepSet::ContactDamage`; the demo rules it replaces | A touch is between bodies of one live room; the rule runs on this tick's positions and before the shared contact damage, so a defeated body hurts nobody in that tick |
| Actor creation | `crates/ambition_platformer2d_actor_spawn/src/actor_spawn/mod.rs`, `SpawnActorRequest`; typed construction | Identity allocation, admission, scoped construction and the actual spawn result |
| Item acquisition or transfer | `item-custody-and-accounting.md` and A7 | One occurrence, custody and accounting transaction; no second inventory |
| World observation | `world-facts-observations-and-memory.md`; spatial query owner | Instance and coordinate scope; settled facts against observer knowledge |
| External effects | Runtime `external_effects.rs` | Replace speculative frame output on replay; release only under matching confirmation |

Read the actual consumer before you freeze a port's schedule. Do not infer
ordering from message names. `CombatSet`, `PlayerInputSet`, effect execution
and construction milestones are source vocabulary, not a universal portable
schedule.

The [strike-origin follow-up](combat-reception-and-injury.md#carry-attack-origin-through-strike-creation-and-contact)
closes a concrete gap in the built move-invoked technique route: the host
retains the occurrence, but body-strike lowering discards it before native
construction. A declared request port does not prove that its lowerer
preserves the operation's required context. Require complete native
construction input and carry credit in early contact as well as reception;
keep effect lifetime independent of that attribution.

## Stable invocation identity and batch scope

Each entry is invoked for a declared scope: one technique occurrence, an actor
set, an encounter, or a world service. A phase entry may process a bounded batch;
there is no default requirement for one VM crossing or reset per entity.

An invocation key contains its mechanical generation, session/instance scope,
logical tick and phase, entry key and owner/occurrence identity. Within it, requests
use an explicit sequence. Persist any sequence that spans invocations in registered
state. Do not derive keys from thread order, ECS allocation order or wall time.

Identity is not combat priority. The host uses keys to route, diagnose and suppress
re-delivery of the same accepted operation. It does not sort all gameplay by module
name and thereby replace the domain's resolution rule. Two identical requests
with distinct occurrence keys are two requests unless the domain contract says
otherwise. Resimulating the same occurrence replaces speculative output rather
than accumulating another copy.

Generation identifies executable context; it does not make a canceled effect
legitimate. A stale owner/instance reference is checked when consumed, not only
when a handle was issued. Trusted native code is audited, not sandboxed by this
handle discipline.

## Read cut, staged writes and domain outcomes

The host gives an invocation a declared immutable read cut. The module stages
changes only to records it owns and emits typed domain requests. Reads of its own
staged records have defined read-your-writes behavior; foreign facts remain the
selected cut. Do not expose half-applied changes from another callback.

```text
read cut + registered own state
    -> invoke
    -> validate write set and requests
    -> commit own records and enqueue valid requests
    -> settle native costs
    -> owning domain arbitrates/applies
    -> publish accepted/rejected result
    -> next eligible invocation consumes result
```

There are two different successes: **submitted** means the extension output passed
the adapter checks; **applied** means the domain accepted and performed the action.
A valid request may lose to another request, an expired target or a gameplay rule.
Its result names the original occurrence. A module does not decrement success-based
counters merely because it submitted an action.

For work held across a confirmation boundary, **admitted** is a nonterminal
stage. Retain the request's stable reply identity until the owner performs
or refuses the operation. A queue entry is not terminal applied success.
The world-value owner now does this: `answer` emits nonterminal Admitted,
`apply_confirmed_writes` returns the actual apply/refusal under the retained
reply, and `retell_in_replay` repeats that decision at its recorded tick.
This is the completed
[CW1](causal-world-commit.md#cw1--prove-the-dependent-reader-case-and-complete-held-outcomes)
outcome correction. It does not close the world read-cut and admission-budget
work in that owner plan.

World posts were corrected on 2026-11-30 by the
[world-post follow-up](addressed-behavior-inbox.md#finish-the-world-post-admission-result).
A held post reports nonterminal Admitted. The sender then hears the
whole-fanout delivery or the refusal under the retained reply, and a sender
replay retells it. Mailbox admission, handler completion and a later
gameplay action remain distinct results.

Native and portable callers use the same causal domain operation. An
independently replayed room consumes the committed world revision or
admission recorded for that tick; it must not reread today's world and
silently change an old read cut. See [causal world commit](causal-world-commit.md).

Entry failure discards its staged records and requests. That is a local
write-set transaction. It does not roll back domains already executed earlier
in the tick. A fault is counted in `ExtensionFaults` on the first execution
of its tick (a replayed tick does not count it again) and the session
continues: that is the deterministic fault policy
([I4](fast-iteration-implementation.md#i4---small-procedural-sdk-and-one-native-semantic-reference),
`ambition_extension_host::exec::run_phase`). No peer silently disables a
faulty module while another peer keeps it. A native process crash remains an engine or
process failure.

For the initial binding, validate bounded write sets without copying the entire
store for each invocation. A reference implementation can use owned values for
changed records. Later storage optimization must preserve this semantic cut.

Cost refusal is a later domain decision. It removes the invocation's queued
effects and supplies the existing correlated `invocation_cost_refused`
result. Its committed handler records remain committed, so a callback can
clear an awaiting flag. Preserve this
[state and result contract](../../sdk/action-results.md).

Request order has two levels. The
[outbox](../../../crates/ambition_extension_host/src/exec.rs)
preserves submission order within one port. The
[host installation](../../../crates/ambition_extension_host/src/lib.rs)
orders port adapters by installation order within each phase and stage.
Costs settle before effect lowering. A script's sequence across different
ports is not a global order of native effects. Keep this declared domain
order; ordered-request parity does not replace it with a general sequencer.

### Declare outcomes beside the native operation

`ActionResult` is an open transport: it carries a domain code, stage,
terminal flag and semantic subjects with optional exact object references.
Its structural shape does not state which combinations an operation emits.
`ScriptPortEntry` describes the port's fields, while
`register_action_domain` currently records cancellation policy only. A
script author must still find operation-specific outcome meanings in Rust
or handwritten documentation.

These meanings affect gameplay. Bridge Warden's `counted` callback waits
for a terminal world-count result before testing the bridge threshold.
The toll barrier's `spent` callback completes its caller as accepted only
when the native consumption result has stage Applied. A wrong terminal stage can
advance either continuation even though the requested work is still held
or was refused.

Use world-value writes and world posts as the first pair. Each native owner
declares its own outcome cases, their stage and terminal meaning, subject
roles, and cancellation policy. The same declaration constructs the native
result and supplies the operation's discoverable description through the
existing action registration and script-port metadata. Keep `ActionResult`
as the shared envelope. Do not add a global enum of every domain result or
a second descriptive registry.

**Pilot landed 2026-11-30.** The registry behind `register_action_domain`
(now `ActionDomains`) holds each domain's cancellation policy and,
through `declare_action_domain`, the `ActionOutcome` cases its owner
publishes: code, stage, terminal flag, subject roles and meaning. There is
no second registry.
- `world_values::outcomes` declares `world.set_value` and `world.add_count`.
  `world_posts::outcomes` declares `world.post_signal`, including the
  `recipient` subject and the shared fanout refusals.
- Both owners publish only through `publish_outcome` with those values.
  A world post that maps a code it never declared panics.
- `describe_action_domains` renders the registry, and `extension_inspect`
  prints it, so a script author reads `world_signal_held — Admitted, not
  terminal` without searching the Rust source.
- The held-then-decided reply and the full-mailbox refusal were probed with
  the world-post admission above.

**Every closed domain declared 2026-12-11.** Each owner below now passes
its outcome cases to `declare_action_domain`, beside the code that
publishes them, so `describe_action_domains` lists them:
- the cutscene port (`story.play_cutscene`) and `actions.cancel`;
- `world.consume_contact` and `world.consume_self`, which share one list of
  inventory, caller, object and ledger refusals
  (`with_consumption_refusals!`);
- `world.create_breakables`, `world.create_actors`,
  `world.retire_creation` and `world.create_mechanism`;
- `objects.emit_signal`, `objects.resolve_authored`,
  `objects.attach_behaviors` and `objects.complete_call`;
- `combat.body_query` and `projectiles.spawn`;
- `inventory.exchange`, `inventory.equip` and `inventory.stow`;
- `item.take`, `item.release` and `world.summon_ride`, including the
  summon executor's terminal result.

The older publishers keep `publish_action_result`, because several of them
name subjects by value (`ActionSubject::named`) rather than by role.
Instead, every publication path checks the result against its domain's
declaration (`check_declared_outcome`, called from
`publish_action_result_on_entity`, `ActionReplies` and
`settle_action_control`). An undeclared code, stage or terminal flag is
logged and fails a debug assertion. Three host codes are exempt:
`no_live_scope`, `invocation_cost_refused` and `caller_canceled`. The check
asserts the triple only; subject roles stay with `publish_outcome`.

Two domains stay undeclared on purpose, because their sets are open:
- `objects.call` ends with the code its callee chose;
- `authored.command` ends a queued command with the code of the verb's own
  plugin, and verbs are added without an edit to the runner.

Checks run: the workspace builds; the runtime, items, abilities, cutscene
playback, shared tangle, combat and actor libraries pass; and 124 `app_it`
tests (`scripted_`, cutscene, ride, cancel, signal and behavior) pass with
the assertion armed.

`world.set_door` (W4, 2026-12-02) was declared from its
start: `door_outcomes` in the mechanism lowering lists `door_opened`,
`door_shut`, `door_unchanged` and `door_occupied` (each naming the `door`
subject) and its two refusals, and the lowering publishes only through
them.

**Exit:** these two owners no longer assemble independent code/stage/terminal
triples. The installed operation describes held admission and its terminal
decision without a Rust source search. A loaded callback waits through Held,
then branches on the real apply/refusal; the world-post proof also covers a
full recipient mailbox. The same owner values drive both publication and
the description, so changing the former changes the latter. No wider
migration or new trace framework is part of this slice.

### Validate each cost before reduction

**Follow-up from the source review of 2026-11-29 at `c903d99e8c2e`; landed 2026-11-30 (below).** Native cost
settlement already prevents effects when a body cannot pay a valid price.
It does not yet preserve the native bank's checks on each original cost.
The first customer is an authored ability that computes a price from charge
or several helper requests. A bad term must receive a native refusal before
it can cancel a valid price or poison a body's cooldown.

[`settle_costs`](../../../crates/ambition_abilities/src/extension.rs)
sums all `SpendMana` amounts for one invocation, then calls `mana::spend`
only when the total is greater than zero. In contrast,
[`ActorResources::can_pay`](../../../crates/ambition_platformer2d_core/src/resources.rs)
rejects each negative or NaN term before it sums terms for one resource.
The adapter discards the original terms before the bank can check them.
With zero mana, submitted costs `[20.0, -20.0]` produce a zero total and
leave the effect requests queued. The bank rejects the original list.
A NaN total also skips the positive-total payment branch.

The backend boundary does not repair this. The
[typed SDK submission](../../../crates/ambition_extension_sdk/src/invoke.rs)
checks the port, declaration and request count. The
[`SpendMana` decoder](../../../crates/ambition_combat_port/src/wielded.rs)
accepts raw `f32` wire bits. The
[script field conversion](../../../crates/ambition_extension_sdk/src/structure.rs)
requires finite numbers, but accepts a finite negative amount. Thus Rhai,
WASM and linked-native calls all reach the negative-term case; native and
WASM calls can also reach the NaN case. Keep domain admission in the native
owner instead of relying on a particular backend's conversion.

Cooldown is part of the same correction. The
[`MovementCooldown` decoder](../../../crates/ambition_combat_port/src/motion.rs)
accepts raw `f32` seconds. One NaN request can reach the stored duration.
The [cooldown owner](../../../crates/ambition_abilities/src/ability_cooldown.rs)
then considers it neither ready (`remaining <= 0.0`) nor eligible to tick
down (`remaining > 0.0`). This source witness uses the native/wire path; it
does not claim that the port has a Rhai binding.

**Decision:** the existing abilities cost owner checks every original mana
term and cooldown duration before reduction or mutation. Reuse the resource
owner's cost semantics. Refuse invalid terms and a non-finite reduced total
through the existing invocation-cost refusal. Define zero cost and zero
duration explicitly. A discount computes a valid final price; a negative
spend is not a refund. The same native rule applies after each backend's
conversion. Do not add another validation registry or transaction manager.

This remains one bounded pass over requests already collected for the
invocation. A validity flag and checked reduction can avoid another stored
list. Preserve invocation order, the prepared dispatch path, and the path
with no costs. Do not add validation scans over all installed modules.

**Landed 2026-11-30.** `settle_costs` checks each original term as it
collects it: a mana amount by the bank's own rule (`!(amount >= 0.0)`, which
also refuses NaN) and a cooldown that is negative or not finite. An invalid
term, or a mana total that is not finite, refuses the invocation through
`refuse_invocation` before any cooldown is read, any mana spent or anything
armed. A zero price spends nothing, and a zero cooldown arms nothing (the
action still waits for a cooldown already running). A temporary probe (not
kept) ran the Rhai route of `scripted_cost_outcomes` under the sync-test host:
`[20, −20]` and a lone `−5` were each rejected (`invocation_cost_refused`, no
actor created), and a valid `1.0` was applied; before the change, both invalid
prices were applied and created their actor. Rollback health held. The NaN
terms reach this only through native or WASM and meet the same predicates.

**Evidence limit:** source tracing and a portable float32/control-flow
probe establish the predicates above. This review did not execute Rust,
the native schedule, Rhai, WASM or replay. The landed Pulse Forge parity
receipt remains valid for its fixture; it does not cover these inputs.

**First proof:** at the abilities owner, run the real settlement with valid
positive and zero controls, two positive terms above the balance, a positive
term cancelled by a negative one, a lone negative term, NaN mana and NaN
cooldown. Include a single invocation with valid positive mana, invalid
cooldown and an effect: validating cooldown only after debiting mana is too
late. A refusal changes neither balance nor cooldown, removes the queued
effects, and retains the correlated terminal rejection. The handler's
already committed record remains committed. Exercise the finite negative
case through the ordinary Rhai/WASM/native authoring route and the
non-finite case through native/WASM. Require that no invalidly priced action
applies; do not require Rhai's earlier conversion fault to occur at the same
stage. Replay across the cut must retain the same state and native outcome.

### Example: a paid attack

A module asks to spend a resource and launch an attack. The abilities owner
settles valid costs before any queued effect is lowered. A later native
operation can still refuse at its own admission point. If the mechanic must
charge only for a successful launch, the owning action service must validate
cost and launch together and publish one result. Any reservation, expiry
and cancellation belongs to that service and rewinds with it. Do not build
a distributed transaction coordinator in the generic extension host.

### Example: spawn then attach state

A module requests a body and records `SpawnPending(request_key)`. The constructor
returns a result at its declared barrier with the semantic body identity. Only
then may the module transition to `Spawned(identity)` and bind live attached state.
A reserved ID is not proof that an entity exists. On refusal/cancellation, remove
or transition the pending record through the same module state rule. Rewind must
restore the pending request, allocator/counter and result-consumption cursor.

### Example: contact after a reflected projectile

The module preserves the launch occurrence and the contact owner's verdict credit.
It cannot substitute the attack currently playing when a later contact arrives.
Transport envelopes carry the existing provenance; they do not independently
judge whether the contact satisfies `Connected`. A2/A12 own that rule.

## Same-tick versus future-tick behavior

Public phases are guarantees: accepted input available, body facts published,
requests consumed, contact verdicts settled. They are not one phase per private
system. For each port state whether a request can be consumed in the current tick.
If its owner's consume barrier has passed, enqueue for the next declared point or
refuse with a typed timing result. Never silently insert a frame of latency.

Start with serial deterministic entry order. An entry dependency may name another
public entry/phase; admission rejects cycles and unavailable requirements. Within
a shared read cut, stable execution order must not create an undocumented priority.
State or requests whose order matters use the owner's explicit rule. Parallelism
may later exploit disjoint reads/writes, with the same submitted and applied traces.
Sorting only final damage does not prove equivalence.

Queries declare state-first selection and semantic tie-breaks. Canonical serialization
order is a different concern. Pagination pins generation, read cut, sort and bounds;
a stale cursor refuses rather than continuing over a changed population. A quota
must define truncation, continuation or refusal. Returning whichever entities fit
in an allocator-dependent buffer is not a query policy.

## Grants and observation do not imply a new security product

At admission the composition grants the module installed operations and scope.
An actor controller receives contributions for its authorized subject; changing
possession changes that grant through the existing control owner. A game-rule
module can receive broader world reads where its role requires them. A brain
using limited knowledge receives the corresponding observation projection.

These grants enforce architectural scope in checked bindings. They do not claim
to contain unsafe native code, authenticate downloaded modules or implement a
public mod sandbox. Those are distinct deployment/product requirements.

## End-of-life behavior is part of every port

Death, interruption, possession change, room unload, session retirement and
replacement can invalidate an owner. The owning domain defines which submitted
operations survive. Cleanup must run even if the producing entry is never invoked
again. Music, camera and presentation claims release by owner identity; clearing
an entire tier would remove other valid owners.

Cross-tick inboxes, retries, acknowledgement latches and continuations are registered
state. Pure derived indexes are rebuilt after restore. A request queue is not
persistent merely because Bevy stores it as a Resource. A message read is not
rollback registration. Tests must rewind between submission and result, and retire
an owner between them.

## Acceptance

*Re-evaluated 2026-12-11.*
- SA3's operations, the outcome pilot's exit and every closed domain's
  declared outcomes have landed (above).
- The strike-origin follow-up is DONE (`9af463c7`).
- Cost validation landed on 2026-11-30.
- The read-cut speculative session stays with I4 in the extension model.
- `objects.call` and `authored.command` are open sets on purpose.
- Run against FI5-FI8 on the merged tree (02ed84700): 116 `app_it`
  witnesses pass, with the declared-outcome assertion armed. They cover
  every `scripted_*` suite (requests, costs, credit, creation, retirement;
  several under the sync test); module state across a GGRS rewind
  (`a_loaded_module_keeps_session_state`); external effects
  (`effect_quarantine`, `the_sync_test_sees_a_first_run_only_effect`); and
  module algorithms, brains and boss roles (`a_boss_special_runs_on_the_extension_host`,
  `a_custom_brain_module_fires_through_the_gate`,
  `a_sighted_module_brain_reads_its_bodys_belief`, `lightning_is_authored_in_rhai`).

Use FI5-FI8 in [acceptance](fast-iteration-acceptance.md). A port is complete only
when a real consumer reaches its owner, its absence refuses, its result controls
later behavior, and replay preserves both state and outcomes. Keep one source
route per operation; remove migrated direct writers in the same delivery slice.
