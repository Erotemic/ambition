//! Attach a ready sheet's transform flipbook, for the rigged sprites.
//!
//! A sheet that publishes a part flipbook (`<target>_parts.ron`, see
//! `ambition_sprite_sheet::character::rigged`) gets its flipbook pages loaded
//! beside its sheet pages, at the tier the sheet resolved, when the
//! composition admits the flipbooks ([`RiggedSpriteAdmission`], on by default). The pages ride on
//! the sheet's realization, so the demand, quality and retirement roads that
//! own the sheet own them too: a sheet republished at another tier starts
//! without pages and is given the new tier's.
//!
//! The pages go on the sheet while they load, as the sheet's own pages do.
//! The renderer shows them only when every page is ready (see
//! `ambition_render::rendering::actors::rigged`), so a body never draws parts
//! that have no pixels yet.
//!
//! This is a system of its own, not part of the materializer, so that the
//! baked load road stays the same with the switch off.
//!
//! ⛔ With the switch off this does nothing, and no flipbook page is loaded.

use std::collections::HashSet;
use std::sync::Arc;

use bevy::prelude::*;

use ambition_persistence::settings::TextureResolutionScale;
use ambition_sprite_sheet::character::rigged::{RiggedSpriteAdmission, RiggedSpriteAsset, RiggedSpritePages};
use ambition_sprite_sheet::character::CharacterSpriteAsset;

/// The image-stage road flipbook pages are demanded on, so the residency
/// census counts part texels apart from sheet texels.
pub const RIGGED_SPRITE_ROAD: &str = "character-parts";

/// Mirror the composition's switch into the sheet table, where the decode
/// reads it ([`ambition_sprite_sheet::character::CharacterSpriteAssets::parts_admitted`]).
pub fn mirror_rigged_admission(
    admission: Option<Res<RiggedSpriteAdmission>>,
    assets: Option<ResMut<ambition_sprite_sheet::game_assets::GameAssets>>,
) {
    let admit = admission.is_some_and(|admission| admission.admit);
    if let Some(mut assets) = assets {
        if assets.characters.parts_admitted() != admit {
            assets.bypass_change_detection().characters.set_parts_admitted(admit);
        }
    }
}

/// Load the flipbook pages of every ready sheet that publishes a flipbook for
/// its resolved tier and does not carry them yet.
///
/// A sheet comes with a change of [`GameAssets`](ambition_sprite_sheet::game_assets::GameAssets),
/// so with no change there is nothing to look at. `unpublished` remembers the
/// `(target, tier)` pairs that publish no flipbook, so a sheet without one is
/// looked up once.
pub fn attach_rigged_sprite_pages(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    admission: Option<Res<RiggedSpriteAdmission>>,
    assets: Option<ResMut<ambition_sprite_sheet::game_assets::GameAssets>>,
    asset_server: Option<Res<AssetServer>>,
    mut unpublished: Local<HashSet<(String, TextureResolutionScale)>>,
) {
    let Some(admission) = admission.filter(|admission| admission.admit) else {
        return;
    };
    let (Some(mut assets), Some(asset_server)) = (assets, asset_server) else {
        return;
    };
    if !assets.is_changed() && !admission.is_changed() && !sprite_content.is_changed() {
        return;
    }
    // Through `bypass_change_detection` first: most frames attach nothing, and
    // a `GameAssets` marked changed every frame would wake every reader of it.
    let characters = &mut assets.bypass_change_detection().characters;
    let mut attached = false;
    characters.attach_rigged_pages(|asset| {
        let key = (asset.spec.base_sheet_key().to_owned(), asset.resolved_tier);
        if unpublished.contains(&key) {
            return None;
        }
        let pages = rigged_pages_for(&sprite_content, asset, &asset_server);
        if pages.is_none() {
            unpublished.insert(key);
        }
        attached |= pages.is_some();
        pages
    });
    if attached {
        assets.set_changed();
    }
}

/// The flipbook pages of `asset`'s sheet at its resolved tier, loaded from the
/// directory its sheet page loaded from, or `None` when that tier publishes no
/// flipbook.
///
/// # Panics
///
/// If the flipbook does not specify a realization for each sheet row or
/// specifies a row that the sheet does not have.
pub fn rigged_pages_for(sprite_content: &ambition_sprite_sheet::SpriteContent, asset: &CharacterSpriteAsset, asset_server: &AssetServer) -> Option<RiggedSpritePages> {
    let sheet_page = asset_server.get_path(asset.texture.id())?.to_string();
    let directory = sheet_page.rsplit_once('/').map_or("", |(directory, _)| directory);
    rigged_pages_in(&sprite_content, &asset.spec, asset.resolved_tier, directory, asset_server)
}

/// Whether `spec`'s sheet at `tier` is drawn from its parts alone: its
/// flipbook is realized from parts, leaves no row to the baked sheet, and
/// publishes a table for that tier. Such a tier needs no sheet page.
pub fn drawn_from_parts_alone(sprite_content: &ambition_sprite_sheet::SpriteContent,
    spec: &ambition_sprite_sheet::character::CharacterSheetSpec,
    tier: TextureResolutionScale,
) -> bool {
    let Some(full) = RiggedSpriteAsset::baked(sprite_content, spec.base_sheet_key()) else {
        return false;
    };
    full.realize != ambition_sprite_sheet::character::rigged::Realize::Baked
        && full.baked_clip_names().next().is_none()
        && matches!(full.for_tier(sprite_content, tier), Some(Ok(_)))
}

/// The flipbook pages of `spec`'s sheet at `tier`, loaded from `directory`
/// (where that tier's sheet pages are), or `None` when that tier publishes no
/// flipbook, or its tier table is of another publish than its full table (a
/// publish in progress). Panics as [`rigged_pages_for`] does for a table that
/// is refused for another reason.
pub fn rigged_pages_in(sprite_content: &ambition_sprite_sheet::SpriteContent,
    spec: &ambition_sprite_sheet::character::CharacterSheetSpec,
    tier: TextureResolutionScale,
    directory: &str,
    asset_server: &AssetServer,
) -> Option<RiggedSpritePages> {
    // ⛔ By the SHEET's key, never `spec.target()`: a generator sheet's target
    // names its generator (`robot_archivist`'s is "robot"), so a target key
    // gave one sheet another's flipbook and the hall panicked (2026-10-03).
    // A flipbook is published per sheet, under the sheet's name.
    let target = spec.base_sheet_key();
    let full = RiggedSpriteAsset::baked(&sprite_content, target)?;
    // A measured verdict at publish: this character's parts cost more than
    // its sheet, so it is drawn baked (the flipbook stays published).
    if full.realize == ambition_sprite_sheet::character::rigged::Realize::Baked {
        return None;
    }
    full.check_rows(spec.row_names()).unwrap_or_else(|error| {
        panic!(
            "the part flipbook of `{target}` {error} (the realized sheet's {} rows: {:?})",
            spec.row_names().count(),
            spec.row_names().collect::<Vec<_>>()
        )
    });
    let flipbook = match full.for_tier(&sprite_content, tier)? {
        Ok(flipbook) => flipbook,
        // A publish writes the full table first and the tier tables after it
        // (about 45 s later for one character). A game that realizes the sheet
        // between the two reads a tier table of the publish before. That is
        // not a broken publish: the sheet is drawn baked, as a tier with no
        // flipbook is, and the next start reads the two tables of one publish.
        Err(error @ (ambition_sprite_sheet::character::rigged::RiggedSpriteError::TierMismatch { .. }
            | ambition_sprite_sheet::character::rigged::RiggedSpriteError::TierPartMismatch { .. })) => {
            bevy::log::warn!(
                target: "ambition_platformer2d::sprites",
                "the part flipbook of `{target}` {error}; a publish is in progress, so this sheet is drawn baked for this run"
            );
            return None;
        }
        Err(error) => panic!("the part flipbook of `{target}` {error}"),
    };
    let pages = flipbook
        .pages
        .iter()
        .map(|page| {
            let path = if directory.is_empty() || page.contains("://") {
                page.clone()
            } else {
                format!("{directory}/{page}")
            };
            ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content), asset_server, RIGGED_SPRITE_ROAD, path)
        })
        .collect();
    Some(RiggedSpritePages {
        flipbook: Arc::new(flipbook),
        pages,
    })
}
