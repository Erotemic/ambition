# Structure review, 2026-12-26

**Status:** open. Each item is one piece of work for one agent. Items do not depend on
each other unless they say so. Delete an item when it lands, and delete the page when
all are settled.

**Method: static only.** Nothing was built or measured. The confidence is that the
change is right to make. Line numbers are of `936d2ee117`. Defects from the same pass
are in the [static review](../static-code-review-2026-12-26.md).

**The common faults:** loose booleans that are copied by hand from one struct to the
next, one rule written two times, and one fact kept in several lists with one key.
Most shipping code is in good order: the pass found only about 900 copied lines.

| ID | Gain | Work | Confidence | Item |
|---|---|---|---|---|
| T1 | large | small | 95% | Start an accepted move in one function |
| T2 | large | medium | 90% | Read each part table one time at launch |
| T22 | large | medium | 85% | Do not load the Ambition maps a second time |
| T3 | large | medium | 90% | Make the ability set a set, not 38 booleans |
| T4 | large | large | 85% | Give the actor control frame the typed edges |
| T5 | large | medium | 85% | One timed shutter for gate portals and door locks |
| T6 | medium | small | 95% | Find a prop sheet by its kind, not by a scan |
| T7 | medium | small | 90% | Put the numbers of the `Cycle` pattern in `Cycle` |
| T8 | medium | small | 90% | One kit for the boss modules |
| T9 | medium | small | 90% | One failure exit for a room load |
| T10 | medium | small | 88% | Share the sheet record |
| T23 | medium | small | 88% | Let the map cells go after the rooms are built |
| T25 | medium | small | 90% | Judge the cast one time |
| T26 | medium | small | 82% | One optional value for the live part of a boss move |
| T27 | medium | small | 80% | One statement of a melee attack |
| T28 | medium | small | 80% | One constructor for a native module |
| T11 | medium | small | 85% | Ask the dispatch which keys a port binds |
| T12 | medium | medium | 85% | One value for an evade |
| T13 | medium | medium | 80% | Split the player damage function |
| T14 | medium | medium | 80% | One record for each boss of a room |
| T15 | medium | medium | 80% | Hold a seen body one time |
| T16 | medium | medium | 80% | One condition of a body for its step |
| T24 | medium | medium | 78% | Hash the world one time, not at each session start |
| T29 | small | small | 80% | Read the way home from the effect of the move |
| T30 | small | small | 85% | One map for each set with one key |
| T31 | medium | small | 96% | Do each sweep of a check one time |
| T32 | medium | small | 85% | Take the exact counts out of the ruling page |
| T33 | small | small | 85% | One set of shared helpers for tools |
| T17 | small | small | 92% | Do no work for a closed map |
| T18 | small | small | 80% | One row for each member of a crowd |
| T19 | small | small | 80% | One name for a boss's minion |
| T20 | small | medium | 65% | Gather the session roster one time |
| T21 | medium | small | see text | Remove the checks of finished campaigns |

## T1. Start an accepted move in one function

`crates/ambition_combat/src/moveset/mod.rs`, about 4460-4575 (a cancel into a move) and
4590-4705 (a fresh move).

**Now:** the two roads have about 100 equal lines: the turn, the double-jump cancel, the
start impulse and its trace, the pacing of the brain, the end of a tumble, the banked
charge and all 20 fields of `StartingMove`. They differ in three things: the cancel
road calls `despawn_live_boxes` first, the admission differs, and the trace label is
`move_start_impulse_cancel` or `move_start_impulse`.

**Better:** one `begin_accepted_move(spec, label, ..)` that both roads call after
their own admission. ⛔ Keep the order: turn, cancel of the rise, impulse. Read the
banked charge after the variant is chosen, as both roads do now.

**Risk:** low. No state, save or wire format changes. The moveset tests cover both
roads.

## T2. Read each part table one time at launch

`crates/ambition_sprite_sheet/src/baked_landmarks.rs` (`project_rows`, `project_into`),
`baked_part_flipbooks.rs` (`PartTables::prepared`).

**Now:** `prepared` decodes each table on all cores and drops the published value. Then
`project_into` reads each full-size table again, on one thread, to make the landmark
tables, and reads the wardrobe again for each character that wears from it. A
development build has a parallel road with a cache. A packaged game (Android, Steam
Deck, desktop) has the slow road. Commit `223a221707` measured 280 to 340 ms for 168
tables on the VM.

**Better:** make the landmarks in `decode_row`, where the table is in hand:

1. Add `landmarks: Option<Vec<u8>>` and the base key to `Decoded`.
2. A look takes the row of its base, and a worn character joins its wardrobe, after
   the parallel pass, from the values that are still in memory.
3. Delete `project`, `project_rows`, `project_changed`, `project_into` and the
   `landmarks` kind of the published cache: about 150 lines, two roads for one rule.

⛔ The digest is part of the content fingerprint. It is over `(key, bytes)` in key
order, so equal bytes give an equal digest. The test
`a_changed_table_gives_the_landmarks_of_a_whole_projection` covers this. The header of
the module names a `build.rs` that does not exist: correct it.

**Measure first:** the time of `PartTables::prepared` in a packaged build.

## T3. Make the ability set a set, not 38 booleans

`crates/ambition_platformer2d_core/src/abilities.rs`, `snapshot_impls.rs`,
`crates/ambition_dev_tools/src/dev_tools/editable.rs`.

**Now:** a new ability is a field, and also a line in `verb_mut`,
`while_pose_is_held`, `union`, `intersect`, five constants, the snapshot, and the copy
of the whole struct in the inspector. A line that is missed compiles.

**Better:**

```rust
#[repr(u8)] pub enum Ability { MoveHorizontal, Jump, VariableJump, /* .. */ }
pub struct AbilitySet(u64);
impl AbilitySet { pub const fn has(self, a: Ability) -> bool; pub const fn with(self, a: Ability) -> Self; }
```

`union` is `|`, `intersect` is `&`, the held mask is one constant, and `verb_mut` is
`Ability::from_name`. The inspector goes through `Ability::ALL`.

**Steps, one commit each:**

1. Add `Ability` and `has`, and change the 180 reads of `abilities.<flag>`. The fields
   stay.
2. Change the constants and the struct literals to `with`.
3. Change the storage to `u64`, with a serde form that still reads and writes the
   named fields: `MatchAbilities` is authored. ⛔ `fly_toggle` and `interact` are true
   when the data does not say; keep that.
4. Change the snapshot, raise the schema number one time, and delete the mirror in
   `editable.rs`.

## T4. Give the actor control frame the typed edges

`crates/ambition_characters/src/actor/control.rs` (`ActorControlFrame`).

**Now:** the frame of the device has `ControlButtons` (commit `7e46ba2e24`), and the
kernel has `ActionEdges<MovementAction>`. Between them, `ActorControlFrame` still has
about 27 loose flags (`melee_pressed`, `melee_held`, `melee_released`, `jump_pressed`
and more). They are copied by hand in `brain/player.rs`, `to_input_state`,
`clear_edges`, `wants_any_action`, `action_press_that_is_not_movement` and the
snapshot. The comments there record faults from a missed copy: a grab that only the
computer could do, edges that were not cleared, and a shield with no edge.

**Better:** `pub verbs: ActionEdges<BodyVerb>`, with `BodyVerb` for Jump, Burst, Blink,
Melee, Special, Projectile, Shield, Grab, Interact, Taunt, Pogo, FastFall, FlyToggle
and Modifier. Axes, aims and `fire` stay as fields.

**Steps:**

1. Add `BodyVerb` and accessors with the names of the old fields. Change the readers
   (`melee_pressed` has 376 mentions, `jump_pressed` 220).
2. Change the writers, then remove the fields.
3. Replace the six hand copies with whole-value operations.

⛔ Settle S82 first: it is a fault of the same kind of change. A verb that has a rule
of its own must have one writer.

## T5. One timed shutter for gate portals and door locks

`crates/ambition_platformer2d_world/src/rooms/gate_portal.rs`, `door_lock.rs`;
`crates/ambition_platformer2d_session/src/rooms/systems.rs`.

**Now:** `GatePortalPhase` (`Off`, `Opening`, `On`, `Closing`) and `DoorLockPhase`
(`Locked`, `Opening`, `Open`, `Closing`) are one type with two names. The tick, the map
of phases, the write log for a rewind, the checksum, the registration and the tick
system are also there two times. `DoorLockKind::closes` returns `true` always, and the
comment on `Closing` ("a key lock never closes") is false.

**Better:**

```rust
pub enum ShutterPhase { #[default] Shut, Opening { elapsed: f32 }, Open, Closing { elapsed: f32 } }
pub struct ShutterTimes { pub open_s: f32, pub close_s: f32 }
pub struct ZoneShutters<K> { /* phases, writes, PhantomData<K> */ }
```

Two differences stay as data: the times, and that a lock starts at its end state when
it is seen for the first time.

**Gain:** about 200 lines, and a third shutter costs one row. **Risk:** about 70
mentions to rename. The rollback bytes can stay as they are: both use the tags 0 to 3
in this order.

## T6. Find a prop sheet by its kind, not by a scan

`crates/ambition_sprite_sheet/src/prop_sheets.rs` (`PropSheets`).

**Now:** a list of 4,453 rows. `register` scans it for each row, so a launch makes
about 9.9 million string comparisons to find a double that the content compiler
already refuses. Each prop that is spawned scans it five times. The third field
repeats `world_provider`, which each row has.

**Better:** `rows: BTreeMap<String, PropSheetSource>` and the list of prefixes. `state`
keeps the rows whose `world_provider` is not the provider. The fields are private, so
all changes are in this file. `iter` then goes in name order; its two readers do not use
the order.

## T7. Put the numbers of the `Cycle` pattern in `Cycle`

`crates/ambition_boss_encounter/src/pattern/profile.rs` (`BossBehaviorProfile`),
`crates/ambition_characters/src/brain/boss_pattern/`.

**Now:** `attacks`, `attack_cooldown`, `attack_windup` and `attack_active` are read
only by `BossAttackPattern::Cycle`. All 20 shipped bosses are `Scripted`, and each must
still author the four. Many have numbers that look true and change nothing.

**Better:** `Cycle { attacks, windup_s, active_s, cooldown_s }`. Four fields leave the
profile, four leave `BossPatternCfg`, and about 80 lines leave `boss_profiles.ron`.
Keep `Cycle`: no shipped boss uses it, but that is not a reason to remove it. Raise the
version of the boss profile schema, and move the floor from `assembly.rs`.

## T8. One kit for the boss modules

`game/ambition_content_modules/src`: `fsm`, `hunny`, `inugami`, `mockingbird`,
`supreme_leader`, `trex`, `wolfenstein`, and `play` in `gnu2`.

**Now:** `ease` is there 7 times, `play` 8, `burst` 7, `shake` 6 and `riding` 6. The
first four are equal, line for line.

**Better:** `conduct_kit.rs`, as `strike.rs` already is for strikes. Move `ease`,
`ease_out`, `play`, `burst` and `shake`. Look at `riding` after that: its parameters
differ, so make it one struct with defaults or leave it.

## T9. One failure exit for a room load

`crates/ambition_platformer2d_runtime/src/room_transition/loading.rs`
(`begin_room_transition_load_system`).

**Now:** five places write the same 20 to 30 lines: fail the work, skip the asset work,
close the discovery, set `Failed`, keep the detail, log it, store the state. A step that
one place misses leaves a load that never ends.

**Better:** move the preparation to a function that returns
`Result<Prepared, LoadFailure { work, message, detail, skipped }>`. The system has one
`Err` arm.

## T10. Share the sheet record

`crates/ambition_sprite_sheet/src/character/sheets/mod.rs`
(`CharacterSheetSpec::record`).

**Now:** the record is held by value: each row name, each rectangle and a map of
anchors for each rectangle. A fighter has 920 to 1,880 frames, and one character has
8,214. Each spawn and each sprite effect copies all of it. A limb that shows at a second
portal copies it on each frame (`limb_twin.rs`, `animator.clone_from`).

**Better:** `record: Arc<SheetRecord>`. The fields beside it are already shared. Reads
do not change, and the compiler finds each write.

## T11. Ask the dispatch which keys a port binds

**Now:** the same scan of `admitted.entries` for the selectors of one port is written
about twelve times: `ambition_combat/src/extension/` (`think`, `special`, `status`,
`reaction` two times, `contact/facts`), `ambition_abilities/src/` (`extension`,
`group`, `module_entity`), `ambition_boss_encounter/src/` (`conduct`, `extension`),
`story_script.rs` and `observer_delivery.rs`. Most run on each tick and make a new list.

**Better:** the index is there already:
`admitted.dispatch().selectors_of(&PHASE, &Port::KEY)`, which `technique_module_routes`
uses. Change the other sites to it. ⛔ It takes the phase too, so look at each site for
the phase that it means.

## T12. One value for an evade

`crates/ambition_platformer2d_core/src/movement/model.rs` (`AxisManeuverState`).

**Now:** ten fields say which evade a body is in: `dodge_roll_timer`, `spot_dodging`,
`dodge_roll_back`, `dodge_roll_push`, `dodge_roll_endlag_timer`, `air_dodge_timer`,
`air_dodge_push`, `air_dodge_directional`, `air_dodge_up` and
`air_dodge_endlag_timer`. A comment records a fault from this: an old `spot_dodging`
drew a ledge grab as a spot dodge.

**Better:**

```rust
pub enum Evade {
    #[default] None,
    Roll { left: f32, push: f32, back: bool }, Spot { left: f32 },
    Air { left: f32, push: Vec2, up: f32, directional: bool },
    GroundRecovery { left: f32 }, AirRecovery { left: f32 },
}
```

`WallHold` in the same file is the pattern. `evade_invuln_timer` stays: it ends before
the evade does.

⛔ Look first: can a body be in the endlag of a roll and in an air dodge at one time?
The fields permit it. If `available_dodge` permits it too, decide what is right before
the change. The blink fields (`blink_hold_active`, `blink_hold_timer`, `blink_aiming`,
`blink_release_pending`, `blink_pending_dir`) have the same fault and are cleared by
hand in five places; do them after this. Both change the rollback schema.

## T13. Split the player damage function

`crates/ambition_damage/src/lib.rs` (`handle_player_damage_events`).

**Now:** 32 parameters, of which `_world` and `_anim` have no use. The arms for a safe
respawn and for a knockback are written two times, for a hit that money absorbed and
for a hit that hurt. Creatures have a second road (`apply_actor_hit` in
`actor_hit.rs`) that shares only `resolve_body_hit`, so a new rule must be written in
both.

**Steps:**

1. Remove the two parameters, and make the reaction one function that both arms
   call. The one difference is the sound of the strike: the hurt arm plays it at a safe
   respawn. Small, and worth it alone.
2. Group the rest: the victim, the effects writers, the policy of the room.
3. Then look at one road for both kinds of body ("one body, one path"). Write down the
   differences first: the window for repeated hits, the mortality rules,
   `TurnsBlows`, `DefeatCommitted` and the floor of health. That is a design, not a
   refactor.

## T14. One record for each boss of a room

`crates/ambition_platformer2d_world/src/rooms/room_graph.rs` (`RoomSpec`),
`crates/ambition_platformer2d_ldtk/src/conversion/`.

**Now:** beside `boss_spawns` there are `boss_successions`, `boss_partners`,
`boss_presence`, `boss_wakes` and `bosses_arriving_behind`, each keyed by the id of the
boss. One function writes them from one map entity, and each reader scans for the id.

**Better:** `boss_spawns: Vec<Authored<BossSpawnSpec>>`:

```rust
pub struct BossSpawnSpec {
    pub brain: BossBrain,
    pub present_when: Option<PresenceCondition>,
    pub wakes_after: Option<String>,
    pub wakes_when: Option<PresenceCondition>,
    pub fights_beside: Option<String>,
    pub plane: SpawnPlane,
}
```

`EnemySpawnSpec` in the same crate already does this. Prepared room artifacts must be
made again. No rollback row changes.

## T15. Hold a seen body one time

`crates/ambition_platformer2d_actor/src/body/perception.rs`.

**Now:** `PerceptionBody` gives 28 fields to `SelfView`, and `PerceptionPeer` gives 23
to `PerceivedActor`, one by one. A new fact for a brain is four edits.

**Better:** `PerceptionBody { seen: SelfView, launch_law, grudge, team, viewer, unseen }`,
and one `SeenBody` in both the peer and the perceived actor, with the relation
(`hostile`, `ally`, `provoker`) beside it. Also `captured` with `captured_for` is
`Option<f32>`, and `holding_captive` with `pummels_landed` is `Option<Captive>`, as
`BrainSnapshot` already has it.

## T16. One condition of a body for its step

`body/actors/update.rs` (`integrate_actor_body`, 24 parameters), `body/integration.rs`
(`integrate_home_body`, 21), `body/movement.rs`,
`ambition_characters/src/actor/body_step.rs` (`step_body`).

**Now:** `tumbling`, `out_of_play` and `pose_owned_externally` go through each layer as
three booleans in a row. `step_body` gets `pose_owned_externally` two times: as a
parameter and in `MotionStepContext`. The actor road writes `false` in the context, and
is correct only because `step_body` sets it.

**Better:** `BodyCondition { tumbling, out_of_play, pose_owned_externally }`, made in
one place for both roads, and no such parameter on `step_body`. `movement.rs` declares
the 14 parameters two times for a trait with one implementation: remove the trait if
nothing else needs it.

## T17. Do no work for a closed map

`crates/ambition_menu/src/map/ui.rs` (`sync_map_menu`). Each frame of play it scans the
rooms, collects those of the world, counts the visited ones and formats a text. Only
then does it ask if a map is open. Put that question first, after the two visibilities.

## T18. One row for each member of a crowd

`crates/ambition_platformer2d_actor/src/body/actors/crowd_observation.rs`,
`update.rs` (`compute_nearest_neighbors`, `compute_crowding_by_id`). Five maps with one
key hold the fields of one fighter, with five copies of the id for each fighter on each
tick. Use one `Vec<CrowdMember>` sorted by id one time, and answer by entity. ⛔ Keep
the sort: the order decides ties.

## T19. One name for a boss's minion

`crates/ambition_boss_special_port/src/lib.rs`. `BossSummon`, `BossDismissSummon`,
`BossPlaceSummon`, `BossPerform` and `BossSizeSummon` each have `label` and `serial`.
To get an id, one makes the next, which makes a `BossSummon` with empty fields. Add
`MinionName { label, serial }` with `id`, and let the five call it. Keep the fields of
the port records, because scripts write them.

## T20. Gather the session roster one time

`crates/ambition_platformer2d_publication/src/construction/`. The publication of a room
scans the whole session three times, for the actor lane, the gravity lane and the
projection. `ScopeMember::owner` already says which transaction owns a member, so one
gather can serve the three. Not measured, and probably small. Measure a room change in a
full hub before this work.

## T21. Remove the checks of finished campaigns

⛔ **Wait for Jon's answer before you delete.**

The consolidation campaign has no open row: 20 are resolved and 4 stay separate on
purpose. Its checks still run.

| File in `scripts/checks` | Lines, with its test | Why it can go |
|---|---:|---|
| `check_consolidation_ledger_states_are_live.py` | 717 | no open row to watch |
| `check_consolidation_ledger_still_resolves.py` | 574 | the same ledger; about 75 s |
| `check_collapsed_authorities_stay_collapsed.py` | 225 | the collapse is done |
| `check_blocking_set_names_every_gate.py` | 465 | `queue.md` has no row to read |
| `check_discharged_holds_are_rewritten.py` | 386 | `queue.md` has no hold line |
| `check_severed_sentences.py` | 200 | no lane runs it |

With the ledger file (251 KB), `architecture-census.md` and `architecture_census.py`,
that is about 3,600 lines of code and prose. **Keep**
`check_separated_authorities_stay_separated.py` until its four small rules are looked at,
and keep the consolidation plan: C03, C08 and C09 are open.

AGENTS.md already says that a guard for a migration goes when the migration is complete.

## T22. Do not load the Ambition maps a second time

`crates/ambition_platformer2d_ldtk/src/bevy_runtime/` (`LdtkRuntimePlugin`), installed at
one place: `install_ambition_game` in `game/ambition_content/src/provider.rs`.

**Now:** at `Startup` the plugin loads each world file through `bevy_ecs_ldtk` and keeps
it for the life of the process. This is beside the reader that makes the rooms. It then
spawns the levels of each live room. The comment there says "Ambition's rooms are painted
in LDtk". That is no longer true: its world files are about 63 MB of JSON with
**no** `gridTiles` and **no** `autoLayerTiles` (counted 2026-12-26). The settings also
switch off the background and the cell colours, so nothing that it spawns can be seen.
Sanic and Mary-O have auto tiles, but they read their files by another road.

The parse also runs when the player stays at the title or starts Sanic, and the direct
start waits for it (`startup_loading.rs`, "world data").

**Readers of what it spawns:** the developer overlay (`draw_ldtk_runtime_spine` in
`gizmos.rs`), and a test that counts `LdtkWorldRoot`. The simulation reads none of it.

**Steps:**

1. Measure the start time and the memory with and without the install, on toothbrush
   and on Android.
2. Remove the install and the "world data" wait. Draw the zones of the overlay from the
   room specs, which it has already.
3. Delete `bevy_runtime/`, the spine index, its two simulation systems,
   `editor_art_refs.rs` (only this loader needs it) and the dependency on
   `bevy_ecs_ldtk`. Change the line in ADR 0021 that names the spine. ⛔
   `LdtkRuntimeIndex` in `index.rs` is another type: the session reads it, so it stays.

If Jon wants painted tiles in Ambition soon, do a smaller change: install the plugin only
when a world file has a painted layer. The reload of maps does not use this plugin.

## T23. Let the map cells go after the rooms are built

`game/ambition_content/src/world_preparation.rs` (`ActiveLdtkProject`),
`crates/ambition_platformer2d_ldtk/src/project.rs`.

**Now:** the parsed project stays as a resource: about 14.9 million cells of 4 bytes, 59 MB.
In a game build two systems read it one time each, the rooms of the map screen and the
places of the gate rings, and neither reads a cell. A developer reload does need the
cells.

**Better:** in a build with no developer reload, clear the cells before the insert. Also
drop `real_editor_values` from the struct: only tests name it.

## T24. Hash the world one time, not at each session start

`crates/ambition_platformer2d_provider/src/world_identity.rs`
(`add_world_fingerprint_sections`), `content_identity.rs` (`finish`).

**Now:** each start of a session copies all rooms to sort them, writes them all as one RON
text, hashes the text two times, and keeps it. The world does not change between two
sessions of one process. The kept text has readers only in the extension and reload roads.

**Better:** make the digest where the world is built and keep it beside the `RoomSet`. Put
that digest in the section, and make the total from the digests of the sections. ⛔ A
reload must replace the digest with the rooms. The fingerprint changes one time, so raise
`CONTENT_FINGERPRINT_SCHEMA_VERSION`. Measure a session start first.

## T25. Judge the cast one time

`crates/ambition_characters/src/actor/character_catalog/registry.rs`.

**Now:** `from_prepared` says "no second validation: the compiler already refused
everything". Then `register` runs `validator::validate` on the same rows, and `assemble` runs
it on the joined cast. The hub registers five casts, and each registration assembles all of
them again, so the 1,059 characters of Ambition are judged about six times and copied about
ten times at each launch. The whole cast is also written as RON text, for one equality test.

**Steps, all in this file:**

1. Delete `CharacterCatalogFragment::validate`: the fields are private, and both
   constructors already establish it.
2. Delete `source_ron` and compare `catalog`.
3. In `assemble`, ask only what a join can break: one display name with two owners.
4. Later, and only if a measurement asks for it: assemble one time, at the preparation
   barrier.

`BossCatalogFragment` has the same pair. ⛔ Keep its check of a birth kit, which comes after
construction.

## T26. One optional value for the live part of a boss move

`game/ambition_content_modules/src`: seven conductors and `gnu_ton/conductor.rs`.

**Now:** each record has `part_move` (0 for none), `part_striking`, `part_t`, `part_dur`
and `last_remaining`, with a `part` and `set_part` pair of about 28 lines. Three modules
write the test for a new part by hand, and four use `entered_from`.

**Better:** `record_value! { pub struct LivePart; .. }` beside `BossMovePhase`, one
`part: Option<LivePart>` in each record, and one `follow(&mut part, live, dt) -> bool`. The
SDK has both parts already. Each schema revision goes up by one; the records are not saved.
Do this with T8.

## T27. One statement of a melee attack

`character_catalog/entry.rs` (`MeleePreset`, `MoveStylePreset`, `SpecialPreset`),
`prepared/action_presets.rs`, `brain/action_set/mod.rs`.

**Now:** the presets write six of the eight melee variants again, with all 35 fields, and
115 lines copy one to the other. `Batter` and `Riff` were added to one side only, so a
character file cannot name them.

**Better:** the row holds `MeleeActionSpec`, `MoveStyleSpec` and `SpecialActionSpec`, which
can already be read from RON. Keep the four short ranged names. ⛔ The authored text must
not change: read the catalog with `unwrap_variant_newtypes`, and check that shape first.

## T28. One constructor for a native module

`game/*_modules/src`: 47 `ModuleDescriptor` and 58 `EntryDescriptor` literals.

**Now:** 47 times the same `api` and `code` lines, 56 times `replies: Vec::new()`, 45 times
`IdlePolicy::Invoke`, and 17 times the same closure to read a number. A new field is an edit
in 49 files.

**Better:** `Entry::new(..)` with defaults, a small macro for the two `env!` calls, and
`need(path) -> Result<f32, Fault>` on the parameters. The values stay equal, so no digest
or wire form changes.

## T29. Read the way home from the effect of the move

`crates/ambition_entity_catalog/src/lib.rs` (`recovery_route`, `frame_data`). Eight moves say
`recovery_route: Some(Teleport(distance: 210.0))` beside an effect with the same distance.
The builder that kept them equal is not used now, so a tuned distance leaves the computer
player with the old one. `frame_data` already reads the flyline from its effect: do the same
for the teleport, the ride and the tether.

## T30. One map for each set with one key

- `characters/src/actor/definition.rs`: `scaled_move_damage`, `scaled_verbs`,
  `scaled_move_timing` and `scaled_move_knockback` are written together. One
  `BTreeMap<DamageScale, MovesInScale>`.
- `boss_encounter/src/catalog.rs`: the four maps of the art of a move, and a fifth that
  keeps them together. One `BTreeMap<String, MoveArt>` (confidence 72%).
- `demo_smash/src/sing.rs` and `paralysis.rs`: the rule "press buttons to get out" is
  written four times and its list of buttons three times. One `ActorControlFrame::mashed`
  and one system for the four timers.
- `ambition_app/src/app/setup_systems.rs`: `setup_host_presentation_system` is written two
  times, and one line differs. Put the `cfg` on that line.
- `extension_rhai/src/declare.rs` (`initial_of`): a converter that the SDK has already
  (`value_from_script`), and the two differ for whole numbers.

## T31. Do each sweep of a check one time

`scripts/checks/check_host_produced_sim_consumed_requests.py`,
`check_narrative_writers_have_a_ledger.py`.

**Now (measured on the VM):** the first takes 33 s and the second 17 s.
`consumers_and_producers` has a cache, but `main` calls it with no argument and two others
with `REPO`: the cache sees two keys, and the 8 s sweep runs two times.
`schedules_by_system` has no cache and runs four times. The second check reads the whole tree
one time for each of 13 names.

**Better:** pass `REPO` in `main`, put `functools.cache` on `schedules_by_system`, and make
one map from each name to its declarations. **Gain:** about 11 s and 9 s, in the
maintenance lane and again in the tests that use these functions.

**Larger, after that:** about 15 maintenance jobs are separate processes that each read and
strip all the Rust sources (4 to 6 s each). One process that runs them in a row would use the
cache of sources that is there. Also, about 13 checks run as a job and again as a test that
calls `main` on the real tree: one of the two is enough.

## T32. Take the exact counts out of the ruling page

`docs/planning/maintainer-decisions.md` (`ingress-census`), `ruling_marker_drift` in
`check_host_produced_sim_consumed_requests.py`.

**Now:** the check fails when a count in the ruling differs from the tree. On 2026-12-26 it
exits 1 for four counts that only grew (for example 108 message writers are now 123), and it
finds no real crossing that is not judged. A check that is red for growth hides a real fault.

**Better:** the tables of judged crossings already hold the two numbers that the ruling is
about. Remove the marker and `ruling_marker_drift`. `FLOORS` still catches an empty scan.
This changes a page of rulings, so change only the marker and keep Jon's words.

## T33. One set of shared helpers for tools

- `tools/ambition_ldtk_tools`: the package `ldtk/` has `alloc_uid`, `write_project`,
  `load_project` and the `find_*` functions, and the commands define them again:
  `alloc_uid` in five other files, `write_project` in three. Two of those three do not refresh
  the derived editor fields, as the shared one says each command must. Import the shared
  ones. ⛔ Some `find_*` stop the program and others return `None`: keep both, with two names.
- `scripts/checks/check_portal_carry.py`, `check_portal_seam_over_time.py`,
  `check_limb_through_portal.py`, `check_portal_window_seams.py`: each has its own driver for
  `capture_scene`, 60 to 80 lines. One `scripts/lib/capture_film.py`. The window check also
  keeps old frames between runs; the seam check says why that is wrong.
