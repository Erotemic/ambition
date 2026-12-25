//! Health plates (story: "Temper's health upgrade", opening-handoff.md):
//! Temper fits a plate to Scout's frame, and each one in the bag raises a
//! player body's health pool by [`PLATE_HEALTH`] over its catalog pool.
//!
//! The pool is derived from rollback state alone (the bag and the session's
//! cast), every tick, so a rewind that takes a plate back takes the pool
//! back. A gained plate fills the new room in the pool; a lost one only
//! shrinks it.

use bevy::prelude::*;

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt as _};

/// The plate's id in `items.ron`.
pub const HEALTH_PLATE: &str = "healthplate";
/// The health one plate adds.
pub const PLATE_HEALTH: i32 = 10;

/// The pool `base` comes to with `plates` fitted.
pub fn fitted_pool(base: i32, plates: u32) -> i32 {
    base + PLATE_HEALTH * plates.min(99) as i32
}

fn fit_health_plates(
    cast: ambition_characters::session_cast::SessionCast,
    owned: Option<Res<ambition_items::OwnedItems>>,
    items: ambition_items::ItemCatalogRead,
    mut players: Query<
        (&CharacterForm, &mut ambition_characters::actor::BodyHealth),
        With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
) {
    let plates = items
        .get()
        .item_by_id(HEALTH_PLATE)
        .zip(owned.as_deref())
        .map_or(0, |(plate, owned)| owned.count(plate));
    let Some(cast) = cast.get() else { return };
    for (form, mut body) in &mut players {
        let Some(base) = cast.get(form.id()).and_then(|definition| definition.vitals.max_health) else {
            continue;
        };
        let want = fitted_pool(base, plates);
        let health = body.health;
        if health.max == want {
            continue;
        }
        let gained = want - health.max;
        body.health.max = want;
        body.health.current = if gained > 0 { health.current + gained } else { health.current.min(want) };
    }
}

pub struct HealthPlatesPlugin;

impl Plugin for HealthPlatesPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
        let sim = app.sim_schedule();
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            fit_health_plates.in_set(Platformer2dSimulationPhase::Progression),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_plate_adds_ten() {
        assert_eq!((super::fitted_pool(60, 0), super::fitted_pool(60, 2)), (60, 80));
    }
}
