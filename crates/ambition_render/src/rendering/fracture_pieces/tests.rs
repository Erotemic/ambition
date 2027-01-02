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
            PreparedSpriteFrame::colored(tint, Vec2::new(55.0, 30.0)),
            Transform::from_translation(origin),
        ));
    }
    app.update();

    for room in [first, second] {
        let mut event = Fracture::synthetic(None, bounds, BreakMotion::Collapse, 65, 12);
        if room == first {
            event.style = FractureStyle::AuthoredPresentation;
        }
        event.source = FractureSource::Breakable(BreakableImpact {
            feature: "crate".into(),
            appearance: None,
            progress: Default::default(),
            object: SimId::placement("crate"),
            session: None,
            ordinal: 0,
            cause: BreakCause::Stand,
            old_hp: 1,
            new_hp: 0,
            max_hp: 1,
            blow: ImpactBlow::PLAIN,
            sever: None,
            standing: Default::default(),
        });
        app.world_mut().write_message(VfxInRoom { room: Some(room), vfx: VfxMessage::Fracture(event) });
    }
    app.update();
    let world = app.world_mut();
    let mut pieces = world.query::<(&InRoomInstance, &PiecePaint, &DebrisMotion)>();
    for (room, tint) in [first, second].into_iter().zip(colors) {
        let local: Vec<_> = pieces.iter(world).filter(|(at, _, _)| at.0 == room).collect();
        assert!(local.len() > 1, "the source in {room:?} must break into pieces");
        assert!(local.iter().all(|(_, paint, _)| paint.patches[0].color == tint && paint.depth == 9.0));
    }
    assert!(world.resource::<Assets<Image>>().is_empty());

    let untouched = pieces.iter(world).filter(|(room, _, _)| room.0 == second).count();
    retract_room_writes(world, first, 11);
    assert_eq!(pieces.iter(world).count(), untouched);
    assert!(pieces.iter(world).all(|(room, _, _)| room.0 == second));

    for _ in 0..300 {
        app.update();
    }
    assert_eq!(pieces.iter(app.world()).count(), 0);
}

#[test]
fn an_authored_fracture_row_uses_its_own_atlas_frame_and_swept_pose() {
    use ambition_sprite_sheet::character::{CharacterSpriteAsset, CharacterSpritePage};
    use ambition_sprite_sheet::character::sheets::spec_from_manifest_text;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::VertexAttributeValues;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    let spec = spec_from_manifest_text("custom", r#"[
        (target: "custom", image: "custom.png", label_width: 0,
        frame_width: 24, frame_height: 24,
        rows: [
            (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100,
             duration_secs: 0.1, rects: [(x: 1, y: 1, w: 24, h: 24)]),
            (animation: "fracture", row_index: 1, frame_count: 1, duration_ms: 100,
             duration_secs: 0.1, rects: [(x: 28, y: 3, w: 8, h: 9, off: (14, 3))]),
        ]),
    ]"#).unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::transform::TransformPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.init_resource::<ambition_time::ClockState>();
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<Image>>();
    app.init_resource::<Assets<TextureAtlasLayout>>();
    app.init_resource::<Assets<ColorMaterial>>();
    app.add_message::<VfxInRoom>();
    app.add_plugins(FracturePresentationPlugin);
    let texture = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_fill(
        Extent3d { width: 64, height: 32, depth_or_array_layers: 1 },
        TextureDimension::D2, &[255; 4], TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    let mut atlas = TextureAtlasLayout::new_empty(UVec2::new(64, 32));
    atlas.add_texture(URect::from_corners(UVec2::ONE, UVec2::splat(25)));
    atlas.add_texture(URect::from_corners(UVec2::new(28, 3), UVec2::new(36, 12)));
    let layout = app.world_mut().resource_mut::<Assets<TextureAtlasLayout>>().add(atlas);
    let mut assets = GameAssets::default();
    assets.characters.props.insert("custom".into(), CharacterSpriteAsset {
        texture: texture.clone(), layout: layout.clone(), spec,
        pages: vec![CharacterSpritePage { texture: texture.clone(), layout }],
        requested_tier: Default::default(), resolved_tier: Default::default(), rigged: None,
    });
    app.insert_resource(assets);
    app.world_mut().spawn(SessionRoot(SessionScopeId(0)));
    let room = LiveRoomInstance::ACTIVATION;
    let geometry = ae::World::new("room", Vec2::splat(320.0), Vec2::ZERO, Vec::new());
    app.world_mut().spawn((RoomInstanceRoot, room, RoomGeometry(geometry)));
    let bounds = ae::Aabb::new(Vec2::new(140.0, 100.0), Vec2::splat(12.0));
    let event = Fracture::synthetic(Some("custom".into()), bounds, BreakMotion::Collapse, 1, 2)
        .with_style(FractureStyle::AuthoredPresentation);
    app.world_mut().write_message(VfxInRoom { room: Some(room), vfx: VfxMessage::Fracture(event) });
    app.update();

    let world = app.world_mut();
    let mut shards = world.query::<(&DebrisMotion, &PreparedPlanarMesh<ColorMaterial>)>();
    let (motion, draw) = shards.single(world).unwrap();
    assert!((motion.pos - Vec2::new(146.0, 95.5)).length() < 0.001);
    let material = world.resource::<Assets<ColorMaterial>>().get(&draw.material).unwrap();
    assert_eq!(material.texture, Some(texture));
    let mesh = world.resource::<Assets<Mesh>>().get(&draw.mesh).unwrap();
    let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
    else { panic!("the authored piece needs texture coordinates"); };
    assert!(uvs.iter().all(|uv| (28.0 / 64.0..=36.0 / 64.0).contains(&uv[0])
        && (3.0 / 32.0..=12.0 / 32.0).contains(&uv[1])));
    assert_eq!(world.resource::<Assets<Image>>().len(), 1);
}

#[test]
fn ordinary_sprites_share_one_fracture_pose_across_two_atlas_pages() {
    use ambition_persistence::settings::{VisualQualityBudget, VisualQualityProfile};
    use ambition_platformer2d_world::rooms::{PropDraw, PropSpec};
    use bevy::asset::RenderAssetUsages;
    use bevy::camera::visibility::RenderLayers;
    use bevy::mesh::{Indices, VertexAttributeValues};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::transform::TransformPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let profile = VisualQualityProfile::High;
    app.insert_resource(ResolvedVisualQuality { profile, budget: VisualQualityBudget::for_profile(profile) });
    app.init_resource::<ambition_time::ClockState>();
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<Image>>();
    app.init_resource::<Assets<TextureAtlasLayout>>();
    app.init_resource::<Assets<ColorMaterial>>();
    app.add_message::<VfxInRoom>();
    app.add_plugins(FracturePresentationPlugin);
    super::super::planar_mesh::install_planar_mesh_2d::<ColorMaterial>(&mut app);
    let first_camera = app.world_mut().spawn((Camera2d, RenderLayers::layer(0))).id();
    app.world_mut().spawn(SessionRoot(SessionScopeId(0)));

    let room = LiveRoomInstance::ACTIVATION;
    let geometry = ae::World::new("room", Vec2::splat(320.0), Vec2::ZERO, Vec::new());
    app.world_mut().spawn((RoomInstanceRoot, room, RoomGeometry(geometry.clone())));
    let center = Vec2::new(140.0, 100.0);
    let nominal = Vec2::new(30.0, 26.0);
    let bounds = ae::Aabb::new(center, nominal);
    let scope = SessionSpawnScope::UNSCOPED.in_room(Some(room));
    for (order, offset) in [-8.0, 8.0].into_iter().enumerate() {
        let prop = PropSpec {
            id: "assembly".into(), name: "Assembly".into(), kind: format!("patch-{order}"),
            pos: center + Vec2::X * offset, size: nominal, rotation_radians: 0.0, flip_x: false, flip_y: false,
            draw: PropDraw::Decoration, draw_order: None, scenery_depth: None, present_when: None,
        };
        super::super::world::spawn_room_prop(&mut app.world_mut().commands(), scope, &geometry, &prop, order, None, None, Default::default());
    }
    app.world_mut().flush();
    let colors = [Color::srgb(0.8, 0.3, 0.2), Color::srgb(0.1, 0.3, 0.8)];
    let mut image_ids = Vec::new();
    let mut expected_depths = Vec::new();
    for (order, tint) in colors.into_iter().enumerate() {
        let world = app.world_mut();
        let image = world.resource_mut::<Assets<Image>>().add(Image::new_fill(
            Extent3d { width: 32, height: 32, depth_or_array_layers: 1 },
            TextureDimension::D2, &[255; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
        ));
        image_ids.push(image.id());
        let mut atlas = TextureAtlasLayout::new_empty(UVec2::splat(32));
        let index = atlas.add_texture(URect::from_corners(UVec2::new(8, 4), UVec2::new(24, 20)));
        let layout = world.resource_mut::<Assets<TextureAtlasLayout>>().add(atlas);
        let prop = world.query::<(Entity, &PropVisual, &Transform)>().iter(world)
            .find(|(_, prop, _)| prop.kind == format!("patch-{order}")).unwrap();
        let entity = prop.0;
        expected_depths.push(prop.2.translation.z);
        world.entity_mut(entity).remove::<Sprite>().insert(PreparedSpriteFrame::centered(Sprite {
            image,
            texture_atlas: Some(TextureAtlas { layout, index }),
            color: tint,
            custom_size: Some(nominal),
            flip_x: order == 1,
            ..Default::default()
        }));
    }
    app.update();
    let mut event = Fracture::synthetic(None, bounds, BreakMotion::Collapse, 72, 2);
    event.source = FractureSource::Prop("assembly".into());
    app.world_mut().write_message(VfxInRoom { room: Some(room), vfx: VfxMessage::Fracture(event) });
    app.update();

    let world = app.world_mut();
    assert!(world.query::<&FeatureVisual>().iter(world).next().is_none());
    let mut parents = world.query::<(Entity, &DebrisMotion, Option<&Children>)>();
    assert!(parents.iter(world).any(|(_, _, children)| children.is_some_and(|children| children.len() == 2)));
    assert_eq!(world.resource::<Assets<Image>>().len(), 2);
    let mut draws = world.query::<(&PreparedPlanarMesh<ColorMaterial>, &GlobalTransform, Option<&ChildOf>, &Mesh2d)>();
    let materials = world.resource::<Assets<ColorMaterial>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let mut areas = [0.0; 2];
    for (draw, placement, parent, _) in draws.iter(world) {
        let material = materials.get(&draw.material).unwrap();
        let index = image_ids.iter().position(|id| *id == material.texture.as_ref().unwrap().id()).unwrap();
        assert_eq!(material.color, colors[index]);
        let mesh = meshes.get(&draw.mesh).unwrap();
        let Some(VertexAttributeValues::Float32x3(vertices)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("a piece must have vertices");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("a piece must have UV coordinates");
        };
        assert!(uvs.iter().all(|uv| (0.25..=0.75).contains(&uv[0]) && (0.125..=0.625).contains(&uv[1])));
        assert!(vertices.iter().all(|vertex| {
            (placement.transform_point(Vec3::from_array(*vertex)).z - expected_depths[index]).abs() < 1e-5
        }));
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("a piece must have triangles");
        };
        for tri in indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]]
                .map(|i| Vec3::from_array(vertices[i as usize]).truncate());
            areas[index] += (b - a).perp_dot(c - a) * 0.5;
        }
        if let Some(parent) = parent {
            assert!(world.get::<DebrisMotion>(parent.parent()).is_some());
        }
    }
    for area in areas {
        assert!((area - nominal.x * nominal.y).abs() < 0.01, "wrong area {area}");
    }
    let before: BTreeMap<_, _> = parents.iter(world)
        .map(|(id, motion, _)| (id, (motion.pos, motion.remaining))).collect();
    let second_camera = world.spawn((Camera2d, RenderLayers::layer(0))).id();
    app.update();
    assert_eq!(parents.iter(app.world()).count(), before.len());
    let world = app.world_mut();
    world.get_mut::<Camera>(first_camera).unwrap().is_active = false;
    world.get_mut::<Camera>(second_camera).unwrap().is_active = false;
    app.update();
    assert_eq!(draws.iter(app.world()).count(), 0);
    app.world_mut().get_mut::<Camera>(second_camera).unwrap().is_active = true;
    app.update();
    assert!(draws.iter(app.world()).count() >= before.len());
    assert_eq!(before, parents.iter(app.world())
        .map(|(id, motion, _)| (id, (motion.pos, motion.remaining))).collect());

    let shard = *before.keys().next().unwrap();
    app.world_mut().get_mut::<DebrisMotion>(shard).unwrap().remaining = 0.14;
    app.update();
    let world = app.world();
    let materials = world.resource::<Assets<ColorMaterial>>();
    for (id, _, _) in parents.iter(world) {
        let paint = world.get::<PiecePaint>(id).unwrap();
        let expected = if id == shard { 0.5 } else { 1.0 };
        for patch in &paint.patches {
            assert_eq!(materials.get(&patch.material).unwrap().color.alpha(), expected);
        }
    }
}

#[test]
fn generic_impacts_get_room_capacity_during_a_large_fracture_burst() {
    use ambition_persistence::settings::{VisualQualityBudget, VisualQualityProfile};
    use ambition_vfx::vfx::PhysicsDebrisCue;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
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
    for room in [first, second] {
        app.world_mut().spawn((RoomInstanceRoot, room, RoomGeometry(
            ae::World::new("room", Vec2::splat(320.0), Vec2::ZERO, Vec::new()),
        )));
    }
    let center = Vec2::new(140.0, 100.0);
    let bounds = ae::Aabb::new(center, Vec2::splat(10.0));
    for seed in 0..50 {
        let burst = Fracture::synthetic(None, bounds, BreakMotion::Collapse, seed, seed + 3);
        app.world_mut().write_message(VfxInRoom { room: Some(first), vfx: VfxMessage::Fracture(burst) });
    }
    app.world_mut().write_message(DebrisBurstMessage {
        room: Some(second), pos: center, cue: PhysicsDebrisCue::Impact, tick: 2,
    });
    app.update();

    let world = app.world_mut();
    let mut pieces = world.query::<(&InRoomInstance, &DebrisMotion, &FractureVisual)>();
    assert_eq!(pieces.iter(world).count(), DebrisBudget::from_quality(None).new);
    assert_eq!(pieces.iter(world).filter(|(room, _, stamp)| room.0 == second && stamp.0.tick == 2).count(), 1);
    let admitted: std::collections::BTreeSet<_> = pieces.iter(world).map(|(room, _, stamp)| (room.0, stamp.0.tick)).collect();
    assert_eq!(admitted.len(), DebrisBudget::from_quality(None).new);
    assert!(world.resource::<Assets<Image>>().is_empty());

    let profile = VisualQualityProfile::Potato;
    app.insert_resource(ResolvedVisualQuality { profile, budget: VisualQualityBudget::for_profile(profile) });
    app.update();
    assert_eq!(pieces.iter(app.world()).count(), 12);
    app.world_mut().resource_mut::<PhysicsSandboxSettings>().debris_enabled = false;
    app.update();
    assert_eq!(pieces.iter(app.world()).count(), 0);
}
