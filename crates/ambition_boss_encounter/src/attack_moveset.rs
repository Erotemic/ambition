//! Boss runtime glue for constructing the shared data-driven attack moveset.
//!
//! Boss brains emit [`BossAttackProfile`] intent; `trigger_boss_attack_moves`
//! starts the corresponding move, and `MovePlayback` is the sole attack timeline
//! for geometry and content-technique specials alike.

use crate::pattern::profile::BossBehaviorProfile;

// For the tests of this module, which take it through `super::*`.
#[cfg(test)]
use crate::behavior::canonical_boss_id_from;

/// Aggressor push for a boss strike (matches the old `sync_boss_strike_hitboxes`
/// / `boss_attack_damage` strike arm). Carried on the geometry move's hit volume.
pub const BOSS_STRIKE_KNOCKBACK: f32 = 1.25;

/// Timestamp for the telegraph's rising-edge `MoveEvent`s (BD3 cue/vfx). Move
/// events fire on the first clock crossing strictly past `at_s`
/// (`at_s > t_prev`), so an exact `0.0` would never fire on a move started at
/// `t0 = 0`; one millisecond is inside the first sim tick of any windup.
pub const TELEGRAPH_EDGE_S: f32 = 0.001;

/// Build the boss's data-driven attack moveset from its authored beats
/// (`BossPatternCfg::beats`): one move per beat, so each pattern step plays at
/// its own authored windup and strike lengths, and every boss strike runs
/// through the same moveset runtime as an actor's swing:
///
/// - A content-technique `Special(key)` profile → a move whose single window
///   sustains `Effect{key}` for the strike duration, so the technique fires
///   every frame the strike is live (the `apple_rain`-style per-frame signal)
///   through the `Effect{key}`→`Special{key}` bridge. No body-mounted volume.
/// - A geometry profile (FloorSlam / SideSweep / HazardColumn / …) → a move
///   whose Active window carries the profile's static hit volumes as
///   body-local [`HitVolume`]s, derived from `volumes_for_profile` at a
///   body-local origin (the boss position cancels, leaving a constant local
///   offset). `advance_move_playback` spawns and despawns the strike hitbox
///   through the shared hitbox pipeline (`apply_hitbox_damage`'s Boss branch).
///   Sprite-frame-tracking geometry is not used; the static volumes
///   approximate it.
///
/// Keyed by each beat's `move_id`; `trigger_boss_attack_moves` resolves the
/// step's beat via `move_by_id`, not an input verb. `None` if the boss authors
/// no strike.
pub fn boss_attack_moveset(
    beats: &[ambition_characters::brain::boss_pattern::BossBeat],
    behavior: &BossBehaviorProfile,
    combat_size: ambition_platformer2d_core::Vec2,
) -> Option<ambition_combat::moveset::ActorMoveset> {
    use ambition_entity_catalog::{
        ClipBinding, EffectRef, HitVolume, MoveEvent, MoveEventKind, MoveSpec, MoveWindow,
        MovesetContract, VolumeShape, WindowTag,
    };
    use ambition_platformer2d_core::AabbExt;
    let moves: Vec<MoveSpec> = beats
        .iter()
        .filter_map(|beat| {
            let profile = &beat.profile;
            let strike_s = beat.strike_s.max(0.05);
            // The move spans the whole telegraph→strike as one timeline: its
            // Active window opens at `tel` and closes at `tel + strike`. A
            // move started at `t0 = tel` (strike edge / possession) is live
            // immediately; one started at `t0 = 0` plays the telegraph first.
            // The projected `active_elapsed` includes the telegraph offset
            // because it reads the move's own clock `t`.
            let (tel, telegraph_spec) = (beat.telegraph_s.max(0.0), beat.telegraph.as_ref());
            let active_start = tel;
            let active_end = tel + strike_s;
            // Anticipation as move data: the authored telegraph cue/vfx fire
            // as one-shot `MoveEvent`s on the windup's rising edge, through
            // the same `dispatch_move_events` channel as every actor move.
            // Authored just after t=0 (events fire when `at_s > t_prev`); a
            // move started at the strike edge (`t0 = tel`) never crosses them,
            // so a skipped windup plays no anticipation.
            let mut events: Vec<MoveEvent> = Vec::new();
            if tel > 0.0 {
                if let Some(spec) = telegraph_spec {
                    if let Some(cue) = spec.cue.clone() {
                        events.push(MoveEvent {
                            at_s: TELEGRAPH_EDGE_S,
                            kind: MoveEventKind::Sfx { cue },
                        });
                    }
                    if let Some(effect) = spec.vfx.clone() {
                        events.push(MoveEvent {
                            at_s: TELEGRAPH_EDGE_S,
                            kind: MoveEventKind::Vfx {
                                effect,
                                by_form: Default::default(),
                                at: (0.0, 0.0),
                                scale: 1.0,
                                sfx: None,
                                follows: false,
                            },
                        });
                    }
                }
            }
            let (volumes, sustain_effect) = if let Some(key) = profile.special_key() {
                (Vec::new(), Some(EffectRef::new(key)))
            } else {
                // Geometry strike: `volumes_for_profile` at a zero body origin
                // gives AABBs centered on the profile's body-local offset (the
                // boss position cancels: origin = pos + attack_origin_offset,
                // center = origin + offset, local = center - pos). Each becomes
                // a body-local `HitVolume` that the move runtime mirrors by
                // facing and rotates into the gravity frame at spawn.
                let volumes: Vec<HitVolume> = crate::attack_geometry::volumes_for_profile(
                    profile,
                    ambition_platformer2d_core::Vec2::ZERO,
                    combat_size,
                    behavior,
                )
                .into_iter()
                .map(|aabb| {
                    let c = aabb.center();
                    let h = aabb.half_size();
                    HitVolume { status: None,
                        // The hazard lane is this strike's picture.
                        depicted_by_owner: profile.move_id() == "hazard_column",
                        properties: Default::default(),
                        // An ordinary hit, not a gust.
                        hit_sfx: None,
                        shape: VolumeShape::Rect {
                            offset: (c.x, c.y),
                            half_extents: (h.x, h.y),
                        },
                        damage: behavior.attack_damage.max(1),
                        knockback: BOSS_STRIKE_KNOCKBACK,
                        knockback_growth: None,
                        launch_dir: None,
                        on_hit: None,
                        // A blow to one side of the boss is drawn with its
                        // character's strike art; one all round it has no
                        // direction to swing in, and is drawn as a ring.
                        vfx: (c.x.abs() > h.x * 0.5 || c.y.abs() > h.y * 0.5).then(|| "slash".to_string()),
                        geometry: ambition_entity_catalog::VolumeGeometry::Moveset,
                        reaction: None,
                        guard: Default::default(),
                    }
                })
                .collect();
                // A geometry profile with no authored volume (defensive) contributes
                // no move — skip it rather than a hitless Active window.
                if volumes.is_empty() {
                    return None;
                }
                (volumes, None)
            };
            let mut windows = Vec::with_capacity(2);
            if let Some(scale) = behavior.telegraph_speed_scale.filter(|_| tel > 0.0) {
                windows.push(MoveWindow {
                    start_s: 0.0,
                    end_s: tel,
                    tag: WindowTag::Startup,
                    volumes: Vec::new(),
                    sustain_effect: None,
                    motion_scale: scale.clamp(0.0, 1.0),
                });
            }
            windows.push(MoveWindow {
                start_s: active_start,
                end_s: active_end,
                tag: WindowTag::Active,
                volumes,
                sustain_effect,
                // Limit steering for every controller during the strike.
                motion_scale: behavior.strike_speed_scale.clamp(0.0, 1.0),
            });
            Some(MoveSpec {
                // A boss move's label is its title-cased id.
                display_name: None,
                id: beat.move_id.clone(),
                clip: ClipBinding {
                    clip: "attack".to_string(),
                    fallbacks: vec!["idle".to_string()],
                },
                duration_s: active_end,
                windows,
                events,
                gates: Default::default(),
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
                repeat: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None, beats: None,
        flow: None,
                source_motion: None,
            })
        })
        .collect();
    (!moves.is_empty()).then(|| {
        ambition_combat::moveset::ActorMoveset(MovesetContract {
            verbs: std::collections::BTreeMap::new(),
            moves,
        })
    })
}

/// Bind the moveset's verbs for whoever drives the boss, so a press resolves
/// through the common trigger (`trigger_moveset_moves`) like anyone's.
///
/// The profile's authored `possessed_verbs` come first: aim picks among them by
/// the shared directional chain (`attack_down` falls back to `attack`). A boss
/// that authors no `attack` binds its primary strike (`slot(0)`), and one that
/// authors no `attack_up` binds its signature content special there, else
/// `slot(1)`: Up and Attack, because a game with bosses need not have a Special
/// button (Jon, 2026-12-22).
/// A verb whose move the moveset does not hold is not bound, so a press of it
/// is a verb the body does not own rather than a press that starts nothing.
///
/// The bound moves are the profiles' first beats; the boss grants
/// `PressesEnterAtStrike`, so a driven press skips the telegraph.
pub fn bind_possessed_verbs(
    moveset: &mut ambition_combat::moveset::ActorMoveset,
    behavior: &BossBehaviorProfile,
    capability: &ambition_characters::brain::BossCapability,
) {
    use ambition_entity_catalog::{directional_verb_chain, AttackDir, ATTACK_VERB};
    let mut verbs: std::collections::BTreeMap<String, String> = behavior
        .possessed_verbs
        .iter()
        .map(|(verb, move_key)| (verb.clone(), move_key.clone()))
        .collect();
    if let Some((primary, _)) = capability.slot(0) {
        verbs.entry(ATTACK_VERB.to_string()).or_insert_with(|| primary.move_id());
    }
    if let Some((signature, _)) = capability.signature_special().or_else(|| capability.slot(1)) {
        let up_attack = directional_verb_chain(ATTACK_VERB, AttackDir::Up, true).swap_remove(0);
        verbs.entry(up_attack).or_insert_with(|| signature.move_id());
    }
    verbs.retain(|_, move_id| moveset.0.move_by_id(move_id).is_some());
    moveset.0.verbs = verbs;
}

// `step_duration` moved to `ambition_characters::brain::boss_pattern`.

#[cfg(test)]
mod boss_profile_data_tests;
#[cfg(test)]
mod canonical_boss_id_tests;
// `scripted_pattern_tests` is not here: it builds an `ActorClusterSeed` and an
// `ActorBody`, which the runtime monolith owns, so it lives there as
// `body/boss_scripted_pattern_tests.rs`.
