use super::*;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_portal2d::PortalChannelColor;

#[test]
fn facing_windows_have_distinct_child_images_and_draw_from_the_leaf_up() {
    let mut app = App::new();
    let world_size = Vec2::new(1000.0, 600.0);
    let room = LiveRoomInstance::ACTIVATION;
    crate::one_live_room(&mut app, world_size);
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<PortalClipMaterial>>()
        .init_resource::<Time>()
        .insert_resource(crate::PortalEffectSelection {
            active: crate::PortalVisualEffect::ViewCones,
        })
        .insert_resource(PortalCaptureQualityBudget {
            max_active_captures: 6,
        })
        .insert_resource(PortalViewConeConfig {
            mode: PortalViewConeMode::Static,
            static_depth: 800.0,
            static_spread: 0.0,
            recursion_depth: 2,
            ..default()
        })
        .insert_resource(PortalViewers::one(PortalViewer {
            present: true,
            eye: Vec2::new(580.0, 300.0),
            room: Some(room),
            ..default()
        }))
        .add_systems(Update, (sync_portal_view_cones, sync).chain());
    for (end, x, normal) in [
        (PortalChannelColor::Purple, 500.0, Vec2::X),
        (PortalChannelColor::Yellow, 660.0, Vec2::NEG_X),
    ] {
        let portal = PlacedPortal::fixed(
            PortalChannel::Authored(end),
            Vec2::new(x, 300.0),
            normal,
            46.0,
        )
        .unwrap();
        app.world_mut().spawn((portal, InRoomInstance(room)));
    }

    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(1));
    app.update();
    let world = app.world_mut();
    let mut captures = world.query::<(
        Entity,
        &PortalViewRig,
        &Camera,
        &RenderTarget,
        Option<&NestedPortalCapture>,
    )>();
    let mut images = HashSet::new();
    let mut children = Vec::new();
    let rows: Vec<_> = captures.iter(world).collect();
    for &(entity, rig, camera, target, path) in &rows {
        assert!(camera.is_active);
        let RenderTarget::Image(target) = target else {
            panic!("capture target image")
        };
        assert!(images.insert(target.handle.id()));
        let window_layers = world.get::<RenderLayers>(rig.cone).unwrap();
        if let Some(path) = path {
            let &(parent, parent_rig, parent_camera, _, _) = rows
                .iter()
                .find(|(entity, _, _, _, other)| {
                    if path.path.len() == 1 {
                        *entity == path.root
                    } else {
                        other.is_some_and(|other| {
                            other.root == path.root
                                && other.path == path.path[..path.path.len() - 1]
                        })
                    }
                })
                .unwrap();
            assert!(camera.order < parent_camera.order);
            assert!(window_layers.iter().eq([parent_rig.parallax_layer()]));
            assert!(window_layers.intersects(world.get::<RenderLayers>(parent).unwrap()));
            assert!(!window_layers.intersects(world.get::<RenderLayers>(entity).unwrap()));
            assert!(path.path.iter().all(|channel| *channel == rig.channel()));
            children.push((entity, target.handle.clone(), path.path.len()));
        } else {
            assert!(window_layers.iter().eq([PORTAL_WINDOW_RENDER_LAYER]));
        }
    }
    assert_eq!(images.len(), 6);
    assert_eq!(
        children.iter().filter(|(_, _, depth)| *depth == 2).count(),
        2
    );

    app.update();
    for (entity, expected, _) in &children {
        let RenderTarget::Image(target) = app.world().get::<RenderTarget>(*entity).unwrap() else {
            panic!("retained image")
        };
        assert_eq!(&target.handle, expected);
    }

    app.world_mut()
        .resource_mut::<PortalCaptureQualityBudget>()
        .max_active_captures = 3;
    app.update();
    let world = app.world_mut();
    let depths: Vec<_> = world
        .query::<&NestedPortalCapture>()
        .iter(world)
        .map(|path| path.path.len())
        .collect();
    assert_eq!(depths, [1]);

    app.world_mut()
        .resource_mut::<PortalViewConeConfig>()
        .recursion_depth = 0;
    app.update();
    assert!(children
        .iter()
        .all(|(entity, _, _)| app.world().get::<PortalViewRig>(*entity).is_none()));
}

#[test]
fn reflected_parent_polygon_limits_the_mouth_and_sight_starts_at_the_exit() {
    let parent = [
        Vec2::new(0.0, 0.0),
        Vec2::new(40.0, 20.0),
        Vec2::new(40.0, -20.0),
    ];
    let aperture = PlacedPortal::fixed(
        PortalChannel::Authored(PortalChannelColor::Purple),
        Vec2::new(30.0, 10.0),
        Vec2::NEG_X,
        20.0,
    )
    .unwrap()
    .aperture();
    let domain = Domain::new(&parent).unwrap();
    let interval = domain.restrict_mouth(&aperture).unwrap();
    assert_eq!(interval, (-5.0, 20.0));
    let occluder_behind_exit = ae::Aabb::new(Vec2::new(-10.0, 0.0), Vec2::new(2.0, 20.0));
    let occluder_in_view = ae::Aabb::new(Vec2::new(10.0, 0.0), Vec2::new(2.0, 20.0));
    let eye = Vec2::new(-20.0, 0.0);
    let exit = PortalFrame::fixed(Vec2::ZERO, Vec2::X);
    let quality = PortalApertureLosQuality::Medium;
    let clear = Sight {
        interval,
        exit,
        occluders: &[occluder_behind_exit],
    };
    let blocked = Sight {
        interval,
        exit,
        occluders: &[occluder_in_view],
    };
    assert_eq!(clear.fraction(eye, &aperture, quality), 1.0);
    assert_eq!(blocked.fraction(eye, &aperture, quality), 0.0);
}
