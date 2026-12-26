//! Ambition input binding for portal generators.
//!
//! Translates the Ambition [`ControlFrame`] (and the nearest-interactable HUD
//! state) into the reusable portal intent messages ([`FirePortalGenerator`] /
//! [`TogglePortalGenerator`]). Portal core consumes only those intents and
//! never reads `ControlFrame`, so a replay or another input layer can drive a
//! generator by emitting the same messages.
//!
//! The gestures of a body that is a [`PortalGenerator`] (it holds the portal
//! gun):
//! - `Attack` (no Shield) → fire, aimed as every held item is
//!   (`ability_aim_world`: aim stick, else move stick, else facing, in the
//!   body's own frame);
//! - `Interact` (when no door / NPC claims it) → color toggle.
//!
//! Taking the gun up and putting it down are the ordinary held-item road's
//! (`Attack` over it, `Shield + Attack`), not this adapter's.

use ambition_platformer2d_core::ControlButton;
use bevy::prelude::*;

use ambition_characters::control::{ActorControl, DrivingParticipant, PlayerSlot, SlotControls};
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::markers::ControlledSubject;
use ambition_portal2d::{FirePortalGenerator, PortalGenerator, TogglePortalGenerator};
use ambition_platformer2d_interaction::InteractSelection;

/// Translate this frame's controller input into portal intents for each
/// driven body that is a generator. The fire comes from the body's own
/// `ActorControl`, as every held item's does, and the toggle from the body's
/// slot; a body whose locks take its actions away makes neither. Possess an actor holding the gun
/// and it fires from that actor, not the vacated home avatar. Runs in the
/// portal input set so the core fire and toggle see the intents in the same
/// frame.
pub fn portal_input_adapter_system(
    // What each body's Interact press is selected for (interaction I1).
    selection: Option<Res<InteractSelection>>,
    controlled: Res<ControlledSubject>,
    // The controller's slot frame (the sanctioned per-slot input source).
    slots: Res<SlotControls>,
    // A producer cannot know whether its action will be accepted (the fire is
    // refused for an inactive generator), so it does not spend the press.
    holders: Query<
        (
            Option<&DrivingParticipant>,
            &BodyKinematics,
            &ActorControl,
            &ResolvedMotionFrame,
            Option<&ambition_platformer2d_core::DepthPlane>,
        ),
        With<PortalGenerator>,
    >,
    locks: ambition_combat::attack_support::ActionLocks,
    // The seated half of the driven population: the union `DrivenBodies`
    // names, written out here because that `SystemParam` is the actor crate's.
    driven_seats: Query<
        (
            Entity,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        ),
        With<DrivingParticipant>,
    >,
    mut fire: MessageWriter<FirePortalGenerator>,
    mut toggle: MessageWriter<TogglePortalGenerator>,
) {
    // Every driven body makes its own gestures, and each gesture names its
    // body, so a couch's second seat can fire and toggle its own gun.
    let mut subjects: Vec<Entity> = Vec::new();
    if let Some(subject) = controlled.0 {
        subjects.push(subject);
    }
    // Ordered by stable identity, never by query order: a resimulation must
    // produce these gestures in the same sequence (ADR 0023).
    let mut seated: Vec<(Option<String>, Entity)> = driven_seats
        .iter()
        .map(|(entity, sim)| (sim.map(|id| id.as_str().to_string()), entity))
        .collect();
    seated.sort();
    for (_, entity) in seated {
        if !subjects.contains(&entity) {
            subjects.push(entity);
        }
    }
    for subject in subjects {
        let Ok((driver, kin, acting, frame, plane)) = holders.get(subject) else {
            continue;
        };
        if locks.locked(subject) {
            continue;
        }
        // The gun is not fired from inside a vehicle.
        if plane.is_some_and(|plane| !plane.is_playable()) {
            continue;
        }
        let slot = driver.map_or(PlayerSlot::PRIMARY, |driver| driver.0);
        let control = slots.get(slot);
        // Color toggle: Interact, but only when the press is selected for
        // nothing else (a body, a switch, a chest, a door, boarding or
        // getting off a mount). THIS body's selection, from gameplay, not
        // the prompt's: a composition without the prompt toggles the same way.
        //
        // The toggle takes only a fresh Interact edge, never the buffered
        // press an Up door shortcut also fills. The generator answers
        // (`PortalGeneratorToggled`), and `spend_accepted_toggle_presses`
        // spends the press only for a toggle that turned the generator, so a
        // refused toggle leaves it to the interaction road.
        if control.pressed(ControlButton::INTERACT) {
            let claimed = selection.as_deref().is_some_and(|selection| selection.of(subject).is_some());
            if !claimed {
                toggle.write(TogglePortalGenerator { body: subject });
            }
        }
        // Plain Attack fires. `Shield + Attack` is the held-item road's: it
        // puts the gun down.
        //
        // The press is spent for a fire at the seam that accepts it,
        // `resolve_portal_fire_intent`, after the generator answers (it refuses
        // one that is not `active`). The gun is a held item with no verb, so
        // the body has no swing for the press to reach either way.
        if acting.0.melee_pressed() && !acting.0.shield_held() {
            fire.write(FirePortalGenerator {
                aim: ambition_held_items::ability_aim_world(&acting.0, kin.facing, frame.down()),
                body: subject,
            });
        }
    }
}

/// Spend the buffered Interact press of each body whose generator turned.
///
/// The toggle's tap fills the body's interact buffer like any tap. Left
/// there, the same tap could open a door or a conversation a few ticks later
/// when the body walks into one, so the toggle that accepted it spends it. A
/// refused toggle (no generator, or one switched off) leaves the press.
pub fn spend_accepted_toggle_presses(
    mut answers: ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_portal2d::PortalGeneratorToggled>,
    mut acting: ambition_characters::control::ActingParticipant,
) {
    for answer in answers.read() {
        if answer.outcome == ambition_portal2d::PortalToggleOutcome::Toggled {
            acting.consume_interact(answer.body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body driving the gun, with the Attack press on its slot and on its
    /// brain-resolved frame, as a real press arrives: the slot carries the device
    /// gesture and `ActorControl` carries what the body will act on.
    fn app_with_holder(holding: bool) -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<FirePortalGenerator>();
        app.add_message::<TogglePortalGenerator>();

        let mut slots = SlotControls::default();
        let mut frame = ambition_platformer2d_core::ControlFrame::default();
        frame.set_pressed(ControlButton::ATTACK, true);
        slots.set(PlayerSlot::PRIMARY, frame);
        app.insert_resource(slots);

        let mut control = ActorControl::default();
        control.0.set_melee_pressed(true);
        let mut body = app.world_mut().spawn((
            DrivingParticipant(PlayerSlot::PRIMARY),
            BodyKinematics::default(),
            ResolvedMotionFrame::default(),
            control,
        ));
        if holding {
            body.insert(PortalGenerator::default());
        }
        let body = body.id();
        app.insert_resource(ControlledSubject(Some(body)));
        // The composed path, not the adapter alone: the adapter only produces
        // intents, and the system that accepts the action spends the press.
        app.add_message::<ambition_portal2d::PortalFireIntent>();
        app.add_systems(
            Update,
            (
                portal_input_adapter_system,
                super::super::fire_adapter::resolve_portal_fire_intent,
            )
                .chain(),
        );
        (app, body)
    }

    fn melee_still_pressed(app: &App, body: Entity) -> bool {
        app.world()
            .get::<ActorControl>(body)
            .unwrap()
            .0
            .melee_pressed()
    }

    /// The gun answers the press, so the jab must not.
    ///
    /// This runs the adapter and the resolver, because the press is spent
    /// where the fire is accepted: a refused action cannot eat the press.
    #[test]
    fn firing_the_gun_spends_the_attack_press() {
        let (mut app, body) = app_with_holder(true);
        app.update();
        assert_eq!(
            app.world()
                .resource::<Messages<FirePortalGenerator>>()
                .iter_current_update_messages()
                .count(),
            1,
            "holding the gun, Attack fires it"
        );
        assert!(
            !melee_still_pressed(&app, body),
            "⛔ the press survived the shot, so the wearer's jab answers it too"
        );
    }

    /// The negative control. Attack while holding no gun fires nothing, and
    /// the press belongs to the body (its jab, or a pickup).
    #[test]
    fn attacking_with_no_gun_leaves_the_press_for_the_body() {
        let (mut app, body) = app_with_holder(false);
        app.update();
        assert_eq!(
            app.world()
                .resource::<Messages<FirePortalGenerator>>()
                .iter_current_update_messages()
                .count(),
            0,
            "with no gun, Attack fires nothing"
        );
        assert!(
            melee_still_pressed(&app, body),
            "⛔ a body that is no generator must keep its press"
        );
    }

    /// Two seats, two guns, two portals, from one tick's presses.
    ///
    /// Every gun gesture names its body. Without that, the resolver would have to
    /// guess whose press it was, or fire one shot per body for one press.
    #[test]
    fn two_driven_bodies_each_fire_their_own_portal_gun() {
        let mut app = App::new();
        app.add_message::<FirePortalGenerator>();
        app.add_message::<TogglePortalGenerator>();
        app.add_message::<ambition_portal2d::PortalFireIntent>();
        app.insert_resource(ControlledSubject(None));

        let mut slots = SlotControls::default();
        let mut frame = ambition_platformer2d_core::ControlFrame::default();
        frame.set_pressed(ControlButton::ATTACK, true);
        slots.set(PlayerSlot::PRIMARY, frame);
        slots.set(PlayerSlot(1), frame);
        app.insert_resource(slots);

        let seated = |app: &mut App, slot: u8, sim: &str, x: f32| -> Entity {
            let mut control = ActorControl::default();
            control.0.set_melee_pressed(true);
            app.world_mut()
                .spawn((
                    DrivingParticipant(PlayerSlot(slot)),
                    BodyKinematics {
                        pos: Vec2::new(x, 0.0),
                        facing: 1.0,
                        ..BodyKinematics::default()
                    },
                    control,
                    ResolvedMotionFrame::default(),
                    PortalGenerator::default(),
                    ambition_platformer2d_shared_tangle::sim_id::SimId::placement(sim),
                ))
                .id()
        };
        let _a = seated(&mut app, 0, "seat_a", 100.0);
        let _b = seated(&mut app, 1, "seat_b", 900.0);

        app.add_systems(
            Update,
            (
                portal_input_adapter_system,
                super::super::fire_adapter::resolve_portal_fire_intent,
            )
                .chain(),
        );
        app.update();

        let world = app.world_mut();
        let mut cursor = world
            .resource_mut::<bevy::prelude::Messages<ambition_portal2d::PortalFireIntent>>()
            .get_cursor();
        let world = app.world();
        let origins: Vec<f32> = cursor
            .read(world.resource::<bevy::prelude::Messages<ambition_portal2d::PortalFireIntent>>())
            .map(|intent| intent.origin.x)
            .collect();
        assert_eq!(
            origins.len(),
            2,
            "two seats each pressed Attack holding an active gun; got {origins:?}"
        );
        // Each shot leaves its own body. Both intents could come from one body if
        // the resolver re-derived the firer.
        assert!(
            origins.contains(&100.0) && origins.contains(&900.0),
            "each shot must originate at its own firer: {origins:?}"
        );
    }

    /// An Interact tap with nothing selected: the generator answers, and only
    /// a toggle that turned it spends the tap's buffered press.
    #[test]
    fn an_accepted_toggle_spends_the_press_and_a_refused_one_keeps_it() {
        use ambition_characters::control::SlotInteractionState;
        use ambition_portal2d::{PortalGeneratorToggled, PortalToggleOutcome};

        let run = |active: bool| -> (bool, Vec<PortalToggleOutcome>, bool) {
            let mut app = App::new();
            app.add_message::<FirePortalGenerator>();
            app.add_message::<TogglePortalGenerator>();
            app.add_message::<PortalGeneratorToggled>();
            let mut slots = SlotControls::default();
            let mut frame = ambition_platformer2d_core::ControlFrame::default();
            frame.set_pressed(ControlButton::INTERACT, true);
            slots.set(PlayerSlot::PRIMARY, frame);
            app.insert_resource(slots);
            // The tap's buffer, as input fills it.
            let mut gestures = SlotInteractionState::default();
            gestures.get_mut(PlayerSlot::PRIMARY).expect("primary slot").interact_buffer_timer = 0.15;
            app.insert_resource(gestures);
            let generator = PortalGenerator { active, ..PortalGenerator::default() };
            let before = generator.next_color;
            let body = app
                .world_mut()
                .spawn((DrivingParticipant(PlayerSlot::PRIMARY), BodyKinematics::default(), ActorControl::default(), ResolvedMotionFrame::default(), generator))
                .id();
            app.insert_resource(ControlledSubject(Some(body)));
            app.add_systems(
                Update,
                (portal_input_adapter_system, ambition_portal2d::portal_toggle_system, spend_accepted_toggle_presses)
                    .chain(),
            );
            app.update();
            let turned = app.world().get::<PortalGenerator>(body).unwrap().next_color != before;
            let world = app.world();
            let messages = world.resource::<Messages<PortalGeneratorToggled>>();
            let outcomes = messages.iter_current_update_messages().map(|answer| answer.outcome).collect();
            let kept = world.resource::<SlotInteractionState>().get(PlayerSlot::PRIMARY).buffered();
            (turned, outcomes, kept)
        };

        assert_eq!(run(true), (true, vec![PortalToggleOutcome::Toggled], false), "an accepted toggle spends its press");
        assert_eq!(run(false), (false, vec![PortalToggleOutcome::Inactive], true), "a refused toggle keeps its press");
    }

}
