//! Admitted hurt-material contacts for breakables.

use ambition_breakables::BreakableFeature;
use ambition_platformer2d_core::AabbExt;
use bevy::prelude::{Entity, Query, With};

use ambition_combat::components::{CenteredAabb, DamageableVolumes, FeatureId};
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;

/// Whether this breakable can receive a projectile contact at all.
fn breakable_is_eligible(feature: &BreakableFeature) -> bool {
    !feature.broken()
        && feature.state().trigger.allows_hit()
        && !feature.state().pogo_refresh
}

/// Select the first eligible breakable contact from the physical body sweep.
pub fn projectile_reaches_breakable(
    cells: &ambition_platformer2d_core::frame::material_cast::MaterialCastCells<'_>,
    geometry: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    may_touch: impl Fn(Entity) -> bool,
    breakables: &Query<
        (Entity, &FeatureId, &CenteredAabb, &BreakableFeature),
        With<FeatureSimEntity>,
    >,
) -> Result<Option<FeatureContact>, ambition_platformer2d_core::frame::thread::Refusal> {
    let mut first: Option<FeatureContact> = None;
    for (entity, id, aabb, _) in breakables
        .iter()
        .filter(|(entity, _, _, feature)| may_touch(*entity) && breakable_is_eligible(feature))
    {
        if let Some(hit) = DamageableVolumes::world_box(aabb.aabb())
            .swept_body_contact(entity, None, None, None, geometry, room, cells)? {
            let contact = FeatureContact {
                contact: hit,
                target_center: aabb.aabb().center(),
                target: entity,
                target_id: id.as_str().to_string(),
            };
            if first.as_ref().is_none_or(|old| contact.order_for_caller(old).is_lt()) {
                first = Some(contact);
            }
        }
    }
    Ok(first)
}

/// A fixed recipient and its accepted physical contact.
#[derive(Clone, Debug)]
pub struct FeatureContact {
    /// The native contact, including time, physical point and target path.
    pub contact: ambition_combat::components::BodySweepContact,
    /// The target's root position for deterministic tie ordering.
    pub target_center: ambition_platformer2d_core::Vec2,
    /// Which feature was reached.
    pub target: Entity,
    /// The authored identity, for breaking an exact tie.
    ///
    /// ⛔⛔ **A TIE MAY NOT BE DECIDED BY QUERY ORDER.** Two features a shot
    /// reaches at the same instant — overlapping crates, two parts of one
    /// encounter — compare equal on time, and `min_by` over an equal key hands
    /// the answer back to archetype order, which a rollback resimulation does
    /// not reproduce. The body branch already tie-breaks on position and then on
    /// `SimId` for exactly this reason; an entity index is not stable across a
    /// rewind and an authored id is.
    pub target_id: String,
}

impl FeatureContact {
    /// The total deterministic order the protocol specifies: time of impact,
    /// then the target's position, then its authored identity.
    pub fn order_for_caller(&self, other: &Self) -> std::cmp::Ordering {
        self.contact.hit.toi
            .total_cmp(&other.contact.hit.toi)
            .then(self.target_center.x.total_cmp(&other.target_center.x))
            .then(self.target_center.y.total_cmp(&other.target_center.y))
            .then_with(|| self.target_id.cmp(&other.target_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat::components::DamageableVolumes;
    use ambition_platformer2d_core::{Aabb, Vec2};

    /// The victim's coarse collision box.
    const BODY_CENTER: Vec2 = Vec2::new(100.0, 100.0);
    const BODY_HALF: Vec2 = Vec2::new(16.0, 24.0);

    /// A published silhouette high on the body — deliberately DISJOINT from the
    /// strike below, so the "published, non-empty" row can tell a coarse-box
    /// answer apart from a silhouette answer.
    fn published_head() -> Aabb {
        Aabb::new(Vec2::new(100.0, 116.0), Vec2::new(6.0, 6.0))
    }

    /// A strike low on the body: inside the coarse box, outside `published_head`.
    fn strike_box() -> Aabb {
        Aabb::new(Vec2::new(90.0, 84.0), Vec2::new(4.0, 4.0))
    }

    /// ⛔⛔ **ABSENT AND EMPTY MEAN OPPOSITE THINGS, and this is the rule every
    /// damage family owes whatever its geometry.**
    ///
    /// ⚠ IT MOVED HERE FROM A PREDICATE THAT HAD NO PRODUCTION CALLER.
    /// `ecs_hit_event_hits_actor` was reachable, tested, and unreached — so the
    /// four states were pinned against a function nobody ran. They are asked of
    /// `strike_reaches_victim` now, which is what every consumer of the rule
    /// actually calls, including the swept sibling in this module.
    ///
    /// All four states are pinned because the point is a RULE, not a patch:
    /// absent and unpublished must keep falling back to the coarse box
    /// (requiring the component, or reading an unpublished empty list as
    /// intangible, would silently turn a hit test into a no-op), published
    /// non-empty answers from the SILHOUETTE, and published-empty is an authored
    /// invulnerable window that offers no target at all.
    #[test]
    fn absent_unpublished_published_and_intangible_are_four_different_answers() {
        use ambition_combat::hitbox::strike_reaches_victim;
        let strike = ambition_platformer2d_core::CombatVolume::aabb(strike_box());
        let coarse = CenteredAabb::new(BODY_CENTER, BODY_HALF);

        assert!(
            strike_reaches_victim(&strike, None, &coarse, None),
            "no component: the coarse box is the only available answer"
        );
        assert!(
            strike_reaches_victim(&strike, Some(&DamageableVolumes::default()), &coarse, None),
            "unpublished: no publisher has spoken for this body yet, so the coarse \
             box still answers — an empty list is not yet an authored `nowhere`"
        );
        assert!(
            !strike_reaches_victim(
                &strike,
                Some(&DamageableVolumes::world_box(published_head())),
                &coarse,
                None,
            ),
            "published a silhouette DISJOINT from the strike: a body that has \
             spoken answers from its parts, not from the envelope it happens to \
             sit in"
        );
        let mut intangible = DamageableVolumes::default();
        intangible.clear();
        assert!(
            !strike_reaches_victim(&strike, Some(&intangible), &coarse, None),
            "published EMPTY: an authored invulnerable window offers no target at \
             all, and a road that says `hit` here despawns the bolt and fires the \
             hit trace for damage that never lands"
        );
    }

}
