//! Ambition's worn gear: the pack's `data/worn_gear.ron` (schema `worn_gear`,
//! owned by the items capability), contributed to the
//! [`WornGearManifest`](ambition_platformer2d_shared_tangle::worn_gear::WornGearManifest).
//!
//! The simulation reads the manifest (a conductor puts a gear on a body), so
//! it is registered by the content plugin that every composition installs.

use ambition_items::content_schema::worn_gear::{AuthoredGearAnchor, AuthoredWornGear};
use ambition_platformer2d_shared_tangle::worn_gear::{GearAnchor, GearFit, WornGearAppExt, WornGearEntry};
use bevy::math::Vec2;
use bevy::prelude::App;

fn entry(id: &str, gear: &AuthoredWornGear) -> WornGearEntry {
    WornGearEntry {
        id: id.to_owned(),
        anchor: match gear.anchor {
            AuthoredGearAnchor::Head => GearAnchor::Head,
        },
        slot: gear.slot.clone(),
        back: gear.back.clone(),
        front: gear.front.clone(),
        size: Vec2::new(gear.size.0, gear.size.1),
        socket: Vec2::new(gear.socket.0, gear.socket.1),
        fits: gear
            .fits
            .iter()
            .map(|(sheet, fit)| {
                let fit = GearFit {
                    track: fit.track.clone(),
                    scale: fit.scale,
                    offset: Vec2::new(fit.offset.0, fit.offset.1),
                    turn_degrees: fit.turn,
                    covers: fit.covers.clone(),
                };
                (sheet.clone(), fit)
            })
            .collect(),
    }
}

/// The manifest entries `pack` states. A pack with no `worn_gear` source has
/// no gear.
pub(crate) fn entries(pack: &ambition_content_pack::PreparedContentPack) -> Vec<WornGearEntry> {
    ambition_items::content_schema::worn_gear::lowered_worn_gear(pack)
        .map(|rows| rows.iter().map(|(id, gear)| entry(id, gear)).collect())
        .unwrap_or_default()
}

/// Contribute the selected pack's gear to the manifest.
pub(crate) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    app.state_worn_gear(crate::AMBITION_CONTENT_PROVIDER, entries(&pack));
}
