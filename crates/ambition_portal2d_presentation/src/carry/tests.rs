use ambition_sprite_fx::planar::PreparedPlanarMesh;
use super::*;
use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
use ambition_platformer2d_shared_tangle::body::geometry::{BodyGeometry, MaterialBudget};
use ambition_portal2d::{PortalChannel, PortalChannelColor, PortalGunColor};
use bevy::camera::Viewport;

const WORLD: Vec2 = Vec2::new(1000.0, 600.0);

fn test_app() -> App {
    let mut app = App::new();
    crate::one_live_room(&mut app, WORLD);
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<TextureAtlasLayout>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<PortalClipMaterial>>()
        .init_resource::<ambition_portal2d::PortalTuning>()
        .init_resource::<BodyGeometry>()
        .init_resource::<PortalCarryAtlas>()
        .init_resource::<CarryQuadPool>()
        .add_systems(First, give_back_carried_layers)
        .add_systems(Update, (ambition_portal2d::publish_portal_apertures, ambition_portal2d::publish_portal_passages).chain())
        .add_systems(PostUpdate, carry_through_pairs);
    app.world_mut().spawn((
        Camera2d,
        MainCamera,
        Camera {
            viewport: Some(Viewport {
                physical_size: UVec2::splat(512),
                ..default()
            }),
            ..default()
        },
        Projection::Orthographic(OrthographicProjection {
            area: Rect::from_center_size(Vec2::ZERO, WORLD),
            ..OrthographicProjection::default_2d()
        }),
    ));
    app
}

fn add_pair(app: &mut App, channel: PortalChannel, entry: f32, exit: f32) {
    for portal in [
        PlacedPortal::fixed(channel, Vec2::new(entry, 300.0), Vec2::NEG_X, 100.0).unwrap(),
        PlacedPortal::fixed(channel.partner(), Vec2::new(exit, 300.0), Vec2::X, 100.0).unwrap(),
    ] {
        app.world_mut().spawn(portal);
    }
}

fn authored_entry() -> PortalChannel {
    PortalChannel::Authored(PortalChannelColor::Purple)
}

fn spawn_body(app: &mut App, budget: PieceBudget, y: f32, entry: PortalChannel) -> Entity {
    let pos = Vec2::new(498.0, y);
    let size = Vec2::splat(48.0);
    let body = app.world_mut().spawn((MaterialBudget(budget), ae::BodyKinematics {
        pos, canonical_size: size, ..Default::default()
    })).id();
    app.world_mut()
        .spawn((
            PortalSceneBody,
            crate::PortalBodyView {
                body,
                pos,
                canonical_size: size,
                material: Default::default(),
                size,
                facing: 1.0,
            },
            crate::PortalTransitView { straddling: entry },
            Sprite::from_color(Color::WHITE, size),
            Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(pos, 20.0)),
        ))
        .id()
}

#[derive(Debug, PartialEq)]
struct Piece {
    at: Vec3,
    scale: Vec3,
    rotation: Quat,
    positions: Vec<[f32; 3]>,
}

#[derive(Debug, PartialEq)]
struct Outcome {
    on_world: bool,
    active_capture: bool,
    pieces: Vec<Piece>,
}

fn outcome(app: &mut App, visual: Entity) -> Outcome {
    let world = app.world_mut();
    let layers = world
        .get::<RenderLayers>(visual)
        .cloned()
        .unwrap_or_default();
    let on_world = layers.intersects(&RenderLayers::layer(0));
    let capture = world
        .query_filtered::<(&Camera, &RenderTarget, &RenderLayers), With<PortalCarryCamera>>()
        .iter(world)
        .find_map(|(camera, target, capture_layers)| {
            if !layers.intersects(capture_layers) {
                return None;
            }
            let RenderTarget::Image(image) = target else {
                return None;
            };
            Some((camera.is_active, image.handle.clone()))
        });
    let Some((active_capture, image)) = capture else {
        return Outcome {
            on_world,
            active_capture: false,
            pieces: Vec::new(),
        };
    };
    let quads: Vec<_> = world
        .query_filtered::<(&Transform, &PreparedPlanarMesh<PortalClipMaterial>, &Visibility), With<PortalBodyPiece>>()
        .iter(world)
        .filter(|(_, _, shown)| **shown != Visibility::Hidden)
        .map(|(transform, draw, _)| (*transform, draw.material.clone(), draw.mesh.clone()))
        .collect();
    let materials = world.resource::<Assets<PortalClipMaterial>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let mut pieces: Vec<_> = quads
        .into_iter()
        .filter_map(|(transform, handle, mesh)| {
            let material = materials
                .get(&handle)
                .expect("a visible quad has its material");
            (material.color_texture == image).then_some(Piece {
                at: transform.translation,
                scale: transform.scale,
                rotation: transform.rotation,
                positions: match meshes.get(&mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
                    bevy::mesh::VertexAttributeValues::Float32x3(positions) => positions.clone(),
                    _ => panic!("piece positions must have three components"),
                },
            })
        })
        .collect();
    pieces.sort_by(|a, b| {
        a.at.x
            .total_cmp(&b.at.x)
            .then(a.at.y.total_cmp(&b.at.y))
            .then(a.at.z.total_cmp(&b.at.z))
    });
    Outcome {
        on_world,
        active_capture,
        pieces,
    }
}

fn warm_app() -> App {
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 532.0);
    add_pair(
        &mut app,
        PortalChannel::Authored(PortalChannelColor::Teal),
        550.0,
        750.0,
    );
    app.update();
    app
}

fn alone(budget: PieceBudget, y: f32) -> Outcome {
    let mut app = warm_app();
    let visual = spawn_body(&mut app, budget, y, authored_entry());
    app.update();
    outcome(&mut app, visual)
}

#[test]
fn an_attachment_extends_the_body_capture_and_uses_the_same_cut() {
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 800.0);
    app.update();
    let body = spawn_body(&mut app, PieceBudget::SINGLE_HOP, 300.0, authored_entry());
    let top = app.world_mut().spawn((
        PlanarMeshSource,
        Aabb::from_min_max(Vec3::new(-22.0, -6.0, 0.0), Vec3::new(22.0, 6.0, 0.0)),
        Visibility::Visible,
        Transform::from_xyz(-2.0, 82.0, 20.1),
        PortalDrawnWith(body),
    )).id();
    let private = app.world_mut().spawn((
        Sprite::from_color(Color::WHITE, Vec2::splat(400.0)),
        Transform::from_xyz(0.0, 300.0, 20.1),
        PortalDrawnWith(body),
        RenderLayers::none().with(PrivateCameraLayer::PortalCarry.at(WARM_SLOTS)),
    )).id();
    for _ in 0..3 { app.update(); }
    let family = outcome(&mut app, body);
    assert_eq!(app.world().resource::<PortalCarryAtlas>().load.families, 1);
    assert!(family.active_capture && !family.on_world);
    assert_eq!(family, outcome(&mut app, top));
    assert!(app.world().get::<CarriedLayers>(private).is_none());
    assert_eq!(family.pieces.len(), 2);
    for piece in family.pieces {
        let pose = Transform { translation: piece.at, scale: piece.scale, rotation: piece.rotation };
        let top = piece.positions.iter()
            .map(|point| pose.transform_point(Vec3::from_array(*point)).y)
            .max_by(f32::total_cmp)
            .unwrap();
        assert!((top - 88.0).abs() < 0.01, "the quad includes the attachment on each side: {top}");
    }
}

#[test]
fn independent_bodies_keep_their_geometry_and_depth_on_the_same_link() {
    let scene = |indices: &[usize]| {
        let mut app = warm_app();
        let mut visuals = Vec::new();
        for &index in indices {
            let visual = spawn_body(&mut app, PieceBudget::COMPOSED, 280.0 + index as f32 * 40.0, authored_entry());
            app.world_mut().get_mut::<Transform>(visual).unwrap().translation.z = 20.0 + index as f32 * 4.0;
            visuals.push(visual);
        }
        app.update();
        app.update();
        visuals.into_iter().map(|visual| outcome(&mut app, visual)).collect::<Vec<_>>()
    };
    for order in [[0,1], [1,0]] {
        let actual = scene(&order);
        let exit_depth = |outcome: &Outcome| outcome.pieces.iter()
            .find(|piece| piece.at.z < crate::PORTAL_EXIT_COPY_TOP).expect("a carried part").at.z;
        let first = order.iter().position(|index| *index == 0).unwrap();
        let second = order.iter().position(|index| *index == 1).unwrap();
        assert!(exit_depth(&actual[first]) < exit_depth(&actual[second]), "source depth order must survive transit");
        let geometry = |mut outcome: Outcome| {
            for piece in &mut outcome.pieces {
                if piece.at.z < crate::PORTAL_EXIT_COPY_TOP { piece.at.z = crate::PORTAL_EXIT_COPY_Z; }
            }
            outcome
        };
        for (index, actual) in order.into_iter().zip(actual) {
            let expected = scene(&[index]).remove(0);
            assert!(actual.active_capture && !actual.on_world);
            assert!(actual.pieces.iter().any(|piece| piece.at.z == 20.0 + index as f32 * 4.0));
            assert_eq!(geometry(actual), geometry(expected), "actor {index}: another root must not change its material");
        }
    }
}

#[test]
fn the_capture_includes_art_above_a_parented_body_picture() {
    let mut app = warm_app();
    let body = spawn_body(&mut app, PieceBudget::COMPOSED, 300.0, authored_entry());
    let joint = app.world_mut().spawn((
        Transform::from_xyz(0.0, 40.0, 0.0),
        ChildOf(body),
    )).id();
    app.world_mut().spawn((
        Sprite::from_color(Color::WHITE, Vec2::splat(20.0)),
        Transform::from_xyz(0.0, 24.0, 0.0),
        ChildOf(joint),
    ));
    app.update();
    app.update();

    let world = app.world_mut();
    let mut captures = world.query_filtered::<(&Camera, &Transform, &Projection), With<PortalCarryCamera>>();
    let (_, pose, projection) = captures.iter(world).find(|(camera, _, _)| camera.is_active).unwrap();
    let Projection::Orthographic(projection) = projection else {
        panic!("The carry camera must have an orthographic projection");
    };
    let ScalingMode::Fixed { height, .. } = projection.scaling_mode else {
        panic!("The carry camera must have a fixed chart");
    };
    let top = world.get::<Transform>(body).unwrap().translation.y + 40.0 + 24.0 + 10.0;
    assert!(pose.translation.y + height * 0.5 >= top);
}

#[test]
fn equal_depth_families_keep_distinct_exit_depths() {
    let mut app = warm_app();
    let mut visuals = [
        spawn_body(&mut app, PieceBudget::COMPOSED, 280.0, authored_entry()),
        spawn_body(&mut app, PieceBudget::COMPOSED, 320.0, authored_entry()),
    ];
    visuals.sort_unstable();
    app.update();
    app.update();

    let world = app.world_mut();
    let mut copies = world.query::<(&PortalCarryOrder, &Visibility)>();
    for visual in visuals {
        assert!(copies.iter(world).any(|(order, visibility)| {
            *order == PortalCarryOrder::Exit(visual) && *visibility != Visibility::Hidden
        }));
    }

    let exit_depths = visuals.map(|visual| {
        outcome(&mut app, visual).pieces.iter().find(|piece| {
            piece.at.z > crate::PORTAL_EXIT_COPY_Z && piece.at.z < crate::PORTAL_EXIT_COPY_TOP
        }).expect("the body has an exit piece").at.z
    });
    assert!(exit_depths[0] < exit_depths[1]);
}

#[test]
fn each_body_keeps_its_piece_policy_with_another_body_on_the_same_link() {
    let blocked = alone(PieceBudget { max_hops: 0, ..PieceBudget::SINGLE_HOP }, 280.0);
    let single = alone(PieceBudget::SINGLE_HOP, 280.0);
    let composed = alone(PieceBudget::COMPOSED, 280.0);
    assert!(!blocked.active_capture && blocked.pieces.is_empty());
    assert!(!single.active_capture && single.pieces.is_empty(), "a one-hop budget must refuse the second aperture");
    assert!(
        composed.pieces.len() > single.pieces.len(),
        "the second pair must require composed geometry"
    );

    for budgets in [
        [PieceBudget { max_hops: 0, ..PieceBudget::SINGLE_HOP }, PieceBudget::SINGLE_HOP],
        [PieceBudget::SINGLE_HOP, PieceBudget::COMPOSED],
    ] {
        let expected = [alone(budgets[0], 280.0), alone(budgets[1], 320.0)];
        for order in [[0, 1], [1, 0]] {
            let mut app = warm_app();
            let mut visuals = [Entity::PLACEHOLDER; 2];
            for index in order {
                visuals[index] = spawn_body(
                    &mut app,
                    budgets[index],
                    280.0 + 40.0 * index as f32,
                    authored_entry(),
                );
            }
            app.update();
            for index in 0..2 {
                assert_eq!(
                    outcome(&mut app, visuals[index]),
                    expected[index],
                    "budgets {budgets:?}, spawn order {order:?}, body {index}"
                );
            }
        }
    }
}

#[test]
fn a_portal_does_not_carry_fixed_scenery_at_sprite_depth() {
    let mut app = warm_app();
    let mut sprite = || {
        app.world_mut()
            .spawn((
                Sprite::from_color(Color::WHITE, Vec2::splat(48.0)),
                bevy::sprite::Anchor::default(),
                Transform::from_translation(
                    PortalWorldFrame { size: WORLD }.to_render(Vec2::new(498.0, 320.0), 10.7),
                ),
            ))
            .id()
    };
    let free = sprite();
    let scenery = sprite();
    app.world_mut()
        .entity_mut(scenery)
        .insert(crate::PortalFixedScenery);
    app.update();

    assert!(outcome(&mut app, free).active_capture);
    let fixed = outcome(&mut app, scenery);
    assert!(fixed.on_world);
    assert!(!fixed.active_capture && fixed.pieces.is_empty());
}

#[test]
fn a_prepared_sprite_keeps_its_carry_cut_without_a_plane_binding() {
    let scene = |bind_plane: bool| {
        let mut app = warm_app();
        let prepared = PreparedSpriteFrame {
            raster: Sprite::from_color(Color::WHITE, Vec2::new(48.0, 32.0)),
            anchor: bevy::sprite::Anchor(Vec2::new(0.25, -0.25)),
        };
        let at = Transform::from_translation(
            PortalWorldFrame { size: WORLD }.to_render(Vec2::new(498.0, 320.0), 10.7),
        );
        let mut root = app.world_mut().spawn(at);
        if bind_plane {
            root.insert(prepared.with_plane());
        } else {
            root.insert(prepared);
        }
        let root = root.id();
        app.update();
        outcome(&mut app, root)
    };

    let plane = scene(true);
    assert!(plane.active_capture && !plane.pieces.is_empty());
    assert_eq!(scene(false), plane);
}

#[test]
fn a_free_drawable_keeps_the_room_policy_beside_a_body_with_its_own_policy() {
    let scene = |with_body: bool| {
        let mut app = warm_app();
        app.insert_resource(ambition_portal2d::PortalTuning {
            geometry: ambition_portal2d::PortalGeometry::Composed { max_scale_exponent: 12,
                max_hops: PieceBudget::COMPOSED.max_hops,
                max_pieces: PieceBudget::COMPOSED.max_pieces,
            },
            ..default()
        });
        let body = with_body.then(|| {
            spawn_body(
                &mut app,
                PieceBudget::SINGLE_HOP,
                280.0,
                authored_entry(),
            )
        });
        let visual = app
            .world_mut()
            .spawn((
                Sprite::from_color(Color::WHITE, Vec2::splat(48.0)),
                bevy::sprite::Anchor::default(),
                Transform::from_translation(
                    PortalWorldFrame { size: WORLD }.to_render(Vec2::new(498.0, 320.0), 20.0),
                ),
            ))
            .id();
        app.update();
        let drawn = outcome(&mut app, visual);
        let body = body.map(|body| outcome(&mut app, body));
        (drawn, body)
    };
    let (expected, _) = scene(false);
    let (actual, body) = scene(true);
    let body = body.expect("the second scene includes the body");
    assert!(expected.active_capture && expected.pieces.len() > body.pieces.len());
    assert_eq!(actual, expected);
    assert_eq!(body, alone(PieceBudget::SINGLE_HOP, 280.0));
}

#[test]
fn a_body_stays_visible_on_the_first_frame_of_an_authored_or_new_gun_pair() {
    for placed_late in [false, true] {
        let mut app = test_app();
        let entry = if placed_late {
            PortalChannel::Gun(PortalGunColor::BLUE)
        } else {
            authored_entry()
        };
        let visual = spawn_body(&mut app, PieceBudget::SINGLE_HOP, 300.0, entry);
        if placed_late {
            app.update();
        }
        add_pair(&mut app, entry, 500.0, 532.0);
        app.update();
        let first = outcome(&mut app, visual);
        assert!(first.on_world || first.active_capture, "no camera can draw the source on its first portal frame: {first:?}, placed late {placed_late}");

        app.update();
        let next = outcome(&mut app, visual);
        assert!(
            !next.on_world && next.active_capture && next.pieces.len() >= 2,
            "the capture must take over after preparation: {next:?}, placed late {placed_late}"
        );
    }
}

#[test]
fn a_moving_rotating_pair_keeps_two_pieces_as_the_body_changes_ends() {
    let mut app = test_app();
    let entry = authored_entry();
    let a = app.world_mut().spawn(PlacedPortal::fixed(entry, Vec2::new(2200.0, 876.0), Vec2::X, 100.0).unwrap()).id();
    let b = app.world_mut().spawn(PlacedPortal::fixed(entry.partner(), Vec2::new(2550.0, 680.0), Vec2::X, 100.0).unwrap()).id();
    let visual = spawn_body(&mut app, PieceBudget::COMPOSED, 300.0, entry);
    app.world_mut().entity_mut(visual).insert(Aabb {
        center: Vec3::ZERO.into(),
        half_extents: Vec3::new(24.0, 24.0, 0.0).into(),
    });
    app.update();
    app.update();
    let mut images = None;
    let materials = app.world().resource::<Assets<PortalClipMaterial>>().len();
    let meshes = app.world().resource::<Assets<Mesh>>().len();

    for degree in 0..360 {
        let angle = (degree as f32).to_radians();
        let center = Vec2::new(2200.0 + 40.0 * angle.sin(), 876.0 + 20.0 * angle.cos());
        for (entity, pos, normal) in [
            (a, center, Vec2::from_angle(angle)),
            (b, center + Vec2::new(350.0, -196.0), Vec2::from_angle(angle * 0.7)),
        ] {
            let mut portal = app.world_mut().get_mut::<PlacedPortal>(entity).unwrap();
            portal.pos = pos;
            portal.normal = normal;
        }
        let side = app.world().get::<PlacedPortal>(if degree < 180 { a } else { b }).unwrap().clone();
        let body = app.world().get::<crate::PortalBodyView>(visual).unwrap().body;
        let pos = side.pos + side.normal * 3.0;
        app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap().pos = pos;
        app.world_mut().get_mut::<crate::PortalBodyView>(visual).unwrap().pos = pos;
        app.world_mut().get_mut::<crate::PortalTransitView>(visual).unwrap().straddling = side.channel;
        *app.world_mut().get_mut::<Transform>(visual).unwrap() =
            Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(side.pos, 20.0));
        app.update();
        let drawn = outcome(&mut app, visual);
        assert!(drawn.active_capture && !drawn.on_world, "degree={degree}: {drawn:?}");
        assert_eq!(drawn.pieces.len(), 2, "degree={degree}: {drawn:?}");
        let count = app.world().resource::<Assets<Image>>().len();
        assert_eq!(count, *images.get_or_insert(count));
        assert_eq!(app.world().resource::<Assets<PortalClipMaterial>>().len(), materials);
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), meshes);
    }
}

#[test]
fn a_body_part_is_drawn_through_an_opening_before_centre_transit_starts() {
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 800.0);
    let visual = spawn_body(&mut app, PieceBudget::COMPOSED, 300.0, authored_entry());
    app.world_mut().entity_mut(visual).remove::<crate::PortalTransitView>();
    for _ in 0..6 { app.update(); }
    let without_transit = outcome(&mut app, visual);
    assert!(!without_transit.on_world);
    assert!(without_transit.active_capture);
    assert!(without_transit.pieces.len() >= 2);
    app.world_mut().entity_mut(visual).insert(crate::PortalTransitView { straddling: authored_entry() });
    for _ in 0..3 { app.update(); }
    assert_eq!(without_transit, outcome(&mut app, visual));
}

#[test]
fn a_reaching_swing_does_not_move_a_bodys_near_foot_into_the_aperture_wedge() {
    let mut app = test_app();
    let entry = authored_entry();
    for portal in [
        PlacedPortal::fixed(entry, Vec2::new(534.0, 312.0), Vec2::NEG_Y, 40.0).unwrap(),
        PlacedPortal::fixed(entry.partner(), Vec2::new(200.0, 100.0), Vec2::NEG_Y, 40.0).unwrap(),
    ] { app.world_mut().spawn(portal); }
    let visual = spawn_body(&mut app, PieceBudget::SINGLE_HOP, 300.0, entry);
    for _ in 0..6 { app.update(); }
    let foot = PortalWorldFrame { size: WORLD }.to_render(Vec2::new(492.0, 322.0), 0.0).truncate();
    let paints = |outcome: &Outcome| outcome.pieces.iter().any(|piece| {
        if piece.positions.len() < 3 { return false; }
        let points: Vec<Vec2> = piece.positions.iter().map(|position|
            (piece.at + piece.rotation * (piece.scale * Vec3::from_array(*position))).truncate()).collect();
        let mut positive = false;
        let mut negative = false;
        for index in 0..points.len() {
            let a = points[index]; let b = points[(index+1)%points.len()];
            let side = (b-a).perp_dot(foot-a);
            positive |= side > 0.001;
            negative |= side < -0.001;
        }
        !(positive && negative)
    });
    assert!(paints(&outcome(&mut app, visual)));
    app.world_mut().spawn((Sprite::from_color(Color::WHITE, Vec2::splat(48.0)),
        bevy::sprite::Anchor::default(),
        Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(Vec2::new(512.0, 320.0), 25.0)),
        ambition_platformer2d_shared_tangle::body::geometry::ReachesFrom(Vec2::new(498.0,300.0))));
    for _ in 0..3 { app.update(); }
    assert!(paints(&outcome(&mut app, visual)), "the foot outside the mouth must remain in the near chart");
}

#[test]
fn capture_resolution_tracks_the_view_without_changing_material_and_releases_idle_targets() {
    let mut app = warm_app();
    let visual = spawn_body(&mut app, PieceBudget::COMPOSED, 300.0, authored_entry());
    for _ in 0..3 { app.update(); }
    let expected = outcome(&mut app, visual);
    let initial_side = app.world().resource::<PortalCarryAtlas>().slots[0].side;
    let camera = app.world_mut().query_filtered::<Entity, With<MainCamera>>().single(app.world()).unwrap();
    app.world_mut().get_mut::<Camera>(camera).unwrap().viewport.as_mut().unwrap().physical_size = UVec2::splat(2048);
    app.update();
    let large_side = app.world().resource::<PortalCarryAtlas>().slots[0].side;
    assert!(large_side > initial_side);
    assert_eq!(outcome(&mut app, visual), expected);
    if let Projection::Orthographic(projection) = &mut *app.world_mut().get_mut::<Projection>(camera).unwrap() {
        projection.area = Rect::from_center_size(Vec2::ZERO, WORLD * 0.5);
    }
    app.update();
    assert!(app.world().resource::<PortalCarryAtlas>().slots[0].side > large_side);
    assert_eq!(outcome(&mut app, visual), expected);
    let retired = app.world().resource::<PortalCarryAtlas>().slots[0].image.clone().unwrap();
    app.world_mut().despawn(visual);
    app.update();
    assert_eq!(app.world().resource::<PortalCarryAtlas>().load.texture_bytes, 0);
    assert!(!app.world().resource::<Assets<Image>>().contains(retired.id()));
    assert!(app.world().resource::<Assets<PortalClipMaterial>>().iter().all(|(_,material)| material.color_texture != retired));
}

#[test]
fn carry_targets_survive_order_and_density_changes_within_the_budget() {
    let existing = [2048, 256];
    let budget = (2048_u64.pow(2) + 256_u64.pow(2)) * 4;
    let mut sides = [256, 1024];
    assert_eq!(assign_slots(&mut sides, &existing, budget), [Some(1), Some(0)]);
    assert_eq!(sides, [256, 2048]);

    let mut sides = [256, 1024];
    let budget = (1024_u64.pow(2) + 256_u64.pow(2)) * 4;
    assert_eq!(assign_slots(&mut sides, &existing, budget), [Some(1), Some(0)]);
    assert_eq!(sides, [256, 1024]);
}

#[test]
fn storage_pressure_reduces_quality_and_keeps_more_than_sixteen_families_partitioned() {
    let mut app = warm_app();
    let bytes = 20 * 32 * 32 * 4;
    app.world_mut().resource_mut::<PortalCarryAtlas>().budget.max_texture_bytes = bytes;
    let visuals: Vec<_> = (0..20).map(|index|
        spawn_body(&mut app, PieceBudget::COMPOSED, 280.0 + index as f32, authored_entry())).collect();
    for _ in 0..4 { app.update(); }
    let load = app.world().resource::<PortalCarryAtlas>().load;
    assert_eq!(load.families, 20);
    assert_eq!(load.material_proxies, 0);
    assert_eq!(load.reduced_resolution, 20);
    assert!(load.texture_bytes <= bytes);
    for &visual in &visuals {
        let result = outcome(&mut app, visual);
        assert!(result.active_capture && !result.on_world && result.pieces.len() >= 2, "{result:?}");
    }
    app.world_mut().resource_mut::<PortalCarryAtlas>().budget.max_texture_bytes = 0;
    app.update();
    app.update();
    let load = app.world().resource::<PortalCarryAtlas>().load;
    assert_eq!(load.material_proxies, 20);
    assert_eq!(load.texture_bytes, 0);
    for visual in visuals {
        assert!(app.world().get::<RenderLayers>(visual).unwrap().iter().next().is_none());
        assert!(app.world().get::<PortalCarried>(visual).is_some());
    }
    let drawn = app.world_mut().query_filtered::<&Visibility, With<PortalBodyPiece>>()
        .iter(app.world()).filter(|shown| **shown != Visibility::Hidden).count();
    assert!(drawn >= 40, "overflow must retain the admitted near and far geometry");
}

#[test]
fn a_material_proxy_keeps_physical_scale_and_persistent_reflection() {
    let mut app = warm_app();
    app.world_mut().resource_mut::<PortalCarryAtlas>().budget.max_texture_bytes = 0;
    let visual = spawn_body(&mut app, PieceBudget::COMPOSED, 300.0, authored_entry());
    // The pair's connection reflects, as the resolver writes it on both ends.
    let world = app.world_mut();
    for mut portal in world.query::<&mut ambition_portal2d::PlacedPortal>().iter_mut(world) {
        portal.convention = ambition_platformer2d_core::frame::MapConvention::Reflection;
    }
    let material = ae::frame::BodyMaterial::new(0.5, Mat2::from_cols(-Vec2::X,Vec2::Y)).unwrap();
    let body = app.world().get::<crate::PortalBodyView>(visual).unwrap().body;
    {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
        kin.canonical_size = Vec2::new(32.0,48.0); kin.material = material;
    }
    {
        let mut view = app.world_mut().get_mut::<crate::PortalBodyView>(visual).unwrap();
        view.canonical_size = Vec2::new(32.0,48.0); view.material = material; view.size = Vec2::new(16.0,24.0);
    }
    for _ in 0..3 { app.update(); }
    let mut area = 0.0;
    let mut flips = Vec::new();
    let world = app.world_mut();
    let pieces: Vec<_> = world.query_filtered::<(&Transform, &PreparedPlanarMesh<PortalClipMaterial>, &Visibility), With<PortalBodyPiece>>()
        .iter(world).filter(|(_, _, shown)| **shown != Visibility::Hidden)
        .map(|(pose, draw, _)| (*pose, draw.mesh.clone(), draw.material.clone())).collect();
    for (pose,mesh,handle) in pieces {
        let mesh = world.resource::<Assets<Mesh>>().get(&mesh).unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x3(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() else { panic!("positions"); };
        for triangle in mesh.indices().unwrap().iter().collect::<Vec<_>>().chunks_exact(3) {
            let p: Vec<_> = triangle.iter().map(|index| pose.transform_point(Vec3::from_array(points[*index])).truncate()).collect();
            area += (p[1]-p[0]).perp_dot(p[2]-p[0]).abs()*0.5;
        }
        flips.push(world.resource::<Assets<PortalClipMaterial>>().get(&handle).unwrap().control.x > 0.5);
    }
    assert!((area - 32.0*48.0*0.25).abs() < 0.01, "{area}");
    assert!(flips.contains(&true) && flips.contains(&false), "root reflection and reflected transit must both apply: {flips:?}");
}

#[test]
fn an_owned_reach_keeps_its_holders_cut_root_and_piece_budget_without_2d_art() {
    use ambition_platformer2d_shared_tangle::lifecycle::PresentationOf;
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 800.0);
    app.update();
    let budget = PieceBudget { max_hops: 0, ..PieceBudget::COMPOSED };
    let owner = app.world_mut().spawn((MaterialBudget(budget), ae::BodyKinematics {
        pos: Vec2::new(480.0, 300.0), ..Default::default()
    })).id();
    let visual = app.world_mut().spawn((
        Aabb::from_min_max(Vec3::new(-29.0, -3.5, 0.0), Vec3::new(29.0, 3.5, 0.0)),
        PlanarMeshSource,
        Visibility::Visible,
        Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(Vec2::new(508.0, 300.0), 20.0)),
        ReachesFrom(Vec2::new(480.0, 300.0)), PresentationOf(owner),
    )).id();
    app.update();
    // The holder's refusal constrains its reach: drawn only in front of the
    // mouth that refused it, and nothing of it past the source face.
    let refused = outcome(&mut app, visual);
    assert!(refused.active_capture && !refused.on_world, "a refused reach is still cut: {refused:?}");
    assert_eq!(refused.pieces.len(), 1, "only the near piece");
    let piece = &refused.pieces[0];
    let transform = Transform { translation: piece.at, rotation: piece.rotation, scale: piece.scale };
    assert!(
        piece.positions.iter().all(|p| transform.transform_point(Vec3::from_array(*p)).x <= 0.001),
        "a refused reach draws nothing behind the source face"
    );
    app.world_mut().entity_mut(owner).insert(MaterialBudget(PieceBudget::SINGLE_HOP));
    app.update();
    let cut = outcome(&mut app, visual);
    assert!(cut.active_capture && !cut.on_world);
    assert_eq!(cut.pieces.len(), 2);
    let mut near = 0;
    let mut far = 0;
    for piece in cut.pieces {
        let transform = Transform { translation: piece.at, rotation: piece.rotation, scale: piece.scale };
        let points: Vec<_> = piece.positions.iter().map(|p| transform.transform_point(Vec3::from_array(*p))).collect();
        if piece.at.z > crate::PORTAL_EXIT_COPY_TOP {
            near += 1;
            assert!(points.iter().all(|p| p.x <= 0.001), "the tip cannot draw behind the source face");
        } else {
            far += 1;
            assert!(points.iter().all(|p| p.x >= 300.0 - 0.001), "the tip comes out of the exit face");
        }
    }
    assert_eq!((near,far), (1,1));
}

/// A body straddling a moving opening is cut where the opening is drawn at
/// the time the body is drawn (V3). The pair rides a host 8 px a tick along
/// the entry's normal; the body is drawn half a tick ahead of its newest pose
/// (`PortalPresentedTime(1.5)`, as the default extrapolation draws it), 4 px
/// on. Body and opening are drawn at one sample, so the cut picture is the
/// tick-end picture moved 4 px: both halves, and where they meet.
///
/// The control is the opening left at the tick's end under the body drawn 4
/// px on: the cut is 4 px further into the body, and the picture is not the
/// tick-end picture moved.
#[test]
fn a_body_straddling_a_moving_opening_is_cut_where_the_opening_is_drawn() {
    let entry = authored_entry();
    let shift = Vec2::new(-8.0, 0.0);
    let drawn = |time: f32, ahead: Vec2| -> Outcome {
        let mut app = test_app();
        for (channel, x, normal) in [(entry, 500.0, Vec2::NEG_X), (entry.partner(), 532.0, Vec2::X)] {
            let mut portal = PlacedPortal::fixed(channel, Vec2::new(x, 300.0), normal, 100.0).unwrap();
            portal.pivot = portal.pos;
            portal.step = ae::frame::ApertureStep::ending_at(portal.frame(), shift, 0.0);
            app.world_mut().spawn(portal);
        }
        app.insert_resource(crate::PortalPresentedTime(time));
        app.update();
        let visual = spawn_body(&mut app, PieceBudget::SINGLE_HOP, 300.0, entry);
        app.world_mut().entity_mut(visual).insert(Aabb {
            center: Vec3::ZERO.into(),
            half_extents: Vec3::new(24.0, 24.0, 0.0).into(),
        });
        app.world_mut().get_mut::<Transform>(visual).unwrap().translation =
            PortalWorldFrame { size: WORLD }.to_render(Vec2::new(498.0, 300.0) + ahead, 20.0);
        app.update();
        app.update();
        outcome(&mut app, visual)
    };
    let at_end = drawn(1.0, Vec2::ZERO);
    assert_eq!(at_end.pieces.len(), 2, "premise: the body is in two pieces: {at_end:?}");
    let moved = |outcome: &Outcome, by: Vec3| -> Vec<(Vec3, Vec<[f32; 3]>)> {
        outcome.pieces.iter().map(|piece| (piece.at + by, piece.positions.clone())).collect()
    };
    let close = |a: &[(Vec3, Vec<[f32; 3]>)], b: &[(Vec3, Vec<[f32; 3]>)]| {
        a.len() == b.len()
            && a.iter().zip(b).all(|((at_a, pa), (at_b, pb))| {
                at_a.abs_diff_eq(*at_b, 1e-3)
                    && pa.len() == pb.len()
                    && pa.iter().zip(pb).all(|(p, q)| Vec3::from(*p).abs_diff_eq(Vec3::from(*q), 1e-3))
            })
    };
    let half_tick = Vec3::new(shift.x * 0.5, 0.0, 0.0);
    let expected = moved(&at_end, half_tick);
    let ahead = drawn(1.5, shift * 0.5);
    assert!(close(&moved(&ahead, Vec3::ZERO), &expected), "the tick-end picture moved: {ahead:?} vs {at_end:?}");
    let stale = drawn(1.0, shift * 0.5);
    assert!(!close(&moved(&stale, Vec3::ZERO), &expected), "control: the opening at the tick's end cuts elsewhere");
}

/// A body standing clear of a mouth, whose own picture is clear of it too.
fn body_clear_of_the_mouth(app: &mut App, budget: PieceBudget) -> Entity {
    let pos = Vec2::new(420.0, 300.0);
    let size = Vec2::splat(48.0);
    let body = app.world_mut().spawn((MaterialBudget(budget), ae::BodyKinematics {
        pos, canonical_size: size, ..Default::default()
    })).id();
    app.world_mut().spawn((
        PortalSceneBody,
        crate::PortalBodyView { body, pos, canonical_size: size, material: Default::default(), size, facing: 1.0 },
        Sprite::from_color(Color::WHITE, size),
        Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(pos, 20.0)),
    )).id()
}

/// A weapon drawn on its own, with the body, reaching from x 440 to 520
/// across the mouth at x 500.
fn weapon_across_the_mouth(app: &mut App, visual: Entity) -> Entity {
    app.world_mut().spawn((
        Sprite::from_color(Color::WHITE, Vec2::new(80.0, 10.0)),
        Transform::from_translation(PortalWorldFrame { size: WORLD }.to_render(Vec2::new(480.0, 300.0), 20.1)),
        Visibility::Visible,
        PortalDrawnWith(visual),
    )).id()
}

/// ⭐ What a body draws on its own can be what reaches a mouth: a weapon
/// through the opening while the body and its own picture stand clear is
/// carried with the body's family, not drawn through the host.
#[test]
fn a_weapon_reaching_through_a_mouth_carries_its_body_family_while_the_body_stands_clear() {
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 800.0);
    app.update();
    let visual = body_clear_of_the_mouth(&mut app, PieceBudget::SINGLE_HOP);
    let weapon = weapon_across_the_mouth(&mut app, visual);
    for _ in 0..3 { app.update(); }
    assert_eq!(app.world().resource::<PortalCarryAtlas>().load.families, 1, "the family is carried");
    let family = outcome(&mut app, visual);
    assert!(family.active_capture && !family.on_world);
    assert_eq!(family, outcome(&mut app, weapon), "the weapon is drawn with its body's cut");
    assert!(!family.pieces.is_empty());

    // Without the weapon, nothing of the body reaches the mouth.
    app.world_mut().despawn(weapon);
    for _ in 0..3 { app.update(); }
    assert_eq!(app.world().resource::<PortalCarryAtlas>().load.families, 0);
}

/// A family whose picture the pairs refuse to cut (here: more pieces than
/// its budget) is still carried by the mouth the refusal names, so it is
/// clipped to that mouth's front instead of drawn through the host.
#[test]
fn a_refused_picture_cut_is_carried_by_its_mouth_and_clipped() {
    let mut app = test_app();
    add_pair(&mut app, authored_entry(), 500.0, 800.0);
    app.update();
    let one_piece = PieceBudget { max_pieces: 1, ..PieceBudget::SINGLE_HOP };
    let visual = body_clear_of_the_mouth(&mut app, one_piece);
    let weapon = weapon_across_the_mouth(&mut app, visual);
    for _ in 0..3 { app.update(); }
    assert_eq!(app.world().resource::<PortalCarryAtlas>().load.families, 1, "a refused cut is carried");
    let family = outcome(&mut app, visual);
    assert!(family.active_capture && !family.on_world, "not drawn through the host");
    assert_eq!(family, outcome(&mut app, weapon));
    // Clipped in front of the mouth: nothing of it is drawn past x 500.
    let frame = PortalWorldFrame { size: WORLD };
    for piece in &family.pieces {
        let pose = Transform { translation: piece.at, scale: piece.scale, rotation: piece.rotation };
        for point in &piece.positions {
            let world = ae::config::bevy_size_to_world(frame.size, pose.transform_point(Vec3::from_array(*point)).truncate());
            assert!(world.x <= 500.0 + 0.01, "a piece is drawn past the mouth: {world}");
        }
    }
}

/// The broad phase rejects only boxes that cannot be cut: every box the
/// partition carries, from its centre or reaching, passes it.
#[test]
fn the_picture_broad_phase_rejects_only_what_no_mouth_cuts() {
    let channel = authored_entry();
    let portals = [
        PlacedPortal::fixed(channel, Vec2::new(500.0, 300.0), Vec2::NEG_X, 100.0).unwrap(),
        PlacedPortal::fixed(channel.partner(), Vec2::new(800.0, 300.0), Vec2::new(0.6, -0.8), 60.0).unwrap(),
    ];
    let links = ambition_portal2d::linked_pair_links(&portals);
    let mut cut = 0;
    for ix in 0..60 {
        for iy in 0..40 {
            let center = Vec2::new(ix as f32 * 16.0, iy as f32 * 16.0);
            for half in [Vec2::new(4.0, 30.0), Vec2::new(40.0, 6.0), Vec2::splat(20.0)] {
                let (min, max) = (center - half, center + half);
                let corners = vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
                let volume = ae::CombatVolume::convex(corners);
                let picture = ae::frame::thread::MaterialPrimitive::world(&volume);
                // From its centre, and reaching from a root off to one side.
                for (reaching, root) in [(false, center), (true, center - half * 0.9)] {
                    let full = if reaching {
                        partition_reaching(picture, root, &links, None, PieceBudget::COMPOSED)
                    } else {
                        partition(picture, root, &links, None, PieceBudget::COMPOSED)
                    };
                    let carried = full.map_or(true, |pieces| pieces.iter().any(|piece| piece.is_carried()));
                    if carried {
                        cut += 1;
                        assert!(could_be_cut(min, max, &links, reaching),
                            "the broad phase rejected a box the partition cuts: {min}..{max}, reaching {reaching}");
                    }
                }
            }
        }
    }
    assert!(cut > 0, "the sweep reached the mouths");
}

/// The broad phase's cost against the partition it saves (measured, not
/// asserted): `cargo test --release -p ambition_portal2d_presentation
/// picture_broad_phase_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn picture_broad_phase_cost() {
    let channel = authored_entry();
    let portals = [
        PlacedPortal::fixed(channel, Vec2::new(500.0, 300.0), Vec2::NEG_X, 100.0).unwrap(),
        PlacedPortal::fixed(channel.partner(), Vec2::new(800.0, 300.0), Vec2::X, 100.0).unwrap(),
    ];
    let links = ambition_portal2d::linked_pair_links(&portals);
    let boxes: Vec<(Vec2, Vec2)> = (0..10_000).map(|i| {
        let center = Vec2::new((i * 37 % 1000) as f32, (i * 53 % 600) as f32);
        (center - Vec2::splat(24.0), center + Vec2::splat(24.0))
    }).collect();
    let time = |f: &dyn Fn(Vec2, Vec2) -> bool| {
        let start = std::time::Instant::now();
        let hits = boxes.iter().filter(|(min, max)| f(*min, *max)).count();
        (start.elapsed(), hits)
    };
    let partitioned = |min: Vec2, max: Vec2| {
        let corners = vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
        let volume = ae::CombatVolume::convex(corners);
        partition(ae::frame::thread::MaterialPrimitive::world(&volume), (min + max) * 0.5, &links, None, PieceBudget::COMPOSED)
            .map_or(true, |pieces| pieces.iter().any(|piece| piece.is_carried()))
    };
    let (broad, near) = time(&|min, max| could_be_cut(min, max, &links, false));
    let (full, carried) = time(&partitioned);
    let (both, admitted) = time(&|min, max| picture_link(min, max, (min + max) * 0.5, &links, false, PieceBudget::COMPOSED).is_some());
    println!("10000 boxes: broad phase {broad:?} ({near} near a mouth); partition alone {full:?} ({carried} carried); \
              broad phase then partition {both:?} ({admitted} admitted)");
    assert_eq!(carried, admitted);
}
