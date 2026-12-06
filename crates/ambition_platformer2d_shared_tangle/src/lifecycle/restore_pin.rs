//! The pin step of a checkpoint restore: each domain pins its own inputs.
//!
//! A restore is accepted on one tick and applied at a commit several frames
//! later. What it will restore is read ONCE, at the acceptance, so that a
//! capture landing in between belongs to the next operation. The session pins
//! the lifecycle inputs and then runs [`CheckpointDomainPin`]: a domain that
//! takes part adds a system there which reads [`RestoreUnderPin`] and pins a
//! [`DomainRestoreInputs`] value. The session stores the pins in the accepted
//! operation, installs each as a resource for the duration of
//! [`CheckpointDomainApply`](super::CheckpointDomainApply), and asks each to
//! verify the world the commit left. It names no domain.
//!
//! The accepted operation stays the one store: a restore that is cancelled or
//! retired drops every domain's pin with it.

use std::any::Any;
use std::collections::BTreeMap;
use std::fmt::Debug;

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::{Resource, World};

use super::CheckpointRestoreInputs;

/// The schedule the session runs once when it accepts a checkpoint restore,
/// with [`RestoreUnderPin`] installed. A domain's system here reads live
/// state and writes only its pin.
///
/// ⛔ A PIN CHANGES NOTHING ELSE. The restore may still be cancelled, and a
/// cancelled restore leaves the world as it was.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckpointDomainPin;

/// What one domain pins for one accepted restore: the inputs its reducers in
/// [`CheckpointDomainApply`](super::CheckpointDomainApply) read as a resource.
pub trait DomainRestoreInputs: Resource + Clone + Debug + PartialEq {
    /// The domain's name: in a verification failure, and the order of the
    /// pins in the operation's checksum.
    const DOMAIN: &'static str;

    /// What two peers compare of these inputs.
    fn checksum(&self) -> u64;

    /// Whether the world the commit left holds what these inputs promised.
    /// The error is the sentence for the log.
    fn verify(&self, _world: &World) -> Result<(), String> {
        Ok(())
    }
}

trait ErasedInputs: Send + Sync + Debug {
    fn checksum(&self) -> u64;
    fn install(&self, world: &mut World);
    fn uninstall(&self, world: &mut World);
    fn verify(&self, world: &World) -> Result<(), String>;
    fn boxed(&self) -> Box<dyn ErasedInputs>;
    fn equals(&self, other: &dyn ErasedInputs) -> bool;
    fn as_any(&self) -> &dyn Any;
}

impl<T: DomainRestoreInputs> ErasedInputs for T {
    fn checksum(&self) -> u64 {
        DomainRestoreInputs::checksum(self)
    }
    fn install(&self, world: &mut World) {
        world.insert_resource(self.clone());
    }
    fn uninstall(&self, world: &mut World) {
        world.remove_resource::<T>();
    }
    fn verify(&self, world: &World) -> Result<(), String> {
        DomainRestoreInputs::verify(self, world)
    }
    fn boxed(&self) -> Box<dyn ErasedInputs> {
        Box::new(self.clone())
    }
    fn equals(&self, other: &dyn ErasedInputs) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The domains' pins of one accepted restore, by domain name.
///
/// ⚠ ABSENT IS NOT EMPTY. A domain that is not installed, or that does not
/// take part in this restore, pins nothing: its reducer then finds no inputs
/// and does nothing. An empty value would say "restore to nothing".
#[derive(Debug, Default)]
pub struct PinnedDomainInputs(BTreeMap<&'static str, Box<dyn ErasedInputs>>);

impl PinnedDomainInputs {
    /// Pin `inputs` for its domain. A second pin replaces the first.
    pub fn pin<T: DomainRestoreInputs>(&mut self, inputs: T) {
        self.0.insert(T::DOMAIN, Box::new(inputs));
    }

    /// These pins and `inputs`.
    pub fn with<T: DomainRestoreInputs>(mut self, inputs: T) -> Self {
        self.pin(inputs);
        self
    }

    /// The pin of `T`'s domain.
    pub fn get<T: DomainRestoreInputs>(&self) -> Option<&T> {
        self.0.get(T::DOMAIN).and_then(|inputs| inputs.as_any().downcast_ref())
    }

    /// Absent and empty are different answers, so the domain names take part.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.0.len() as u64);
        for (domain, inputs) in &self.0 {
            put_str(&mut bytes, domain);
            put_u64(&mut bytes, inputs.checksum());
        }
        checksum_bytes(&bytes)
    }

    /// Install each pin as its resource, for the duration of
    /// [`CheckpointDomainApply`](super::CheckpointDomainApply).
    pub fn install(&self, world: &mut World) {
        for inputs in self.0.values() {
            inputs.install(world);
        }
    }

    /// Remove what [`Self::install`] installed. Called on every path: an
    /// input left installed is a reducer anything can run as a restore.
    pub fn uninstall(&self, world: &mut World) {
        for inputs in self.0.values() {
            inputs.uninstall(world);
        }
    }

    /// The first domain whose pin the world does not hold, and why.
    pub fn verify(&self, world: &World) -> Result<(), (&'static str, String)> {
        self.0
            .iter()
            .try_for_each(|(domain, inputs)| inputs.verify(world).map_err(|why| (*domain, why)))
    }
}

impl Clone for PinnedDomainInputs {
    fn clone(&self) -> Self {
        Self(self.0.iter().map(|(domain, inputs)| (*domain, inputs.boxed())).collect())
    }
}

impl PartialEq for PinnedDomainInputs {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(domain, inputs)| {
                other.0.get(domain).is_some_and(|theirs| inputs.equals(theirs.as_ref()))
            })
    }
}

/// The restore being pinned. Present only while [`CheckpointDomainPin`] runs.
#[derive(Resource, Debug)]
pub struct RestoreUnderPin {
    /// The restore begins a new run (a New Game): a domain pins the values a
    /// run starts with, not its checkpoint's.
    pub fresh: bool,
    /// The lifecycle inputs the session pinned. A domain that owns objects
    /// the restore keeps where they are (those in a room it spares) corrects
    /// their rows here, so the room the restore rebuilds and its verification
    /// read one ledger. `None` in a composition with no lifecycle horizon.
    pub lifecycle: Option<CheckpointRestoreInputs>,
    domains: PinnedDomainInputs,
}

impl RestoreUnderPin {
    pub fn new(fresh: bool, lifecycle: Option<CheckpointRestoreInputs>) -> Self {
        Self { fresh, lifecycle, domains: PinnedDomainInputs::default() }
    }

    /// Pin `inputs` for its domain.
    pub fn pin<T: DomainRestoreInputs>(&mut self, inputs: T) {
        self.domains.pin(inputs);
    }

    /// What was pinned: the lifecycle inputs as the domains left them, and
    /// each domain's pin.
    pub fn into_pins(self) -> (Option<CheckpointRestoreInputs>, PinnedDomainInputs) {
        (self.lifecycle, self.domains)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Clone, Debug, PartialEq)]
    struct Coins(u32);

    impl DomainRestoreInputs for Coins {
        const DOMAIN: &'static str = "coins";
        fn checksum(&self) -> u64 {
            u64::from(self.0)
        }
        fn verify(&self, world: &World) -> Result<(), String> {
            match world.get_resource::<Purse>() {
                Some(purse) if purse.0 != self.0 => Err(format!("the purse holds {}", purse.0)),
                _ => Ok(()),
            }
        }
    }

    #[derive(Resource)]
    struct Purse(u32);

    #[test]
    fn a_pin_is_compared_installed_and_verified_as_its_domain() {
        let pins = PinnedDomainInputs::default().with(Coins(3));
        assert_eq!(pins.get::<Coins>(), Some(&Coins(3)));
        assert_eq!(pins, pins.clone());
        assert_ne!(pins, PinnedDomainInputs::default().with(Coins(4)));
        // Absent is not empty: a peer with no pin does not agree with one
        // whose pin folds to zero.
        assert_ne!(PinnedDomainInputs::default().checksum(), PinnedDomainInputs::default().with(Coins(0)).checksum());

        let mut world = World::new();
        pins.install(&mut world);
        assert_eq!(world.resource::<Coins>(), &Coins(3));
        pins.uninstall(&mut world);
        assert!(!world.contains_resource::<Coins>());

        world.insert_resource(Purse(3));
        assert_eq!(pins.verify(&world), Ok(()));
        world.insert_resource(Purse(5));
        assert_eq!(pins.verify(&world), Err(("coins", "the purse holds 5".to_string())));
    }
}
