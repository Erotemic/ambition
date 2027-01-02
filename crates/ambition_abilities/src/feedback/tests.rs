//! One small module asks for the same feedback in each body phase, for a body
//! in one live room and for the root of another (a room script).

use super::*;
use ambition_combat_port::{AttackMark, BodySound, CameraShake, Effect, Where};
use ambition_extension_host::{
    ExtensionHostPlugin, ExtensionInvocations, InActorThink, InBodyContact, InBossConduct, InHitReaction,
    InModuleEntityTick, InTechniqueExecution, InWieldedUse,
};
use ambition_extension_sdk::{
    wire, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation, Limits, ModuleDescriptor, ModuleKey,
    Phase, Port, PortKey, PortRole, TriggerBinding,
};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
use bevy::ecs::message::Messages;
use bevy::ecs::schedule::ScheduleLabel;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Sim;

#[derive(Component)]
struct Asks;

struct Ask;
impl Port for Ask {
    const KEY: PortKey = PortKey::new("test.ask", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = ();

    fn encode(_: &(), _: &mut Vec<u8>) {}

    fn decode(_: &mut wire::WireReader<'_>) -> Result<(), wire::WireError> {
        Ok(())
    }
}

fn collect<L: LowersIn>(mut pending: ResMut<ExtensionInvocations>, asking: Query<Entity, With<Asks>>) {
    for scope in &asking {
        pending.trigger::<Ask>(&L::PHASE, "all", scope, None, false, ());
    }
}

fn show(invocation: &mut Invocation<'_>) -> Result<(), Fault> {
    let at = Where::World([10.0, 20.0]);
    invocation.submit::<BodySoundPort>(BodySound { cue: "player.dash".into(), at: at.clone() })?;
    invocation.submit::<CameraShakePort>(CameraShake { amplitude_px: 4.0 })?;
    invocation.submit::<EffectPort>(Effect { at, fx: "rune_circle".into(), scale: 1.0, angle: 0.0 })?;
    invocation.submit::<AttackMarkPort>(AttackMark {
        slot: 0,
        center: [10.0, 20.0],
        half_extent: [8.0, 8.0],
        progress: 0.5,
        active: false,
        shape: "round".into(),
        angle: 0.0,
        color: [1.0; 4],
        hold_s: 0.0,
    })
}

#[test]
fn each_phase_gives_the_same_feedback_in_the_room_of_its_scope() {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<ambition_time::SimTick>()
        .insert_resource(WorldTime::new(0.0, 1.0 / 60.0))
        .add_message::<ambition_sfx::OwnedSfxMessage>();
    let mut phases: Vec<Phase> = Vec::new();
    macro_rules! ask_in {
        ($($marker:ty),*) => {$(
            app.install_extension_trigger::<Ask, _>(<$marker>::PHASE, "test", collect::<$marker>);
            phases.push(<$marker>::PHASE);
        )*};
    }
    ask_in!(
        InActorThink, InTechniqueExecution, InWieldedUse, InBossConduct, InModuleEntityTick, InBodyContact, InHitReaction
    );
    install(&mut app);
    app.add_extension_module(ModuleDescriptor {
        key: ModuleKey::new("test", "feedback"),
        api: ambition_extension_sdk::API_VERSION,
        code: CodeIdentity::StaticNative { build: None, crate_name: "test".into(), version: "0".into() },
        schemas: vec![],
        entries: phases
            .iter()
            .map(|phase| EntryDescriptor {
                replies: Vec::new(),
                asks: Vec::new(),
                queries: Vec::new(),
                tables: Vec::new(),
                params: Vec::new(),
                key: phase.0.clone(),
                phase: phase.clone(),
                trigger: TriggerBinding { port: Ask::KEY, selector: "all".into() },
                reads: vec![],
                writes: vec![],
                requests: vec![BodySoundPort::KEY, CameraShakePort::KEY, EffectPort::KEY, AttackMarkPort::KEY],
                after: vec![],
                limits: Limits { max_requests: 4 },
                on_idle: IdlePolicy::Invoke,
                run: EntryCode::Native(show),
            })
            .collect(),
    });
    app.finish();

    let scripted = LiveRoomInstance::ACTIVATION;
    let fought = scripted.next();
    app.world_mut().spawn((RoomInstanceRoot, scripted, Asks));
    app.world_mut().spawn((RoomInstanceRoot, fought));
    app.world_mut().spawn((Asks, InRoomInstance(fought)));
    app.world_mut().run_schedule(Sim);

    let world = app.world();
    let each_phase = |rooms: Vec<Option<LiveRoomInstance>>, what: &str| {
        for room in [scripted, fought] {
            let asked = rooms.iter().filter(|asked| **asked == Some(room)).count();
            assert_eq!(asked, phases.len(), "{what} in {room:?}: {rooms:?}");
        }
        assert_eq!(rooms.len(), 2 * phases.len(), "{what}");
    };
    each_phase(
        world.resource::<Messages<CameraShakeRequest>>().iter_current_update_messages().map(|shake| shake.room).collect(),
        "camera_shake",
    );
    each_phase(
        world.resource::<Messages<ambition_vfx::VfxInRoom>>().iter_current_update_messages().map(|vfx| vfx.room).collect(),
        "effect",
    );
    each_phase(world.resource::<AttackMarks>().0.iter().map(|mark| Some(mark.room)).collect(), "attack_mark");
    let heard: Vec<_> = world
        .resource::<Messages<ambition_sfx::OwnedSfxMessage>>()
        .iter_current_update_messages()
        .map(|sound| sound.space)
        .collect();
    for room in [scripted, fought] {
        let here = ambition_vfx::vfx::sfx_space(Some(room));
        assert_eq!(heard.iter().filter(|space| **space == here).count(), phases.len(), "sound in {room:?}");
    }

    // A mark that nothing asks for again ends, in each phase.
    let asking: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Asks>>().iter(app.world()).collect();
    for scope in asking {
        app.world_mut().entity_mut(scope).remove::<Asks>();
    }
    app.world_mut().run_schedule(Sim);
    assert_eq!(app.world().resource::<AttackMarks>().0.len(), 0);
}
