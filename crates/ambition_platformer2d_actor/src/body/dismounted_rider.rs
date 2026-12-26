//! A rider whose mount died gets its own controller back.
//!
//! Answers the `MountDied` the mount crate announces by rebuilding the rider's
//! brain and action set on the LIVE entity. Kernel policy about a running actor;
//! the brain builder it calls stays in the spawn capability because a spawn and a
//! dismount build the same skirmisher/brute brain from the same config.

use ambition_combat::actor_tuning::ActorConfig;
use ambition_combat::held_items::HeldItem;

/// Rebuild a rider's brain after `MountDied`, unless its brain was assigned.
///
/// Mount logic emits the event; character runtime restores the brain
/// from actor policy, identity, and equipment. A rider carrying
/// [`AssignedBrain`](ambition_characters::brain::AssignedBrain) keeps the one
/// it has: this system names no owner of a brain, only the fact that there is
/// one. The system runs after `MountRiderLinkEnforced` in
/// `CombatSet::Settle` so the restored brain is ready for simulation.
/// The caller selects the simulation schedule.
pub fn install_dismounted_rider_rebuild(
    app: &mut bevy::prelude::App,
    schedule: impl bevy::ecs::schedule::ScheduleLabel,
) {
    use bevy::prelude::IntoScheduleConfigs;
    app.add_systems(
        schedule,
        rebuild_dismounted_rider_brains
            .run_if(ambition_platformer2d_core::a_message_waits::<ambition_platformer2d_shared_tangle::body::MountDied>)
            .after(ambition_mount::MountRiderLinkEnforced)
            .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Settle),
    );
}

pub fn rebuild_dismounted_rider_brains(
    mut commands: bevy::prelude::Commands,
    mut dismounts: ambition_platformer2d_core::replay_messages::ReplayMessageReader<
        ambition_platformer2d_shared_tangle::body::MountDied,
    >,
    riders: bevy::prelude::Query<(
        &ActorConfig,
        &ambition_combat::actor_tuning::ActorPolicy,
        &ambition_combat::components::ActorIdentity,
        Option<&HeldItem>,
        bevy::prelude::Has<ambition_characters::brain::AssignedBrain>,
    )>,
) {
    for dismount in dismounts.read() {
        let Ok((config, policy, identity, held_item, brain_is_assigned)) =
            riders.get(dismount.rider)
        else {
            continue;
        };
        // An authored boss keeps its pattern and a match seat keeps the brain
        // its match chose (a human seat's passive placeholder included):
        // neither is kit-derived, so neither is rebuilt from a kit.
        if brain_is_assigned {
            continue;
        }
        // Rebuild only the brain. Dismounting does not change identity,
        // equipment, or the repertoire derived from them.
        let brain = ambition_platformer2d_actor_spawn::brain_builders::dismounted_rider_brain(
            config,
            &policy.0,
            identity,
            held_item.map(|item| &item.spec),
        );
        commands.entity(dismount.rider).insert(brain);
    }
}

#[cfg(test)]
mod an_assigned_brain_is_kept_and_any_other_rider_gets_one_back {
    use super::*;
    use ambition_characters::brain::{Brain, BrainProfile, StateMachineCfg};
    use ambition_combat::actor_tuning::ActorTuning;
    use ambition_platformer2d_shared_tangle::body::MountDied;
    use bevy::prelude::*;

    /// The rider's config, policy and identity, spawned together as the
    /// cluster bundle would.
    fn rider_config() -> (
        ActorConfig,
        ambition_combat::actor_tuning::ActorPolicy,
        ambition_combat::components::ActorIdentity,
    ) {
        // ⭐ THE MATCH'S POLICY, which is what a smash seat carries: the duel
        // measured `template: Fighter` on the admiral's policy at the very tick
        // its `Brain` had already become a brute.
        let policy = ambition_combat::actor_tuning::ActorPolicy(BrainProfile {
            template: ambition_characters::brain::CharacterBrainTemplate::Fighter,
            ..Default::default()
        });
        let config = ActorConfig {
            tuning: ActorTuning::default(),
            brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                "smash_duelist_l9".into(),
            ),
            preserves_mirror_symmetry: false,
        };
        let identity =
            ambition_combat::components::ActorIdentity::new("seat_fighter#seat1", "Seat Fighter");
        (config, policy, identity)
    }

    fn fighter_brain() -> Brain {
        let cfg = ambition_characters::brain::fighter::FighterCfg::new(
            ambition_characters::brain::fighter::FighterBrainProfile::engine_default(9),
        );
        let state = ambition_characters::brain::fighter::FighterState::new(&cfg, 0xABCD_1234);
        Brain::StateMachine(StateMachineCfg::Fighter {
            cfg: Box::new(cfg),
            state: Box::new(state),
        })
    }

    /// Spawn a rider on a fighter brain, optionally with that brain ASSIGNED,
    /// announce that its mount died, run the rebuild once, and report the brain
    /// label the rider is left holding.
    fn label_after_dismount(assigned: bool) -> &'static str {
        let mut app = App::new();
        app.add_message::<MountDied>();
        app.add_systems(Update, rebuild_dismounted_rider_brains);

        let mut rider =
            app.world_mut()
                .spawn((rider_config(), fighter_brain()));
        if assigned {
            rider.insert(ambition_characters::brain::AssignedBrain);
        }
        let rider = rider.id();
        let mount = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(MountDied { mount, rider });
        app.update();

        app.world().entity(rider).get::<Brain>().expect("the rider still has a brain").label()
    }

    /// A rider whose brain was assigned keeps it when its mount dies.
    ///
    /// The case this came from: a seated `npc_pirate_admiral` called its shark
    /// in a mirror duel, the shark died, and the seat ran a `melee_brute` for
    /// the rest of the bout while its policy still said `Fighter`.
    ///
    /// The edit that makes this false is deleting the assigned-brain skip in
    /// [`rebuild_dismounted_rider_brains`]; it then fails naming `melee_brute`.
    #[test]
    fn a_seated_fighter_that_loses_its_mount_is_still_a_fighter() {
        assert_eq!(
            label_after_dismount(true),
            "fighter",
            "an assigned brain is its owner's decision: a brain derived from \
             the rider's kit is a different character for the rest of the match"
        );
    }

    /// Every other rider still gets a brain back. This is the arm that stops
    /// the one above from passing on a rebuild that never runs.
    ///
    /// An earlier skip keyed on a component nothing in production constructed,
    /// so every rider was skipped and a fallen raider lost the ranged brain
    /// that keeps its gun live, while a unit arm with a hand-built fixture
    /// passed. The app-level
    /// `a_dead_mount_rebuilds_its_riders_brain_through_the_real_schedule`
    /// caught that; this is its cheap local echo.
    #[test]
    fn an_unseated_rider_still_gets_a_brain_back() {
        assert_eq!(
            label_after_dismount(false),
            "melee_brute",
            "a rider whose brain nobody assigned is what this builder is for; \
             if this says `fighter`, the rebuild is not running and the arm \
             beside it proves nothing. The two arms differ only in \
             `AssignedBrain` and start on the same brain."
        );
    }

    /// A rider whose repertoire baseline is absent keeps the repertoire it has.
    ///
    /// Defaulting the baseline instead would rebuild the live `ActionSet` from an
    /// empty one, which then falls through `melee.is_none()` into the ruleset's
    /// provoked swipe — so a missing baseline disarms the body and re-arms it
    /// with somebody else's weapon. The brain half still runs: it is chosen from
    /// the config and the held item and reads no baseline.
    #[test]
    fn a_rider_with_no_baseline_is_not_handed_an_empty_one() {
        let mut app = App::new();
        app.add_message::<MountDied>();
        app.add_systems(Update, rebuild_dismounted_rider_brains);

        let live = ambition_characters::brain::ActionSet {
            melee: Some(ambition_characters::brain::MeleeActionSpec::Swipe(
                ambition_characters::brain::SwipeSpec {
                    windup_s: 0.2,
                    active_s: 0.1,
                    recover_s: 0.2,
                    damage: 4,
                    reach_px: 44.0,
                    half_height_px: ambition_characters::brain::action_set::SWING_HALF_HEIGHT_PX,
                    armored: false,
                },
            )),
            ..Default::default()
        };
        // A rider carrying a live repertoire and NO baseline to rebuild from.
        let rider = app
            .world_mut()
            .spawn((rider_config(), live.clone(), fighter_brain()))
            .id();
        let mount = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(MountDied { mount, rider });
        app.update();

        let after = app
            .world()
            .entity(rider)
            .get::<ambition_characters::brain::ActionSet>()
            .expect("the rider still has a repertoire");
        assert_eq!(
            after.melee, live.melee,
            "a dismount rebuilt this rider's repertoire from an INVENTED empty \
             baseline and took its swing away; a body whose baseline is absent \
             must be left holding what it had"
        );
        // AND THE BRAIN STILL COMES BACK, or the arm above passes by the system
        // having skipped the rider entirely — which is the same rebuild-never-ran
        // failure `an_unseated_rider_still_gets_a_brain_back` exists to catch.
        assert_eq!(
            app.world()
                .entity(rider)
                .get::<Brain>()
                .expect("the rider still has a brain")
                .label(),
            "melee_brute",
            "the repertoire was preserved by skipping the whole rebuild, so this \
             says nothing about the invention — the brain half must still run"
        );
    }
}
