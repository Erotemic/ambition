//! The hold adapter in a tiny App: a native entry submits one
//! `BodyHold::Seize` for its body, through the real host, and
//! `lower_body_holds` lowers it.

use super::*;
use ambition_extension_host::{ExtensionHostPlugin, ExtensionInvocations};
use ambition_extension_sdk::{
    wire, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation, Limits,
    ModuleDescriptor, ModuleKey, Port, PortKey, PortRole, TriggerBinding,
};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::ecs::schedule::ScheduleLabel;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Sim;

/// The body that asks for the seize.
#[derive(Component)]
struct Seizes;

struct Poke;
impl Port for Poke {
    const KEY: PortKey = PortKey::new("test.seize_poke", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = u32;
    fn encode(v: &u32, out: &mut Vec<u8>) {
        wire::put_u32(out, *v);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<u32, wire::WireError> {
        r.u32()
    }
}

/// The reach of the fixture's seize, on the captor's own axes: 100 ahead, a
/// box 120 long on the captor's floor and 20 tall. It is NOT square, so a
/// reach that turns its centre and not its half extents is seen.
const REACH_OFFSET: [f32; 2] = [100.0, 0.0];
const REACH_HALF: [f32; 2] = [60.0, 10.0];

fn seize(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    inv.submit::<BodyHoldPort>(BodyHold::Seize {
        reach_offset: REACH_OFFSET,
        reach_half: REACH_HALF,
        hold_at: None,
        hold_offset: [20.0, 0.0],
        hold_s: 2.0,
    })
}

fn collect_pokes(mut invocations: ResMut<ExtensionInvocations>, bodies: Query<Entity, With<Seizes>>) {
    for entity in &bodies {
        invocations.trigger::<Poke>(&BOSS_CONDUCT, "go", entity, None, true, 0);
    }
}

fn framed(down: ae::Vec2) -> ResolvedMotionFrame {
    let mut frame = ResolvedMotionFrame::default();
    frame.publish_resolved_frame(ae::MotionFrame::from_direction(down, 900.0));
    frame
}

/// One captor at the origin that faces `facing` under gravity `down`, and one
/// victim at `victim_at`. Returns whether the seize caught the victim.
fn seizes(down: ae::Vec2, facing: f32, victim_at: ae::Vec2) -> bool {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<ambition_time::SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .add_message::<crate::capture::CaptureCarryRequested>()
        .add_message::<crate::capture::CapturePummelRequested>()
        .add_message::<crate::capture::CaptureThrowRequested>()
        .install_extension_trigger::<Poke, _>(BOSS_CONDUCT, "test", collect_pokes)
        .install_extension_request::<BodyHoldPort, _>(BOSS_CONDUCT, "ambition_combat", lower_body_holds)
        .add_extension_module(ModuleDescriptor {
            key: ModuleKey::new("test", "seizer"),
            api: ambition_extension_sdk::API_VERSION,
            code: CodeIdentity::StaticNative {
                build: None,
                crate_name: "test".into(),
                version: "0".into(),
            },
            schemas: vec![],
            entries: vec![EntryDescriptor {
                replies: Vec::new(),
                asks: Vec::new(),
                tables: Vec::new(),
                params: Vec::new(),
                key: "seize".into(),
                phase: BOSS_CONDUCT,
                trigger: TriggerBinding {
                    port: Poke::KEY,
                    selector: "go".into(),
                },
                reads: vec![],
                writes: vec![],
                requests: vec![BodyHoldPort::KEY],
                after: vec![],
                limits: Limits { max_requests: 1 },
                on_idle: IdlePolicy::Invoke,
                run: EntryCode::Native(seize),
            }],
        });
    app.finish();
    app.world_mut().spawn((
        Seizes,
        ae::BodyKinematics {
            pos: ae::Vec2::ZERO,
            facing,
            canonical_size: ae::Vec2::new(16.0, 24.0),
            ..Default::default()
        },
        ActorFaction::Enemy,
        framed(down),
        SimId::placement("captor"),
    ));
    let victim = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                pos: victim_at,
                facing: 1.0,
                canonical_size: ae::Vec2::new(16.0, 16.0),
                ..Default::default()
            },
            crate::components::CenteredAabb::new(victim_at, ae::Vec2::new(8.0, 8.0)),
            ActorFaction::Player,
            SimId::placement("victim"),
        ))
        .id();
    app.world_mut().run_schedule(Sim);
    app.world().get::<crate::capture::CapturedBy>(victim).is_some()
}

/// A SEIZE REACHES ON THE CAPTOR'S OWN AXES.
///
/// The reach is a box in the captor's local frame. Under sideways gravity
/// "ahead" is along the captor's floor, and the long side of the box lies
/// along that floor. The control arm is normal gravity: there the same
/// fixture catches the body at world +x and does not catch the body that is
/// ahead in the turned frame. It proves that the fixture can seize, and that
/// each arm of the turned case can fail.
#[test]
fn a_seize_under_sideways_gravity_reaches_along_the_floor_of_the_captor() {
    let normal = ae::Vec2::new(0.0, 1.0);
    let sideways = ae::Vec2::new(1.0, 0.0);
    // 150 ahead of the captor: inside the long side of the box (100 +/- 60)
    // and 50 from its centre, which is more than its short half (10) plus
    // the victim's half (8). A box whose half extents did not turn does not
    // reach it.
    let ahead = |down: ae::Vec2| ae::AccelerationFrame::new(down).side * 150.0;
    assert_ne!(ahead(normal), ahead(sideways), "the two frames have the same side axis");

    assert!(seizes(normal, 1.0, ahead(normal)), "control: the fixture did not seize a body in its reach");
    assert!(
        !seizes(normal, 1.0, ahead(sideways)),
        "control: under normal gravity the reach caught the body that is ahead only in the turned frame"
    );

    assert!(
        seizes(sideways, 1.0, ahead(sideways)),
        "a captor under sideways gravity did not reach the body ahead of it on its own floor"
    );
    assert!(
        !seizes(sideways, 1.0, ahead(normal)),
        "a captor under sideways gravity reached along world +x, which is its own up or down"
    );
    // The facing mirrors the reach on the captor's side axis, in each frame.
    assert!(
        seizes(sideways, -1.0, -ahead(sideways)),
        "a captor that faces the other way did not reach behind its first reach"
    );
    assert!(!seizes(sideways, -1.0, ahead(sideways)), "the reach did not mirror with the facing");
}

/// The place of a seizing body's request in the drain: the contest fixture
/// triggers its captors in this order, so a test can deliver one set of
/// requests in each order.
#[derive(Component)]
struct DeliveredAt(u32);

fn collect_pokes_in_delivery_order(mut invocations: ResMut<ExtensionInvocations>, bodies: Query<(Entity, &DeliveredAt)>) {
    let mut bodies: Vec<_> = bodies.iter().collect();
    bodies.sort_by_key(|(_, at)| at.0);
    for (entity, _) in bodies {
        invocations.trigger::<Poke>(&BOSS_CONDUCT, "go", entity, None, true, 0);
    }
}

/// One body of the contest fixture.
struct Contestant {
    id: &'static str,
    faction: ActorFaction,
    at: f32,
    facing: f32,
    /// Its place in the drain, when it seizes.
    delivered_at: Option<u32>,
    /// The contestant (by index) that holds it before the tick.
    held_by: Option<usize>,
}

/// The contestants on one floor, with the fixture's seize (`REACH_OFFSET`,
/// `REACH_HALF`) for each that seizes, run for one tick. Each body carries a
/// spent air dodge, so a capture's refill is seen. Returns the bodies in the
/// order given.
fn contest(contestants: &[Contestant]) -> (App, Vec<Entity>) {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<ambition_time::SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .add_message::<crate::capture::CaptureCarryRequested>()
        .add_message::<crate::capture::CapturePummelRequested>()
        .add_message::<crate::capture::CaptureThrowRequested>()
        .install_extension_trigger::<Poke, _>(BOSS_CONDUCT, "test", collect_pokes_in_delivery_order)
        .install_extension_request::<BodyHoldPort, _>(BOSS_CONDUCT, "ambition_combat", lower_body_holds)
        .add_extension_module(ModuleDescriptor {
            key: ModuleKey::new("test", "contest"),
            api: ambition_extension_sdk::API_VERSION,
            code: CodeIdentity::StaticNative {
                build: None,
                crate_name: "test".into(),
                version: "0".into(),
            },
            schemas: vec![],
            entries: vec![EntryDescriptor {
                replies: Vec::new(),
                asks: Vec::new(),
                tables: Vec::new(),
                params: Vec::new(),
                key: "seize".into(),
                phase: BOSS_CONDUCT,
                trigger: TriggerBinding {
                    port: Poke::KEY,
                    selector: "go".into(),
                },
                reads: vec![],
                writes: vec![],
                requests: vec![BodyHoldPort::KEY],
                after: vec![],
                limits: Limits { max_requests: 1 },
                on_idle: IdlePolicy::Invoke,
                run: EntryCode::Native(seize),
            }],
        });
    app.finish();
    let bodies: Vec<Entity> = contestants
        .iter()
        .map(|body| {
            let pos = ae::Vec2::new(body.at, 0.0);
            let mut entity = app.world_mut().spawn((
                ae::BodyKinematics {
                    pos,
                    facing: body.facing,
                    canonical_size: ae::Vec2::new(16.0, 16.0),
                    ..Default::default()
                },
                crate::components::CenteredAabb::new(pos, ae::Vec2::new(8.0, 8.0)),
                body.faction,
                SimId::placement(body.id),
                ae::BodyAbilities::default(),
                ae::BodyJumpState::default(),
                ae::BodyDodgeState { air_dodge_spent: true, ..Default::default() },
                ae::MotionModel::default(),
            ));
            if let Some(at) = body.delivered_at {
                entity.insert(DeliveredAt(at));
            }
            entity.id()
        })
        .collect();
    for (body, contestant) in bodies.iter().zip(contestants) {
        if let Some(captor) = contestant.held_by {
            app.world_mut().entity_mut(*body).insert(crate::capture::CapturedBy {
                captor: bodies[captor],
                hold_offset_local: ae::Vec2::ZERO,
                hold_point: None,
            });
        }
    }
    app.world_mut().run_schedule(Sim);
    (app, bodies)
}

/// The captor that holds `body` after the tick, and whether the tick touched
/// it as a captive: a claimed control hold, or a refilled air dodge.
fn hold_on(app: &App, body: Entity) -> (Option<Entity>, bool) {
    let world = app.world();
    let touched = world.get::<ambition_characters::control::ControlHolds>(body).is_some()
        || !world.get::<ae::BodyDodgeState>(body).expect("a contestant").air_dodge_spent;
    (world.get::<crate::capture::CapturedBy>(body).map(|held| held.captor), touched)
}

/// CAPTURE OWNS ADMISSION AT A MODULE'S SEIZE (REL1).
///
/// Two captors that reach one victim on one tick yield one hold, and the
/// captor the declared priority names (`SimId`) wins whichever request the
/// drain delivers first. A body already in a capture seizes nobody: B, held
/// by A, cannot take C, and C is left untouched. The same holds when A's
/// seize of B and B's seize of C arrive in one drain, in either order.
#[test]
fn a_seize_admits_one_capture_per_body_in_its_declared_priority() {
    // A at 0 faces east and D at 200 faces west: both reaches centre on V.
    let two_captors = |a_first: bool| {
        let (a, d) = if a_first { (0, 1) } else { (1, 0) };
        let (app, bodies) = contest(&[
            Contestant { id: "a", faction: ActorFaction::Enemy, at: 0.0, facing: 1.0, delivered_at: Some(a), held_by: None },
            Contestant { id: "d", faction: ActorFaction::Enemy, at: 200.0, facing: -1.0, delivered_at: Some(d), held_by: None },
            Contestant { id: "v", faction: ActorFaction::Player, at: 100.0, facing: 1.0, delivered_at: None, held_by: None },
        ]);
        (hold_on(&app, bodies[2]), bodies[0])
    };
    for a_first in [true, false] {
        let ((captor, touched), a) = two_captors(a_first);
        assert_eq!(captor, Some(a), "two captors of one victim: the declared priority did not win (A first: {a_first})");
        assert!(touched, "control: the admitted seize did not act on its victim");
    }

    // A holds B before the tick; B (east of A) reaches C.
    let held_captor = |a_seizes: Option<u32>, b_at: u32, a_holds_b: bool| {
        let (app, bodies) = contest(&[
            Contestant { id: "a", faction: ActorFaction::Enemy, at: 0.0, facing: 1.0, delivered_at: a_seizes, held_by: None },
            Contestant {
                id: "b",
                faction: ActorFaction::Player,
                at: 100.0,
                facing: 1.0,
                delivered_at: Some(b_at),
                held_by: a_holds_b.then_some(0),
            },
            Contestant { id: "c", faction: ActorFaction::Enemy, at: 200.0, facing: 1.0, delivered_at: None, held_by: None },
        ]);
        (hold_on(&app, bodies[1]).0 == Some(bodies[0]), hold_on(&app, bodies[2]), bodies[1])
    };
    let (_, control, b) = held_captor(None, 0, false);
    assert_eq!(control, (Some(b), true), "control: B did not seize C when nobody held it");
    let (still_held, (captor_of_c, touched), _) = held_captor(None, 0, true);
    assert!(still_held, "the committed hold of A on B was lost");
    assert_eq!((captor_of_c, touched), (None, false), "B, held by A, seized C or touched it");

    // A → B and B → C in one drain, in both delivery orders.
    for (a_at, b_at) in [(0, 1), (1, 0)] {
        let (a_holds_b, (captor_of_c, touched), _) = held_captor(Some(a_at), b_at, false);
        assert!(a_holds_b, "A, first by priority, did not hold B (delivery {a_at}, {b_at})");
        assert_eq!((captor_of_c, touched), (None, false), "a chain A → B → C was admitted (delivery {a_at}, {b_at})");
    }
}

thread_local! {
    /// The hold the jaw fixture's entry asks for: the point it names and the
    /// offset from it. A native entry is a plain function, so the arm of the
    /// test states it here.
    static JAW_HOLD: std::cell::RefCell<(Option<String>, [f32; 2])> =
        const { std::cell::RefCell::new((None, [0.0, 0.0])) };
}

/// A native entry that seizes at the point [`JAW_HOLD`] names. It keeps no
/// number for the point: it states the NAME, and the engine places it.
fn seize_at_a_named_point(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let (hold_at, hold_offset) = JAW_HOLD.with_borrow(Clone::clone);
    inv.submit::<BodyHoldPort>(BodyHold::Seize {
        reach_offset: [0.0, 0.0],
        reach_half: [200.0, 200.0],
        hold_at,
        hold_offset,
        hold_s: 2.0,
    })
}

/// A rig of one `jaw` joint at `(40, -30)` from the feet, with a `jaw`
/// attachment `along` units along it.
fn jaw_rig(along: f32) -> crate::body_rig::BodyRig {
    use ambition_characters::actor::body_rig::{BodyRigDefinition, JointPose, RigAttachment, RigClip, RigJoint};
    let frame = vec![JointPose {
        translation: (40.0, -30.0),
        rotation: 0.0,
        scale: (1.0, 1.0),
    }];
    crate::body_rig::BodyRig(std::sync::Arc::new(
        BodyRigDefinition {
            joints: vec![RigJoint {
                name: "jaw".to_string(),
                parent: None,
            }],
            attachments: vec![RigAttachment {
                name: "jaw".to_string(),
                joint: "jaw".to_string(),
                offset: (along, 0.0),
            }],
            hurt_parts: Vec::new(),
            clips: std::collections::BTreeMap::from([(
                "idle".to_string(),
                RigClip {
                    looping: true,
                    frame_duration_s: 0.1,
                    frames: vec![frame],
                },
            )]),
        }
        .prepare()
        .expect("a valid rig"),
    ))
}

/// How the captor of the jaw fixture is built.
struct JawCaptor {
    rig: Option<crate::body_rig::BodyRig>,
    feet: Option<crate::body_rig::RigFeetOffset>,
    /// Whether its rig's pose is resolved before the seize.
    posed: bool,
    facing: f32,
}

impl JawCaptor {
    fn new(rig: crate::body_rig::BodyRig) -> Self {
        Self {
            rig: Some(rig),
            feet: Some(FEET),
            posed: true,
            facing: 1.0,
        }
    }
}

/// The feet the jaw fixture's captor states: (-4, 20) from its centre.
const FEET: crate::body_rig::RigFeetOffset = crate::body_rig::RigFeetOffset(ae::Vec2::new(-4.0, 20.0));

/// Where the jaw fixture's captor stands. Not the origin, so a hold that is
/// not measured from the captor is seen.
const CAPTOR_AT: ae::Vec2 = ae::Vec2::new(300.0, 100.0);

/// One captor and one victim in its reach. The captor's entry seizes at the
/// point `hold_at` names, plus `hold_offset`; then the capture relation poses
/// the victim, as it does at the end of each tick. Returns where the victim
/// is FROM THE CAPTOR (world axes), or `None` when nothing was seized.
fn held_from_the_captor(captor: JawCaptor, hold_at: Option<&str>, hold_offset: [f32; 2]) -> Option<ae::Vec2> {
    use bevy::ecs::system::RunSystemOnce as _;
    JAW_HOLD.set((hold_at.map(str::to_owned), hold_offset));
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<ambition_time::SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .add_message::<crate::capture::CaptureCarryRequested>()
        .add_message::<crate::capture::CapturePummelRequested>()
        .add_message::<crate::capture::CaptureThrowRequested>()
        .install_extension_trigger::<Poke, _>(BOSS_CONDUCT, "test", collect_pokes)
        .install_extension_request::<BodyHoldPort, _>(BOSS_CONDUCT, "ambition_combat", lower_body_holds)
        .add_extension_module(ModuleDescriptor {
            key: ModuleKey::new("test", "jaw_holder"),
            api: ambition_extension_sdk::API_VERSION,
            code: CodeIdentity::StaticNative {
                build: None,
                crate_name: "test".into(),
                version: "0".into(),
            },
            schemas: vec![],
            entries: vec![EntryDescriptor {
                replies: Vec::new(),
                asks: Vec::new(),
                tables: Vec::new(),
                params: Vec::new(),
                key: "seize".into(),
                phase: BOSS_CONDUCT,
                trigger: TriggerBinding {
                    port: Poke::KEY,
                    selector: "go".into(),
                },
                reads: vec![],
                writes: vec![],
                requests: vec![BodyHoldPort::KEY],
                after: vec![],
                limits: Limits { max_requests: 1 },
                on_idle: IdlePolicy::Invoke,
                run: EntryCode::Native(seize_at_a_named_point),
            }],
        });
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.finish();
    let body = app
        .world_mut()
        .spawn((
            Seizes,
            ae::BodyKinematics {
                pos: CAPTOR_AT,
                facing: captor.facing,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                ..Default::default()
            },
            ActorFaction::Enemy,
            SimId::placement("captor"),
        ))
        .id();
    if let Some(rig) = captor.rig {
        app.world_mut().entity_mut(body).insert((rig, crate::body_rig::BodyRigPose::default()));
    }
    if let Some(feet) = captor.feet {
        app.world_mut().entity_mut(body).insert(feet);
    }
    let victim_at = CAPTOR_AT + ae::Vec2::new(30.0, 0.0);
    let victim = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                pos: victim_at,
                facing: 1.0,
                canonical_size: ae::Vec2::new(16.0, 16.0),
                ..Default::default()
            },
            ae::BodyGroundState::default(),
            crate::components::CenteredAabb::new(victim_at, ae::Vec2::new(8.0, 8.0)),
            ActorFaction::Player,
            SimId::placement("victim"),
        ))
        .id();
    if captor.posed {
        app.world_mut()
            .run_system_once(crate::body_rig::resolve_body_rig_poses)
            .expect("the rig pose resolves");
    }
    app.world_mut().run_schedule(Sim);
    app.world_mut()
        .run_system_once(crate::capture::systems::finalize_new_capture_pose)
        .expect("the capture relation poses its captives");
    let world = app.world();
    world.get::<crate::capture::CapturedBy>(victim)?;
    Some(world.get::<ae::BodyKinematics>(victim).expect("the victim").pos - CAPTOR_AT)
}

/// A MODULE HOLDS A BODY AT A POINT ITS RIG NAMES, AND KEEPS NO NUMBER FOR IT.
///
/// The art package states a named point on a joint of the body's rig. A hold
/// names the point (`BodyHold::Seize::hold_at`); the capture relation places
/// it from the rig's pose when it poses the held body. Moved in the rig, the
/// point moves the held body, and the module is not edited.
#[test]
fn a_module_holds_a_body_at_the_attachment_its_rig_names() {
    let jaw = Some("jaw");
    // The joint is at (40, -30) from the feet, the point 5 along it, and the
    // feet (-4, 20) from the body's centre.
    assert_eq!(
        held_from_the_captor(JawCaptor::new(jaw_rig(5.0)), jaw, [0.0, 0.0]),
        Some(ae::Vec2::new(41.0, -10.0)),
        "the held body is not at the jaw of the rig's pose, placed from the feet the body states"
    );
    // The art moves the point 20 along the jaw: the held body moves 20, with
    // the same entry.
    assert_eq!(
        held_from_the_captor(JawCaptor::new(jaw_rig(25.0)), jaw, [0.0, 0.0]),
        Some(ae::Vec2::new(61.0, -10.0)),
        "the point moved in the rig and the held body did not follow it"
    );
    // The hold's offset is measured from the point, on the captor's axes.
    assert_eq!(
        held_from_the_captor(JawCaptor::new(jaw_rig(5.0)), jaw, [3.0, 2.0]),
        Some(ae::Vec2::new(44.0, -8.0)),
        "the offset of the hold is not measured from the named point"
    );
    // The point and the offset mirror with the captor's facing.
    assert_eq!(
        held_from_the_captor(
            JawCaptor {
                facing: -1.0,
                ..JawCaptor::new(jaw_rig(5.0))
            },
            jaw,
            [3.0, 2.0]
        ),
        Some(ae::Vec2::new(-44.0, -8.0)),
        "a captor that faces the other way does not hold at its mirrored jaw"
    );
    // A body that states no feet has them straight below, half its height.
    assert_eq!(
        held_from_the_captor(
            JawCaptor {
                feet: None,
                ..JawCaptor::new(jaw_rig(5.0))
            },
            jaw,
            [0.0, 0.0]
        ),
        Some(ae::Vec2::new(45.0, -18.0)),
        "a body with no stated feet does not place its rig from the bottom of its box"
    );
    // Control: a hold that names no point is measured from the captor's
    // position, as a fighter's grab is, with the same rig on the body.
    assert_eq!(
        held_from_the_captor(JawCaptor::new(jaw_rig(5.0)), None, [20.0, 0.0]),
        Some(ae::Vec2::new(20.0, 0.0)),
        "a hold that names no point is not measured from the captor's position"
    );
}

/// A HOLD AT A POINT THE RIG DOES NOT STATE IS REFUSED.
///
/// A held body at a wrong point reads as a broken grab. A module that names a
/// point the art does not state, or names one on a body with no rig, catches
/// nothing. The first arm is the control: the same fixture seizes at `jaw`.
#[test]
fn a_hold_at_a_point_the_rig_does_not_state_catches_nothing() {
    assert!(
        held_from_the_captor(JawCaptor::new(jaw_rig(5.0)), Some("jaw"), [0.0, 0.0]).is_some(),
        "control: the fixture did not seize at a point its rig states"
    );
    assert_eq!(
        held_from_the_captor(JawCaptor::new(jaw_rig(5.0)), Some("hand"), [0.0, 0.0]),
        None,
        "the rig states no `hand`, and the seize caught a body"
    );
    assert_eq!(
        held_from_the_captor(
            JawCaptor {
                rig: None,
                ..JawCaptor::new(jaw_rig(5.0))
            },
            Some("jaw"),
            [0.0, 0.0]
        ),
        None,
        "a body with no rig seized at a named point"
    );
}

/// A HOLD AT A NAMED POINT, BEFORE THE RIG HAS A POSE, LEAVES THE CAPTIVE
/// WHERE IT IS (body anchors, A2).
///
/// A rig is posed in the combat window of its first tick. A seize before that
/// has a point by name and no place for it yet. The captive is not moved for
/// that tick, and is held from the point on the next: the captor's centre is
/// not the jaw, and putting the body there would be holding it at another
/// point.
#[test]
fn a_hold_at_a_point_of_a_rig_with_no_pose_leaves_the_captive_where_it_is() {
    assert_eq!(
        held_from_the_captor(
            JawCaptor {
                posed: false,
                ..JawCaptor::new(jaw_rig(5.0))
            },
            Some("jaw"),
            [3.0, 2.0]
        ),
        Some(ae::Vec2::new(30.0, 0.0)),
    );
}

/// A rig of one joint with attachments named `names`, in that order.
fn named_points(names: &[&str]) -> ambition_characters::actor::PreparedBodyRig {
    use ambition_characters::actor::body_rig::{BodyRigDefinition, JointPose, RigAttachment, RigClip, RigJoint};
    let frame = vec![JointPose { translation: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0) }];
    BodyRigDefinition {
        joints: vec![RigJoint { name: "head".to_string(), parent: None }],
        attachments: names
            .iter()
            .map(|name| RigAttachment { name: name.to_string(), joint: "head".to_string(), offset: (0.0, 0.0) })
            .collect(),
        hurt_parts: Vec::new(),
        clips: std::collections::BTreeMap::from([(
            "idle".to_string(),
            RigClip { looping: true, frame_duration_s: 0.1, frames: vec![frame] },
        )]),
    }
    .prepare()
    .expect("a valid rig")
}

/// ⭐ A NAMED HOLD POINT IS NEVER QUIETLY ANOTHER POINT (body anchors, A2).
/// Bound to `jaw` in slot 1, it keeps slot 1 while that is still the jaw; a
/// rig redrawn with the points in another order moves it to the jaw's new
/// slot rather than to whatever now sits in slot 1; and a rig that no longer
/// states a jaw gives no point at all (the capture owner ends the hold).
#[test]
fn a_hold_point_follows_its_name_across_a_replaced_rig() {
    use crate::capture::HoldPoint;
    let first = named_points(&["hand", "jaw"]);
    let jaw = HoldPoint::of(&first, "jaw").expect("the first rig states a jaw");
    assert_eq!(jaw.slot, 1);
    assert_eq!(jaw.in_rig(&first), Some(jaw), "the bound slot still names the jaw");
    let reordered = named_points(&["jaw", "hand", "tail"]);
    assert_eq!(jaw.in_rig(&reordered), Some(HoldPoint { slot: 0, ..jaw }), "the jaw moved to slot 0, and slot 1 is now the hand");
    assert_eq!(jaw.in_rig(&named_points(&["hand", "tail"])), None, "a rig with no jaw gives no point");
    assert_eq!(HoldPoint::of(&first, "tail"), None, "a point the rig does not state cannot be bound");
}

/// `ambition.body.attachments` gives each named point of a posed rig from the
/// body's POSITION, in its local frame: where a module puts the spark of a
/// bite. It gives nothing for a rig with no pose yet, or a body with no rig.
#[test]
fn the_attachment_observation_gives_each_point_from_the_position_of_the_body() {
    use bevy::ecs::system::RunSystemOnce as _;
    let mut world = World::new();
    let body = world
        .spawn((
            ae::BodyKinematics {
                pos: CAPTOR_AT,
                facing: -1.0,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                ..Default::default()
            },
            jaw_rig(5.0),
            crate::body_rig::BodyRigPose::default(),
            FEET,
        ))
        .id();
    let bare = world.spawn(ae::BodyKinematics::default()).id();
    assert_eq!(body_attachments_of(&world, body), None, "a rig with no pose gave a point");
    world
        .run_system_once(crate::body_rig::resolve_body_rig_poses)
        .expect("the rig pose resolves");
    let points = body_attachments_of(&world, body).expect("a posed rig has its points");
    // Local: the facing is not in it. The module mirrors, as for a hold.
    assert_eq!(points.get("jaw"), Some([41.0, -10.0]));
    assert_eq!(points.get("hand"), None);
    assert_eq!(body_attachments_of(&world, bare), None, "a body with no rig gave points");
}


/// [`cast_ray`] for a ray from a world point.
fn cast_world(
    ray: &HeldRay,
    walls: Option<&ae::World>,
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    owner: Entity,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> Option<(ae::Vec2, crate::strike::RayStrike, ae::VolumeShape)> {
    let ambition_combat_port::Where::World(at) = ray.from else { panic!("a world ray") };
    cast_ray(ray, ae::Vec2::from(at), ray.width, walls, passages, owner, room)
}

#[test]
fn a_held_ray_uses_the_same_scaled_path_for_reach_and_strike_material() {
    use ae::frame::thread::{PieceBudget, VolumePiece};
    use ae::frame::{PortalAperture, PortalFrame};
    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    let owner=Entity::from_raw_u32(1).unwrap();
    let mut passages=BodyGeometry::new();
    passages.add_pair(None,(
        PortalAperture { frame:PortalFrame::fixed(ae::Vec2::new(10.0,0.0),-ae::Vec2::X),half_length:20.0 },
        PortalAperture { frame:PortalFrame::fixed(ae::Vec2::new(100.0,0.0),ae::Vec2::X),half_length:10.0 },
    ), ambition_platformer2d_core::frame::MapConvention::Reflection);
    let world=ae::World::new("held scaled ray",ae::Vec2::splat(1000.0),ae::Vec2::ZERO,
        vec![ae::Block::solid("target",ae::Vec2::new(105.0,-10.0),ae::Vec2::new(10.0,20.0))]);
    for (origin,direction,expected_length,near,far) in [
        (0.0,1.0,20.0,104.0,106.0),
        (104.0,-1.0,40.0,-60.0,-63.0),
    ] {
        let request=HeldRay {
            slot:0,generation:0,from:ambition_combat_port::Where::World([origin,0.0]),
            toward:[direction,0.0],reach:40.0,width:4.0,damage:1,knockback:1.0,
            launch_dir:None,lifetime_s:0.5,look:"laser".into(),
            damage_types: Vec::new(),
            jump: None,
        };
        let (origin,strike,shape)=cast_world(&request, Some(&world),Some(&passages),owner,None).unwrap();
        assert_eq!(strike.length,expected_length);
        let volume=shape.place_at(origin,1.0,ae::Vec2::Y);
        let parts=passages.world_pieces(&volume,Some(owner),origin,None).unwrap();
        let meets=|x| {
            let sample=VolumePiece::whole(ae::CombatVolume::aabb(ae::Aabb::new(ae::Vec2::new(x,0.0),ae::Vec2::splat(0.1))));
            parts.iter().any(|part|part.meets(&sample))
        };
        assert!(meets(near),"the admitted ray must reach its far chart: {parts:?}");
        assert!(!meets(far),"the ray must stop at its scaled reach or wall");
        passages.set_body_budget(owner,PieceBudget { max_hops:0,..PieceBudget::COMPOSED });
        assert!(cast_world(&request, Some(&world),Some(&passages),owner,None).is_none(),
            "a refused ray cannot publish an uncut strike");
        passages.set_body_budget(owner,PieceBudget { max_pieces:0,..PieceBudget::COMPOSED });
        assert!(cast_world(&request, Some(&world),Some(&passages),owner,None).is_none(),
            "ray material must be admitted before its strike is published");
        passages.set_body_budget(owner,PieceBudget::COMPOSED);
    }
}


#[test]
fn a_subunit_ray_does_not_extend_through_its_first_wall() {
    let owner=Entity::from_raw_u32(1).unwrap();
    let world=ae::World::new("short ray",ae::Vec2::splat(100.0),ae::Vec2::ZERO,
        vec![ae::Block::solid("wall",ae::Vec2::new(0.25,-1.0),ae::Vec2::new(1.0,2.0))]);
    let mut request=HeldRay {
        slot:0,generation:0,from:ambition_combat_port::Where::World([0.0,0.0]),
        toward:[f32::MAX,0.0],reach:40.0,width:0.1,damage:1,knockback:1.0,
        launch_dir:None,lifetime_s:0.5,look:"laser".into(),
        damage_types: Vec::new(),
        jump: None,
    };
    let (origin,strike,shape)=cast_world(&request, Some(&world),None,owner,None).unwrap();
    assert_eq!(strike.dir,ae::Vec2::X);
    assert_eq!(strike.length,0.25);
    let bounds=shape.place_at(origin,1.0,ae::Vec2::Y).bounds();
    assert_eq!(bounds.max.x,0.25);
    assert_eq!(bounds.max.y-bounds.min.y,0.1);
    request.reach=0.0;
    assert!(cast_world(&request, Some(&world),None,owner,None).is_none());
    request.reach=f32::NAN;
    assert!(cast_world(&request, None,None,owner,None).is_none());
}

#[test]
fn a_held_ray_stops_when_its_edge_hits_a_wall_that_its_centre_misses() {
    let owner = Entity::from_raw_u32(1).unwrap();
    let world = ae::World::new("wide ray", ae::Vec2::splat(100.0), ae::Vec2::ZERO,
        vec![ae::Block::solid("edge", ae::Vec2::new(12.0, 1.5), ae::Vec2::new(2.0, 2.0))]);
    let request = HeldRay {
        slot: 0, generation: 0, from: ambition_combat_port::Where::World([0.0, 0.0]),
        toward: [1.0, 0.0], reach: 40.0, width: 4.0, damage: 1, knockback: 1.0,
        launch_dir: None, lifetime_s: 0.5, look: "laser".into(),
        damage_types: Vec::new(),
        jump: None,
    };
    let (origin, strike, shape) = cast_world(&request, Some(&world), None, owner, None).unwrap();
    assert_eq!(strike.length, 12.0);
    assert_eq!(shape.place_at(origin, 1.0, ae::Vec2::Y).bounds().max.x, 12.0);
    let narrow = HeldRay { width: 1.0, ..request };
    assert_eq!(cast_world(&narrow, Some(&world), None, owner, None).unwrap().1.length, 40.0);
}

/// A world-space port request enters body material without a second scale or turn.
#[test]
fn a_riding_request_keeps_world_geometry_then_follows_body_material() {
    for reflected in [false, true] {
        for radius in [None, Some(6.0)] {
            let axes = bevy::math::Mat2::from_angle(0.53) * bevy::math::Mat2::from_cols(
                if reflected { ae::Vec2::NEG_X } else { ae::Vec2::X }, ae::Vec2::Y,
            );
            let body = ae::BodyKinematics {
                pos: ae::Vec2::new(100.0, 200.0),
                material: ae::frame::BodyMaterial::new(2.0, axes).unwrap(),
                ..Default::default()
            };
            let request = ambition_combat_port::RidingHitbox {
                offset: [30.0, -20.0], half_extent: [8.0, 12.0], circle_radius: radius,
                damage: 1, knockback: RidingKnockback::FeelScale(1.0), launch_dir: None,
                lifetime_s: 0.1, name: "material strike".into(), follows_owner: true,
            };
            let (offset, half_extent, shape) = canonical_riding_shape(&body, &request).unwrap();
            let strike = crate::strike::Hitbox { status: None,
                properties: Default::default(),
                owner: Entity::PLACEHOLDER, source: crate::strike::HitSide::Boss,
                anchor: crate::strike::HitboxAnchor::FollowOwner { local_offset: offset },
                half_extent, shape, facing: 1.0, damage: 1,
                knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
                launch_dir: None, reaction: None, guard: Default::default(), frame_down: ae::Vec2::Y,
                strike_sfx: None,
            };
            let world = strike.world_volume(Some(&body)).unwrap();
            let expected_half = radius.map_or(ae::Vec2::new(8.0, 12.0), ae::Vec2::splat);
            assert!((world.center() - ae::Vec2::new(130.0, 180.0)).length() < 0.001);
            assert!((world.bounds().half_size() - expected_half).length() < 0.001);
            let transfer = ae::frame::Sim2::new(0.5, bevy::math::Mat2::from_cols(ae::Vec2::NEG_X, ae::Vec2::Y), ae::Vec2::new(500.0, 0.0)).unwrap();
            let mut carried = body;
            carried.pos = transfer.point(body.pos).unwrap();
            carried.material = body.material.carried(transfer).unwrap();
            let carried_volume = strike.world_volume(Some(&carried)).unwrap();
            let expected = ae::frame::thread::map_volume(&world, &transfer).unwrap();
            assert!((carried_volume.center() - expected.center()).length() < 0.001);
            assert!((carried_volume.bounds().half_size() - expected.bounds().half_size()).length() < 0.001);
        }
    }
}
