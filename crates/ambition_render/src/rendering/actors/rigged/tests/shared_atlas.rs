use bevy::render::render_resource::{Extent3d, TextureDimension};

use ambition_sprite_sheet::character::{CharacterSpritePage, NO_BAKED_IMAGE};

use super::*;

const SHEET: &str = r#"[(target: "atlas_fixture", image: "fixture.png", label_width: 0,
    frame_width: 234, frame_height: 120, rows: [
        (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100, duration_secs: 0.1),
        (animation: "walk", row_index: 1, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
    ])]"#;

const PARTS: &str = r#"(
    schema_version: 2,
    target: "atlas_fixture",
    pages: ["fixture_parts.png"],
    frame_size: (234, 120),
    feet_pixel: (117.0, 60.0),
    parts: [
        (name: "line", page: 0, rect: (0, 0, 80, 1), pivot: (80.0, 0.5)),
        (name: "square", page: 0, rect: (80, 0, 16, 16), pivot: (8.0, 8.0)),
    ],
    tracks: ["line", "square"],
    clips: {
        "idle": (frame_duration_s: 0.1, frames: [[
            (part: 1, at: (104.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
        ]]),
        "walk": (frame_duration_s: 0.1, tween: Linear, frames: [
            [(part: 0, at: (-61.0, 0.0), rotation: -0.7, scale: (1.0, 1.0), track: 0)],
            [(part: 0, at: (-61.0, 0.0), rotation: 0.7, scale: (1.0, 1.0), track: 0)],
        ]),
    },
)"#;

fn part_page() -> Image {
    let mut rgba = vec![0; 96 * 16 * 4];
    for pixel in rgba[..80 * 4].chunks_exact_mut(4) {
        pixel.copy_from_slice(&[0, 240, 255, 255]);
    }
    for row in rgba.chunks_exact_mut(96 * 4) {
        for pixel in row[80 * 4..].chunks_exact_mut(4) {
            pixel.copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    Image::new(
        Extent3d { width: 96, height: 16, depth_or_array_layers: 1 },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

fn finished_page(app: &mut App, cell: &Impostor) -> Vec<u8> {
    for _ in 0..120 {
        app.update();
        let atlases = app.world().resource::<RiggedImpostorAtlas>();
        let page = atlases.page(cell).unwrap();
        if page.pass_ready.is_ready(page.generation)
            && page.pass_ready.is_finish_ready(page.finish_revision)
        {
            let image = page.image.clone();
            return read_atlas_pixels(app, &image);
        }
    }
    panic!("the atlas source and finish passes did not complete");
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn a_tweened_part_stays_in_its_cell_on_a_shared_page() {
    let content = ambition_sprite_sheet::SpriteContent::default();
    let mut app = atlas_readback_app();
    app.add_plugins(crate::asset_census::ImageStagePlugin)
        .add_systems(Last, crate::asset_census::report_image_census)
        .add_observer(give_back_the_cell_of_a_removed_presentation)
        .init_resource::<Squash>()
        .init_resource::<ComposedBodyDemand>()
        .insert_resource(Composite(true))
        .insert_resource(RiggedSpriteAdmission { admit: true })
        .insert_resource(content.clone())
        .add_systems(Update, (animate, declare, bind_rigged_presentations, rigged_presentation_drive()).chain());
    app.finish();
    app.cleanup();

    let page = app.world_mut().resource_mut::<Assets<Image>>().add(part_page());
    let id = page.id().untyped();
    for _ in 0..30 {
        if app.world().resource::<ambition_asset_manager::image_stages::AppGpuPreparedImages>().is_prepared(id) {
            break;
        }
        app.update();
    }
    assert!(app.world().resource::<ambition_asset_manager::image_stages::AppGpuPreparedImages>().is_prepared(id));
    let spec = ambition_sprite_sheet::character::sheets::spec_from_manifest_text("atlas_fixture", SHEET).unwrap();
    let flipbook = Arc::new(RiggedSpriteAsset::from_published_ron(PARTS).unwrap());
    let sheet = CharacterSpriteAsset {
        spec,
        texture: NO_BAKED_IMAGE,
        layout: Handle::default(),
        pages: vec![CharacterSpritePage { texture: NO_BAKED_IMAGE, layout: Handle::default() }],
        rigged: Some(RiggedSpritePages { flipbook: flipbook.clone(), pages: vec![page] }),
        resolved_tier: TextureResolutionScale::Full,
        requested_tier: TextureResolutionScale::Full,
    };
    let mut assets = GameAssets::default();
    assets.characters.declare("atlas_fixture");
    assets.characters.publish(&content, "atlas_fixture", sheet.clone());
    app.insert_resource(assets);
    let spawn = |app: &mut App| {
        let (sprite, anchor, animator) =
            build_character_presentation_with_render_size(&sheet, flipbook.frame_size.as_vec2(), Anchor::CENTER);
        app.world_mut().spawn((sprite, anchor, animator, Transform::default(), Visibility::Inherited)).id()
    };
    let cell_of = |app: &App, root| {
        app.world().get::<RiggedPresentation>(owner(app, root)).unwrap().impostor.unwrap()
    };

    // The first body fills the one-cell page. The next two share a page.
    let first = spawn(&mut app);
    app.update();
    let left = spawn(&mut app);
    app.update();
    let left_cell = cell_of(&app, left);
    assert_ne!(cell_of(&app, first).page, left_cell.page);
    assert!(app.world().get::<FrameInSprite>(left).is_none(), "a new page starts with a direct draw");
    let atlas = app.world().resource::<RiggedImpostorAtlas>().page(&left_cell).unwrap();
    assert_eq!((atlas.side, left_cell.cell), (2, 0));
    let cell_width = atlas.cell_size() as usize;
    let image = atlas.image.clone();
    app.world_mut().resource_mut::<Assets<Image>>().get_mut(&image).unwrap()
        .texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let alone = finished_page(&mut app, &left_cell);
    let row_bytes = 2 * cell_width * 4;
    assert_eq!(alone.len(), row_bytes * 2 * cell_width);
    let left_rows = |pixels: &[u8]| {
        pixels.chunks_exact(row_bytes).take(cell_width)
            .flat_map(|row| row[..cell_width * 4].chunks_exact(4))
            .map(|pixel| <[u8; 4]>::try_from(pixel).unwrap()).collect::<Vec<_>>()
    };
    let cyan_near_seam = |pixels: &[u8]| {
        pixels.chunks_exact(row_bytes).take(cell_width).flat_map(|row| {
            row[cell_width * 4..(cell_width + 12) * 4].chunks_exact(4)
        }).filter(|pixel| pixel[1] > 200 && pixel[3] > 200).count()
    };
    let held = left_rows(&alone);
    assert!(held.iter().any(|pixel| pixel[0] > 200 && pixel[3] > 200));

    let right = spawn(&mut app);
    pin_clip(&mut app, right, "walk", 0);
    app.update();
    let right_cell = cell_of(&app, right);
    assert_eq!((right_cell.class, right_cell.page, right_cell.cell), (left_cell.class, left_cell.page, 1));
    let endpoint = finished_page(&mut app, &right_cell);
    assert_eq!(cyan_near_seam(&endpoint), 0, "the endpoint stays away from the seam");
    assert!(left_rows(&endpoint) == held, "allocating the right cell changed the left cell");

    app.world_mut().get_mut::<CharacterAnimator>(right).unwrap().elapsed = 0.05;
    let midpoint = finished_page(&mut app, &right_cell);
    assert!(cyan_near_seam(&midpoint) >= 4, "the turning line must reach the seam");
    assert!(left_rows(&midpoint) == held, "the turning line entered the left cell");
}
