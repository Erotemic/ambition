//! The boss rows of a construction plan: the boss domain plans them from its
//! catalog ([`RoleRowPlanner`] for [`BossCatalog`]) and builds them
//! ([`BossRole`], an [`ActorRole`]). Construction calls both and names no boss
//! type, so a composition without this domain plans no boss row and refuses a
//! room that places one.

use crate::{BossCatalog, BossOverrides, ResolvedBoss};
use ambition_characters::actor::ActorFaction;
use ambition_platformer2d_actor_spawn::{SpawnActorKind, SpawnActorRequest};
use ambition_platformer2d_construction::{
    giant_hand_rows, recipe_authored_boss, recipe_staged_actor, ActorConstructionError,
    ActorConstructionParams, ActorConstructionRequest, ActorRole, ActorRoleRow, ActorRootCtx,
    PlannedMountCapabilities, RoleRowPlanner,
};
use ambition_platformer2d_core::snapshot::canonical;
use ambition_platformer2d_shared_tangle::construction::RecipeId;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// A boss row, with what it is built from resolved from the catalog when it
/// was planned, so building it reads no catalog.
#[derive(Clone, Debug, serde::Serialize)]
pub enum BossRole {
    /// An authored boss, built with default overrides.
    Authored {
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_entity_catalog::placements::BossBrain,
        >,
        resolved: ResolvedBoss,
        /// It stands in a practice room (`RoomMetadata::practice`).
        practice: bool,
        /// The placement it sleeps until is cleared
        /// (`RoomSpec::boss_successions`), or `None`.
        wakes_after: Option<String>,
        /// The descendant ordinals its hands take, so the boss's own spawns
        /// start after them.
        reserved_descendants: u64,
    },
    /// A staged request for a boss.
    Staged { request: SpawnActorRequest, resolved: ResolvedBoss },
}

impl BossRole {
    fn resolved(&self) -> &ResolvedBoss {
        match self {
            Self::Authored { resolved, .. } | Self::Staged { resolved, .. } => resolved,
        }
    }
}

impl ActorRole for BossRole {
    fn recipe(&self) -> RecipeId {
        match self {
            Self::Authored { .. } => recipe_authored_boss(),
            Self::Staged { .. } => recipe_staged_actor(),
        }
    }

    fn family(&self) -> &'static str {
        match self {
            Self::Authored { .. } => "authored-boss",
            Self::Staged { .. } => "staged-actor",
        }
    }

    fn summary(&self) -> String {
        match self {
            Self::Authored { authored, practice, .. } => {
                let practice = if *practice { " practice" } else { "" };
                format!("authored-boss {} {}{practice}", authored.id, authored.name)
            }
            Self::Staged { request, .. } => format!("staged-actor {} {} boss", request.id, request.name),
        }
    }

    fn payload(&self) -> Result<Vec<u8>, canonical::Error> {
        canonical::encode(self)
    }

    /// A boss takes `CanPilot` from its behaviour profile and is never itself
    /// a mount: the boss assembly installs no `Mountable`.
    fn mount_capabilities(&self) -> PlannedMountCapabilities {
        PlannedMountCapabilities {
            mount_class: None,
            pilots: self.resolved().behavior.pilotable_mount_classes.clone(),
        }
    }

    /// Refuse a boss whose encounter script cannot run in `room`: the
    /// encounter prepares its live script later with the same function.
    fn preflight(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        sim_id: &SimId,
    ) -> Result<(), ActorConstructionError> {
        // A boss built without an encounter runs no script:
        // `sync_boss_encounter_entities` gives it no encounter to run one in.
        if let Self::Staged {
            request: SpawnActorRequest { kind: SpawnActorKind::Boss { overrides, .. }, .. },
            ..
        } = self
        {
            if overrides.no_encounter {
                return Ok(());
            }
        }
        crate::prepare_boss_encounter_script(&self.resolved().behavior, &room.props)
            .map(|_| ())
            .map_err(|error| ActorConstructionError::EncounterScriptCannotRun {
                room: room.id.clone(),
                boss: sim_id.clone(),
                error,
            })
    }

    fn construct(&self, ctx: &mut ActorRootCtx<'_, '_, '_>) {
        let services = ctx.services;
        let context = &services.context;
        match self {
            Self::Authored { authored, resolved, practice, wakes_after, reserved_descendants } => {
                let fate = ctx.facts.boss_fate(&authored.id);
                crate::assembly::spawn_boss_with_overrides_into(
                    &context.sprite_content,
                    &mut ctx.root_scope(),
                    resolved,
                    &context.prepared,
                    &context.sheets,
                    authored,
                    &BossOverrides::default(),
                    fate,
                    *practice,
                    wakes_after.clone(),
                );
                if *reserved_descendants > 0 {
                    ctx.insert(ambition_platformer2d_shared_tangle::sim_id::SimIdCounter(*reserved_descendants));
                }
            }
            Self::Staged { request, resolved } => {
                let fate = ctx.facts.boss_fate(&request.id);
                crate::assembly::spawn_staged_boss_into(
                    &context.sprite_content,
                    &mut ctx.root_scope(),
                    &context.sheets,
                    &context.prepared,
                    resolved,
                    request,
                    fate,
                );
            }
        }
    }
}

/// The boss domain plans its rows from the catalog its generation froze.
impl RoleRowPlanner for BossCatalog {
    /// Each authored boss, then the hands its character states.
    fn authored_rows(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    ) -> Vec<ActorConstructionRequest> {
        let mut requests = Vec::new();
        for boss in &room.boss_spawns {
            let host = SimId::placement(&boss.id);
            let origin = |instance: String| ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored {
                source: room.id.clone(),
                instance,
            };
            let resolved = self.resolve(&boss.name, &boss.payload);
            let hands = prepared
                .and_then(|cast| cast.get(resolved.behavior.character.as_str()))
                .and_then(|definition| ambition_platformer2d_actor_spawn::limbs_of(Some(definition)))
                .map(|limbs| ambition_platformer2d_actor_spawn::giant_hand_plans(&boss.id, boss.aabb, limbs))
                .unwrap_or_default();
            requests.push(ActorConstructionRequest {
                sim_id: host.clone(),
                origin: origin(boss.id.clone()),
                parameters: ActorConstructionParams::Role(ActorRoleRow::new(BossRole::Authored {
                    authored: boss.clone(),
                    resolved,
                    practice: room.metadata.practice,
                    wakes_after: room.boss_predecessor_of(&boss.id).map(str::to_owned),
                    reserved_descendants: hands.iter().map(|hand| hand.ordinal + 1).max().unwrap_or(0),
                })),
                relations: Vec::new(),
            });
            requests.extend(giant_hand_rows(
                &host,
                &boss.name,
                hands,
                ActorFaction::Boss,
                Some(ActorFaction::Boss),
                |hand| origin(hand.feature_id.clone()),
            ));
        }
        requests
    }

    fn staged_row(&self, request: &SpawnActorRequest) -> Option<ActorConstructionParams> {
        let SpawnActorKind::Boss { brain, .. } = &request.kind else {
            return None;
        };
        Some(ActorConstructionParams::Role(ActorRoleRow::new(BossRole::Staged {
            request: request.clone(),
            resolved: self.resolve(&request.name, brain),
        })))
    }
}

/// A session's frozen catalog plans its generation's boss rows.
impl RoleRowPlanner for crate::ActiveSessionBosses {
    fn authored_rows(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    ) -> Vec<ActorConstructionRequest> {
        self.0.authored_rows(room, prepared)
    }

    fn staged_row(&self, request: &SpawnActorRequest) -> Option<ActorConstructionParams> {
        self.0.staged_row(request)
    }
}
