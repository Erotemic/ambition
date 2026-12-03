//! Per-frame tick for breakable feature entities: respawn countdown
//! and the stand-to-break collapse trigger.

use super::BREAK_ON_STAND_SECONDS;
use super::*;
use ambition_combat::{strike_weight::StrikeWeightRules, util::player_is_standing_on};
use ambition_interaction::AcceptedBreakableDamage;
use ambition_platformer2d_shared_tangle::{
    gravity::GravityCtx,
    lifecycle::{SessionScopedEntity, SessionScopeId},
    sim_id::SimId,
};
use ambition_sfx::{PresentationSourceId, SfxId, SfxMessage, SfxWriter, ids};
use ambition_vfx::fracture_material::{DEFAULT_DESTROYED, FractureMaterials};
use ambition_vfx::vfx::{BreakCause, BreakMotion, BreakableImpact, Fracture, FractureSource, ImpactMaterial};
use ambition_platformer2d_world::governing_rules::RulesOf;
use bevy::ecs::system::SystemParam;
#[cfg(test)]
use ambition_vfx::vfx::VfxInRoom;

/// Tick ECS-owned breakable timers and stand-to-break triggers.
pub fn update_ecs_breakables(
    mut commands: Commands,
    world_time: Res<WorldTime>,
    bodies: Query<
        (
            Entity,
            &ambition_platformer2d_core::BodyKinematics,
        ),
    >,
    mut banner: ResMut<GameplayBanner>,
    mut breakables: Query<
        (
            Entity,
            &FeatureName,
            &CenteredAabb,
            Option<&SimId>,
            Option<&SessionScopedEntity>,
            &mut BreakableFeature,
            Option<&mut RespawnTimer>,
            Option<&mut StandTimer>,
        ),
        With<FeatureSimEntity>,
    >,
    mut sfx: SfxWriter,
    mut vfx: VfxWriter,
    tick: Option<Res<ambition_time::SimTick>>,
    responses: BreakResponses,
    // A body stands only on a breakable of its own live room: two live
    // rooms can hold one at the same position. The effects of a breakable are
    // drawn in its own live room.
    // At each breakable's room's pace (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    // Sim clock: breakable respawn / stand-to-break should freeze in
    // bullet-time alongside the player and enemies (ADR 0010).
    let rooms = freeze.live();
    let shared_dt = world_time.sim_dt();
    for (entity, name, aabb, object, session, mut feature, respawn_timer, stand_timer) in &mut breakables {
        let dt = shared_dt * freeze.scale_of(entity);
        let room = rooms.of(entity);
        let mut vfx = vfx.for_room(room);
        if feature.broken() {
            if let Some(mut timer) = respawn_timer {
                timer.0 = (timer.0 - dt).max(0.0);
                if timer.0 <= 0.0 {
                    feature.breakable.state = ambition_interaction::BreakableState::Intact;
                    feature.breakable.health.reset();
                    commands.entity(entity).remove::<RespawnTimer>();
                    if feature.break_banner() {
                        banner.show_in(room, format!("{} respawned", name.0.as_str()), 2.6);
                    }
                    vfx.write(VfxMessage::Burst {
                        pos: aabb.center,
                        count: 16,
                        speed: 230.0,
                        color: [0.84, 0.95, 1.0, 0.82],
                        kind: ParticleKind::Spark,
                    });
                }
            }
            continue;
        }

        let breaks_on_stand = StrikeCause::Stand.applies_to(&feature);
        let Some(mut stand_timer) = stand_timer else {
            continue;
        };
        let supported = breaks_on_stand && bodies.iter().any(|(body, kin)| {
            rooms.of(body) == room && player_is_standing_on(kin.aabb(), aabb.aabb())
        });
        if supported {
            stand_timer.0 += dt;
            if stand_timer.0 >= BREAK_ON_STAND_SECONDS {
                let damage = feature.breakable.health.current;
                if let Some(outcome) = strike(&mut commands, entity, &mut feature, damage, StrikeCause::Stand) {
                    let effect = BreakEffect {
                        bounds: aabb.aabb(),
                        motion: BreakMotion::Collapse,
                        tick: tick.as_deref().map_or(0, |tick| tick.0),
                        object,
                        session: session.map(|session| session.0),
                        strike: None,
                    };
                    responses.emit(effect, &feature, outcome, &mut sfx, &mut vfx);
                    stand_timer.0 = 0.0;
                    if feature.break_banner() {
                        banner.show_in(room, format!("{} collapsed under weight", name.0.as_str()), 2.6);
                    }
                }
            }
        } else {
            stand_timer.0 = (stand_timer.0 - dt * 2.0).max(0.0);
        }
    }
}

#[cfg(test)]
mod breakable_tests {
    //! Stand-to-break collapse as a minimal-App harness: a player standing on a Solid/OnStand
    //! breakable accumulates its StandTimer and, once past BREAK_ON_STAND_SECONDS, collapses
    //! it; standing elsewhere does not.
    use super::*;
    use ambition_interaction::{Breakable, BreakableCollision, BreakableTrigger};
    use ambition_platformer2d_core::BodyBaseSize;
    use ambition_platformer2d_core::BodyKinematics;
    use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
    use ambition_time::WorldTime;
    use bevy::prelude::{App, Entity, Update};

    const THRESHOLD: f32 = BREAK_ON_STAND_SECONDS;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(GameplayBanner::default());
        app.insert_resource(WorldTime::new(0.1, 0.1));
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_systems(Update, update_ecs_breakables);
        app
    }

    fn stand_breakable(app: &mut App, center: ae::Vec2, stand: f32) -> Entity {
        let mut b = Breakable::new("brk", 1);
        b.collision = BreakableCollision::Solid;
        b.trigger = BreakableTrigger::OnStand;
        app.world_mut()
            .spawn((
                FeatureSimEntity,
                FeatureName::new("Crate"),
                CenteredAabb::from_center_size(center, ae::Vec2::new(24.0, 24.0)),
                BreakableFeature::new(b),
                StandTimer(stand),
            ))
            .id()
    }

    fn player_at(app: &mut App, pos: ae::Vec2) -> Entity {
        app.world_mut()
            .spawn((
                PlayerEntity,
                BodyKinematics {
                    pos,
                    canonical_size: ae::Vec2::new(28.0, 46.0),
                    facing: 1.0,
                    ..Default::default()
                },
                BodyBaseSize {
                    base_size: ae::Vec2::new(28.0, 46.0),
                },
            ))
            .id()
    }

    #[test]
    fn standing_past_the_threshold_collapses_the_breakable() {
        let mut app = app();
        let center = ae::Vec2::new(64.0, 100.0); // top edge = 88
        let brk = stand_breakable(&mut app, center, THRESHOLD - 0.05);
        player_at(&mut app, ae::Vec2::new(64.0, 65.0)); // player bottom = 88 -> standing
        app.update();
        assert!(
            app.world().get::<BreakableFeature>(brk).unwrap().broken(),
            "standing past BREAK_ON_STAND_SECONDS collapses the platform"
        );
    }

    #[test]
    fn an_autonomous_body_loads_the_same_breakable_support() {
        let mut app = app();
        let block = stand_breakable(&mut app, ae::Vec2::new(100.0, 100.0), THRESHOLD);
        let body = player_at(&mut app, ae::Vec2::new(100.0, 65.0));
        app.world_mut().entity_mut(body).remove::<PlayerEntity>();
        app.update();
        assert!(app.world().get::<BreakableFeature>(block).unwrap().broken());
    }

    #[test]
    fn not_standing_does_not_collapse() {
        let mut app = app();
        let brk = stand_breakable(&mut app, ae::Vec2::new(64.0, 100.0), THRESHOLD - 0.05);
        player_at(&mut app, ae::Vec2::new(2000.0, 2000.0)); // far away
        app.update();
        assert!(
            !app.world().get::<BreakableFeature>(brk).unwrap().broken(),
            "no player standing -> the stand timer decays, no collapse"
        );
    }

    /// A player collapses only a breakable of its own live room. Two live
    /// rooms each hold a stand-to-break block at one position, and one player
    /// stands there, in the second room. Only the block of the second room
    /// collapses, and its effects and its debris name that room. Two live
    /// rooms share one coordinate space, so the position alone does not say which block the
    /// player stands on.
    #[test]
    fn a_player_collapses_only_the_breakable_of_its_own_live_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
        };
        let mut app = app();
        let rooms = [
            LiveRoomInstance::ACTIVATION,
            LiveRoomInstance::ACTIVATION.next(),
        ];
        let center = ae::Vec2::new(64.0, 100.0);
        let blocks = rooms.map(|room| {
            app.world_mut().spawn((RoomInstanceRoot, room));
            let block = stand_breakable(&mut app, center, THRESHOLD - 0.05);
            app.world_mut()
                .entity_mut(block)
                .insert(InRoomInstance(room));
            block
        });
        let player = player_at(&mut app, ae::Vec2::new(64.0, 65.0));
        app.world_mut()
            .entity_mut(player)
            .insert(InRoomInstance(rooms[1]));
        app.update();
        let broken =
            blocks.map(|block| app.world().get::<BreakableFeature>(block).unwrap().broken());
        let effects: Vec<_> = app.world()
            .resource::<bevy::ecs::message::Messages<VfxInRoom>>()
            .iter_current_update_messages()
            .filter_map(|row| match &row.vfx {
                VfxMessage::Fracture(fracture) => Some((row.room, fracture.dust_origin(), fracture.direction())),
                _ => None,
            })
            .collect();
        assert_eq!(broken, [false, true]);
        assert_eq!(effects, [(Some(rooms[1]), center, ae::Vec2::Y)]);
    }
}

/// Schedule a broken breakable for respawn if its policy allows.
///
/// Called from both `apply_feature_hit_events` (typed damage path) and
/// `update_ecs_breakables` (stand-to-break path), so it lives here as a
/// `pub(super)` helper rather than duplicating the policy check.
fn begin_ecs_breakable_respawn(
    commands: &mut Commands,
    entity: Entity,
    breakable: &ambition_interaction::Breakable,
) {
    if let ambition_entity_catalog::placements::HazardRespawn::AfterSeconds(seconds) =
        breakable.respawn
    {
        commands.entity(entity).insert(RespawnTimer(seconds));
    }
    // Every road that breaks one comes here: the break is a fact a script can
    // subscribe to (`object_broken`), named while the object is still there.
    commands.queue(move |world: &mut World| {
        use ambition_platformer2d_shared_tangle::lifecycle::{BrokenCommitted, InRoomInstance, object_reference};
        let (Some(object), Some(room)) = (object_reference(world, entity), world.get::<InRoomInstance>(entity).map(|room| room.0)) else {
            return;
        };
        if world.contains_resource::<bevy::ecs::message::Messages<BrokenCommitted>>() {
            world.write_message(BrokenCommitted { object, room });
        }
    });
}

/// Source facts captured at the accepted impact.
pub struct BreakEffect<'a> {
    pub bounds: ae::Aabb,
    pub motion: BreakMotion,
    pub tick: u64,
    pub object: Option<&'a SimId>,
    pub session: Option<SessionScopeId>,
    pub strike: Option<BreakStrike<'a>>,
}

pub struct BreakStrike<'a> {
    pub damage: i32,
    pub weight: Option<StrikeWeightRules>,
    pub cue: Option<SfxId>,
    pub attacker_source: Option<&'a PresentationSourceId>,
}

#[derive(SystemParam)]
pub struct BreakResponses<'w, 's> {
    gravity: GravityCtx<'w, 's>,
    materials: RulesOf<'w, 's, FractureMaterials>,
}

impl BreakResponses<'_, '_> {
    pub fn emit(
        &self,
        effect: BreakEffect<'_>,
        feature: &BreakableFeature,
        accepted: AcceptedImpact,
        sfx: &mut SfxWriter,
        vfx: &mut ambition_vfx::vfx::VfxForRoom<'_, '_>,
    ) {
        use ambition_platformer2d_core::AabbExt;
        use ambition_platformer2d_core::sim_random::sim_random;
        let profiles = self.materials.in_live_room(vfx.room());
        let damage = effect.strike.as_ref().map_or(accepted.damage.amount(), |strike| strike.damage);
        let weight = effect.strike.as_ref().and_then(|strike| strike.weight);
        let blow = ambition_combat::util::impact_blow(ImpactMaterial::Solid, damage, weight, None);
        let feature_id = &feature.state().id;
        let object = effect.object.cloned().unwrap_or_else(|| SimId::placement(feature_id));
        let pattern_seed = ambition_vfx::fracture_pattern::source_seed(&object, feature.look());
        let launch_seed = sim_random(
            pattern_seed,
            vfx.room().map_or(0, |room| u64::from(room.ordinal())),
            effect.tick,
            accepted.ordinal,
        );
        let sound_seed = sim_random(pattern_seed, 1, effect.tick, accepted.ordinal);
        let material = profiles
            .and_then(|catalog| catalog.resolve(feature.material.as_ref(), feature.look(), sound_seed))
            .unwrap_or_default();
        let fracture = Fracture {
            source: FractureSource::Breakable(BreakableImpact {
                feature: feature_id.clone(),
                appearance: feature.appearance().cloned(),
                progress: feature.fracture_progress(),
                object,
                session: effect.session,
                ordinal: accepted.ordinal,
                cause: accepted.cause,
                old_hp: accepted.damage.old_hp,
                new_hp: accepted.damage.new_hp,
                max_hp: accepted.damage.max_hp,
                blow,
            }),
            look: feature.look().map(str::to_owned),
            bounds: effect.bounds,
            motion: effect.motion,
            down: self.gravity.dir_at(vfx.room(), effect.bounds.center()),
            depth_lane: 0,
            material: material.tuning,
            style: feature.fracture_style
                .or_else(|| profiles?.style_for_look(feature.look()))
                .unwrap_or_default(),
            pattern_seed,
            launch_seed,
            tick: effect.tick,
        };
        let mut sfx = sfx.in_space(vfx.sfx_space());
        if accepted.broke() {
            sfx.write(SfxMessage::Play {
                id: material.destroyed.unwrap_or(DEFAULT_DESTROYED),
                emitter: fracture.dust_origin().into(),
            });
        } else if let Some(strike) = effect.strike {
            if let Some(cue) = strike.cue {
                let response = if blow.heavy { material.heavy.or(material.light) } else { material.light };
                let (sound, source) = match response {
                    Some(sound) if cue == ids::PLAYER_ROBOT_SLASH_IMPACT => (sound, None),
                    _ => (
                        ambition_combat::util::resolve_strike_sound(cue, blow.material, damage, weight),
                        strike.attacker_source,
                    ),
                };
                sfx.write_for_body(source, SfxMessage::Play {
                    id: sound,
                    emitter: fracture.dust_origin().into(),
                });
            }
        }
        vfx.write(VfxMessage::Fracture(fracture));
    }
}

/// An impact that changed the breakable's health.
pub struct AcceptedImpact {
    damage: AcceptedBreakableDamage,
    cause: BreakCause,
    ordinal: u64,
}

impl AcceptedImpact {
    pub fn broke(&self) -> bool {
        self.damage.broke()
    }
}

fn commit_impact(
    commands: &mut Commands,
    entity: Entity,
    feature: &mut BreakableFeature,
    damage: AcceptedBreakableDamage,
    cause: BreakCause,
) -> AcceptedImpact {
    let ordinal = feature.accepted_impacts;
    feature.accepted_impacts += 1;
    if damage.broke() {
        begin_ecs_breakable_respawn(commands, entity, &feature.breakable);
    }
    super::reward::queue_reward(commands, entity, &feature.reward, damage, cause, ordinal);
    AcceptedImpact { damage, cause, ordinal }
}

#[derive(Clone, Copy, Debug)]
pub enum StrikeCause {
    Hit,
    Pogo,
    Stand,
}

impl StrikeCause {
    pub fn applies_to(self, feature: &BreakableFeature) -> bool {
        let state = feature.state();
        match self {
            Self::Hit => state.trigger.allows_hit() && !state.pogo_refresh,
            Self::Pogo => state.pogo_refresh,
            Self::Stand => state.trigger.allows_stand() && state.collision.blocks_movement(),
        }
    }
}

/// Apply eligible damage and start the authored return timer on destruction.
pub fn strike(
    commands: &mut Commands,
    entity: Entity,
    feature: &mut BreakableFeature,
    damage: i32,
    cause: StrikeCause,
) -> Option<AcceptedImpact> {
    if !cause.applies_to(feature) {
        return None;
    }
    let damage = feature.breakable.apply_damage(damage)?;
    let cause = match cause {
        StrikeCause::Hit => BreakCause::Hit,
        StrikeCause::Pogo => BreakCause::Pogo,
        StrikeCause::Stand => BreakCause::Stand,
    };
    Some(commit_impact(commands, entity, feature, damage, cause))
}

pub(super) struct PreparedConsumption {
    next: ambition_interaction::Breakable,
    damage: AcceptedBreakableDamage,
}

pub(super) fn prepare_consumption(feature: &BreakableFeature)
    -> Result<PreparedConsumption, &'static str> {
    if feature.broken() { return Err("object_already_consumed"); }
    if matches!(feature.reward, ambition_entity_catalog::placements::BreakableReward::ByDamage { .. }) {
        return Err("object_resource_deposit");
    }
    let mut next = feature.breakable.clone();
    let damage = next.apply_damage(next.health.current).ok_or("object_protected")?;
    Ok(PreparedConsumption { next, damage })
}

pub(super) fn commit_consumption(
    commands: &mut Commands,
    entity: Entity,
    feature: &mut BreakableFeature,
    prepared: PreparedConsumption,
) -> AcceptedImpact {
    feature.breakable = prepared.next;
    commit_impact(commands, entity, feature, prepared.damage, BreakCause::Consumption)
}
