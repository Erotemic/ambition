use ambition_sprite_sheet::character::sheets;
use super::*;

/// Ambition's shipped catalog, parsed straight from the content file.
///
/// The same fixture shape the actor crate uses for its own catalog/sprite
/// conformance tests (`character_roster.rs` there, and four more `include_str!`
/// sites beside it): a test wants REAL authored render sizes, and reading them
/// out of the checked-in data is cheaper and more honest than a dependency on
/// the content crate for a `#[cfg(test)]` helper.
fn catalog() -> CharacterCatalog {
    CharacterCatalog::from_data(
        ambition_characters::actor::character_catalog::parse_catalog(include_str!(
            "../../../../game/ambition_content/assets/data/character_catalog.ron"
        )),
    )
}

fn collision() -> ae::Vec2 {
    ae::Vec2::new(30.0, 48.0)
}

/// Screen-down gravity (`(0,1)`) — the upright reference frame.
fn down() -> ae::Vec2 {
    ae::Vec2::new(0.0, 1.0)
}

fn player_box(facing: f32) -> ae::Aabb {
    actor_attack_hitbox_world(
        &ambition_sprite_sheet::test_support::shared_sprites(),
        &Default::default(),
        &catalog(),
        "player_robot_v3",
        "attack_side",
        ae::Vec2::new(0.0, 0.0),
        collision(),
        facing,
        down(),
    )
    .expect("player_robot_v3/attack_side has an authored manifest hitbox")
    .bounds()
}

/// This pins that covariance: the hitbox offset under gravity `g` is the screen-down offset rotated
/// into `g`'s frame.
#[test]
fn attack_hitbox_covaries_with_gravity_like_the_slash_vfx() {
    let body = ae::Vec2::new(100.0, 100.0);
    let center = |g: ae::Vec2| {
        let b = actor_attack_hitbox_world(
        &ambition_sprite_sheet::test_support::shared_sprites(),
            &Default::default(),
            &catalog(),
            "player_robot_v3",
            "attack_side",
            body,
            collision(),
            1.0,
            g,
        )
            .expect("attack_side authored")
            .bounds();
        (b.min + b.max) * 0.5
    };
    let down_off = center(down()) - body;
    for g in [
        ae::Vec2::new(0.0, -1.0), // screen-up
        ae::Vec2::new(1.0, 0.0),  // screen-right
        ae::Vec2::new(-1.0, 0.0), // screen-left
    ] {
        let off = center(g) - body;
        let expected = ae::AccelerationFrame::new(g).to_world(down_off);
        assert!(
            (off - expected).length() < 1.0,
            "gravity {g:?}: hitbox offset {off:?} should be the down offset \
             {down_off:?} rotated into the gravity frame ({expected:?}) — \
             the box must track gravity like the slash VFX",
        );
    }
}

#[test]
fn player_attack_side_reaches_forward_starts_in_body_and_is_tall() {
    let body_right = collision().x * 0.5; // +15
    let aabb = player_box(1.0);
    // Reaches well forward, PAST the body, to surround the slash effect.
    assert!(
        aabb.max.x > body_right + collision().x,
        "hitbox should reach well forward of the body (max.x {} > {})",
        aabb.max.x,
        body_right + collision().x
    );
    // Starts a bit INSIDE the body (back edge left of the body's right edge),
    // not disjoint in front — the authored hull begins within the player.
    assert!(
        aabb.min.x < body_right,
        "hitbox should start inside the body (min.x {} < {})",
        aabb.min.x,
        body_right
    );
    // At least as tall as the player body.
    let height = aabb.max.y - aabb.min.y;
    assert!(
        height >= collision().y,
        "hitbox should be at least body-height ({height} >= {})",
        collision().y
    );
}

#[test]
fn player_attack_side_mirrors_with_facing() {
    let body_left = -collision().x * 0.5; // -15
    let aabb = player_box(-1.0);
    // Left-facing reaches well forward to the LEFT, past the body.
    assert!(
        aabb.min.x < body_left - collision().x,
        "left-facing hitbox should reach forward on the LEFT (min.x {} < {})",
        aabb.min.x,
        body_left - collision().x
    );
}

#[test]
fn player_attack_side_is_an_authored_convex_blade() {
    // The robot's attack_side authors a poly (blade arc), so the player
    // slash resolves a Convex volume — not a box.
    let vol = actor_attack_hitbox_world(
        &ambition_sprite_sheet::test_support::shared_sprites(),
        &Default::default(),
        &catalog(),
        "player_robot_v3",
        "attack_side",
        ae::Vec2::ZERO,
        collision(),
        1.0,
        down(),
    )
    .expect("attack_side authored");
    assert!(
        matches!(vol, ae::CombatVolume::Convex { .. }),
        "expected a Convex blade, got {vol:?}"
    );
}

#[test]
fn actor_attack_hitbox_resolves_an_authored_enemy_blade() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    // The robot enemy (character_id "robot") authors an `attack_side` hitbox
    // in its sheet, so the actor-neutral path resolves a real box instead of
    // the hardcoded fallback — the unification payoff: an enemy swings the
    // authored blade you see in `debug-hitboxes`, not magic numbers.
    let aabb = actor_attack_hitbox_world(&sprite_content,
        &Default::default(),
        &catalog(),
        "robot",
        "attack_side",
        ae::Vec2::new(0.0, 0.0),
        collision(),
        1.0,
        down(),
    );
    assert!(
        aabb.is_some(),
        "robot/attack_side should resolve an authored manifest hitbox"
    );
}

#[test]
fn actor_attack_hitbox_is_none_for_unknown_character() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    assert!(actor_attack_hitbox_world(&sprite_content,
        &Default::default(),
        &catalog(),
        "definitely_not_a_character",
        "attack_side",
        ae::Vec2::ZERO,
        collision(),
        1.0,
        down(),
    )
    .is_none());
}

/// An attack volume uses the actor's explicit character identity.
#[test]
fn seam_resolver_uses_the_explicit_character_and_refuses_an_absent_one() {
    let content = ambition_sprite_sheet::test_support::shared_sprites();
    let resolve = |id| authored_attack_volume_resolver(&content, &Default::default(), &catalog(), id,
        "attack_side", ae::Vec2::new(30.0, 48.0), None, None);
    assert_eq!(resolve(None), ae::SampledVolume::Unauthored);
    assert!(matches!(resolve(Some("player_robot_v3")), ae::SampledVolume::Shape(ae::CombatVolume::Convex { .. })));
}

/// A LEFT-DRAWN fighter's forward swings land in front of her.
///
/// Pointed Polygon's art is drawn facing left, so her authored polys sit at
/// `x < feet_x` — and every consumer that mirrored by `facing` alone put them
/// behind her at both facings. `air_back` is the control: it is authored on the
/// other side of the feet on purpose, so a fix that simply negated everything
/// would show up here as a back-air that hits forward.
///
/// ⚠ Her sheet is GENERATED and gitignored, so this SKIPS on a checkout without
/// the art rather than passing vacuously — the skip is loud on purpose.
#[test]
fn a_left_drawn_fighters_forward_swings_land_in_front_of_her() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let catalog = catalog();
    if catalog.get("pointed_polygon").is_none()
        || actor_attack_hitbox_local(&sprite_content,
            &Default::default(),
            &catalog,
            "pointed_polygon",
            "jab",
            collision(),
            None,
            None,
        )
        .is_none()
    {
        eprintln!(
            "SKIPPED: pointed_polygon's generated sheet is not on disk; \
             regenerate the sprites to exercise this"
        );
        return;
    }
    let reach = |animation: &str| {
        let bounds = actor_attack_hitbox_local(&sprite_content,
            &Default::default(),
            &catalog,
            "pointed_polygon",
            animation,
            collision(),
            None,
            None,
        )
        .unwrap_or_else(|| panic!("pointed_polygon/{animation} authors a hitbox"))
        .bounds();
        // Body-LOCAL, so `+x` is already "toward the swing's forward" whatever
        // way she happens to be facing — no facing to get wrong.
        (bounds.min.x + bounds.max.x) * 0.5
    };
    for forward in ["jab", "attack_side", "smash_forward", "dash_attack", "air_forward"] {
        assert!(
            reach(forward) > 0.0,
            "{forward} must land in FRONT of her, resolved centre x = {}",
            reach(forward)
        );
    }
    assert!(
        reach("air_back") < 0.0,
        "air_back is authored behind her and must stay there, resolved centre x = {}",
        reach("air_back")
    );
}

/// An authored blade is scaled by the quad the body is drawn at.
///
/// The blade is drawn in frame pixels, so a body drawn twice as large swings a
/// blade twice as large. This road used to ignore the body's quad and re-ask
/// the catalog join, which answers for the placement box, not for the art.
/// Without a carried quad it answers by the renderer's own no-quad rule.
#[test]
fn an_authored_blade_is_scaled_by_the_quad_the_body_is_drawn_at() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    const CHARACTER: &str = "npc_alice";
    let catalog = catalog();
    let authored = Default::default();
    let spec = catalog_join::sheet_for_character_id_from_data(&sprite_content, &authored, catalog.data(), CHARACTER)
        .expect("alice's baked sheet resolves");
    let rule = sheets::sprite_render_size(&spec, collision());
    let width = |drawn: Option<ae::Vec2>| {
        let bounds = actor_attack_hitbox_local(&sprite_content,
            &authored,
            &catalog,
            CHARACTER,
            "air_forward",
            collision(),
            drawn,
            None,
        )
        .expect("alice authors an air_forward blade")
        .bounds();
        bounds.max.x - bounds.min.x
    };
    assert!(
        (width(None) - width(Some(rule))).abs() < 1e-3,
        "a body carrying no quad is drawn by the renderer's rule, so its blade must \
         be the one that rule scales"
    );
    assert!(
        (width(Some(rule * 2.0)) - 2.0 * width(Some(rule))).abs() < 1e-2,
        "a body drawn at twice the quad swung a blade of width {} against {}: the \
         blade was not scaled by the quad the body is drawn at",
        width(Some(rule * 2.0)),
        width(Some(rule))
    );
}

/// Attack geometry must retain the previous render sizing, both with a carried
/// quad and when it must fit the sprite to the collision body. The new lookup
/// avoids copying the full `SheetRecord` in the latter case.
#[test]
fn borrowed_render_size_keeps_authored_attack_volumes() {
    let sprites = ambition_sprite_sheet::test_support::shared_sprites();
    let authored = Default::default();
    let catalog = catalog();
    for character in ["player_robot_v3", "robot"] {
        for quad in [None, Some(ae::Vec2::new(75.0, 88.0))] {
            let Some(entry) = catalog.get(character) else { panic!("missing {character}"); };
            let target = entry.manifest_target().expect("manifest target");
            let record = file_root_registry(&sprites).get(target).expect("baked sheet");
            let old_size = ambition_sprite_sheet::character::catalog_join::sheet_for_character_id_from_data(
                &sprites, &authored, catalog.data(), character,
            ).map(|spec| sheets::drawn_render_size(&spec, collision(), quad))
                .unwrap_or_else(|| quad.unwrap_or(collision()));
            let expected = manifest_attack_hitbox_local(record, "attack_side", collision(), old_size, None);
            let actual = actor_attack_hitbox_local(
                &sprites, &authored, &catalog, character, "attack_side", collision(), quad, None,
            );
            assert_eq!(format!("{actual:?}"), format!("{expected:?}"), "{character} quad={quad:?}");
        }
    }
}

/// The Performer's `attack_side` authors hit geometry on frames 2–5 of ten and
/// an empty sample on each inactive frame, beside a coarse hull over the
/// swing. A selected inactive frame is Empty: the coarse hull does not stand
/// in for it. The control is the jab it borrows from Pointed Polygon
/// (`polygon_jab2`, Active at 0.05 s of 0.22 s), whose live phase selects
/// frame 2 and a shape. With no phase, the coarse hull answers.
///
/// ⚠ Its sheet is GENERATED and gitignored, so this SKIPS loudly on a
/// checkout without the art.
#[test]
fn a_selected_inactive_performer_frame_is_empty_and_the_borrowed_jab_is_a_shape() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let catalog = catalog();
    let sample = |phase: Option<f32>| {
        actor_attack_sample_local(&sprite_content, &Default::default(), &catalog, "performer", "attack_side",
            collision(), None, phase)
    };
    if sample(None) == ae::SampledVolume::Unauthored {
        eprintln!("SKIPPED: the performer's generated sheet is not on disk; regenerate the sprites to exercise this");
        return;
    }
    assert!(matches!(sample(None), ae::SampledVolume::Shape(_)), "no phase: the coarse hull");
    assert_eq!(sample(Some(0.0)), ae::SampledVolume::Empty, "frame 0 is inactive");
    assert_eq!(sample(Some(0.15)), ae::SampledVolume::Empty, "frame 1 is inactive");
    assert!(
        matches!(sample(Some(0.05 / 0.22)), ae::SampledVolume::Shape(_)),
        "the borrowed jab's window entry selects populated frame 2"
    );
}
