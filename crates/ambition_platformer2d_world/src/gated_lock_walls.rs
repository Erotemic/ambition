//! Authored condition-gated lock walls.
//!
//! Each `LockWall` may author `gated_by`; this system evaluates it through the
//! shared [`ConditionCatalog`] rather than reading save data directly.
//!
//! ⭐ THE FIELD NAMES ITS OWN CONDITION. `gated_by` is an authored condition
//! LINE — `"inventory.holds axe"` — in exactly the form
//! [`CommandCatalog::prepare_line`](ambition_platformer2d_shared_tangle::authored_logic::CommandCatalog::prepare_line)
//! already documents for an authored field: *"a level author writes one string
//! and the number of arguments is the verb's business rather than the field's."*
//! ⛔ IT USED TO BE HARDCODED to `world.flag_set` with the field as its only
//! ARGUMENT, so the item/equipment gate family was published (`inventory.holds`,
//! `custody.is_held`) and unreachable from a route: a wall could not ask it however
//! well the condition was written. Widening the field, not adding a condition,
//! is what made the other families reachable.
//!
//! ⚠ A BARE VALUE IS STILL A FLAG — `"bob_field_survey_received"` means
//! `world.flag_set bob_field_survey_received`, which is what both authored rows
//! in the shipped worlds say. The discriminator is SYNTACTIC and never repairs:
//! a first token that parses as a `domain.question` id names a condition, and
//! anything else is a flag name. ⇒ A flag id containing a `.` is therefore not
//! addressable in the bare form and must be written out in full.
//!
//! ⭐ `not` TURNS THE GATE ROUND. A line that starts with the word `not`
//! (`"not world.switch_on sluice_wheel"`) is a wall that stands WHILE its
//! condition is true and is open when the answer is no. A condition that
//! cannot be answered is neither: that wall stands, as each gate does. So one
//! lever can open one gate and shut another. `not`, `and` and `or` are the
//! condition line's own words (`ConditionCatalog::prepare_line`): a wall can
//! wait on two things (`"boss.cleared a and boss.cleared b"`), and a `not`
//! denies the one question after it.
//!
//! Evaluation is exclusive
//! because condition callbacks receive `&World`; if this grows to many independent
//! rules, evaluate conditions once and publish outcomes for parallel readers.

use bevy_ecs::prelude::*;

use ambition_platformer2d_shared_tangle::authored_logic::{
    ConditionCatalog, ConditionId, ConditionOutcome, PreparedCondition,
};

/// The block-name prefix a gated wall contributes under.
pub const GATED_LOCK_BLOCK_PREFIX: &str = "gated_lock:";

/// One authored wall that is waiting on something.
#[derive(Clone, Debug, PartialEq)]
pub struct GatedLockWall {
    pub id: String,
    pub gated_by: String,
    /// What it keeps shut while it stands.
    pub locks: crate::rooms::LockedPassage,
    pub min: ambition_platformer2d_core::Vec2,
    pub size: ambition_platformer2d_core::Vec2,
}

/// Every `LockWall` in `room` that authors a `gated_by`.
///
/// pure, and takes the ROOM rather than the world, so the selection policy
/// stays testable without an ECS. That separation is inherited from the content
/// system this replaces and was the good part of it.
pub fn authored_gated_lock_walls(
    room: &crate::rooms::RoomSpec,
) -> Vec<GatedLockWall> {
    room.lock_walls
        .iter()
        .filter_map(|wall| {
            // a `LockWall` with no `gated_by` is not this system's business —
            // it is either an encounter's (whose phase drives it) or inert.
            // Skipping silently is correct: the field is optional precisely so
            // the other consumers keep working.
            let gated_by = wall.gated_by.as_ref()?;
            let id = wall.id.trim();
            if id.is_empty() {
                return None;
            }
            Some(GatedLockWall {
                id: id.to_string(),
                gated_by: gated_by.clone(),
                locks: wall.locks,
                min: ambition_platformer2d_core::Vec2::new(wall.min.x, wall.min.y),
                size: ambition_platformer2d_core::Vec2::new(wall.size.x, wall.size.y),
            })
        })
        .collect()
}

/// One cached wall and the question it asks.
///
/// ⭐⭐ THE QUESTION IS PREPARED ONCE, WITH THE WALL. `PreparedCondition` has no
/// public constructor, so holding one is a structural claim that the condition
/// the author named exists and takes exactly these arguments — made when the
/// room is cached rather than re-spelled and re-minted on every frame this wall
/// is on screen.
///
/// ⛔ `None` MEANS THE QUESTION COULD NOT BE PREPARED, and it is retried. A
/// provider can register after the first room is cached, so a permanent `None`
/// would be a wall that stands forever because of startup ORDER. The retry costs
/// one preparation per frame per unpreparable wall, which is the population that
/// is supposed to be empty.
#[derive(Clone, Debug)]
struct CachedWall {
    wall: GatedLockWall,
    question: Option<PreparedCondition>,
}

/// Per-frame cache — see the module header on why its three inputs are three.
/// The authored gated walls of each live room, with their prepared questions,
/// keyed by room id. A room's entry is rebuilt when the room becomes live,
/// when the room set or the condition catalog moves, and it is dropped when
/// the room is no longer live (OW1 cut 7q).
#[derive(Resource, Default)]
pub struct GatedLockWallCache {
    rooms: std::collections::BTreeMap<String, Vec<CachedWall>>,
}

/// WHY each authored gated wall of the active room stands or does not — the
/// last verdict of its prepared question, keyed by wall id (M5: a standing wall
/// explains itself as structure, not as a log line).
///
/// Rebuilt from the verdicts on every tick the gate runs, so it is a DERIVED
/// read model, never an authority: nothing decides a wall from it, and a rewind
/// that does not restore it costs one tick of stale explanation.
#[derive(Resource, Default, Debug)]
/// ⚠ NO PRODUCTION READER YET (measured 2026-09-04): `git grep -l` finds this
/// module, its tests, the rollback declaration and the schema baseline — nothing
/// that shows a player or a tool why a wall is shut. The publication is kept
/// because the answer is worthless if it is only computed when someone asks, and
/// because the contract is cheap; but ⛔ **do not add a second PRODUCER to it**
/// (the encounter lock-wall writer contributes to the same `gate_solids` and
/// deliberately publishes nothing) until a reader exists. Writing more
/// explanations into a resource nobody opens is how a dormant cluster grows.
pub struct GatedLockWallVerdicts {
    pub by_wall: std::collections::BTreeMap<String, ConditionOutcome>,
}

impl GatedLockWallVerdicts {
    /// The structured reason `wall` stands, if it stands for a reason a domain
    /// stated (`None` while it is open, or unanswerable/unpreparable).
    pub fn why_standing(
        &self,
        wall: &str,
    ) -> Option<&ambition_platformer2d_shared_tangle::authored_logic::WhyNot> {
        self.by_wall.get(wall).and_then(ConditionOutcome::why_not)
    }
}

/// Contribute a solid for every authored gated wall whose condition is not yet
/// satisfied.
///
/// `is_satisfied()` and not "not unsatisfied": an unanswerable condition
/// leaves the wall STANDING, which is the safe direction. A gate that opened
/// because nobody could answer its question would open in exactly the situations
/// where the world is least well understood.
/// The room-set query, built once and reused.
///
/// ⭐ `World::query_filtered` (cite-ok: bevy's World, not ours) BUILDS A FRESH `QueryState` on every call, which
/// re-matches every archetype in the world. In an exclusive system that runs
/// each frame, that is a per-frame archetype scan to read a single component
/// off one entity. `Local` is an `ExclusiveSystemParam`, so the state can just
/// live across frames; `QueryState::iter` updates archetypes itself, so a
/// cached state still sees entities that appeared since the last run.
type RoomSetQuery = bevy_ecs::query::QueryState<
    bevy_ecs::prelude::Ref<'static, crate::rooms::RoomSet>,
    bevy_ecs::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>,
>;

/// Every live room root and the definition it instantiates, built once and
/// reused for the same reason as [`RoomSetQuery`]. A hidden candidate's root
/// is not in it.
type LiveRoomQuery = bevy_ecs::query::QueryState<
    (Entity, &'static crate::rooms::LiveRoomDefinition),
    bevy_ecs::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
>;

/// Retract the published verdicts rather than leaving the previous room's.
///
/// ⛔ `GatedLockWallVerdicts` IS A STATEMENT ABOUT THE ACTIVE ROOM, so every
/// road out of the sync owes it an answer. A room with no gated walls, a world
/// with no session root, a world with no catalog — each of those is "nothing
/// stands here", and each used to leave the last room's map published, which
/// reads to every consumer as walls that are still standing in a room that has
/// none. Retract by RESETTING, never by removing: a consumer that reads the
/// resource must keep reading it.
fn retract_gated_lock_wall_verdicts(world: &mut World) {
    let Some(mut published) = world.get_resource_mut::<GatedLockWallVerdicts>() else {
        // Never published in this world; absence and empty say the same thing,
        // and inserting one here would only make a resource nobody asked for.
        return;
    };
    if !published.by_wall.is_empty() {
        published.by_wall.clear();
    }
}

pub fn sync_authored_gated_lock_walls(
    world: &mut World,
    mut rooms: bevy_ecs::prelude::Local<Option<RoomSetQuery>>,
    mut live: bevy_ecs::prelude::Local<Option<LiveRoomQuery>>,
) {
    // ⭐ THE RETRACTION IS STATED ONCE, AND THE TYPE IS WHAT ENFORCES IT.
    // Four early exits each ran `retract_gated_lock_wall_verdicts(world); return;`
    // — and the comment on the last of them says why that matters: *"skipping the
    // publication below is not the same as publishing nothing, and the difference
    // is the previous room's verdicts outliving the room they describe."* A fifth
    // exit that forgot would be SILENT, because the only symptom is a stale
    // verdict nobody re-derives.
    // ⇒ The decision half answers an `Option` now, so "nothing to publish" IS the
    // `None`, and an exit that forgets to retract is no longer expressible.
    let Some(walls) = gated_lock_walls_to_publish(world, &mut rooms, &mut live) else {
        retract_gated_lock_wall_verdicts(world);
        return;
    };
    publish_gated_lock_wall_verdicts(world, walls);
}

/// Each live room's cached walls, by the root of that room, or `None` when
/// there is nothing to publish.
///
/// ⚠ EVERY `None` HERE MEANS "RETRACT", and the caller is the one place that says
/// so. The reasons: no room set, no `ConditionCatalog` in this composition, and
/// no live room whose cache holds a gated wall, which is the COMMON case.
///
/// Every live room is served, not "the" live room (OW1 cut 7q): the overlay
/// rebuild clears each room's `gate_solids` every tick, so a room this skipped
/// would lose every gated wall it has.
fn gated_lock_walls_to_publish(
    world: &mut World,
    rooms: &mut bevy_ecs::prelude::Local<Option<RoomSetQuery>>,
    live: &mut bevy_ecs::prelude::Local<Option<LiveRoomQuery>>,
) -> Option<Vec<(Entity, Vec<CachedWall>)>> {
    // the room set is a COMPONENT on the session root, not a resource — the `SessionWorldRef` a
    // normal system takes is a `Single<Ref<T>, With<SessionRoot>>`. An exclusive system has to
    // ask for it the long way.
    let rooms = rooms.get_or_insert_with(|| RoomSetQuery::new(world));
    let live = live.get_or_insert_with(|| LiveRoomQuery::new(world));
    let live_rooms: Vec<(Entity, crate::rooms::LiveRoomDefinition)> = live
        .iter(world)
        .map(|(root, definition)| (root, definition.clone()))
        .collect();

    // ⭐ THE ROOMS' WALLS ARE READ ONLY WHEN THE CACHE IS ACTUALLY BEING
    // REFRESHED. `authored_gated_lock_walls` allocates a `Vec<GatedLockWall>`
    // with a `String` and a condition id cloned per wall; computing it every
    // frame and then discarding it unless `rooms_changed || stale` defeated the
    // cache it feeds. Room identity and the change tick are cheap, so decide
    // first and pay for the walls second.
    let (live_ids, rooms_changed) = {
        let Some(set) = rooms.iter(world).next() else {
            return None;
        };
        let ids: Vec<(Entity, crate::rooms::LiveRoomDefinition, String)> = live_rooms
            .iter()
            .map(|(root, definition)| (*root, definition.clone(), definition.id().to_string()))
            .collect();
        (ids, set.is_changed())
    };
    if world.get_resource::<ConditionCatalog>().is_none() {
        return None;
    }

    // ── refresh the cache if any of its inputs moved ─────────────────────────
    //
    // The walls come off the room set now, so THAT is what has to be watched: a hot reload that
    // rebuilds rooms under an unchanged room ID would otherwise leave a stale cache, which is
    // the exact case the old signal existed for. This caches the walls that EXIST, and whether
    // each stands is asked fresh every frame through its condition. So the cached value is a
    // pure function of (project, room) — which is also why it can be declared derived to
    // rollback rather than registered: neither input can change inside a rollback window, since
    // a room transition commits only on a confirmed frame.
    // ⛔ THE CATALOG IS AN INPUT TO THE CACHE, so a catalog that moved makes it
    // stale exactly as a changed room does. A provider that publishes its
    // condition AFTER a room was cached would otherwise leave every wall keyed
    // on it unpreparable forever. Rebuild once on the edge instead of
    // re-preparing on every tick.
    let catalog_moved = world.is_resource_changed::<ConditionCatalog>();
    // A quiet tick (the same live rooms, nothing moved) does not touch the
    // cache at all.
    let refresh = {
        let cache = world.get_resource::<GatedLockWallCache>();
        let cached = |id: &String| cache.is_some_and(|cache| cache.rooms.contains_key(id));
        let gone = cache.is_some_and(|cache| {
            cache
                .rooms
                .keys()
                .any(|id| !live_ids.iter().any(|(_, _, live_id)| live_id == id))
        });
        rooms_changed || catalog_moved || gone || live_ids.iter().any(|(_, _, id)| !cached(id))
    };
    if refresh {
        let catalog = world.resource::<ConditionCatalog>().clone();
        let mut fresh = std::collections::BTreeMap::new();
        for (_, definition, id) in &live_ids {
            let kept = (!rooms_changed && !catalog_moved)
                .then(|| {
                    world
                        .get_resource::<GatedLockWallCache>()
                        .and_then(|cache| cache.rooms.get(id).cloned())
                })
                .flatten();
            let walls = match kept {
                Some(walls) => walls,
                None => {
                    let Some(set) = rooms.iter(world).next() else {
                        return None;
                    };
                    authored_gated_lock_walls(set.spec(definition))
                        .into_iter()
                        .map(|wall| CachedWall {
                            question: prepare_question(id, &catalog, &wall),
                            wall,
                        })
                        .collect()
                }
            };
            fresh.insert(id.clone(), walls);
        }
        world
            .get_resource_or_insert_with(GatedLockWallCache::default)
            .rooms = fresh;
    }
    let Some(cache) = world.get_resource::<GatedLockWallCache>() else {
        return None;
    };

    // ⛔ A ROOM WITH NO GATED WALLS IS THE COMMON CASE, and everything after
    // this — a catalog clone, a cache clone, an overlay lookup — is work whose
    // only possible result is an empty `standing`. Leave before paying for it;
    // the caller RETRACTS, because skipping the publication is not the same as
    // publishing nothing.
    let per_room: Vec<(Entity, Vec<CachedWall>)> = live_ids
        .iter()
        .filter_map(|(root, _, id)| {
            cache
                .rooms
                .get(id)
                .filter(|walls| !walls.is_empty())
                .map(|walls| (*root, walls.clone()))
        })
        .collect();
    (!per_room.is_empty()).then_some(per_room)
}

/// Ask each cached wall's question, publish every verdict, and contribute the
/// walls that still stand to the overlay.
fn publish_gated_lock_wall_verdicts(world: &mut World, per_room: Vec<(Entity, Vec<CachedWall>)>) {
    // ── ask, then contribute ─────────────────────────────────────────────────
    //
    // The catalog and the cache are cloned out because evaluating needs `&World`
    // and pushing needs `&mut` on the overlay; a borrow that spanned both would
    // not compile, and cloning a handful of rows once a frame is not the cost
    // worth contorting the code to avoid.
    // ⛔ THE WALLS ARE THE ARGUMENT, NOT A SECOND READ. The extraction that
    // created this function left a `let walls = world.get_resource::<GatedLockWallCache>()..`
    // here, SHADOWING the parameter — so the caller decided which walls to publish
    // and this half went back to the cache to ask again. That is the exact
    // duplication the extraction existed to remove, reintroduced by the
    // extraction. `unused variable: walls` was the compiler saying so, and I
    // missed it by grepping `cargo check` for `^error` only.
    let catalog = world.resource::<ConditionCatalog>().clone();
    // God mode's open locks: every wall stands open, and its verdict is still
    // published as the answer its condition gives.
    let god_opens = world
        .get_resource::<ambition_platformer2d_core::DeveloperPowers>()
        .is_some_and(|powers| powers.open_locked_doors);
    let mut verdicts = std::collections::BTreeMap::new();
    let mut standing_by_room: Vec<(Entity, Vec<GatedLockWall>, Vec<ambition_platformer2d_shared_tangle::feature_overlay::GatePass>)> =
        Vec::new();
    for (root, walls) in &per_room {
        // A wall whose question can be asked of one body is per actor (Q54):
        // it stands for every reader that names no body, and it is open for
        // each body in its room that satisfies it.
        let per_actor: Vec<&CachedWall> = walls
            .iter()
            .filter(|cached| {
                cached
                    .question
                    .as_ref()
                    .is_some_and(|question| question.answers_for_a_subject(&catalog))
            })
            .collect();
        let passes = if per_actor.is_empty() {
            Vec::new()
        } else {
            let bodies = bodies_in_room(world, *root);
            per_actor
                .iter()
                .filter_map(|cached| {
                    let question = cached.question.as_ref()?;
                    let open: Vec<Entity> = bodies
                        .iter()
                        .copied()
                        .filter(|body| {
                            catalog
                                .ask_for(world, question, *body)
                                .is_some_and(|outcome| opens(&outcome))
                        })
                        .collect();
                    Some(ambition_platformer2d_shared_tangle::feature_overlay::GatePass {
                        block: format!("{GATED_LOCK_BLOCK_PREFIX}{}", cached.wall.id),
                        bodies: open,
                    })
                })
                .filter(|pass| !pass.bodies.is_empty())
                .collect()
        };
        let standing: Vec<GatedLockWall> = walls
            .iter()
            .filter(|cached| {
                // ⛔ AN UNPREPARABLE QUESTION LEAVES THE WALL STANDING, the same
                // direction an unanswerable one does, and for the same reason: a gate
                // that opened because nobody could ask its question would open in
                // exactly the situations where the world is least well understood.
                //
                // ⭐ NO RE-PREPARATION HERE. The question was prepared when the cache
                // was built, and the cache rebuilds when the catalog moves, so the
                // late-provider case the old per-frame retry existed for is handled
                // on that edge instead of by parsing on every tick for every wall.
                let Some(question) = cached.question.clone() else {
                    verdicts.insert(
                        cached.wall.id.clone(),
                        ConditionOutcome::unanswerable("the wall's question could not be prepared"),
                    );
                    return !god_opens;
                };
                // ⭐ THE WALL NAMES ITSELF. Its id is what an author sees in the
                // level, and it is what makes two walls asking one flag in one
                // tick two readable entries rather than an apparent repeat.
                // Asked in its room: a question a room answers as it reads
                // it (a boss this room saw fall, rewound with it) is.
                let asked_by = ambition_platformer2d_shared_tangle::authored_logic::AuthoredAsk::new(
                    "lock_wall",
                    cached.wall.id.clone(),
                );
                let verdict = match world.get::<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>(*root) {
                    Some(room) => catalog.ask_in(world, &question, *room, &asked_by),
                    None => catalog.ask(world, &question, &asked_by),
                };
                // A per-actor wall stands whatever the population answer is;
                // the answer is still published, as the explanation.
                let stands = !opens(&verdict)
                    || question.answers_for_a_subject(&catalog);
                verdicts.insert(cached.wall.id.clone(), verdict);
                stands && !god_opens
            })
            .map(|cached| cached.wall.clone())
            .collect();
        standing_by_room.push((*root, standing, passes));
    }
    // Published whether or not anything stands: an open wall's verdict is the
    // answer to "why is it open". A room with no walls never reaches here — it
    // publishes the same empty map through `retract_gated_lock_wall_verdicts`.
    {
        let mut published = world.get_resource_or_insert_with(GatedLockWallVerdicts::default);
        if published.by_wall != verdicts {
            published.by_wall = verdicts;
        }
    }
    // Each room's standing walls are that room's authored walls, so they go to
    // that room's own overlay.
    for (root, standing, passes) in standing_by_room {
        if standing.is_empty() {
            continue;
        }
        let Some(mut overlay) =
            world.get_mut::<ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay>(root)
        else {
            continue;
        };
        for wall in standing {
            match wall.locks {
                crate::rooms::LockedPassage::Solid => overlay.gate_solids.push(ambition_platformer2d_core::Block::solid(
                    format!("{GATED_LOCK_BLOCK_PREFIX}{}", wall.id),
                    wall.min,
                    wall.size,
                )),
                // No ladder in its box: the room's ladders are carved where
                // it stands, and come back from the base when it opens.
                crate::rooms::LockedPassage::Climbing => overlay
                    .climbable_carves
                    .push(ambition_platformer2d_core::Aabb { min: wall.min, max: wall.min + wall.size }),
            }
        }
        overlay.gate_passes.extend(passes);
    }
}

/// The bodies in the live room `root` is the root of, in entity order: each
/// one stamped with that room, or unstamped while it is the only live room
/// (the rule of `LiveRooms::of`). A body is anything a body condition can be
/// asked of: it has kinematics or abilities.
fn bodies_in_room(world: &mut World, root: Entity) -> Vec<Entity> {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let Some(room) = world.get::<LiveRoomInstance>(root).copied() else {
        return Vec::new();
    };
    let sole = world
        .query_filtered::<(), With<RoomInstanceRoot>>()
        .iter(world)
        .count()
        == 1;
    let mut bodies: Vec<Entity> = world
        .query_filtered::<(Entity, Option<&InRoomInstance>), Or<(
            With<ambition_platformer2d_core::body_clusters::BodyKinematics>,
            With<ambition_platformer2d_core::body_clusters::BodyAbilities>,
        )>>()
        .iter(world)
        .filter(|(_, stamp)| match stamp {
            Some(stamp) => stamp.0 == room,
            None => sole,
        })
        .map(|(body, _)| body)
        .collect();
    bodies.sort();
    bodies
}

/// Prepare one wall's authored question, or `None` when the catalog cannot yet
/// answer for it.
///
/// ⚠ SILENT ON FAILURE, because the caller's answer to `None` is already the safe
/// one and a per-frame retry would make a warning here a per-frame warning. The
/// visible symptom of a permanently unpreparable wall is a wall that never opens,
/// which is the same symptom the unanswerable path has always had.
/// Prepare one wall's question, REPORTING the authored fault when it cannot be.
///
/// ⛔⛔ THE `.ok()` THIS REPLACES WAS A SILENT SOFT-LOCK. `prepare` returns a
/// `PreparationError` carrying the authored source and the reason — its own doc
/// says it keeps the source because *"a diagnostic an author cannot act on"* is
/// useless — and this threw all of it away. A misspelt `gated_by` therefore
/// produced a wall that stands FOREVER, in a room the player cannot finish, with
/// nothing written anywhere. That is the worst shape a failure can take here:
/// the level is wrong, the engine knows exactly why, and nobody is told.
///
/// The wall still stands (an unanswerable gate must not open — see the caller),
/// so this changes no behaviour. It changes whether anyone can find out.
/// ⭐⭐ THE ONE DECISION ABOUT WHAT AN AUTHORED `gated_by` VALUE MEANS.
///
/// Public because a SECOND surface needs it and must not restate it: a content
/// check that asks whether every authored gate in the shipped worlds can be
/// prepared has to make exactly this choice, and a copy of five lines in a test
/// would validate a rule the game had stopped applying. That is the defect
/// `prepare_authored_arg` records one crate over — two authorities on what an
/// authored value means, differing by a spelling accepted on one road and not
/// the other.
///
/// The rule: a first token shaped like `domain.question` names a whole condition
/// LINE and the rest are its arguments; anything else is a flag id for
/// `world.flag_set`. See [`names_its_own_condition`] for why that test is
/// syntactic and never repairs.
pub fn prepare_authored_gate(
    catalog: &ConditionCatalog,
    authored: &str,
) -> Result<PreparedCondition, ambition_platformer2d_shared_tangle::authored_logic::PreparationError>
{
    catalog.prepare_line(&gate_line(authored))
}

/// The condition line a `gated_by` asks: the line itself, or, for a bare
/// flag (maybe after `not`), `world.flag_set` of it. `not` and the joins are
/// the condition line's own words, read once, by the catalog.
fn gate_line(authored: &str) -> String {
    let (denied, rest) = gate_sense(authored);
    if names_its_own_condition(rest) {
        authored.trim().to_string()
    } else {
        format!("{}world.flag_set {rest}", if denied { "not " } else { "" })
    }
}

fn prepare_question(
    room: &str,
    catalog: &ConditionCatalog,
    wall: &GatedLockWall,
) -> Option<PreparedCondition> {
    let authored = wall.gated_by.as_str();
    match prepare_authored_gate(catalog, authored) {
        Ok(prepared) => Some(prepared),
        Err(error) => {
            // Room, wall and authored text: the three facts an author needs to
            // find the row in the level. `reason` is the substrate's own words
            // ("takes 2 arguments, got 1", an unknown id) and is quoted rather
            // than re-worded.
            bevy_log::error!(
                target: "ambition_platformer2d::gated_lock_walls",
                "room `{room}` wall `{}` is gated by `{}`, which cannot be prepared: {} \
                 (authored source `{}`). The wall STANDS until this is fixed — a gate \
                 whose question cannot be asked must not open. A `gated_by` whose first \
                 token is a `domain.question` id is read as a whole condition line; \
                 anything else is a flag name for `world.flag_set`.",
                wall.id,
                wall.gated_by,
                error.reason(),
                error.source(),
            );
            None
        }
    }
}

/// Whether an authored gate is turned round, and the condition it asks.
///
/// A first word `not`, and the rest of the line.
fn gate_sense(authored: &str) -> (bool, &str) {
    let line = authored.trim_start();
    match line.split_once(char::is_whitespace) {
        Some(("not", condition)) => (true, condition.trim_start()),
        _ => (false, line),
    }
}

/// Whether the answer `outcome` opens a wall: yes opens it. A `not` in its
/// line is the line's own (`not x` holds when `x` does not), and an answer
/// that could not be given opens nothing, however the line is turned.
pub(crate) fn opens(outcome: &ConditionOutcome) -> bool {
    outcome.is_satisfied()
}

/// Does this authored value NAME its condition, or is it a bare flag?
///
/// ⛔ SYNTACTIC, AND IT NEVER REPAIRS — the same rule
/// [`ConditionId::parse`] holds itself to. A first token shaped like
/// `domain.question` names a condition and the rest of the line is its
/// arguments; anything else is a flag name. Deliberately NOT "is a condition
/// with this id published": an author who names a condition that does not exist
/// must get the catalog's diagnostic and a wall that stands, not a silent
/// demotion to a flag lookup that will never be satisfied either.
fn names_its_own_condition(authored: &str) -> bool {
    authored
        .split_whitespace()
        .next()
        .and_then(ConditionId::parse)
        .is_some()
}

