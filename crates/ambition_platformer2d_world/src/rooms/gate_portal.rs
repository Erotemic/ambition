//! Gate portals: the registry, and their phases ([`super::shutter`]).

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
use bevy_ecs::prelude::Resource;

use super::shutter::ShutterTimes;
#[cfg(doc)]
use super::shutter::ShutterPhase;

/// The boot and the shutdown of a portal: 8 frames of 80 ms each, the
/// `opening` and `closing` rows of `gate_portal_spritesheet`. Traversal
/// readiness is the portal's own ([`ShutterPhase::Open`]): its command only
/// asks for it.
pub const GATE_PORTAL_TIMES: ShutterTimes = ShutterTimes { open_s: 0.640, close_s: 0.640 };

/// One portal's authored configuration. Live phase is integrated separately in
/// [`GatePortalPhases`]. A game states its portals in its pack, by zone
/// ([`GATE_PORTALS_SCHEMA`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatePortalConfig {
    /// What commands this portal's boot / shutdown sequence.
    pub command: GatePortalCommand,
    /// LDtk display name of the portal sprite entity (NpcSpawn
    /// name). The visibility system matches this against
    /// `FeatureName` to hide the portal sprite when phase == Off.
    pub portal_sprite_name: String,
    /// LDtk display name of the ring sprite entity. Used by the
    /// ring-spin visual flourish during `Opening`.
    pub ring_sprite_name: String,
}

/// What commands a portal to boot and to shut down.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum GatePortalCommand {
    /// A save switch: the portal is on while `save.data().switch(id)` is.
    Switch(String),
    /// The gate network: the portal is on while a link holds its ring open
    /// (`GateNetworkState::holds_open`). Its zone is a ring of the network
    /// catalog, and the link decides where it leads.
    Dialed,
}

impl GatePortalCommand {
    /// The switch that commands the portal, if a switch does.
    pub fn switch_id(&self) -> Option<&str> {
        match self {
            Self::Switch(id) => Some(id),
            Self::Dialed => None,
        }
    }
}

/// Per-portal AUTHORED registry mapping `LoadingZone.id` → portal
/// configuration. `detect_room_transition_system` consults it before
/// recording a crossing: if the zone is a portal, traversal is allowed
/// only while the zone's phase (in [`GatePortalPhases`]) is `Open`. Empty by
/// default — populated by story-content plugins.
///
/// The portal's own live phase gates traversal; the switch only commands the
/// boot/shutdown sequence. Authored configuration therefore stays here while
/// live rollback state lives in [`GatePortalPhases`].
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct GatePortalRegistry {
    /// Private, so every claim goes through `try_register` and its conflict
    /// refusal. `BTreeMap`, like [`GatePortalPhases`], for deterministic key
    /// order for every reader.
    portals: std::collections::BTreeMap<String, GatePortalConfig>,
    /// The zones each content provider stated ([`Self::state`]), so a
    /// provider's next statement replaces exactly its own portals.
    stated: std::collections::BTreeMap<String, Vec<String>>,
}

/// A second, DIFFERENT portal claiming a zone that already has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatePortalConflict {
    pub zone_id: String,
    pub existing: GatePortalConfig,
    pub incoming: GatePortalConfig,
}

impl std::fmt::Display for GatePortalConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "loading zone `{}` already has a gate portal commanded by {:?}; \
             a second registration wants {:?}. One zone is one portal — \
             rename the zone or reuse the existing registration.",
            self.zone_id, self.existing.command, self.incoming.command
        )
    }
}

/// The authored FILE kind: a game's gate portals, by the loading zone each
/// one holds. The engine's schema registry registers it (the world crate
/// does not link the content pack).
pub const GATE_PORTALS_SCHEMA: &str = "gate_portals";

/// The content capability that interprets [`GATE_PORTALS_SCHEMA`].
pub const WORLD_CAPABILITY: &str = "world";

/// A pack's gate portals, by loading zone id.
pub type GatePortalRows = std::collections::BTreeMap<String, GatePortalConfig>;

/// Each portal row the runtime cannot use, named by its zone and field.
///
/// The visuals find a portal's props by name, across rooms, so two portals
/// that name one prop would draw each other's phase.
pub fn gate_portal_problems(rows: &GatePortalRows) -> Vec<String> {
    let mut problems = Vec::new();
    let mut props: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    for (zone, portal) in rows {
        if zone.trim().is_empty() {
            problems.push("a portal's zone id is empty".to_string());
        }
        if portal.command.switch_id().is_some_and(|id| id.trim().is_empty()) {
            problems.push(format!("`{zone}.command` names an empty switch"));
        }
        for (field, value) in [
            ("portal_sprite_name", &portal.portal_sprite_name),
            ("ring_sprite_name", &portal.ring_sprite_name),
        ] {
            if value.trim().is_empty() {
                problems.push(format!("`{zone}.{field}` is empty"));
            }
        }
        for (field, name) in [
            ("portal_sprite_name", &portal.portal_sprite_name),
            ("ring_sprite_name", &portal.ring_sprite_name),
        ] {
            if let Some(other) = props.insert(name.as_str(), zone.as_str()) {
                problems.push(format!(
                    "`{zone}.{field}` `{name}` is also a prop of `{other}`; each portal has its own props"
                ));
            }
        }
    }
    problems
}

impl GatePortalRegistry {
    /// State `provider`'s portals: they replace what it stated before, and a
    /// zone it no longer states is withdrawn. The registry remembers which
    /// zones are `provider`'s, so the provider keeps no list of its own. A
    /// zone another provider's portal holds is refused, and nothing changes.
    pub fn state(&mut self, provider: &str, rows: &GatePortalRows) -> Result<(), String> {
        let previous = self.stated.get(provider).cloned().unwrap_or_default();
        for zone in rows.keys() {
            if self.portals.contains_key(zone) && !previous.contains(zone) {
                return Err(format!("the gate portal zone `{zone}` is another provider's"));
            }
        }
        self.portals.retain(|zone, _| !previous.contains(zone));
        for (zone, portal) in rows {
            self.portals.insert(zone.clone(), portal.clone());
        }
        self.stated.insert(provider.to_string(), rows.keys().cloned().collect());
        Ok(())
    }

    /// Claim a loading zone for a portal. Refuse a conflicting second claim.
    ///
    /// A loading zone is a place, so two portals cannot both hold it. A second
    /// registration must not silently overwrite. Re-registering the same
    /// portal is idempotent, so a plugin install that runs twice is not an
    /// error.
    ///
    /// `ambition_registry_core::classify` decides the three cases, the same
    /// way `PlacementLoweringRegistry` does.
    pub fn try_register(
        &mut self,
        zone_id: impl Into<String>,
        switch_id: impl Into<String>,
        portal_sprite_name: impl Into<String>,
        ring_sprite_name: impl Into<String>,
    ) -> Result<ambition_registry_core::RegistrationOutcome, GatePortalConflict> {
        let zone_id = zone_id.into();
        let incoming = GatePortalConfig {
            command: GatePortalCommand::Switch(switch_id.into()),
            portal_sprite_name: portal_sprite_name.into(),
            ring_sprite_name: ring_sprite_name.into(),
        };
        match ambition_registry_core::classify(self.portals.get(&zone_id), &incoming) {
            ambition_registry_core::Classification::Idempotent => {
                Ok(ambition_registry_core::RegistrationOutcome::Idempotent)
            }
            ambition_registry_core::Classification::Conflict { existing } => {
                Err(GatePortalConflict {
                    zone_id,
                    existing: existing.clone(),
                    incoming,
                })
            }
            ambition_registry_core::Classification::New => {
                self.portals.insert(zone_id, incoming);
                Ok(ambition_registry_core::RegistrationOutcome::Inserted)
            }
        }
    }

    /// What commands the portal on `zone_id`, if it has one.
    pub fn command(&self, zone_id: &str) -> Option<&GatePortalCommand> {
        self.portals.get(zone_id).map(|portal| &portal.command)
    }

    pub fn is_portal(&self, zone_id: &str) -> bool {
        self.portals.contains_key(zone_id)
    }

    /// Whether a body can cross the loading zone `zone_id` now: a zone that
    /// is not a portal always lets a body through, and a portal only while
    /// its phase is `Open`. Each road that crosses a zone asks this (a player's
    /// press, an errand), so a body that no slot drives does not go through a
    /// portal that is shut for the player.
    pub fn lets_through(&self, phases: &GatePortalPhases, zone_id: &str) -> bool {
        !self.is_portal(zone_id) || phases.is_open(zone_id)
    }

    /// Every registered portal, for the tick and the visuals.
    ///
    /// Key order is deterministic (`BTreeMap`), so two runs of the same content
    /// iterate identically. Callers must still not depend on the order (see
    /// `world/rooms/systems.rs`).
    pub fn iter(&self) -> impl Iterator<Item = (&String, &GatePortalConfig)> {
        self.portals.iter()
    }
}

super::shutter::shutter_resources! {
    /// Every registered portal's live phase, by loading zone. It gates
    /// traversal, so it is authoritative rollback state.
    GatePortalPhases,
    /// The phase changes that live rooms' portals made.
    GatePortalPhasesInRooms
}

/// Owner label for this domain's rollback registrations. It is organizational,
/// not part of the schema fingerprint, and is reused by required-state checks.
pub const GATE_PORTAL_ROLLBACK_OWNER: &str = "ambition_platformer2d_world";

/// Install gate-portal rollback state through the domain-neutral
/// [`RollbackRegistrar`]. Registration uses a value projection so authoritative
/// phase timers participate in restore/desync checks. The registrar is generic
/// because its registration methods are not object-safe.
pub fn register_gate_portal_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.rollback_resource_clone_checksum::<GatePortalPhases>(
        GATE_PORTAL_ROLLBACK_OWNER,
        "resource.gate_portal_phases",
        "key-ordered phase/elapsed checksum projection",
        |phases| phases.checksum(),
    );
    registrar.rollback_resource_clone_checksum::<GatePortalPhasesInRooms>(
        GATE_PORTAL_ROLLBACK_OWNER,
        "resource.gate_portal_phases_in_rooms",
        "room-write log of replaced portal phases, write-ordered checksum projection",
        |log| log.checksum(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::shutter::ShutterPhase;

    /// A registrar that records what it was handed, and nothing else.
    ///
    /// It has no rollback backend and no `App`: the registration uses only the
    /// floor vocabulary, so a test in this crate can observe it.
    #[derive(Default)]
    struct CapturingRegistrar {
        calls: Vec<(&'static str, &'static str, &'static str, &'static str)>,
        checksums: Vec<Box<dyn std::any::Any>>,
    }

    impl RollbackRegistrar for CapturingRegistrar {
        fn rollback_resource_clone_checksum<T>(
            &mut self,
            owner: &'static str,
            name: &'static str,
            projection: &'static str,
            checksum: for<'a> fn(&'a T) -> u64,
        ) -> &mut Self
        where
            T: bevy_ecs::resource::Resource + Clone,
        {
            self.calls
                .push((owner, name, projection, std::any::type_name::<T>()));
            self.checksums.push(Box::new(checksum));
            self
        }
    }

    /// The registration must hand over the value projection, not a presence
    /// probe. `the_phase_projection_sees_the_elapsed_timer_and_the_variant`
    /// proves the projection is value-sensitive; this test proves the
    /// registration uses it. It pulls the registered checksum back out and
    /// feeds it diverging states.
    ///
    /// Asserts that the call happened (an empty `calls` fails) and that the
    /// registered function separates two states that differ only in
    /// `elapsed`.
    #[test]
    fn the_domain_registers_its_own_phase_state_with_the_value_projection() {
        let mut registrar = CapturingRegistrar::default();
        register_gate_portal_rollback_state(&mut registrar);

        assert_eq!(
            registrar.calls.len(),
            2,
            "the gate-portal domain registers its phases and their room-write log"
        );
        assert_eq!(registrar.calls[1].1, "resource.gate_portal_phases_in_rooms");
        let (owner, name, projection, type_name) = registrar.calls[0];
        assert_eq!(owner, GATE_PORTAL_ROLLBACK_OWNER);
        assert_eq!(
            name, "resource.gate_portal_phases",
            "the recorded schema name is wire-visible and must not drift when the \
             registration moves between crates"
        );
        assert_eq!(projection, "key-ordered phase/elapsed checksum projection");
        assert!(
            type_name.ends_with("GatePortalPhases"),
            "registered the wrong type: {type_name}"
        );

        let registered = registrar.checksums[0]
            .downcast_ref::<for<'a> fn(&'a GatePortalPhases) -> u64>()
            .copied()
            .expect("the registered checksum must project `GatePortalPhases` itself");

        let dt = 1.0 / 60.0;
        let opening = |elapsed: f32| {
            let mut phases = GatePortalPhases::default();
            *phases.phase_mut("gate.a") = ShutterPhase::Opening { elapsed };
            phases
        };
        let ahead = opening(4.0 * dt);
        let behind = opening(3.0 * dt);
        assert_eq!(
            registered(&ahead),
            ahead.checksum(),
            "the registration must hand over this domain's own projection"
        );
        assert_ne!(
            registered(&ahead),
            registered(&behind),
            "the REGISTERED projection must see the elapsed timer — a presence-only \
             probe passes coverage while restoring nothing of the value"
        );
    }
}

#[cfg(test)]
mod gate_portal_registry_tests {
    use super::*;

    fn config(switch: &str) -> (&str, &str, &str) {
        (switch, "portal_sprite", "ring_sprite")
    }

    /// The three answers, one test each, because they are three different
    /// decisions.
    #[test]
    fn a_fresh_zone_is_inserted() {
        let mut registry = GatePortalRegistry::default();
        let (s, p, r) = config("gate_switch");
        assert_eq!(
            registry.try_register("cove_gate", s, p, r),
            Ok(ambition_registry_core::RegistrationOutcome::Inserted)
        );
        assert!(registry.is_portal("cove_gate"));
    }

    /// A plugin whose install runs twice is not an error.
    #[test]
    fn the_same_portal_registered_twice_is_idempotent() {
        let mut registry = GatePortalRegistry::default();
        let (s, p, r) = config("gate_switch");
        registry.try_register("cove_gate", s, p, r).expect("first");
        assert_eq!(
            registry.try_register("cove_gate", s, p, r),
            Ok(ambition_registry_core::RegistrationOutcome::Idempotent)
        );
    }

    /// A conflicting claim is refused. A bare `insert` would silently drop the
    /// first portal.
    #[test]
    fn a_different_portal_may_not_take_a_zone_that_is_already_claimed() {
        let mut registry = GatePortalRegistry::default();
        let (s, p, r) = config("gate_switch");
        registry.try_register("cove_gate", s, p, r).expect("first");

        let refused = registry
            .try_register("cove_gate", "other_switch", p, r)
            .expect_err("a different portal on a claimed zone must be refused");
        assert_eq!(refused.existing.command.switch_id(), Some("gate_switch"));
        assert_eq!(refused.incoming.command.switch_id(), Some("other_switch"));

        // The registry is unchanged. A refusal that had already mutated would
        // be an overwrite, and a caller cannot check for that.
        assert!(registry
            .iter()
            .any(|(zone, held)| zone == "cove_gate" && held.command.switch_id() == Some("gate_switch")));
        assert_eq!(registry.iter().count(), 1);
    }

    fn row(switch: &str, portal: &str, ring: &str) -> GatePortalConfig {
        GatePortalConfig {
            command: GatePortalCommand::Switch(switch.into()),
            portal_sprite_name: portal.into(),
            ring_sprite_name: ring.into(),
        }
    }

    #[test]
    fn a_portal_row_the_runtime_cannot_use_is_named_by_its_zone_and_field() {
        let good = GatePortalRows::from([
            ("a_zone".to_string(), row("a_switch", "A Portal", "A Ring")),
            ("b_zone".to_string(), row("a_switch", "B Portal", "B Ring")),
        ]);
        assert!(gate_portal_problems(&good).is_empty(), "{:?}", gate_portal_problems(&good));
        let bad = GatePortalRows::from([
            ("a_zone".to_string(), row("", "A Portal", "A Ring")),
            ("b_zone".to_string(), row("a_switch", "A Portal", "B Ring")),
        ]);
        let problems = gate_portal_problems(&bad);
        assert!(problems.iter().any(|p| p.starts_with("`a_zone.command` names an empty switch")), "{problems:?}");
        assert!(
            problems.iter().any(|p| p.starts_with("`b_zone.portal_sprite_name` `A Portal` is also a prop of `a_zone`")),
            "{problems:?}"
        );
        assert_eq!(problems.len(), 2, "{problems:?}");
    }

    /// A reload restates one provider's portals, and refuses a zone another
    /// provider's portal holds without changing anything.
    #[test]
    fn a_restate_replaces_its_own_portals_and_no_other_providers() {
        let mut registry = GatePortalRegistry::default();
        registry.try_register("theirs", "s", "Their Portal", "Their Ring").unwrap();
        let first = GatePortalRows::from([
            ("ours".to_string(), row("s", "P", "R")),
            ("gone".to_string(), row("s", "P2", "R2")),
        ]);
        registry.state("game", &first).expect("new zones");
        let next = GatePortalRows::from([("ours".to_string(), row("t", "P", "R"))]);
        registry.state("game", &next).expect("its own zones");
        assert!(!registry.is_portal("gone") && registry.is_portal("theirs"));
        assert_eq!(registry.iter().find(|(zone, _)| *zone == "ours").unwrap().1.command.switch_id(), Some("t"));
        let before = registry.clone();
        let stolen = GatePortalRows::from([("theirs".to_string(), row("s", "X", "Y"))]);
        assert!(registry.state("game", &stolen).is_err());
        assert_eq!(registry, before, "a refused restate changes nothing");
    }
}
