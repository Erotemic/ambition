//! Held-item pickup/throw tests: axe melee grant + restore, gun-sword/fireball
//! ranged swap, attack-press consume, and thrown-item gravity settling.

use super::*;
// ⚠ Not re-exported by the parent any more: the axe/javelin ROWS moved into
// `ambition_characters`, so this file is the only remaining user of these types.
use ambition_characters::brain::{ActionSet, MeleeActionSpec, SwipeSpec};
use ambition_characters::actor::attack_gesture::{
    AttackGestureState, AttackGestureTuning, ResolvedAttackGesture,
};
use ambition_combat::moveset::{ActorMoveset, MovePlayback};
use ambition_entity_catalog::{
    ClipBinding, MoveGates, MoveSpec, MoveWindow, MovesetContract, WindowTag,
};
use ambition_platformer2d_core::{BodyBaseSize, ControlFrame};
use ambition_platformer2d_shared_tangle::markers::{PlayerEntity, PrimaryPlayer};
use std::collections::BTreeMap;

fn spawn_player(app: &mut App, pos: Vec2) -> Entity {
    let entity = app
        .world_mut()
        .spawn((
            PlayerEntity,
            PrimaryPlayer,
            BodyKinematics { material: Default::default(),
                pos,
                vel: Vec2::ZERO,
                canonical_size: Vec2::new(24.0, 40.0),
                facing: 1.0,
            },
            BodyBaseSize {
                base_size: Vec2::new(24.0, 40.0),
            },
            ActionSet::default(),
            ambition_characters::brain::action_set::IdentityKit::default(),
            ambition_combat::moveset::ActorMoveset::default(),
            ambition_characters::control::ActorControl::default(),
            // `fire_held_ranged_system` reads the resolved frame (ADR 0024).
            ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
        ))
        .id();
    // `fire_held_ranged_system` keys on the controlled subject; in tests the
    // spawned player IS the controlled body.
    app.insert_resource(
        ambition_platformer2d_shared_tangle::markers::ControlledSubject(Some(entity)),
    );
    entity
}

/// How many items are lying IN THE WORLD.
///
/// not `query::<&GroundItem>().count()`. A picked-up item keeps its entity now
/// — it records [`ItemCustody::Held`] instead of being despawned — so counting
/// components answers "how many item objects exist", which was never the
/// question these tests were asking.
fn items_in_world(app: &mut App) -> usize {
    let mut q = app.world_mut().query::<(&GroundItem, &ItemCustody)>();
    q.iter(app.world())
        .filter(|(_, custody)| custody.in_world())
        .count()
}

/// Stamp the body-facing semantic control frame directly. Production reaches
/// this state through `SlotControls -> DrivingParticipant -> ActorControl`; pickup and
/// held-item mechanics consume only the body-facing end of that seam.
fn set_control(app: &mut App, player: Entity, attack: bool, shield: bool) {
    let mut control = app
        .world_mut()
        .get_mut::<ambition_characters::control::ActorControl>(player)
        .unwrap();
    control.0.melee_pressed = attack;
    control.0.shield_held = shield;
}

// ---------------------------------------------------------------------------: a held weapon
// owns the Attack press.
//
// still use my normal jab attack. Holding an item should reroute normal attack
// actions to the item action."
//
// The probe drives the REAL chain — pickup → gesture resolution → move trigger →
// the item's own fire system — and asserts BOTH halves of the press: what the
// item did, and what the wearer's own moveset did. A test that watched only the
// bolt would be green in both worlds, because the bolt was never the broken
// half.
// ---------------------------------------------------------------------------

/// One timeline named `id`, gated to `grounded` when the gate is authored.
fn timeline(id: &str, grounded: Option<bool>) -> MoveSpec {
    MoveSpec {
        display_name: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None,
        id: id.to_string(),
        clip: ClipBinding {
            clip: id.to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.4,
        events: vec![],
        windows: vec![MoveWindow {
            start_s: 0.1,
            end_s: 0.2,
            tag: WindowTag::Active,
            volumes: vec![],
            sustain_effect: None,
            motion_scale: 1.0,
        }],
        gates: MoveGates {
            grounded,
            ..Default::default()
        },
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
        repeat: None,
        flow: None,
        source_motion: None,
    }
}

/// A wearer whose own repertoire answers Attack on the ground AND in the air.
///
/// the aerial verb is the poison, and it is the direction the ranged
/// precedent (`revoke_host_owned_ranged`) says shipped broken once already: a
/// guard that took `attack` and left `attack_air` gives the jab straight back
/// the moment the wearer leaves the ground.
fn jab_and_air_jab() -> MovesetContract {
    MovesetContract {
        verbs: BTreeMap::from([
            ("attack".to_string(), "jab".to_string()),
            ("attack_air".to_string(), "air_jab".to_string()),
        ]),
        moves: vec![
            timeline("jab", Some(true)),
            timeline("air_jab", Some(false)),
        ],
    }
}

/// Give a spawned body everything the move runtime reads, plus a moveset.
fn with_moveset(app: &mut App, body: Entity, moveset: MovesetContract, on_ground: bool) {
    app.world_mut().entity_mut(body).insert((
        ActorMoveset(moveset),
        AttackGestureState::default(),
        AttackGestureTuning::default(),
        ResolvedAttackGesture::default(),
        ambition_platformer2d_core::BodyGroundState {
            head_contact: false,
            on_ground,
            ..Default::default()
        },
    ));
}

/// Every `Ranged` request the held-fire system wrote this update, as
/// `(actor, spec)`. The held-shot path used to spawn its own entity here; the
/// fold makes a press the same request a brain's ranged action is, and the
/// projectile spawner downstream (not under test here) does the rest.
fn ranged_fires(
    app: &mut App,
) -> Vec<(
    Entity,
    ambition_characters::brain::action_set::RangedActionSpec,
)> {
    app.world()
        .resource::<bevy::ecs::message::Messages<ambition_characters::brain::ActorActionMessage>>()
        .iter_current_update_messages()
        .filter_map(|msg| match &msg.request {
            ambition_characters::brain::action_set::ActionRequest::Ranged { spec, .. } => {
                Some((msg.actor, spec.clone()))
            }
            _ => None,
        })
        .collect()
}
/// Press Attack while holding `spec`, and report BOTH claimants of that press:
/// the number of item bolts fired, and the move the body ended up playing
/// (`None` when nothing did).
fn attack_while_holding(
    spec: HeldItemSpec,
    on_ground: bool,
) -> (usize, Option<std::sync::Arc<MoveSpec>>) {
    let mut app = App::new();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.insert_resource(ControlFrame::default());
    app.add_systems(
        Update,
        (
            pickup_held_item_system,
            throw_held_item_system,
            ambition_combat::moveset::resolve_attack_gestures,
            ambition_combat::moveset::trigger_moveset_moves,
            fire_held_ranged_system,
        )
            .chain(),
    );
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    with_moveset(&mut app, player, jab_and_air_jab(), on_ground);
    app.world_mut().spawn(GroundItem::released(spec, Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));

    // Tick 1: the press is spent picking the weapon up (and is consumed, so it
    // cannot also fire it) — the same contract `pickup_consumes_the_attack_press`
    // pins.
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "the weapon should be in hand before the press under test"
    );

    // Tick 2: a plain Attack while holding it. THIS is the press in question.
    set_control(&mut app, player, true, false);
    app.update();

    let bolts = ranged_fires(&mut app).len();
    let played = app
        .world()
        .get::<MovePlayback>(player)
        .map(|pb| pb.spec.clone());
    (bolts, played)
}

/// The move id a body ended up playing, for a legible failure message.
fn played_id(played: &Option<std::sync::Arc<MoveSpec>>) -> Option<&str> {
    played.as_ref().map(|m| m.id.as_str())
}

/// A plain Attack with the gun-sword shoots, and does NOT also jab.
#[test]
fn the_gunsword_owns_the_attack_press_on_the_ground() {
    let (bolts, played) = attack_while_holding(gunsword_spec(), true);
    assert_eq!(bolts, 1, "the gun-sword fires exactly one bolt");
    assert_eq!(
        played_id(&played),
        None,
        "the wearer's own moveset must not ALSO answer a press the held weapon owns"
    );
}

/// The same, AIRBORNE — the direction a base-verb-only guard hands back.
#[test]
fn the_gunsword_owns_the_attack_press_in_the_air() {
    let (bolts, played) = attack_while_holding(gunsword_spec(), false);
    assert_eq!(bolts, 1, "the gun-sword fires in the air too");
    assert_eq!(
        played_id(&played),
        None,
        "an airborne wearer's `attack_air` must not answer the press either"
    );
}

/// A pure throwable: the throw is the item action, and the jab must not ride
/// along with it.
#[test]
fn a_thrown_item_owns_the_attack_press_too() {
    let (_, played) = attack_while_holding(javelin_spec(), true);
    assert_eq!(
        played_id(&played),
        None,
        "throwing the javelin is the whole of that press"
    );
}

/// An item that authors its OWN melee answers with THAT swing, not with the wearer's jab and
/// not with silence.
///
/// asserted on the swing's DAMAGE, not on a move id: the wearer's fixture jab
/// carries no hit volume at all, so a swing that lands the axe's authored 3 is
/// the axe's and could not be the wearer's under any renaming.
#[test]
fn a_melee_item_answers_the_attack_press_with_its_own_swing() {
    let (_, played) = attack_while_holding(axe_spec(), true);
    let swing = played.expect("holding a weapon that swings must still answer Attack");
    let damage: Vec<i32> = swing
        .windows
        .iter()
        .flat_map(|w| w.volumes.iter().map(|v| v.damage))
        .collect();
    assert_eq!(
        damage,
        vec![3],
        "the swing that answered is the AXE's (damage 3), not the wearer's own \
         volume-less jab — it played {:?}",
        swing.id
    );
}

#[test]
fn attack_picks_up_axe_and_grants_its_swing_then_throw_restores() {
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system));
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    // An axe on the ground, overlapping the player.
    app.world_mut().spawn(GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));
    // Player starts with no melee.
    assert!(app
        .world()
        .get::<ActionSet>(player)
        .unwrap()
        .melee
        .is_none());

    // Attack (no shield) → pick up the axe.
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "player should be holding the axe"
    );
    assert!(
        app.world()
            .get::<ActionSet>(player)
            .unwrap()
            .melee
            .is_some(),
        "the axe should grant its melee swing"
    );
    assert_eq!(
        items_in_world(&mut app),
        0,
        "the picked-up axe should leave the ground"
    );

    // Shield + Attack → throw it back onto the ground.
    set_control(&mut app, player, true, true);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_none(),
        "throwing should empty the player's hands"
    );
    assert!(
        app.world()
            .get::<ActionSet>(player)
            .unwrap()
            .melee
            .is_none(),
        "throwing should restore the original (empty) action set"
    );
    assert_eq!(
        items_in_world(&mut app),
        1,
        "the thrown axe should be back on the ground"
    );
}

#[test]
fn gunsword_pickup_swaps_to_ranged_and_attack_fires_a_bolt() {
    let mut app = App::new();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, fire_held_ranged_system));
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    // Give the player a melee swing of its own so we can see it get cleared.
    // It is the IDENTITY's, because the live set is derived from it.
    let own_swing = Some(MeleeActionSpec::Swipe(SwipeSpec {
        windup_s: 0.1,
        active_s: 0.1,
        recover_s: 0.1,
        damage: 1,
        reach_px: 32.0,
        armored: false,
    }));
    app.world_mut()
        .get_mut::<ambition_characters::brain::action_set::IdentityKit>(player)
        .unwrap()
        .action_set
        .melee = own_swing.clone();
    app.world_mut().get_mut::<ActionSet>(player).unwrap().melee = own_swing;
    app.world_mut().spawn(GroundItem::released(gunsword_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));

    // Attack picks up the gun-sword (commands flush after the tick, so the
    // fire system can't also fire on this same press).
    set_control(&mut app, player, true, false);
    app.update();
    let actions = app.world().get::<ActionSet>(player).unwrap();
    assert!(
        actions.melee.is_none(),
        "the gun-sword should REPLACE (clear) the player's melee swing"
    );
    assert!(
        actions.ranged.is_some(),
        "the gun-sword should grant its ranged bolt"
    );

    // A second Attack while holding it fires exactly one laser bolt.
    set_control(&mut app, player, true, false);
    app.update();
    let bolts = ranged_fires(&mut app).len();
    assert_eq!(
        bolts, 1,
        "Attack while holding the gun-sword fires one laser bolt"
    );
}

#[test]
fn pickup_consumes_the_attack_press() {
    // Picking an item up must EAT the body-semantic Attack edge, so the same
    // edge does NOT also fire the just-equipped item this frame.
    let mut app = App::new();
    app.add_systems(Update, pickup_held_item_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    app.world_mut().spawn(GroundItem::released(gunsword_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "the item should be picked up"
    );
    assert!(
        !app.world()
            .get::<ambition_characters::control::ActorControl>(player)
            .unwrap()
            .0
            .melee_pressed,
        "pickup must spend the body-semantic attack edge so the same press \
         cannot also fire the just-equipped item (throw/fire/portal gun)"
    );
}

/// Fork E — pickup/throw are SUBJECT-generic: they act on the `ControlledSubject`
/// (the body you drive), not a `PrimaryPlayer` marker. A controlled body carrying
/// NEITHER `PlayerEntity` NOR `PrimaryPlayer` (the shape a possessed actor takes)
/// still picks the item up and OWNS it. Pins "inventory ownership is explicit
/// (the controlled body), not accidental primary-player".
#[test]
fn pickup_targets_the_controlled_subject_not_a_primary_player_marker() {
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system));
    // A driven body with NO PlayerEntity / PrimaryPlayer — just
    // the body-generic control + kinematics + action set.
    let body = app
        .world_mut()
        .spawn((
            BodyKinematics { material: Default::default(),
                pos: Vec2::new(100.0, 100.0),
                vel: Vec2::ZERO,
                canonical_size: Vec2::new(24.0, 40.0),
                facing: 1.0,
            },
            ActionSet::default(),
            ambition_characters::brain::action_set::IdentityKit::default(),
            ambition_combat::moveset::ActorMoveset::default(),
            ambition_characters::control::ActorControl::default(),
        ))
        .id();
    app.insert_resource(
        ambition_platformer2d_shared_tangle::markers::ControlledSubject(Some(body)),
    );
    app.world_mut().spawn(GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));
    // Drive an Attack on the body's own semantic control frame.
    app.world_mut()
        .get_mut::<ambition_characters::control::ActorControl>(body)
        .unwrap()
        .0
        .melee_pressed = true;
    app.update();
    assert!(
        app.world().get::<HeldItem>(body).is_some(),
        "the controlled body (no PrimaryPlayer marker) picks the item up and owns it"
    );
    assert!(
        app.world().get::<ActionSet>(body).unwrap().melee.is_some(),
        "the axe grants its swing to the controlled body"
    );
}

#[test]
fn fireball_shot_is_authored_to_burst_unlike_a_plain_bolt() {
    use ambition_characters::brain::action_set::{FIREBALL_SPLASH_HALF, GAUNTLET_FIREBALL_VISUAL};
    let mut app = App::new();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, fire_held_ranged_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    let spec = ambition_characters::brain::held_item_by_id(FIREBALL_ID).unwrap();
    app.world_mut()
        .entity_mut(player)
        .insert(HeldItem::stored(spec));
    set_control(&mut app, player, true, false);
    app.update();
    let fires = ranged_fires(&mut app);
    assert_eq!(fires.len(), 1, "Attack fires one fireball");
    let flight = fires[0].1.flight.expect("the fireball authors its flight");
    assert_eq!(
        flight.splash_half_extent, FIREBALL_SPLASH_HALF,
        "the fireball is authored to burst where it lands"
    );
    assert_eq!(
        fires[0].1.visual.as_deref(),
        Some(GAUNTLET_FIREBALL_VISUAL),
        "the fireball keeps its own look, not the energy ball"
    );
}

/// The flight every hand-fired held shot has always had — a 24 x 18 body that
/// flies 1600 px — is authored ONCE on the item specs, not gated inside a
/// second projectile stepper. Both held weapons carry it; the range is the
/// lifetime times the speed, so a faster bolt does not fly further.
#[test]
fn held_shots_fly_the_authored_range_with_the_authored_body() {
    use ambition_characters::brain::action_set::{held_shot_flight, HELD_SHOT_MAX_RANGE};
    for (item, speed) in [("gun_sword", 500.0), (FIREBALL_ID, 440.0)] {
        let spec = ambition_characters::brain::held_item_by_id(item).unwrap();
        let ranged = spec.ranged.expect("a ranged held item");
        let flight = ranged.flight.expect("held shots author their flight");
        assert_eq!(
            flight.half_extent,
            Vec2::new(12.0, 9.0),
            "{item}: the held-shot body"
        );
        assert!(
            (flight.max_lifetime * ranged.speed() - HELD_SHOT_MAX_RANGE).abs() < 1.0e-3,
            "{item}: lifetime x speed is the authored range"
        );
        assert_eq!(flight.max_lifetime, held_shot_flight(speed).max_lifetime);
    }
}

#[test]
fn a_plain_ranged_bolt_does_not_burst() {
    let mut app = App::new();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, fire_held_ranged_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    app.world_mut()
        .entity_mut(player)
        .insert(HeldItem::stored(gunsword_spec()));
    set_control(&mut app, player, true, false);
    app.update();
    let fires = ranged_fires(&mut app);
    let splash = fires
        .first()
        .and_then(|(_, spec)| spec.flight.map(|f| f.splash_half_extent));
    assert_eq!(splash, Some(0.0), "the gun-sword bolt does not burst");
}

/// A held weapon fired from the HAND carries the weapon's own recoil: recoil
/// belongs to the weapon, not to the character who first carried it (Q40).
/// The gun-sword authors 380, so a player who fires it gets 380, as the
/// Pirate does.
#[test]
fn a_hand_fired_held_shot_carries_the_weapons_recoil() {
    let mut app = App::new();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, fire_held_ranged_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    app.world_mut()
        .entity_mut(player)
        .insert(HeldItem::stored(gunsword_spec()));
    set_control(&mut app, player, true, false);
    app.update();
    let fires = ranged_fires(&mut app);
    let discharge = fires[0]
        .1
        .discharge
        .clone()
        .expect("the fold always names a discharge");
    let authored = gunsword_spec()
        .ranged
        .and_then(|ranged| ranged.discharge)
        .expect("the gun-sword authors its discharge")
        .recoil;
    assert!(authored > 0.0, "premise: the gun-sword authors a recoil");
    assert_eq!(discharge.recoil, authored);
    assert_eq!(
        discharge.fire_sfx.as_deref(),
        Some("weapon.lasersword.fire"),
        "the cue is still the weapon's own"
    );
}

#[test]
fn thrown_item_arcs_and_settles_on_the_floor() {
    let mut app = App::new();
    let blocks = vec![ae::Block::solid(
        "floor",
        Vec2::new(0.0, 380.0),
        Vec2::new(400.0, 20.0),
    )];
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "phys",
            Vec2::new(400.0, 400.0),
            Vec2::new(200.0, 360.0),
            blocks,
        )),
    );
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, ground_item_physics);
    let item = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(120.0, -200.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    for _ in 0..120 {
        app.update();
    }
    let g = app.world().get::<BodyKinematics>(item).unwrap();
    assert_eq!(
        g.vel,
        Vec2::ZERO,
        "thrown item should settle, vel={:?}",
        g.vel
    );
    assert!(
        g.pos.y < 380.0 && g.pos.y > 300.0 && g.pos.x > 200.0,
        "settled near the floor and moved forward, pos={:?}",
        g.pos
    );
}

#[test]
fn javelin_is_thrown_on_plain_attack_use() {
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system));
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    app.world_mut().spawn(GroundItem::released(javelin_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));

    // First Attack picks up the javelin (commands flush after the tick, so
    // the throw system can't also fire this frame).
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "javelin should be picked up first"
    );

    // A second plain Attack (no shield) *uses* the javelin — which throws
    // it, since it has no melee/ranged verb of its own.
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_none(),
        "using the javelin should throw it and empty the hands"
    );
    assert_eq!(
        items_in_world(&mut app),
        1,
        "the thrown javelin should be on the ground"
    );
}

/// THE ITEM YOU THROW IS THE ITEM YOU PICKED UP.
///
/// The invariant: a custody change moves an item between world and hand without
/// destroying it, so its identity — the `SimId` an authored ground item is
/// stamped with by the construction executor — survives world → held → world.
///
/// asserted on the ENTITY and the `SimId` together, because either alone is
/// weak: an entity id can be recycled, and a `SimId` can be re-minted with the
/// same spelling. Both surviving means nothing was recreated.
///
/// and it asserts the item was genuinely OUT of the world in between.
///
/// Falsified by restoring the old pair (despawn at pickup, a new spawn
/// at throw): the entity lookup fails outright.
#[test]
fn a_thrown_item_is_the_same_object_that_was_picked_up() {
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system));
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    // An AUTHORED item: the identity the construction executor gives an LDtk
    // ground item, which the old despawn-on-pickup destroyed.
    let authored = SimId::placement("Sandbox:GroundItem-0042");
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT),
            authored.clone(),
        ))
        .id();

    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "the axe is in hand"
    );
    assert_eq!(
        items_in_world(&mut app),
        0,
        "a carried axe is not also lying on the floor"
    );
    assert!(
        app.world()
            .get::<ItemCustody>(item)
            .is_some_and(|c| c.held_by(player)),
        "the SAME entity records who is carrying it"
    );

    set_control(&mut app, player, true, true);
    app.update();

    assert!(
        app.world().get::<HeldItem>(player).is_none(),
        "the throw empties the hand"
    );
    let custody = app
        .world()
        .get::<ItemCustody>(item)
        .expect("the thrown axe is the SAME entity, not a replacement");
    assert!(custody.in_world(), "and it is back in the world");
    assert_eq!(
        app.world().get::<SimId>(item),
        Some(&authored),
        "its authored identity survived the round trip"
    );
    assert_eq!(
        items_in_world(&mut app),
        1,
        "exactly one axe exists — the throw did not mint a second",
    );
}

/// ⭐ THE Z-DROP: `Grab` while holding lets the item go WHERE THE BODY STANDS,
/// with nothing added.
///
/// ⭐ THE ASSERTION IS A CONTRAST, because "the item is in the world with some
/// position" is true of a throw as well. The same fixture released by
/// `Shield + Attack` puts the axe AHEAD of the body and moving; released by
/// `Grab` it is at the body's own position and at rest. A test that only
/// checked custody would be green against a drop that secretly threw.
///
/// and the Grab press is SPENT here, for the reason the throw spends Attack: the
/// hand empties in `PlayerSimulation` and a later reader would find an empty
/// hand and hand the same press to a grab attempt.
#[test]
fn a_grab_press_while_holding_drops_the_item_where_the_body_stands() {
    const STANDING: Vec2 = Vec2::new(100.0, 100.0);

    let release = |grab: bool| {
        let mut app = App::new();
        app.insert_resource(ControlFrame::default());
        app.add_systems(Update, (pickup_held_item_system, throw_held_item_system));
        let player = spawn_player(&mut app, STANDING);
        let item = app
            .world_mut()
            .spawn(GroundItem::released(axe_spec(), STANDING, Vec2::ZERO, MINTED_ITEM_HALF_EXTENT))
            .id();

        set_control(&mut app, player, true, false);
        app.update();
        assert!(
            app.world().get::<HeldItem>(player).is_some(),
            "the axe is in hand before anything is released"
        );

        if grab {
            set_control(&mut app, player, false, false);
            app.world_mut()
                .get_mut::<ambition_characters::control::ActorControl>(player)
                .unwrap()
                .0
                .grab_pressed = true;
        } else {
            set_control(&mut app, player, true, true);
        }
        app.update();

        assert!(
            app.world().get::<HeldItem>(player).is_none(),
            "both roads empty the hand — the comparison below is about WHERE the \
             item went, not whether it was let go"
        );
        let ground = app
            .world()
            .get::<BodyKinematics>(item)
            .expect("the released axe is the same entity")
            .clone();
        let spent = !app
            .world()
            .get::<ambition_characters::control::ActorControl>(player)
            .unwrap()
            .0
            .grab_pressed;
        (ground.pos, ground.vel, spent)
    };

    let (thrown_pos, thrown_vel, _) = release(false);
    assert!(
        thrown_pos.x > STANDING.x && thrown_vel.length() > 0.0,
        "the throw road stopped putting the axe ahead of the body and moving, so \
         the contrast below proves nothing: {thrown_pos:?} {thrown_vel:?}"
    );

    let (dropped_pos, dropped_vel, spent) = release(true);
    assert_eq!(
        dropped_pos, STANDING,
        "a Z-drop leaves the axe where the body was standing, not ahead of it"
    );
    assert_eq!(
        dropped_vel,
        Vec2::ZERO,
        "and at rest — a drop is not a weak throw"
    );
    assert!(
        spent,
        "the Grab press is spent where the drop commits, or the same press also \
         starts a grab one phase later"
    );
}

/// The one case that legitimately MINTS an object: a body holding an item with
/// no world instance behind it (the inventory menu equips straight out of the
/// `OwnedItems` count table) throws a fresh instance, and that instance takes a
/// `SimId::spawned` under its thrower rather than joining the world anonymously.
///
/// this pins the boundary of the unclosed inventory leg, not a feature: the
/// mint exists because a quantity has no identity to hand back.
#[test]
fn throwing_the_bodys_own_equipment_mints_an_identity_under_the_thrower() {
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, throw_held_item_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    // The body's own equipment, with no `GroundItem` anywhere: no store pays
    // for the object it becomes.
    app.world_mut()
        .entity_mut(player)
        .insert((HeldItem::own(axe_spec()), SimId::player_slot(0)));

    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    use ae::frame::{thread::PieceBudget};
    app.insert_resource(BodyGeometry::new().with_default_budget(
        PieceBudget { max_pieces: 0, ..PieceBudget::COMPOSED }));
    set_control(&mut app, player, true, true);
    app.update();
    assert!(app.world().get::<HeldItem>(player).is_some());
    assert_eq!(app.world_mut().query::<&GroundItem>().iter(app.world()).count(), 0);
    app.world_mut().resource_mut::<BodyGeometry>().reset_apertures(PieceBudget::COMPOSED);
    set_control(&mut app, player, true, true);
    app.update();

    let minted: Vec<SimId> = {
        let mut q = app.world_mut().query::<(&GroundItem, &SimId)>();
        q.iter(app.world()).map(|(_, id)| id.clone()).collect()
    };
    assert_eq!(
        minted,
        vec![SimId::spawned(&SimId::player_slot(0), 0)],
        "a materialized instance is named under the body that materialized it",
    );
}

/// TWO HANDS ON THE LAST STORED BOMB MAKE ONE OBJECT. Both bodies equipped
/// the bag's one bomb from the menu; both throw on one tick. The first throw
/// spends the bomb and makes it; the second finds the bag empty, makes
/// nothing, and its stale hand empties. Before the hand stated its source,
/// the second throw minted a bomb with no spend.
#[test]
fn two_hands_on_the_last_stored_bomb_make_one_object() {
    use ambition_characters::control::{DrivingParticipant, PlayerSlot};
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    let catalog = ambition_items::test_item_catalog().clone();
    let bomb = ambition_items::test_item("bomb");
    let mut owned = ambition_items::OwnedItems::default();
    owned.grant(&catalog, bomb, 1);
    app.insert_resource(catalog);
    app.insert_resource(owned);
    app.add_systems(Update, throw_held_item_system);
    let spec = ambition_characters::brain::held_item_by_id("bomb").expect("a bomb has a held form");
    let bodies = [0u8, 1].map(|slot| {
        let body = spawn_player(&mut app, Vec2::new(100.0 + 200.0 * f32::from(slot), 100.0));
        app.world_mut().entity_mut(body).remove::<(PlayerEntity, PrimaryPlayer)>();
        app.world_mut()
            .entity_mut(body)
            .insert((HeldItem::stored(spec.clone()), SimId::player_slot(slot), DrivingParticipant(PlayerSlot(slot))));
        set_control(&mut app, body, true, true);
        body
    });
    app.update();
    assert_eq!(app.world_mut().query::<&GroundItem>().iter(app.world()).count(), 1, "one bomb, one object");
    assert_eq!(app.world().resource::<ambition_items::OwnedItems>().count(bomb), 0);
    for body in bodies {
        assert!(app.world().get::<HeldItem>(body).is_none(), "neither hand still claims the spent bomb");
    }
}

/// A MOVE'S PROP IS NOBODY'S. A body brandishing a move's weapon cannot
/// throw it: nothing is made, the hand keeps the prop, and the press stays
/// the move's. Temporary equipment creates no ownership.
#[test]
fn a_moves_prop_is_not_thrown_and_makes_nothing() {
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.insert_resource(ambition_items::test_item_catalog().clone());
    app.init_resource::<ambition_items::OwnedItems>();
    app.add_systems(Update, throw_held_item_system);
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    let spec = ambition_characters::brain::held_item_by_id("gun_sword").expect("a registered weapon");
    app.world_mut().entity_mut(player).insert((HeldItem::prop(spec), SimId::player_slot(0)));
    set_control(&mut app, player, true, true);
    app.update();
    assert_eq!(app.world_mut().query::<&GroundItem>().iter(app.world()).count(), 0, "a prop makes no object");
    assert_eq!(app.world().get::<HeldItem>(player).map(|held| held.source), Some(HeldSource::Prop));
    assert!(app.world().get::<ambition_characters::control::ActorControl>(player).unwrap().0.melee_pressed, "the press stays the move's");
}

/// A STOW POCKETS INTO THE ROOM IT COUNTED. Two bodies each hold a bomb picked
/// up off the floor; the bag has room for one more. Both stow on one tick:
/// the first pockets its bomb (the bag gains it in the same change), the
/// second finds the bag full and puts its bomb down. No object ends without
/// its quantity.
#[test]
fn two_stows_into_the_last_place_pocket_one_and_put_one_down() {
    let mut app = App::new();
    let catalog = ambition_items::test_item_catalog().clone();
    let bomb = ambition_items::test_item("bomb");
    let stack = catalog.stack(bomb).expect("a bomb stacks");
    let mut owned = ambition_items::OwnedItems::default();
    owned.grant(&catalog, bomb, stack - 1);
    app.insert_resource(catalog);
    app.insert_resource(owned);
    let spec = ambition_characters::brain::held_item_by_id("bomb").expect("a bomb has a held form");
    let bodies = [0.0f32, 200.0].map(|x| {
        let body = spawn_player(&mut app, Vec2::new(100.0 + x, 100.0));
        app.world_mut().entity_mut(body).insert(HeldItem::occurrence(spec.clone()));
        let object = app.world_mut().spawn((
            GroundItem::at_rest(spec.clone(), Vec2::new(100.0 + x, 100.0), MINTED_ITEM_HALF_EXTENT),
            ItemCustody::Held { holder: body },
            HeldMaterialBasis::default(),
        )).id();
        (body, object)
    });
    let mut changes = Vec::new();
    for (body, _) in bodies {
        changes.push(app.world_mut().run_system_cached_with(change_hand, (body, None)).expect("the hand's change runs"));
    }
    app.world_mut().flush();
    assert_eq!(changes, [Ok(HandChange::Changed), Ok(HandChange::Changed)]);
    assert_eq!(app.world().resource::<ambition_items::OwnedItems>().count(bomb), stack, "the bag received exactly one");
    let pocketed = bodies.iter().filter(|(_, object)| app.world().get::<Pocketed>(*object).is_some()).count();
    let put_down = bodies.iter().filter(|(_, object)| app.world().get::<ItemCustody>(*object) == Some(&ItemCustody::InWorld) && app.world().get::<Pocketed>(*object).is_none()).count();
    assert_eq!((pocketed, put_down), (1, 1), "one bomb went into the bag; the other lies where it was let go");
}

// The production plugin's registration of `return_released_items` is pinned
// by SHAPE in `schedule_tests` (the Release step holds exactly one system):
// the name-based enumeration that stood here read
// `<Enable the debug feature to see the name>` for every system under
// `-p ambition_held_items` and could only pass when some other crate in the
// build turned `bevy_ecs/debug` on.

/// Falsified by dropping `return_released_items` from the schedule below: the
/// stowed axe stays `Held` by an empty hand, `items_in_world` reports 0, and the
/// second Attack finds nothing to grab.
#[test]
fn an_item_stowed_from_the_menu_returns_to_the_world_and_can_be_taken_again() {
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    /// The menu's Stow, reduced to the one production call it makes. Driven off a
    /// flag so the test can place it on a specific tick.
    #[derive(Resource, Default)]
    struct StowRequested(bool);

    fn stow_from_menu(
        mut commands: Commands,
        mut requested: ResMut<StowRequested>,
        mut bodies: Query<(Entity, RepertoireQuery)>,
    ) {
        if !requested.0 {
            return;
        }
        requested.0 = false;
        for (body, mut repertoire) in &mut bodies {
            unequip_held(&mut commands, body, &mut repertoire);
        }
    }

    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.init_resource::<StowRequested>();
    app.add_systems(
        Update,
        (
            return_released_items,
            pickup_held_item_system,
            throw_held_item_system,
            // Last, so a stow requested on tick N is observed by the release on
            // tick N+1 — the schedule relationship production has, where the menu
            // runs in `Update` and this chain runs in the sim.
            stow_from_menu,
        )
            .chain(),
    );
    let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    let authored = SimId::placement("Sandbox:GroundItem-0042");
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT),
            authored.clone(),
        ))
        .id();

    // Take it off the floor.
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "the axe is in hand"
    );

    // Open the menu and Stow. The press is released — a stow is not an attack.
    set_control(&mut app, player, false, false);
    app.world_mut().resource_mut::<StowRequested>().0 = true;
    app.update();
    // …and the tick after, with the hand settled empty.
    app.update();

    let custody = app
        .world()
        .get::<ItemCustody>(item)
        .expect("the stowed axe is the SAME entity, not a replacement");
    assert!(
        custody.in_world(),
        "a body that let go left the axe IN THE WORLD — it used to keep recording \
         a hand that was already empty, which is neither state this enum has",
    );
    assert_eq!(
        items_in_world(&mut app),
        1,
        "and the world can see it: exactly one axe is lying there",
    );
    assert_eq!(
        app.world().get::<BodyKinematics>(item).map(|g| g.pos),
        Some(Vec2::new(100.0, 100.0)),
        "dropped where the body that released it was standing",
    );

    // THE HALF THAT MATTERS: take it again, and it is the same object.
    set_control(&mut app, player, true, false);
    app.update();
    assert!(
        app.world().get::<HeldItem>(player).is_some(),
        "the stowed axe can be picked back up — it could not while it was orphaned",
    );
    assert!(
        app.world()
            .get::<ItemCustody>(item)
            .is_some_and(|c| c.held_by(player)),
        "and it is the SAME entity that is back in the hand",
    );
    assert_eq!(
        app.world().get::<SimId>(item),
        Some(&authored),
        "with the identity it was authored with — a stow does not mint a replacement",
    );
}

// ---------------------------------------------------------------------------
// RESIDENCY FOLLOWS CUSTODY — see `project_custody_onto_residency`.
//
// The behavioural proof (an authored item carried through a REAL room
// transition) is `game/ambition_app/tests/carried_item_crosses_rooms.rs`. These
// pin the projection's three answers, including the two the app test cannot
// reach: a room-fixture holder, and a holder that no longer exists.

/// A ground item, room-scoped exactly as construction spawns one.
fn room_scoped_item(app: &mut App, pos: Vec2) -> Entity {
    app.world_mut()
        .spawn((
            GroundItem::released(axe_spec(), pos, Vec2::ZERO, Vec2::splat(18.0)),
            ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity,
        ))
        .id()
}

fn residency_app() -> App {
    let mut app = App::new();
    app.add_systems(Update, project_custody_onto_residency);
    app
}

fn is_resident(app: &App, item: Entity) -> bool {
    app.world()
        .get::<ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf>(item)
        .is_none()
}

/// The invariant, both terms. An object in a travelling body's custody is
/// NOT a resident of the room, and the moment custody returns it to the world it
/// IS one again — while never losing the room SCOPE that a reset sweeps on.
#[test]
fn custody_suspends_and_restores_room_residency() {
    let mut app = residency_app();
    // A travelling body: the home avatar carries no room scope (possession
    // promotes a body it takes over into the same state).
    let carrier = app.world_mut().spawn_empty().id();
    let item = room_scoped_item(&mut app, Vec2::ZERO);

    app.update();
    assert!(
        is_resident(&app, item),
        "an item lying in the room is a resident of it"
    );

    *app.world_mut().get_mut::<ItemCustody>(item).unwrap() = ItemCustody::Held { holder: carrier };
    app.update();
    assert!(
        !is_resident(&app, item),
        "an object in a travelling body's custody is not resident in the room it \
         was picked up in — this is what stops the room it leaves from retiring it",
    );
    assert!(
        app.world()
            .get::<ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity>(item)
            .is_some(),
        "and it KEEPS the room scope: residency is suspended, the lifetime is not \
         retracted, so a sandbox reset still destroys it",
    );

    *app.world_mut().get_mut::<ItemCustody>(item).unwrap() = ItemCustody::InWorld;
    app.update();
    assert!(
        is_resident(&app, item),
        "dropped back into the world it is a resident again — of whatever room is \
         active now, because room residency carries no room id",
    );
}

/// A holder that is room-scoped AND ITSELF IN CUSTODY is travelling.
///
/// this is the case possession creates: a possessed body keeps
/// `RoomScopedEntity` and suspends its own residency with `InCustodyOf`, so the
/// thing in ITS hand must travel too. The projection asks the `RoomResident`
/// roster rather than `Has<RoomScopedEntity>` precisely so custody is
/// TRANSITIVE — a chain of any length resolves without this system counting its
/// links.
#[test]
fn an_item_held_by_a_possessed_body_travels_with_it() {
    let mut app = residency_app();
    let participant = app.world_mut().spawn_empty().id();
    // A possessed body: room-scoped, and NOT resident because a participant has
    // custody of it — exactly what `possess_target` produces.
    let possessed = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity,
            ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf {
                custodian: participant,
                durability:
                    ambition_platformer2d_shared_tangle::lifecycle::CustodyDurability::Restored,
            },
        ))
        .id();
    let item = room_scoped_item(&mut app, Vec2::ZERO);

    app.update();
    assert!(
        is_resident(&app, item),
        "setup: the item starts resident, so the assertion below is a CHANGE"
    );

    *app.world_mut().get_mut::<ItemCustody>(item).unwrap() =
        ItemCustody::Held { holder: possessed };
    app.update();
    assert!(
        !is_resident(&app, item),
        "an object held by a POSSESSED body must travel with it. The holder is \
         room-scoped, so a `Has<RoomScopedEntity>` question calls it a room \
         fixture; the `RoomResident` roster knows better, because the holder's own \
         residency is suspended by the custody a participant has of it"
    );
}

/// A ROOM FIXTURE's hand is still the room. An unpossessed NPC carries
/// `RoomScopedEntity`; the object it holds dies with the room exactly as the NPC
/// does. Nothing here asks whether a holder is the player — it asks where the
/// holder lives.
#[test]
fn an_item_held_by_a_room_fixture_stays_resident() {
    let mut app = residency_app();
    let npc = app
        .world_mut()
        .spawn(ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity)
        .id();
    let item = room_scoped_item(&mut app, Vec2::ZERO);
    *app.world_mut().get_mut::<ItemCustody>(item).unwrap() = ItemCustody::Held { holder: npc };

    app.update();

    assert!(
        is_resident(&app, item),
        "an object in the custody of a body that is itself a fixture of this room \
         is still the room's to retire",
    );
}

/// A holder that no longer EXISTS confers no residency. `ItemCustody` keeps
/// naming a dead body on purpose (the death drop owns that question), and an
/// orphan that also escaped every room sweep would leak for the rest of the
/// process — the exact hazard of expressing "not here" by removing a scope.
#[test]
fn an_item_whose_holder_is_gone_is_the_rooms_again() {
    let mut app = residency_app();
    let carrier = app.world_mut().spawn_empty().id();
    let item = room_scoped_item(&mut app, Vec2::ZERO);
    *app.world_mut().get_mut::<ItemCustody>(item).unwrap() = ItemCustody::Held { holder: carrier };
    app.update();
    assert!(!is_resident(&app, item), "carried while the holder lives");

    app.world_mut().entity_mut(carrier).despawn();
    app.update();

    assert!(
        is_resident(&app, item),
        "the holder is gone, so the object is a thing in the room again and the \
         room can retire it — it does not outlive every sweep in the engine",
    );
}

/// AN ITEM WHOSE SUPPORT LEAVES FALLS.
///
/// ⛔⛔ SETTLING WAS PERMANENT. `ground_item_physics` skips `Without<SettledItem>`
/// and the marker was only lifted by CUSTODY transitions, so an item that landed
/// on a MOVING PLATFORM — which the composited collision world deliberately lets
/// it do — stayed fixed in WORLD SPACE once the platform moved on. A platform
/// that disappears leaves the same hovering item.
///
/// ⚠ THIS PINS THE SAFE MINIMUM, and says so: an unsupported item FALLS. It does
/// not RIDE a support that is still there — that needs support identity, which
/// the ledger records as the endpoint.
#[test]
fn a_settled_item_wakes_when_its_support_goes_away() {
    let mut app = App::new();
    let world_with = |blocks: Vec<ae::Block>| {
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "phys",
            Vec2::new(400.0, 400.0),
            Vec2::new(200.0, 360.0),
            blocks,
        ))
    };
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        world_with(vec![ae::Block::solid(
            "ledge",
            Vec2::new(0.0, 380.0),
            Vec2::new(400.0, 20.0),
        )]),
    );
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(
        Update,
        (carry_or_wake_settled_items, ground_item_physics).chain(),
    );

    let item = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 300.0), Vec2::new(0.0, 0.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    for _ in 0..120 {
        app.update();
    }
    assert!(
        app.world().get::<SettledItem>(item).is_some(),
        "the item never settled on the floor, so nothing below is about waking"
    );
    let resting = app.world().get::<BodyKinematics>(item).unwrap().pos.y;

    // ⚠ NO ARM HERE FOR "A SUPPORTED ITEM STAYS SETTLED", AND THAT IS MEASURED
    // RATHER THAN LAZY. Poisoning the support check to wake EVERY settled item
    // each tick leaves this fixture green: `ground_item_physics` re-settles in
    // the same tick and, because it detects the block before moving anything,
    // the item does not drift by so much as a thousandth of a pixel. The two
    // implementations are the SAME PROGRAM along every path this world can take.
    //
    // ⇒ The support check earns its place on semantics and per-tick churn, not
    // on observable behaviour, and an assertion claiming otherwise would be a
    // check that cannot fail.

    // THE SUPPORT LEAVES. A moving platform that travels on, or one that is
    // removed outright — the composited world simply stops holding a block here.
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        world_with(Vec::new()),
    );
    for _ in 0..60 {
        app.update();
    }

    let fell = app.world().get::<BodyKinematics>(item).unwrap().pos.y - resting;
    assert!(
        fell > 10.0,
        "the item stayed put ({fell:.1}px) after its support went away — settling \
         is permanent, so an item caught by a moving platform hangs in world \
         space once that platform leaves"
    );
}

/// An item with an `ItemBody` thrown at a wall bounces off it, falls, bounces
/// on the floor, and settles ON the floor. Each strike is published with its
/// speed into the surface. An item without rebound stops at the wall, then
/// falls to the floor.
#[test]
fn an_item_with_a_body_bounces_off_a_wall_and_the_floor_and_settles() {
    #[derive(Default, Debug)]
    struct Flight {
        wall_strike: Option<f32>,
        came_back: bool,
        floor_bounces: usize,
        settled_at: Option<(usize, Vec2)>,
    }
    let fly = |body: Option<ItemBody>| -> Flight {
        let mut app = App::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(ae::World::new(
                "bounce",
                Vec2::new(400.0, 400.0),
                Vec2::new(200.0, 360.0),
                vec![
                    ae::Block::solid("floor", Vec2::new(0.0, 380.0), Vec2::new(400.0, 20.0)),
                    ae::Block::solid("wall", Vec2::new(300.0, 0.0), Vec2::new(20.0, 380.0)),
                ],
            )),
        );
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.add_systems(Update, (carry_or_wake_settled_items, ground_item_physics).chain());
        let mut spawned = app.world_mut().spawn(GroundItem::released(
            axe_spec(),
            Vec2::new(200.0, 300.0),
            Vec2::new(600.0, -100.0),
            MINTED_ITEM_HALF_EXTENT,
        ));
        if let Some(body) = body {
            spawned.insert(body);
        }
        let item = spawned.id();
        let mut flight = Flight::default();
        let mut last_vy = 0.0;
        for tick in 0..300 {
            app.update();
            let ground = app.world().get::<BodyKinematics>(item).unwrap();
            if let Some(strike) = app.world().get::<ItemStruckSurface>(item) {
                if ground.pos.y < 340.0 && flight.wall_strike.is_none() {
                    flight.wall_strike = Some(strike.impact_speed);
                }
                if ground.vel.y < 0.0 && last_vy >= 0.0 && ground.pos.y > 340.0 {
                    flight.floor_bounces += 1;
                }
            }
            flight.came_back |= ground.vel.x < 0.0;
            last_vy = ground.vel.y;
            if flight.settled_at.is_none() && app.world().get::<SettledItem>(item).is_some() {
                flight.settled_at = Some((tick, ground.pos));
            }
        }
        flight
    };
    let bouncing = fly(Some(ItemBody { gravity_scale: 1.5, bounce: 0.5, slide: 0.8, rest_speed: 60.0 }));
    let strike = bouncing.wall_strike.expect("the wall strike is published");
    assert!((strike - 600.0).abs() < 1.0, "the wall strike is the speed into the wall: {strike}");
    assert!(bouncing.came_back, "the item came back off the wall: {bouncing:?}");
    assert!(bouncing.floor_bounces >= 1, "the item bounced on the floor: {bouncing:?}");
    let (_, at) = bouncing.settled_at.expect("the bouncing item settles");
    assert!(
        (at.y + PICKUP_HALF - 380.0).abs() < 12.0 && at.x < 300.0 - PICKUP_HALF,
        "it settles on the floor, before the wall: {at:?}"
    );

    let dead = fly(None);
    assert_eq!(dead.wall_strike, Some(600.0), "all loose items publish surface impacts");
    assert!(!dead.came_back, "an item without rebound does not reverse: {dead:?}");
    let (_, at) = dead.settled_at.expect("the item reaches support");
    assert!((at.y + PICKUP_HALF - 380.0).abs() < 0.01, "the item rests on the floor: {at:?}");
}

/// A bouncing item falls through a one-way platform from below and lands on
/// it from above.
#[test]
fn a_bouncing_item_passes_up_through_a_one_way_platform_and_lands_on_it() {
    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "one_way",
            Vec2::new(400.0, 400.0),
            Vec2::new(200.0, 360.0),
            vec![
                ae::Block::solid("floor", Vec2::new(0.0, 380.0), Vec2::new(400.0, 20.0)),
                ae::Block::one_way("ledge", Vec2::new(100.0, 250.0), Vec2::new(200.0, 8.0)),
            ],
        )),
    );
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, (carry_or_wake_settled_items, ground_item_physics).chain());
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::new(200.0, 330.0), Vec2::new(0.0, -900.0), MINTED_ITEM_HALF_EXTENT),
            ItemBody { gravity_scale: 1.0, bounce: 0.3, slide: 0.8, rest_speed: 60.0 },
        ))
        .id();
    for _ in 0..240 {
        app.update();
    }
    let ground = app.world().get::<BodyKinematics>(item).unwrap();
    assert!(app.world().get::<SettledItem>(item).is_some(), "it settled");
    assert!(
        (ground.pos.y + PICKUP_HALF - 250.0).abs() < 12.0,
        "it rose through the one-way ledge and rests on top of it: {:?}",
        ground.pos
    );
}

/// ⭐⭐ AN ITEM ON A MOVING PLATFORM GOES WITH IT.
///
/// Settling used to be world-fixed: an item that landed on a platform stayed
/// where it was while the platform slid out from under it, and only woke once
/// there was nothing left beneath the OLD position.
///
/// ⛔ NO SUPPORT IDENTITY AND NO LOCAL OFFSET WAS NEEDED. `Block::velocity` is
/// the block's own per-frame displacement, and its doc already says the sweep
/// carries *"any body resting on the block"* by it; the support probe already
/// finds the block. ⇒ the fact was at the site.
///
/// ⭐ THE STATIC ARM IS NOT DECORATION. Carrying by a block's `velocity`
/// unconditionally would drift every settled item in the game by whatever the
/// floor happens to hold, so the identity case is the one that says this reads
/// the platform rather than the clock.
#[test]
fn a_settled_item_rides_the_platform_it_landed_on() {
    let carried_by = |platform_velocity: Vec2| -> f32 {
        let mut app = App::new();
        let mut ledge = ae::Block::solid("ledge", Vec2::new(0.0, 380.0), Vec2::new(400.0, 20.0));
        ledge.velocity = platform_velocity;
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(ae::World::new(
                "phys",
                Vec2::new(400.0, 400.0),
                Vec2::new(200.0, 360.0),
                vec![ledge],
            )),
        );
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.add_systems(
            Update,
            (carry_or_wake_settled_items, ground_item_physics).chain(),
        );
        let item = app
            .world_mut()
            .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 300.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT))
            .id();
        // Let it fall and settle first: an item still in flight is carried by
        // nothing, and this is about what settling means.
        for _ in 0..120 {
            app.update();
        }
        assert!(
            app.world().get::<SettledItem>(item).is_some(),
            "the item never settled, so this arm is not about riding at all"
        );
        let settled_at = app.world().get::<BodyKinematics>(item).unwrap().pos.x;
        for _ in 0..10 {
            app.update();
        }
        app.world().get::<BodyKinematics>(item).unwrap().pos.x - settled_at
    };

    assert_eq!(
        carried_by(Vec2::ZERO),
        0.0,
        "a settled item drifted on STATIC ground, so the arm below is measuring \
         the tick rather than the platform"
    );
    let ridden = carried_by(Vec2::new(2.0, 0.0));
    assert!(
        (ridden - 20.0).abs() < 0.01,
        "ten ticks of a platform moving 2px each left the item {ridden:.2}px \
         along — settling is still world-fixed, so the platform slides out from \
         under whatever lands on it"
    );
}

/// The settle publishes the speed the item was travelling AT THE COLLISION.
///
/// ⛔⛔ THE ONLY PLACE THAT NUMBER EXISTS. `ground_item_physics` applies gravity,
/// finds the step blocked, and zeroes `vel` — so a consumer reading the live
/// velocity after the fact reads ZERO for every impact however hard, and one
/// reading its own memory of last tick reads a different number again. This is
/// the seam the Smash bomb's impact detonation hangs on:
/// it used to keep a `last_speed` of its own and got both hard cases wrong — a
/// bomb thrown at a near wall collides on its FIRST free tick, when the
/// remembered speed is still the zero it had in a hand.
///
/// ⭐ THE ARM IS THE FIRST-TICK CASE ON PURPOSE, because that is the one no
/// remembered-speed scheme can answer: the item is given a hard velocity and a
/// wall close enough that ONE step reaches it.
#[test]
fn a_blocked_step_publishes_the_speed_it_was_stopped_at() {
    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "impact",
            Vec2::new(400.0, 400.0),
            Vec2::new(200.0, 360.0),
            vec![ae::Block::solid(
                "wall",
                Vec2::new(300.0, 0.0),
                Vec2::new(20.0, 400.0),
            )],
        )),
    );
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, ground_item_physics);

    // Just clear of the wall, thrown at it hard enough that one step lands
    // inside. The first stepped tick must publish the impact.
    let thrown = Vec2::new(900.0, 0.0);
    let item = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(280.0, 100.0), thrown, MINTED_ITEM_HALF_EXTENT))
        .id();

    app.update();

    let strike = app
        .world()
        .get::<ItemStruckSurface>(item)
        .expect("one step at 900 px/s reaches the wall");
    assert!(
        strike.impact_speed >= 900.0,
        "the impact reported {} px/s for an item thrown at {} — the speed was \
         read after the collision zeroed it, or from a tick that predates the \
         throw",
        strike.impact_speed,
        thrown.x,
    );
    assert_eq!(
        app.world().get::<BodyKinematics>(item).unwrap().vel,
        Vec2::ZERO,
        "premise: the step must actually have zeroed the velocity, or the \
         assertion above is reading a live value rather than a published one",
    );
}

/// A move that draws its own weapon does NOT drop what the body was carrying.
///
/// ⛔⛔ ONE OBJECT, TWO OWNERS. `brandish_the_playing_move_s_weapon` overwrites
/// `HeldItem` with a temporary move weapon and remembers what it displaced;
/// `return_released_items` compared the physical object's spec id against
/// whatever is visibly IN THE HAND, so during those frames the real object
/// looked abandoned and was returned to the world. The move then ended and
/// rebuilt `HeldItem` from its remembered id — a body logically holding an item
/// that was also lying on the floor.
///
/// ⛔ THE OLD BRANDISH TESTS COULD NOT SEE IT: they use a bare `HeldItem` and
/// never construct the physical `GroundItem` + `ItemCustody::Held` pair, which
/// is the only thing `return_released_items` looks at.
#[test]
fn a_brandished_move_weapon_does_not_orphan_the_item_in_custody() {
    let mut app = App::new();
    app.add_systems(Update, return_released_items);

    let body = app
        .world_mut()
        .spawn((BodyKinematics::default(), HeldItem::stored(axe_spec())))
        .id();
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::ZERO, Vec2::ZERO, Vec2::splat(18.0)),
            ItemCustody::Held { holder: body },
        ))
        .id();

    app.update();
    assert!(
        matches!(
            app.world().get::<ItemCustody>(item),
            Some(ItemCustody::Held { .. })
        ),
        "premise: an ordinary carried object stays carried, or the arm below \
         proves nothing about brandishing"
    );

    // THE MOVE DRAWS. The hand now names a weapon the body has no custody of,
    // and the brandish records what it displaced — the real production shape.
    let drawn = HeldItemSpec {
        id: "admiral_gun_sword".to_string(),
        ..axe_spec()
    };
    app.world_mut().entity_mut(body).insert((
        HeldItem::prop(drawn),
        ambition_combat::held_items::MoveBrandishedItem {
            move_id: "admiral_side_special".to_string(),
            previous: Some(HeldItem::occurrence(axe_spec())),
        },
    ));
    for _ in 0..3 {
        app.update();
    }

    match app.world().get::<ItemCustody>(item) {
        Some(ItemCustody::Held { holder }) => {
            assert_eq!(*holder, body, "the object changed hands during a brandish")
        }
        other => panic!(
            "the body drew a move weapon and the object it was CARRYING fell to \
             the floor ({other:?}) — the move will hand it back at the end and \
             there will be two of it"
        ),
    }
}

/// ⭐⭐ A THROWN ITEM'S HARD CONTACT INCLUDES A BODY, NOT ONLY A BLOCK.
///
/// ⛔⛔ `SettledItem` was published for a stop against static geometry and
/// nothing else, so "impact detonation" quietly meant "touched a block". Jon's
/// rule for the live bomb is *"4 seconds or if it hits something with enough
/// velocity, whichever comes first"* — and a fighter is something. A bomb thrown
/// into somebody's chest passed through them keeping its fuse
///.
///
/// ⛔ THE FACT IS THE SAME ONE. `bomb.rs` is unchanged: it already consumes
/// `SettledItem::impact_speed`, and the gentle-landing refusal it pairs with
/// applies to a body exactly as it does to a floor. A second policy in the bomb
/// would be a second answer to "did this stop hard".
///
/// ⛔⛔ AND IT IS A NEWLY ENTERED OVERLAP. A thrown item leaves a HAND, so on its
/// first free tick it is standing inside the thrower — an "is it touching a
/// body" test settles it before it has travelled a pixel. The second arm holds
/// an item still inside a body and requires it to keep flying.
#[test]
fn a_flying_item_strikes_the_body_it_reaches_and_not_the_one_it_left() {
    let stage = |app: &mut App| {
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(ae::World::new(
                "phys",
                Vec2::new(800.0, 400.0),
                Vec2::new(200.0, 360.0),
                vec![ae::Block::solid(
                    "floor",
                    Vec2::new(0.0, 380.0),
                    Vec2::new(800.0, 20.0),
                )],
            )),
        );
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.add_systems(Update, ground_item_physics);
    };
    let body_at = |app: &mut App, at: Vec2| {
        app.world_mut()
            .spawn((
                ambition_platformer2d_core::CenteredAabb::new(at, Vec2::new(16.0, 24.0)),
                ambition_characters::actor::BodyHealth::new(
                    ambition_characters::actor::Health::new(100),
                ),
            ))
            .id()
    };

    // ── IT REACHES ONE. ──
    let mut app = App::new();
    stage(&mut app);
    body_at(&mut app, Vec2::new(300.0, 200.0));
    let flying = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(600.0, 0.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    // ⛔ CAUGHT ON THE TICK IT HAPPENS. The strike is republished every tick and
    // removed on the next, which is what makes it THIS tick's contact — a test
    // that looked once at the end would find nothing however hard it hit.
    let mut hit = None;
    for _ in 0..20 {
        app.update();
        if let Some(struck) = app.world().get::<ItemStruckBody>(flying).cloned() {
            hit = Some(struck);
            break;
        }
    }
    let hit = hit.expect("a 600px/s item passed straight through a fighter");
    assert!(
        hit.impact_speed > 400.0,
        "it reached the fighter at {}px/s, which is not the speed it was \
         travelling — the speed is the whole difference between a hit and a \
         placement",
        hit.impact_speed
    );
    // ⛔ AND IT KEPT GOING. A body is not a wall: stopping the item here is what
    // parked a minted drop 47px above the floor it used to land on.
    assert!(
        app.world().get::<SettledItem>(flying).is_none(),
        "the item came to REST on the fighter — every body would be a shelf"
    );

    // ── AND NOT THE ONE IT LEFT. ──
    let mut app = App::new();
    stage(&mut app);
    body_at(&mut app, Vec2::new(200.0, 200.0));
    let thrown = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(600.0, 0.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    app.update();
    assert!(
        app.world().get::<ItemStruckBody>(thrown).is_none(),
        "the item struck the body it was thrown FROM — every throw would \
         detonate in the thrower's hand"
    );

    // ── AND IT REACHES ONE WHILE STILL STANDING IN THE THROWER. ──
    //
    // ⛔⛔ THE ARM THE AGGREGATE TEST COULD NOT HAVE. "Is the item touching ANY
    // body" was asked at each end and compared, which loses WHICH body: an item
    // that has not yet left its thrower and has already reached an opponent
    // reads touching-then-touching and reports nothing. That is a bomb thrown at
    // somebody from arm's length, which is the ordinary way to throw one.
    let mut app = App::new();
    stage(&mut app);
    // The thrower, which the item overlaps at BOTH samples — that is what makes
    // the aggregate reading "touching, then touching" and hides the victim.
    body_at(&mut app, Vec2::new(200.0, 200.0));
    // The victim: clear of the item's 36px box at 200 (`[182, 218]` vs
    // `[222, 254]`) and inside it after one tick at 210 (`[192, 228]`).
    body_at(&mut app, Vec2::new(238.0, 200.0));
    let point_blank = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(600.0, 0.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    app.update();
    assert!(
        app.world().get::<ItemStruckBody>(point_blank).is_some(),
        "the item reached a second body while still inside the first and \
         reported no strike"
    );

    // ── AND IT DOES NOT PASS THROUGH ONE. ──
    //
    // ⛔⛔ TWO ENDPOINTS ARE NOT A TRAJECTORY. At 6000px/s an item covers 100px
    // in a tick, so it can start clear of a 32px-wide body and end clear on the
    // far side having crossed it — overlapping at neither sample. The endpoint
    // test called that a miss, and the same formula decides whether a live bomb
    // goes off.
    let mut app = App::new();
    stage(&mut app);
    let crossed = body_at(&mut app, Vec2::new(250.0, 200.0));
    // ⛔ AND IT NAMES THE BODY IT CROSSED, not the body beside where it ended:
    // this one is 3px clear of the item's last box, and the item never reaches
    // it.
    body_at(&mut app, Vec2::new(300.0 + PICKUP_HALF + 16.0 + 3.0, 200.0));
    let fast = app
        .world_mut()
        .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(6000.0, 0.0), MINTED_ITEM_HALF_EXTENT))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<ItemStruckBody>(fast).map(|struck| struck.bodies.clone()),
        Some(vec![crossed]),
        "a 6000px/s item crossed one fighter between two samples: it struck that one, and only that one"
    );
}

/// ⛔⛔ A BLOCKED ITEM STRIKES NOTHING BEYOND WHAT STOPPED IT.
///
/// The strike sweep took `vel * dt` — the step the item WANTED — while the wall
/// test parked it in place, so an item stopped by a wall swept straight through
/// it and struck (and, for a bomb, detonated on) a body standing behind it. The
/// strike must use the accepted path up to the wall.
#[test]
fn an_item_stopped_by_a_wall_does_not_strike_the_body_behind_it() {
    // 100px per tick: from x=200 the unblocked step ends at 300, whose 36px box
    // `[282, 318]` enters the wall `[250, 288]` (so the item parks) and the body
    // `[289, 321]` behind it (so the old sweep reached it).
    let run = |with_wall: bool| {
        let mut app = App::new();
        let mut blocks = vec![ae::Block::solid(
            "floor",
            Vec2::new(0.0, 380.0),
            Vec2::new(800.0, 20.0),
        )];
        if with_wall {
            blocks.push(ae::Block::solid(
                "wall",
                Vec2::new(250.0, 100.0),
                Vec2::new(38.0, 200.0),
            ));
        }
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(ae::World::new(
                "phys",
                Vec2::new(800.0, 400.0),
                Vec2::new(200.0, 360.0),
                blocks,
            )),
        );
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.add_systems(Update, ground_item_physics);
        app.world_mut().spawn((
            ambition_platformer2d_core::CenteredAabb::new(
                Vec2::new(305.0, 200.0),
                Vec2::new(16.0, 24.0),
            ),
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(
                100,
            )),
        ));
        let item = app
            .world_mut()
            .spawn(GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(6000.0, 0.0), MINTED_ITEM_HALF_EXTENT))
            .id();
        app.update();
        (
            app.world().get::<ItemStruckBody>(item).is_some(),
            app.world().get::<BodyKinematics>(item).unwrap().pos.x < 250.0 - PICKUP_HALF + 0.01,
        )
    };

    // ANTI-VACUITY: with no wall the same throw reaches the body.
    let (struck_in_the_open, _) = run(false);
    assert!(struck_in_the_open, "the unobstructed throw never reached the body, so the walled arm proves nothing");

    let (struck_through_the_wall, parked) = run(true);
    assert!(parked, "the wall did not stop the item, so this is not a collision-shortened move");
    assert!(
        !struck_through_the_wall,
        "an item the wall stopped struck the body behind the wall"
    );
}

/// ⭐⭐ SEAT ZERO DOING NOTHING MUST NOT SILENCE SEAT ONE.
///
/// ⛔⛔ FOUR PER-BODY EXITS INSIDE `for … in driven.entities()` WERE `return`,
/// NOT `continue` — single-subject control flow transplanted into a loop when
/// these systems were made multi-seat. Each one ended the SYSTEM: seat zero
/// holding a non-ranged item stopped seat one's gun from firing, and seat zero
/// with nothing to release stopped seat one from throwing. Seat zero is idle on
/// most ticks, so this was the common case rather than an edge.
///
/// ⭐ THE ARMS ARE THE TWO EXITS THAT FIRE FIRST. `driven.entities()` orders
/// seats by `SimId`, so seat "a" is visited before seat "b" and its early exit
/// is what reaches seat "b" — or does not.
mod multi_seat {
    use super::*;

    fn seated(app: &mut App, slot: u8, sim: &str, pos: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                BodyKinematics { material: Default::default(),
                    pos,
                    vel: Vec2::ZERO,
                    canonical_size: Vec2::new(24.0, 40.0),
                    facing: 1.0,
                },
                BodyBaseSize {
                    base_size: Vec2::new(24.0, 40.0),
                },
                ActionSet::default(),
                ambition_characters::brain::action_set::IdentityKit::default(),
                ambition_combat::moveset::ActorMoveset::default(),
                ambition_characters::control::ActorControl::default(),
                ambition_characters::control::DrivingParticipant(
                    ambition_characters::control::PlayerSlot(slot),
                ),
                ambition_platformer2d_shared_tangle::sim_id::SimId::placement(sim),
                ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
            ))
            .id()
    }

    /// Seat zero holds a MELEE item, so its `held.spec.ranged` is `None`.
    #[test]
    fn a_seat_holding_no_ranged_weapon_does_not_stop_the_next_seat_firing() {
        let mut app = App::new();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<ambition_characters::brain::ActorActionMessage>();
        app.insert_resource(ControlFrame::default());
        app.insert_resource(ambition_platformer2d_shared_tangle::markers::ControlledSubject(None));
        app.add_systems(Update, fire_held_ranged_system);

        let first = seated(&mut app, 0, "seat_a", Vec2::new(100.0, 100.0));
        let second = seated(&mut app, 1, "seat_b", Vec2::new(300.0, 100.0));
        app.world_mut()
            .entity_mut(first)
            .insert(HeldItem::stored(axe_spec()));
        app.world_mut()
            .entity_mut(second)
            .insert(HeldItem::stored(gunsword_spec()));
        set_control(&mut app, first, true, false);
        set_control(&mut app, second, true, false);

        app.update();

        let fires = ranged_fires(&mut app);
        assert_eq!(
            fires.len(),
            1,
            "seat b holds a gun-sword and pressed Attack; seat a holds an axe, \
             which has no ranged spec — and that exit used to end the SYSTEM"
        );
        // ⭐ AND THE BOLT KNOWS WHOSE IT IS. The request names its actor, and the
        // projectile spawner credits the hit to it; before the fold the bolt was
        // attributed to the primary slot, which on this stage is nobody.
        assert_eq!(
            fires[0].0, second,
            "the bolt must carry the seat that fired it, not seat a and not nobody"
        );
    }

    /// Seat zero presses nothing releasable, so the throw resolver's `else` arm
    /// runs on it first.
    #[test]
    fn a_seat_with_nothing_to_release_does_not_stop_the_next_seat_throwing() {
        let mut app = App::new();
        app.insert_resource(ControlFrame::default());
        app.insert_resource(ambition_platformer2d_shared_tangle::markers::ControlledSubject(None));
        app.add_systems(Update, throw_held_item_system);

        let first = seated(&mut app, 0, "seat_a", Vec2::new(100.0, 100.0));
        let second = seated(&mut app, 1, "seat_b", Vec2::new(300.0, 100.0));
        app.world_mut()
            .entity_mut(first)
            .insert(HeldItem::stored(axe_spec()));
        app.world_mut()
            .entity_mut(second)
            .insert(HeldItem::stored(axe_spec()));
        // Seat a presses nothing. Seat b asks for a Z-drop.
        app.world_mut()
            .get_mut::<ambition_characters::control::ActorControl>(second)
            .unwrap()
            .0
            .grab_pressed = true;

        app.update();

        assert!(
            app.world().get::<HeldItem>(second).is_none(),
            "seat b asked to drop its axe and is still holding it — seat a's \
             'nothing to release' exit ended the system before seat b was asked"
        );
        assert!(
            app.world().get::<HeldItem>(first).is_some(),
            "seat a pressed nothing and must still be holding its axe"
        );
    }
}

/// ⭐⭐ EVERY CATALOG ITEM THAT CLAIMS A HELD FORM CAN ACTUALLY BE RESOLVED.
///
/// ⛔⛔ THIS IS THE GUARD FOR A SPLIT THAT USED TO EXIST. `axe` and `javelin` were
/// built in THIS crate while the other twenty held ids were rows in
/// `ambition_characters` — and this crate DEPENDS on that one, so every consumer
/// upstream could reach only the narrow half. It cost two defects: the brandish
/// restore DELETED a carried axe it could not resolve, and an authored
/// `GroundItem { held_item: "axe" }` was refused as an unknown id.
///
/// ⚠ THE PROPERTY IS THE AGREEMENT, NOT THE TWO NAMES. Asserting "axe resolves"
/// would pass again the moment somebody re-split the tables for a THIRD item, so
/// this enumerates the POPULATION from the catalog — every `Item` that declares
/// a `held_item_id()` — and requires the unresolvable remainder to be empty. A
/// new catalog item with a held form and no row fails here by name.
#[test]
fn every_catalog_item_with_a_held_form_resolves_in_the_one_registry() {
    let claimed: Vec<&'static str> = ambition_items::test_item_catalog()
        .items()
        .filter_map(|item| ambition_items::test_item_catalog().held_item_id(item))
        .collect();
    assert!(
        claimed.len() >= 3,
        "premise: the catalog must claim SOME held forms, or this proves nothing \
         (found {})",
        claimed.len()
    );

    let unresolvable: Vec<&str> = claimed
        .iter()
        .copied()
        .filter(|id| ambition_characters::brain::held_item_by_id(id).is_none())
        .collect();
    assert!(
        unresolvable.is_empty(),
        "the item catalog claims a held form for {unresolvable:?}, and the \
         held-item registry has no row for them — a consumer upstream of this \
         crate resolves through that registry alone and cannot see any second \
         table you add here"
    );
}

/// OW1 cut 7d: an item put down comes to rest in the ledger in its own live
/// room, with two rooms live.
///
/// Live room #0 is `hall` and #1 is `chapel`. One carried axe is put down in
/// each. The subject: each is `Placed` in its own room. The control: with
/// #0 the only live room, its axe is `Placed` in `hall`. When the producer
/// read the sole live room, it recorded nothing while two rooms were live,
/// and an axe put down then was lost when its room unloaded.
#[test]
fn each_item_put_down_is_placed_in_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        AuthoredOccurrences, InRoomInstance, LiveRoomInstance, OccurrenceWhereabouts, RoomInstanceRoot,
        RoomScopedEntity,
    };
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    let placed = |rooms: Vec<(LiveRoomInstance, &'static str)>| {
        let mut app = App::new();
        let mut ledger = AuthoredOccurrences::default();
        ledger.republish_custody(rooms.iter().map(|(_, id)| SimId::placement(*id)).collect());
        app.insert_resource(ledger);
        let spec = |id: &str| {
            ambition_platformer2d_world::rooms::RoomSpec::new(
                id,
                ambition_platformer2d_core::World::new(id, Vec2::new(800.0, 600.0), Vec2::new(16.0, 16.0), Vec::new()),
            )
        };
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "hall",
                vec![spec("hall"), spec("chapel")],
                Vec::new(),
            ),
        );
        let chapel = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
            ambition_platformer2d_world::rooms::RoomSet,
        >(app.world())
        .and_then(|rooms| rooms.definition_by_id("chapel"))
        .expect("the set has `chapel`");
        for (room, id) in &rooms {
            if *room == second {
                app.world_mut().spawn((RoomInstanceRoot, second, chapel.clone()));
            }
            app.world_mut().spawn((
                SimId::placement(*id),
                GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, Vec2::new(8.0, 8.0)),
                ItemCustody::InWorld,
                RoomScopedEntity,
                InRoomInstance(*room),
            ));
        }
        app.add_systems(Update, record_placed_ground_items);
        app.update();
        let ledger = app.world().resource::<AuthoredOccurrences>();
        rooms
            .iter()
            .map(|(_, id)| match ledger.whereabouts(&SimId::placement(*id)) {
                Some(OccurrenceWhereabouts::Placed { room, .. }) => Some(room.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(placed(vec![(first, "axe_a")]), vec![Some("hall".to_string())], "control");
    assert_eq!(
        placed(vec![(first, "axe_a"), (second, "axe_b")]),
        vec![Some("hall".to_string()), Some("chapel".to_string())],
        "each item put down was not placed in its own live room"
    );
}

/// IR3: a placed item's row is written when it comes to rest, not as it
/// moves; the capture writes its live pose at a cut.
///
/// An axe is put down at (100, 100) in `hall`, then moves to (150, 100). The
/// subject: after the producer runs on the moving ticks, the row still holds
/// (100, 100), so the moving item copied no dormant row. The control: the
/// cut's capture writes (150, 100).
#[test]
fn a_placed_item_keeps_its_row_while_it_moves_and_a_cut_captures_its_pose() {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        AuthoredOccurrences, InRoomInstance, LiveRoomInstance, OccurrenceWhereabouts, RoomScopedEntity,
    };
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    use bevy::ecs::system::RunSystemOnce;
    let axe = SimId::placement("axe");
    let mut app = App::new();
    let mut ledger = AuthoredOccurrences::default();
    ledger.republish_custody([axe.clone()].into_iter().collect());
    app.insert_resource(ledger);
    let spec = |id: &str| {
        ambition_platformer2d_world::rooms::RoomSpec::new(
            id,
            ambition_platformer2d_core::World::new(id, Vec2::new(800.0, 600.0), Vec2::new(16.0, 16.0), Vec::new()),
        )
    };
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic("hall", vec![spec("hall")], Vec::new()),
    );
    let item = app
        .world_mut()
        .spawn((
            axe.clone(),
            GroundItem::released(axe_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, Vec2::new(8.0, 8.0)),
            ItemCustody::InWorld,
            RoomScopedEntity,
            InRoomInstance(LiveRoomInstance::ACTIVATION),
        ))
        .id();
    app.add_systems(Update, record_placed_ground_items);
    app.update();
    let row = |app: &App| app.world().resource::<AuthoredOccurrences>().whereabouts(&axe).cloned();
    let at = |x: f32| Some(OccurrenceWhereabouts::Placed { room: "hall".into(), at: Vec2::new(x, 100.0) });
    assert_eq!(row(&app), at(100.0), "premise: the axe comes to rest where it was put down");
    for step in 1..=5 {
        app.world_mut().get_mut::<BodyKinematics>(item).unwrap().pos.x = 100.0 + 10.0 * step as f32;
        app.update();
    }
    assert_eq!(row(&app), at(100.0), "the moving axe rewrote its ledger row on a tick that is not a cut");
    app.world_mut().run_system_once(capture_resting_item_poses).unwrap();
    assert_eq!(row(&app), at(150.0), "the cut did not capture the axe's live pose");
}

/// Two live rooms: #0 (`ACTIVATION`) holds `zero`, #1 holds `one`. An app
/// running `systems` at 60 Hz. The two live rooms are returned.
fn two_live_rooms<M>(
    zero: Vec<ae::Block>,
    one: Vec<ae::Block>,
    systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
) -> (App, [ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance; 2]) {
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    let mut app = App::new();
    let live = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
    for (room, blocks) in live.into_iter().zip([zero, one]) {
        app.world_mut().spawn((
            RoomInstanceRoot,
            room,
            ambition_platformer2d_core::RoomGeometry(ae::World::new(
                "phys",
                Vec2::new(800.0, 400.0),
                Vec2::new(200.0, 360.0),
                blocks,
            )),
        ));
    }
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, systems);
    (app, live)
}

fn floor_at(y: f32) -> ae::Block {
    ae::Block::solid("floor", Vec2::new(0.0, y), Vec2::new(800.0, 20.0))
}

/// OW1 cut 7p: an item falls and lands on the solids of its own live room.
/// #0 has a ledge at y=250 and #1 a floor at y=380; an item in #1 at y=200
/// falls past the height of #0's ledge and settles on #1's floor. Before, the
/// item physics read the sole live room: with two rooms live no item moved.
#[test]
fn an_item_falls_onto_the_floor_of_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let (mut app, live) = two_live_rooms(vec![floor_at(250.0)], vec![floor_at(380.0)], ground_item_physics);
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT),
            InRoomInstance(live[1]),
        ))
        .id();
    for _ in 0..120 {
        app.update();
    }
    let y = app.world().get::<BodyKinematics>(item).unwrap().pos.y;
    assert!(app.world().get::<SettledItem>(item).is_some(), "the item in #1 never settled: y={y}");
    assert!(y > 300.0 && y < 380.0, "the item in #1 did not land on #1's floor: y={y}");
}

/// OW1 cut 7p: a flying item strikes only a body of its own live room. An
/// item in #1 flies through the place a body in #0 stands, and strikes
/// nothing. The control puts the body in #1, where it is struck. Before, the
/// strike read the bodies of every room.
#[test]
fn a_flying_item_strikes_only_a_body_of_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let struck = |body_room: usize| {
        let (mut app, live) = two_live_rooms(vec![floor_at(380.0)], vec![floor_at(380.0)], ground_item_physics);
        app.world_mut().spawn((
            ambition_platformer2d_core::CenteredAabb::new(Vec2::new(300.0, 200.0), Vec2::new(16.0, 24.0)),
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(100)),
            InRoomInstance(live[body_room]),
        ));
        let flying = app
            .world_mut()
            .spawn((
                GroundItem::released(axe_spec(), Vec2::new(200.0, 200.0), Vec2::new(600.0, 0.0), MINTED_ITEM_HALF_EXTENT),
                InRoomInstance(live[1]),
            ))
            .id();
        (0..20).any(|_| {
            app.update();
            app.world().get::<ItemStruckBody>(flying).is_some()
        })
    };
    assert!(struck(1), "control: the item in #1 passed through a body in #1");
    assert!(!struck(0), "the item in #1 struck a body in #0");
}

/// OW1 cut 7p: a settled item rides the moving block of its own live room.
/// The block under an item in #1 moves 2 px a tick; in ten ticks the item
/// moves 20 px with it. Before, the carry read the sole live room: with two
/// rooms live the item stayed while its platform moved away.
#[test]
fn a_settled_item_rides_the_platform_of_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let mut platform = floor_at(380.0);
    platform.velocity = Vec2::new(2.0, 0.0);
    // The world holds the block where it is now: it came from 2 px back.
    platform.aabb = platform.aabb.translated(Vec2::new(2.0, 0.0));
    let (mut app, live) = two_live_rooms(Vec::new(), vec![platform], carry_or_wake_settled_items);
    let item = app
        .world_mut()
        .spawn((
            GroundItem::released(axe_spec(), Vec2::new(200.0, 380.0 - PICKUP_HALF), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT),
            SettledItem { impact_speed: 0.0 },
            InRoomInstance(live[1]),
        ))
        .id();
    for _ in 0..10 {
        app.update();
    }
    let x = app.world().get::<BodyKinematics>(item).unwrap().pos.x;
    assert!(app.world().get::<SettledItem>(item).is_some(), "the item in #1 woke: it found no support");
    assert_eq!(x, 220.0, "the item in #1 did not ride its platform");
}

/// A holder whose rig or art answers holds its item in that hand. A holder
/// with no answer holds it at the fixed hand offset: the named fallback, and
/// not the body centre.
#[test]
fn a_held_thing_is_in_the_answered_hand_else_at_the_fixed_hand() {
    let mut kin = BodyKinematics::default();
    kin.pos = Vec2::new(100.0, 200.0);
    kin.canonical_size = Vec2::new(20.0, 48.0);
    kin.facing = -1.0;
    let answered = Vec2::new(96.0, 216.0);
    assert_eq!(hand_or_fixed(Ok(Some(answered)), &kin).unwrap(), answered);
    let fixed = hand_or_fixed(Ok(None), &kin).unwrap();
    assert_eq!(fixed, ambition_mount::rider_hand_world_pos(kin.pos, kin.facing, kin.size().y));
    assert_ne!(fixed, kin.pos);
    kin.material = ae::frame::BodyMaterial::new(0.5,
        bevy::math::Mat2::from_cols(-Vec2::Y, -Vec2::X)).unwrap();
    let scaled = hand_or_fixed(Ok(None), &kin).unwrap();
    assert!(scaled.distance(Vec2::new(101.2, 204.32)) < 1e-4);
    assert_eq!(hand_or_fixed(Err(ae::frame::NumericFault::Precision), &kin),
        Err(ae::frame::NumericFault::Precision));
}

/// Where the body of the reach arms is. Its box is 24x40.
const REACH_AT: Vec2 = Vec2::new(100.0, 100.0);
/// An item at this offset touches the box of a body that lies along sideways
/// gravity (half 20x12), and does not touch its level box (half 12x20).
const REACH_UNDER_END: Vec2 = Vec2::new(34.0, 0.0);
/// An item at this offset touches the level box, and does not touch the box
/// of a body that lies along sideways gravity.
const REACH_BESIDE: Vec2 = Vec2::new(0.0, 34.0);

/// Press Attack with one item at `offset` from a body whose last step had the
/// DOWN `down`. Answer whether the body picked the item up.
fn picks_up_at(offset: Vec2, down: Option<Vec2>) -> bool {
    let mut app = App::new();
    app.add_systems(Update, pickup_held_item_system);
    let player = spawn_player(&mut app, REACH_AT);
    if let Some(down) = down {
        let mut body = *app.world().get::<BodyKinematics>(player).unwrap();
        body.material = ae::frame::BodyMaterial::new(1.0,
            Mat2::from_cols(Vec2::new(down.y, -down.x), down)).unwrap();
        *app.world_mut().get_mut::<BodyKinematics>(player).unwrap() = body;
        app.world_mut()
            .entity_mut(player)
            .insert(ambition_platformer2d_core::SweepSample::at_rest(body, down));
    }
    app.world_mut().spawn(GroundItem::released(axe_spec(), REACH_AT + offset, Vec2::ZERO, MINTED_ITEM_HALF_EXTENT));
    set_control(&mut app, player, true, false);
    app.update();
    app.world().get::<HeldItem>(player).is_some()
}

/// The premise of the reach arms: the two boxes disagree about each offset.
#[test]
fn the_reach_offsets_separate_the_level_box_from_the_turned_box() {
    let item = |offset: Vec2| ae::Aabb::new(REACH_AT + offset, MINTED_ITEM_HALF_EXTENT);
    let level = ae::Aabb::new(REACH_AT, Vec2::new(12.0, 20.0));
    let turned = ae::Aabb::new(REACH_AT, Vec2::new(20.0, 12.0));
    assert!(turned.strict_intersects(item(REACH_UNDER_END)) && !level.strict_intersects(item(REACH_UNDER_END)));
    assert!(level.strict_intersects(item(REACH_BESIDE)) && !turned.strict_intersects(item(REACH_BESIDE)));
}

#[test]
fn a_body_in_sideways_gravity_picks_up_the_item_its_own_box_touches() {
    assert!(
        picks_up_at(REACH_UNDER_END, Some(Vec2::new(1.0, 0.0))),
        "the item under the end of the body touches its box"
    );
}

#[test]
fn a_body_in_sideways_gravity_does_not_pick_up_an_item_beside_it() {
    assert!(
        !picks_up_at(REACH_BESIDE, Some(Vec2::new(1.0, 0.0))),
        "the item beside the body does not touch its box"
    );
}

/// The rule is the turn of the last step, not a swap of the two sides: a body
/// in normal gravity, and a body with no record of a step, reach with the
/// level box.
#[test]
fn a_level_body_picks_up_with_its_level_box() {
    for down in [Some(Vec2::new(0.0, 1.0)), None] {
        assert!(picks_up_at(REACH_BESIDE, down), "down {down:?}: the item touches the side of the level body");
        assert!(!picks_up_at(REACH_UNDER_END, down), "down {down:?}: the item is past the side of the level body");
    }
}

/// A THROW GOES THE WAY THE STICK POINTS, AS IN SMASH. Forward (and a centred
/// stick) throws ahead and a little up, back throws behind, up throws straight
/// up, down throws straight down. The stick flicked with the press is a smash
/// throw, faster; the same stick already held is a tilt throw. The gesture
/// interpreter decides which, as it decides a smash attack.
#[test]
fn a_throw_goes_the_way_the_stick_points_and_a_flick_throws_harder() {
    // The launch of a javelin thrown by a body facing right that moves at
    // `vel`, with the stick at `axis` on the press. `held_before` ticks of the
    // same stick come first (a stick already held is not a flick).
    fn launch(axis: ae::LocalAxes, held_before: usize, vel: Vec2) -> Vec2 {
        let mut app = App::new();
        app.insert_resource(ControlFrame::default());
        app.add_systems(
            Update,
            (
                pickup_held_item_system,
                throw_held_item_system,
                ambition_combat::moveset::resolve_attack_gestures,
            )
                .chain(),
        );
        let player = spawn_player(&mut app, Vec2::new(100.0, 100.0));
        let javelin = app
            .world_mut()
            .spawn(GroundItem::released(javelin_spec(), Vec2::new(100.0, 100.0), Vec2::ZERO, MINTED_ITEM_HALF_EXTENT))
            .id();
        set_control(&mut app, player, true, false);
        app.update();
        assert!(app.world().get::<HeldItem>(player).is_some(), "premise: the javelin is held");
        let control = |app: &mut App, pressed: bool| {
            let mut c = app.world_mut().get_mut::<ambition_characters::control::ActorControl>(player).unwrap();
            c.0.melee_pressed = pressed;
            c.0.attack_axis = axis;
        };
        for _ in 0..held_before {
            control(&mut app, false);
            app.update();
        }
        app.world_mut().get_mut::<BodyKinematics>(player).unwrap().vel = vel;
        control(&mut app, true);
        app.update();
        assert!(app.world().get::<HeldItem>(player).is_none(), "premise: the press threw the javelin");
        app.world().get::<BodyKinematics>(javelin).expect("the thrown javelin").vel
    }
    let held = 8;
    let forward = launch(ae::LocalAxes::ZERO, held, Vec2::ZERO);
    assert!(forward.x > 0.0 && forward.y < 0.0, "a centred stick throws ahead and up: {forward:?}");
    assert_eq!(launch(ae::LocalAxes::X, held, Vec2::ZERO), forward, "a held forward stick is the same tilt throw");
    let back = launch(ae::LocalAxes::new(-1.0, 0.0), held, Vec2::ZERO);
    assert_eq!(back, Vec2::new(-forward.x, forward.y), "back throws behind the body, as far");
    let up = launch(ae::LocalAxes::new(0.0, -1.0), held, Vec2::ZERO);
    assert!(up.x == 0.0 && up.y < -forward.length(), "up throws straight up, harder than ahead: {up:?}");
    let down = launch(ae::LocalAxes::new(0.0, 1.0), held, Vec2::ZERO);
    assert!(down.x == 0.0 && down.y > 0.0, "down throws straight down: {down:?}");

    let smash = launch(ae::LocalAxes::X, 0, Vec2::ZERO);
    assert_eq!(smash, forward * SMASH_THROW_SCALE, "the stick flicked with the press is a smash throw");

    let running = launch(ae::LocalAxes::ZERO, held, Vec2::new(300.0, 0.0));
    assert_eq!(running, forward + Vec2::new(300.0 * THROW_MOMENTUM, 0.0), "a throw on the run keeps part of the run");
}

#[test]
fn pickup_and_release_keep_the_items_material_and_replace_its_world_presence() {
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system, project_item_body_presence).chain());
    let holder = spawn_player(&mut app, Vec2::new(100.0, 100.0));
    let item = app.world_mut().spawn(GroundItem::at_rest(axe_spec(), Vec2::new(100.0, 100.0), Vec2::splat(8.0))).id();
    let material = ae::frame::BodyMaterial::new(2.0, bevy::math::Mat2::from_cols(-Vec2::X, Vec2::Y)).unwrap();
    app.world_mut().get_mut::<BodyKinematics>(item).unwrap().material = material;
    set_control(&mut app, holder, true, false);
    app.update();
    assert!(app.world().get::<ae::BodyInStorage>(item).is_some());
    assert_eq!(app.world().get::<BodyKinematics>(item).unwrap().material, material);
    let holder_material = ae::frame::BodyMaterial::new(0.5, bevy::math::Mat2::from_angle(0.35)
        * bevy::math::Mat2::from_cols(-Vec2::X, Vec2::Y)).unwrap();
    {
        let mut holder = app.world_mut().get_mut::<BodyKinematics>(holder).unwrap();
        holder.pos.x = 250.0;
        holder.material = holder_material;
    }
    set_control(&mut app, holder, true, true);
    app.update();
    assert!(app.world().get::<ae::BodyInStorage>(item).is_none());
    let released = app.world().get::<BodyKinematics>(item).unwrap();
    assert_eq!(released.material, material.carried(holder_material.at(Vec2::ZERO).unwrap()).unwrap());
    assert_eq!(released.canonical_size, Vec2::splat(16.0));
    assert!(released.pos.x > 200.0);
    assert_eq!(app.world().get::<ae::SweepSample>(item).unwrap().time, [1.0, 1.0]);
}

#[test]
fn an_item_impact_caps_large_finite_momentum_without_losing_its_direction() {
    let mut body = BodyKinematics { vel: Vec2::splat(f32::MAX), ..Default::default() };
    rebound_item(&mut body, 0.5, 100.0);
    assert!(body.vel.is_finite() && body.vel.x < 0.0 && body.vel.y < 0.0);
    assert!((body.vel.length() - 100.0).abs() < 1.0e-4);
}


#[test]
fn a_hand_releases_in_the_far_chart_before_the_holders_root_crosses() {
    use ae::frame::{PortalAperture, PortalFrame};
    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system, project_item_body_presence).chain());
    let holder = spawn_player(&mut app, Vec2::new(140.0, 100.0));
    let item = app.world_mut().spawn(GroundItem::at_rest(axe_spec(), Vec2::new(140.0, 100.0), Vec2::splat(3.0))).id();
    set_control(&mut app, holder, true, false);
    app.update();
    let mut geometry = BodyGeometry::new();
    geometry.add_pair(None, (
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(150.0, 100.0), -Vec2::X), half_length: 80.0 },
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 100.0), Vec2::X), half_length: 40.0 },
    ), ambition_platformer2d_core::frame::MapConvention::Reflection);
    let map = geometry.links_in(None)[0].map().unwrap();
    app.insert_resource(geometry);
    set_control(&mut app, holder, true, true);
    app.update();
    let body = *app.world().get::<BodyKinematics>(item).unwrap();
    assert!(app.world().get::<ItemCustody>(item).unwrap().in_world());
    assert!(app.world().get::<HeldItem>(holder).is_none());
    assert!(app.world().get::<ae::BodyInStorage>(item).is_none());
    assert_eq!(app.world().get::<BodyKinematics>(holder).unwrap().material, ae::frame::BodyMaterial::IDENTITY);
    assert_eq!(app.world().get::<BodyKinematics>(holder).unwrap().pos.x, 140.0);
    assert_eq!(body.pos, map.point(Vec2::new(140.0 + THROW_AHEAD, 100.0)).unwrap());
    assert_eq!(body.material, ae::frame::BodyMaterial::IDENTITY.carried(map).unwrap());
    assert_eq!(body.vel, map.vector(THROW_FORWARD).unwrap());
    assert_eq!(body.canonical_size, Vec2::splat(6.0));
    assert_eq!(app.world().get::<ae::SweepSample>(item).unwrap().time, [1.0, 1.0]);
}

#[test]
fn a_refused_release_keeps_the_object_and_hand_and_does_not_mint() {
    use ae::frame::thread::PieceBudget;
    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    let mut app = App::new();
    app.insert_resource(ControlFrame::default());
    app.add_systems(Update, (pickup_held_item_system, throw_held_item_system, project_item_body_presence).chain());
    let holder = spawn_player(&mut app, Vec2::splat(100.0));
    let item = app.world_mut().spawn(GroundItem::at_rest(axe_spec(), Vec2::splat(100.0), Vec2::splat(3.0))).id();
    set_control(&mut app, holder, true, false);
    app.update();
    let before = *app.world().get::<BodyKinematics>(item).unwrap();
    let mut geometry = BodyGeometry::new();
    geometry.set_body_budget(item, PieceBudget { max_pieces: 0, ..PieceBudget::COMPOSED });
    app.insert_resource(geometry);
    set_control(&mut app, holder, true, true);
    app.update();
    assert_eq!(*app.world().get::<BodyKinematics>(item).unwrap(), before);
    assert!(app.world().get::<ItemCustody>(item).unwrap().held_by(holder));
    assert!(app.world().get::<HeldItem>(holder).is_some());
    assert!(app.world().get::<ReleasedAs>(item).is_none());
    assert!(app.world().get::<ae::BodyInStorage>(item).is_some());
    assert_eq!(app.world_mut().query::<&GroundItem>().iter(app.world()).count(), 1);
    {
        let mut geometry = app.world_mut().resource_mut::<BodyGeometry>();
        geometry.set_body_budget(item, PieceBudget::COMPOSED);
        geometry.set_body_budget(holder, PieceBudget { max_pieces: 0, ..PieceBudget::COMPOSED });
    }
    set_control(&mut app, holder, true, true);
    app.update();
    assert!(app.world().get::<ItemCustody>(item).unwrap().in_world());
}


#[test]
fn a_settled_rotated_item_wakes_when_only_its_aabb_corner_has_support() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(),
        ae::RoomGeometry(ae::World::new("corner", Vec2::splat(800.0), Vec2::ZERO,
            vec![ae::Block::solid("false corner support", Vec2::new(90.0, 110.0), Vec2::new(3.0, 10.0))])));
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, carry_or_wake_settled_items);
    let item = app.world_mut().spawn((GroundItem::released(axe_spec(), Vec2::splat(100.0), Vec2::ZERO, Vec2::new(12.0, 2.0)),
        SettledItem::default(), InRoomInstance(LiveRoomInstance::ACTIVATION))).id();
    app.world_mut().get_mut::<BodyKinematics>(item).unwrap().material = ae::frame::BodyMaterial::new(
        1.0, bevy::math::Mat2::from_angle(std::f32::consts::FRAC_PI_4)).unwrap();
    app.update();
    assert!(app.world().get::<SettledItem>(item).is_none());
    assert_eq!(app.world().get::<BodyKinematics>(item).unwrap().pos, Vec2::splat(100.0));
}

#[test]
fn a_settled_item_rides_far_side_support_and_keeps_its_pose_on_refusal() {
    use ambition_platformer2d_shared_tangle::{body::geometry::BodyGeometry,
        lifecycle::{InRoomInstance, LiveRoomInstance}};
    use ae::frame::{PortalAperture, PortalFrame, thread::PieceBudget};
    let mut app = App::new();
    let room = LiveRoomInstance::ACTIVATION;
    let mut platform = ae::Block::solid("far support", Vec2::new(502.0, 104.0), Vec2::new(10.0, 8.0));
    platform.velocity = Vec2::new(2.0, 0.0);
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(),
        ae::RoomGeometry(ae::World::new("far support", Vec2::splat(800.0), Vec2::ZERO, vec![platform])));
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, carry_or_wake_settled_items);
    let item = app.world_mut().spawn((GroundItem::released(axe_spec(), Vec2::new(140.0, 100.0), Vec2::ZERO, Vec2::new(16.0, 8.0)),
        SettledItem::default(), InRoomInstance(room))).id();
    let before = *app.world().get::<BodyKinematics>(item).unwrap();
    let mut geometry = BodyGeometry::new();
    geometry.add_pair(Some(room), (
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(150.0, 100.0), -Vec2::X), half_length: 40.0 },
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 100.0), Vec2::X), half_length: 20.0 }), ambition_platformer2d_core::frame::MapConvention::Rotation);
    geometry.set_body_budget(item, PieceBudget { max_pieces: 0, ..PieceBudget::COMPOSED });
    app.insert_resource(geometry);
    app.update();
    assert_eq!(*app.world().get::<BodyKinematics>(item).unwrap(), before);
    assert!(app.world().get::<SettledItem>(item).is_some());
    app.world_mut().resource_mut::<BodyGeometry>().set_body_budget(item, PieceBudget::COMPOSED);
    app.update();
    let after = app.world().get::<BodyKinematics>(item).unwrap();
    assert_eq!(after.pos, Vec2::new(144.0, 100.0));
    assert_eq!(after.material, before.material);
    assert!(app.world().get::<SettledItem>(item).is_some());
}

/// An item whose holder is gone (a stock lost, a body despawned) comes back
/// where it was taken, and falls: the one way an object outlives its holder.
#[test]
fn an_item_whose_holder_is_gone_comes_back_where_it_was_taken() {
    let mut app = App::new();
    app.add_systems(Update, return_released_items);
    let holder = app.world_mut().spawn_empty().id();
    let at = Vec2::new(140.0, 60.0);
    let item = app
        .world_mut()
        .spawn((GroundItem::at_rest(axe_spec(), at, Vec2::splat(8.0)), SettledItem::default()))
        .id();
    app.world_mut().entity_mut(item).insert(ItemCustody::Held { holder });
    app.world_mut().despawn(holder);
    app.update();
    assert_eq!(app.world().get::<ItemCustody>(item), Some(&ItemCustody::InWorld));
    assert_eq!(app.world().get::<BodyKinematics>(item).map(|body| body.pos), Some(at));
    assert!(app.world().get::<SettledItem>(item).is_none(), "it is back under gravity");
}

/// Portal M2d: a settled item its platform carries into a wall mouth is
/// carried through by its own owner, as a flying item is: it comes out of
/// the exit with the platform's carry turned by the pair. Transit moves no
/// root, so before this the item rode on into the mouth's wall.
#[cfg(feature = "portal")]
#[test]
fn a_settled_item_its_platform_carries_into_a_mouth_comes_out_of_the_exit() {
    use ambition_portal2d::{PlacedPortal, PortalChannel, PortalChannelColor, PortalTuning};
    use ambition_platformer2d_shared_tangle::{body::geometry::BodyGeometry, lifecycle::{InRoomInstance, LiveRoomInstance}};
    let room = LiveRoomInstance::ACTIVATION;
    let half = MINTED_ITEM_HALF_EXTENT;
    let mut app = App::new();
    let mut platform = ae::Block::solid("platform", Vec2::new(0.0, 380.0), Vec2::new(400.0, 20.0));
    platform.velocity = Vec2::new(6.0, 0.0);
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(),
        ae::RoomGeometry(ae::World::new("carry", Vec2::splat(800.0), Vec2::ZERO, vec![platform])));
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.insert_resource(PortalTuning { min_exit_speed: 0.0, ..PortalTuning::default() });
    app.add_message::<ambition_portal2d::PortalBodyTransited>();
    let mouth = PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Purple),
        Vec2::new(300.0, 360.0), -Vec2::X, 40.0).unwrap();
    let exit = PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Yellow),
        Vec2::new(100.0, 200.0), Vec2::X, 40.0).unwrap();
    let mut geometry = BodyGeometry::new();
    geometry.add_pair(Some(room), (mouth.aperture(), exit.aperture()), mouth.convention);
    app.insert_resource(geometry);
    app.world_mut().spawn((mouth, InRoomInstance(room)));
    app.world_mut().spawn((exit, InRoomInstance(room)));
    app.add_systems(Update, carry_or_wake_settled_items);
    let at = Vec2::new(297.0, 380.0 - half.y);
    let item = app.world_mut().spawn((GroundItem::released(axe_spec(), at, Vec2::ZERO, half), SettledItem::default(), InRoomInstance(room))).id();
    app.update();
    let after = *app.world().get::<BodyKinematics>(item).unwrap();
    assert!((after.pos.y - 200.0).abs() < 40.0 && after.pos.x >= 100.0 && after.pos.x < 140.0,
        "out of the exit: {after:?}");
    let crossed: Vec<_> = app.world().resource::<Messages<ambition_portal2d::PortalBodyTransited>>()
        .iter_current_update_messages().filter(|message| message.body == item).collect();
    assert_eq!(crossed.len(), 1, "the crossing is published once");
    // Control: with no pair, the platform carries it its 6 px.
    let mut still = App::new();
    let mut platform = ae::Block::solid("platform", Vec2::new(0.0, 380.0), Vec2::new(400.0, 20.0));
    platform.velocity = Vec2::new(6.0, 0.0);
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(still.world_mut(),
        ae::RoomGeometry(ae::World::new("carry", Vec2::splat(800.0), Vec2::ZERO, vec![platform])));
    still.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    still.add_systems(Update, carry_or_wake_settled_items);
    let item = still.world_mut().spawn((GroundItem::released(axe_spec(), at, Vec2::ZERO, half), SettledItem::default())).id();
    still.update();
    assert_eq!(still.world().get::<BodyKinematics>(item).unwrap().pos, at + Vec2::new(6.0, 0.0));
}
