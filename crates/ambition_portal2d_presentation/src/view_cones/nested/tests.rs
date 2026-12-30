use super::*;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_portal2d::PortalChannelColor;

fn facing_windows(half_lengths: [f32; 2]) -> App {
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
    for ((end, x, normal), half_length) in [
        (PortalChannelColor::Purple, 500.0, Vec2::X),
        (PortalChannelColor::Yellow, 660.0, Vec2::NEG_X),
    ]
    .into_iter()
    .zip(half_lengths)
    {
        let portal = PlacedPortal::fixed(
            PortalChannel::Authored(end),
            Vec2::new(x, 300.0),
            normal,
            half_length,
        )
        .unwrap();
        app.world_mut().spawn((portal, InRoomInstance(room)));
    }

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));
    app
}

#[test]
fn facing_windows_have_distinct_child_images_and_draw_from_the_leaf_up() {
    let mut app = facing_windows([46.0; 2]);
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

    // The card view uses its own camera for the rest of the frame.
    for (entity, ..) in &children {
        app.world_mut().get_mut::<Camera>(*entity).unwrap().is_active = false;
    }
    app.update();
    for (entity, expected, _) in &children {
        assert!(app.world().get::<Camera>(*entity).unwrap().is_active);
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
fn a_nested_capture_keeps_the_full_backdrop_and_the_parent_pixel_grid() {
    let mut app = facing_windows([50.0, 45.0]);
    // The pair's connection reflects, as the resolver writes it on both ends.
    let world = app.world_mut();
    for mut portal in world.query::<&mut ambition_portal2d::PlacedPortal>().iter_mut(world) {
        portal.convention = ambition_platformer2d_core::frame::MapConvention::Reflection;
    }
    let observer = app.world_mut().spawn_empty().id();
    let center = Vec2::new(580.0, 300.0);
    let chart_size = Vec2::new(460.0, 1200.0);
    let mut views = crate::PortalObserverViews::default();
    views.set_windows([(
        observer,
        crate::PortalWindowView {
            center_world: center,
            visible_view: chart_size,
            axis: Vec2::Y,
            texels_per_world: Vec2::ONE,
        },
    )]);
    app.insert_resource(views)
        .insert_resource(PortalViewers::one(PortalViewer {
            present: true,
            observer: Some(observer),
            eye: center,
            room: Some(LiveRoomInstance::ACTIVATION),
            ..default()
        }));
    app.world_mut()
        .resource_mut::<PortalViewConeConfig>()
        .capture_camera_mode = PortalCaptureCameraMode::MappedCameraSnapshot;

    let entry = PortalChannel::Authored(PortalChannelColor::Purple);
    let mut previous_root_pixels = None;
    for quality_density in [0.55, 0.8] {
        app.world_mut()
            .resource_mut::<PortalViewConeConfig>()
            .texels_per_world_px = quality_density;
        app.update();
        let world = app.world_mut();
        let mut captures = world.query::<(
            Entity,
            &PortalViewRig,
            &Camera,
            Option<&NestedPortalCapture>,
        )>();
        let rows: Vec<_> = captures
            .iter(world)
            .filter(|(_, _, camera, _)| camera.is_active)
            .collect();
        let &(root, root_rig, _, _) = rows
            .iter()
            .find(|(_, rig, _, path)| path.is_none() && rig.channel() == entry)
            .unwrap();
        if let Some(previous) = previous_root_pixels {
            assert_ne!(
                root_rig.target_size, previous,
                "the parent capture uses new texture dimensions"
            );
        }
        previous_root_pixels = Some(root_rig.target_size);

        // This pair maps X to 660 + 0.9 × (X − 500). The room origin is at its center.
        let mut world_x = 660.0 + 0.9 * (center.x - 500.0);
        let mut world_extent = Vec2::new(chart_size.y, chart_size.x) * 0.9;
        let mut parent_rig = root_rig;
        for depth in 1..=2 {
            let (_, child, _, _) = rows
                .iter()
                .find(|(_, _, _, path)| {
                    path.is_some_and(|path| {
                        path.root == root
                            && path.path.len() == depth
                            && path.path.iter().all(|channel| *channel == entry)
                    })
                })
                .expect("the parent sees its next portal");
            world_extent *= 0.9;
            world_x = 660.0 + 0.9 * (world_x - 500.0);
            let expected_anchor = Vec2::new(world_x - 500.0, 0.0);
            let backdrop = child.parallax_visible_view().unwrap();
            assert!(
                child.parallax_anchor().abs_diff_eq(expected_anchor, 1e-3)
                    && backdrop.abs_diff_eq(world_extent, 1e-3),
                "depth {depth}: got anchor {:?} and extent {backdrop:?}, expected {expected_anchor:?} and {world_extent:?}",
                child.parallax_anchor(),
            );
            let parent_density =
                parent_rig.target_size.as_vec2() / parent_rig.captured.unwrap().size;
            let child_density = child.target_size.as_vec2() / child.captured.unwrap().size;
            assert!(
                child_density.abs_diff_eq(parent_density / 0.9, 1e-4),
                "depth {depth}: got {child_density:?} instead of the mapped parent grid {:?}",
                parent_density / 0.9,
            );
            parent_rig = child;
        }
    }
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
