//! A host body whose construction is its rows, built on a guest that did
//! not predict it (HP5, `docs/planning/engine/hosted-prediction-contract.md`).
//!
//! The host replicates every body that carries `SimId` and `BodyKinematics`.
//! A character also gets a spawn row, built through the character
//! constructors. A body with no character form, such as a projectile, got
//! nothing a guest could build: a bare entity with a body row. Such a body's
//! construction is its rollback rows. Every row a shot carries has a
//! canonical codec (its live marker, gameplay, kinematics, credit,
//! allegiance, kind and visual), the codecs a room restore recreates it
//! through. So the host sends, once, the body's continuation at its first
//! publication ([`RowRecipe`]), and the guest imports it onto the replicated
//! entity: the native rows make the native occupant.
//!
//! References are portable: the shot's owner crosses by its `SimId`
//! (`declare_portable_references`), and a recipe whose reference this App
//! cannot resolve waits for it. The bindings a continuation leaves out are
//! the guest's: the recipe's `SimId`, and the guest's own seat's room (the
//! visibility filter sends a guest only that room's bodies).
//!
//! A predicting guest proposes the bodies its simulation mints (Bob's shot is
//! minted on both Apps with one `SimId`). While its occurrence lives,
//! replication joins the host's entity to it by `SimId`, and the recipe is not
//! imported. When the guest's simulation already ended it (a shot shorter than
//! the link's delay ends before the host's copy arrives), the host's copy is
//! not built again: the guest records each occurrence its simulation ended
//! ([`EndedHere`]), and the host's transport of it waits, unbuilt, for the
//! host's despawn. The host's despawn retires the occupant with its entity.
//!
//! A predicting guest simulates its room's other bodies too, and their rows
//! are the host's: an enemy there is where the host's word puts it. Its
//! issue is the host's word as well. A body the guest's simulation mints for
//! a spawner it does not predict is removed at its birth
//! ([`withhold_unpredicted_issue`]), and the host's copy is built from its
//! recipe when it arrives. Without this the guest held its own copy beside
//! the host's, and shots the host never fired.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use ambition_characters::actor::CharacterForm;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_runtime::rollback::room_snapshot::{Continuation, ContinuationFault, RoomSnapshotRows};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// A host body's construction: its `SimId` and the canonical rows it carried
/// when first published.
#[derive(Component, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowRecipe {
    pub sim_id: String,
    pub rows: Vec<(u64, Vec<u8>)>,
}

/// On the host, before the send: put its recipe on each replicated body
/// with no character form that has none.
pub(crate) fn write_row_recipes(world: &mut World) {
    let bodies: Vec<(Entity, String)> = world
        .query_filtered::<(Entity, &SimId), (With<BodyKinematics>, With<Replicated>, Without<CharacterForm>, Without<RowRecipe>)>()
        .iter(world)
        .map(|(body, id)| (body, id.as_str().to_owned()))
        .collect();
    if bodies.is_empty() {
        return;
    }
    let Some(rows) = world.remove_resource::<RoomSnapshotRows>() else { return };
    let recipes: Vec<(Entity, RowRecipe)> = bodies
        .into_iter()
        .map(|(body, sim_id)| (body, RowRecipe { sim_id, rows: rows.continuation(world, body).rows }))
        .collect();
    world.insert_resource(rows);
    for (body, recipe) in recipes {
        world.entity_mut(body).insert(recipe);
    }
}

/// What a guest's recipe construction did, for a caller to read.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuestRecipeStats {
    /// Host bodies built from their recipe.
    pub built: u32,
    /// Recipes this App cannot import (a row it does not know). A recipe
    /// whose value does not decode here, such as one that names a body this
    /// App does not hold yet, is not refused: it is tried again each frame.
    pub refused: u32,
    /// Host bodies not built because this App's simulation already ended the
    /// same occurrence ([`EndedHere`]).
    pub concluded: u32,
    /// Bodies this App's simulation minted for a spawner it does not predict,
    /// removed at their birth ([`withhold_unpredicted_issue`]).
    pub withheld: u32,
    /// Proposals of the predicted subject that the host's word passed with
    /// no copy of them, retired ([`retire_refused_proposals`]).
    pub refused_proposals: u32,
}

/// On a guest: the occurrences with no character form that this App's own
/// simulation built and then ended, by `SimId`, with the tick each ended on.
/// A room restore that removes an occurrence records it too; its replay builds
/// it again, and a live holder of the `SimId` overrides the record.
#[derive(Resource, Default)]
pub(crate) struct EndedHere(BTreeMap<String, u64>);

/// How long a record is kept: past this, the host's copy of the occurrence,
/// or a save that held the body, is older than any word the guest still
/// admits (`REWIND_HORIZON`, twice).
const ENDED_HERE_KEPT: u64 = 2 * crate::REWIND_HORIZON;

/// On a guest: the bodies built from the host's word (its spawn row or its
/// recipe) that are gone, with the tick each went on. The replicated
/// transport went with each, so the host's word no longer reaches it. A
/// correction's restore to a save that held one does not make it again
/// (`room_rollback::replay_room`).
#[derive(Resource, Default)]
pub(crate) struct RetiredHostBodies(BTreeMap<Entity, u64>);

impl RetiredHostBodies {
    pub(crate) fn holds(&self, body: Entity) -> bool {
        self.0.contains_key(&body)
    }
}

/// On a guest: record a body built from the host's word that is gone.
pub(crate) fn record_retired_host_body(
    removed: On<Remove, SimId>,
    bodies: Query<(), Or<(With<BuiltFromRecipe>, With<crate::BuiltFromSpawnRow>)>>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut retired: ResMut<RetiredHostBodies>,
) {
    if let (Ok(()), Some(tick)) = (bodies.get(removed.entity), tick) {
        retired.0.insert(removed.entity, tick.0);
    }
}

/// On a predicting guest: a body its simulation minted that is not its to
/// make. It is not an occurrence that ended here.
#[derive(Component)]
pub(crate) struct WithheldIssue;

/// On a predicting guest: take out at its birth a body the simulation mints
/// for a spawner it does not predict (its `SimId` is spawned by a body here
/// that is not the predicted subject nor the subject's issue). The spawner
/// takes the host's rows, so its issue is the host's word: the host's copy
/// is built from its recipe. A body the subject or its issue mints is
/// predicted with the subject and kept.
///
/// It is disabled at once, so nothing in this tick meets it, and despawned
/// after the frame's simulation ([`despawn_withheld_issue`]): the spawner's
/// own commands for it are still queued.
pub(crate) fn withhold_unpredicted_issue(
    added: On<Add, SimId>,
    bodies: Query<&SimId, (With<BodyKinematics>, Without<Remote>)>,
    ids: Query<&SimId>,
    drivers: Query<(&ambition_characters::control::DrivingParticipant, &SimId)>,
    predicts: Option<Res<crate::PredictsOwnBody>>,
    seat: Option<Res<crate::LocalSeat>>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut stats: ResMut<GuestRecipeStats>,
    mut commands: Commands,
) {
    let (Some(_), Some(seat)) = (predicts, seat) else { return };
    let Ok(id) = bodies.get(added.entity) else { return };
    let Some((spawner, sequence)) = id.as_str().rsplit_once('/') else { return };
    if sequence.is_empty() || !sequence.bytes().all(|byte| byte.is_ascii_digit()) {
        return;
    }
    // Only an issue of a body this App holds: other ids end in a number too.
    if !ids.iter().any(|known| known.as_str() == spawner) {
        return;
    }
    let predicted = drivers
        .iter()
        .filter(|(driver, _)| driver.0 == seat.0)
        .any(|(_, subject)| id.as_str().strip_prefix(subject.as_str()).is_some_and(|rest| rest.starts_with('/')));
    if predicted {
        // A proposal: the host's copy answers it ([`retire_refused_proposals`]).
        if let Some(tick) = tick {
            commands.entity(added.entity).insert(ProposedAt(tick.0));
        }
        return;
    }
    commands.entity(added.entity).insert((WithheldIssue, bevy::ecs::entity_disabling::Disabled));
    stats.withheld += 1;
}

/// On a predicting guest: a body the predicted subject minted (its proposal),
/// with the tick the guest's simulation minted it on.
#[derive(Component)]
pub(crate) struct ProposedAt(u64);

/// On a predicting guest: a proposal retired as refused. It is not an
/// occurrence that ended here, so a host copy that arrives after all (the
/// host fired it late, in a rewind for a late input) is built from its
/// recipe.
#[derive(Component)]
pub(crate) struct RefusedProposal;

/// The ticks the host's word must pass a proposal's birth by before its
/// absence is a refusal. The host runs the guest's input for a tick on that
/// tick, and a body it mints is published with that tick's word; one tick
/// more allows for the word's order on the link.
const PROPOSAL_ANSWER_TICKS: u64 = 1;

/// On a predicting guest, after the receive: retire each proposal of the
/// subject that the host refused (HP5). The host publishes every body it
/// mints, and replication joins its copy to the guest's by `SimId`
/// (`Remote`). A proposal still not joined when the host's word has passed
/// its birth tick has no host copy: the host did not make it. Without this,
/// the guest's own shot lived out its whole prediction, unless a correction
/// of the subject happened to replay over it.
pub(crate) fn retire_refused_proposals(world: &mut World) {
    if !world.contains_resource::<crate::PredictsOwnBody>() {
        return;
    }
    let Some(host) = world.query::<&crate::HostTick>().iter(world).next().map(|tick| tick.0) else { return };
    let refused: Vec<Entity> = world
        .query_filtered::<(Entity, &ProposedAt), Without<Remote>>()
        .iter(world)
        .filter(|(_, at)| host >= at.0 + PROPOSAL_ANSWER_TICKS)
        .map(|(body, _)| body)
        .collect();
    for body in refused {
        world.entity_mut(body).insert(RefusedProposal);
        world.despawn(body);
        world.resource_mut::<GuestRecipeStats>().refused_proposals += 1;
    }
}

/// On a predicting guest, after the frame's simulation: despawn the bodies
/// [`withhold_unpredicted_issue`] took out.
pub(crate) fn despawn_withheld_issue(
    mut commands: Commands,
    withheld: Query<Entity, (With<WithheldIssue>, With<bevy::ecs::entity_disabling::Disabled>)>,
) {
    for body in &withheld {
        commands.entity(body).despawn();
    }
}

/// On a guest: record an occurrence this App's simulation ended.
pub(crate) fn record_ended_here(
    removed: On<Remove, SimId>,
    bodies: Query<&SimId, (With<BodyKinematics>, Without<CharacterForm>, Without<Remote>, Without<WithheldIssue>, Without<RefusedProposal>)>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut ended: ResMut<EndedHere>,
) {
    let (Ok(id), Some(tick)) = (bodies.get(removed.entity), tick) else { return };
    ended.0.insert(id.as_str().to_owned(), tick.0);
}

/// On a guest: a body built from its recipe. A correction's replay cannot
/// make it again, so a restore to a save before its build leaves it
/// (`room_rollback::replay_room`).
#[derive(Component)]
pub(crate) struct BuiltFromRecipe;

/// Marks a recipe this App refused or concluded, so it is not tried again.
#[derive(Component)]
pub(crate) struct RecipeRefused;

/// On a guest, after the receive: build each host body it holds no occupant
/// for, by importing its recipe onto the replicated entity.
pub(crate) fn build_from_row_recipes(world: &mut World) {
    if let Some(now) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0) {
        world.resource_mut::<EndedHere>().0.retain(|_, at| now.saturating_sub(*at) <= ENDED_HERE_KEPT);
        world.resource_mut::<RetiredHostBodies>().0.retain(|_, at| now.saturating_sub(*at) <= ENDED_HERE_KEPT);
    }
    let pending: Vec<(Entity, RowRecipe)> = world
        .query_filtered::<(Entity, &RowRecipe), (With<Remote>, Without<BodyKinematics>, Without<RecipeRefused>)>()
        .iter(world)
        .map(|(body, recipe)| (body, recipe.clone()))
        .collect();
    if pending.is_empty() {
        return;
    }
    let Some(rows) = world.remove_resource::<RoomSnapshotRows>() else { return };
    let own_room = crate::own_seat_room(world);
    let session = ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::for_optional_active_session(
        world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>(),
    );
    for (body, recipe) in pending {
        if world.resource::<EndedHere>().0.contains_key(&recipe.sim_id) && crate::admission::body_named(world, &recipe.sim_id).is_none() {
            world.entity_mut(body).insert(RecipeRefused);
            world.resource_mut::<GuestRecipeStats>().concluded += 1;
            continue;
        }
        let continuation = Continuation { rows: recipe.rows };
        match rows.admits(world, &continuation) {
            Ok(()) => {}
            // A row another composition wrote: this App never imports it.
            Err(ContinuationFault::UnknownRow(_)) => {
                world.entity_mut(body).insert(RecipeRefused);
                world.resource_mut::<GuestRecipeStats>().refused += 1;
                continue;
            }
            // A value that does not decode here, which includes a reference
            // to a body this App does not hold yet: try again next frame.
            Err(_) => continue,
        }
        let imported = rows.import_continuation(world, body, &continuation);
        assert!(imported.is_ok(), "an admitted recipe did not import: {imported:?}");
        let mut queue = bevy::ecs::world::CommandQueue::default();
        {
            let mut commands = Commands::new(&mut queue, world);
            let mut entity = commands.entity(body);
            entity.insert((
                SimId::from_snapshot(recipe.sim_id),
                ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity,
                BuiltFromRecipe,
            ));
            if let Some(session) = session {
                session.in_room(own_room).apply_to(&mut entity);
            }
        }
        queue.apply(world);
        world.resource_mut::<GuestRecipeStats>().built += 1;
    }
    world.insert_resource(rows);
}
