//! One-shot cues detected from per-body timers in the read-model.
//!
//! Some beats are edges, and an edge wants a sound: the latch when a smash
//! charge takes, the higher lock when it fills, the clang when a perfect
//! shield catches a strike. A continuous cue cannot carry these, and the sim
//! does not publish them as events. It publishes the resolved timer, and
//! this layer finds the edge.
//!
//! Finding the edge here, against the previous frame's published value, is
//! safe under rollback: a resimulated tick republishes the same value, and
//! this pass runs once per rendered frame, so a rewind cannot fire a cue
//! twice. Nothing here is rollback state.
//!
//! Both presentation roads use one key, because these are body facts. The
//! body may be an id-keyed actor (every seat in the Smash demo) or a
//! player-bodied entity (the exploration road).

use bevy::prelude::*;

use ambition_sfx::{ids, SfxMessage, SfxWriter};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;

/// A live body can publish the same beat in both views.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum BodyCueKey {
    Feature(Option<LiveRoomInstance>, String),
    Body(Entity),
}

impl BodyCueKey {
    fn from_source(source: Option<Entity>, room: Option<LiveRoomInstance>, id: &str) -> Self {
        source.map(Self::Body).unwrap_or_else(|| Self::Feature(room, id.to_owned()))
    }
}

/// What this pass remembers about one charge in flight.
#[derive(Default)]
struct ChargeMemory {
    /// The lock has already sounded for this charge. Holding past maximum
    /// adds nothing, so it does not sound again.
    locked: bool,
}

/// Live charges, by body. Presentation-only: no rollback weight, and an entry
/// dies with the charge that made it.
#[derive(Default)]
pub struct SmashChargeCueState {
    live: std::collections::HashMap<BodyCueKey, ChargeMemory>,
}

/// The fraction at or above which a charge counts as loaded.
///
/// Not exactly `>= 1.0`: the fraction is a ratio of hold time to the authored
/// maximum, and waiting for the last float ulp can mean it never fires.
const LOADED_FRACTION: f32 = 0.999;

/// Sound the latch and the lock for every body holding a smash.
pub fn emit_smash_charge_cues(
    mut state: Local<SmashChargeCueState>,
    anim_frames: Res<ambition_sim_view::ActorAnimIndex>,
    poses: Query<(Entity, &ambition_sim_view::BodyPoseView)>,
    // A sound is heard in the room its body is in.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut sfx: SfxWriter,
) {
    let actors = anim_frames.iter().filter_map(|(id, frame)| {
        let charge = frame.move_charge?;
        let source = anim_frames.source_in(id, frame.room);
        Some((BodyCueKey::from_source(source, frame.room, id), frame.pos, frame.room, charge))
    });
    let bodies = poses.iter().filter_map(|(entity, pose)| {
        pose.move_charge
            .map(|charge| (BodyCueKey::Body(entity), pose.pos, rooms.of(entity), charge))
    });

    let mut still_charging: std::collections::HashSet<BodyCueKey> =
        std::collections::HashSet::new();
    for (key, pos, room, charge) in actors.chain(bodies) {
        let fresh = !state.live.contains_key(&key);
        if fresh {
            // The latch: the hold took. Until it sounds, the player cannot tell a
            // held button from a dropped input.
            sfx.in_space(ambition_vfx::sfx_space(room)).write(SfxMessage::Play {
                id: ids::PLAYER_SMASH_CHARGE_LATCH,
                emitter: (pos).into(),
            });
        }
        let memory = state.live.entry(key.clone()).or_default();
        if !memory.locked && charge >= LOADED_FRACTION {
            memory.locked = true;
            sfx.in_space(ambition_vfx::sfx_space(room)).write(SfxMessage::Play {
                id: ids::PLAYER_SMASH_CHARGE_LOADED,
                emitter: (pos).into(),
            });
        }
        still_charging.insert(key);
    }
    // A charge that ended (released, cancelled, or its body left) is
    // forgotten, so the next one latches again. Retaining on presence, not
    // clearing on a release event, means a despawned fighter costs nothing.
    state.live.retain(|key, _| still_charging.contains(key));
}

/// Bodies whose parry beat is already sounding, so the clang fires on the
/// edge, not every frame of the beat.
#[derive(Default)]
pub struct ParryCueState {
    live: std::collections::HashSet<BodyCueKey>,
}

/// Clang for every perfect shield that caught a strike.
///
/// This is the only audible sign of a parry. A caught strike is negated (no
/// hit event, no landed-hit fact, no guard cost), so there is no impact, hurt,
/// or shield-stress sound to infer it from.
///
/// The fact is `parry_flash_secs`, never `parrying()`. The parry window is
/// open for a few ticks on every guard raise.
pub fn emit_parry_cues(
    mut state: Local<ParryCueState>,
    features: Res<ambition_sim_view::FeatureViewIndex>,
    poses: Query<(Entity, &ambition_sim_view::BodyPoseView)>,
    // A sound is heard in the room its body is in.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut sfx: SfxWriter,
) {
    let actors = features.iter().filter_map(|(id, view)| {
        (view.parry_flash_secs > 0.0).then(|| {
            let source = features.source_in(id, view.room);
            (BodyCueKey::from_source(source, view.room, id), view.pos, view.room)
        })
    });
    let bodies = poses.iter().filter_map(|(entity, pose)| {
        (pose.parry_flash_secs > 0.0).then(|| (BodyCueKey::Body(entity), pose.pos, rooms.of(entity)))
    });

    let mut sounding: std::collections::HashSet<BodyCueKey> = std::collections::HashSet::new();
    for (key, pos, room) in actors.chain(bodies) {
        if !state.live.contains(&key) && !sounding.contains(&key) {
            sfx.in_space(ambition_vfx::sfx_space(room)).write(SfxMessage::Play {
                id: ids::PLAYER_PARRY,
                emitter: (pos).into(),
            });
        }
        sounding.insert(key);
    }
    // A beat that ended (or whose body left) is forgotten, so the next parry
    // clangs again. Retaining on presence means a despawned fighter costs
    // nothing.
    state.live = sounding;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sfx::OwnedSfxMessage;
    use ambition_sim_view::{ActorAnimFrame, ActorAnimIndex};

    /// The latch sounds once when the hold takes, the lock sounds once when it
    /// fills, and holding past maximum says nothing more.
    #[test]
    fn each_beat_sounds_once_per_charge() {
        let mut app = harness();

        // Not charging: silence.
        set_charge(&mut app, None);
        assert!(cues(&mut app).is_empty());

        // The hold takes.
        set_charge(&mut app, Some(0.0));
        assert_eq!(cues(&mut app), vec![ids::PLAYER_SMASH_CHARGE_LATCH]);

        // Building: the pulse carries this beat, not the audio.
        for f in [0.2, 0.5, 0.9] {
            set_charge(&mut app, Some(f));
            assert!(cues(&mut app).is_empty(), "building must stay quiet at {f}");
        }

        // Loaded.
        set_charge(&mut app, Some(1.0));
        assert_eq!(cues(&mut app), vec![ids::PLAYER_SMASH_CHARGE_LOADED]);

        // Held past maximum: nothing more to say.
        for _ in 0..4 {
            set_charge(&mut app, Some(1.0));
            assert!(cues(&mut app).is_empty());
        }
    }

    /// A released charge is forgotten, so the next one latches again. Without
    /// the retain, a match's second smash would be silent.
    #[test]
    fn the_next_charge_latches_again() {
        let mut app = harness();
        set_charge(&mut app, Some(0.0));
        assert_eq!(cues(&mut app), vec![ids::PLAYER_SMASH_CHARGE_LATCH]);

        set_charge(&mut app, None);
        assert!(cues(&mut app).is_empty(), "a release is not a cue");

        set_charge(&mut app, Some(0.0));
        assert_eq!(cues(&mut app), vec![ids::PLAYER_SMASH_CHARGE_LATCH]);
    }

    /// A charge that starts already full still sounds both beats, in order.
    #[test]
    fn a_charge_that_arrives_full_latches_and_locks() {
        let mut app = harness();
        set_charge(&mut app, Some(1.0));
        assert_eq!(
            cues(&mut app),
            vec![
                ids::PLAYER_SMASH_CHARGE_LATCH,
                ids::PLAYER_SMASH_CHARGE_LOADED
            ]
        );
    }

    /// Two fighters charging at once are two charges, not one.
    #[test]
    fn each_body_latches_for_itself() {
        let mut app = harness();
        set_charges(&mut app, &[("seat_0", 0.0), ("seat_1", 0.0)]);
        assert_eq!(cues(&mut app).len(), 2);

        // Only one of them fills.
        set_charges(&mut app, &[("seat_0", 1.0), ("seat_1", 0.4)]);
        assert_eq!(cues(&mut app), vec![ids::PLAYER_SMASH_CHARGE_LOADED]);
    }

    /// The clang fires once on the edge of a caught parry, and the next parry
    /// clangs again.
    #[test]
    fn a_caught_parry_clangs_once() {
        let mut app = parry_harness();

        set_parry(&mut app, 0.0);
        assert!(cues(&mut app).is_empty(), "no catch, no clang");

        // The catch.
        set_parry(&mut app, 0.18);
        assert_eq!(cues(&mut app), vec![ids::PLAYER_PARRY]);

        // The beat is still running: it must not clang every frame of it.
        for remaining in [0.14, 0.09, 0.03] {
            set_parry(&mut app, remaining);
            assert!(cues(&mut app).is_empty(), "still ringing at {remaining}");
        }

        // Beat over, then a second parry.
        set_parry(&mut app, 0.0);
        assert!(cues(&mut app).is_empty());
        set_parry(&mut app, 0.18);
        assert_eq!(cues(&mut app), vec![ids::PLAYER_PARRY]);
    }

    /// A parry in a live room is heard by the views of that room.
    #[test]
    fn a_parry_sounds_in_the_room_of_its_body() {
        let room = LiveRoomInstance::ACTIVATION.next();
        let mut app = parry_harness();
        let mut view = a_fighter_view();
        view.parry_flash_secs = 0.18;
        view.room = Some(room);
        *app.world_mut().resource_mut::<ambition_sim_view::FeatureViewIndex>() =
            ambition_sim_view::FeatureViewIndex::from_rows([("seat_0".to_string(), view)]);
        app.update();
        let spaces: Vec<_> = app.world_mut().resource_mut::<Messages<OwnedSfxMessage>>().drain().map(|m| m.space).collect();
        assert_eq!(spaces, vec![ambition_vfx::sfx_space(Some(room))]);
    }

    /// A raised shield is not a parry. The parry window is open on every guard
    /// raise for a few ticks. The gate is the caught timer, which is zero for a
    /// guard that is only up.
    #[test]
    fn merely_raising_a_shield_never_clangs() {
        let mut app = parry_harness();
        for _ in 0..8 {
            set_parry(&mut app, 0.0);
            assert!(cues(&mut app).is_empty());
        }
    }

    fn parry_harness() -> App {
        let mut app = App::new();
        app.init_resource::<ambition_sim_view::FeatureViewIndex>();
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, emit_parry_cues);
        app
    }

    /// Rebuild the feature index the way the sim pass does, so the row really
    /// carries this frame's value.
    fn set_parry(app: &mut App, secs: f32) {
        let mut view = a_fighter_view();
        view.parry_flash_secs = secs;
        *app.world_mut()
            .resource_mut::<ambition_sim_view::FeatureViewIndex>() =
            ambition_sim_view::FeatureViewIndex::from_rows([("seat_0".to_string(), view)]);
        app.update();
    }

    fn a_fighter_view() -> ambition_sim_view::FeatureView {
        ambition_sim_view::FeatureView {
            pos: ambition_platformer2d_core::Vec2::ZERO,
            size: ambition_platformer2d_core::Vec2::new(30.0, 48.0),
            kind: ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor,
            visible: true,
            submerged: false,
            wire_anchor: None,
            grab_reach: None,
            capture_roll: 0.0,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
            flash: false,
            breakable_state: None,
            chest_opened: false,
            fighting: true,
            switch_on: false,
            material: Default::default(),
            alive: true,
            hit_flash_secs: 0.0,
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            unhittable: false,
            defense_cues: ambition_sim_view::DefenseCueCauses::NONE,
            hp_current: 40,
            hp_max: 40,
            crack_origin: None,
            training_dummy: false,
            armored: false,
            sprite_offset: None,
            room: None,
            order: Default::default(),
        }
    }

    fn harness() -> App {
        let mut app = App::new();
        app.init_resource::<ActorAnimIndex>();
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, emit_smash_charge_cues);
        app
    }

    fn set_charge(app: &mut App, charge: Option<f32>) {
        match charge {
            Some(charge) => set_charges(app, &[("seat_0", charge)]),
            None => set_charges(app, &[]),
        }
    }

    /// Rebuild the actor index like the sim pass does (mark, write, sweep), so a
    /// body that stops charging loses its row.
    fn set_charges(app: &mut App, charges: &[(&str, f32)]) {
        let rows: Vec<(String, ActorAnimFrame)> = charges
            .iter()
            .map(|(id, charge)| {
                (
                    (*id).to_string(),
                    ActorAnimFrame {
                        room: None,
                        opacity: 1.0,
                        anim: ambition_sprite_sheet::character::CharacterAnim::Idle,
                        conversation_held: false,
                        pos: ambition_platformer2d_core::Vec2::ZERO,
                        facing: 1.0,
                        gravity_dir: ambition_platformer2d_core::DEFAULT_GRAVITY_DIR,
                        clip: None,
                        move_charge: Some(*charge),
                        hold: Default::default(),
                        passage_look: None,
                        stop: Default::default(),
                        turn: Default::default(),
                    },
                )
            })
            .collect();
        *app.world_mut().resource_mut::<ActorAnimIndex>() = ActorAnimIndex::from_rows(rows);
        app.update();
    }

    fn cues(app: &mut App) -> Vec<ambition_sfx::SfxId> {
        app.world_mut()
            .resource_mut::<Messages<OwnedSfxMessage>>()
            .drain()
            .filter_map(|m| match m.request {
                SfxMessage::Play { id, .. } => Some(id),
                _ => None,
            })
            .collect()
    }
}
