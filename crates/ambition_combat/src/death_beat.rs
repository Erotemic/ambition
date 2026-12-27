//! Every body's death beat: how long a dead body is drawn
//! ([`DeathBeat`](crate::components::DeathBeat)).

use bevy::prelude::*;

use ambition_characters::actor::Corpse;
use crate::components::DeathBeat;

/// Advance each body's death beat by one sim tick, and fix what its corpse
/// does on the tick it dies: the body's own `corpse` trait, else the rule of
/// its room's game, else [`Corpse::default`].
///
/// Runs after combat in the same tick, so the beat starts on the tick of the
/// kill and the body is not hidden for a frame before its death row plays.
pub fn advance_death_beats(
    world_time: Res<ambition_time::WorldTime>,
    rules: ambition_platformer2d_world::governing_rules::RulesOf<Corpse>,
    mut bodies: Query<(
        Entity,
        &ambition_characters::actor::BodyHealth,
        &mut DeathBeat,
        Option<&crate::CombatCapabilities>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        // The body's simulation name salts the draw of a death no hit chose.
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        // A boss and a player go down in their own time, not at the game's pace.
        (Has<crate::components::BossPhase>, Has<ambition_platformer2d_shared_tangle::markers::PlayerEntity>),
    )>,
    // Which run of the world draws (`sim_random`); none outside a match.
    context: Option<Res<ambition_platformer2d_core::sim_random::MatchRandomContext>>,
    // The kill's own beat, as the game of the body's room states it.
    beats: ambition_platformer2d_world::governing_rules::RulesOf<crate::KillBeat>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut hold: Option<ResMut<crate::impact_hitstop::ImpactHitstop>>,
    mut shake: MessageWriter<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>,
    // A death row plays at its room's pace, and a kill holds its own room
    // (ISL-1b): with several live rooms the shared hold stops no clock.
    mut paces: bevy::ecs::system::ParamSet<(
        ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
        ambition_platformer2d_shared_tangle::lifecycle::RoomHolds,
    )>,
) {
    // Sim clock: a death row slows with bullet time, as the body did.
    let dt = world_time.sim_dt();
    let mut beat_of_kills: Option<crate::KillBeat> = None;
    // The loudest kill of each live room shakes that room's views (ISL-1b).
    let mut shake_of_rooms: std::collections::BTreeMap<Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, f32> =
        std::collections::BTreeMap::new();
    // And the longest kill freeze of each live room, which holds that room.
    let mut freeze_of_rooms = std::collections::BTreeMap::new();
    for (entity, health, mut beat, caps, room, sim_id, (boss, player)) in &mut bodies {
        let alive = health.alive();
        if !beat.needs_update(alive) {
            continue;
        }
        let was_dead = beat.since_s.is_some();
        // A death no kill chose (a fall, a scene, the player's road) is chosen
        // here, from no hit: the death tree's answer when nothing about a hit
        // is known.
        if !alive && !was_dead && beat.lived && !beat.chosen {
            let style = caps.and_then(|caps| {
                let mut draw = death_draw(tick.as_deref(), context.as_deref(), sim_id);
                caps.choose_death(&ambition_characters::actor::mortality::NoHit, &mut draw)
            });
            let row_s = caps.and_then(|caps| caps.death_style(style)).and_then(|s| s.row.as_ref()).map(|row| row.1);
            beat.choose(style, row_s);
        }
        let style = beat.style;
        beat.advance(alive, || dt * paces.p0().scale_of(entity), || {
            caps.and_then(|caps| caps.death_style(style).and_then(|s| s.style.corpse).or(caps.corpse))
                .or_else(|| rules.of(entity).copied())
                .unwrap_or_default()
        });
        if !was_dead && beat.since_s.is_some() {
            if let Some(kill) = beats.of(entity).copied() {
                if !boss && !player {
                    beat.row_s = kill.pace.row_seconds(beat.row_s);
                }
                let held = shake_of_rooms.entry(room.map(|room| room.0)).or_insert(0.0);
                *held = held.max(kill.shake_px);
                if let Some(room) = room {
                    let freeze = freeze_of_rooms.entry(room.0).or_insert(0.0f32);
                    *freeze = freeze.max(kill.freeze_s);
                }
                beat_of_kills = Some(beat_of_kills.map_or(kill, |held| crate::KillBeat {
                    freeze_s: held.freeze_s.max(kill.freeze_s),
                    shake_px: held.shake_px.max(kill.shake_px),
                    ..held
                }));
            }
        }
    }
    if let Some(kill) = beat_of_kills {
        // A KILL LANDS: the world holds still past the blow's own hitlag (the
        // impact freeze: an absolute tick, so a replayed frame holds the
        // same), and the screen shakes once.
        if let (Some(tick), Some(hold)) = (tick.as_deref(), hold.as_deref_mut()) {
            let until = tick.0 + (kill.freeze_s * TICKS_PER_SECOND).round().max(0.0) as u64;
            hold.until_tick = Some(hold.until_tick.map_or(until, |held| held.max(until)));
            // And each room a kill landed in, for its own kill's freeze: the
            // hold that stops it while other rooms are live.
            let after = |seconds: f32| tick.0 + (seconds * TICKS_PER_SECOND).round().max(0.0) as u64;
            paces.p1().hold_until(
                freeze_of_rooms.iter().filter(|(_, seconds)| **seconds > 0.0).map(|(room, seconds)| (*room, after(*seconds))),
            );
        }
        for (room, amplitude_px) in shake_of_rooms {
            if amplitude_px > 0.0 {
                shake.write(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest { amplitude_px, room });
            }
        }
    }
}

/// The draw that chooses a death: `sim_random_weighted` in the mortality
/// domain at this tick and run, salted by the body's simulation name. A world
/// with no clock takes the heaviest eligible branch, so it still chooses.
pub fn death_draw<'a>(
    tick: Option<&'a ambition_time::SimTick>,
    context: Option<&'a ambition_platformer2d_core::sim_random::MatchRandomContext>,
    victim: Option<&'a ambition_platformer2d_shared_tangle::sim_id::SimId>,
) -> impl FnMut(&[u32], u64) -> Option<usize> + 'a {
    use ambition_platformer2d_core::sim_random as random;
    let body = victim.map_or(0, |id| random::sim_salt_for_name(id.as_str()));
    move |weights, path| match tick {
        Some(tick) => random::sim_random_weighted(
            random::DOMAIN_MORTALITY,
            context.copied().unwrap_or_default().0,
            tick.get(),
            body ^ path.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            weights,
        ),
        None => ambition_characters::actor::mortality::heaviest(weights, path),
    }
}

/// The tick rate a kill beat's seconds are counted in: a constant, so a
/// replayed frame counts the same.
const TICKS_PER_SECOND: f32 = 60.0;
