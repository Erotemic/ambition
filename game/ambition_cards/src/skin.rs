//! The saloon skin: the table's look in Ambition.
//!
//! The sprite renderer draws the art (targets `poker_saloon` and
//! `poker_seated`), and the content library publishes it under
//! `sprites/full/poker/`. Names and numbers use Rye, a Western display face
//! (OFL) that the fonts producer fetches (catalog id `font.poker_display`); the
//! rest uses Ambition's product font. The art loads through the asset server,
//! like the rest of the game's art, so every platform reads it the same way.
//!
//! The art loads when a table is asked for and is released when no table is
//! open or about to open. It is tens of megapixels, and a game that never
//! sits at a table must not decode it at startup (`boot_budget`).
//!
//! A table opens only after its art has settled: each file loaded or failed
//! ([`SaloonArt`]). What failed keeps the plain skin of `bevy_cards`, and a
//! seat whose sheet failed gets a medallion; one warning names the commands
//! that publish the art.

use bevy::asset::UntypedAssetId;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy_cards::skin::{placeholder_skin, CardFaces, ChipArt, Palette};
use bevy_cards::{CardSession, CardSessionSpec, TableSkin, PresenterSpec, PuppetLibrary, PuppetSheet, PuppetSheetDef, StartCardSession};

use ambition_platformer2d::asset_manager::{platformer_assets::Platformer2dAssetCatalog, AssetId, AssetKind};
use ambition_platformer2d::render::ui_fonts::PRODUCT_FAMILY;

use crate::puppets::SHEETS;

/// Where the library publishes the saloon's art.
const ART_DIR: &str = "sprites/full/poker";

/// The sheet of card faces: one card, and the space between two.
pub(crate) const FACE_CELL: UVec2 = UVec2::new(250, 350);
pub(crate) const FACE_GAP: UVec2 = UVec2::splat(4);

/// The chips by denomination, largest first.
const CHIPS: [u32; 6] = [1000, 500, 100, 25, 5, 1];

/// The saloon's art as the asset server loads it, and whether it has settled.
#[derive(Resource)]
pub(crate) struct SaloonArt {
    images: Vec<(String, Option<Handle<Image>>)>,
    rye: Option<Handle<Font>>,
    sheets: Vec<(&'static str, f32, Option<Handle<Image>>, Option<Handle<PuppetSheetDef>>)>,
    room: Room,
    settled: bool,
}

/// What is behind the players at a table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Room {
    #[default]
    Saloon,
    /// The common room of a valley inn.
    Inn,
}

impl Room {
    pub(crate) fn file(self) -> &'static str {
        match self {
            Room::Saloon => "room",
            Room::Inn => "room_inn",
        }
    }
}

/// A table waiting for its art, and the room that it is in.
#[derive(Resource, Default)]
pub(crate) struct PendingTable(pub(crate) Option<CardSessionSpec>, pub(crate) Room);

fn image_files(room: Room) -> Vec<String> {
    let mut files: Vec<String> = ["cards", "card_back", "table", "rail_front", room.file(), "dealer_button"].map(String::from).into();
    files.extend(CHIPS.map(|value| format!("chip_{value}")));
    files
}

fn art_path(catalog: Option<&Platformer2dAssetCatalog>, file: &str, kind: AssetKind) -> Option<String> {
    catalog.and_then(|catalog| catalog.try_library_path_for_load(&format!("{ART_DIR}/{file}"), kind))
}

/// A picture of the saloon's art, by its name.
pub(crate) fn load_image(server: &AssetServer, catalog: Option<&Platformer2dAssetCatalog>, name: &str) -> Option<Handle<Image>> {
    art_path(catalog, &format!("{name}.png"), AssetKind::Image).map(|path| server.load(path))
}

/// The Western display face, for names and headings.
pub(crate) fn display_font(server: &AssetServer, catalog: Option<&Platformer2dAssetCatalog>) -> Option<Handle<Font>> {
    catalog?.try_path_for_load(&AssetId::new("font.poker_display")).map(|path| server.load(path))
}

/// Load the saloon art for a waiting table, once. The display font requires
/// a registered font asset type.
pub(crate) fn load_saloon_art(
    mut commands: Commands,
    pending: Res<PendingTable>,
    loading: Option<Res<SaloonArt>>,
    server: Option<Res<AssetServer>>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
    fonts: Option<Res<Assets<Font>>>,
) {
    let Some(spec) = &pending.0 else { return };
    // Only the characters who sit at this table: a sheet is about 20 MB when
    // it is decoded. A later table can seat another.
    let sits = |id: &str| spec.seats.iter().any(|seat| matches!(&seat.presenter, PresenterSpec::Host(host) if host == id));
    let wanted: Vec<_> = SHEETS.iter().filter(|(id, _)| sits(id)).collect();
    let room = pending.1;
    if loading.is_some_and(|art| art.room == room && wanted.iter().all(|(id, _)| art.sheets.iter().any(|(sheet, ..)| sheet == id))) {
        return;
    }
    let Some(server) = server else { return };
    if catalog.is_none() {
        warn!("poker: no asset catalog; the table uses the plain skin");
    }
    let path = |file: &str, kind: AssetKind| art_path(catalog.as_deref(), file, kind);
    let images = image_files(room).into_iter().map(|name| {
        let handle = load_image(&server, catalog.as_deref(), &name);
        (name, handle)
    });
    let sheets = wanted.into_iter().map(|&(id, scale)| {
        let image = path(&format!("{id}.png"), AssetKind::Image).map(|p| server.load(p));
        let def = path(&format!("{id}.puppet.ron"), AssetKind::RonData).map(|p| server.load(p));
        (id, scale, image, def)
    });
    let rye = fonts.as_ref().and_then(|_| display_font(&server, catalog.as_deref()));
    commands.insert_resource(SaloonArt { images: images.collect(), rye, sheets: sheets.collect(), room, settled: false });
}

/// Release the saloon art when no table is open, waiting or starting, so that
/// its images unload. The skin and the puppets hold handles to them, so they
/// go too (`bevy_cards` reads both as optional), and the next table loads the
/// art again.
///
/// A table that starts this frame has no session yet and nothing waiting, so
/// the start message holds the art until the session exists.
pub(crate) fn release_saloon_art(
    mut commands: Commands,
    art: Option<Res<SaloonArt>>,
    pending: Res<PendingTable>,
    session: Option<Res<CardSession>>,
    starts: MessageReader<StartCardSession>,
) {
    if art.is_none() || pending.0.is_some() || session.is_some() || !starts.is_empty() {
        return;
    }
    commands.remove_resource::<SaloonArt>();
    commands.remove_resource::<TableSkin>();
    commands.remove_resource::<PuppetLibrary>();
}

/// Once every file has loaded or failed, build the skin and the puppets
/// from what loaded.
pub(crate) fn settle_saloon_art(
    mut commands: Commands,
    art: Option<ResMut<SaloonArt>>,
    server: Option<Res<AssetServer>>,
    mut images: Option<ResMut<Assets<Image>>>,
    defs: Option<Res<Assets<PuppetSheetDef>>>,
) {
    let (Some(mut art), Some(server), Some(images), Some(defs)) = (art, server, images.as_mut(), defs) else { return };
    if art.settled {
        return;
    }
    let loaded = |id: UntypedAssetId| server.is_loaded(id);
    let settled = |id: UntypedAssetId| server.is_loaded(id) || server.load_state(id).is_failed();
    let pending = art.images.iter().filter_map(|(_, h)| h.as_ref().map(|h| h.id().untyped()))
        .chain(art.rye.iter().map(|h| h.id().untyped()))
        .chain(art.sheets.iter().flat_map(|(_, _, i, d)| [i.as_ref().map(|h| h.id().untyped()), d.as_ref().map(|h| h.id().untyped())]).flatten())
        .any(|id| !settled(id));
    if pending {
        return;
    }
    art.settled = true;

    // What did not load, for one warning at the end.
    let missing = std::cell::RefCell::new(Vec::<String>::new());
    let take = |name: &str, handle: &Option<Handle<Image>>| match handle {
        Some(h) if loaded(h.id().untyped()) => Some(h.clone()),
        _ => {
            missing.borrow_mut().push(format!("{name}.png"));
            None
        }
    };
    let image = |name: &str| art.images.iter().find(|(n, _)| n == name).and_then(|(_, h)| h.clone());

    // The plain skin supplies the glow and the panel, which are shapes, and
    // stands in for any art that did not load.
    let mut skin = placeholder_skin(images);
    skin.font = FontSource::Family(PRODUCT_FAMILY.into());
    match &art.rye {
        Some(rye) if loaded(rye.id().untyped()) => skin.display_font = FontSource::Handle(rye.clone()),
        _ => {
            missing.borrow_mut().push("Rye (font.poker_display)".into());
            skin.display_font = FontSource::Family(PRODUCT_FAMILY.into());
        }
    }
    if let Some(cards) = take("cards", &image("cards")) {
        skin.faces = CardFaces::Atlas { image: cards, cell: FACE_CELL, gap: FACE_GAP };
    }
    if let Some(back) = take("card_back", &image("card_back")) {
        skin.back = back;
    }
    let chips: Vec<_> = CHIPS.iter().filter_map(|value| take(&format!("chip_{value}"), &image(&format!("chip_{value}"))).map(|h| (*value, h))).collect();
    if chips.len() == CHIPS.len() {
        skin.chips = ChipArt {
            image: skin.chips.image.clone(),
            coloured: chips.iter().map(|(_, h)| h.clone()).collect(),
            denominations: chips.iter().map(|(value, _)| (*value, Color::WHITE)).collect(),
            size: Vec2::new(48.0, 38.0),
            rise: 5.0,
        };
    }
    if let Some(table) = take("table", &image("table")) {
        skin.table = table;
        skin.table_size = Vec2::new(2000.0, 760.0);
        skin.rail_front = take("rail_front", &image("rail_front"));
    }
    if let Some(room) = take(art.room.file(), &image(art.room.file())) {
        skin.backdrop = Some(room);
        skin.backdrop_size = Vec2::new(2400.0, 1400.0);
    }
    skin.backdrop_color = Color::srgb(0.1, 0.05, 0.03);
    if let Some(button) = take("dealer_button", &image("dealer_button")) {
        skin.dealer_button = button;
        skin.dealer_button_size = Vec2::new(70.0, 55.0);
        skin.dealer_button_label = None;
    }
    skin.palette = Palette { felt_text: Color::srgba(0.97, 0.93, 0.8, 0.95), ..Palette::default() };
    commands.insert_resource(skin);

    let mut library = PuppetLibrary::default();
    for (id, scale, image, def) in &art.sheets {
        let image = take(id, image);
        let def = def.as_ref().filter(|d| loaded(d.id().untyped())).and_then(|d| defs.get(d));
        if def.is_none() {
            missing.borrow_mut().push(format!("{id}.puppet.ron"));
        }
        if let Some((image, def)) = image.zip(def) {
            library.0.insert((*id).to_owned(), PuppetSheet::new(image, def.clone(), *scale));
        }
    }
    commands.insert_resource(library);

    let missing = missing.into_inner();
    if !missing.is_empty() {
        warn!(
            "poker: the table uses stand-ins for {} file(s) of saloon art ({}). Publish it with \
             `python3 scripts/regen/grab_font_assets.py && ./scripts/regen/sprites.sh --target poker_saloon --target poker_seated`.",
            missing.len(),
            missing.join(", ")
        );
    }
}

/// Open a waiting table once the art has settled (at once in a headless app).
pub(crate) fn open_pending_table(
    mut pending: ResMut<PendingTable>,
    art: Option<Res<SaloonArt>>,
    mut start: MessageWriter<StartCardSession>,
    #[cfg(feature = "card_view")] renderer: Option<Res<ambition_platformer2d::render::rendering::card_view::CardViewSettings>>,
) {
    if art.is_some_and(|art| !art.settled) {
        return;
    }
    if let Some(mut spec) = pending.0.take() {
        // The game's activity camera band: over the world, under the menus.
        use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_RENDER_LAYER, ACTIVITY_VIEWS};
        if spec.viewers.len() > ACTIVITY_VIEWS {
            warn!("poker: {} views of one table; the game draws {ACTIVITY_VIEWS}", spec.viewers.len());
            spec.viewers.truncate(ACTIVITY_VIEWS);
        }
        for (i, view) in spec.viewers.iter_mut().enumerate() {
            view.layer = ACTIVITY_RENDER_LAYER + i;
            // Each view's cameras at orders of their own.
            view.camera_order = ACTIVITY_CAMERA_ORDER + 2 * i as isize;
            #[cfg(feature = "card_view")]
            {
                view.presentation = presentation(renderer.as_deref());
            }
        }
        // The pause menu has the way out (`crate::pause`).
        spec.way_out = bevy_cards::WayOut::HostMenu;
        start.write(StartCardSession(spec));
    }
}

/// The table is drawn as the game is: in depth under the 2.5D renderer, with
/// its lens; flat under the 2D one. `AMBITION_CARDS_RENDERER` (`plane`,
/// `orthographic` or `perspective`) overrides it, to compare the two.
#[cfg(feature = "card_view")]
fn presentation(settings: Option<&ambition_platformer2d::render::rendering::card_view::CardViewSettings>) -> bevy_cards::TablePresentation {
    use ambition_platformer2d::render::rendering::card_view::{CardProjection, CardViewMode};
    use bevy_cards::TablePresentation as P;
    let fov = settings.map_or(22.0, |s| s.perspective_fov);
    match std::env::var("AMBITION_CARDS_RENDERER").ok().as_deref().map(str::trim) {
        Some("plane" | "2d") => return P::Plane,
        Some("orthographic") => return P::Orthographic,
        Some("perspective") => return P::Perspective { fov_degrees: fov },
        _ => {}
    }
    match settings {
        Some(s) if matches!(s.mode, CardViewMode::SideOn | CardViewMode::Gameplay) => match s.projection {
            CardProjection::Perspective => P::Perspective { fov_degrees: fov },
            CardProjection::Orthographic => P::Orthographic,
        },
        _ => P::Plane,
    }
}
