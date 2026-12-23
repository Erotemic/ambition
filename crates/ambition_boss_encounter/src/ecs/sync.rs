//! Boss construction snapshot, sprite metrics + render targets, and the
//! spawn-time hurtbox volumes. Sibling of `tick.rs` (the per-frame boss update).

use ambition_sprite_sheet::ActorSpriteMetrics;
// Named imports, not a glob, so the dependencies are visible to grep.
use ambition_combat::components::{ActorDisposition, ActorIdentity};
use ambition_platformer2d_core as ae;

use crate::attack_geometry::bounding_aabb;
use ambition_platformer2d_core::AabbExt;
use ambition_sprite_sheet::SheetRegistry;

/// A boss's shared actor components at construction: its identity, and its
/// initial disposition. A boss starts Hostile; after that, the general runtime
/// owns `ActorDisposition` (targeting stand-down, release pacification), as for
/// every other actor.
pub fn boss_component_snapshot(boss: crate::BossRef<'_>) -> (ActorIdentity, ActorDisposition) {
    (
        ActorIdentity::new(boss.config.id.clone(), boss.config.name.clone()),
        ActorDisposition::Hostile,
    )
}

/// The sprite-registry target id a boss draws from — its authored
/// `BossBehaviorProfile::sprite_target`, or its `id` when unset (the common
/// case). The sprite generator's `target` does not always match the boss id:
/// clockwork_warden and gradient_sentinel share the generic `"boss"` sheet,
/// GNU-ton draws `"gnu_ton_boss"`, the mockingbird `"mockingbird_boss"`, each
/// authored in `boss_profiles.ron`. The engine names no boss here.
///
/// A boss that authors no `sprite_target` takes the record of the sheet it
/// wears: three bosses draw the shared `boss` sheet, and a lookup by their own
/// id found no metrics, so their hurtbox was not their drawn body.
pub fn sprite_target_for_boss<'a>(
    catalog: &'a crate::BossCatalog,
    behavior: &'a crate::pattern::profile::BossBehaviorProfile,
) -> &'a str {
    behavior
        .sprite_target
        .as_deref()
        .or_else(|| catalog.worn_sheet_record_target(behavior))
        .unwrap_or(&behavior.id)
}

/// Compute the rest-pose damageable hurtbox volumes a boss would expose when
/// spawned from an authored `BossSpawn` at `aabb`. Resolves the boss's sprite
/// metrics from the baked sheet registry (no Bevy `App`) and returns
/// world-space AABBs. Used by the headless geometry-debug renderer; live
/// combat uses the ECS path.
///
/// The world scale is the sprite render size, not `boss.size`: the visible
/// sprite renders at `max(boss.size) * collision_scale`, which is larger than
/// the LDtk spawn AABB. The `combat_offset` (`bound.center() - boss.pos`)
/// accounts for a body bbox that is not centered in the sprite frame (for
/// GNU-ton, about 41 px above `boss.pos`).
pub fn boss_spawn_hurtboxes(sprite_content: &ambition_sprite_sheet::SpriteContent,
    boss_catalog: &crate::BossCatalog,
    id: &str,
    name: &str,
    aabb: ae::Aabb,
    brain: ambition_entity_catalog::placements::BossBrain,
) -> Result<Vec<ae::CombatVolume>, ae::frame::NumericFault> {
    let boss = crate::BossClusterScratch::new(&sprite_content, boss_catalog, id, name, aabb, brain);
    let attack_state = ambition_characters::brain::BossAttackState::default();
    let canonical = crate::attack_geometry::canonical_damageable_volumes(
        &crate::attack_geometry::BossVolumeContext::from_ref(
            boss_catalog,
            boss.as_ref(),
            &attack_state,
        ),
    );
    let map = boss.kin.material_map()?;
    canonical
        .iter()
        .map(|domain| ae::frame::thread::map_volume(domain, &map))
        .collect()
}

pub(crate) fn boss_sprite_metrics_from_registry(
    boss_catalog: &crate::BossCatalog,
    boss: crate::BossRef<'_>,
    registry: &SheetRegistry,
) -> Option<(ActorSpriteMetrics, Option<ae::Vec2>)> {
    boss_sprite_metrics(
        &boss_catalog.sheet_for_behavior(&boss.config.behavior),
        sprite_target_for_boss(boss_catalog, &boss.config.behavior),
        boss,
        registry,
    )
}

/// The sprite metrics of a boss that wears `sheet`, whose baked record is
/// `target`, and the collision body its drawn parts bound.
pub(crate) fn boss_sprite_metrics(
    sheet: &ambition_sprite_sheet::boss::BossSheetSpec,
    target: &str,
    boss: crate::BossRef<'_>,
    registry: &SheetRegistry,
) -> Option<(ActorSpriteMetrics, Option<ae::Vec2>)> {
    let (metrics, frame_w, frame_h) = registry.body_metrics(target)?;
    // AS4b: scale from the sprite render basis, not `kin.size` (now the collision
    // envelope) — so the derived world metrics are unchanged by the size flip.
    //
    // ⛔ IN THE PUBLISHED FRAME, which is the one the renderer draws: it takes
    // the record's frame over the authored sheet's (`load_boss_sprite`). The
    // T-rex's sheet still authored the 398 x 320 frame its art once had; drawn
    // 456 x 300, its every body box came out 18% too narrow.
    let mut spec = sheet.clone();
    spec.frame_width = frame_w;
    spec.frame_height = frame_h;
    let basis = boss.render_size();
    let render = spec.render_size(bevy::math::Vec2::new(basis.x, basis.y));
    let sprite_render_size = ae::Vec2::new(render.x, render.y);
    let mut snapshot = ActorSpriteMetrics {
        frame_width: frame_w,
        frame_height: frame_h,
        body_pixel_bbox: metrics.body_pixel_bbox,
        body_pixel_parts: metrics.body_pixel_parts.clone(),
        sprite_render_size,
        combat_offset: ae::Vec2::ZERO,
        animations: metrics.animations().clone(),
    };
    let body_aabbs = crate::attack_geometry::world_space_body_aabbs_from_parts(
        &snapshot.body_pixel_parts,
        snapshot.body_pixel_bbox,
        frame_w,
        frame_h,
        boss.kin.pos,
        sprite_render_size,
    );
    let derived = bounding_aabb(&body_aabbs);
    if let Some(bound) = derived {
        snapshot.combat_offset = bound.center() - boss.kin.pos;
    }
    Some((snapshot, derived.map(|b| b.half_size() * 2.0)))
}

#[cfg(test)]
mod boss_combat_rebuild_contract {
    use ambition_characters::actor::BodyCombat;

    /// Every `BodyCombat` field declares who writes it on the boss road.
    ///
    /// The boss snapshot returns no `BodyCombat`; it writes derived liveness
    /// in place. A rebuild with a hand-kept list of restored timers once
    /// dropped `landing_lag_timer` on both the boss and actor roads.
    #[allow(dead_code)]
    fn every_body_combat_field_declares_whether_the_boss_sync_writes_it(combat: &BodyCombat) {
        let BodyCombat {
            // Untouched: reaction history the damage path owns, the
            // move-derived super-armor bit, and the authored sandbag flag. The
            // boss sync writes nothing here.
            hit_flash: _,
            struck_recently: _,
            damage_invuln_timer: _,
            damage_invuln_use: _,
            hitstun_timer: _,
            recoil_lock_timer: _,
            // A lock a ledge trump owes; the trump writes it, nothing here does.
            ledge_trump_lock_timer: _,
            hitstop_timer: _,
            asdi_owed: _,
            hitlag_sdi_scale: _,
            landing_lag_timer: _,
            // A sleep a move applied. Reaction history like the locks above it,
            // and the boss sync has no opinion about it either.
            sleep_timer: _,
            // A paralysis a hit applied: the same.
            paralysis_timer: _,
            bury_timer: _,
            freeze_timer: _,
            crumple_timer: _,
            crumple_collapse_owed: _,
            // A slow a puddle applied: the same, owned by the body.
            slow_timer: _,
            slow_scale: _,
            armor: _,
            // Where the last hit landed; the damage path writes it.
            struck_height: _,
            // How many strikes landed; the damage path counts them.
            struck_occurrence: _,
            training_dummy: _,
        } = combat;
    }
}
