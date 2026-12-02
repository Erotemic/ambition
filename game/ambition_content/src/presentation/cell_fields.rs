//! Cellular automata the rooms show: live cells on a panel, a screen or the
//! sky (`data/cell_fields.ron`, [`ambition_content_schemas::cell_fields`]).
//!
//! The pack says what each field is (a rule, a grid, a seed, a rate) and how
//! its cells look. The rooms say where:
//!
//! - A `Prop` whose kind is `cells.<field>` shows the field in its box. The
//!   renderer spawns the prop's visual and draws nothing on it
//!   ([`PropSheets::present_elsewhere`]); this module gives it the field's
//!   picture.
//! - A backdrop row shows a field behind the rooms it names. The picture
//!   repeats across the view (the field wraps, so it tiles with no seam)
//!   and moves with the camera by its parallax, as a parallax layer does.
//!   Each view that frames the room draws its own backdrop, placed against
//!   its own camera ([`ambition_render::rendering::per_view`]). The copies
//!   show the one picture of the field: a field steps once a frame for all
//!   the views.
//!
//! Each field steps on the presentation clock ([`PresentationTime`]): pause
//! and slow motion stop and slow it. The cells are drawn into one picture per
//! field, again only in a frame with a new generation. Nothing in the
//! simulation reads a cell, and a rewind does not take a field back.
//!
//! Limit: a content reload does not restate the fields: a restart does.

use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use ambition_cells::{Edges, Field, Growth, Rule, Watch};
use ambition_content_schemas::cell_fields::{
    lowered_cell_fields, parse_color, placed_pattern, CellBackdropRow, CellEdges, CellFieldRow, CellGrowth, CellSeed,
    CellShape, CELL_PROP_PREFIX,
};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, SessionScopeSet, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_render::rendering::{FollowEachViewAppExt as _, FollowsEachView, PropVisual, RoomVisual, ViewCopySet, ViewSights};
use ambition_sim_view::PresentedForView;
use ambition_sprite_sheet::prop_sheets::PropSheets;

use crate::pack::SelectedContentPack;

/// At most this many generations in one frame: a long frame does not run a
/// field ahead in a burst.
const MAX_STEPS_PER_FRAME: u32 = 4;
/// The backdrop covers a little more than the view, so a frame where the
/// camera moved before the backdrop shows no edge.
const COVER: f32 = 1.1;

pub fn install(app: &mut App) {
    app.world_mut().get_resource_or_init::<PropSheets>().present_elsewhere(CELL_PROP_PREFIX);
    app.add_systems(
        Update,
        (
            book_cell_fields,
            (show_cell_props, show_cell_backdrops),
            step_cell_fields,
        )
            .chain()
            .in_set(SessionScopeSet::Presentation),
    );
    app.follow_each_view::<CellBackdrop>().configure_sets(Update, ViewCopySet.after(show_cell_backdrops));
    app.add_systems(Update, place_cell_backdrops.after(ViewCopySet));
}

/// The pack's fields, read into what the presenter runs.
#[derive(Resource, Clone, Debug, Default)]
pub struct CellFieldBook {
    fields: BTreeMap<String, FieldRecipe>,
    backdrops: Vec<CellBackdropRow>,
}

/// One field, read.
#[derive(Clone, Debug)]
struct FieldRecipe {
    rule: Rule,
    size: (usize, usize),
    edges: Edges,
    growth: Growth,
    seed: CellSeed,
    rate: f32,
    look: CellLook,
    every: Option<u32>,
    still: Option<u32>,
    warmup: u32,
}

/// How the cells of a field are drawn, read.
#[derive(Clone, Debug)]
struct CellLook {
    colors: Vec<[u8; 4]>,
    dead: [u8; 4],
    born: Option<[u8; 4]>,
    afterglow: Option<([u8; 4], u8)>,
    shape: CellShape,
    gap: f32,
    texels: u32,
}

impl CellFieldBook {
    /// The book of `pack`. A row the schema refused is not in the pack, so
    /// each value here was checked; a value that still does not read is left
    /// out with a warning.
    pub fn of(pack: &ambition_content_pack::PreparedContentPack) -> CellFieldBook {
        let Some(file) = lowered_cell_fields(pack) else {
            return CellFieldBook::default();
        };
        let color = |text: &str| parse_color(text).unwrap_or([255, 0, 255, 255]);
        let mut fields = BTreeMap::new();
        for (name, row) in &file.fields {
            let Some(look) = file.looks.get(&row.look) else {
                warn!("cell field `{name}` names the look `{}`, which is not in the pack", row.look);
                continue;
            };
            let look = CellLook {
                colors: look.colors.iter().map(|text| color(text)).collect(),
                dead: look.dead.as_deref().map_or([0; 4], color),
                born: look.born.as_deref().map(color),
                afterglow: look.afterglow.as_ref().map(|glow| (color(&glow.color), glow.generations.clamp(1, 64) as u8)),
                shape: look.shape,
                gap: look.gap.clamp(0.0, 0.9),
                texels: look.texels.clamp(1, 16),
            };
            match recipe(row, look) {
                Ok(recipe) => {
                    fields.insert(name.clone(), recipe);
                }
                Err(error) => warn!("cell field `{name}`: {error}"),
            }
        }
        CellFieldBook { fields, backdrops: file.backdrops.clone() }
    }
}

fn recipe(row: &CellFieldRow, look: CellLook) -> Result<FieldRecipe, String> {
    let rule = Rule::parse(&row.rule)?;
    Ok(FieldRecipe {
        rule,
        size: (row.size.0.clamp(1, 512) as usize, row.size.1.clamp(1, 512) as usize),
        edges: match row.edges {
            CellEdges::Wrap => Edges::Wrap,
            CellEdges::Dead => Edges::Dead,
        },
        growth: match row.growth {
            CellGrowth::Scroll => Growth::Scroll,
            CellGrowth::Fill => Growth::Fill,
        },
        seed: row.seed.clone(),
        rate: row.rate.clamp(0.01, 60.0),
        look,
        every: row.renew.every,
        still: row.renew.still,
        warmup: row.warmup.min(1000),
    })
}

/// A field that is shown, and its picture.
#[derive(Component)]
pub struct LiveCellField {
    recipe: FieldRecipe,
    field: Field,
    watch: Watch,
    /// How many times the field was seeded.
    seedings: u64,
    /// Steps since the last seeding, the ones that changed nothing with them.
    ticks: u32,
    /// Part of the next generation.
    clock: f32,
    /// The cells of the generation before.
    before: Vec<u8>,
    /// For each dead cell, the generations of afterglow it has left.
    glow: Vec<u8>,
    texels: u32,
    image: Handle<Image>,
    /// The picture is not the field's cells yet.
    stale: bool,
}

impl LiveCellField {
    fn new(recipe: FieldRecipe, texels: u32, images: &mut Assets<Image>) -> LiveCellField {
        let (w, h) = recipe.size;
        let field = Field::new(w, h, recipe.rule, recipe.edges).with_growth(recipe.growth);
        let mut image = Image::new_fill(
            Extent3d { width: w as u32 * texels, height: h as u32 * texels, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[0, 0, 0, 0],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        // A cell stays a crisp square when it is drawn larger; the picture
        // repeats past its edges, so a backdrop tiles from one quad.
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            mag_filter: ImageFilterMode::Nearest,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
        let mut live = LiveCellField {
            recipe,
            field,
            watch: Watch::default(),
            seedings: 0,
            ticks: 0,
            clock: 0.0,
            before: vec![0; w * h],
            glow: vec![0; w * h],
            texels,
            image: images.add(image),
            stale: true,
        };
        live.seed();
        live
    }

    /// Seed the field again from its recipe, and run its warmup.
    fn seed(&mut self) {
        self.field.clear();
        match &self.recipe.seed {
            CellSeed::Soup { density, seed } => self.field.soup(*density, seed.wrapping_add(self.seedings)),
            CellSeed::Patterns(placed) => {
                for placed in placed {
                    if let Ok(pattern) = placed_pattern(placed) {
                        self.field.place(&pattern, placed.at.0 as i64, placed.at.1 as i64);
                    }
                }
            }
            CellSeed::Centre => self.field.seed_centre(),
        }
        self.seedings += 1;
        self.ticks = 0;
        self.watch.reset();
        for _ in 0..self.recipe.warmup {
            self.field.step();
        }
        self.before.copy_from_slice(self.field.cells());
        self.glow.fill(0);
        self.stale = true;
    }

    /// One generation, or a new seeding when the recipe says it is time.
    fn advance(&mut self) {
        let due = self.recipe.every.is_some_and(|every| self.ticks + 1 >= every);
        self.before.copy_from_slice(self.field.cells());
        self.field.step();
        self.ticks += 1;
        let still = self.watch.observe(self.field.fingerprint());
        if due || self.recipe.still.is_some_and(|after| still >= after) {
            self.seed();
            return;
        }
        if let Some((_, length)) = self.recipe.look.afterglow {
            for ((glow, now), was) in self.glow.iter_mut().zip(self.field.cells()).zip(&self.before) {
                *glow = if *now != 0 {
                    0
                } else if *was != 0 {
                    length
                } else {
                    glow.saturating_sub(1)
                };
            }
        }
        self.stale = true;
    }

    /// Draw the cells into the picture.
    fn paint(&self, image: &mut Image) {
        let look = &self.recipe.look;
        let (w, h) = (self.field.width(), self.field.height());
        let t = self.texels as usize;
        let mask = shape_mask(look.shape, look.gap, self.texels);
        let row_len = w * t * 4;
        let Some(data) = image.data.as_mut() else {
            return;
        };
        if data.len() != row_len * h * t {
            return;
        }
        // A one-dimensional field's rows are generations, not places: a
        // cell is not born or dead where it was, so it has no afterglow.
        let flat = !self.recipe.rule.is_one_dimensional();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let state = self.field.cells()[i];
                let ink = if state != 0 {
                    match look.born {
                        Some(born) if flat && self.before[i] == 0 => born,
                        _ => look.colors[(state as usize - 1).min(look.colors.len() - 1)],
                    }
                } else {
                    match look.afterglow {
                        Some((color, length)) if flat && self.glow[i] > 0 => {
                            let fade = self.glow[i] as f32 / (length as f32 + 1.0);
                            [color[0], color[1], color[2], (color[3] as f32 * fade) as u8]
                        }
                        _ => [0; 4],
                    }
                };
                for ty in 0..t {
                    let row = (y * t + ty) * row_len + x * t * 4;
                    for tx in 0..t {
                        let cover = mask[ty * t + tx] as f32 / 255.0 * ink[3] as f32 / 255.0;
                        let px = over(ink, cover, look.dead);
                        data[row + tx * 4..row + tx * 4 + 4].copy_from_slice(&px);
                    }
                }
            }
        }
    }
}

/// `ink` at `cover` (0 to 1) over `ground`, in straight alpha.
fn over(ink: [u8; 4], cover: f32, ground: [u8; 4]) -> [u8; 4] {
    let ground_a = ground[3] as f32 / 255.0;
    let a = cover + ground_a * (1.0 - cover);
    if a <= 0.0 {
        return [0; 4];
    }
    let mix = |c: usize| ((ink[c] as f32 * cover + ground[c] as f32 * ground_a * (1.0 - cover)) / a).round() as u8;
    [mix(0), mix(1), mix(2), (a * 255.0).round() as u8]
}

/// How much of each pixel of a cell its shape covers, 0 to 255, from four
/// samples on a side in each pixel.
fn shape_mask(shape: CellShape, gap: f32, texels: u32) -> Vec<u8> {
    const SAMPLES: usize = 4;
    let t = texels as usize;
    let half = 0.5 * (1.0 - gap);
    let mut mask = vec![0u8; t * t];
    for ty in 0..t {
        for tx in 0..t {
            let mut inside = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    // From the centre of the cell, in parts of the cell.
                    let u = (tx as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / t as f32 - 0.5;
                    let v = (ty as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / t as f32 - 0.5;
                    let hit = match shape {
                        CellShape::Square => u.abs() <= half && v.abs() <= half,
                        CellShape::Round => u * u + v * v <= half * half,
                        CellShape::Diamond => u.abs() + v.abs() <= half,
                    };
                    inside += usize::from(hit);
                }
            }
            mask[ty * t + tx] = (inside * 255 / (SAMPLES * SAMPLES)) as u8;
        }
    }
    mask
}

/// Read the selected pack's fields: when there is a pack and no book, and
/// again when the pack is replaced.
fn book_cell_fields(mut commands: Commands, pack: Option<Res<SelectedContentPack>>, book: Option<Res<CellFieldBook>>) {
    let Some(pack) = pack else {
        return;
    };
    if book.is_none() || pack.is_changed() {
        commands.insert_resource(CellFieldBook::of(pack.get()));
    }
}

/// Give each `cells.<field>` prop its field.
fn show_cell_props(
    mut commands: Commands,
    book: Option<Res<CellFieldBook>>,
    mut images: ResMut<Assets<Image>>,
    props: Query<(Entity, &PropVisual), Without<LiveCellField>>,
    mut missing: Local<Vec<String>>,
) {
    let Some(book) = book else {
        return;
    };
    for (entity, prop) in &props {
        let Some(name) = prop.kind.strip_prefix(CELL_PROP_PREFIX) else {
            continue;
        };
        let Some(recipe) = book.fields.get(name) else {
            if !missing.contains(&prop.kind) {
                warn!("the prop `{}` shows the cell field `{name}`, which `data/cell_fields.ron` does not have", prop.name);
                missing.push(prop.kind.clone());
            }
            continue;
        };
        // About one pixel of the picture to a room unit, and no more pixels
        // to a cell than the look asks for.
        let across = prop.size.x / recipe.size.0 as f32;
        let texels = (across.round() as u32).clamp(1, recipe.look.texels);
        let live = LiveCellField::new(recipe.clone(), texels, &mut images);
        let sprite = Sprite { image: live.image.clone(), custom_size: Some(prop.size), ..default() };
        // `try_insert`: the room can go before this lands.
        commands.entity(entity).try_insert((sprite, live));
    }
}

/// The field behind a room, from backdrop row `row`.
#[derive(Component, Clone, Copy, Debug)]
pub struct CellBackdrop {
    row: usize,
    cell: f32,
    parallax: f32,
    z: f32,
    /// Pixels of the picture to a cell.
    texels: u32,
}

/// Each view draws its own backdrop. A copy does not get the
/// [`LiveCellField`]: it shows the source's picture, and only the source
/// steps the field.
impl FollowsEachView for CellBackdrop {
    type Sources = ();
    fn copies(builder: &mut bevy::ecs::entity::EntityClonerBuilder<'_, bevy::ecs::entity::OptIn>) {
        // Not its `Name`: `entity.name` is registered for rollback, and the
        // coverage contract would then sweep the per-view set.
        builder.allow::<(Sprite, RoomVisual)>();
    }
}

/// Put the backdrop fields behind each live room that a row names.
fn show_cell_backdrops(
    mut commands: Commands,
    book: Option<Res<CellFieldBook>>,
    rooms: Option<LiveRoomSpecs>,
    quality: Option<Res<ambition_render::quality::ResolvedVisualQuality>>,
    active_session: Option<Res<ActiveSessionScope>>,
    shown: Query<(&InRoomInstance, &CellBackdrop)>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(book), Some(rooms)) = (book, rooms) else {
        return;
    };
    if book.backdrops.is_empty() {
        return;
    }
    // A tier that draws no parallax draws no backdrop field: it is a layer
    // of the backdrop.
    if quality.is_some_and(|quality| !quality.budget.parallax.enabled) {
        return;
    }
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        let id = &rooms.rooms().spec(definition).id;
        for (index, backdrop) in book.backdrops.iter().enumerate() {
            if !backdrop.is_behind(id) || shown.iter().any(|(stamp, shown)| stamp.0 == room && shown.row == index) {
                continue;
            }
            let Some(recipe) = book.fields.get(&backdrop.field) else {
                continue;
            };
            let row = backdrop;
            let live = LiveCellField::new(recipe.clone(), recipe.look.texels, &mut images);
            let texels = live.texels;
            let sprite = Sprite {
                image: live.image.clone(),
                color: Color::srgba(1.0, 1.0, 1.0, row.opacity),
                ..default()
            };
            commands.spawn_session_scoped(
                session_scope.in_room(Some(room)),
                (
                    sprite,
                    Transform::from_xyz(0.0, 0.0, row.z),
                    Visibility::Hidden,
                    live,
                    CellBackdrop { row: index, cell: row.cell, parallax: row.parallax, z: row.z, texels },
                    RoomVisual,
                    Name::new(format!("Cell backdrop: {}", backdrop.field)),
                ),
            );
        }
    }
}

/// Step each shown field on the presentation clock, and draw the ones with a
/// new generation.
fn step_cell_fields(
    time: ambition_time::PresentationTime,
    mut fields: Query<&mut LiveCellField>,
    mut images: ResMut<Assets<Image>>,
) {
    let dt = time.scaled_dt();
    for mut live in &mut fields {
        live.clock += dt * live.recipe.rate;
        let steps = (live.clock.floor() as u32).min(MAX_STEPS_PER_FRAME);
        live.clock = (live.clock - steps as f32).clamp(0.0, 1.0);
        for _ in 0..steps {
            live.advance();
        }
        if live.stale {
            if let Some(mut image) = images.get_mut(&live.image) {
                live.paint(&mut image);
            }
            live.stale = false;
        }
    }
}

/// Lay each backdrop over the view it is drawn for, its picture moved by
/// that view's camera times its parallax. A backdrop with no sight is hidden.
fn place_cell_backdrops(
    sights: Res<ViewSights>,
    mut backdrops: Query<(
        &CellBackdrop,
        Option<&PresentedForView>,
        Option<&InRoomInstance>,
        &mut Transform,
        &mut Sprite,
        &mut Visibility,
    )>,
) {
    for (backdrop, key, stamp, mut transform, mut sprite, mut visibility) in &mut backdrops {
        let Some(sight) = sights.sight_for(key, stamp) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let at = sight.center;
        let size = sight.size * COVER;
        transform.translation = at.extend(backdrop.z);
        sprite.custom_size = Some(size);
        // A point `s` from the centre of the view is the point `s + f c` of
        // the layer (camera `c`, parallax `f`); a pixel of the picture is
        // `cell / texels` of the layer. The picture's rows go down.
        let per_texel = backdrop.cell / backdrop.texels as f32;
        let left_top = Vec2::new(-size.x * 0.5, size.y * 0.5) + at * backdrop.parallax;
        let min = Vec2::new(left_top.x, -left_top.y) / per_texel;
        sprite.rect = Some(Rect::from_corners(min, min + size / per_texel));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_covers_its_square_less_its_gap() {
        let square = shape_mask(CellShape::Square, 0.0, 4);
        assert!(square.iter().all(|cover| *cover == 255));
        let round = shape_mask(CellShape::Round, 0.2, 8);
        assert_eq!(round[0], 0, "a corner is outside a round cell");
        assert_eq!(round[4 * 8 + 4], 255, "the middle is inside");
        let diamond = shape_mask(CellShape::Diamond, 0.0, 8);
        assert_eq!((diamond[0], diamond[4 * 8 + 4]), (0, 255), "a diamond leaves its corners");
    }

    #[test]
    fn ink_over_a_clear_ground_keeps_its_colour() {
        assert_eq!(over([200, 100, 50, 255], 1.0, [0; 4]), [200, 100, 50, 255]);
        assert_eq!(over([200, 100, 50, 255], 0.0, [10, 20, 30, 255]), [10, 20, 30, 255]);
        assert_eq!(over([200, 100, 50, 255], 0.5, [0; 4])[..3], [200, 100, 50]);
    }
}
