//! Immutable room preparation inputs selected on the simulation timeline.

mod custody;

use crate::checkpoint::AcceptedCheckpointRestore;
use crate::lifecycle_commit::{PendingIntent, PendingLifecycleCommit};
use ambition_platformer2d_shared_tangle::lifecycle::{
    AuthoredOccurrences, MintedItemBaseline, SessionWorldMut, SessionWorldRef, SessionRoot,
};
use bevy::prelude::*;
use std::sync::Arc;

/// The live rooms one lifecycle operation touches (ISL-3a).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferFootprint {
    /// The rooms that decided it: where its members stand, or the room a
    /// bodyless rebuild names. A replay of one of these can decide it again.
    pub sources: std::collections::BTreeSet<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    /// Every live room whose population, custody or existence it changes:
    /// the sources, the rooms its custody carries bodies from, a live room it
    /// joins, and each room it retires.
    pub rooms: std::collections::BTreeSet<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// The footprint of the pending lifecycle operation, from the same transfer
/// plan preparation and publication use. A checkpoint operation may restart
/// the session, so it counts every live room. `None` when nothing is pending.
pub fn pending_transfer_footprint(world: &mut World) -> Option<TransferFootprint> {
    let pending = world.get_resource::<PendingLifecycleCommit>()?.peek()?.clone();
    let mut state = bevy::ecs::system::SystemState::<custody::CustodyEndingAtCommit>::new(world);
    let custody = state.get(world).ok()?;
    Some(custody.footprint(&pending.kind, pending.checkpoint_operation.is_some()))
}

/// Continuity selected for one room operation. Host readiness cannot change it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomContinuityInputs {
    pub occurrences: Option<AuthoredOccurrences>,
    pub minted: Option<MintedItemBaseline>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPreparationError {
    MissingRestoreInputs,
}

impl std::fmt::Display for RoomPreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRestoreInputs => {
                f.write_str("the admitted checkpoint restore has no pinned inputs")
            }
        }
    }
}

#[derive(Debug, PartialEq)]
struct CapturedInputs {
    admission: PendingIntent,
    continuity: Result<RoomContinuityInputs, RoomPreparationError>,
    attempt: u8,
    checksum: u64,
}

/// Snapshot clones share the selected ledger and mint descriptions.
#[derive(Clone, Debug)]
pub struct RoomPreparation(Arc<CapturedInputs>);

impl PartialEq for RoomPreparation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl RoomPreparation {
    pub fn admission(&self) -> &PendingIntent {
        &self.0.admission
    }

    pub fn checksum(&self) -> u64 {
        self.0.checksum
    }

    pub fn continuity(&self) -> Result<&RoomContinuityInputs, RoomPreparationError> {
        self.0.continuity.as_ref().map_err(|error| *error)
    }
}

/// Session state. A withdrawal clears the selection; rollback restores it.
#[derive(Component, Default, Clone, Debug, PartialEq)]
pub struct CapturedRoomPreparation(Option<RoomPreparation>);

impl CapturedRoomPreparation {
    pub fn for_operation(&self, operation: &PendingIntent) -> Option<&RoomPreparation> {
        self.0
            .as_ref()
            .filter(|selected| &selected.0.admission == operation)
    }

    pub fn checksum(&self) -> u64 {
        self.0.as_ref().map_or(0, |selected| selected.0.checksum)
    }

    /// Forget the pinned inputs. A host that drops the admission they were
    /// pinned for calls it in the same write: an admission is named by its
    /// frame and kind, and a rebased timeline counts frames from one again,
    /// so the same crossing recorded anew would otherwise match the old pin
    /// and be prepared from a world that has since moved on.
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// The continuity projection shared by admission and publication.
#[derive(bevy::ecs::system::SystemParam)]
pub struct RoomContinuity<'w, 's> {
    accepted: Query<'w, 's, &'static AcceptedCheckpointRestore, With<SessionRoot>>,
    ledger: Option<Res<'w, AuthoredOccurrences>>,
    // The item owner's retained recipes, live and dormant (IR2): never the
    // save's rows, which are only its export.
    retained: Query<'w, 's, &'static ambition_platformer2d_shared_tangle::lifecycle::RetainedMintRecipes, With<SessionRoot>>,
    custody: custody::CustodyEndingAtCommit<'w, 's>,
}

impl RoomContinuity<'_, '_> {
    pub fn select(&self, intent: &crate::lifecycle_commit::LifecycleIntent,
        restore: Option<crate::checkpoint::CheckpointOperationKey>,
    ) -> Result<RoomContinuityInputs, RoomPreparationError> {
        select_continuity(intent, restore, self.accepted.single().ok(),
            self.ledger.as_deref(), self.retained.single().ok(), &self.custody)
    }
}

/// Run condition: a lifecycle operation is admitted and its preparation
/// inputs are not pinned yet. A domain whose durable rows lag its live bodies
/// (IR3: a placed item's pose) writes them before the pin, so a plan that
/// rebuilds a live room reads where its objects are now.
pub fn an_admission_awaits_its_inputs(
    pending: Option<Res<PendingLifecycleCommit>>,
    captured: Option<SessionWorldRef<CapturedRoomPreparation>>,
) -> bool {
    let Some(operation) = pending.as_deref().and_then(PendingLifecycleCommit::peek) else {
        return false;
    };
    captured.is_none_or(|captured| captured.for_operation(operation).is_none())
}

/// Run after lifecycle producers and durable mirrors, outside the mode gate.
/// Capture on admission: a peer hold can prevent the next simulation frame.
pub fn capture_room_preparation_inputs(
    pending: Res<PendingLifecycleCommit>,
    mut captured: SessionWorldMut<CapturedRoomPreparation>,
    current: RoomContinuity,
) {
    let Some(operation) = pending.peek() else {
        if captured.0.is_some() {
            captured.0 = None;
        }
        return;
    };
    if captured.for_operation(operation).is_some() {
        return;
    }
    let continuity = current.select(&operation.kind, operation.checkpoint_operation);
    captured.0 = Some(RoomPreparation::new(operation, continuity, 0));
}

impl RoomPreparation {
    pub fn attempt(&self) -> u8 {
        self.0.attempt
    }

    /// Only travel can select new live inputs. A checkpoint keeps its admitted snapshot.
    pub fn renew(&self, inputs: RoomContinuityInputs) -> Option<Self> {
        use crate::lifecycle_commit::{LifecycleIntent, RoomTransitionDisposition};
        let operation = self.admission();
        if self.attempt() >= 3 || operation.checkpoint_operation.is_some()
            || !matches!(&operation.kind, LifecycleIntent::Transition(t)
                if t.disposition == RoomTransitionDisposition::Travel)
        {
            return None;
        }
        Some(Self::new(operation, Ok(inputs), self.attempt() + 1))
    }

    fn new(operation: &PendingIntent, continuity: Result<RoomContinuityInputs, RoomPreparationError>, attempt: u8) -> Self {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_bool, put_u8, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, operation.checksum());
        put_u8(&mut bytes, attempt);
        match &continuity {
            Ok(inputs) => {
                put_u8(&mut bytes, 0);
                put_bool(&mut bytes, inputs.occurrences.is_some());
                if let Some(ledger) = &inputs.occurrences {
                    put_u64(&mut bytes, ledger.peer_stable_checksum());
                }
                put_bool(&mut bytes, inputs.minted.is_some());
                if let Some(minted) = &inputs.minted {
                    put_u64(&mut bytes, minted.checksum());
                }
            }
            Err(RoomPreparationError::MissingRestoreInputs) => put_u8(&mut bytes, 1),
        }
        Self(Arc::new(CapturedInputs {
            attempt,
            admission: operation.clone(),
            continuity,
            checksum: checksum_bytes(&bytes),
        }))
    }

}

impl CapturedRoomPreparation {
    /// A peer renews its pin on the agreed simulation frame so rollback restores it.
    pub fn replace_attempt(&mut self, previous: &RoomPreparation, next: RoomPreparation) -> bool {
        if self.0.as_ref() != Some(previous) || previous.admission() != next.admission()
            || next.attempt() != previous.attempt() + 1
        {
            return false;
        }
        self.0 = Some(next);
        true
    }
}

fn select_continuity(
    intent: &crate::lifecycle_commit::LifecycleIntent,
    checkpoint_operation: Option<crate::checkpoint::CheckpointOperationKey>,
    accepted: Option<&AcceptedCheckpointRestore>,
    live: Option<&AuthoredOccurrences>,
    retained: Option<&ambition_platformer2d_shared_tangle::lifecycle::RetainedMintRecipes>,
    custody: &custody::CustodyEndingAtCommit,
) -> Result<RoomContinuityInputs, RoomPreparationError> {
    let restore = checkpoint_operation
        .map(|key| {
            accepted
                .and_then(|accepted| accepted.inputs_for_key(key))
                .ok_or(RoomPreparationError::MissingRestoreInputs)
        })
        .transpose()?;
    let restored = restore
        .and_then(|accepted| accepted.lifecycle.as_ref())
        .map(|lifecycle| lifecycle.occurrences.remembered());
    let occurrences = if let Some(restored) = restored {
        let survivors = custody.surviving(intent, restore.is_some_and(|accepted| accepted.fresh));
        Some(if survivors.is_empty() {
            restored.clone()
        } else {
            restored.with_custody_held(&survivors)
        })
    } else {
        let released = custody.released_by(intent, false);
        live.map(|ledger| {
            if released.is_empty() {
                ledger.clone()
            } else {
                ledger.with_custody_released(&released)
            }
        })
    };
    let minted = match restore {
        Some(accepted) => accepted.lifecycle.as_ref().and_then(|lifecycle| lifecycle.minted.clone()),
        None => retained.map(|retained| retained.recipes().clone()),
    };
    Ok(RoomContinuityInputs {
        occurrences,
        minted,
    })
}

#[cfg(test)]
mod tests;
