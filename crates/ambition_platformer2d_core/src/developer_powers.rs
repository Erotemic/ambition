//! Developer powers (god mode): what the simulation does differently for a
//! developer playtesting the game.
//!
//! The simulation reads [`DeveloperPowers`]. The developer tools write a
//! proposal ([`ProposedDeveloperPowers`]) and raise this domain's mechanical
//! edit; [`publish_developer_powers`] copies the proposal into the value only
//! when the timeline's owner admits the edit. So a resimulated frame reads the
//! powers its timeline had, as for the damage policy.
//!
//! Each power is honoured by the domain that owns the mechanic (damage, mana,
//! door locks, boss phases). This crate names the powers only; it does not
//! implement them.

use crate::movement::{MechanicalDomain, MechanicalEditAdmission, PendingMechanicalEdits};

/// The developer powers that are on. All off by default: a composition that
/// installs no developer tools plays as a player plays.
#[derive(bevy_ecs::resource::Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeveloperPowers {
    /// A hit on a driven body is accepted and does nothing: no health lost,
    /// no knockback, no hazard respawn. The blast zone still takes it.
    pub undying: bool,
    /// A driven body's mana stays full.
    pub full_mana: bool,
    /// A hit from a driven body deals [`OVERWHELMING_DAMAGE`].
    pub overwhelming_damage: bool,
    /// A projectile from a driven body takes a boss at least to its next
    /// phase boundary (to death after its last phase).
    pub phase_skipping_shots: bool,
    /// Every locked door is used as if open, and every condition-gated lock
    /// wall stands open. The lock and the condition stay as they were, so a
    /// save made in god mode keeps the world's locks.
    pub open_locked_doors: bool,
    /// Every gate terminal lists every address, as if each were known. It
    /// sets no knowledge flag, so a save made in god mode keeps what the
    /// player learned.
    pub know_every_address: bool,
    /// A driven body has the lantern's light in a dark room without a
    /// lantern. The bag does not change.
    pub carry_light: bool,
    /// Every check of the bag passes as if it held one of every item: an
    /// item's verbs, the map items, and wearing an ability or form not
    /// owned (story mechanics SM0). The bag does not change.
    pub every_item: bool,
}

/// The damage of a hit from a driven body while
/// [`DeveloperPowers::overwhelming_damage`] is on. A health floor that a
/// body's owner holds (a boss staging its finish) still applies.
pub const OVERWHELMING_DAMAGE: i32 = 9_999;

impl DeveloperPowers {
    /// The damage a driven body's hit deals under these powers: `damage`
    /// unchanged, or [`OVERWHELMING_DAMAGE`]. An authored zero (a windbox)
    /// stays zero.
    pub fn outgoing_damage(self, damage: i32) -> i32 {
        if self.overwhelming_damage && damage > 0 {
            damage.max(OVERWHELMING_DAMAGE)
        } else {
            damage
        }
    }
}

/// The powers the developer tools ask for. The simulation does not read it.
#[derive(bevy_ecs::resource::Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProposedDeveloperPowers(pub DeveloperPowers);

/// The marker type that owns the developer-powers domain.
pub struct DeveloperPowersDomain;

/// This domain's key in [`PendingMechanicalEdits`].
pub fn developer_powers_domain() -> MechanicalDomain {
    MechanicalDomain::of::<DeveloperPowersDomain>("developer_powers")
}

/// Ask for `powers`. Raises the edit only when the ask changes.
pub fn propose_developer_powers(
    powers: DeveloperPowers,
    proposed: &mut ProposedDeveloperPowers,
    pending: &mut PendingMechanicalEdits,
) {
    if proposed.0 != powers {
        proposed.0 = powers;
        pending.propose(developer_powers_domain());
    }
}

/// Copy an admitted proposal into [`DeveloperPowers`]. This is its only writer.
/// Runs in `MechanicalEditSet::Publish`.
pub fn publish_developer_powers(
    proposed: bevy_ecs::system::Res<ProposedDeveloperPowers>,
    admission: Option<bevy_ecs::system::Res<MechanicalEditAdmission>>,
    mut pending: bevy_ecs::system::ResMut<PendingMechanicalEdits>,
    mut powers: bevy_ecs::system::ResMut<DeveloperPowers>,
) {
    if !pending.is_pending(developer_powers_domain()) {
        return;
    }
    if matches!(admission.as_deref(), Some(MechanicalEditAdmission::Refuse)) {
        return;
    }
    bevy_ecs::change_detection::DetectChangesMut::set_if_neq(&mut powers, proposed.0);
    pending.take(developer_powers_domain());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overwhelming_damage_keeps_an_authored_zero() {
        let on = DeveloperPowers { overwhelming_damage: true, ..Default::default() };
        assert_eq!(on.outgoing_damage(0), 0);
        assert_eq!(on.outgoing_damage(3), OVERWHELMING_DAMAGE);
        assert_eq!(DeveloperPowers::default().outgoing_damage(3), 3);
    }

    #[test]
    fn a_refused_edit_waits_and_publishes_when_admitted() {
        use bevy_ecs::prelude::*;
        let mut world = World::new();
        world.init_resource::<DeveloperPowers>();
        world.init_resource::<ProposedDeveloperPowers>();
        world.init_resource::<PendingMechanicalEdits>();
        world.insert_resource(MechanicalEditAdmission::Refuse);
        let undying = DeveloperPowers { undying: true, ..Default::default() };
        world.resource_scope(|world, mut proposed: Mut<ProposedDeveloperPowers>| {
            propose_developer_powers(undying, &mut proposed, &mut world.resource_mut::<PendingMechanicalEdits>());
        });
        let mut publish = IntoSystem::into_system(publish_developer_powers);
        publish.initialize(&mut world);
        publish.run((), &mut world).unwrap();
        assert_eq!(*world.resource::<DeveloperPowers>(), DeveloperPowers::default());
        world.insert_resource(MechanicalEditAdmission::Publish);
        publish.run((), &mut world).unwrap();
        assert_eq!(*world.resource::<DeveloperPowers>(), undying);
        assert!(!world.resource::<PendingMechanicalEdits>().any_pending());
    }
}
