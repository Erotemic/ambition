//! Asset loading for character, prop, effect, and boss sheets.
//! Prop declarations come from the shared sprite-sheet registry.

use bevy::prelude::*;
use ambition_asset_manager::image_stages::{AppGpuPreparedImages, RenderWorldPresent};
use ambition_sprite_sheet::character::CharacterSpriteAsset;
use ambition_sprite_sheet::prop_sheets::{PropSheetSource, PropSheets};
#[cfg(feature = "ambition_render")]
use std::collections::BTreeMap;
use bevy::platform::collections::HashMap;

use ambition_sprite_sheet::boss as sprites;
use ambition_platformer2d_assets::character_sprites;
use ambition_platformer2d_world::rooms::RoomMetadata;
use ambition_persistence::settings::VisualQualityBudget;
use ambition_sprite_sheet::game_assets::GameAssetConfig;
use ambition_sprite_sheet::game_assets::GameAssets;
use ambition_sprite_sheet::game_assets::load_entity_sprites;
use ambition_sprite_sheet::game_assets::{EntitySprite, EntitySpriteSet};

/// The realization of the prop sheet `source`: from the shared sprite pack
/// when it is `packed` and the pack has it, else from the record's page.
fn load_prop_sheet(sprite_content: &ambition_sprite_sheet::SpriteContent,
    source: &PropSheetSource,
    config: &GameAssetConfig,
    catalog: Option<&ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: Option<&VisualQualityBudget>,
) -> Option<ambition_sprite_sheet::character::CharacterSpriteAsset> {
    let packed = catalog.filter(|_| source.packed).and_then(|catalog| {
        let spec = ambition_sprite_sheet::character::try_load_spec_for_target(&sprite_content, &source.target, &source.tuning)?;
        character_sprites::build_prop_sprite_asset_packed(&sprite_content, catalog, asset_server, layouts, &source.target, &spec, quality)
    });
    packed.or_else(|| {
        character_sprites::load_prop_sheet_for_target(
            sprite_content, asset_server, layouts, &config.sprite_folder, &source.target,
            &source.tuning, quality,
        )
    })
}

/// The system set of [`load_the_prop_sheets_in_reach`]. A system that reads
/// which prop sheets are loaded to decide what a room waits for (a room's
/// asset manifest, the neighbour prefetch) orders after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PropSheetDemandSet;

pub(crate) use ambition_platformer2d_world::rooms::room_prop_kinds;
use ambition_platformer2d_world::rooms::room_prop_kinds_in;
use ambition_platformer2d_shared_tangle::camera_layers::{WideRoomReach, near_entry_span};

/// These kinds, and the outside of each that has one: it is seen first.
fn with_covers<'a>(sheets: &'a PropSheets, kinds: impl Iterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    kinds.flat_map(|kind| std::iter::once(kind).chain(sheets.cover(kind).map(|cover| cover.sheet.as_str())))
}

#[cfg_attr(not(feature = "ambition_render"), allow(dead_code))]
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RoomPropSheets<'w> {
    sheets: Option<Res<'w, PropSheets>>,
    config: Option<Res<'w, GameAssetConfig>>,
}

#[cfg_attr(not(feature = "ambition_render"), allow(dead_code))]
impl RoomPropSheets<'_> {
    pub(crate) fn prepare(
        &self,
        room: &ambition_platformer2d_world::rooms::RoomSpec,
        entries: &[f32],
        sprite_content: &ambition_sprite_sheet::SpriteContent,
        assets: &mut GameAssets,
        catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
        server: &AssetServer,
        layouts: &mut Assets<TextureAtlasLayout>,
        quality: &VisualQualityBudget,
    ) {
        let (Some(sheets), Some(config)) = (&self.sheets, &self.config) else { return };
        if config.no_assets {
            return;
        }
        let entries = if entries.is_empty() { std::slice::from_ref(&room.world.spawn.x) } else { entries };
        let kinds = room_prop_kinds_in(room, |left, right, behind| {
            entries.iter().any(|&x| near_entry_span(room.world.size.x, x, left, right, behind))
        });
        let required: std::collections::BTreeSet<_> = with_covers(sheets, kinds).collect();
        load_prop_sheets(
            sprite_content,
            sheets.iter().filter(|(kind, _)| required.contains(kind)),
            config, catalog, server, layouts, Some(quality), &mut assets.characters.props,
        );
    }
}

/// The neighbours of the wide live rooms that no player goes to now, sorted.
/// A neighbour that another live room reaches is not one of them.
fn doors_only_passed(
    rooms: &ambition_platformer2d_world::rooms::LiveRoomSpecs,
    drivers: &crate::doors_in_reach::Goers,
) -> Vec<String> {
    use crate::doors_in_reach::{door_is_approached, is_wide};
    if !rooms.live_definitions().any(is_wide) {
        return Vec::new();
    }
    let (mut passed, mut reached) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for room in rooms.live_definitions() {
        let players: Vec<_> = drivers
            .iter()
            .filter(|(body, _)| rooms.definition_of(*body).is_some_and(|at| at.id() == room.id()))
            .map(|(_, goer)| goer)
            .collect();
        for neighbour in rooms.rooms().neighbors_of(room) {
            let side = if door_is_approached(room, &neighbour, &players) { &mut reached } else { &mut passed };
            side.insert(neighbour);
        }
    }
    passed.difference(&reached).cloned().collect()
}

/// Decode the prop sheets the session can show soon, and no others.
///
/// Load sheets for live or reachable rooms (in a wide room, a room is
/// reachable by a door that a player goes to: `door_is_approached`; a door
/// taken at speed loads its room under the cover, as `RoomPropSheets::prepare`
/// does for each room), for live feature requests, and
/// for what a reader asked for ([`CharacterSpriteAssets::asked_props`]). A
/// `resident` sheet of shared art or of the active provider loads at once.
/// A loaded one stays, as character
/// sheets do. It does the work only when the rooms in reach, the loaded art or
/// the rows changed, or a replacement needs a readiness check.
///
/// Before this, every row decoded at boot, the scenery of every district
/// with it (MEASURED 2026-10-24: 63.7 MP at boot against the 40 MP budget,
/// 16 MP of it the Pirate Port's and the Ninja Village's scenery).
#[allow(clippy::too_many_arguments)]
pub fn load_the_prop_sheets_in_reach(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    provider: Option<crate::platformer::lifecycle::SessionWorldRef<crate::runtime::session_world::PlatformerSessionCatalogs>>,
    network: Option<Res<ambition_platformer2d_world::rooms::GateNetworkState>>,
    sheets: Res<PropSheets>,
    config: Res<GameAssetConfig>,
    catalog: Res<ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>,
    asset_server: Res<AssetServer>,
    (render_world, prepared): (Option<Res<RenderWorldPresent>>, Option<Res<AppGpuPreparedImages>>),
    (quality, settings, drivers, views): (
        Option<Res<ambition_persistence::settings::ResolvedVisualQuality>>,
        Option<Res<ambition_persistence::settings::UserSettings>>,
        crate::doors_in_reach::Goers,
        Option<Res<WideRoomReach>>,
    ),
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut assets: ResMut<GameAssets>,
    dynamic: Option<Res<ambition_sim_view::DynamicFeatureViews>>,
    mut seen: Local<Option<((Vec<String>, Vec<String>), Vec<String>, Vec<String>, Option<String>, std::collections::BTreeSet<String>)>>,
    mut pending: Local<HashMap<String, CharacterSpriteAsset>>,
) {
    if config.no_assets {
        return;
    }
    let provider = provider.as_ref().map(|catalogs| catalogs.world_provider.as_str());
    let set = rooms.rooms();
    let instances = rooms.live_specs();
    let mut reach: Vec<String> = instances.iter().map(|(_, spec)| spec.id.clone()).collect();
    reach.sort_unstable();
    reach.dedup();
    let passed = doors_only_passed(&rooms, &drivers);
    let mut far: Vec<String> = network
        .iter()
        .flat_map(|network| network.connected_rooms().map(str::to_owned))
        .collect();
    far.sort();
    far.dedup();
    let requested: std::collections::BTreeSet<&str> = dynamic.iter().flat_map(|rows| rows.0.iter())
        .filter_map(|row| row.sheet.as_ref().map(ambition_sim_view::FeatureSheet::look)).collect();
    let signature = ((reach, passed), far, requested.iter().map(|kind| (*kind).to_owned()).collect(), provider.map(str::to_owned), assets.characters.asked_props());
    if seen.as_ref() == Some(&signature)
        && !views.as_ref().is_some_and(|views| views.is_changed())
        && pending.is_empty()
        && !assets.is_changed()
        && !sprite_content.is_changed()
        && !sheets.is_changed()
        && !rooms.set_is_changed()
        && !quality.as_ref().is_some_and(|quality| quality.is_changed())
        && !settings.as_ref().is_some_and(|settings| settings.is_changed())
    {
        return;
    }
    let ((live, passed), far, _, _, asked) = signature.clone();
    *seen = Some(signature);
    // The live rooms, their neighbours and the far rooms of the network:
    // each resolved once, so a room a source resolves is read like an
    // authored one.
    let mut near: Vec<crate::world::rooms::LiveRoomDefinition> =
        live.iter().filter_map(|room| set.resolve(room).ok()).collect();
    let neighbours: Vec<_> = near
        .iter()
        .flat_map(|room| set.neighbors_of(room))
        .filter(|address| passed.binary_search(address).is_err())
        .filter_map(|address| set.resolve(&address).ok())
        .collect();
    near.extend(neighbours);
    near.extend(far.iter().filter_map(|room| set.resolve(room).ok()));
    let in_reach: std::collections::BTreeSet<String> =
        near.iter().flat_map(|room| {
            let spec = room.spec();
            let width = spec.world.size.x;
            let instances = &instances;
            let views = views.as_deref();
            let kinds = room_prop_kinds_in(spec, move |left, right, behind| {
                if let Some(views) = views {
                    if views.portal {
                        return true;
                    }
                    let mut active = views.views.iter().filter(|v| instances.iter().any(|(id, live)| {
                        *id == v.room && live.id == spec.id
                    })).peekable();
                    if active.peek().is_some() {
                        return active.any(|v| v.holds(left - width * 0.5, right - width * 0.5, behind));
                    }
                }
                near_entry_span(width, spec.world.spawn.x, left, right, behind)
            });
            with_covers(&sheets, kinds)
        }).map(str::to_owned).collect();
    let quality = ambition_persistence::settings::ResolvedVisualQuality::current(quality.as_deref(), settings.as_deref())
        .budget
        .clone();
    let tier = character_sprites::character_sprite_tier(Some(&quality));
    let needed: Vec<_> = sheets
        .iter()
        .filter(|(kind, source)| {
            in_reach.contains(*kind) || requested.contains(kind) || asked.contains(*kind)
                || (source.resident
                    && source.world_provider.as_deref().is_none_or(|owner| Some(owner) == provider))
        })
        .filter(|(kind, _)| assets.characters.props.get(*kind).is_none_or(|asset| asset.requested_tier != tier))
        .collect();
    if sheets.is_changed() || sprite_content.is_changed() {
        pending.clear();
    }
    pending.retain(|kind, asset| asset.requested_tier == tier && needed.iter().any(|(wanted, _)| *wanted == kind));
    let draws = render_world.is_some_and(|world| world.is_present());
    for (kind, source) in needed {
        let asset = match pending.get(kind) {
            Some(asset) => asset,
            None => {
                let Some(asset) = load_prop_sheet(
                    &sprite_content, source, &config, Some(&catalog), &asset_server, &mut layouts, Some(&quality),
                ) else {
                    bevy::log::warn_once!(
                        target: "ambition_platformer2d::character_sprites",
                        "the prop sheet for `{kind}` does not load under the {} profile",
                        catalog.profile().label(),
                    );
                    continue;
                };
                // The first load supplies handles for the room's reveal barrier.
                if !assets.characters.props.contains_key(kind) {
                    assets.characters.props.insert(kind.to_owned(), asset);
                    continue;
                }
                pending.entry(kind.to_owned()).or_insert(asset)
            }
        };
        // Keep the current sheet until every replacement page is ready.
        let ready = replacement_sheet_is_ready(asset, &asset_server, draws, prepared.as_deref());
        if ready {
            let asset = pending.remove(kind).expect("the pending prop sheet");
            assets.characters.props.insert(kind.to_owned(), asset);
        }
    }
}

/// State one provider's rows ([`PropSheets::state`]), load their sheets again
/// and forget the sheets of the kinds it dropped. On a refusal (a kind of
/// another provider) nothing changes. Each content reload that restates prop
/// sheets calls this.
pub fn restate_prop_sheet_rows(
    world: &mut World,
    world_provider: &str,
    rows: &ambition_sprite_sheet::prop_sheets::PropSheetRows,
) -> Result<(), String> {
    let admitted = admit_prop_sheet_rows(world, world_provider, rows)?;
    commit_prop_sheet_rows(world, admitted);
    Ok(())
}

/// The prop sheets with `rows` stated, admitted on a copy: the world is
/// unchanged until [`commit_prop_sheet_rows`].
pub struct AdmittedPropSheetRows {
    sheets: PropSheets,
    dropped: Vec<String>,
    kinds: Vec<String>,
}

/// Admit `rows` as [`restate_prop_sheet_rows`] does, changing nothing.
pub fn admit_prop_sheet_rows(
    world: &World,
    world_provider: &str,
    rows: &ambition_sprite_sheet::prop_sheets::PropSheetRows,
) -> Result<AdmittedPropSheetRows, String> {
    let mut sheets = world.get_resource::<PropSheets>().cloned().unwrap_or_default();
    let dropped = sheets.state(world_provider, rows)?;
    Ok(AdmittedPropSheetRows { sheets, dropped, kinds: rows.keys().cloned().collect() })
}

/// Install admitted prop sheet rows and load their sheets again.
pub fn commit_prop_sheet_rows(world: &mut World, admitted: AdmittedPropSheetRows) {
    let AdmittedPropSheetRows { sheets, dropped, kinds } = admitted;
    world.insert_resource(sheets);
    reload_prop_sheets(world, &dropped, &kinds);
}

/// Load again each prop sheet made from a sheet of `targets`, after a sheet
/// generation is published: a prop's realization holds the frame rects of
/// the records it was made from.
pub fn reload_prop_sheets_of_targets(world: &mut World, targets: &std::collections::BTreeSet<String>) {
    let Some(sheets) = world.get_resource::<PropSheets>() else {
        return;
    };
    let kinds: Vec<String> = sheets
        .iter()
        .filter(|(_, source)| targets.contains(&source.target))
        .map(|(kind, _)| kind.to_owned())
        .collect();
    if !kinds.is_empty() {
        reload_prop_sheets(world, &[], &kinds);
    }
}

#[cfg(feature = "ambition_render")]
#[derive(Resource, Default)]
pub(super) struct PendingFxSheets(BTreeMap<&'static str, FxSheetReplacement>);

#[cfg(feature = "ambition_render")]
#[derive(Default)]
struct FxSheetReplacement {
    reload: bool,
    asset: Option<CharacterSpriteAsset>,
}

/// Request the new edition of each resident effect sheet in `targets`.
#[cfg(feature = "ambition_render")]
pub fn reload_fx_sheets_of_targets(world: &mut World, targets: &std::collections::BTreeSet<String>) {
    let Some(assets) = world.get_resource::<GameAssets>() else {
        return;
    };
    let changed = assets.fx.targets().into_iter().filter(|target| targets.contains(*target));
    let Some(mut pending) = world.get_resource_mut::<PendingFxSheets>() else {
        return;
    };
    for target in changed {
        pending.0.insert(target, FxSheetReplacement { reload: true, asset: None });
    }
}

/// Select ready replacement pages for new effects. Playing effects keep their pages.
#[cfg(feature = "ambition_render")]
pub(super) fn converge_effect_sheets(
    sprite_content: Res<ambition_sprite_sheet::SpriteContent>,
    asset_server: Res<AssetServer>,
    (render_world, prepared): (Option<Res<RenderWorldPresent>>, Option<Res<AppGpuPreparedImages>>),
    (quality, settings): (
        Option<Res<ambition_persistence::settings::ResolvedVisualQuality>>,
        Option<Res<ambition_persistence::settings::UserSettings>>,
    ),
    assets: Option<ResMut<GameAssets>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut pending: ResMut<PendingFxSheets>,
) {
    let Some(mut assets) = assets else { return; };
    if pending.0.is_empty() && !assets.is_changed()
        && !quality.as_ref().is_some_and(|quality| quality.is_changed())
        && !settings.as_ref().is_some_and(|settings| settings.is_changed())
    {
        return;
    }
    let quality = ambition_persistence::settings::ResolvedVisualQuality::current(quality.as_deref(), settings.as_deref());
    let tier = character_sprites::character_sprite_tier(Some(&quality.budget));
    let draws = RenderWorldPresent::from_option(render_world.as_deref()).is_present();
    pending.0.retain(|target, replacement| assets.fx.get(target)
        .is_some_and(|asset| replacement.reload || asset.requested_tier != tier));
    for target in assets.fx.targets() {
        if !pending.0.contains_key(target) && assets.fx.get(target).unwrap().requested_tier == tier {
            continue;
        }
        let replacement = pending.0.entry(target).or_default();
        if replacement.asset.as_ref().is_none_or(|asset| asset.requested_tier != tier) {
            replacement.asset = character_sprites::load_fx_sheet(&sprite_content, target, &asset_server, &mut layouts, tier);
        }
        let Some(asset) = &replacement.asset else {
            if replacement.reload {
                assets.fx.remove(target);
            }
            pending.0.remove(target);
            continue;
        };
        if replacement_sheet_is_ready(asset, &asset_server, draws, prepared.as_deref()) {
            let asset = replacement.asset.take().unwrap();
            assets.fx.insert(target, asset);
            pending.0.remove(target);
        }
    }
}

fn replacement_sheet_is_ready(
    asset: &CharacterSpriteAsset,
    server: &AssetServer,
    draws: bool,
    prepared: Option<&AppGpuPreparedImages>,
) -> bool {
    asset.presentation_images().into_iter().all(|image| {
        server.is_loaded_with_dependencies(image.id())
            && (!draws || prepared.is_some_and(|gpu| gpu.is_prepared(image.id().untyped())))
    })
}

/// Load the sheets of `kinds` again into the loaded art, after a reload
/// restated their rows, and forget the sheets of `dropped`. The room the
/// reload builds draws its props from the new sheets. A world with no loaded
/// art (a headless one) has nothing to load again.
fn reload_prop_sheets(world: &mut World, dropped: &[String], kinds: &[String]) {
    let (Some(config), Some(asset_server)) =
        (world.get_resource::<GameAssetConfig>().cloned(), world.get_resource::<AssetServer>().cloned())
    else {
        return;
    };
    if !world.contains_resource::<GameAssets>() || !world.contains_resource::<Assets<TextureAtlasLayout>>() {
        return;
    }
    let sprite_content = world.resource::<ambition_sprite_sheet::SpriteContent>().clone();
    let sheets = world.get_resource::<PropSheets>().cloned().unwrap_or_default();
    let catalog = world.get_resource::<ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>().cloned();
    // The tier the materializer reads (`converge_character_residency_to_active_quality`).
    let quality = ambition_persistence::settings::ResolvedVisualQuality::current(
        world.get_resource::<ambition_persistence::settings::ResolvedVisualQuality>(),
        world.get_resource::<ambition_persistence::settings::UserSettings>(),
    )
    .budget
    .clone();
    let loaded_kinds: Vec<String> = world.resource::<GameAssets>().characters.props.keys().cloned().collect();
    let mut loaded = Vec::new();
    world.resource_scope(|_, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
        // Only the sheets that are loaded now: the others load when a room
        // in reach shows them (`load_the_prop_sheets_in_reach`).
        let loaded_now = |kind: &str| loaded_kinds.iter().any(|known| known == kind);
        for (kind, source) in sheets.iter().filter(|(kind, _)| kinds.iter().any(|wanted| wanted == kind) && loaded_now(kind)) {
            let asset = load_prop_sheet(&sprite_content, source, &config, catalog.as_ref(), &asset_server, &mut layouts, Some(&quality));
            loaded.push((kind.to_string(), asset));
        }
    });
    let mut game_assets = world.resource_mut::<GameAssets>();
    let props = &mut game_assets.characters.props;
    for kind in dropped {
        props.remove(kind);
    }
    for (kind, asset) in loaded {
        match asset {
            Some(asset) => {
                props.insert(kind, asset);
            }
            None => {
                props.remove(&kind);
                bevy::log::warn!(
                    target: "ambition_platformer2d::character_sprites",
                    "the prop sheet for `{kind}` does not load; it draws as a placeholder"
                );
            }
        }
    }
}

/// Load missing sheets for room preparation and initial assets.
fn load_prop_sheets<'a>(sprite_content: &ambition_sprite_sheet::SpriteContent,
    sheets: impl Iterator<Item = (&'a str, &'a PropSheetSource)>,
    config: &GameAssetConfig,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: Option<&VisualQualityBudget>,
    props: &mut HashMap<String, ambition_sprite_sheet::character::CharacterSpriteAsset>,
) {
    for (kind, source) in sheets {
        if props.contains_key(kind) {
            continue;
        }
        let asset = load_prop_sheet(&sprite_content, source, config, Some(catalog), asset_server, layouts, quality);
        match asset {
            Some(asset) => {
                props.insert(kind.to_string(), asset);
            }
            None => bevy::log::warn_once!(
                target: "ambition_platformer2d::character_sprites",
                "the prop sheet for `{kind}` does not load under the {} profile; it draws as a placeholder",
                catalog.profile().label(),
            ),
        }
    }
}

/// Build a fresh `GameAssets`, honoring `config` + the shared catalog resource.
///
/// `first_room` is the room the app opens in. It is `None` when no room is
/// chosen yet (a launcher): then no backdrop loads here, and the room that a
/// session opens asks for its own.
#[allow(clippy::too_many_arguments)]
pub fn load_game_assets(sprite_content: &ambition_sprite_sheet::SpriteContent,
    config: &GameAssetConfig,
    character_catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
    // Provider-authored sheets (U1).
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    boss_catalog: &ambition_boss_encounter::BossCatalog,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    first_room: Option<&RoomMetadata>,
    quality: Option<&VisualQualityBudget>,
    prop_sheets: &PropSheets,
) -> GameAssets {
    if config.no_assets {
        eprintln!("[game_assets] --no-assets in effect: rendering with colored-rectangle placeholders only");
        return GameAssets::default();
    }

    let mut characters = character_sprites::load_character_sprites_in(&sprite_content,
        authored_sheets,
        character_catalog,
        catalog,
        asset_server,
        layouts,
        quality,
    );
    load_prop_sheets(&sprite_content,
        prop_sheets.iter(),
        config,
        catalog,
        asset_server,
        layouts,
        quality,
        &mut characters.props,
    );
    // The engine's own effect art. Not a character, not an LDtk prop, and not
    // content's job to declare — see `ambition_sprite_sheet::fx`.
    let fx = character_sprites::load_fx_sheets(sprite_content, asset_server, layouts, quality);
    let (entities, boss) = load_static_sprite_assets(sprite_content, config, boss_catalog, catalog, asset_server, layouts, quality);
    let mut assets = GameAssets { characters, fx, entities, boss, ..GameAssets::default() };
    if let Some(room) = first_room {
        ambition_sprite_sheet::game_assets::ensure_parallax_layers_for_room(
            sprite_content, &mut assets, catalog, asset_server, room, quality,
        );
    }
    assets
}

/// Load entity sprites and the fallback boss sheet for the active quality.
#[allow(clippy::too_many_arguments)]
pub fn load_static_sprite_assets(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    config: &GameAssetConfig,
    boss_catalog: &ambition_boss_encounter::BossCatalog,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: Option<&VisualQualityBudget>,
) -> (EntitySpriteSet, Option<sprites::BossSpriteAsset>) {
    if config.no_assets {
        return (EntitySpriteSet::default(), None);
    }
    let entities = load_entity_sprites(catalog, asset_server, quality);
    let fallback_sheet_key = boss_catalog.fallback_sheet_key();
    let boss = fallback_sheet_key.and_then(|key| {
        sprites::load_boss_sprite_in(&sprite_content,
            catalog,
            asset_server,
            layouts,
            key,
            boss_catalog.sheet_for_key(key),
            quality,
        )
    });
    // ⛔ NO DEDICATED BOSS SHEET IS DECODED HERE ANY MORE (asset open work 2,
    // 2026-09-02). Every boss in the catalog used to load at boot — seven
    // sheets, 30 MP, resident in rooms with no boss in them, measured by the
    // image stage ledger in the hall as the single largest owner. A room that
    // authors a `BossSpawn` demands them through `ensure_boss_sheets_loaded`
    // when it is prepared, and the reveal barrier waits on them there. The
    // fallback body above stays eager: it is one sheet and every boss may need
    // it.
    let missing = EntitySprite::ALL.len() - entities.len();
    if missing > 0 {
        eprintln!(
            "[game_assets] {missing}/{} entity sprites missing under assets/{}/ — those entities use colored rectangles. Drop matching files in to enable them.",
            EntitySprite::ALL.len(),
            config.sprite_folder,
        );
    }

    (entities, boss)
}

#[cfg(test)]
mod tests;

/// Decode every dedicated boss sheet the catalog names that `assets` does not
/// hold yet. THE seam a boss's art comes into residency through: called when a
/// room that authors a `BossSpawn` is prepared (transition, prefetch, direct
/// startup), never at boot.
///
/// `keys` are the render keys the room's placements resolve to
/// ([`boss_sheet_keys_for_room`]); `None` means every dedicated sheet the
/// catalog names (a fixture with no room in hand). Sheets already resident are
/// skipped, so a second boss room decodes only what it adds.
///
/// Returns how many sheets this call decoded.
pub fn ensure_boss_sheets_loaded(sprite_content: &ambition_sprite_sheet::SpriteContent,
    assets: &mut GameAssets,
    boss_catalog: &ambition_boss_encounter::BossCatalog,
    keys: Option<&std::collections::BTreeSet<String>>,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: Option<&VisualQualityBudget>,
) -> usize {
    let fallback_sheet_key = boss_catalog.fallback_sheet_key();
    let mut loaded = 0usize;
    let mut missed: Vec<String> = Vec::new();
    for (key, _filename) in boss_catalog
        .sprite_filenames()
        .filter(|(key, _)| Some(*key) != fallback_sheet_key)
        .filter(|(key, _)| keys.is_none_or(|wanted| wanted.contains(*key)))
    {
        if assets.boss_sprites.contains_key(key) {
            continue;
        }
        let spec = boss_catalog.sheet_for_key(key);
        match sprites::load_named_boss_sprite_via_catalog(&sprite_content,
            catalog,
            asset_server,
            layouts,
            key,
            spec,
            quality,
        ) {
            Some(sheet) => {
                assets.boss_sprites.insert(key.to_string(), sheet);
                loaded += 1;
            }
            None => missed.push(key.to_string()),
        }
    }
    if loaded > 0 || !missed.is_empty() {
        // A boss renders the provider-selected fallback body exactly when its
        // `boss_key` (its lowercased behavior id) is absent from this map —
        // `upgrade_boss_sprites` warns once per such boss. Listing the keys says
        // whether a key was never LOADED (below) or never LOOKED UP under that
        // name (the render keys on `behavior.id`).
        let mut keys: Vec<&str> = assets.boss_sprites.keys().map(String::as_str).collect();
        keys.sort_unstable();
        eprintln!(
            "[boss_sprites] {loaded} dedicated sheet(s) decoded for a boss room; resident: {}",
            keys.join(", ")
        );
        if !missed.is_empty() {
            eprintln!(
                "[boss_sprites] {} FAILED to load (these bosses draw the generic body): {}",
                missed.len(),
                missed.join(", ")
            );
        }
    }
    loaded
}

/// The dedicated-sheet render keys a room's `BossSpawn`s resolve to — the same
/// derivation the renderer makes for a LIVE boss (`upgrade_boss_sprites`:
/// `behavior.id`, lowercased, `-` → `_`), run over the authored placements
/// before anything spawns, so a boss room demands its own bosses' art and no
/// other's. A placement whose profile has no dedicated sheet contributes
/// nothing (it draws the fallback body by design).
pub fn boss_sheet_keys_for_room(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    boss_catalog: &ambition_boss_encounter::BossCatalog,
) -> std::collections::BTreeSet<String> {
    room.boss_spawns
        .iter()
        .map(|spawn| {
            let profile = ambition_boss_encounter::behavior::authored_boss_behavior(
                boss_catalog,
                &spawn.name,
                &spawn.payload.brain,
            );
            profile.id.to_ascii_lowercase().replace('-', "_")
        })
        .filter(|key| boss_catalog.has_authored_sheet(key))
        .collect()
}
