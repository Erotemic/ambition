//! Measure direct parts and composed bodies for 1 to 100 actors.
//!
//! Each actor is a root built as the game builds one (the sheet, its animator
//! and its render basis). A stand-in for the animator system ticks each
//! animator and changes its pose every two seconds, as the game's animator
//! does. Both part runs use the game's presentation systems. The composed
//! run requests each body as one image. Use `--baked` to include a sheet
//! that publishes every requested clip as baked frames.
//! Use `--clip NAME` to loop one row, and `--actor-width PX` to set the
//! logical frame width in world units and keep its aspect ratio.
//!
//! Two modes:
//!
//! * the default mode has no renderer. It measures the ECS side: the entity
//!   count, the visible sprite count and the update time.
//! * `--render` adds Bevy's renderer, drawing into an offscreen image, with
//!   the sheet and the part pages loaded from the published assets. It also
//!   measures the sprites extracted to the render world, the sprite batches
//!   (the draw calls), and the frame time. `--views 2` draws the same actors
//!   with two cameras side by side, as a split screen does. `--tiny` draws
//!   into a target ten times smaller that shows the same actors, to separate
//!   the rasterizer from the rest of the frame.
//!   `--moving N` animates up to N actors and counts the source and finish work
//!   of the impostor pages. All other actors keep their first frame.
//!   `--recolor N` changes the hue of N actors every ten frames. With no
//!   `--moving` option, all actors keep their first frame.
//!
//! ⚠ The frame time of `--render` includes the rasterizer of this machine. On
//! a software adapter (llvmpipe) that is CPU work that a GPU does not do, so
//! compare the two paths on one machine, not the numbers across machines.
//! Each measured frame of `--render` waits for the GPU to finish the frame, so
//! on a hardware GPU the time includes the GPU work, not only its submission.
//! The first render run prints the adapter (`adapter name=…`), so a report
//! states which rasterizer made it. `scripts/measure/rig_packet8_gpu_bench.py` runs the
//! Packet 8 matrix on a hardware GPU and writes the report.
//!
//! ```sh
//! cargo run -p ambition_render --example rigged_sprite_bench --profile profiling -- --frames 3000
//! cargo run -p ambition_render --example rigged_sprite_bench --profile profiling -- --render --views 2
//! ```

use std::time::Instant;

use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::render::{diagnostic::RenderDiagnosticsPlugin, render_asset::RenderAssets, texture::GpuImage, RenderApp};
use bevy::sprite::Anchor;

use ambition_persistence::settings::TextureResolutionScale;
use ambition_render::asset_census::{ImageStagePlugin, report_image_census};
use ambition_render::rendering::actors::rigged::{
    add_rigged_impostor_material_plugin, bind_rigged_presentations, rigged_presentation_drive,
    RiggedDriveSet, RiggedImpostorAtlas, give_back_the_cell_of_a_removed_presentation,
};
use ambition_render::rendering::actors::{BoundSpriteQuality, draw_held_frame};
use ambition_sprite_sheet::character::rigged::{ComposedBodyDemand, RiggedSpriteAdmission, RiggedSpriteAsset, RiggedSpritePages};
use ambition_sprite_sheet::character::{
    build_character_presentation_with_render_size, try_load_spec_for_character_id, CharacterAnim,
    CharacterAnimator, CharacterColorShift, CharacterSpriteAsset, CharacterSpritePage, NO_BAKED_IMAGE,
};
use ambition_sprite_sheet::game_assets::GameAssets;

/// The poses the stand-in animator steps through, one every `POSE_FRAMES`.
const POSES: [CharacterAnim; 5] = [
    CharacterAnim::Idle,
    CharacterAnim::Run,
    CharacterAnim::Slash,
    CharacterAnim::Jump,
    CharacterAnim::Walk,
];
const POSE_FRAMES: u64 = 120;
const DT: f32 = 1.0 / 60.0;
const RENDER: Vec2 = Vec2::new(103.0, 114.0);
/// The actors stand in a grid of this many columns and `CELLS / COLUMNS` rows,
/// which one view shows whole. Actors past `CELLS` stand on the cells again,
/// so every actor is on screen (and none is culled) at any count.
const COLUMNS: usize = 10;
const CELLS: usize = 100;
const SPACING: Vec2 = Vec2::new(110.0, 120.0);
/// The offscreen target. At `CAMERA_SCALE` one view shows the full grid of
/// 100 actors.
const TARGET: UVec2 = UVec2::new(1280, 720);
const CAMERA_SCALE: f32 = 2.0;
/// `--tiny`: a target this many times smaller, which shows the same grid. The
/// sprites extracted and batched are the same, and almost no pixel is filled,
/// so the difference to the full target is the rasterizer.
const TINY: u32 = 10;
mod selected_library;
use ambition_asset_manager::content_library::LibrarySnapshot;
use ambition_sprite_sheet::SpriteContent;

struct Row {
    actors: usize,
    path: &'static str,
    entities: usize,
    visible_sprites: usize,
    median_us: f64,
    p95_us: f64,
    /// `(extracted sprites, sprite batches)`, with `--render`.
    render: Option<(usize, usize)>,
    page_work: Option<PageWork>,
    ready_ms: f64,
    baked_bytes: u64,
    part_bytes: u64,
    gpu_spans: Vec<(String, f64)>,
}

#[derive(Default, Debug)]
struct PageWork {
    source_passes: u64,
    source_parts: u64,
    source_texels: u64,
    finish_passes: u64,
    finish_texels: u64,
    target_bytes: u64,
}

impl PageWork {
    fn record(&mut self, world: &World) {
        use bevy::camera::visibility::VisibleEntities;
        use std::any::TypeId;

        let atlases = world.resource::<RiggedImpostorAtlas>();
        self.target_bytes = 0;
        for page in atlases.0.iter().flatten() {
            let [source, finish] = page.cameras.as_slice() else { continue };
            for (entity, source_pass) in [(*source, true), (*finish, false)] {
                let Some(camera) = world.get::<Camera>(entity) else { continue };
                let Some(size) = camera.physical_target_size() else { continue };
                let texels = u64::from(size.x) * u64::from(size.y);
                self.target_bytes += 4 * texels;
                if camera.is_active {
                    let viewport = camera.physical_viewport_size().unwrap_or(size);
                    let viewport_texels = u64::from(viewport.x) * u64::from(viewport.y);
                    if source_pass {
                        self.source_passes += 1;
                        self.source_texels += viewport_texels;
                        self.source_parts += world.get::<VisibleEntities>(entity)
                            .map_or(0, |visible| visible.len(TypeId::of::<Sprite>())) as u64;
                    } else {
                        self.finish_passes += 1;
                        self.finish_texels += viewport_texels;
                    }
                }
            }
        }
    }
}

fn main() {
    let (snapshot, content) = selected_library::read();
    let mut target = "pirate_admiral".to_string();
    let mut frames: usize = 3000;
    let mut counts = vec![1usize, 10, 50, 100];
    let mut views: Option<usize> = None;
    let mut tiny = false;
    let mut moving = None;
    let mut recolored = 0;
    let mut include_baked = false;
    let mut warmup = POSE_FRAMES as usize * POSES.len();
    let mut clip = None;
    let mut width = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--target" => target = it.next().expect("--target ID"),
            "--frames" => frames = it.next().expect("--frames N").parse().expect("--frames N"),
            "--render" => views = Some(views.unwrap_or(1)),
            "--baked" => include_baked = true,
            "--clip" => clip = Some(it.next().expect("--clip NAME")),
            "--actor-width" => {
                width = Some(it.next().expect("--actor-width PX").parse::<f32>().expect("--actor-width PX"));
            }
            "--warmup" => warmup = it.next().expect("--warmup N").parse().expect("--warmup N"),
            "--tiny" => tiny = true,
            "--held" => moving = Some(0),
            "--moving" => moving = Some(it.next().expect("--moving N").parse().expect("--moving N")),
            "--recolor" => recolored = it.next().expect("--recolor N").parse().expect("--recolor N"),
            "--views" => views = Some(it.next().expect("--views 1|2").parse().expect("--views 1|2")),
            "--actors" => {
                counts = it
                    .next()
                    .expect("--actors N,N,..")
                    .split(',')
                    .map(|n| n.parse().expect("--actors N,N,.."))
                    .collect()
            }
            other => {
                eprintln!("rigged_sprite_bench: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    assert!(frames > 0, "--frames must be positive");
    if recolored > 0 && moving.is_none() {
        moving = Some(0);
    }
    let flipbook = RiggedSpriteAsset::baked(&content, &target)
        .unwrap_or_else(|| panic!("`{target}` publishes no part flipbook: run scripts/regen/sprites.sh"));
    if let Some(name) = &clip {
        let spec = try_load_spec_for_character_id(&content, &target).expect("a baked sheet");
        assert!(spec.named_clip_seconds(name).is_some(), "`{target}` has no clip `{name}`");
    }
    let render_size = width.map_or(RENDER, |width| {
        assert!(width.is_finite() && width > 0.0, "--actor-width must be positive and finite");
        flipbook.frame_size.as_vec2() * (width / flipbook.frame_size.x as f32)
    });
    println!(
        "[rigged_sprite_bench] target={target} max_draws={} parts={} frames={frames} views={views:?} tiny={tiny} moving={moving:?} recolor={recolored} clip={clip:?} render_size={render_size:?}",
        flipbook.max_draws(),
        flipbook.parts.len()
    );
    let mut paths = vec!["direct"];
    if views.is_some() {
        paths.push("composed");
    }
    if include_baked {
        paths.push("baked");
    }
    for &actors in &counts {
        for &path in &paths {
            let row = run(
                &snapshot, &content, &target, actors, path, frames, views, tiny, moving,
                recolored, warmup, clip.as_deref(), render_size,
            );
            let render = row.render.map_or(String::new(), |(extracted, batches)| {
                format!(" extracted_sprites={extracted} sprite_batches={batches}")
            });
            println!(
                "[rigged_sprite_bench] actors={} path={} entities={} visible_sprites={}{render} update_us median={:.1} p95={:.1}",
                row.actors,
                row.path,
                row.entities,
                row.visible_sprites,
                row.median_us,
                row.p95_us,
            );
            if let Some(work) = &row.page_work {
                println!(
                    "[rigged_sprite_bench] actors={actors} path={path} frames={frames} ready_ms={:.3} baked_bytes={} part_bytes={} {work:?}",
                    row.ready_ms, row.baked_bytes, row.part_bytes
                );
                for (span, ms) in row.gpu_spans {
                    println!("[rigged_sprite_bench] actors={actors} path={path} gpu_span={span} ms={ms:.6}");
                }
            }
        }
    }
}

/// The sheet of `target`: with default handles and no pages when nothing
/// draws, or with its pages loaded from the published assets.
fn sheet(
    content: &SpriteContent,
    target: &str,
    rigged: bool,
    loader: Option<(&AssetServer, &mut Assets<TextureAtlasLayout>)>,
) -> CharacterSpriteAsset {
    let spec = try_load_spec_for_character_id(content, target).expect("a baked sheet: run scripts/regen/sprites.sh");
    let flipbook = rigged.then(|| RiggedSpriteAsset::baked(content, target).expect("a published flipbook"));
    let needed = flipbook.as_ref().map_or_else(|| spec.used_pages(), |parts| spec.pages_for_rows(parts.baked_clip_names()));
    let (texture, layout, pages, part_pages) = match loader {
        None => (
            Handle::default(),
            Handle::default(),
            Vec::new(),
            flipbook.as_ref().map_or(Vec::new(), |flipbook| vec![Handle::default(); flipbook.pages.len()]),
        ),
        Some((server, layouts)) => {
            let pages: Vec<CharacterSpritePage> = (0..spec.page_count().max(1))
                .map(|page| {
                    let texture = if needed.contains(&page) {
                        let file = spec.page_images.get(page as usize).cloned().unwrap_or_else(|| format!("{target}_spritesheet.png"));
                        ambition_sprite_sheet::game_assets::load_sheet_image(Some(content), server, "character-sheet",
                            if file.contains("://") { file } else { format!("sprites/{file}") })
                    } else { NO_BAKED_IMAGE };
                    CharacterSpritePage {
                        texture,
                        layout: layouts.add(spec.build_atlas_for_page(page)),
                    }
                })
                .collect();
            let part_pages = flipbook.as_ref().map_or(Vec::new(), |flipbook| {
                flipbook.pages.iter().map(|page| {
                    let path = if page.contains("://") { page.clone() } else { format!("sprites/{page}") };
                    ambition_sprite_sheet::game_assets::load_sheet_image(Some(content), server, "character-parts", path)
                }).collect()
            });
            (pages[0].texture.clone(), pages[0].layout.clone(), pages, part_pages)
        }
    };
    CharacterSpriteAsset {
        texture,
        layout,
        spec,
        pages,
        requested_tier: TextureResolutionScale::Full,
        resolved_tier: TextureResolutionScale::Full,
        rigged: flipbook.map(|flipbook| RiggedSpritePages {
            flipbook: std::sync::Arc::new(flipbook),
            pages: part_pages,
        }),
    }
}

/// Advance each actor and draw its current page with its frame geometry.
fn animate(
    clip: Res<LoopClip>,
    mut roots: Query<(&mut CharacterAnimator, &mut Sprite, &mut Anchor), Without<HeldFrame>>,
    mut tick: Local<u64>,
) {
    *tick += 1;
    for (index, (mut animator, mut sprite, mut anchor)) in roots.iter_mut().enumerate() {
        if let Some(name) = &clip.0 {
            animator.request_loop([name.as_str()], CharacterAnim::Idle);
        } else {
            // Change each actor's pose on a different tick.
            let phase = (*tick + index as u64 * 7) / POSE_FRAMES;
            animator.request(POSES[phase as usize % POSES.len()]);
        }
        animator.tick(DT);
        draw_held_frame(&mut sprite, &mut animator, &mut anchor, false);
    }
}

#[derive(Resource)]
struct LoopClip(Option<String>);

#[derive(Component)]
struct HeldFrame;

fn request_composed_bodies(actors: Query<Entity, With<CharacterAnimator>>, mut demand: ResMut<ComposedBodyDemand>) {
    for actor in &actors {
        demand.declare(actor);
    }
}

fn recolor(mut actors: Query<&mut CharacterColorShift>, mut tick: Local<u64>) {
    *tick += 1;
    if *tick % 10 == 0 {
        for mut shift in &mut actors {
            shift.hue_degrees = if shift.hue_degrees == 30.0 { 90.0 } else { 30.0 };
        }
    }
}

/// Bevy's renderer with no window, and `views` cameras that draw into one
/// offscreen image, side by side.
fn add_renderer(app: &mut App, views: usize, tiny: bool) {
    let (size, scale) = if tiny {
        (TARGET / TINY, CAMERA_SCALE * TINY as f32)
    } else {
        (TARGET, CAMERA_SCALE)
    };
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: bevy::window::ExitCondition::DontExit,
                ..default()
            })
            // No window and no display: `update` is called by hand.
            // No `WinitPlugin` to disable: this crate builds bevy without winit.
    );
    app.add_plugins(ImageStagePlugin)
        .add_systems(Last, report_image_census);
    app.add_plugins(RenderDiagnosticsPlugin);
    add_rigged_impostor_material_plugin(app);
    // This crate's Bevy features include no pipelined rendering, so the render
    // world runs inside `update` and the frame time includes it.
    app.finish();
    app.cleanup();
    let image = {
        let mut target = Image::new_target_texture(
            size.x,
            size.y,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        );
        target.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
        app.world_mut().resource_mut::<Assets<Image>>().add(target)
    };
    let width = size.x / views as u32;
    for view in 0..views {
        app.world_mut().spawn((
            Camera2d,
            // Blends as the game's world cameras do.
            ambition_render::rendering::WORLD_COMPOSITING,
            Camera {
                order: view as isize,
                viewport: Some(bevy::camera::Viewport {
                    physical_position: UVec2::new(view as u32 * width, 0),
                    physical_size: UVec2::new(width, size.y),
                    ..default()
                }),
                ..default()
            },
            bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget::from(image.clone())),
            Projection::Orthographic(OrthographicProjection {
                scale,
                ..OrthographicProjection::default_2d()
            }),
            Transform::from_xyz(0.0, 0.0, 100.0),
        ));
    }
}

fn run(
    snapshot: &LibrarySnapshot,
    content: &SpriteContent,
    target: &str,
    actors: usize,
    path: &'static str,
    frames: usize,
    views: Option<usize>,
    tiny: bool,
    moving: Option<usize>,
    recolored: usize,
    warmup: usize,
    clip: Option<&str>,
    render_size: Vec2,
) -> Row {
    let rigged = path != "baked";
    let mut app = App::new();
    selected_library::install(&mut app, snapshot, content);
    if let Some(views) = views {
        add_renderer(&mut app, views, tiny);
    }
    app.add_observer(give_back_the_cell_of_a_removed_presentation);
    app.init_resource::<RiggedImpostorAtlas>()
        .insert_resource(RiggedSpriteAdmission { admit: rigged })
        .insert_resource(LoopClip(clip.map(str::to_owned)));
    if path == "composed" {
        app.init_resource::<ComposedBodyDemand>();
        app.add_systems(Update, request_composed_bodies.before(RiggedDriveSet));
    }
    if moving == Some(0) {
        app.add_systems(Update, (bind_rigged_presentations, rigged_presentation_drive()).chain());
    } else {
        app.add_systems(Update, (animate, bind_rigged_presentations, rigged_presentation_drive()).chain());
    }
    if recolored > 0 {
        app.add_systems(Update, recolor.before(RiggedDriveSet));
    }
    let requested_at = Instant::now();
    let asset = if views.is_some() {
        let world = app.world_mut();
        let server = world.resource::<AssetServer>().clone();
        let mut layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();
        sheet(content, target, rigged, Some((&server, &mut layouts)))
    } else {
        // No renderer: the pages are images made present by hand, so the
        // binder (which waits for every page) binds at once.
        let mut asset = sheet(content, target, rigged, None);
        let mut images = Assets::<Image>::default();
        if let Some(pages) = asset.rigged.as_mut() {
            for page in &mut pages.pages {
                *page = images.reserve_handle();
                images.insert(page.id(), Image::default()).unwrap();
            }
        }
        app.insert_resource(images);
        asset
    };
    if views.is_some() {
        wait_for_pages(&mut app, &asset);
    }
    let ready_ms = requested_at.elapsed().as_secs_f64() * 1000.0;
    let (baked_bytes, part_bytes) = if views.is_some() {
        let images = app.sub_app(RenderApp).world().resource::<RenderAssets<GpuImage>>();
        let bytes = |handle: &Handle<Image>| images.get(handle.id()).map_or(0, |image| {
            let size = image.texture.size();
            u64::from(size.width) * u64::from(size.height)
                * u64::from(image.texture.format().block_copy_size(None).expect("sprite texture format"))
        });
        let baked = asset.pages.iter().map(|page| bytes(&page.texture)).sum();
        let parts = asset.rigged.as_ref().map_or(0, |rigged| rigged.pages.iter().map(bytes).sum());
        (baked, parts)
    } else { (0, 0) };
    let mut assets = GameAssets::default();
    assets.characters.declare("bench");
    assets.characters.publish(content, "bench", asset.clone());
    app.insert_resource(assets);
    let feet = Vec2::new(asset.spec.feet_anchor_x, asset.spec.feet_anchor_y);
    let rows = actors.min(CELLS).div_ceil(COLUMNS);
    for index in 0..actors {
        let (sprite, anchor, animator) = build_character_presentation_with_render_size(&asset, render_size, Anchor(feet));
        let cell = index % CELLS;
        let cell = Vec2::new((cell % COLUMNS) as f32, (cell / COLUMNS) as f32);
        let centre = Vec2::new(COLUMNS.min(actors) as f32 - 1.0, rows as f32 - 1.0) * 0.5;
        let at = (cell - centre) * SPACING;
        let mut root = app.world_mut().spawn((
            sprite,
            anchor,
            animator,
            Transform::from_xyz(at.x, at.y, index as f32 * 0.01),
            Visibility::Inherited,
            BoundSpriteQuality::of_tier(TextureResolutionScale::Full),
        ));
        if moving.is_some_and(|count| index >= count) {
            root.insert(HeldFrame);
        }
        if index < recolored {
            root.insert(CharacterColorShift::NONE);
        }
    }
    // Warm up: bind, and let every pose come round once.
    for _ in 0..warmup {
        app.update();
    }
    if views.is_some() {
        print_adapter_once(&app);
    }
    let mut samples: Vec<f64> = Vec::with_capacity(frames);
    let mut page_work = views.is_some().then(PageWork::default);
    for _ in 0..frames {
        let start = Instant::now();
        app.update();
        if views.is_some() {
            wait_for_gpu(&app);
        }
        samples.push(start.elapsed().as_secs_f64() * 1.0e6);
        if let Some(work) = &mut page_work {
            work.record(app.world());
        }
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let render = views.map(|_| {
        let render = app.sub_app(bevy::render::RenderApp).world();
        (
            render.resource::<bevy::sprite_render::ExtractedSprites>().sprites.len(),
            render.resource::<bevy::sprite_render::SpriteBatches>().len(),
        )
    });
    let world = app.world_mut();
    let gpu_spans = world.get_resource::<DiagnosticsStore>().map_or_else(Vec::new, |store| {
        store.iter().filter_map(|diag| {
            let path = diag.path().as_str();
            (path.starts_with("render/") && path.ends_with("/elapsed_gpu"))
                .then(|| diag.average().map(|ms| (path.to_owned(), ms))).flatten()
        }).collect()
    });
    let entities = world.entities().count_spawned() as usize;
    let mut sprites = world.query_filtered::<&Visibility, With<Sprite>>();
    let visible_sprites = sprites
        .iter(world)
        .filter(|visibility| **visibility != Visibility::Hidden)
        .count();
    Row {
        actors,
        path,
        entities,
        visible_sprites,
        median_us: samples[samples.len() / 2],
        p95_us: samples[samples.len() * 95 / 100],
        render,
        page_work,
        ready_ms,
        baked_bytes,
        part_bytes,
        gpu_spans,
    }
}

/// Print the render adapter, once per process.
fn print_adapter_once(app: &App) {
    static PRINTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if PRINTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let info = &app
        .sub_app(bevy::render::RenderApp)
        .world()
        .resource::<bevy::render::renderer::RenderAdapterInfo>()
        .0;
    println!(
        "[rigged_sprite_bench] adapter name={} backend={:?} device_type={:?}",
        info.name, info.backend, info.device_type
    );
}

/// Block until the GPU has finished every submitted frame. Without it, a
/// hardware GPU's work overlaps the next `update` and the frame time measures
/// only the CPU that submits it.
fn wait_for_gpu(app: &App) {
    app.sub_app(bevy::render::RenderApp)
        .world()
        .resource::<bevy::render::renderer::RenderDevice>()
        .poll(bevy::render::render_resource::PollType::wait_indefinitely())
        .expect("the GPU finishes the frame");
}

/// Run frames until every sheet page and part page has loaded. A bench that
/// draws unloaded pages draws nothing and reports a small number.
fn wait_for_pages(app: &mut App, asset: &CharacterSpriteAsset) {
    let handles = asset.presentation_images();
    for _ in 0..600 {
        app.update();
        let images = app.sub_app(RenderApp).world().resource::<RenderAssets<GpuImage>>();
        if handles.iter().all(|handle| images.get(handle.id()).is_some()) {
            wait_for_gpu(app);
            return;
        }
    }
    panic!("the sheet or part pages did not load in 600 frames");
}
