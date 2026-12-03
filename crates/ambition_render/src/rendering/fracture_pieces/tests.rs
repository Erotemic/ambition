use super::*;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRoomInstance, RoomInstanceRoot, SessionRoot, SessionScopeId,
    retract_room_writes,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_vfx::vfx::{BreakCause, BreakMotion, BreakableImpact, ImpactBlow};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[test]
fn fracture_uses_the_room_source_and_retracts_only_that_rooms_pieces() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::transform::TransformPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    app.init_resource::<ambition_time::ClockState>();
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<Image>>();
    app.init_resource::<Assets<TextureAtlasLayout>>();
    app.init_resource::<Assets<ColorMaterial>>();
    app.add_message::<VfxInRoom>();
    app.add_plugins(FracturePresentationPlugin);
    app.world_mut().spawn(SessionRoot(SessionScopeId(0)));

    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    let center = Vec2::new(140.0, 100.0);
    let bounds = ae::Aabb::new(center, Vec2::splat(10.0));
    let colors = [Color::srgb(0.8, 0.3, 0.2), Color::srgb(0.1, 0.3, 0.8)];
    for (room, tint) in [first, second].into_iter().zip(colors) {
        let geometry = ae::World::new("room", Vec2::splat(320.0), Vec2::ZERO, Vec::new());
        let origin = world_to_bevy(&geometry, center, 9.0);
        app.world_mut().spawn((RoomInstanceRoot, room, RoomGeometry(geometry)));
        app.world_mut().spawn((
            InRoomInstance(room),
            FeatureVisual { id: "crate".into() },
            FractureSpriteOwner(SimId::placement("crate")),
            Sprite::from_color(tint, Vec2::new(55.0, 30.0)),
            Transform::from_translation(origin),
        ));
    }
    app.update();

    for room in [first, second] {
        let mut event = Fracture::synthetic(None, bounds, BreakMotion::Collapse, 65, 12);
        event.source = FractureSource::Breakable(BreakableImpact {
            feature: "crate".into(),
            appearance: None,
            object: SimId::placement("crate"),
            session: None,
            ordinal: 0,
            cause: BreakCause::Stand,
            old_hp: 1,
            new_hp: 0,
            max_hp: 1,
            blow: ImpactBlow::PLAIN,
        });
        app.world_mut().write_message(VfxInRoom { room: Some(room), vfx: VfxMessage::Fracture(event) });
    }
    app.update();
    let world = app.world_mut();
    let mut pieces = world.query::<(&InRoomInstance, &PiecePaint, &DebrisMotion)>();
    for (room, tint) in [first, second].into_iter().zip(colors) {
        let local: Vec<_> = pieces.iter(world).filter(|(at, _, _)| at.0 == room).collect();
        assert_eq!(local.len(), PIECES_PER_BURST);
        assert!(local.iter().all(|(_, paint, _)| paint.color == tint && paint.depth == 9.0));
    }
    assert!(world.resource::<Assets<Image>>().is_empty());

    retract_room_writes(world, first, 11);
    assert_eq!(pieces.iter(world).count(), PIECES_PER_BURST);
    assert!(pieces.iter(world).all(|(room, _, _)| room.0 == second));

    for _ in 0..80 {
        app.update();
    }
    assert_eq!(pieces.iter(app.world()).count(), 0);
}
