//! The body's effective verbs, projected from its base and what live situations
//! contribute.
//!
//! Body abilities combine the base, grants, and limits, recomputed by
//! [`project_body_abilities`] for each body carrying contributions. A source (a
//! room that forces swimming, a portal crossing that forbids wall verbs, the
//! developer ability mask, worn equipment) owns its keyed terms in
//! [`AbilityContributions`] and never writes `BodyAbilities` itself, so no
//! source can undo another's effect or restore a value it did not set. One
//! source may hold several terms (equipment lends some verbs and withholds
//! others), set and withdrawn together.

use bevy_ecs::prelude::*;

use crate::abilities::AbilitySet;
use crate::body_clusters::{
    AbilityBase, ActorSurfaceState, AuthoredMovementTuning, BodyAbilities, BodyDashState,
    BodyFlightState, BodyJumpState,
};
use crate::movement::{ActiveMovementTuning, MotionModel};

/// One source's effect on a body's verbs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AbilityContribution {
    /// Verbs the source adds on top of the base.
    Lend(AbilitySet),
    /// Verbs the source permits; everything else is withheld.
    Ceiling(AbilitySet),
    /// An authored access limit that a permission grant can lift.
    AccessCeiling(AbilitySet),
    /// Permission to use verbs beyond authored access limits.
    AccessGrant(AbilitySet),
}

/// Every live contribution to this body's verbs, keyed by source.
///
/// Required by [`AbilityBase`], so every body with an authored kit carries one.
/// A source writes only its own key; an absent key contributes nothing. A key
/// holds one or more terms, which live and end together.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct AbilityContributions {
    entries: Vec<(&'static str, AbilityContribution)>,
}

impl AbilityContributions {
    /// Set `source`'s one term, replacing every term it had.
    pub fn set(&mut self, source: &'static str, contribution: AbilityContribution) {
        self.set_terms(source, &[contribution]);
    }

    /// Set every term `source` contributes, replacing what it had; an empty
    /// slice withdraws it. Unchanged terms do not touch the list.
    pub fn set_terms(&mut self, source: &'static str, terms: &[AbilityContribution]) {
        if self.terms(source).eq(terms.iter().copied()) {
            return;
        }
        self.entries.retain(|(key, _)| *key != source);
        self.entries.extend(terms.iter().map(|term| (source, *term)));
    }

    /// Withdraw every term of `source`.
    pub fn clear(&mut self, source: &'static str) {
        self.entries.retain(|(key, _)| *key != source);
    }

    /// `source`'s term, when it contributes exactly one.
    pub fn get(&self, source: &'static str) -> Option<AbilityContribution> {
        let mut terms = self.terms(source);
        match (terms.next(), terms.next()) {
            (Some(term), None) => Some(term),
            _ => None,
        }
    }

    /// Every term of `source`, in the order it set them.
    pub fn terms(&self, source: &'static str) -> impl Iterator<Item = AbilityContribution> + '_ {
        self.entries
            .iter()
            .filter(move |(key, _)| *key == source)
            .map(|(_, contribution)| *contribution)
    }

    /// Access grants lift authored access limits. Physical ceilings still apply.
    pub fn apply(&self, base: AbilitySet) -> AbilitySet {
        if self.entries.is_empty() {
            return base;
        }
        let mut lent = base;
        let mut ceiling = AbilitySet::ALL;
        let mut access = AbilitySet::ALL;
        // `None`, not `AbilitySet::NONE`: that set keeps the permissions every
        // kit has (`ranged`, `blink_slow`), so starting the grant union there
        // would lift a room's withheld shot with no grant present.
        let mut permissions: Option<AbilitySet> = None;
        for (_, contribution) in &self.entries {
            match *contribution {
                AbilityContribution::Lend(set) => lent = lent.union(set),
                AbilityContribution::Ceiling(set) => ceiling = ceiling.intersect(set),
                AbilityContribution::AccessCeiling(set) => access = access.intersect(set),
                AbilityContribution::AccessGrant(set) => {
                    lent = lent.union(set);
                    permissions = Some(permissions.map_or(set, |granted| granted.union(set)));
                },
            }
        }
        let access = permissions.map_or(access, |granted| access.union(granted));
        lent.intersect(ceiling).intersect(access)
    }
}

/// Recompute each body's effective verbs from its base and contributions.
///
/// On a change it settles the state that a verb's loss or gain invalidates:
/// flight switches off without `fly` and, for a body whose form flies by
/// itself (a zero intrinsic gravity scale), back on when `fly` returns; a
/// blink telegraph ends without `blink`,
/// and dash charges and air jumps follow their counts (a larger count refills,
/// a smaller one clamps).
#[allow(clippy::type_complexity)]
pub fn project_body_abilities(
    active_tuning: Option<Res<ActiveMovementTuning>>,
    mut bodies: Query<(Entity, &AbilityBase, &AbilityContributions, &mut BodyAbilities), With<MotionModel>>,
    mut movement: Query<(
        &mut MotionModel,
        Option<&mut BodyFlightState>,
        Option<&mut BodyDashState>,
        Option<&mut BodyJumpState>,
        Option<&AuthoredMovementTuning>,
        Option<&ActorSurfaceState>,
    )>,
) {
    for (entity, base, contributions, mut abilities) in &mut bodies {
        let desired = contributions.apply(base.abilities);
        let previous = abilities.abilities;
        if previous == desired {
            continue;
        }
        let (mut model, flight, dash, jump, authored, surface) = movement
            .get_mut(entity)
            .expect("an integrated body has a motion model");
        abilities.abilities = desired;
        if let Some(mut flight) = flight {
            if !desired.fly {
                flight.fly_enabled = false;
            } else if !previous.fly && surface.is_some_and(|surface| surface.gravity_scale <= 0.001) {
                flight.fly_enabled = true;
            }
        }
        if !desired.blink {
            if let MotionModel::AxisSwept(axis) = &mut *model {
                axis.state.blink_hold_active = false;
                axis.state.blink_hold_timer = 0.0;
                axis.state.blink_aiming = false;
                axis.state.blink_release_pending = false;
            }
        }
        if let Some(mut dash) = dash {
            dash.charges_available =
                follow_count(dash.charges_available, previous.dash_charge_count(), desired.dash_charge_count());
        }
        if let Some(mut jump) = jump {
            let air_jumps = authored
                .map(|t| t.0.air_jumps)
                .or(active_tuning.as_ref().map(|t| t.0.air_jumps))
                .unwrap_or_default();
            jump.air_jumps_available = follow_count(
                jump.air_jumps_available,
                previous.air_jump_count(air_jumps),
                desired.air_jump_count(air_jumps),
            );
        }
    }
}

fn follow_count(available: u8, previous: u8, desired: u8) -> u8 {
    if desired > previous {
        desired
    } else {
        available.min(desired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_permissions_keep_physical_limits_in_both_orders() {
        let base = AbilitySet::ALL;
        let access = AbilityContribution::AccessCeiling(AbilitySet::NONE);
        let grant = AbilityContribution::AccessGrant(base);
        let physical = AbilityContribution::Ceiling(AbilitySet { ledge_grab: false, ..base });
        for entries in [[access, grant, physical], [physical, grant, access]] {
            let mut contributions = AbilityContributions::default();
            for (key, value) in ["a", "b", "c"].into_iter().zip(entries) { contributions.set(key, value); }
            let effective = contributions.apply(base);
            assert!(effective.fly && effective.blink && effective.double_jump);
            assert!(!effective.ledge_grab);
        }
    }

    fn swim_only() -> AbilitySet {
        AbilitySet { swim: true, ..AbilitySet::NONE }
    }

    /// A lend adds, a ceiling removes, and neither depends on insertion order.
    #[test]
    fn lends_add_ceilings_remove_in_any_order() {
        let base = AbilitySet::basic();
        let no_jump = AbilitySet { jump: false, ..AbilitySet::ALL };
        let mut a = AbilityContributions::default();
        a.set("room", AbilityContribution::Lend(swim_only()));
        a.set("mask", AbilityContribution::Ceiling(no_jump));
        let mut b = AbilityContributions::default();
        b.set("mask", AbilityContribution::Ceiling(no_jump));
        b.set("room", AbilityContribution::Lend(swim_only()));
        let applied = a.apply(base);
        assert_eq!(applied, b.apply(base));
        assert!(applied.swim && !applied.jump);
        assert_eq!(applied.move_horizontal, base.move_horizontal);
    }

    /// One source lends a verb and withholds another; withdrawing it ends
    /// both, and another source's term stays.
    #[test]
    fn one_source_lends_and_withholds_and_ends_both_at_once() {
        let base = AbilitySet { jump: true, ledge_grab: true, ..AbilitySet::NONE };
        let mut c = AbilityContributions::default();
        c.set_terms(
            "worn",
            &[
                AbilityContribution::Lend(swim_only()),
                AbilityContribution::Ceiling(AbilitySet { jump: false, ..AbilitySet::ALL }),
            ],
        );
        c.set("portal", AbilityContribution::Ceiling(AbilitySet { ledge_grab: false, ..AbilitySet::ALL }));
        let applied = c.apply(base);
        assert!(applied.swim && !applied.jump && !applied.ledge_grab);
        assert_eq!(c.get("worn"), None, "two terms are not one term");
        c.set_terms("worn", &[]);
        let applied = c.apply(base);
        assert!(!applied.swim && applied.jump && !applied.ledge_grab);
    }

    /// Withdrawing one source leaves the others' effects standing.
    #[test]
    fn clearing_one_source_keeps_the_rest() {
        let base = AbilitySet { ledge_grab: true, ..AbilitySet::NONE };
        let mut c = AbilityContributions::default();
        c.set("room", AbilityContribution::Lend(swim_only()));
        c.set("portal", AbilityContribution::Ceiling(AbilitySet { ledge_grab: false, ..AbilitySet::ALL }));
        assert!(c.apply(base).swim && !c.apply(base).ledge_grab);
        c.clear("portal");
        assert!(c.apply(base).swim && c.apply(base).ledge_grab);
        assert_eq!(AbilityContributions::default().apply(base), base);
    }

    #[test]
    fn counts_refill_on_growth_and_clamp_on_shrink() {
        assert_eq!(follow_count(0, 1, 2), 2);
        assert_eq!(follow_count(0, 2, 1), 0);
        assert_eq!(follow_count(2, 2, 1), 1);
        assert_eq!(follow_count(1, 1, 1), 1);
    }
}
