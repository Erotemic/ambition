//! The adapters of a fighter's special: `ambition.combat.move_effect`, the
//! stick it aimed with (`ambition.fighter.aimed_stick`),
//! `ambition.combat.body_strike`, `ambition.combat.sleep_area`,
//! `ambition.resources.refill` and `ambition.combat.parry_window`. See the
//! port cards in `ambition_combat_port::special`. A body's statuses, which a
//! special's module holds on a body, are `super::status`.
//!
//! A move's effect whose key a module binds is that module's to answer. The
//! module reads the fighter's facts and the move's authored params, and asks
//! for what the special does; a demo's special can then be a module and not
//! Rust in the demo crate.

use ambition_characters::brain::action_set::{ActionRequest, SpecialActionSpec};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_characters::brain::ActorActionMessage;
use ambition_combat_port::{
    BodyStrikePort, MoveEffect, ParryWindowPort, RefillResourcePort, SleepAreaPort, SpecialParam,
};
pub use ambition_combat_port::MoveEffectPort;
/// The change of form a special asks for. Lowered by the runtime, which owns
/// the wear (`ambition_platformer2d_runtime::form_change`).
pub use ambition_combat_port::{ChangeForm, ChangeFormPort};
use ambition_entity_catalog::ParamLeaf;
use ambition_extension_host::{AdmittedExtensions, ExtensionAppExt, ExtensionInvocations, ExtensionOutbox};
use ambition_extension_sdk::phases::TECHNIQUE_EXECUTION;
use ambition_extension_sdk::Port;
use ambition_platformer2d_core as ae;
use bevy::math::bounding::IntersectsVolume as _;
use bevy::prelude::*;

/// Install the trigger and the special's requests in `technique_execution`.
pub fn install_for_specials(app: &mut App) {
    app.install_extension_trigger::<MoveEffectPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_combat",
        queue_move_effects
            .run_if(ambition_extension_host::trigger_is_bound::<MoveEffectPort>)
            .run_if(ambition_platformer2d_core::a_message_waits::<ActorActionMessage>),
    );
    app.install_extension_submitted_request::<BodyStrikePort, _>(TECHNIQUE_EXECUTION, "ambition_combat", lower_body_strikes);
    app.install_extension_submitted_request::<SleepAreaPort, _>(TECHNIQUE_EXECUTION, "ambition_combat", lower_sleep_areas);
    app.install_extension_submitted_request::<RefillResourcePort, _>(TECHNIQUE_EXECUTION, "ambition_combat", lower_refills);
    app.install_extension_submitted_request::<ParryWindowPort, _>(TECHNIQUE_EXECUTION, "ambition_combat", lower_parry_windows);
    app.install_extension_observation::<ambition_combat_port::AimedStickPort>(
        TECHNIQUE_EXECUTION,
        "ambition_combat",
        aimed_stick_of,
    );
    app.install_extension_observation::<ambition_combat_port::special::PlayingMovePort>(
        TECHNIQUE_EXECUTION, "ambition_combat", |world: &World, body| {
            Some(world.get::<crate::moveset::MovePlayback>(body)
                .filter(|playback| !playback.settled()).map(|playback| playback.instance))
        },
    );
    super::status::install(app);
    super::targets::install(app);
    super::blast::install(app);
}

/// The stick `scope`'s playing move latched (`ambition.fighter.aimed_stick`).
pub fn aimed_stick_of(world: &World, scope: Entity) -> Option<ambition_combat_port::AimedStick> {
    let stick = world
        .get::<crate::moveset::MovePlayback>(scope)
        .and_then(|playback| playback.aimed_stick)
        .map(|stick| [stick.x, stick.y]);
    Some(ambition_combat_port::AimedStick { stick })
}

/// One invocation for each press of a bound special, in the order of the
/// presses.
pub fn queue_move_effects(
    admitted: Res<AdmittedExtensions>,
    mut messages: ReplayMessageReader<ActorActionMessage>,
    mut invocations: ResMut<ExtensionInvocations>,
    bodies: Query<(
        &ae::BodyKinematics,
        Option<&crate::moveset::MovePlayback>,
        Has<ambition_characters::control::DrivingParticipant>,
    )>,
) {
    let bound = admitted.0.bound_on(&MoveEffectPort::KEY);
    for message in messages.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else {
            continue;
        };
        if !bound.contains(key.as_str()) {
            continue;
        }
        let Ok((kin, playback, driven)) = bodies.get(message.actor) else {
            continue;
        };
        let mut params = special_params(params);
        fill_declared(&admitted.0, &TECHNIQUE_EXECUTION, &MoveEffectPort::KEY, key, &mut params);
        // The move that asked can be over: only its own playback names it.
        let own = playback.filter(|playback| Some(playback.instance) == message.move_instance);
        let move_id = own.map_or_else(String::new, |playback| playback.spec.id.clone());
        if let Some(share) = own.and_then(crate::moveset::MovePlayback::charge_fraction) {
            params.push((ambition_combat_port::special::HELD_SHARE.into(), SpecialParam::Number(share)));
        }
        invocations.trigger_over::<MoveEffectPort>(
            &TECHNIQUE_EXECUTION,
            key.clone(),
            message.actor,
            message.move_instance,
            false,
            message.action_interval,
            MoveEffect {
                position: [kin.pos.x, kin.pos.y],
                velocity: [kin.vel.x, kin.vel.y],
                size: [kin.size().x, kin.size().y],
                facing: kin.facing.signum(),
                driven,
                move_id,
                params,
            },
        );
    }
}

/// Put in the first value of each parameter that an entry on `port` and `key`
/// declares and the author left out.
pub fn fill_declared(
    admitted: &ambition_extension_host::Admitted,
    phase: &ambition_extension_sdk::Phase,
    port: &ambition_extension_sdk::PortKey,
    key: &str,
    params: &mut Vec<(String, SpecialParam)>,
) {
    use ambition_combat_port::special::{declared_leaves, param_name};
    for index in admitted.dispatch().bound_to(phase, port, key) {
        for declared in &admitted.entries[*index].descriptor.params {
            if params.iter().any(|(path, _)| param_name(path) == declared.name) {
                continue;
            }
            if let Some(initial) = &declared.initial {
                params.extend(declared_leaves(&declared.name, initial));
            }
        }
    }
}

/// Authored params as a module reads them: each leaf by its path.
pub fn special_params(params: &ambition_entity_catalog::ParamValue) -> Vec<(String, SpecialParam)> {
    params
        .leaves()
        .into_iter()
        .map(|(path, leaf)| {
            let value = match leaf {
                ParamLeaf::Number(n) => SpecialParam::Number(n as f32),
                ParamLeaf::Text(text) => SpecialParam::Text(text),
                ParamLeaf::Flag(flag) => SpecialParam::Flag(flag),
            };
            (path, value)
        })
        .collect()
}

/// Each strike a module asked for, on the body it ran for, as a move's own
/// volume: it follows the body, and the body's side decides whom it hurts.
pub fn lower_body_strikes(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    bodies: Query<(&ae::BodyKinematics, Option<&crate::moveset::MovePlayback>)>,
) {
    for submitted in outbox.drain::<BodyStrikePort>(&TECHNIQUE_EXECUTION) {
        let Ok((kin, playback)) = bodies.get(submitted.scope) else {
            warn!("extension entry {} asked for a strike with no body material; refused", submitted.entry);
            continue;
        };
        let strike = submitted.value;
        let own_move = playback.filter(|playback| submitted.occurrence == Some(playback.instance));
        // A move's strike keeps the side its move committed to, as the move's
        // own volumes and its picture do. The body can turn while it plays.
        let facing = own_move.map_or(kin.facing, |playback| playback.facing).signum();
        let struck = crate::strike::spawn_body_strike(
            &mut commands,
            submitted.scope,
            // The move use whose event ran this entry, or none: never the
            // move the body happens to be playing now.
            crate::strike::StrikeOrigin::of_occurrence(submitted.occurrence),
            ae::Vec2::new(facing * strike.forward[0], strike.forward[1]),
            facing,
            ae::Vec2::from(strike.half_extent),
            strike.damage,
            strike.knockback,
            strike.lifetime_s,
            strike.hit_sound.as_deref().map(ambition_sfx::SfxId::new),
        );
        if let Some(launch) = strike.launch {
            commands.entity(struck).entry::<crate::strike::Hitbox>().and_modify(move |mut hit| {
                hit.launch_dir = Some(crate::strike::HitboxLaunch::OwnerLocal(launch.into()));
            });
        }
        if let Some(playback) = own_move.filter(|playback| playback.spec.beats.is_some()) {
            // The note track shows a press on a note. The press hits as the note
            // does: it holds a victim that the note holds, for as long. A launch
            // of its own would throw the victim off the notes that are left.
            let mut struck = commands.entity(struck);
            struck.insert(crate::strike::DepictedByOwner);
            if let Some(note) = playback.nearest_strike().cloned() {
                struck.entry::<crate::strike::Hitbox>().and_modify(move |mut hit| {
                    hit.reaction = note.reaction;
                    hit.knockback = crate::moveset::strike_volume::volume_knockback(&note, 1.0);
                    hit.launch_dir = crate::moveset::strike_volume::volume_launch(&note);
                });
            }
        }
    }
}

/// Each sleep a module asked for: every other body of the singer's live room
/// whose box meets the area sleeps for at least the asked time.
///
/// A floor, not an addition: two overlapping pulses take the longer one.
pub fn lower_sleep_areas(
    mut outbox: ResMut<ExtensionOutbox>,
    singers: Query<(&ae::BodyKinematics, &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame)>,
    mut sleepers: Query<(Entity, &ae::CenteredAabb, &mut ambition_characters::actor::BodyCombat)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for submitted in outbox.drain::<SleepAreaPort>(&TECHNIQUE_EXECUTION) {
        let Ok((kin, frame)) = singers.get(submitted.scope) else {
            warn!("extension entry {} asked for a sleep around a body with no frame; refused", submitted.entry);
            continue;
        };
        let area = submitted.value;
        let basis = frame.basis();
        let facing = kin.facing.signum();
        let centre = kin.pos + basis.to_world(ae::Vec2::new(facing * area.forward[0], area.forward[1]));
        let reach = ae::CenteredAabb::new(centre, basis.to_world_half(ae::Vec2::from(area.half_extent))).aabb();
        // Another live room's bodies stand in another world: the song does
        // not reach them, whatever their coordinates.
        let room = rooms.of(submitted.scope);
        for (body, aabb, mut combat) in &mut sleepers {
            if body == submitted.scope || rooms.of(body) != room || !reach.intersects(&aabb.aabb()) {
                continue;
            }
            if combat.sleep_timer < area.duration_s {
                combat.sleep_timer = area.duration_s;
            }
        }
    }
}

/// Add each refill a module asked for to the named resource of its body.
pub fn lower_refills(
    mut outbox: ResMut<ExtensionOutbox>,
    mut banks: Query<&mut ambition_platformer2d_core::resources::ActorResources>,
) {
    for submitted in outbox.drain::<RefillResourcePort>(&TECHNIQUE_EXECUTION) {
        let refill = submitted.value;
        if !refill.amount.is_finite() || refill.amount < 0.0 {
            warn!(
                "extension entry {} asked to refill `{}` by {}; a refill only adds",
                submitted.entry, refill.resource, refill.amount
            );
            continue;
        }
        let resource = ambition_resource_spec::ResourceId::new(refill.resource);
        // A body that holds no such resource gains nothing (see the port card).
        if let Some(level) = banks
            .get_mut(submitted.scope)
            .ok()
            .and_then(|bank| bank.into_inner().level_of_mut(&resource))
        {
            level.refill(refill.amount);
        }
    }
}

/// Hold open each parry window a module asked for, on its body's guard.
///
/// The timer is the longer of the two, not the newer: a stance re-arms it
/// every live tick, and a short re-arm must not cut a longer window short.
/// It never sets `active`: `parrying()` reads the timer alone, and a raised
/// shield would add a held guard's blocking, guard cost and shieldstun.
pub fn lower_parry_windows(mut outbox: ResMut<ExtensionOutbox>, mut guards: Query<&mut ae::BodyShieldState>) {
    for submitted in outbox.drain::<ParryWindowPort>(&TECHNIQUE_EXECUTION) {
        let window = submitted.value;
        if !window.window_s.is_finite() || window.window_s <= 0.0 {
            warn!(
                "extension entry {} asked for a parry window of {} s; a window is more than 0",
                submitted.entry, window.window_s
            );
            continue;
        }
        let Ok(mut shield) = guards.get_mut(submitted.scope) else {
            continue;
        };
        shield.parry_window_timer = shield.parry_window_timer.max(window.window_s);
        // Armed on the same heartbeat, so a stance that stops asking stops
        // absorbing and parrying on the same tick.
        if window.absorbs_projectiles {
            shield.absorb_window_timer = shield.absorb_window_timer.max(window.window_s);
        }
    }
}
