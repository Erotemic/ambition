//! Per-frame tick for breakable feature entities: respawn countdown
//! and the stand-to-break collapse trigger.

use super::BREAK_ON_STAND_SECONDS;
use super::*;
use super::returning::{Returning, ReturningPlace};
use ambition_combat::{strike_weight::StrikeWeightRules, util::player_is_standing_on};
use ambition_interaction::AcceptedBreakableDamage;
use ambition_platformer2d_shared_tangle::{
    gravity::GravityCtx,
    lifecycle::{BrokenCommitted, LiveObjects, SessionScopedEntity, SessionScopeId, SessionSpawnScope},
    sim_id::SimId,
};
use ambition_sfx::{PresentationSourceId, SfxGroup, SfxId, SfxMessage, SfxWriter, ids};
use ambition_vfx::fracture_material::{DEFAULT_DESTROYED, FractureMaterials};
use ambition_vfx::vfx::{BreakCause, BreakMotion, BreakableImpact, Fracture, FractureSource, ImpactMaterial};
use ambition_platformer2d_world::governing_rules::RulesOf;
use bevy::ecs::system::SystemParam;
#[cfg(test)]
use ambition_vfx::vfx::VfxInRoom;

/// Let the attacker recover and move clear before the forward swing.
pub(super) const RECOIL: f32 = 0.60;
const CONTACT: f32 = RECOIL + 0.24;
const RECOVERED: f32 = RECOIL + 0.48;

/// Tick ECS-owned breakable timers and stand-to-break triggers.
pub fn update_ecs_breakables(
    mut commands: Commands,
    world_time: Res<WorldTime>,
    mut place: ReturningPlace,
    mut counters: ambition_combat::damage_box::DamageBoxSpawner,
    mut banner: ResMut<GameplayBanner>,
    mut breakables: Query<
        (
            Entity,
            &FeatureId,
            &FeatureName,
            &CenteredAabb,
            Option<&SimId>,
            Option<&SessionScopedEntity>,
            &mut BreakableFeature,
            Option<&mut RespawnTimer>,
            Option<&mut StandTimer>,
            Has<ambition_held_items::SettledItem>,
        ),
        With<FeatureSimEntity>,
    >,
    mut sfx: SfxWriter,
    mut vfx: VfxWriter,
    tick: Option<Res<ambition_time::SimTick>>,
    responses: BreakResponses,
    objects: LiveObjects,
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
    let mut due = Vec::new();
    // Read once, and only when something that weight breaks is whole.
    let mut bodies: Option<Vec<(Entity, ambition_platformer2d_core::Aabb)>> = None;
    for (entity, id, name, aabb, object, session, mut feature, respawn_timer, stand_timer, settled) in &mut breakables {
        if feature.spin.is_some() && !feature.broken() {
            feature.spin.as_mut().unwrap().advance(shared_dt * freeze.scale_of(entity), settled);
        }
        if let Some(age) = feature.counter_age {
            use ambition_combat::strike::{DamageBox, HitSide, HitboxKnockback};
            let next = age + shared_dt * freeze.scale_of(entity);
            if age < CONTACT && next >= CONTACT {
                counters.spawn(entity, entity, HitSide::Environment, aabb.center, DamageBox {
                    cause: ambition_combat::HitSource::Contact,
                    move_instance: None,
                    half_extent: aabb.size() * Vec2::new(1.0, 0.5),
                    shape: None,
                    damage: feature.counter_damage,
                    knockback: HitboxKnockback::FeelScale(1.0),
                    lifetime_s: 0.10,
                    name: Some("Prop counterattack"),
                });
            }
            feature.counter_age = (next < RECOVERED).then_some(next);
        }
        if feature.struck_for > 0.0 {
            feature.struck_for = (feature.struck_for - shared_dt * freeze.scale_of(entity)).max(0.0);
        }
        // Whole, and not one that weight breaks: nothing to do.
        if !feature.broken() && !StrikeCause::Stand.applies_to(&feature) && stand_timer.as_ref().is_none_or(|timer| timer.0 == 0.0) {
            continue;
        }
        let dt = shared_dt * freeze.scale_of(entity);
        let room = rooms.of(entity);
        let mut vfx = vfx.for_room(room);
        if feature.broken() {
            if let Some(mut timer) = respawn_timer {
                timer.0 = (timer.0 - dt).max(0.0);
                if timer.0 <= 0.0 {
                    due.push((room, id.as_str().to_owned(), entity));
                }
            }
            continue;
        }

        let breaks_on_stand = StrikeCause::Stand.applies_to(&feature);
        let Some(mut stand_timer) = stand_timer else {
            continue;
        };
        let supported = breaks_on_stand && {
            let bodies = bodies.get_or_insert_with(|| place.bodies().map(|(body, kin)| (body, kin.aabb())).collect());
            let top = aabb.aabb();
            bodies.iter().any(|(body, at)| player_is_standing_on(*at, top) && rooms.of(*body) == room)
        };
        if supported {
            let was_supported = stand_timer.0;
            stand_timer.0 += dt;
            let warning_at = BREAK_ON_STAND_SECONDS * 0.45;
            if was_supported < warning_at && stand_timer.0 >= warning_at && stand_timer.0 < BREAK_ON_STAND_SECONDS {
                responses.warn(aabb.aabb(), tick.as_deref().map_or(0, |tick| tick.0), &mut sfx, &mut vfx);
            }
            if stand_timer.0 >= BREAK_ON_STAND_SECONDS {
                let damage = feature.breakable.health.current;
                let origin = StrikeOrigin {
                    bounds: aabb.aabb(),
                    object,
                    scope: SessionSpawnScope::new(session.map(|session| session.0)).in_room(room),
                    notice: room.and_then(|room| objects.reference(entity).map(|object| BrokenCommitted {
                        object, room, thing: id.as_str().to_owned(), at: aabb.center, by: None,
                    })),
                };
                if let Some(outcome) = strike(&mut commands, entity, &mut feature, damage, StrikeCause::Stand, &origin) {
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

    // In identity order: a solid that returned this tick is a wall for what
    // the next one pushes, and the room's composed walls do not have it yet.
    due.sort();
    let mut returned = Vec::new();
    for (room, _, entity) in due {
        let Ok((_, _, name, aabb, _, _, mut feature, _, _, _)) = breakables.get_mut(entity) else { continue };
        if feature.state().collision == ambition_interaction::BreakableCollision::Solid {
            let solid = Returning { entity, bounds: aabb.aabb(), room, own: feature.solid_return };
            if !place.make_way(&mut commands, &solid, rooms, &responses.gravity, &returned) {
                continue;
            }
            returned.push((room, aabb.aabb()));
        }
        feature.breakable.state = ambition_interaction::BreakableState::Intact;
        feature.breakable.health.reset();
        if let Some(prop) = feature.loose {
            let body = ae::BodyKinematics {
                pos: aabb.center,
                canonical_size: aabb.half_size * 2.0,
                ..Default::default()
            };
            commands.entity(entity).insert((prop, body, ae::SweepSample::at_rest(body, Vec2::Y)));
        }
        feature.struck_for = 0.0;
        feature.impulse = Vec2::ZERO;
        feature.spin = None;
        feature.crack_origin = None;
        feature.sever = Default::default();
        commands.entity(entity).remove::<RespawnTimer>();
        if feature.break_banner() {
            banner.show_in(room, format!("{} respawned", name.0.as_str()), 2.6);
        }
        vfx.for_room(room).write(VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::ObjectRespawn, aabb.center)));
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
                FeatureId::new("brk"),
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
    fn an_unbreakable_pan_reports_a_blow_without_spending_health() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = app();
        let mut pan = BreakableFeature::new(Breakable::new("pan", 1));
        pan.unbreakable = true;
        let id = app.world_mut().spawn(pan).id();
        app.world_mut().run_system_once(move |mut commands: Commands, mut features: Query<&mut BreakableFeature>| {
            let mut pan = features.get_mut(id).unwrap();
            let origin = StrikeOrigin {
                bounds: ae::Aabb::new(Vec2::ZERO, Vec2::splat(10.0)),
                object: None, scope: SessionSpawnScope::new(None), notice: None,
            };
            let hit = strike(&mut commands, id, &mut pan, 10, StrikeCause::Hit, &origin).unwrap();
            assert!(!hit.broke() && pan.struck_recently());
            assert_eq!(pan.state().health.current, 1);
        }).unwrap();
    }

    /// A blade shaves a sign's board and the sign stands, spending no health
    /// and meeting later blows only where it stands; the blow that leaves a
    /// stump breaks it.
    #[test]
    fn a_sign_takes_a_shave_and_stands_until_a_cut_leaves_a_stump() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = app();
        let whole = ae::Aabb::new(ae::Vec2::new(40.0, 42.0), ae::Vec2::new(40.0, 42.0));
        let sign = app.world_mut().spawn((
            FeatureSimEntity, FeatureName::new("Sign"), CenteredAabb::from_aabb(whole),
            BreakableFeature::new(Breakable::new("sign", 1)),
        )).id();
        let mut hit = |contact: ae::Vec2| {
            app.world_mut().run_system_once(move |mut commands: Commands, mut signs: Query<&mut BreakableFeature>| {
                let mut feature = signs.get_mut(sign).unwrap();
                let origin = StrikeOrigin { bounds: whole, object: None, scope: SessionSpawnScope::new(None), notice: None };
                let blow = SeverBlow {
                    contact, travel: ae::Vec2::X, ink: ambition_vfx::sever::SeverInk::signpost(0.45, 0.575, 0.476, 1.0),
                };
                let impact = sever_or_strike(&mut commands, sign, &mut feature, 1, StrikeCause::Hit, &origin, Some(blow), false)
                    .expect("the blade's blow is accepted");
                (impact.broke(), impact.sever.expect("a blade cuts a sign").stands, feature.clone())
            }).unwrap()
        };
        let (broke, stands, feature) = hit(ae::Vec2::new(46.0, 12.0));
        assert!(!broke && stands && !feature.broken());
        assert_eq!(feature.state().health.current, 1, "a shave spends no health");
        assert_eq!(feature.sever_cuts().len(), 1);
        assert!(feature.struck_bounds(whole).min.y > 11.0, "the shaved-off top meets nothing");
        let (broke, stands, feature) = hit(ae::Vec2::new(46.0, 47.0));
        assert!(broke && !stands && feature.broken(), "the cut under the board leaves a stump");
        assert_eq!(feature.sever_cuts().len(), 2, "the stump keeps every cut");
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

    #[test]
    fn admitted_rewards_keep_their_origin_when_the_source_retires() {
        use ambition_entity_catalog::PickupKind;
        use ambition_entity_catalog::placements::{BreakRewardTrigger, BreakableReward};
        use ambition_platformer2d_items::pickups::PickupFeature;
        use ambition_platformer2d_shared_tangle::{construction::SpawnOrigin, lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot, ensure_object_occurrence, object_reference,
        }};
        use bevy::ecs::message::Messages;

        let mut world = World::new();
        world.init_resource::<Messages<BrokenCommitted>>();
        let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
        let session = SessionScopeId(7);
        let parent = SimId::placement("jar");
        let bounds = CenteredAabb::from_center_size(ae::Vec2::new(30.0, 40.0), ae::Vec2::splat(20.0));
        for room in rooms {
            world.spawn((RoomInstanceRoot, room, SessionScopedEntity(session)));
            let entity = world.spawn((parent.clone(), bounds.clone(), InRoomInstance(room), SessionScopedEntity(session))).id();
            ensure_object_occurrence(&mut world, entity).unwrap();
            let mut feature = BreakableFeature::new(Breakable::new("jar", 1))
                .with_reward(BreakableReward::OnBreak {
                    pickup: PickupKind::Currency { amount: 2 },
                    trigger: BreakRewardTrigger::Hit,
                });
            let origin = StrikeOrigin {
                bounds: bounds.aabb(),
                object: Some(&parent),
                scope: SessionSpawnScope::scoped(session).in_room(Some(room)),
                notice: Some(BrokenCommitted {
                    object: object_reference(&world, entity).unwrap(), room, thing: "crate".into(), at: bounds.center, by: None,
                }),
            };
            let mut commands = world.commands();
            commands.entity(entity).despawn();
            assert!(strike(&mut commands, entity, &mut feature, 5, StrikeCause::Hit, &origin).unwrap().broke());
            assert!(strike(&mut commands, entity, &mut feature, 5, StrikeCause::Hit, &origin).is_none());
            world.flush();
            assert!(world.get_entity(entity).is_err());
        }
        let mut drops = world.query::<(&InRoomInstance, &SessionScopedEntity, &CenteredAabb, &SpawnOrigin, &PickupFeature)>();
        let mut found = Vec::new();
        for (room, owner, position, spawn, pickup) in drops.iter(&world) {
            assert_eq!(owner.0, session);
            assert_eq!(position.center, bounds.center);
            assert_eq!(*spawn, SpawnOrigin::Dynamic { parent: parent.clone(), sequence: 0 });
            assert_eq!(*pickup.kind(), PickupKind::Currency { amount: 2 });
            found.push(room.0);
        }
        found.sort();
        assert_eq!(found, rooms);
        let breaks: Vec<_> = world.resource::<Messages<BrokenCommitted>>()
            .iter_current_update_messages().collect();
        assert_eq!(breaks.iter().map(|event| event.room).collect::<Vec<_>>(), rooms);
        assert_ne!(breaks[0].object, breaks[1].object);
    }

    #[test]
    fn a_reward_preparation_refusal_leaves_health_and_ordinal_intact() {
        use ambition_entity_catalog::placements::{BreakRewardTrigger, BreakableReward};
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let mut feature = BreakableFeature::new(Breakable::new("jar", 1))
            .with_reward(BreakableReward::OnBreak {
                pickup: ambition_entity_catalog::PickupKind::Custom("invalid".into()),
                trigger: BreakRewardTrigger::Hit,
            });
        let origin = StrikeOrigin {
            bounds: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(20.0)),
            object: None,
            scope: SessionSpawnScope::UNSCOPED,
            notice: None,
        };
        assert!(strike(&mut world.commands(), entity, &mut feature, 1, StrikeCause::Hit, &origin).is_none());
        assert_eq!(feature.state().health.current, 1);
        assert!(!feature.broken());
        assert_eq!(feature.accepted_impacts, 0);
    }

    #[test]
    fn a_timed_return_keeps_uncollected_drops_distinct() {
        use ambition_entity_catalog::PickupKind;
        use ambition_entity_catalog::placements::{BreakRewardTrigger, BreakableReward, HazardRespawn};
        use ambition_platformer2d_items::pickups::PickupFeature;
        use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;

        let mut app = app();
        let block = stand_breakable(&mut app, ae::Vec2::new(100.0, 100.0), THRESHOLD);
        player_at(&mut app, ae::Vec2::new(100.0, 65.0));
        let mut feature = app.world_mut().get_mut::<BreakableFeature>(block).unwrap();
        feature.breakable.respawn = HazardRespawn::AfterSeconds(0.08);
        feature.reward = BreakableReward::OnBreak {
            pickup: PickupKind::Currency { amount: 2 },
            trigger: BreakRewardTrigger::Stand,
        };
        app.update();
        assert!(app.world().get::<BreakableFeature>(block).unwrap().broken());
        app.update();
        assert!(!app.world().get::<BreakableFeature>(block).unwrap().broken());
        app.world_mut().get_mut::<StandTimer>(block).unwrap().0 = THRESHOLD;
        app.update();

        let world = app.world_mut();
        let mut drops = world.query::<(&SpawnOrigin, &PickupFeature)>();
        let mut sequences = Vec::new();
        for (origin, pickup) in drops.iter(world) {
            let SpawnOrigin::Dynamic { parent, sequence } = origin else {
                panic!("the reward requires a parent");
            };
            assert_eq!(*parent, SimId::placement("brk"));
            assert_eq!(*pickup.kind(), PickupKind::Currency { amount: 2 });
            sequences.push(*sequence);
        }
        sequences.sort();
        assert_eq!(sequences, [0, 1]);
    }
}

fn commit_destruction(
    commands: &mut Commands,
    entity: Entity,
    breakable: &ambition_interaction::Breakable,
    notice: Option<BrokenCommitted>,
) {
    if let ambition_entity_catalog::placements::HazardRespawn::AfterSeconds(seconds) =
        breakable.respawn
    {
        commands.entity(entity).try_insert(RespawnTimer(seconds));
    }
    if let Some(notice) = notice {
        commands.queue(move |world: &mut World| {
            if let Some(mut messages) = world.get_resource_mut::<bevy::ecs::message::Messages<BrokenCommitted>>() {
                messages.write(notice);
            }
        });
    }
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
    pub launch: Option<Vec2>,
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
    fn warn(
        &self, bounds: ambition_platformer2d_core::Aabb, tick: u64, sfx: &mut SfxWriter,
        vfx: &mut ambition_vfx::vfx::VfxForRoom<'_, '_>,
    ) {
        use ambition_platformer2d_core::AabbExt;
        let point = bounds.center();
        let mut dust = Fracture::synthetic(None, bounds, BreakMotion::Collapse, tick, tick)
            .with_style(ambition_entity_catalog::placements::FractureStyle::ParticlesOnly);
        dust.down = self.gravity.dir_at(vfx.room(), point);
        dust.material.dust_count = 4;
        dust.material.chip_count = 0;
        dust.material.drive = 0.40;
        vfx.write(VfxMessage::Fracture(dust));
        sfx.in_space(vfx.sfx_space()).write(SfxMessage::Play {
            id: SfxId::from_static("world.stone.strain"), emitter: point.into(),
        });
    }

    /// Whether a blade's blow on `feature` cuts it in stages: a source whose
    /// fracture style is `Sever` (a sign), not a tuft of separate parts.
    pub fn severs(
        &self, feature: &BreakableFeature, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> bool {
        use ambition_entity_catalog::placements::FractureStyle;
        let style = feature.fracture_style
            .or_else(|| self.materials.in_live_room(room)?.style_for_look(feature.look()));
        style == Some(FractureStyle::Sever)
    }

    /// Where a severable source's picture has ink: its authored post and the
    /// board above it, or its whole box when it names no post.
    pub fn sever_ink(
        &self, feature: &BreakableFeature, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> ambition_vfx::sever::SeverInk {
        self.materials.in_live_room(room)
            .and_then(|materials| materials.pattern_for_look(feature.look())?.post())
            .map(|post| ambition_vfx::sever::SeverInk::signpost(post.left, post.right, post.top, post.foot))
            .unwrap_or_default()
    }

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
        let launch = effect.strike.as_ref().and_then(|strike| strike.launch);
        let blow = ambition_combat::util::impact_blow(ImpactMaterial::Solid, damage, weight, launch);
        let feature_id = &feature.state().id;
        let object = effect.object.cloned().unwrap_or_else(|| SimId::placement(feature_id));
        let pattern_seed = ambition_vfx::fracture_pattern::source_seed(&object, feature.look());
        let launch_seed = sim_random(
            pattern_seed,
            vfx.room().map_or(0, |room| u64::from(room.ordinal())),
            effect.tick,
            accepted.ordinal,
        );
        let material = profiles
            .and_then(|catalog| catalog.resolve(feature.material.as_ref(), feature.look()))
            .unwrap_or_default();
        let style = feature.fracture_style
            .or_else(|| profiles?.style_for_look(feature.look()))
            .unwrap_or_default();
        use ambition_entity_catalog::placements::FractureStyle;
        let style = match (style, effect.motion) {
            (FractureStyle::Sever | FractureStyle::SeverParts, BreakMotion::Cut { .. }) => style,
            (FractureStyle::Sever, _) => FractureStyle::Automatic,
            (FractureStyle::SeverParts, _) => FractureStyle::ParticlesOnly,
            _ => style,
        };
        let severing = matches!(style, FractureStyle::Sever | FractureStyle::SeverParts);
        let motion = match (severing, effect.motion) {
            (false, BreakMotion::Cut { contact, inward }) => BreakMotion::Strike { contact, inward },
            _ => effect.motion,
        };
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
                sever: accepted.sever,
                standing: accepted.sever.map_or(feature.sever_cuts(), |stage| stage.before),
            }),
            look: feature.look().map(str::to_owned),
            bounds: effect.bounds,
            motion,
            down: self.gravity.dir_at(vfx.room(), effect.bounds.center()),
            depth_lane: 0,
            material: material.tuning,
            landing: material.landing,
            style,
            pattern_seed,
            launch_seed,
            tick: effect.tick,
        };
        let mut sfx = sfx.in_space(vfx.sfx_space());
        if accepted.broke() {
            sfx.with_group(SfxGroup {
                id: SfxId::from_static("breakable-destruction"),
                priority: u8::from(blow.heavy),
            }).write(SfxMessage::Play {
                id: (if severing { material.cut } else { None })
                    .or(material.destroyed).unwrap_or(DEFAULT_DESTROYED),
                emitter: fracture.dust_origin().into(),
            });
        } else if let Some(strike) = effect.strike {
            let response = if blow.heavy { material.heavy.or(material.light) } else { material.light };
            let selected = match strike.cue {
                None | Some(ids::PLAYER_ROBOT_SLASH_IMPACT) if response.is_some() => {
                    response.map(|sound| (sound, None))
                }
                Some(cue) => Some((
                    ambition_combat::util::resolve_strike_sound(cue, blow.material, damage, weight),
                    strike.attacker_source,
                )),
                None => None,
            };
            if let Some((id, source)) = selected {
                sfx.write_for_body(source, SfxMessage::Play { id, emitter: fracture.dust_origin().into() });
            }
        }
        vfx.write(VfxMessage::Fracture(fracture));
    }
}

/// An impact that changed the breakable's health, or cut a severable source.
pub struct AcceptedImpact {
    damage: AcceptedBreakableDamage,
    cause: BreakCause,
    ordinal: u64,
    sever: Option<ambition_vfx::sever::SeverStage>,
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
    notice: Option<BrokenCommitted>,
) -> AcceptedImpact {
    let ordinal = feature.accepted_impacts;
    feature.accepted_impacts += 1;
    feature.struck_for = ambition_characters::actor::body::RECENT_STRIKE_SECS;
    if damage.broke() {
        feature.counter_age = None;
        if feature.loose.is_some() {
            commands.entity(entity).remove::<(
                ambition_held_items::LooseProp, ambition_held_items::SettledItem,
                ae::BodyKinematics, ae::SweepSample,
            )>();
        }
        commit_destruction(commands, entity, &feature.breakable, notice);
    } else if feature.counter_damage > 0 && feature.counter_age.is_none() && matches!(cause, BreakCause::Hit | BreakCause::Pogo) {
        feature.counter_age = Some(0.0);
    }
    AcceptedImpact { damage, cause, ordinal, sever: None }
}

/// Bounds and ownership of the struck feature when the hit was admitted.
pub struct StrikeOrigin<'a> {
    pub bounds: ae::Aabb,
    pub object: Option<&'a SimId>,
    pub scope: SessionSpawnScope,
    pub notice: Option<BrokenCommitted>,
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
    origin: &StrikeOrigin<'_>,
) -> Option<AcceptedImpact> {
    sever_or_strike(commands, entity, feature, damage, cause, origin, None, false)
}

/// A blade's cut through a severable source: where it met the source and
/// which way the blade was travelling.
#[derive(Clone, Debug)]
pub struct SeverBlow {
    pub contact: Vec2,
    pub travel: Vec2,
    /// Where the source's picture has ink, which weighs what stands.
    pub ink: ambition_vfx::sever::SeverInk,
}

/// [`strike`], where a blade's blow on a severable source cuts it instead.
///
/// The cut runs along the blade's travel (`ambition_vfx::sever::next_stage`).
/// While a large part still stands, the source takes the cut and stands: no
/// health is spent and no reward is paid, and later blows meet only what
/// stands. The cut that would leave a stump breaks it, whatever its damage.
pub fn sever_or_strike(
    commands: &mut Commands,
    entity: Entity,
    feature: &mut BreakableFeature,
    damage: i32,
    cause: StrikeCause,
    origin: &StrikeOrigin<'_>,
    blow: Option<SeverBlow>,
    suspended: bool,
) -> Option<AcceptedImpact> {
    if !cause.applies_to(feature) {
        return None;
    }
    if feature.broken() || damage <= 0 || feature.accepted_impacts == u64::MAX {
        return None;
    }
    let cause = match cause {
        StrikeCause::Hit => BreakCause::Hit,
        StrikeCause::Pogo => BreakCause::Pogo,
        StrikeCause::Stand => BreakCause::Stand,
    };
    let protected = suspended || feature.unbreakable;
    let stage = blow.filter(|_| !protected).map(|blow| {
        use ae::AabbExt;
        let whole = origin.bounds;
        let root = Vec2::new(whole.center().x, whole.max.y);
        let mut stage = ambition_vfx::sever::next_stage(feature.sever, whole, &blow.ink, root, blow.contact, blow.travel);
        // A loose object has no fixed root. Both parts fall after the cut.
        if feature.loose.is_some() {
            stage.stands = false;
        }
        stage
    });
    if protected || stage.is_some_and(|stage| stage.stands) {
        if let Some(stage) = stage {
            feature.sever = stage.after();
        }
        let hp = feature.breakable.health;
        let damage = AcceptedBreakableDamage { old_hp: hp.current, new_hp: hp.current, max_hp: hp.max };
        let mut impact = commit_impact(commands, entity, feature, damage, cause, None);
        impact.sever = stage;
        return Some(impact);
    }
    // The last cut breaks the source, whatever the blow's damage.
    let damage = if stage.is_some() { damage.max(feature.breakable.health.current) } else { damage };
    let reward = &feature.reward;
    let (damage, reward) = feature.breakable.apply_damage_with(damage, |before, damage| {
        match super::reward::prepare(origin, &before.id, reward, damage, cause) {
            Ok(prepared) => Some(prepared),
            Err(reason) => {
                warn!("Could not prepare reward for {:?}. {reason}", before.id);
                None
            }
        }
    })?;
    let notice = damage.broke().then(|| origin.notice.clone()).flatten();
    if let Some(stage) = stage {
        feature.sever = stage.after();
    }
    let mut impact = commit_impact(commands, entity, feature, damage, cause, notice);
    impact.sever = stage;
    if let Some(reward) = reward {
        reward.queue(commands, impact.ordinal);
    }
    Some(impact)
}

pub(super) struct PreparedConsumption {
    next: ambition_interaction::Breakable,
    damage: AcceptedBreakableDamage,
}

pub(super) fn prepare_consumption(feature: &BreakableFeature)
    -> Result<PreparedConsumption, &'static str> {
    if feature.broken() { return Err("object_already_consumed"); }
    if feature.accepted_impacts == u64::MAX { return Err("object_impact_limit"); }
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
    notice: Option<BrokenCommitted>,
) -> AcceptedImpact {
    feature.breakable = prepared.next;
    commit_impact(commands, entity, feature, prepared.damage, BreakCause::Consumption, notice)
}
