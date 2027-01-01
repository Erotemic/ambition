//! This tick's hits on breakables: which breakable each hit reaches, the
//! repeat-hit rule of the swing that made it, and the strike.
//!
//! The bodies' drain (`apply_feature_hit_events` in the actor kernel) reads
//! the same [`HitEvent`]s and applies them to bodies. This system runs after
//! it, in [`ObjectHitSlot`]. A hit names a body (`HitTarget::Body`) or a
//! world object, never both, so the two drains never apply one hit twice.

use ambition_combat::components::{ActorDisposition, CenteredAabb, FeatureId, FeatureName};
use ambition_combat::events::{GameplayBanner, HitEvent, HitSource, HitTarget};
use ambition_combat::moveset::MovePlayback;
use ambition_combat::util::approximately_same_aabb;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_shared_tangle::lifecycle::{
    BrokenCommitted, FeatureSimEntity, LiveObjects, LiveRooms, SessionScopedEntity, SessionSpawnScope,
};
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
use ambition_platformer2d_shared_tangle::schedule::ObjectHitSlot;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sfx::SfxWriter;
use ambition_vfx::vfx::{BreakMotion, VfxWriter};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::{
    AcceptedImpact, BreakEffect, BreakResponses, BreakStrike, BreakableFeature, SeverBlow, StrikeCause, StrikeOrigin,
};

/// Whether an event's ignore list names `prefix:id`.
fn target_is_ignored(ignored_targets: &[String], prefix: &str, id: &str) -> bool {
    ignored_targets.iter().any(|ignored| {
        ignored
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix(':'))
            == Some(id)
    })
}

/// What a strike writes beyond the breakable: its banner, its sound and
/// pieces, its commands and the object it names.
#[derive(SystemParam)]
pub struct BreakableHitWriters<'w, 's> {
    commands: Commands<'w, 's>,
    feel: Option<Res<'w, ambition_combat::feel::FeelTuning>>,
    hold: Option<ResMut<'w, ambition_combat::impact_hitstop::ImpactHitstop>>,
    holds: ambition_platformer2d_shared_tangle::lifecycle::RoomHolds<'w, 's>,
    finish: ambition_platformer2d_world::governing_rules::RulesOf<'w, 's, ambition_combat::KillBeat>,
    connects: Option<MessageWriter<'w, ambition_combat::hitbox::ResolvedBodyHit>>,
    loose: Query<'w, 's, (&'static mut ambition_held_items::LooseProp, Has<ambition_held_items::SettledItem>)>,
    gravity: ambition_platformer2d_shared_tangle::gravity::GravityCtx<'w, 's>,
    banner: ResMut<'w, GameplayBanner>,
    sfx: SfxWriter<'w>,
    vfx: VfxWriter<'w>,
    tick: Option<Res<'w, ambition_time::SimTick>>,
    objects: LiveObjects<'w, 's>,
    responses: BreakResponses<'w, 's>,
    /// Whose cues each attacker emits (A13).
    body_sources: Query<'w, 's, &'static ambition_sfx::BodyPresentationSource>,
}

impl BreakableHitWriters<'_, '_> {
    fn emit_impact(
        &mut self,
        origin: &StrikeOrigin<'_>,
        feature: &BreakableFeature,
        outcome: AcceptedImpact,
        motion: BreakMotion,
        event: &HitEvent,
        weight: Option<ambition_combat::strike_weight::StrikeWeightRules>,
    ) {
        let attacker_source = event
            .attacker
            .and_then(|attacker| self.body_sources.get(attacker).ok())
            .map(|source| source.id().clone());
        let effect = BreakEffect {
            bounds: origin.bounds,
            motion,
            tick: self.tick.as_deref().map_or(0, |tick| tick.0),
            object: origin.object,
            session: origin.scope.id(),
            strike: Some(BreakStrike {
                damage: event.damage,
                launch: event.scenery_launch(origin.bounds),
                weight,
                cue: event.strike_sfx,
                attacker_source: attacker_source.as_ref(),
            }),
        };
        self.responses.emit(effect, feature, outcome, &mut self.sfx, &mut self.vfx.for_room(origin.scope.room()));
    }
}

/// Who struck and how hard: the attacker's scales, its position and its
/// playing move.
#[derive(SystemParam)]
pub struct BreakableHitAttackers<'w, 's> {
    /// Driven bodies, whose hits take the human's outgoing scales.
    combat: Query<'w, 's, (&'static mut ambition_characters::actor::BodyCombat, Has<ambition_combat::components::HitsHeavy>, Has<PlayerEntity>)>,
    driven: Query<'w, 's, (), With<PlayerEntity>>,
    damage_policy: Option<Res<'w, ambition_damage::PlayerDamagePolicy>>,
    powers: Option<Res<'w, ambition_platformer2d_core::DeveloperPowers>>,
    /// Where an attacker that is a world body stands: the source of a
    /// blow's approach when the hit names no contact. A driven body is not
    /// read here; its blow approaches from its knockback source.
    positions: Query<
        'w,
        's,
        &'static ambition_platformer2d_core::BodyKinematics,
        (With<FeatureSimEntity>, With<ActorDisposition>, Without<PlayerEntity>),
    >,
    moves: Query<'w, 's, &'static mut MovePlayback>,
    rules: ambition_combat::rules::CombatTuningOf<'w, 's>,
}

/// Apply this tick's hits to the breakables they reach.
pub fn apply_breakable_hits(
    mut hit_events: ReplayMessageReader<HitEvent>,
    // The running session; with none, no hit applies (as for bodies).
    generation: Option<Res<ambition_platformer2d_construction::mechanics::SessionMechanics>>,
    mut breakables: Query<
        (
            Entity,
            &FeatureId,
            &FeatureName,
            &CenteredAabb,
            Option<&SimId>,
            Option<&SessionScopedEntity>,
            &mut BreakableFeature,
        ),
        With<FeatureSimEntity>,
    >,
    mut attackers: BreakableHitAttackers,
    rooms: LiveRooms,
    mut writers: BreakableHitWriters,
) {
    if generation.is_none() {
        return;
    }
    let damage_policy = attackers.damage_policy.as_deref().copied().unwrap_or_default();
    let powers = attackers.powers.as_deref().copied().unwrap_or_default();
    for mut event in hit_events.read().cloned() {
        // A hit pre-resolved to one body is the bodies' drain's alone.
        if matches!(event.target, HitTarget::Body(_)) {
            continue;
        }
        let driven = event.attacker.is_some_and(|attacker| attackers.driven.contains(attacker));
        event.damage = damage_policy.dealt_by(&event, driven, powers);
        // The live room the hit is in (`HitEvent::live_room`). A hit that
        // names no victim reaches only that room's breakables, and two
        // instances of one room have the same crates at the same places.
        let event_room = event.live_room(&rooms);
        let weight = attackers.rules.in_room(event_room).unwrap_or_default().strike_weight;
        if matches!(event.source, HitSource::Pogo) {
            for (entity, id, name, aabb, object, session, mut feature) in &mut breakables {
                if feature.broken() || !StrikeCause::Pogo.applies_to(&feature) {
                    continue;
                }
                if rooms.of(entity) != event_room {
                    continue;
                }
                let matches = match event.target {
                    HitTarget::Feature(victim) => victim == entity,
                    HitTarget::OrbMatch => approximately_same_aabb(aabb.aabb(), event.volume.bounds()),
                    _ => false,
                };
                if !matches {
                    continue;
                }
                let origin = StrikeOrigin {
                    bounds: aabb.aabb(),
                    object,
                    scope: SessionSpawnScope::new(session.map(|session| session.0)).in_room(event_room),
                    notice: event_room.and_then(|room| writers.objects.reference(entity).map(|object| BrokenCommitted { object, room, thing: id.as_str().to_owned(), at: aabb.center, by: event.attacker })),
                };
                let Some(outcome) = crate::strike(
                    &mut writers.commands,
                    entity,
                    &mut feature,
                    event.damage,
                    StrikeCause::Pogo,
                    &origin,
                ) else {
                    continue;
                };
                if outcome.broke() && feature.break_banner() {
                    writers.banner.show_in(rooms.of(entity), format!("shattered {}", name.0.as_str()), 2.6);
                }
                writers.emit_impact(&origin, &feature, outcome, BreakMotion::Collapse, &event, weight);
            }
            continue;
        }
        // ⛔⛔ **A NAMED FEATURE RECIPIENT, AND WITHOUT IT A BROADCAST PICKED ITS
        // OWN VICTIM.** `UnresolvedFeatures` hands this drain a VOLUME, and the
        // fold below damages EVERY breakable that volume overlaps — so one
        // projectile whose contact box spanned two adjacent crates broke both.
        // The projectile's swept contact already chose exactly one recipient;
        // this carries that choice through to application instead of
        // re-deriving it.
        let feature_target = match event.target {
            HitTarget::Feature(entity) => Some(entity),
            _ => None,
        };
        // Read the live move ledger so two queued volumes of the same move
        // cannot both damage the same prop before the next tick.
        let mut breakable_move = if matches!(event.source, HitSource::Melee) {
            event
                .attacker
                .and_then(|attacker| attackers.moves.get_mut(attacker).ok())
                .filter(|playback| event.attacker_move_instance == Some(playback.instance))
        } else {
            None
        };
        for (entity, id, name, aabb, object, session, mut feature) in &mut breakables {
            // A counterattack can hit another object. It cannot trigger itself.
            if event.attacker == Some(entity) || rooms.of(entity) != event_room || feature_target.is_some_and(|named| named != entity) {
                continue;
            }
            if target_is_ignored(&event.ignored_targets, "breakable", id.as_str()) {
                continue;
            }
            if feature.broken() || !StrikeCause::Hit.applies_to(&feature) {
                continue;
            }
            // A wall only a bomb breaks: a blade's blow or a shot does nothing
            // to it. A thrown bomb's blast is the one hazard-sourced hit a body sets.
            if feature.blast_only() && !matches!(event.source, HitSource::Hazard) {
                continue;
            }
            // A cut source is met only where it still stands.
            if feature_target.is_none() && !event.meets_aabb(feature.struck_bounds(aabb.aabb())) {
                continue;
            }
            if breakable_move.as_ref().is_some_and(|playback| {
                target_is_ignored(&playback.hit_targets, "breakable", id.as_str())
            }) {
                continue;
            }
            let origin = StrikeOrigin {
                bounds: aabb.aabb(),
                object,
                scope: SessionSpawnScope::new(session.map(|session| session.0)).in_room(event_room),
                notice: event_room.and_then(|room| writers.objects.reference(entity).map(|object| BrokenCommitted { object, room, thing: id.as_str().to_owned(), at: aabb.center, by: event.attacker })),
            };
            let source = event.attacker.and_then(|attacker| attackers.positions.get(attacker).ok()).map(|kin| kin.pos);
            let accepted = event.scenery_contact(entity, aabb.aabb(), source);
            let (contact, inward) = accepted.unwrap_or_else(|| {
                let impact = event.impact_on(aabb.center, &ambition_platformer2d_core::CombatVolume::aabb(aabb.aabb()));
                (impact, aabb.center - impact)
            });
            let cuts = accepted.is_some() && matches!(event.source, HitSource::Melee)
                && (event.properties.cuts_scenery || feature.loose.is_some());
            // A blade's blow on a severable source (a sign) cuts it along the
            // blade's travel, and it can take several cuts.
            // The blade travels the move's authored launch direction when it
            // has one (a thrust), and level along the attacker's facing when it
            // has none (a swing): the hit event carries no record of the
            // blade's own motion, and the line to the attacker is the same for
            // every swing.
            let travel = event.scenery_launch(aabb.aabb()).unwrap_or_else(|| {
                let facing = breakable_move.as_ref().map(|playback| playback.facing)
                    .filter(|facing| *facing != 0.0)
                    .unwrap_or(if inward.x < 0.0 { -1.0 } else { 1.0 });
                ambition_platformer2d_core::Vec2::new(facing.signum(), 0.0)
            });
            let blow = (cuts && writers.responses.severs(&feature, event_room)).then(|| {
                SeverBlow { contact, travel, ink: writers.responses.sever_ink(&feature, event_room) }
            });
            let suspended = writers.loose.get(entity).is_ok_and(|(prop, _)| prop.hung);
            if suspended && !driven && feature.loose.is_some_and(|prop| prop.manual_release) {
                continue;
            }
            let outcome = crate::sever_or_strike(
                &mut writers.commands,
                entity,
                &mut feature,
                event.damage,
                StrikeCause::Hit,
                &origin,
                blow,
                suspended,
            );
            let Some(outcome) = outcome else { continue };
            use ambition_platformer2d_core::hit_response::{hitlag_duration, knockback_velocity};
            let confirms = feature.loose.is_some() || feature.unbreakable;
            if outcome.broke() || confirms {
                let mut feel = writers.feel.as_deref().copied().unwrap_or_default();
                attackers.rules.in_room(event_room).unwrap_or_default().fold_into_feel(&mut feel);
                let response = ambition_combat::hit_reaction::hit_response_tuning(&feel, false);
                let down = writers.gravity.dir_at(event_room, aabb.center);
                let launch = |grounded| knockback_velocity(aabb.center, 1.0, down,
                    event.knockback.as_ref(), Vec2::ZERO, grounded, &response);
                if outcome.broke() {
                    feature.impulse = launch(false);
                } else if let Ok((mut prop, grounded)) = writers.loose.get_mut(entity) {
                    if prop.hung {
                        prop.hung = false;
                    } else {
                        let speed = launch(grounded);
                        prop.launch = Some(speed / prop.mass);
                        writers.commands.entity(entity).remove::<ambition_held_items::SettledItem>();
                    }
                }
                if confirms && matches!(event.source, HitSource::Melee) {
                    if let Some((mut combat, heavy, flash)) = event.attacker.and_then(|id| attackers.combat.get_mut(id).ok()) {
                        ambition_combat::hit_feel::hold_attacker(&mut combat, &event, &feel, heavy, flash);
                    }
                }
                if let Some(connects) = writers.connects.as_mut().filter(|_| confirms) {
                    // The last cut of a loose object holds the room for
                    // the same interval as the last blow on a body.
                    let hitlag = hitlag_duration(event.damage, &response) * event.properties.hitlag_scale;
                    let finish = if outcome.broke() && feature.loose.is_some() {
                        writers.finish.of(entity).map_or(0.0, |beat| beat.freeze_s)
                    } else { 0.0 };
                    if let (Some(tick), Some(hold)) = (writers.tick.as_deref().filter(|_| finish > 0.0), writers.hold.as_deref_mut())
                    {
                        hold.finish(*tick, finish, &mut writers.holds, event_room.map(|room| (room, finish)));
                    }
                    connects.write(ambition_combat::hitbox::ResolvedBodyHit {
                        victim: entity, attacker: event.attacker, attacker_move_instance: event.attacker_move_instance,
                        damage: if feature.unbreakable || suspended { 0 } else { event.damage },
                        source: event.source.clone(), interrupted_move: None,
                        hitlag_seconds: hitlag,
                    });
                }
            }
            if let Some(playback) = &mut breakable_move {
                playback.hit_targets.push(format!("breakable:{}", id.as_str()));
            }
            if outcome.broke() && feature.break_banner() {
                writers.banner.show_in(rooms.of(entity), format!("broke {}", name.0.as_str()), 2.6);
            }
            feature.remember_crack_origin(contact);
            let motion = if cuts {
                BreakMotion::Cut { contact, inward }
            } else {
                BreakMotion::Strike { contact, inward }
            };
            writers.emit_impact(&origin, &feature, outcome, motion, &event, weight);
        }
    }
}

/// State whether a shot strikes each breakable now: it stands, a hit breaks
/// it, and it is not a pogo refresher (a refresher answers a pogo, not a
/// shot). The projectile step reads it in place of the breakable's state.
pub fn offer_breakables_to_shots(
    mut breakables: Query<(&BreakableFeature, &mut ambition_combat::components::StruckByShots)>,
) {
    for (feature, mut struck) in &mut breakables {
        let stands = !feature.broken() && feature.state().trigger.allows_hit() && !feature.state().pogo_refresh;
        struck.set_if_neq(ambition_combat::components::StruckByShots(stands));
    }
}

/// Install the hit system in [`ObjectHitSlot`], under the mode gate.
///
/// Its only condition is a waiting hit, as the bodies' drain reads every
/// tick: a condition on the breakables' presence would leave this tick's
/// hits unread, and a breakable built next tick would take them.
pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, SimScheduleExt as _};
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        apply_breakable_hits
            .run_if(ambition_platformer2d_core::a_message_waits::<HitEvent>)
            .in_set(GameplayGated)
            .in_set(ObjectHitSlot),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat::events::HitMode;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_core::AabbExt;
    use ambition_vfx::vfx::{VfxInRoom, VfxMessage};
    use bevy::prelude::{App, Update};

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(GameplayBanner::default());
        app.init_resource::<ambition_platformer2d_construction::mechanics::SessionMechanics>();
        app.add_message::<HitEvent>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_systems(Update, apply_breakable_hits);
        app
    }

    #[test]
    fn player_slash_shatters_a_breakable() {
        use ambition_combat::moveset::{SimpleMeleeParams, simple_melee};
        use ambition_entity_catalog::placements::{BreakRewardTrigger, BreakableReward};
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt as _, RulesScope};
        use ambition_sfx::{OwnedSfxMessage, SfxId, SfxMessage};
        use ambition_vfx::fracture_material::FractureMaterials;
        use ambition_vfx::vfx::{BreakCause, FractureSource};

        let mut app = app();
        let materials: FractureMaterials = ron::from_str(r#"(
            profiles: {"stone": (
                tuning: (dust: (101, 102, 103), bounce: 0.2, spin: 3.0),
                light: Some("world.rock.hit"),
                destroyed: Some("world.rock.break"),
            )},
            look_defaults: {"stone_fixture": "stone"},
        )"#).unwrap();
        app.declare_rules(RulesScope::EveryRoom, materials);

        let aabb = ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 20.0));
        let breakable = app
            .world_mut()
            .spawn((
                FeatureSimEntity,
                FeatureId::new("crate"),
                FeatureName::new("crate"),
                // The identity the construction executor stamps on every authored
                // placement before its recipe runs. The coin needs it: a drop states
                // the prop it fell out of, or no render family claims it.
                SimId::placement("crate"),
                CenteredAabb::from_center_size(aabb.center(), aabb.half_size() * 2.0),
                BreakableFeature::new(ambition_interaction::Breakable::new("crate", 2))
                    .with_look(Some("stone_fixture".into()))
                    .with_reward(BreakableReward::OnBreak {
                        pickup: ambition_interaction::PickupKind::Currency { amount: 2 },
                        trigger: BreakRewardTrigger::Hit,
                    }),
            ))
            .id();
        assert!(!app.world().get::<BreakableFeature>(breakable).unwrap().broken());

        let mut playback = MovePlayback::new(simple_melee(&SimpleMeleeParams::default()), 1.0);
        playback.instance = 7;
        let attacker = app.world_mut().spawn(playback.clone()).id();
        let second_attacker = app.world_mut().spawn(playback).id();
        let strike_sfx = SfxId::from_static("test.strike");
        let slash = HitEvent {
            status: None,
            origin: None,
            properties: Default::default(),
            contact: None,
            pieces: Vec::new(),
            strike_sfx: Some(strike_sfx),
            volume: aabb.into(),
            damage: 1,
            source: HitSource::Melee,
            attacker: Some(attacker),
            room: None,
            target: HitTarget::Feature(breakable),
            mode: HitMode::Knockback,
            knockback: None,
            ignored_targets: Vec::new(),
            attacker_move_instance: Some(7),
        };
        for event in [
            HitEvent { room: Some(LiveRoomInstance::ACTIVATION), ..slash.clone() },
            HitEvent { damage: 0, ..slash.clone() },
            slash.clone(),
            slash.clone(),
            HitEvent { attacker: Some(second_attacker), ..slash.clone() },
            HitEvent { attacker: Some(second_attacker), ..slash.clone() },
            slash,
        ] {
            app.world_mut().write_message(event);
        }
        app.update();

        assert!(
            app.world().get::<BreakableFeature>(breakable).unwrap().broken(),
            "two separate slashes shatter the breakable"
        );

        let events = app.world().resource::<bevy::ecs::message::Messages<VfxInRoom>>();
        let fractures: Vec<_> = events
            .iter_current_update_messages()
            .filter_map(|event| match &event.vfx {
                VfxMessage::Fracture(fracture) => Some(fracture),
                _ => None,
            })
            .collect();
        assert_eq!(fractures.len(), 2);
        assert_eq!(fractures[0].look.as_deref(), Some("stone_fixture"));
        assert_eq!(fractures[0].material.dust, (101, 102, 103));
        assert_eq!(fractures[0].material, fractures[1].material);
        assert_eq!(fractures[0].bounds, aabb);
        assert!(matches!(fractures[0].motion, BreakMotion::Strike { .. }));
        assert_eq!(fractures[0].pattern_seed, fractures[1].pattern_seed);
        assert_ne!(fractures[0].launch_seed, fractures[1].launch_seed);
        let hp: Vec<_> = fractures
            .iter()
            .map(|fracture| {
                let FractureSource::Breakable(impact) = &fracture.source else {
                    panic!("a real strike names its source");
                };
                assert_eq!(impact.feature, "crate");
                assert_eq!(impact.cause, BreakCause::Hit);
                (impact.ordinal, impact.old_hp, impact.new_hp, impact.max_hp)
            })
            .collect();
        assert_eq!(hp, [(0, 2, 1, 2), (1, 1, 0, 2)]);
        let sounds: Vec<_> = app
            .world()
            .resource::<bevy::ecs::message::Messages<OwnedSfxMessage>>()
            .iter_current_update_messages()
            .filter_map(|row| match row.request {
                SfxMessage::Play { id, .. } => Some((id, row.group.map(|group| group.id))),
                _ => None,
            })
            .collect();
        assert_eq!(sounds, [
            (strike_sfx, None),
            (ambition_sfx::ids::WORLD_ROCK_BREAK, Some(SfxId::from_static("breakable-destruction"))),
        ]);

        // Shattering a crate drops one collectible coin.
        let mut q = app.world_mut().query::<&ambition_platformer2d_items::pickups::PickupFeature>();
        let coins = q
            .iter(app.world())
            .filter(|p| matches!(p.kind(), ambition_interaction::PickupKind::Currency { .. }))
            .count();
        assert_eq!(coins, 1, "shattering a crate drops one coin");
    }

    #[test]
    fn a_hanging_root_drops_then_takes_the_next_push() {
        let mut app = app();
        let loose = ambition_held_items::LooseProp {
            hung: true, manual_release: true, launch: None, mass: 1.0,
            response: ambition_held_items::ItemBody {
                gravity_scale: 1.0, bounce: 0.2, slide: 0.0, rest_speed: 60.0,
            },
        };
        let mut root = BreakableFeature::new(ambition_interaction::Breakable::new("root", 1));
        root.loose = Some(loose);
        root.unbreakable = true;
        let recipient = app.world_mut().spawn((
            FeatureSimEntity, FeatureId::new("root"), FeatureName::new("root"),
            CenteredAabb::new(Vec2::ZERO, Vec2::ONE), root, loose,
        )).id();
        use ae::hit_response::{HitKnockback, HitKnockbackMagnitude, HitReaction};
        let strike = HitEvent {
            status: None, origin: None, properties: Default::default(), contact: None,
            volume: ae::Aabb::new(Vec2::ZERO, Vec2::ONE).into(), pieces: Vec::new(),
            damage: 1, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Feature(recipient), mode: HitMode::Knockback, knockback: Some(HitKnockback {
                dir: 1.0, magnitude: HitKnockbackMagnitude::LaunchSpeed(200.0),
                source_pos: -Vec2::X, impact_pos: Vec2::ZERO, launch_dir: None,
                follow: None, reaction: HitReaction::Strike, guard: Default::default(),
            }),
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        };
        app.world_mut().write_message(strike.clone());
        app.update();
        assert!(app.world().get::<ambition_held_items::LooseProp>(recipient).unwrap().hung);
        let attacker = app.world_mut().spawn(PlayerEntity).id();
        let strike = HitEvent { attacker: Some(attacker), ..strike };
        for pushed in [false, true] {
            app.world_mut().write_message(strike.clone());
            app.update();
            let prop = app.world().get::<ambition_held_items::LooseProp>(recipient).unwrap();
            assert!(!prop.hung);
            assert_eq!(prop.launch.is_some_and(|v| v.length() > 0.0), pushed);
            assert!(!app.world().get::<BreakableFeature>(recipient).unwrap().broken());
        }
    }

    #[test]
    fn a_resolved_feature_recipient_is_not_selected_again_from_its_current_box() {
        for contact in [None, Some(ambition_combat::events::HitContact {
            time: 0.5, point: ae::Vec2::ZERO, normal: ae::Vec2::NEG_X, target_path: vec![2],
        })] {
            let mut app = app();
            let recipient = app.world_mut().spawn((
                FeatureSimEntity, FeatureId::new("moved_crate"), FeatureName::new("crate"),
                CenteredAabb::new(ae::Vec2::splat(500.0), ae::Vec2::ONE),
                BreakableFeature::new(ambition_interaction::Breakable::new("moved_crate", 1)),
            )).id();
            app.world_mut().write_message(HitEvent { status: None,
                origin: None,
                properties: Default::default(),
                contact, volume: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::ONE).into(), pieces: Vec::new(),
                damage: 1, source: HitSource::Projectile, attacker: None, room: None,
                target: HitTarget::Feature(recipient), mode: HitMode::Knockback, knockback: None,
                ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
            });
            app.update();
            assert!(app.world().get::<BreakableFeature>(recipient).unwrap().broken());
        }
    }
}
