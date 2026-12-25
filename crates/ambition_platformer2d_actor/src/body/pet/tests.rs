use super::*;
use ambition_vfx::vfx::VfxInRoom;
use ambition_characters::actor::character_catalog::CharacterCatalogFragment;
use ambition_characters::prepared::{CharacterCatalogAppExt, PreparedCharacterRegistry};
use ambition_combat::components::ActorIdentity;
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_platformer2d_core as ae;
use bevy::prelude::{App, Update};

/// The prepared cast includes all three heart styles and a non-pettable NPC.
fn cast() -> PreparedCharacterRegistry {
    let text = r#"(
            brain_presets: { "idle": StandStill },
            action_set_presets: { "peaceful": (move_style: Walk) },
            characters: {
                "good_dog": (
                    display_name: "Good Dog",
                    manifest: "sprites/dog.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                    petting: Some((sound: Some("npc.dog.woof"))),
                ),
                "circuit_dog": (
                    display_name: "Circuit Dog",
                    manifest: "sprites/circuit_dog.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                    petting: Some((affection_effect: CircuitHearts)),
                ),
                "digital_dog": (
                    display_name: "Digital Dog",
                    manifest: "sprites/digital_dog.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                    petting: Some((affection_effect: DigitalHearts)),
                ),
                "shopkeeper": (
                    display_name: "Shopkeeper",
                    manifest: "sprites/shop.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                ),
            },
        )"#;
    let mut app = App::new();
    app.register_character_catalog_fragment(
        CharacterCatalogFragment::from_ron("fixture", Some("good_dog"), text).expect("the fixture catalog parses"),
    );
    app.finish();
    app.world().resource::<PreparedCharacterRegistry>().clone()
}

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.insert_resource(cast());
    app.insert_resource(ambition_time::WorldTime::new(0.0, 1.0 / 60.0));
    app.add_message::<PetRequested>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_systems(
        Update,
        // The production order: the pet's chain in `GameplayEffects`.
        (apply_pet_requests, advance_pet_beats, project_pet_holds).chain(),
    );
    app
}

/// The mark the pet's walk steers the petter to.
fn walk_mark(app: &App, petter: Entity) -> Option<ae::Vec2> {
    app.world()
        .get::<CommandedMove>(petter)
        .map(|command| command.target)
}

/// Stand the petter on its walk's mark. This fixture runs no integrator, so
/// the walk itself is the composed game's to witness
/// (`talking_to_the_dog_offers_a_pet_that_holds_both_still_until_it_ends`).
fn arrive(app: &mut App, petter: Entity) {
    let mark = walk_mark(app, petter).expect("the petter is walking to a mark");
    app.world_mut().get_mut::<BodyKinematics>(petter).unwrap().pos = mark;
}

/// Where this update's hearts are.
fn hearts_at(app: &App) -> Option<ae::Vec2> {
    app.world()
        .resource::<bevy::ecs::message::Messages<VfxInRoom>>()
        .iter_current_update_messages()
        .find_map(|message| match &message.vfx {
            VfxMessage::Hearts { pos, .. } => Some(*pos),
            _ => None,
        })
}

/// A pet in a frame whose DOWN is `down`. The petter starts 30 px from the
/// dog on the side axis of that frame, on its positive side.
///
/// Returns what the frame decides: the facing of the dog at the request, how
/// far the mark is from the dog on the side axis, how far the mark is from
/// the petter's own height on DOWN, the facing of the petter in the gesture,
/// and where the hearts are from the dog's centre (side axis, DOWN).
fn pet_in_a_frame(down: ae::Vec2) -> (f32, f32, f32, f32, (f32, f32)) {
    let mut app = app();
    let frame = ae::AccelerationFrame::new(down);
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let start = dog_at + frame.side * 30.0;
    let player = spawn_player(&mut app, start);
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    let mut resolved = ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
    resolved.publish_resolved_frame(ae::MotionFrame::from_direction(down, 900.0));
    app.world_mut().entity_mut(player).insert(resolved);

    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    let dog_facing = app.world().get::<BodyKinematics>(dog).unwrap().facing;
    let mark = walk_mark(&app, player).expect("the petter walks to a mark");

    arrive(&mut app, player);
    app.update();
    assert!(anim(&app, player).petting, "down {down:?}: the petter on its mark does not pet");
    let hearts = hearts_at(&app).expect("the pet shows hearts") - dog_at;
    (
        dog_facing,
        (mark - dog_at).dot(frame.side),
        (mark - start).dot(down),
        app.world().get::<BodyKinematics>(player).unwrap().facing,
        (hearts.dot(frame.side), hearts.dot(down)),
    )
}

/// The pet is in the frame of the petter.
///
/// The control is normal gravity, where the side axis is world x. The
/// subjects are flipped gravity, which the shipped game has where the dog is
/// (`central_hub_complex`), and sideways gravity. Each facing is a sign on
/// the side axis, so the three results are the same numbers.
///
/// A pet on world x fails each subject another way. Flipped: the side of the
/// dog is the sign of world x, which is the opposite sign on the side axis,
/// so both bodies look away. Sideways: the mark is 30 px off the petter's own
/// height, in the air beside the dog.
#[test]
fn a_pet_is_in_the_frame_of_the_petter() {
    // The dog is 64 x 48 on the world axes, and its box is not turned here.
    for (down, dog_half_on_side, dog_half_on_down) in [
        (ae::Vec2::new(0.0, 1.0), 32.0, 24.0),
        (ae::Vec2::new(0.0, -1.0), 32.0, 24.0),
        (ae::Vec2::new(1.0, 0.0), 24.0, 32.0),
    ] {
        let (dog_facing, mark_on_side, mark_on_down, petter_facing, hearts) = pet_in_a_frame(down);
        assert_eq!(dog_facing, 1.0, "down {down:?}: the dog does not turn to the side the petter is on");
        assert!(
            mark_on_side > dog_half_on_side,
            "down {down:?}: the mark is {mark_on_side} from the dog on the side axis, inside its half {dog_half_on_side}"
        );
        assert_eq!(mark_on_down, 0.0, "down {down:?}: the mark is not at the petter's own height");
        assert_eq!(petter_facing, -1.0, "down {down:?}: the petter does not face the dog");
        assert_eq!(
            hearts,
            (dog_half_on_side, -dog_half_on_down),
            "down {down:?}: the hearts are not at the top of the dog's front"
        );
    }
}

/// A hit that moves `body`: the recoil lock a strike opens.
fn knock(app: &mut App, body: Entity) {
    app.world_mut()
        .entity_mut(body)
        .entry::<BodyCombat>()
        .or_default()
        .get_mut()
        .recoil_lock_timer = 0.3;
}

fn hearts(app: &App) -> usize {
    app.world()
        .resource::<bevy::ecs::message::Messages<VfxInRoom>>()
        .iter_current_update_messages().map(|m| &m.vfx)
        .filter(|message| matches!(message, VfxMessage::Hearts { .. }))
        .count()
}

/// All styles take the same request, wait for arrival, and emit the same
/// number of hearts exactly once. Omitted content defaults to organic hearts.
#[test]
fn petting_selects_only_the_affection_artwork() {
    for (character, expected) in [
        ("good_dog", HeartStyle::Organic),
        ("circuit_dog", HeartStyle::Circuit),
        ("digital_dog", HeartStyle::Digital),
    ] {
        let mut app = app();
        let dog_at = ae::Vec2::new(100.0, 100.0);
        let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
        let dog = spawn_character(&mut app, dog_at, character);
        ask_for_a_pet(&mut app, character);
        app.update();
        assert_eq!(hearts(&app), 0, "the gesture has not started");
        arrive(&mut app, player);
        app.update();
        let emitted: Vec<_> = app.world()
            .resource::<bevy::ecs::message::Messages<VfxInRoom>>()
            .iter_current_update_messages()
            .filter_map(|message| match &message.vfx {
                VfxMessage::Hearts { count, style, .. } => Some((*count, *style)),
                _ => None,
            }).collect();
        assert_eq!(emitted, vec![(5, expected)]);
        assert!(anim(&app, player).petting && anim(&app, dog).petted);
        assert_eq!(app.world().get::<PetBeat>(player).map(|beat| beat.stage),
            Some(PetStage::Gesture { remaining: PET_SECONDS }));
        app.update();
        assert_eq!(hearts(&app), 0, "no repeated emission during the gesture");
    }
}

const PLAYER: &str = "player";

fn sim_id(name: &str) -> SimId {
    SimId::placement(name)
}

fn spawn_player(app: &mut App, pos: ae::Vec2) -> Entity {
    let scratch = ambition_platformer2d_core::BodyClusterScratch::new_with_abilities(pos, ae::AbilitySet::sandbox_all());
    let bundle = crate::avatar::PlayerSimulationBundle::from_scratch(
        scratch,
        ambition_characters::actor::Health::new(10),
    );
    app.world_mut().spawn(bundle).insert(sim_id(PLAYER)).id()
}

/// The conversation's `<<pet>>`: the player pets `petted`.
fn ask_for_a_pet(app: &mut App, petted: &str) {
    app.world_mut().write_message(PetRequested {
        petter: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id(PLAYER), None),
        petted: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id(petted), None),
    });
}

/// A peaceful catalog character standing at `pos`, facing away from +x.
fn spawn_character(app: &mut App, pos: ae::Vec2, character_id: &str) -> Entity {
    let size = ae::Vec2::new(64.0, 48.0);
    let interactable = ambition_interaction::Interactable::new(
        "placement",
        "Greet",
        ae::Aabb::new(pos, size),
        ambition_interaction::InteractionKind::Npc {
            character_id: Some(character_id.to_string()),
            dialogue_id: None,
            patrol_radius: 0.0,
            patrol_path_id: None,
            brain_override: None,
        },
    );
    app.world_mut()
        .spawn((
            FeatureSimEntity,
            CenteredAabb::from_center_size(pos, size),
            ActorDisposition::Peaceful,
            ActorIdentity::new("placement", character_id),
            ActorInteraction { interactable },
            sim_id(character_id),
            BodyKinematics { material: Default::default(),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: size,
                facing: -1.0,
            },
            BodyAnimFacts::default(),
        ))
        .id()
}

fn anim(app: &App, body: Entity) -> BodyAnimFacts {
    app.world()
        .get::<BodyAnimFacts>(body)
        .expect("a body")
        .clone()
}

fn gesture_held(app: &App, body: Entity) -> bool {
    app.world()
        .get::<ControlHolds>(body)
        .is_some_and(|holds| holds.holds(ControlHold::Gesture))
}

/// The pet walks the petter to the petted body's front, and pets on arrival.
///
/// The control is the arrival: the gesture, the facing and the hearts. The
/// subject is the request's own tick: the petter has not moved (the pet used
/// to write its position to the mark in one tick), it walks toward the mark,
/// and both bodies are held while it does.
#[test]
fn a_pet_walks_the_petter_to_the_front_and_pets_on_arrival() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let start = dog_at + ae::Vec2::new(30.0, 0.0);
    let player = spawn_player(&mut app, start);
    let dog = spawn_character(&mut app, dog_at, "good_dog");

    ask_for_a_pet(&mut app, "good_dog");
    app.update();

    let player_kin = app.world().get::<BodyKinematics>(player).unwrap();
    assert_eq!(player_kin.pos, start, "the petter was moved to the mark in one tick");
    let mark = walk_mark(&app, player).expect("the petter walks to the dog's front");
    assert!(mark.x > dog_at.x + 32.0, "the mark is the dog's front, on the petter's side");
    assert_eq!(
        (anim(&app, player).petting, anim(&app, dog).petted),
        (false, false),
        "the gesture waits for the walk"
    );
    assert!(
        gesture_held(&app, player) && gesture_held(&app, dog),
        "both are held while the petter walks"
    );
    assert_eq!(
        app.world().get::<BodyKinematics>(dog).unwrap().facing,
        1.0,
        "the dog turns to the petter at once"
    );

    arrive(&mut app, player);
    app.update();

    assert!(anim(&app, player).petting, "the player pets");
    assert!(anim(&app, dog).petted, "the dog is petted");
    assert_eq!(
        app.world().get::<PetBeat>(player).map(|beat| beat.stage),
        Some(PetStage::Gesture { remaining: PET_SECONDS }),
        "the beat owns the gesture's length"
    );
    assert!(walk_mark(&app, player).is_none(), "the walk is over");
    assert!(
        gesture_held(&app, player) && gesture_held(&app, dog),
        "both are held still"
    );
    assert_eq!(
        app.world().get::<BodyKinematics>(player).unwrap().facing,
        -1.0,
        "the player faces the dog"
    );
    assert_eq!(hearts(&app), 1, "the pet shows hearts");
}

/// A hit that moves the petter during the walk ends the pet: the walk stops,
/// both bodies are let go, and arriving later pets nothing. The control is
/// the same walk with no hit, which pets on arrival (above).
#[test]
fn a_hit_during_the_walk_interrupts_the_pet() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    let mark = walk_mark(&app, player).expect("the walk started");

    knock(&mut app, player);
    app.update();

    assert!(walk_mark(&app, player).is_none(), "the walk went on after the hit");
    assert!(app.world().get::<PetBeat>(player).is_none(), "the pet went on after the hit");
    assert!(
        !gesture_held(&app, player) && !gesture_held(&app, dog),
        "the interrupted pet kept a body held"
    );
    app.world_mut().get_mut::<BodyKinematics>(player).unwrap().pos.x = mark.x;
    app.update();
    assert_eq!(
        (anim(&app, player).petting, anim(&app, dog).petted),
        (false, false),
        "an interrupted pet started its gesture anyway"
    );
}

/// A hit during the gesture stops it on both bodies.
#[test]
fn a_hit_during_the_gesture_interrupts_the_pet() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    arrive(&mut app, player);
    app.update();
    assert!(anim(&app, dog).petted, "control: the gesture plays");

    knock(&mut app, dog);
    app.update();

    assert_eq!(
        (anim(&app, player).petting, anim(&app, dog).petted),
        (false, false),
        "the gesture played on through a hit"
    );
    assert!(
        !gesture_held(&app, player) && !gesture_held(&app, dog),
        "the interrupted gesture kept a body held"
    );
}

/// A walk that cannot arrive (a wall, a ledge) gives up and lets both go.
#[test]
fn a_walk_that_does_not_arrive_gives_up() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    assert!(gesture_held(&app, player), "control: the walk holds the petter");

    // No integrator runs here, so the petter never moves.
    for _ in 0..(60.0 * (1.0 + 60.0 / PET_WALK_SPEED)) as usize + 2 {
        app.update();
    }

    assert!(app.world().get::<PetBeat>(player).is_none(), "a blocked walk never gave up");
    assert!(
        !gesture_held(&app, player) && !gesture_held(&app, dog),
        "a blocked walk kept a body held"
    );
}

#[test]
fn a_dog_in_a_narrow_space_is_petted_from_the_petters_current_position() {
    let mut app = app();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ae::RoomGeometry(ae::World::new(
            "dog alcove", ae::Vec2::splat(300.0), ae::Vec2::ZERO,
            vec![
                ae::Block::solid("left", ae::Vec2::ZERO, ae::Vec2::new(60.0, 300.0)),
                ae::Block::solid("right", ae::Vec2::new(150.0, 0.0), ae::Vec2::splat(300.0)),
            ],
        )),
    );
    let start = ae::Vec2::new(125.0, 100.0);
    let player = spawn_player(&mut app, start);
    let dog = spawn_character(&mut app, ae::Vec2::splat(100.0), "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    assert!(anim(&app, dog).petted);
    assert!(walk_mark(&app, player).is_none());
    assert_eq!(app.world().get::<BodyKinematics>(player).unwrap().pos, start);
}

#[test]
fn a_character_without_a_petting_row_is_not_petted() {
    let mut app = app();
    let at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, at + ae::Vec2::new(30.0, 0.0));
    let shopkeeper = spawn_character(&mut app, at, "shopkeeper");

    ask_for_a_pet(&mut app, "shopkeeper");
    app.update();

    assert!(!anim(&app, player).petting);
    assert!(!anim(&app, shopkeeper).petted);
    assert!(!gesture_held(&app, player));
}

/// A pet asked for while one is running does not restart it.
#[test]
fn a_second_pet_during_the_first_changes_nothing() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    arrive(&mut app, player);
    app.update();
    let stage = |app: &App| app.world().get::<PetBeat>(player).map(|beat| beat.stage);
    let Some(PetStage::Gesture { remaining }) = stage(&app) else {
        panic!("control: the first pet is in its gesture");
    };

    ask_for_a_pet(&mut app, "good_dog");
    app.update();

    assert_eq!(
        stage(&app),
        Some(PetStage::Gesture { remaining: remaining - 1.0 / 60.0 }),
        "the second pet restarted the running one"
    );
    assert!(anim(&app, dog).petted);
}

/// The projection lets go of the gesture's own hold bit and no other.
#[test]
fn the_gesture_hold_lets_go_when_the_pet_ends_and_only_its_own_bit() {
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.add_systems(Update, project_pet_holds);
    let body = app
        .world_mut()
        .spawn((
            BodyAnimFacts::default(),
            PetBeat {
                petted: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id("good_dog"), None),
                mark: 0.0,
                side: 1.0,
                stage: PetStage::Gesture { remaining: 1.0 },
            },
            ControlHolds::only(ControlHold::Conversation),
        ))
        .id();

    app.update();
    assert!(gesture_held(&app, body), "a running pet holds the body");
    assert!(anim(&app, body).petting, "and poses it");

    app.world_mut().entity_mut(body).remove::<PetBeat>();
    app.update();
    let holds = app
        .world()
        .get::<ControlHolds>(body)
        .expect("the conversation still holds it");
    assert!(!holds.holds(ControlHold::Gesture), "the pet let go");
    assert!(!anim(&app, body).petting, "the pose went with the beat");
    assert!(
        holds.holds(ControlHold::Conversation),
        "and left the conversation's hold alone"
    );
}

/// A pet in its gesture, for the despawn arms below.
fn a_pet_in_its_gesture() -> (App, Entity, Entity) {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::new(30.0, 0.0));
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    arrive(&mut app, player);
    app.update();
    assert!(
        anim(&app, player).petting && anim(&app, dog).petted,
        "control: the gesture plays on both bodies"
    );
    assert!(gesture_held(&app, player) && gesture_held(&app, dog), "control: both are held");
    (app, player, dog)
}

/// The petted body goes away during the gesture: the petter is let go on
/// the next tick, and nothing of the pet is left on it.
#[test]
fn the_petter_is_let_go_when_the_petted_body_goes_away() {
    let (mut app, player, dog) = a_pet_in_its_gesture();
    app.world_mut().despawn(dog);
    app.update();
    assert!(app.world().get::<PetBeat>(player).is_none(), "the beat outlived the dog");
    assert!(!anim(&app, player).petting, "the petter kept petting nothing");
    assert!(!gesture_held(&app, player), "the petter kept its hold");
}

/// The petter goes away during the gesture: the petted body is let go on the
/// next tick. It has no pet state of its own to run down.
#[test]
fn the_petted_body_is_let_go_when_the_petter_goes_away() {
    let (mut app, player, dog) = a_pet_in_its_gesture();
    app.world_mut().despawn(player);
    app.update();
    assert!(!anim(&app, dog).petted, "the dog kept being petted by nobody");
    assert!(!gesture_held(&app, dog), "the dog kept its hold");
}

/// A hand that trails the petter does not reach: there is no reach, so the
/// box mark answers. A reach from it puts the petter on the petted body.
#[test]
fn a_hand_behind_the_petters_feet_is_not_a_reach() {
    assert_eq!(reach_of(10.0, 28.0, 4.0), Some(42.0));
    // The near hand of `player_robot_v2` in its `interact` row: 17 behind
    // its feet.
    assert_eq!(reach_of(10.0, 28.0, -17.0), None);
    assert_eq!(reach_of(10.0, 28.0, 0.0), None);
}

#[test]
fn a_refused_second_participant_cancels_without_stopping_the_first() {
    let mut app = app();
    let dog_at = ae::Vec2::new(100.0, 100.0);
    let player = spawn_player(&mut app, dog_at + ae::Vec2::X * 30.0);
    let dog = spawn_character(&mut app, dog_at, "good_dog");
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    arrive(&mut app, player);
    app.world_mut().get_mut::<BodyKinematics>(player).unwrap().vel = ae::Vec2::X * 23.0;
    app.world_mut().get_mut::<BodyKinematics>(dog).unwrap().vel = ae::Vec2::X * 31.0;
    app.world_mut().entity_mut(dog).insert(ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration(ae::Vec2::splat(f32::NAN)));
    let before = *app.world().get::<BodyKinematics>(player).unwrap();
    let dog_before = *app.world().get::<BodyKinematics>(dog).unwrap();
    app.update();
    assert_eq!(*app.world().get::<BodyKinematics>(player).unwrap(), before);
    assert_eq!(*app.world().get::<BodyKinematics>(dog).unwrap(), dog_before);
    assert!(app.world().get::<PetBeat>(player).is_none());
    assert!(app.world().get::<CommandedMove>(player).is_none());
    assert!(!gesture_held(&app, player) && !gesture_held(&app, dog));
    app.world_mut().entity_mut(dog).remove::<ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration>();
    ask_for_a_pet(&mut app, "good_dog");
    app.update();
    if walk_mark(&app, player).is_some() { arrive(&mut app, player); }
    app.update();
    assert!(matches!(app.world().get::<PetBeat>(player).map(|beat| beat.stage), Some(PetStage::Gesture { .. })));
}
