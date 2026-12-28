//! Ambition's projectile looks: the pack's `data/projectile_visuals.ron`.
//!
//! Every named look Ambition ships (the player fireball and Hadouken kit, the
//! GNU-ton apple rain, the pirate gun-sword discharge, the Perfect Cell-ular
//! Automaton's glider) is a row of that file (schema `projectile_visuals`,
//! owned by the projectile capability). This registers the rows into the
//! App's [`ProjectileVisualCatalog`](ambition_projectiles::ProjectileVisualCatalog),
//! which other providers fill too; a content reload restates Ambition's rows
//! (`reload::publish_projectile_looks`).

use ambition_projectiles::ProjectileVisualAppExt;
use bevy::prelude::App;

/// Register every look the selected pack states into the App-local catalog.
pub(super) fn register(app: &mut App) {
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/lightning.rhai",
        include_str!("../rhai/lightning.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/shuriken.rhai",
        include_str!("../rhai/shuriken.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/bossofthegame.rhai",
        include_str!("../rhai/bossofthegame.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/boss_stage_pyro.rhai",
        include_str!("../rhai/boss_stage_pyro.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/boss_stage_feedback.rhai",
        include_str!("../rhai/boss_stage_feedback.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/marshal_gallus.rhai",
        include_str!("../rhai/marshal_gallus.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/mother_lode.rhai",
        include_str!("../rhai/mother_lode.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/great_puppy_slug.rhai",
        include_str!("../rhai/great_puppy_slug.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/barrow_king.rhai",
        include_str!("../rhai/barrow_king.rhai"),
    );
    ambition_platformer2d::extension::add_shipped_script(
        app,
        "game/ambition_content/rhai/overflow.rhai",
        include_str!("../rhai/overflow.rhai"),
    );
    let pack = crate::pack::select(app.world_mut());
    let looks = ambition_projectiles::content_schema::lowered_projectile_looks(&pack).cloned().unwrap_or_default();
    app.state_projectile_looks(crate::AMBITION_CONTENT_PROVIDER, &looks);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_projectiles::{ProjectileRotation, ProjectileVisualCatalog};

    #[test]
    fn ambition_registers_every_named_projectile_look() {
        let mut app = App::new();
        register(&mut app);
        let catalog = app.world().resource::<ProjectileVisualCatalog>();
        for id in [
            "fireball",
            // the robot's charged shots and its charge in hand, by tier
            "fireball_charged",
            "fireball_overcharged",
            "robot_charge_0",
            "robot_charge_1",
            "robot_charge_2",
            "hadouken",
            "hadouken_super",
            "apple",
            "meatball",
            "trex_rock",
            "honey_glob",
            "red_balloon",
            "thrown_rock",
            "arrow",
            "spit",
            // the look of a shot that names none
            "",
            "eye_beam",
            "mockingbird_missile",
            "mockingbird_fireball",
            "mockingbird_coldfire",
            "mockingbird_lightsaber",
            "mockingbird_lightsaber_cold",
            "lasersword",
            "glider",
        ] {
            assert!(catalog.get(id).is_some(), "{id} must be registered");
        }
        // No art of its own yet: it draws as a shot with no look does.
        assert_eq!(catalog.get("polygon_bolt"), Some(&ambition_projectiles::ProjectileArt::generic()));
        // An unregistered id resolves to the engine's generic hostile shot.
        assert!(catalog.get("unregistered").is_none());
    }

    #[test]
    fn lasersword_owns_its_detonation_and_the_glider_animates_upright() {
        let mut app = App::new();
        register(&mut app);
        let catalog = app.world().resource::<ProjectileVisualCatalog>();
        assert!(
            catalog.get("lasersword").unwrap().expiry_vfx.is_some(),
            "the pirate lasersword detonates on expiry"
        );
        let glider = catalog.get("glider").unwrap();
        assert_eq!(glider.rotation, ProjectileRotation::GravityUpright);
    }
}
