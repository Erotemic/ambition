//! The boss domain's extension adapters.
//!
//! The trigger: for each special key that an admitted module entry is bound
//! to, one [`BossSpecialCast`] invocation for each boss, each tick, with the
//! boss's settled facts and whether it pressed the key.
//!
//! The request: a boss module's [`BossSummonPort`] minion enters the summon
//! executor's one road (`SummonRequest` → character construction), in the boss's
//! encounter. See the port cards in `ambition_boss_special_port`.

use ambition_boss_special_port::{BossCaster, BossSpecialCast, BossSummonPort};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_characters::brain::action_set::{ActionRequest, SpecialActionSpec};
use ambition_characters::brain::{ActorActionMessage, BossAttackProfile, BossAttackState};
use ambition_combat::components::ActorTarget;
use ambition_extension_host::{
    AdmittedExtensions, ExtensionAppExt, ExtensionInvocations, ExtensionOutbox, InActorThink, InBossConduct, InTechniqueExecution,
    LowersIn,
};
use ambition_extension_sdk::phases::{ACTOR_THINK, TECHNIQUE_EXECUTION};
use ambition_extension_sdk::Port;
use ambition_platformer2d_core::{AabbExt, BodyKinematics};
use bevy::prelude::*;

use crate::{BossClusterRef, BossConfig};

/// Install the trigger port in `technique_execution`.
pub fn install(app: &mut App) {
    app.install_extension_trigger::<BossSpecialCast, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        // It casts for each boss; with none, nothing is cast.
        queue_boss_special_casts.run_if(any_with_component::<crate::BossEncounter>),
    );
}

/// Install the summon request port in `technique_execution`, and the drawn
/// row and the speech bubble there. The host
/// lowers a phase's request ports in install order; the composition installs
/// this one after the damage box, as the native techniques wrote them.
pub fn install_summons(app: &mut App) {
    app.install_extension_submitted_request::<BossSummonPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        lower_boss_summons::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossDismissSummonPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        lower_boss_dismissals::<InTechniqueExecution>,
    );
    // A body a module ticks in this phase (a summoned ally, by its status)
    // is drawn in a row of the module's, and speaks.
    app.install_extension_submitted_request::<ambition_boss_special_port::DrawnRowPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        crate::conduct::drain_drawn_rows::<InTechniqueExecution>.pipe(crate::conduct::draw_rows),
    );
    app.install_extension_submitted_request::<ambition_combat_port::SpeechBubblePort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        crate::conduct::drain_speech_bubbles::<InTechniqueExecution>.pipe(crate::conduct::show_speech_bubbles),
    );
}

/// Install the conducted-boss trigger and its boss-domain request ports in
/// `boss_conduct`: the pose, the drawn row, the guard, a burst, a camera shake, and a
/// summon.
pub fn install_conduct(app: &mut App) {
    use ambition_boss_special_port::{BossConductPort, ConductedPosePort, DrawnRowPort};
    use ambition_extension_sdk::phases::BOSS_CONDUCT;
    // The burst adapter writes this message; a composition with the port has
    // it, whether or not anything else in it draws particles.
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.install_extension_trigger::<BossConductPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        // It conducts each boss; with none there is nothing to conduct.
        crate::conduct::queue_boss_conducts.run_if(any_with_component::<crate::BossEncounter>),
    );
    app.install_extension_observation::<ambition_boss_special_port::BossRosterPort>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::roster_of,
    );
    app.install_extension_observation::<ambition_boss_special_port::MountViewPort>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::mount_of,
    );
    app.install_extension_submitted_request::<ConductedPosePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_conducted_poses,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::LimbPosePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_limb_poses.pipe(crate::conduct::pose_limbs),
    );
    app.install_extension_request::<ambition_boss_special_port::LimbBondPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_limb_bonds.pipe(crate::conduct::bond_limbs),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::LimbOpeningPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_limb_openings.pipe(crate::conduct::open_limbs),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::LimbBlowPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_limb_blows.pipe(crate::conduct::pass_limb_blows),
    );
    app.install_extension_request::<ambition_boss_special_port::LimbStrikePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_limb_strikes.pipe(crate::conduct::strike_with_limbs),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::MountLaunchPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_mount_launches.pipe(crate::conduct::launch_mounts),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::MountWalkPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_mount_walks.pipe(crate::conduct::walk_mounts),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossWalkPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_boss_walks.pipe(crate::conduct::walk_bosses),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossDrivePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_boss_drives.pipe(crate::conduct::drive_bosses),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossYieldPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::yielding::drain_boss_yields.pipe(crate::yielding::yield_bosses),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::FoeLaunchPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_foe_launches.pipe(crate::conduct::launch_foes),
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::WearPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_wears.pipe(crate::conduct::wear_gear),
    );
    app.install_extension_submitted_request::<ambition_combat_port::SpeechBubblePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_speech_bubbles::<InBossConduct>.pipe(crate::conduct::show_speech_bubbles),
    );
    app.install_extension_submitted_request::<ambition_combat_port::CaptionPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_captions::<InBossConduct>.pipe(crate::conduct::show_captions),
    );
    app.install_extension_submitted_request::<DrawnRowPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::drain_drawn_rows::<InBossConduct>.pipe(crate::conduct::draw_rows),
    );
    // What the boss drew this tick, for its conductor's next trigger: after
    // every request of the phase, every tick.
    app.install_extension_lowering_maintenance(
        BOSS_CONDUCT,
        (
            // It conducts nothing: a yielded boss keeps its rest moving.
            crate::yielding::play_rest_of_yielded_bosses.run_if(any_with_component::<crate::BossEncounter>),
            crate::conduct::record_drawn_points,
            crate::conduct::retire_drives_without_a_conductor
                .run_if(any_with_component::<ambition_characters::control::CommandedVelocity>),
        )
            .chain(),
    );
    // The held strike reads the pose and row that the earlier adapters set.
    app.install_extension_submitted_request::<ambition_combat_port::HeldArtStrikePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::project_art_strikes,
    );
    // Before the conducted pose: the same invocation's intangibility holds for it.
    app.install_extension_submitted_request::<ambition_boss_special_port::BossIntangiblePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_boss_intangibles,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossGuardPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_boss_guards,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossHealthFloorPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_boss_health_floors,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossScalePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_boss_scales,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossStagePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_boss_stages,
    );
    app.install_extension_submitted_request::<ambition_combat_port::BurstPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_bursts,
    );
    app.install_extension_submitted_request::<ambition_combat_port::LightningPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_lightning::<InBossConduct>,
    );
    app.install_extension_submitted_request::<ambition_combat_port::LightningPort, _>(
        ACTOR_THINK,
        "ambition_boss_encounter",
        crate::conduct::lower_lightning::<InActorThink>,
    );
    // A room script (a show, a contest) speaks for its people and titles its
    // rounds as a conductor does.
    app.install_extension_submitted_request::<ambition_combat_port::SpeechBubblePort, _>(
        ACTOR_THINK,
        "ambition_boss_encounter",
        crate::conduct::drain_speech_bubbles::<InActorThink>.pipe(crate::conduct::show_speech_bubbles),
    );
    app.install_extension_submitted_request::<ambition_combat_port::CaptionPort, _>(
        ACTOR_THINK,
        "ambition_boss_encounter",
        crate::conduct::drain_captions::<InActorThink>.pipe(crate::conduct::show_captions),
    );
    app.install_extension_submitted_request::<ambition_combat_port::LightningAuraPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_lightning_auras,
    );
    app.init_resource::<ambition_vfx::vfx::AttackMarks>();
    app.install_extension_submitted_request::<ambition_combat_port::AttackMarkPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_attack_marks::<InBossConduct>,
    );
    app.install_extension_submitted_request::<ambition_combat_port::AttackMarkPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_boss_encounter",
        crate::conduct::lower_attack_marks::<InTechniqueExecution>,
    );
    app.install_extension_lowering_maintenance(BOSS_CONDUCT, crate::conduct::expire_attack_marks::<InBossConduct>);
    app.install_extension_lowering_maintenance(TECHNIQUE_EXECUTION, crate::conduct::expire_attack_marks::<InTechniqueExecution>);
    app.add_message::<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>();
    app.install_extension_submitted_request::<ambition_combat_port::CameraShakePort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        crate::conduct::lower_camera_shakes,
    );
    app.install_extension_submitted_request::<BossSummonPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        lower_boss_summons::<InBossConduct>,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossDismissSummonPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        lower_boss_dismissals::<InBossConduct>,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossPlaceSummonPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        lower_boss_placements,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossPerformPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        lower_boss_performances,
    );
    app.install_extension_submitted_request::<ambition_boss_special_port::BossSizeSummonPort, _>(
        BOSS_CONDUCT,
        "ambition_boss_encounter",
        lower_boss_summon_sizes,
    );
}

fn lower_boss_summons<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut effects: MessageWriter<ambition_characters::summon::SummonRequest>,
    bosses: Query<&BossConfig>,
) {
    for submitted in outbox.drain::<BossSummonPort>(&L::PHASE) {
        // ⛔ SUBMITTED IS NOT APPLIED. Only a boss has an encounter to put a
        // minion in.
        let Ok(boss) = bosses.get(submitted.scope) else {
            warn!(
                "extension entry {} asked for a summon for {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let summon = submitted.value;
        let Some(id) = summon.id(&boss.id) else {
            warn!(
                "extension entry {} asked for a summon with the label {:?}; refused",
                submitted.entry, summon.label
            );
            continue;
        };
        effects.write(ambition_characters::summon::SummonRequest {
            reply: None,
            owner: submitted.scope,
            spec: ambition_characters::summon::SummonSpec {
                id,
                pos: ambition_platformer2d_core::Vec2::from(summon.position),
                half_size: ambition_platformer2d_core::Vec2::from(summon.half_size),
                character_id: summon.character_id,
                encounter_id: boss.behavior.id.clone(),

                faction: match summon.side {
                    ambition_boss_special_port::SummonSide::Enemy => ambition_characters::actor::ActorFaction::Enemy,
                    ambition_boss_special_port::SummonSide::Boss => ambition_characters::actor::ActorFaction::Boss,
                    ambition_boss_special_port::SummonSide::Player => ambition_characters::actor::ActorFaction::Player,
                },
                calling: ambition_characters::summon::SummonCalling::Fight,
                ridden_by_summoner: None,
                health: summon.health,
                keeps_contact_damage: summon.keeps_contact_damage,
                holds: summon.holds,
            },
        });
    }
}

/// Send away each minion a boss dismissed: a body whose id is the one the
/// boss minted for it and that the simulation made with the boss as its
/// parent. Anything else is refused.
fn lower_boss_dismissals<L: LowersIn>(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    bosses: Query<(&BossConfig, &ambition_platformer2d_shared_tangle::sim_id::SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    minions: Query<(
        Entity,
        &ambition_combat::components::FeatureId,
        &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    let mut gone: Vec<Entity> = Vec::new();
    for submitted in outbox.drain::<ambition_boss_special_port::BossDismissSummonPort>(&L::PHASE) {
        let Ok((boss, boss_sim, boss_room)) = bosses.get(submitted.scope) else {
            warn!(
                "extension entry {} asked to dismiss a minion for {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let Some(id) = submitted.value.id(&boss.id) else {
            continue;
        };
        gone.extend(minions.iter().filter_map(|(body, feature, origin, at)| {
            let parent = crate::conduct::called_by((boss_sim, boss_room), (origin, at));
            (parent && feature.0 == id).then_some(body)
        }));
    }
    gone.sort();
    gone.dedup();
    for body in gone {
        commands.entity(body).despawn();
    }
}

/// Put each minion a boss placed where it said, stilled: a body whose id is
/// the one the boss minted for it and that the simulation made with the boss
/// as its parent (as a dismissal). The move is admitted against the room's
/// solids; one a solid refuses leaves the body where it was.
#[allow(clippy::type_complexity)]
fn lower_boss_placements(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    mut outbox: ResMut<ExtensionOutbox>,
    bosses: Query<(&BossConfig, &ambition_platformer2d_shared_tangle::sim_id::SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    mut minions: Query<(
        Entity,
        &ambition_combat::components::FeatureId,
        &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        &mut BodyKinematics,
        &mut ambition_platformer2d_core::CenteredAabb,
        Option<&mut ambition_platformer2d_core::SweepSample>,
    )>,
) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossPlaceSummonPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let Ok((boss, boss_sim, boss_room)) = bosses.get(submitted.scope) else {
            warn!(
                "extension entry {} asked to place a minion for {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let Some(id) = submitted.value.id(&boss.id) else {
            continue;
        };
        let to = ambition_platformer2d_core::Vec2::from(submitted.value.position);
        for (body, feature, origin, at, mut kin, mut aabb, mut sweep) in &mut minions {
            let parent = crate::conduct::called_by((boss_sim, boss_room), (origin, at));
            if !parent || feature.0 != id {
                continue;
            }
            let desired = BodyKinematics { pos: to, vel: ambition_platformer2d_core::Vec2::ZERO, ..*kin };
            if poses.constrain(body, &mut kin, sweep.as_deref_mut(), desired).is_ok() {
                aabb.center = kin.pos;
            }
        }
    }
}

/// A minion that plays a row of its sheet for its boss, out of the fight, and
/// the tick it began.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Performing {
    pub since: u64,
}

/// Stand each minion as tall as its boss asks. The body's box, its base
/// size and its quad stay in proportion, so nothing else keeps the ratio.
#[allow(clippy::type_complexity)]
fn lower_boss_summon_sizes(
    mut outbox: ResMut<ExtensionOutbox>,
    bosses: Query<(&BossConfig, &ambition_platformer2d_shared_tangle::sim_id::SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    mut minions: Query<(
        &ambition_combat::components::FeatureId,
        &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        &mut ambition_platformer2d_core::BodyBaseSize,
        &mut ambition_platformer2d_core::BodyKinematics,
        Option<&mut ambition_combat::components::ActorRenderSize>,
        Option<&mut ambition_combat::components::ActorSpriteOffset>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        Option<&mut ambition_combat::moveset::ActorMoveset>,
    )>,
) {
    for submitted in outbox.drain::<ambition_boss_special_port::BossSizeSummonPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let Ok((boss, boss_sim, boss_room)) = bosses.get(submitted.scope) else {
            warn!("extension entry {} sized a minion for {:?}, which is not a boss; refused", submitted.entry, submitted.scope);
            continue;
        };
        let height = submitted.value.height;
        let Some(id) = submitted.value.id(&boss.id).filter(|_| height.is_finite() && height > 1.0) else {
            continue;
        };
        for (feature, origin, at, mut base, mut kin, render, offset, frame, moveset) in &mut minions {
            let parent = crate::conduct::called_by((boss_sim, boss_room), (origin, at));
            if !parent || feature.0 != id || base.base_size.y <= 0.0 {
                continue;
            }
            let ratio = height / base.base_size.y;
            if (ratio - 1.0).abs() < 1e-3 {
                continue;
            }
            let down = frame.map_or(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR, |frame| frame.down());
            let size = kin.canonical_size * ratio;
            if let Err(fault) = ambition_platformer2d_core::resize_feet_planted(&mut kin, size, down) {
                warn!(?fault, "a minion's size is refused");
                continue;
            }
            base.base_size *= ratio;
            if let Some(mut render) = render {
                render.0 *= ratio;
            }
            if let Some(mut offset) = offset {
                offset.0 *= ratio;
            }
            // Its arms are longer too.
            if let Some(mut moveset) = moveset {
                moveset.0.scale_reach(ratio);
            }
        }
    }
}

/// The writer of a performer's row pin, and the key of the hold on it.
pub(crate) const PERFORMER: &str = "boss_performer";

/// Start, keep or end each performance a boss asked for: a body whose id is
/// the one the boss minted for it and that the simulation made with the boss
/// as its parent (as a dismissal).
#[allow(clippy::type_complexity)]
fn lower_boss_performances(
    mut commands: Commands,
    tick: Res<ambition_time::SimTick>,
    mut outbox: ResMut<ExtensionOutbox>,
    bosses: Query<(&BossConfig, &ambition_platformer2d_shared_tangle::sim_id::SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    mut minions: Query<(
        Entity,
        &ambition_combat::components::FeatureId,
        &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        &mut ambition_characters::actor::BodyHealth,
        Option<&Performing>,
        Option<&mut ambition_sprite_sheet::character::PinnedRow>,
    )>,
) {
    use ambition_characters::actor::Invulnerability;
    use ambition_combat::actor_tuning::ContactThreatWithdrawn;
    use ambition_platformer2d_core::applications::ApplicationKey;
    const TICK_S: f32 = 1.0 / 60.0;
    for submitted in outbox.drain::<ambition_boss_special_port::BossPerformPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT) {
        let Ok((boss, boss_sim, boss_room)) = bosses.get(submitted.scope) else {
            warn!(
                "extension entry {} asked for a performance for {:?}, which is not a boss; refused",
                submitted.entry, submitted.scope
            );
            continue;
        };
        let Some(id) = submitted.value.id(&boss.id) else {
            continue;
        };
        for (body, feature, origin, at, mut health, performing, pinned) in &mut minions {
            let parent = crate::conduct::called_by((boss_sim, boss_room), (origin, at));
            if !parent || feature.0 != id {
                continue;
            }
            // Derived state, before any hit of this tick reads it.
            commands.entity(body).try_insert(ambition_combat::components::HealthFloor(i32::from(submitted.value.spared)));
            match (&submitted.value.row, performing) {
                (Some(row), _) => {
                    let since = performing.map_or(tick.get(), |performing| performing.since);
                    if performing.is_none() {
                        health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
                        ambition_characters::control::claim_hold_as(&mut commands, body, ApplicationKey::native(PERFORMER));
                        commands.entity(body).try_insert(Performing { since });
                    }
                    // Derived state: a rewind does not restore it, so each tick writes it.
                    commands.entity(body).try_insert(ContactThreatWithdrawn(true));
                    let elapsed = tick.get().saturating_sub(since) as f32 * TICK_S;
                    match pinned {
                        Some(mut pinned) => pinned.pin_as(PERFORMER, &[row], elapsed, true),
                        None => {
                            let mut pin = ambition_sprite_sheet::character::PinnedRow::default();
                            pin.pin_as(PERFORMER, &[row], elapsed, true);
                            commands.entity(body).try_insert(pin);
                        }
                    }
                }
                (None, Some(_)) => {
                    health.health.invulnerable.set(Invulnerability::SCRIPTED, false);
                    ambition_characters::control::release_hold_as(&mut commands, body, ApplicationKey::native(PERFORMER));
                    if let Some(mut pinned) = pinned.filter(|pinned| pinned.written_by(PERFORMER)) {
                        pinned.clear();
                    }
                    commands.entity(body).try_remove::<Performing>().try_insert(ContactThreatWithdrawn(false));
                }
                (None, None) => {}
            }
        }
    }
}

/// One invocation for each boss and each bound key, every tick, in boss
/// query order. `pressed` says whether the boss pressed the key this tick.
/// A second press of one key in one tick replaces the move use: the last
/// press is the one that counts.
pub fn queue_boss_special_casts(
    admitted: Res<AdmittedExtensions>,
    mut messages: ReplayMessageReader<ActorActionMessage>,
    mut invocations: ResMut<ExtensionInvocations>,
    bosses: Query<(
        Entity,
        BossClusterRef,
        &ambition_characters::actor::BodyHealth,
        Option<&ActorTarget>,
        Option<&BossAttackState>,
    )>,
    bodies: Query<&BodyKinematics>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
) {
    let keys = admitted.0.bound_on(&BossSpecialCast::KEY);
    // (actor, key, move use, the use's action interval when it sustains)
    let mut presses: Vec<(Entity, &str, Option<u32>, Option<f32>)> = Vec::new();
    for msg in messages.read() {
        let ActionRequest::Special {
            spec: SpecialActionSpec::Special(key),
            ..
        } = &msg.request
        else {
            continue;
        };
        if let Some(press) = presses
            .iter_mut()
            .find(|(actor, pressed, ..)| *actor == msg.actor && *pressed == key.as_str())
        {
            press.2 = msg.move_instance;
            press.3 = msg.action_interval;
        } else {
            presses.push((msg.actor, key.as_str(), msg.move_instance, msg.action_interval));
        }
    }
    if keys.is_empty() {
        return;
    }
    for (entity, boss, health, target, attack) in &bosses {
        let boss = boss.as_boss_ref();
        let pos = boss.kin.pos;
        let offset = boss.config.behavior.projectile_origin_offset;
        let body = boss.aabb();
        let (body_center, body_half) = (body.center(), body.half_size());
        let telegraphed = attack.and_then(|a| match &a.telegraph_profile {
            Some(BossAttackProfile::Special(key)) => Some(key.as_str()),
            _ => None,
        });
        let telegraph_progress = attack.map_or(0.0, |a| {
            (a.telegraph_elapsed / (a.telegraph_elapsed + a.telegraph_remaining).max(0.001)).clamp(0.0, 1.0)
        });
        // The tracked body's centre, whoever it is; the tracked point when the
        // target is not a live body.
        let target = target.map(|t| {
            let at = t
                .entity
                .and_then(|e| bodies.get(e).ok())
                .map(|kin| kin.aabb().center())
                .unwrap_or(t.pos);
            [at.x, at.y]
        });
        // The boss's OWN live room (OW1 cut 7n), never a sole room.
        let room_size = rooms.of(entity).map(|g| [g.0.size.x, g.0.size.y]);
        for key in keys.iter() {
            let press = presses
                .iter()
                .find(|(actor, pressed, ..)| *actor == entity && *pressed == key);
            invocations.trigger_over::<BossSpecialCast>(
                &TECHNIQUE_EXECUTION,
                key.to_string(),
                entity,
                press.and_then(|p| p.2),
                // The port's IDLE: the key is neither pressed nor telegraphed.
                press.is_none() && telegraphed != Some(key),
                // A sustained cast spends its move's action interval (ACT2):
                // a held boss's rain waits, a dilated one's slows.
                press.and_then(|p| p.3),
                BossCaster {
                    pressed: press.is_some(),
                    telegraphing: telegraphed == Some(key),
                    telegraph_progress: if telegraphed == Some(key) { telegraph_progress } else { 0.0 },
                    alive: health.alive(),
                    position: [pos.x, pos.y],
                    facing: boss.kin.facing.signum(),
                    projectile_offset: [offset.x, offset.y],
                    body_center: [body_center.x, body_center.y],
                    body_half_size: [body_half.x, body_half.y],
                    target,
                    room_size,
                },
            );
        }
    }
}
