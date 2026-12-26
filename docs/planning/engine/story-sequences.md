# Story sequences: authoring scripted scenes without a recompile

**State:** SS1, SS2, SS4's first form and SS3's death record landed
2026-11-14 (below, "What landed"); SS3's `present_when` landed 2026-11-17
with its first customer, the game show's goat and car (below); SS5 landed
2026-11-14; SS6 is covered by SS1 and SS4 (below). **SS7 and SS8 landed
2026-11-21** (reviewed that day against production `b91b29d35935`):
authored calls bind to their actual participants, and a skip ends the
presentation without completing the gameplay work for it. SS7 step 1 is
conversations (below, "SS7 progress"), step 2 scene roles and the brute
scene, step 3 the doorway scene. SS8 is below ("SS8 landed"). The open
items each records are listed with it. The 2026-11-29
[travel review](scripted-travel-and-navigation-execution.md) preserves those
receipts and gives the remaining movement-result work concrete customers.
Asked by Jon on 2026-11-14 after playing level 1: "do we have
an expressive enough way to codify these authored sequences that doesn't
require recompile of the engine? Because now that we are starting to author
story sequences, it likely will start to become more important."

This page answers that question from what the code has today, names the
gaps level 1 ran into, and proposes the order to close them. It follows the
rule of [authored gameplay logic](authored-gameplay-logic-and-orchestration.md):
no universal sequencer. Each domain that owns a kind of sequence keeps its
own cursor, and they all share one vocabulary of prepared conditions and
commands.

## What exists (all of it content: no engine build)

| Piece | Where it is authored | What it can do |
|---|---|---|
| Dialogue | Yarn (`assets/dialogue/**.yarn`) | branches on conditions (`condition("encounter.cleared", ...)`), choices, `<<wait>>`, variables, `<<command ...>>` with prepared commands, speakers and portraits. It reloads live (`content_watch::YarnSourceWatch`) |
| Cutscenes | `assets/data/cutscenes/*.ron` | a straight list of dialogue, waits, authored commands/conditions, flags and scripted deaths; camera pan/release, fade and banner presentation. A `seen_flag` plays it once |
| Triggers | LDtk entities (generators) | `CutsceneTrigger` (a volume; `after_encounter`), `EncounterTrigger`, `Switch` (`on_activate` command line), `LockWall` (`gated_by` condition) |
| Room lines | LDtk level fields | `entry_cutscene`; `while_live` (a command line asked each tick) and its condition `while_live_when` |
| Encounters | `assets/data/encounters/*.ron` | waves of spawns, each with a position and a delay; the encounter's own lock wall; a linked switch to restart it |
| Conditions and commands | registered by domains (`ConditionCatalog`, the command catalog) | prepared and checked at load: `world.flag_set`, `world.set_flag`, `encounter.start`, `encounter.cleared`, quest steps, and others |

So a scene like the workshop raid is all content today: the talk (Yarn)
sets a flag, the room's `while_live_when` lets its `while_live` line start
the raid, the encounter walks the raiders in, the bar breaks on a flag, and
the Creator's last words are a cutscene whose `Fall` beat kills him.

## Historical gaps from level 1 (2026-11-14)

These motivated SS1–SS6; the receipts below describe what subsequently
landed. Current work is the occurrence and native-result refinements
of SS7–SS8, after those receipts.

1. **Actors cannot be directed.** No beat or command makes a character walk
   to a place, leave through a door, turn, take a pose or appear. The raid
   staging had to place the raiders where their own notice distance would
   bring them in through the door. Jon's note, "there are goblins that need to
   escape" (the raid's survivors running off with the case), cannot be said
   at all.
2. **A cutscene cannot use the shared vocabulary.** Its beats are its own
   list: it cannot run a prepared command (start an encounter, open a wall)
   or wait for a condition (a body arrived, a fight was won). Dialogue can do
   the first and not the second.
3. **A consequence does not stay in the world by itself** (a death does now;
   see SS3). The Creator's
   death is a flag and a fall in one cutscene. Nothing yet says "this NPC is
   present, or lying here, when this condition holds", so each lasting
   consequence needs its own handling.
4. **Triggers are volumes** (a cutscene can start on a condition now; see
   SS4). A scene that should follow an event (the raid
   won) has to be a volume that a body stands in when the event happens. The
   final fragment's volume was a strip by the door, and a fight carried Scout
   past it, so the Creator never died (fixed 2026-11-14: the volume is the
   whole workshop).
5. **The camera cannot be directed** (it can now; see SS5).

## Proposal, in order

Each step is content-facing vocabulary that a domain owns. Static calls are
prepared against installed descriptors; live references and state have their
own binding/admission point (SS7). None needs a new scripting language.

- **SS1. Actor commands.** `actor.walk_to <character> <zone|point>`,
  `actor.leave_through <character> <zone>` (walk to an exit and go),
  `actor.face`, `actor.pose <character> <clip>` (on the existing animation
  override), and the condition `actor.arrived`. The navigation graph and the
  body's errand already walk a body to a point; these commands give that to
  content. Yarn can use them at once through `<<command>>`.
- **SS2. Cutscene beats over the shared vocabulary.** `Command { line }` runs
  a prepared command; `WaitFor { condition, seconds_at_most }` holds the beat
  until the condition is true. The cutscene keeps its own cursor and rollback
  state. A skip runs the remaining beats in order and still waits on each
  `WaitFor` (SS8, landed 2026-11-21).
- **SS3. Lasting presence.** `NpcSpawn` takes `present_when` and
  `fallen_when` conditions, so the Creator lies where he fell on every later
  visit, and a villager who has left is gone. **First part landed
  2026-11-14:** the Creator's case needed no new field. An NPC placement's
  death was already kept (`DeadStaysDead`; `npc_fate` builds a recorded
  death lying down), but only the hit road wrote the record, so a
  cutscene's `Fall` was forgotten when the room was built again. A `Fall`
  now writes the same record under the body's own policy
  (`enemy_death_flag`). That makes `fallen_when` unnecessary for any death
  that happens in play. **`present_when` landed 2026-11-17** for its first
  customer: the goat and the car behind Monty's doors in Hylbert's Hotel
  (`math_hotel_door_1..3`), which were `LockWall` pictures and are actors
  now. An `NpcSpawn` takes `present_when: "world.flag_set <flag>"` (or
  `not ...`; anything else is refused by the converter). Since 2026-12-13
  the terms join with `and` and `or` (`and` binds first), so a story state
  that two facts make is written on the placement:
  `world.flag_set intro_raid_ready and not world.flag_set bob_freed`
  (`PresenceCondition`, disjunctive normal form). It is a plan-time
  filter beside the population cap (`RoomFeatureConstructionPlan::prepare`),
  so an absent NPC has no row, no root and no id, and it spends no cap. The
  flags come from the durable save: `ActorConstructionContext::world_flags`,
  stated by the door (`begin_room_transition_load_system`) and by a new
  session's first room (the candidate's own save, `build_candidate`). The
  plan keeps the answers it read, and the prefetch promotes a plan only
  while the save still gives them (`matches_presence`): with no flag
  changed the closet's prefetched plan is a hit; with the goat's flag set
  in the ballroom it is a miss, and the door prepares a fresh one
  (`capture_scene math_hotel_ballroom player --flag monty_open_1 --flag
  monty_goat_1 --player-at 384,488@40 --interact-at 70`). **Limits:** the
  answer is taken when the room is built, so a flag that changes while the
  player stands in the room changes nothing until it is built again; and
  the developer LDtk hot reload (`reload_ldtk_world_from_disk`) states no
  flags, so it rebuilds such a room as a new game would.
- **SS4. Event triggers.** A cutscene can start on a condition becoming true
  (`starts_when`), in a room or anywhere, without a volume.
- **SS5. The camera.** Finish `CameraPan` and add `CameraHold`. **Landed
  2026-11-14**, with the hold folded into the pan: a `CameraPan { target,
  seconds }` eases the camera to a point in the room (in the room's own
  pixels, as bodies are placed) and holds it there through the beats after
  it, so a line of dialogue does not snap the view back. A second pan goes
  from the first target, and `CameraRelease { seconds }` eases back to the
  view's follow. The end of a cutscene gives the camera back at once. The
  presentation is a pure function of the cutscene's place, like its fade
  (`CutsceneCamera`). The render camera applies it downstream of the
  resolved snapshot, as it applies the shake and the finishing zoom: the
  views of the cutscene's room only, kept inside the room, and with the
  follow still easing underneath, so a release lands where the player is
  now. Witnesses: `a_pan_holds_until_it_is_released` (ambition_cutscene),
  `a_cutscene_pan_frames_its_target_in_its_own_room` (ambition_render). In
  content: the raid's escape goes ahead of the raider to the yard gate.
  Not checked on screen (this VM has no display).
- **SS6. Retreat in an encounter.** An encounter field `retreat_at: <count>`:
  when that many of its mobs remain, they `leave_through` a named zone (with
  what they carry), and the encounter is won. That is the raid's survivors
  running off with the case. With radiant objectives
  ([RADIANT-NPC-HTN](radiant-npc-planning.md))
  the same exit becomes an objective a goblin plans for. SS6 is the authored
  form that works before that. **Covered 2026-11-14 without a new field:**
  a retreat is a cutscene that starts on the count (`starts_when:
  "actor.fallen_is <mob> <n>"`) and runs `actor.leave_through` on the rest.
  The raid's escape is exactly that, and the encounter is won when the last
  one has gone. An encounter field would be a second spelling of the same
  thing; add one only if an encounter needs a retreat with no scene at all
  and the cutscene form proves awkward.

## What landed (2026-11-14)

- **SS1, actor commands** (`crates/ambition_platformer2d_actor/src/body/direction.rs`):
  `actor.walk_to <character> <place> <brain>`, `actor.leave_through
  <character> <zone> <brain>`, `actor.release <character>`, and the
  conditions `actor.arrived`, `actor.gone`, `actor.fallen_is <character> <n>` and `actor.count_is <character>
  <n>`. A body is sent with the lives' navigation (`Visit`); its brain is
  switched to the named preset through the one brain authority
  (`BrainCommand`), so content chooses the gait (`keeps_to_its_tasks` walks,
  `runs_where_sent` runs; a raw preset name is qualified in the
  character's provider). A body an encounter spawned has no brain binding;
  directing it binds it to its own character's policy first, which is what
  `actor.release` restores. A leaving body is sent to the point of its
  zone nearest it and goes through on touching it (an edge zone is a wall
  for every undriven body, so it never gets inside). A leaving body goes through its zone into the
  next room (live: it comes out there; not live: the ledger books it there
  when it keeps durable whereabouts, and it is despawned). Fallen bodies are
  neither directed nor counted. A body on its way somewhere is not held by a
  playing cutscene, so a scene can move its actors. `actor.face` and
  `actor.pose` landed later the same day: `actor.face <character>
  <left|right|other character>` turns the body once (a held body stays
  turned), and `actor.pose <character> <row> <loop|hold>` draws it with a
  named row of its sheet until `actor.release` (`Posed`, rollback state;
  `pin_poses` derives the drawn pin each tick, and a pose wins over a rest
  row). In content, the Creator turns to the escaping raider and points
  (`gesture`), and the scene lets him go at its end; the raid witness
  checks the pose while he runs and its end. The turn itself is not
  witnessed: his facing was not shown to change. `actor.hold` (2026-11-17)
  was removed on 2026-12-08: it made a hand with no stated source. Items in
  scenes now go through the item operations (`actor.give`, `actor.draw`,
  `actor.stow`, `actor.hand_over`, `actor.throw`; see
  [item operations](../../sdk/item-operations.md)), and the brute takes the
  Creator's physical case with `actor.fetch`.
  2026-11-17 also: `actor.shove <character> <radius>` throws every other
  body in the room within the radius away from the character's;
  `actor.fight <character> <target>` sets each body on the nearest body of
  the target character as a provocation does (hostile, with its provoked
  mind and a grudge); `actor.throw <character> <target>` throws the item in
  its hand at the nearest body of the target, on an arc that lands there
  (a thrown bomb goes off as any thrown bomb); and the condition
  `actor.beaten <character>` holds while a body of the character stands at
  its `beaten_at` floor (a death trait: blows take it no lower, so a body
  that the story needs alive is beaten there rather than killed).
- **SS2, cutscene beats** (`crates/ambition_cutscene`):
  `Command { line }` runs a prepared command in the cutscene's room (a skip
  still runs it, in order; SS8), `WaitFor { condition, seconds_at_most }` holds until the
  condition is true or for its longest hold. Every `Command`, `WaitFor` and
  `starts_when` line is prepared against the installed catalogs whenever the
  library changes (at start and at each reload) and refused there, naming
  the cutscene and beat (`CutsceneLineRefusals`, the log). A misspelt verb or
  condition is refused then; a misspelt character or zone is a name the
  catalogs cannot check without a room, and is refused when the command runs
  (logged).
- **SS4, first form:** `starts_when: Some("<condition line>")` on a script
  plays it for the whole world on the first tick its condition holds (it
  needs a seen flag).
- **SS4, room form (2026-12-10):** `starts_in: ["<room id>", ...]` with
  `starts_when` makes the script a room's. In each live room of those ids
  that no scene holds, the script's roles are cast in that room and the
  condition is asked about them (`actor.beaten @brute` asks about this
  room's brute; a role the room cannot cast keeps it from holding), and the
  script plays for the first such room where it holds. A room's script may
  go without a seen flag; it starts again when its condition holds again
  and the room is free. Customers: the workshop's three story scenes, which
  native code used to queue (`intro/workshop.rs`): the brute's
  (`actor.beaten @brute`), the Creator's last words (`world.flag_set
  intro_case_in_transit`; the brute's scene holds the room until he has
  gone), and the recovery at the siding (`custody.held_by_a_player
  placement:intro_bench_case`, a new custody question). Witnesses:
  `the_raid_brute_takes_the_case` (all four).
- **Scenes that hold only their cast (2026-12-10):** `holds: Cast` on a
  script leaves the room to play: the scene protects and directs its roles
  only, no one can skip or answer it, and a `Dialogue` beat in it is refused
  when the line is checked. `Say { role, text }` puts a line over a role's
  body (a speech bubble). Customer: GNU-ton's prelude retreat
  (`data/cutscenes/gnu_ton.ron`: `actor.health_at_most @gnu 0.3` starts it,
  `actor.exit_through` takes him out of the world).
- **The acceptance scene** (all content): `intro_brute_takes_the_case`
  (2026-11-17; it replaced the last raider running at two fallen, which
  left the Creator's death unexplained). The raid's second wave is a brute
  (`npc_raid_brute`; its `mortality` holds the last brute standing at 1 health). The scene starts at `actor.beaten
  npc_raid_brute`: he roars and throws everyone back, goes to the bench, the
  Creator is set on him, and he throws a bomb that wounds the Creator (the
  Creator is `Beaten` too, so the blast cannot kill him before his
  last words). Then he takes the case, opens the yard gate
  (`intro_case_taken`; the Creator's last words set it too). In the
  current scene he walks to the departure mark, the case shipment is
  recorded, and `actor.depart` retires him before the scene observes
  `actor.gone`. His going wins the raid.
  Witness: `game/ambition_app/tests/the_raid_brute_takes_the_case.rs` (the
  Creator's health falls when the bomb lands and stays above zero). The
  siding's crate as the case is SS3/SS6 work.
- **SS3, a death in a scene stays:** a cutscene `Fall` writes the death
  record a hit writes. Witness:
  `the_creator_lies_where_he_fell_when_scout_comes_back` (same file): his
  last words, out to the lane, back in; the workshop is built again, a new
  body, lying where he fell.

## What landed (2026-11-30): staged scenes

The game show of Hylbert's ballroom (`docs/planning/game/monty-show-exhibition.md`)
is staged by a Rhai room story, `game/ambition_content/rhai/monty_show.rhai`.
Each piece it needed is general, so a later scene uses the same ones:

- **Composed scenes.** A script asks `play_cutscene` with `scene: "<RON>"`:
  the beats of a scene it built at run time (`CutsceneScript::composed`).
  Each line is prepared against the catalogs, and a refused one refuses the
  scene (`scene_refused`). A queued scene goes over the wire with its beats.
- **Beats.** `Sound { cue, at }` plays a cue (a skip plays nothing).
  `Branch { condition, then, otherwise }` decides when it is reached.
  `Attempt { line, seconds_at_most, then, otherwise }` (2026-12-10) asks a
  command for its result and decides on the answer: `then` when it was
  applied or completed, `otherwise` when it was refused, failed, canceled
  or silent for `seconds_at_most`.
  `CameraPan` takes `zoom: Some(z)`: the view is z times the player's own
  until a release.
- **Commands.**
  - `set_piece.slide <prop> <dx> <dy> <seconds>`, `set_piece.blink <prop>
    <period> <seconds>` and `set_piece.show <prop> <truth>` move, flash or
    hide every prop of that name in the room (`RoomSetPieces`, rollback
    state on the room root). A prop sheet's `over` says which bodies it is
    drawn over: `Nothing` (scenery), `BackdropBodies` (over the backdrop
    plane, under the playable cast: a stage door in front of its prize and
    behind the player), `Actors` (over the room's actors, under the player: a
    shop counter in front of its clerk) or `Cast` (a curtain in front of
    everyone).
  - `actor.talk_to <character> <node>` opens a conversation between the
    nearest driven body and the character. `actor.talk_alongside` does too,
    and the world goes on around it: somebody can walk in meanwhile.
  - `actor.launch <character> <vx> <vy> <seconds>` throws a body through
    the solids, spinning, as a platform fighter's launch (the spark blast,
    the plume of smoke, a screen shake). When the flight ends or the body is
    out of its room, it leaves the world in the knockout blast
    (`KnockoutBeatRequested`).
  - `actor.plane <character> <playable|behind>` moves a body between the
    playable plane and the backdrop plane behind it (`DepthPlane`).
  - `world.sound <cue>` plays a cue in the room without holding it.
- **Live presence.** A placement's `present_when` is answered again when its
  flag changes while the room is live (`RoomPresence`): the body arrives or
  leaves then. With `arrives_in: Behind` a body that arrives that way comes
  in behind the playable plane, under a prop over the backdrop bodies, until
  a scene brings it forward with `actor.plane`. A `BossSpawn` takes
  `wakes_when <condition>`: it sleeps until the condition holds, which
  replaces its wake radius.

## Milestones (2026-12-23)

A milestone is a named point of the story that scenes, doors and
conversations share. It is not a sequencer: each scene keeps its own cursor.

- **Data.** `game/ambition_content/assets/data/milestones.ron`, schema
  `milestones` (`ambition_persistence::story`). A row has an `id`, the
  milestones that come before it (`after`), the condition line that makes it
  true (`when`) and the milestones that end it (`replaced_by`). The compiler
  refuses an unknown name, two rows with one id and a circle in `after`.
- **State.** Reaching one sets the save flag `milestone.<id>`, on the ordinary
  flag path, so a save, a rewind and a quest see it with no new state
  (`ambition_platformer2d_runtime::milestones`). It is reached once and kept.
- **Conditions.** `story.now <id>` holds until a replacement is reached.
  `story.reached <id>` holds from then on. A name with no row is unanswerable,
  not false.
- **Use.** Ask for the point that a scene belongs to. Do not add
  `not world.flag_set ...` terms to keep a scene out of its neighbours' way:
  `story.now` already excludes them.
- **Customers.** Act Zero: `act0.day` to `act0.freight_run`, with a branch for
  a Scout who beats the Barrow King on the first day. Then Halfway Siding:
  `west.arrival`, `west.walk_to_the_inn`, `west.at_the_inn`. The move of Act
  Zero kept the scenes, their order and each line in both recorded orders of
  the opening (`AMBITION_SCENE_TRACE`,
  `dev_checks/the_opening_is_played_to_the_inn.rs`).
- **Bound each scene.** Ask `story.now`, not `story.reached`: a scene that only
  asks for a past point can start much later and send its cast back.
- **Check.** `ambition_content::story_links`, part of the content check. It
  refuses a fact that content reads and nothing writes, a milestone or a scene
  that nothing can reach, and two scenes of one milestone that can start on one
  tick. Each message names the row. A fact that waits for a later chapter has a
  row in `not_yet` of `milestones.ron`, and the check refuses that row once the
  fact has a writer. It counts pickups, chests, switches, talks, Yarn, commands,
  arrival facts, seen flags, flag chains and scripts as writers.
  A name that a script only asks for is not a writer. Two scenes with different
  casts can start together, unless both hold the room. The check follows a fact
  back through the one scene that writes it.
- **Start.** `--start-milestone <id>` begins a run at a milestone, and
  `start_profile::milestone_save` gives a test the same save. The row's `start`
  gives the room and what the milestone adds: facts, cast places and items, and
  the earlier facts that are `over`. The
  facts and the milestones before it come with it. The run loads this save by
  the ordinary road and does not write the player's file. The content check
  builds the save of each milestone.
- **Lead.** `lead` is what to do next, in the words of a character. The quest
  page shows it while the story is at that milestone.
- **Activities.** `activity.ended <activity> <result>` asks how a song, a card
  table or a fight ended the last time. `activity.end` records a result, or
  `ambition_persistence::story::activity_ended` does from Rust. A fight is
  `fight.<encounter or boss id>` with `won` or `lost`; its own record answers.
- **Limit.** A placement's `present_when` reads flags only. It can name
  `milestone.<id>`, but not `story.now`.

## Remaining work: bound calls and gameplay completion

### SS7 — bind roles once for an authored invocation

#### Own each admitted playback before binding its roles

**Source follow-up at `f41218979625`, 2026-11-21:** an explicit cutscene
request is currently answered from the presence of its script id and room,
not from the run admitted for that request. This is a source-derived failure
sequence; no new game run or timing measurement was made in this review.

[`lower_cutscenes`](../../../crates/ambition_cutscene_playback/src/script_port.rs)
queues a trigger and separately stores `CutsceneAsk { id, room, ticket,
began }`. `answer_cutscene_asks` scans active and queued definitions. Presence
means started; absence after `began` means ended. The
[`queue`](../../../crates/ambition_cutscene/src/lib.rs)
coalesces identical waiting triggers, but does not join active playback.
The observer runs after queue drain and before playback tick.

For a repeatable script S in room R, let request A be playing when request B
arrives. B queues a later run, but the observer sees A and reports B started.
After A ends, queue drain starts B before the observer runs again. A's reply
then remains pending through B's run. The queue asks for one operation while
the observer answers for another. Reordering the observer does not restore
the missing identity.

**Decision:** the cutscene owner assigns an occurrence to each admitted run.
Pending and active playback retain it. Admission identifies which occurrence
the caller created or joined; owner transitions establish its progress.
Reuse that same occurrence for SS7 role/beat bindings and SS8 obligations.

| Value | Meaning and policy |
| --- | --- |
| Script definition | Reusable content. It does not identify one run. |
| Trigger coalescing key | Existing policy for equivalent waiting demand, such as entry and volume triggers for the same script and room. |
| Playback occurrence | One admitted run through queueing, start and terminal disposition. Its owner retains it through rewind. |
| Action ticket | One caller's request and reply destination. Multiple tickets can follow one occurrence only because admission joins them to it. |
| Seen flag | Durable narrative policy. It is neither a playback identity nor evidence that this caller's operation started. |

Preserve waiting-only coalescing in the first slice. A request for S/R while
A is active joins an already waiting S/R occurrence or creates one. It does
not implicitly join A. Native entry/volume producers can keep the inexpensive
fire-and-forget adapter; it uses the same admission. A queued occurrence that
is later passed over by the seen check reports not-played for its own
interested tickets, never completion inferred from an earlier run.

Independent use of one script in different rooms landed 2026-11-24.
Current `drain_cutscene_triggers` uses `active.plays_in(id, room)`,
alongside room capacity and world-scene exclusivity. Preserve those rules.
The seen check reads the published save flag; it is not a reservation
between pending or simultaneous runs. State the intended once-only
admission policy when adding occurrence ownership. Do not restore global
definition exclusion for repeatable scripts or imply that the current
flag check reserves every run sharing that flag.

Emit start and terminal facts at the actual playback transitions. The runtime
bridge binds existing
[`ActionReply`/`ActionMailbox`](../../../crates/ambition_platformer2d_shared_tangle/src/action_results.rs)
destinations to the admitted occurrence. Keep `CutsceneAsks` as bounded
caller-owned occurrence/ticket associations, without `began`. A narrow
runtime bridge can publish into the existing native action journal at start,
natural end, skip and queue refusal; a returned domain transition value is
enough where borrowing needs separation. Keep reply types and extension host
dependencies out of the pure cutscene owner. No new event bus or persistent
transition journal is needed. Prune retired ticket associations on admission
and transition so that removing polling does not leave the ask limit full.

Preserve ordered start and end facts when an empty scene does both in one
tick. Recording end at its actual transition removes today's extra observer
tick. Deliver through the established later action-read cut; never execute
script handlers inline. Existing action journals carry delivery through
replay; a non-rewinding message drain is not a replacement for that contract.

This is semantic state, not an address cache. Full snapshots already encode
queue and playback, while room restoration through `CutscenesInRooms`
currently restores active cutscene state. The occurrence allocation state,
pending queue membership and reply associations must follow the same room
rewind as their playback. A new process-wide counter, or a counter restored
only on a whole-world rewind, would couple independent room histories. Use
the existing room/session occurrence scope and deterministic owner-local
sequence state, or an allocation rule with the same demonstrated properties.
Keep world-scoped playback explicit. A reply from an old run must not reach
a replacement caller with the same authored name.

Extend the existing room owner log/retractor, or use registered state on its
room root; adding a key only to the active-playback codec is insufficient.
Restore room-owned pending membership and its order without changing other
rooms or the relative order around world-scene queue barriers. Do not copy
future admissions from the live frontier queue into a replay. Native entry,
volume and world-condition producers are currently disabled during room
replay; this packet does not claim to fix every missed native trigger. Prove
the replayable scripted A/B request across the pending boundary. If that
requires a native-trigger policy change, state and select it separately.

A playback occurrence is a cutscene's run key, not another identity for an
actor. Role references keep the existing SimId/ObjectRef boundary below.
Likewise, ticket retirement does not end the scene. This slice keeps
cancellation unsupported and preserves completion after the retained scene
cursor finishes. It replaces script-presence inference with the admitted
run's transition; optional presentation dismissal is separate.

**First delivery:**

1. Give admitted waiting and active cutscenes the owner occurrence, and make
   queue admission return created/joined/refused. Preserve the stated queue,
   seen-flag and world-scene policies.
2. Bind current play tickets to it and answer from owner transitions. Delete
   `CutsceneAsk.began`, the per-tick join of cloned active script ids and
   queued triggers, and the requirement that presence polling sit between
   queue drain and playback tick. Reuse bounded action delivery and its
   existing replay/retirement rules.
3. Feed that owner occurrence into the role and condition work below.
   Preserve it in both whole-world and independent-room restore. Do not make
   the current request-correlation fix wait for all SS8 settlement work.

Extend the existing
[`scripted_cutscene_outcomes`](../../../game/ambition_app/tests/scripted_cutscene_outcomes.rs)
witness with overlapping A/B requests: B cannot start early, and A cannot
wait through B. Include empty-scene start/end, duplicate waiting native
triggers, independent repeatable use in two rooms, and the declared seen-flag
admission policy. Rewind across queue/start/end and rewind one room while another
continues; each ticket must retain its admitted occurrence. These are bounded
semantic cases, not a matrix over every authored scene.

The work removed is explicit: replies no longer clone active names and the
whole queue each tick and compare each ask against them. Work follows actual
admissions/transitions and their interested replies. Cutscene counts can be
small; no frame-time saving is claimed without measurement.

#### Qualify a conversation by its opening scope

**Done 2026-11-23.** `ConversationInstanceId` carries the live room it
opened in (`room`). `DialogueDispatch::open_between` mints it with
`mint_in_room` from the initiator's live room (`LiveRooms::of`):

- Redirection keeps it (`..self.clone()`), and nothing re-keys it from a
  participant's later room.
- The `ConversationsInRooms` checksum hashes the whole id through its
  derived `Hash`, so no codec changed.
- Scripted and test minting keep `mint`, which has no room.

A temporary probe opened `chat` through `open_between` twice on tick 100.
Each opening had a `placement:player` initiator, a `placement:npc_admiral`
talker and the same context, but in live rooms 3 and 4 with seats 0 and 1.
The probe was then removed.

| Identity | Ids | After ending the first |
| --- | --- | --- |
| HEAD's | equal | 0 conversations live |
| With the room | differ ("in room 3", "in room 4") | 1 live |

The full two-room narrative-end path (runner, input owner, pending work)
was not driven through a live two-instance session.

Remaining acceptance uses duplicate authored identities in two live rooms,
different driving seats, and equal opening tick/node/context. Ending one
conversation must leave the other's runner, input owner and pending work
intact. Rewind through opening and end; a control handoff must not create
a new conversation.

The corrected identity keeps opening scope stable through later
redirection and travel. Current live endpoint resolution is separate.
Do not re-key an occurrence from mutable input ownership or restore the
old unqualified identity. The remaining full-session narrative witness
above is narrower than the completed source correction.

#### Bind participants and calls

**Current baseline, checked at `fd607443742c`.** Scene and conversation
roles are implemented. A live-room invocation binds its `@roles` as
qualified occupants; a unique bound body can still be found after travel.
The shared call boundary binds both commands and conditions. A missing,
fallen or ambiguous individual is not silently replaced by its character
population. Intentional population and cohort queries remain available.

Scene wait answers are keyed by room, script and beat. That already
removes the old raw-line conflation. The separate playback-occurrence
work above prevents one run's request from being answered by another
run of the same definition. Extend that occurrence through the existing
bindings; do not rebuild SS7's completed role system.

An active scene retains its admitted script and roles through reload.
The dated receipts below retain the native coverage and its limits.
The doorway raiders remain an explicit live population queried after
their spawn milestone; a captured cohort still needs a concrete customer.

A bound actor, its current Visit and a particular requested walk remain
different facts. [TR3/TR4](scripted-travel-and-navigation-execution.md)
complete movement ownership and native results. The existing SimId,
qualified occupant and ObjectRef boundaries supply body identity.
No third lifetime identity or per-tick role rebinding is needed.

**SS7 progress (2026-11-21): roles through the shared boundary and Yarn.**
`ParamKind::Individual` is a parameter that takes a character id (its
population) or `@role` (one occurrence its invocation binds).
Preparation turns `@talker` into `AuthoredArg::Role`. `RoleBindings` and
`PreparedCondition::bound` / `PreparedCommand::bound` replace each role
with the bound `SimId`. A role the invocation did not bind is refused,
naming the roles it did bind. The catalogs refuse an unbound role that
reaches evaluation; it is never read as the population. The actor verbs'
`character`, `target` and `way`, and the conditions `arrived`, `gone` and
`beaten`, take `Individual`. The counts (`count_is`, `fallen_is`,
`fallen_in`) stay population names.

A bound body resolves by its `SimId` wherever it lives, since a directed
body can leave into another live room. The command's room only tells apart
two bodies that carry the identity. A fallen bound body refuses, and so
does a retired one. It is never replaced by another body of the same
character.

The Yarn condition and command bridges bind `@talker` and `@initiator` from
the speaking `ConversationInstanceId` (new `talker()` / `initiator()`
accessors). The Creator's `intro.yarn` now walks and asks about `@talker`
instead of spelling `npc_creator`.

**SS7 step 2 (2026-11-21): scene roles and the brute scene.** A
`CutsceneScript` declares `roles: [("brute", Character("npc_raid_brute")),
...]` (`RoleCast::Character` or `RoleCast::Placement`). When the scene
starts, `drain_cutscene_triggers` binds each role to one live body: the one
body of that character in the scene's room (in the world, for a scene of the
whole world), or the placement's body. With none, or with more than one, the
role stays unbound and every call naming it is refused; it is never handed
to another body.

`PlayingCutscene.roles` holds the bound identities. It is rollback state, in
`ActiveCutscene` and in the room log's `CutsceneState` (schema 523 to 524,
codec shape re-recorded). Each `Command` line and each `WaitFor` condition
is prepared and then bound with its own scene's roles.

`CutsceneWaitAnswer` is keyed by `CutsceneWaitKey` (room, script, beat)
instead of the raw line. Two scenes waiting on one line, or one line at two
beats, are answered apart.

`check_cutscene_lines` refuses a line that names an undeclared role. The
brute scene in `intro.ron` now binds `@brute` and `@creator` once and uses
them throughout.

Unit witness: `cutscene::tests::each_scene_binds_its_roles_in_its_own_room`.
Two rooms' scenes each bind the body in their own room. A scene of the whole
world, seeing two bodies of the character, binds neither. The wait answers
of two rooms are told apart.

Still open:
- ~~One script still plays in one room at a time.~~ **Landed 2026-11-24:**
  the start and the volume trigger ask `ActiveCutscene::plays_in(id, room)`,
  so one script plays in two live rooms at once, each run binding its own
  roles and answering its own waits. The unit witness above now runs the
  same script in both rooms. A scene of the whole world still waits for
  every room's (`can_start`).
- ~~Conditions carry no room, so a bound condition with two live bodies of
  one identity is unanswerable rather than room-resolved.~~ **Landed
  2026-11-24:** a run's `RoleBindings::in_room` binds each role as
  `AuthoredArg::Occupant(id, live room)`. Commands and `WaitFor` lines of a
  scene playing in a live room both get it. The actor conditions and
  commands narrow two bodies carrying one id to that room: `beaten`,
  `arrived`, `gone` and `holds_item`. A bound body is still found wherever it
  lives; the room only tells two apart. No evaluator signature changed. A
  scene of the whole world binds bare ids, as before. Witnesses:
  `a_bound_condition_answers_in_its_own_live_room` (no room is unanswerable
  with two bodies; each room answers for its own) and
  `a_role_bound_in_a_live_room_names_its_occupant`.
- ~~The conversation command bridge still supplies no room.~~ **Landed
  2026-11-24:** `conversation_roles` binds `@talker`/`@initiator` in the
  live room the conversation opened in (`ConversationInstanceId::room`),
  for its conditions and commands, and its `RunAuthoredCommand`s carry that
  room. A scripted conversation with no room binds bare ids. Witness:
  `a_conversation_binds_its_roles_in_the_room_it_opened_in` (`--features ui`).
- ~~Reload rebinding is not exercised.~~ **Checked 2026-11-27:** a reload
  cannot rebind a playing scene's roles. A run holds its own admitted copy
  of the script (`CutsceneRuntime::script`) and its bound ids
  (`PlayingCutscene::roles`); the tick, its commands and its `WaitFor`
  answers read only those, and a rollback restore decodes the script from
  the snapshot, never from `CutsceneLibrary`. A temporary probe replaced the
  library mid-scene with a script casting another character: the playing
  run kept its body and its script, a repeated trigger for the same room
  waited, and the next run bound the reloaded cast.

**SS7 step 3 (2026-11-21): the doorway scene.** `intro_raid_at_the_door`
binds `@creator` at its start and directs the Creator through it. The raiders
are deliberately not bound: they do not exist when the scene starts.
`npc_lab_raider` stays a live population query of the scene's room, the
crowd the scene forms up and turns, which is the broadcast form's old
meaning. It is asked only after the scene waits for their spawn
(`actor.count_is npc_lab_raider 3`).

Capturing a cohort at that milestone would need a mid-scene binding beat.
That waits for a scene that must act on those particular members after the
crowd has changed. SS8's dependency on the spawn before directing the cohort
is unchanged.

Bindings are rollback-owned invocation state, resolved through current live
objects at the invocation cut. Retirement refuses the old reference; it must
not discover a replacement of the same character. Reconstruction of the same
occurrence retains its role. Reload follows the admitted-program lifetime;
it cannot silently rebind active roles by name. Binding identity never freezes
health, position, form, friendship or permission. Reuse the existing read
index; do not rescan/rebind every scene on every tick.

Two live rooms with the same script and character kinds must act and wait
independently. A form change must not hand a role to another body. Keep
population counts, nearest-enemy selection and intentional crowd commands as
queries. “Departed this room,” “retired,” and “no matching live body exists”
remain different questions: a directed actor can leave into another live room.
Likewise, observing an actor's current arrived Visit is not proof that a
particular requested walk completed; correlated completion belongs to the
existing [domain action-outcome protocol](extension-domain-contracts.md).

### SS8 — skip presentation; settle stated gameplay obligations

**Implemented baseline.** Skip ends optional presentation and keeps the
script cursor. Commands retain their order; required WaitUntil beats
remain required, and each wait uses its own beat's answer. The seen flag
is written at completion. The former blanket emission of all remaining
commands is a historical defect, corrected by the receipt below.

**Remaining:** a native refusal, an unavailable binding or a failed
movement does not yet give a required scene step an explicit recovery path.
Two of the three now have a declared answer:
- *Failed movement:* `Attempt` answers at the outcome, and
  `actor.walk_ended` and `actor.walk_failed` name it (2026-12-10 and
  2026-12-11).
- *An unavailable binding at start (2026-12-11):* a role cast at start
  (`Character`, `Placement`) binds then or never. A required `WaitUntil`
  naming one that could not be cast would hold the scene and its cast
  forever, and a skip keeps required waits. `drain_cutscene_triggers` now
  refuses such a run (`CutsceneScript::uncast_required_roles`) with a
  warning naming the role. A scene on `starts_when` asks again on its next
  tick, and a volume asks again on its next entry.

A late role (`FirstOf`, `HeldBy`) is still awaited, as designed. A refused
`Command` still logs its refusal and the scene goes on; what a required
command's refusal should do is the open story policy. Run: the cutscene and
playback unit tests, plus 117 `app_it` scene tests (the raid normal and
skipped, intro, boss stage, doorway, game show, workshop, GNU-ton's
retreats), with a temporary probe of the role rule, now deleted.
[Travel results](#travel-results-for-required-scene-work) below selects
the concrete Visit and departure handoffs. A best-effort WaitFor may
still expire and proceed. Keep that declared policy separate from a
required result; a timeout cannot invent arrival, impact or departure.

Retain the existing scene cursor and its admitted roles. Link requested
native work to that occurrence and its operation. A later run must not
inherit its results or obligations. Keep command application, launch,
arrival, impact, departure and presentation dismissal distinct.
For a play contract with required work, optional presentation ending
does not settle that work.

An already-launched projectile remains committed work. Skipping neither
erases it nor launches it again. Cancellation follows the native owner's
policy, and independent presentation/control claims release separately.
Do not hold the whole room merely to await work, advance extra world
ticks, create a second skip script, or add a global story transaction.

The workshop normal/skip/restore receipts below remain completed. Their
successful routes do not prove recovery after a refused required action.

**SS8 repair (2026-11-25).** A skip removes the presentation and keeps the
script cursor. Each wait uses the answer for its own beat. The command runner
applies cutscene requests in the same tick, before a rewind can clear its
queue. `WaitUntil` requires an observed result. `WaitFor` can still expire.
The seen flag is written at completion.

`AllowDamage` lets a bound role take damage while the scene controls its
movement. It can specify a temporary health floor. The scene removes its
own floor and protection when it ends. The workshop waits for damage from
the specific bomb before the brute takes the case. `BeforeFact` omits a beat
group when its result is already in the save. `CameraTrack` follows bound
subjects in the scene's live room.

The workshop tests cover enemy-initiated combat, the same case in the
brute's hand, the wound in normal and skipped play, and Dennis' death after
his final words. A rewind restores the case's reference to its live holder.
A save after departure restores the final conversation and the same case at
the siding. The general rule for a refused required command landed
2026-12-11 under Q191: the refusal fails the run (`Fail`), it never passes
for progress (see "Acceptance for the first slice" below).

*A scene's own failure policy (2026-12-11).* Within that rule, a scene
declares its own recovery with what it already has: it waits on the success
**or** the named failure (`actor.arrived @gnu or actor.walk_failed @gnu`,
`actor.gone @gnu or actor.departure_refused @gnu`), branches on the success,
and on failure ends the work it started (`actor.release @gnu` takes back the
departure) instead of leaving the body under a direction no one watches.
A room scene with a seen flag plays once, so a failed run is not tried, or
spoken, again. GNU-ton's two retreats (`cutscenes/gnu_ton.ron`) are the
customers: checked with the way out moved out of reach, he says his first
line once, the scene ends at its 10 s bound, and he fights on, alive and
with no departure. The walk to an unreachable zone did not answer
`walk_failed`: the bound decided it. By source, the advisor answers
`NoRoute` only for a mark with floor under it that the route graph cannot
reach. A mark with no floor under it waits, as unsupported. Only a scene's
bound ends that wait.

*The workshop's required walks (2026-12-11).* The brute scene's two walks
to the throw marks wait on `actor.walk_ended`, not `actor.arrived`. That
condition holds on Arrived, NoRoute or ExecutionFailed. A walk that cannot
reach its mark still ends the required wait, in normal and in skipped play
alike, and the two bodies then face each other from where they stand. The
raid's normal, skipped, behind-the-brute and lies-where-he-fell tests pass.
The scene still has three required waits with no authored failure: the
brute holds the case, `custody.deliver` sends it to its anchor (the
scene's `SetFlag` then marks it in transit), and the brute is gone. The story needs the case taken and shipped, so falling back
there would be a story decision, not an engine one. They stay required.

*Save recovery during the bomb's flight (checked 2026-11-27).* The save
written the tick the bomb leaves the brute's hand holds no fact of the
throw: `intro_dennis_wounded`, `intro_case_taken` and the scene's seen flag
are all unset, and only `intro_raiders_coming` is. A session loaded from it
returns to that fact. The three raiders stand again, with no brute, no bomb
and no scene, the case is on the bench and Dennis is at full health (12).
Played on with the raid walker, the raid ends as a straight run does: the
scene is seen, the one new bomb wounds Dennis (12 to 8), the brute takes
the case and leaves, all three raiders fall, and no case remains. The bomb
is thrown once per durable timeline, never twice. This was a temporary
probe in `the_raid_brute_takes_the_case.rs` (deleted): it captured the save
at the first tick a bomb flies and booted `intro_wake_room` from it.

### Travel results for required scene work

**Source review 2026-11-29 at `fd607443742c`; no native run.**
[TR4](scripted-travel-and-navigation-execution.md#tr4--finish-story-work-from-native-results)
makes the existing failure-policy obligation concrete:

- Visit already records Pending, Arrived, NoRoute and ExecutionFailed.
  `direction::arrived` treats every non-arrived live body as not there
  yet. `answer_cutscene_wait` then stores only a Boolean. The workshop's
  required arrival waits cannot distinguish terminal failure or an
  unavailable binding from work still in progress.

  **Done 2026-12-11:** the workshop's two arrival waits read
  `actor.walk_ended`, which holds on any non-pending outcome (see the SS8
  note above). `actor.walk_failed` names the failure alone.
- `boss_leaves_the_stage` asks `actor.leave_through` through the
  green-room door, then waits up to 24 seconds for `actor.gone @boss`.
  A second seat can keep the green room live. The native crossing succeeds,
  but the unique bound boss remains alive there, so gone stays false.
  Conversely, death can satisfy gone without proving that crossing.

  **Done 2026-12-10:** `boss_leaves_the_stage` asks the departure with an
  `Attempt`. It answers at the accepted crossing (`departed`), and a refused
  crossing (`no_room_to_arrive`, `cannot_leave_whole`) or a failed walk says
  so at once instead of holding the scene for 24 s. The intro's brute walk to
  his departure mark, which waited on `actor.arrived` with no limit, is an
  `Attempt` too, so a walk that cannot end there no longer holds the scene
  forever.

Receive the result of the admitted operation, including the reason it
ended. [Visit ownership](radiant-npc-planning.md#live-task-ownership-under-authored-direction)
prevents replacement work, including an equal destination, from answering
the old request. The scene chooses abort, bounded retry or authored
fallback for native failure, supersession or retirement. Existing action
replies can deliver a requested result; no new result transport or
universal condition lifecycle is needed.

Keep `command_applied` as the honest result that a direction command
installed intent. Do not rename it arrival or convert every one-step
command into pending work. Keep `actor.gone` as absence. A departure
receipt comes from the accepted native crossing and names its origin;
do not delete a traveller to satisfy a scene. The workshop's current
ending is walk-to-mark, ship the case, explicit `actor.depart`, then
gone. It is not the final boss's live-room leave-through case.

First acceptance uses a workshop-style required walk that reaches native
NoRoute or bounded ExecutionFailed. Normal and skipped playback must
choose the same declared failure policy, and a later equal-point request
cannot satisfy it. Rewind through admission and result. For departure,
use the final boss with live and dormant destination controls and retain
the carried cohort. Do not reopen completed role bindings or skip order.

## Acceptance for the first slice (SS1 + SS2)

*Re-evaluated 2026-12-11.* Every SS row has landed, and the two items that
stayed open closed the same day under Jon's Q191 ruling:
- **A refused required command is not progress.** A `Command` beat is
  asked with a reply, as an `Attempt` is, and holds until its first answer
  (`try_cutscene_attempts` settles it, then asks the next beat, so a run of
  commands still takes a tick each). Admitted or applied, the scene goes
  on and the work runs on. Refused, failed or canceled, the beat becomes a
  `Fail` beat: the run ends unseen, with no later beat, no seen flag and an
  error naming the scene, its room and the command's code. A scene with a
  recovery for a step it may not get says so with `Attempt` arms; its last
  arm can be an explicit `Fail(reason)`. A failed run is remembered for its
  live room instance (`ActiveCutscene::failed_in`, rollback state with a
  schema bump to 595; a room's rewind takes back the failures after its
  save), so a condition trigger cannot replay it every tick. Room ordinals
  are never reused, so the room built again (a new visit, a reload) plays
  it again: bounded, and never a permanent lock. Witness:
  `a_refused_command_fails_the_run_instead_of_completing_it`.
- **The workshop's policy.** The fetch and the departure walk are each tried
  twice, then `Fail`; nothing is placed and nothing completes silently. See
  [scripted travel](scripted-travel-and-navigation-execution.md).

*Run on 2026-12-11:* the `the_raid_brute_takes_the_case` tests (played,
skipped, Dennis behind the brute, the Creator where he fell) pass with the
brute scene's `walk_ended` waits, in the same 22-test run as the boss
canaries.

The workshop brute takes the bench case with the ordinary item pickup. He
carries it to the end of the yard before the scene records its placement at
the siding. Dennis' last words follow his departure. The content describes
the order of the actions. The library checks the verbs and arguments when
it loads. Commands resolve live bodies and items when they run.
