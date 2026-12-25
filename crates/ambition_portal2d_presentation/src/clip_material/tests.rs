use super::*;

fn frame_1000x600() -> PortalWorldFrame {
    PortalWorldFrame {
        size: Vec2::new(1000.0, 600.0),
    }
}

/// Engine y-down → render y-up: the plane point goes through the canonical
/// adapter and the normal's y flips.
#[test]
fn clip_plane_render_flips_y() {
    let frame = frame_1000x600();
    // A floor plane at engine (500, 300) with up (engine -y) normal.
    let plane = clip_plane_render(&frame, Vec2::new(500.0, 300.0), Vec2::new(0.0, -1.0));
    assert_eq!(Vec2::new(plane.x, plane.y), Vec2::new(0.0, 0.0));
    // Engine "up" (-y) is render "+y".
    assert_eq!(Vec2::new(plane.z, plane.w), Vec2::new(0.0, 1.0));
    // A point above the floor (engine y < 300 → render y > 0) is in front.
    let p = frame.to_render(Vec2::new(500.0, 280.0), 0.0);
    let d = (Vec2::new(p.x, p.y) - Vec2::new(plane.x, plane.y)).dot(Vec2::new(plane.z, plane.w));
    assert!(d > 0.0, "above-floor point must be front-of-plane, got {d}");
}

/// The anchor offset moves the quad center the same way a sprite anchor
/// moves pixels: a bottom-center anchor (0, -0.5) shifts the quad UP by
/// half its height (the sprite hangs its pixels above the pivot).
#[test]
fn piece_transform_applies_anchor_and_size() {
    let base = Transform::from_translation(Vec3::new(10.0, 20.0, 5.0));
    let t = clip_piece_transform(&base, Vec2::new(0.0, -0.5), Vec2::new(32.0, 48.0));
    assert_eq!(t.translation, Vec3::new(10.0, 20.0 + 24.0, 5.0));
    assert_eq!(t.scale, Vec3::new(32.0, 48.0, 1.0));
}

/// Rotation rotates the anchor offset with the quad (a rolled sprite's
/// anchor stays glued to the same sprite corner).
#[test]
fn piece_transform_rotates_anchor_offset() {
    let base = Transform::from_translation(Vec3::ZERO)
        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    let t = clip_piece_transform(&base, Vec2::new(0.0, -0.5), Vec2::new(10.0, 10.0));
    // Offset (0, +5) rotated 90° CCW → (-5, 0).
    assert!((t.translation.x - -5.0).abs() < 1e-4, "{:?}", t.translation);
    assert!(t.translation.y.abs() < 1e-4, "{:?}", t.translation);
}

/// Trimmed frames prefer `custom_size`; untrimmed atlas frames fall back
/// to native pixel size; a plain image spans the whole texture.
#[test]
fn frame_basis_resolves_atlas_and_plain() {
    let mut images = Assets::<Image>::default();
    let mut layouts = Assets::<TextureAtlasLayout>::default();
    let mut image = Image::default(); // 1x1 white
    image.texture_descriptor.size.width = 64;
    image.texture_descriptor.size.height = 32;
    let image_handle = images.add(image);
    let mut layout = TextureAtlasLayout::new_empty(bevy::math::UVec2::new(64, 32));
    layout.add_texture(bevy::math::URect {
        min: bevy::math::UVec2::new(16, 0),
        max: bevy::math::UVec2::new(48, 32),
    });
    let layout_handle = layouts.add(layout);

    let mut sprite = Sprite::from_atlas_image(
        image_handle.clone(),
        bevy::image::TextureAtlas {
            layout: layout_handle,
            index: 0,
        },
    );
    let basis = sprite_frame_basis(&sprite, &layouts, &images).expect("atlas basis");
    assert_eq!(basis.uv_rect, Vec4::new(0.25, 0.0, 0.75, 1.0));
    assert_eq!(basis.size, Vec2::new(32.0, 32.0));

    sprite.custom_size = Some(Vec2::new(100.0, 50.0));
    let basis = sprite_frame_basis(&sprite, &layouts, &images).expect("atlas basis");
    assert_eq!(basis.size, Vec2::new(100.0, 50.0));

    let plain = Sprite::from_image(image_handle);
    let basis = sprite_frame_basis(&plain, &layouts, &images).expect("plain basis");
    assert_eq!(basis.uv_rect, Vec4::new(0.0, 0.0, 1.0, 1.0));
    assert_eq!(basis.size, Vec2::new(64.0, 32.0));
}

/// AN ATLASED SPRITE RESOLVES WITH NO IMAGE IN THE MAIN WORLD AT ALL.
///
/// this is the claim that matters, not a micro-optimisation. Dropping `MAIN_WORLD` frees
/// essentially all of it, and this function was the only main-world reader of a loaded sprite sheet
/// standing in the way. It wanted two integers.
///
///  the sizes deliberately DISAGREE, because the pre-existing test used a
/// 64x32 image and a 64x32 layout and therefore could not tell which one the UV
/// normalisation read. Here the layout is authoritative and the image would give
/// a different, wrong answer — and then the image is not present at all, which
/// no amount of agreement could have proven.
#[test]
fn an_atlased_frame_needs_no_main_world_image() {
    let images = Assets::<Image>::default();
    let mut layouts = Assets::<TextureAtlasLayout>::default();
    let mut layout = TextureAtlasLayout::new_empty(bevy::math::UVec2::new(64, 32));
    layout.add_texture(bevy::math::URect {
        min: bevy::math::UVec2::new(16, 0),
        max: bevy::math::UVec2::new(48, 32),
    });
    let layout_handle = layouts.add(layout);

    // `Handle::default()` names an image that is NOT in `Assets<Image>` — exactly
    // the state a `RENDER_WORLD`-only sheet leaves the main world in.
    let sprite = Sprite::from_atlas_image(
        Handle::default(),
        bevy::image::TextureAtlas {
            layout: layout_handle,
            index: 0,
        },
    );
    let basis = sprite_frame_basis(&sprite, &layouts, &images)
        .expect("an atlas frame is fully described by its layout");
    assert_eq!(basis.uv_rect, Vec4::new(0.25, 0.0, 0.75, 1.0));
    assert_eq!(basis.size, Vec2::new(32.0, 32.0));
}

/// An unloaded texture yields no basis (callers fall back to the sprite
/// copy instead of drawing a broken quad).
#[test]
fn frame_basis_none_when_texture_missing() {
    let images = Assets::<Image>::default();
    let layouts = Assets::<TextureAtlasLayout>::default();
    let sprite = Sprite::from_image(Handle::default());
    assert!(sprite_frame_basis(&sprite, &layouts, &images).is_none());
}

/// Validate the shader with the shared fragment inputs for each backend.
#[test]
fn portal_clip_wgsl_parses_and_validates() {
    let fragment_inputs = include_str!("../../../ambition_sprite_fx/src/shaders/mesh_fragment.wgsl")
        .replace("#define_import_path ambition_sprite_fx::mesh_fragment", "")
        .replace("#import bevy_render::view::View",
            "struct View { world_from_view: mat4x4<f32>, clip_from_view: mat4x4<f32>, world_position: vec3<f32> }")
        .replace("#import bevy_render::globals::Globals", "struct Globals { time: f32 }");
    let linear_to_srgb = "fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> { return pow(color, vec3<f32>(1.0 / 2.2)); }";
    for (card_mesh, srgb_output) in [(false, false), (false, true), (true, false), (true, true)] {
        let definitions = [
            ("AMBITION_CARD_MESH", card_mesh),
            ("SRGB_OUTPUT", srgb_output),
            ("VERTEX_UVS_A", true),
            ("VERTEX_COLORS", false),
        ];
        let source = include_str!("../shaders/portal_clip.wgsl")
            .replace("#import ambition_sprite_fx::mesh_fragment::MeshFragment", &fragment_inputs)
            .replace("#import bevy_render::color_operations::linear_to_srgb", linear_to_srgb)
            .replace("#{MATERIAL_BIND_GROUP}", if card_mesh { "3" } else { "2" });
        let source = resolve_ifdefs(&source, &definitions);
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("portal_clip.wgsl parses with {definitions:?}: {error}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|error| panic!("portal_clip.wgsl validates with {definitions:?}: {error}"));
    }
}

/// Apply the shader definitions before parsing the shader.
fn resolve_ifdefs(source: &str, definitions: &[(&str, bool)]) -> String {
    let mut kept = Vec::new();
    let mut keeping = vec![true];
    for line in source.lines() {
        let directive = line.trim();
        if let Some(definition) = directive.strip_prefix("#ifdef ") {
            let (_, enabled) = definitions
                .iter()
                .find(|(name, _)| *name == definition)
                .unwrap_or_else(|| panic!("missing shader definition {definition}"));
            keeping.push(*enabled);
            continue;
        }
        match directive {
            "#else" => {
                let branch = keeping.pop().expect("an #else inside an #ifdef");
                keeping.push(!branch);
            }
            "#endif" => {
                keeping.pop().expect("an #endif closing an #ifdef");
            }
            _ if keeping.iter().all(|keep| *keep) => kept.push(line),
            _ => {}
        }
    }
    assert_eq!(keeping, [true], "every #ifdef closed");
    kept.join("\n")
}

#[test]
fn an_asset_only_host_does_not_warm_a_clip_quad() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
    add_portal_clip_material_plugin(&mut app);
    app.update();
    assert!(!app.world().contains_resource::<Assets<Mesh>>());
}


#[test]
fn the_piece_mesh_obeys_every_plane_and_keeps_source_uvs() {
    let radius = 0.45;
    let planes: Vec<_> = (0..8).map(|index| {
        let outward = Vec2::from_angle(index as f32 * std::f32::consts::TAU / 8.0);
        let point = outward * radius;
        Vec4::new(point.x, point.y, -outward.x, -outward.y)
    }).collect();
    let mesh = clipped_piece(&Transform::IDENTITY, &planes).mesh(RenderAssetUsages::default(), true);
    let (positions, uvs, indices) = mesh_data(&mesh);
    assert_eq!(positions.len(), 8);
    for (position, uv) in positions.iter().zip(uvs) {
        let point = Vec2::new(position[0], position[1]);
        for plane in &planes {
            assert!((point - Vec2::new(plane.x, plane.y)).dot(Vec2::new(plane.z, plane.w)) >= -1.0e-6);
        }
        assert!((Vec2::from_array(*uv) - Vec2::new(point.x + 0.5, 0.5 - point.y)).length() < 1.0e-6);
    }
    let area: f32 = indices.chunks_exact(3).map(|triangle| {
        let p = |i: u32| Vec2::new(positions[i as usize][0], positions[i as usize][1]);
        (p(triangle[1]) - p(triangle[0])).perp_dot(p(triangle[2]) - p(triangle[0])).abs() * 0.5
    }).sum();
    let expected = 8.0 * radius * radius * (std::f32::consts::PI / 8.0).tan();
    assert!((area - expected).abs() < 1.0e-6);
}

#[test]
fn mesh_clipping_uses_the_final_reflected_pose() {
    let transform = Transform::from_xyz(16000.0, -8000.0, 2.0)
        .with_rotation(Quat::from_rotation_z(0.37)).with_scale(Vec3::new(-300.0, 120.0, 1.0));
    let plane = Vec4::new(16000.0, -8000.0, 1.0, 0.0);
    let mesh = clipped_piece(&transform, &[plane]).mesh(RenderAssetUsages::default(), true);
    let (positions, _, indices) = mesh_data(&mesh);
    assert!(!indices.is_empty());
    for position in positions {
        let world = transform.transform_point(Vec3::from_array(*position));
        assert!(world.x >= 16000.0 - 0.002);
    }
    assert!(positions.iter().any(|position| position[0] < -0.4));
    assert!(positions.iter().all(|position| position[0] < 0.2));
}

fn mesh_data(mesh: &Mesh) -> (&[[f32; 3]], &[[f32; 2]], &[u32]) {
    use bevy::mesh::{Indices, VertexAttributeValues::*};
    let Some(Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("Missing positions"); };
    let Some(Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!("Missing UVs"); };
    let Some(Indices::U32(indices)) = mesh.indices() else { panic!("Missing indices"); };
    (positions, uvs, indices)
}
