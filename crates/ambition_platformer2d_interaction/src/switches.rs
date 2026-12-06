//! Switches: the typed `switch:<id>:<action>:<target>` payload a placed
//! switch carries ([`SwitchActivation`], parsed once at spawn), the queue of
//! presses, their one drain and what each resolved to. Every game's rooms
//! press switches, so this is the core's; a domain reads the resolved
//! activations for the actions that are its own.
//!
//! The switch-arming gate for encounters: `EncounterSwitchIndex` is rebuilt each
//! frame from `SwitchFeature` and the save's switch map and answers
//! `encounter_armed(id)` (semantics: off/red switch arms, green/on disables,
//! unlinked = always armed, any one off switch arms a multi-switch fight).
//! ⭐ COMPLETION IS THE SAME RULE READ BACKWARDS: `switch_ids_for_encounter`
//! returns EVERY linked switch so the clear path greens all of them, because
//! "any red arms" can only be satisfied by leaving none red.
//! `SwitchActivationQueue` is the per-frame FIFO of activations the encounter
//! tick drains to apply resets.

use bevy::prelude::Resource;

/// One activation request from a switch interaction.
///
/// Built once when an LDtk `Switch` entity is converted into an
/// `ambition_interaction::Interactable` payload and spawned through
/// the host crate's switch feature component. The encounter pipeline, switch
/// activation queue, and switch index all consume the typed fields
/// directly — only the engine-side `InteractionKind::Custom(String)`
/// boundary still carries the wire format.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SwitchActivation {
    pub id: String,
    pub action: String,
    pub target_encounter: String,
}

impl SwitchActivation {
    /// Parse the `Custom("switch:<id>:<action>:<target>")` payload
    /// produced by `entity_to_runtime` for `Switch` LDtk entities.
    ///
    /// Called exactly once per switch — at LDtk-to-ECS spawn — so
    /// downstream systems can read the typed fields without re-parsing
    /// the wire format every frame.
    pub fn parse_custom(payload: &str) -> Option<Self> {
        // The target is the rest of the payload: a construction identity can
        // hold the separator.
        let mut parts = payload.splitn(4, ':');
        if parts.next()? != "switch" {
            return None;
        }
        let id = parts.next()?.to_string();
        let action = parts.next()?.to_string();
        let target_encounter = parts.next().unwrap_or("").to_string();
        Some(Self {
            id,
            action,
            target_encounter,
        })
    }

    /// Inverse of [`Self::parse_custom`]. Used by the LDtk converter to
    /// keep the engine-boundary string format in sync with the typed
    /// fields and by tests that round-trip through the payload form.
    pub fn to_custom_payload(&self) -> String {
        format!(
            "switch:{}:{}:{}",
            self.id, self.action, self.target_encounter
        )
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;

    #[test]
    fn switch_activation_round_trips_through_the_custom_payload() {
        let s = SwitchActivation {
            id: "gate_a".into(),
            action: "open".into(),
            target_encounter: "goblin_encounter".into(),
        };
        assert_eq!(
            SwitchActivation::parse_custom(&s.to_custom_payload()),
            Some(s)
        );
    }

    #[test]
    fn parse_custom_allows_an_empty_target() {
        let parsed = SwitchActivation::parse_custom("switch:gate_a:open").unwrap();
        assert_eq!(parsed.id, "gate_a");
        assert_eq!(parsed.action, "open");
        assert_eq!(parsed.target_encounter, "");
    }

    #[test]
    fn parse_custom_rejects_non_switch_and_truncated_payloads() {
        assert_eq!(SwitchActivation::parse_custom("door:gate_a:open:x"), None);
        assert_eq!(SwitchActivation::parse_custom("switch:gate_a"), None);
        assert_eq!(SwitchActivation::parse_custom(""), None);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncounterSwitchLink {
    pub switch_id: String,
    pub target_encounter: String,
    pub on: bool,
}

/// Cached ECS switch state used by the encounter state machine.
///
/// Rebuilt each frame from `SwitchFeature` and the save's switch map.
#[derive(Resource, Default, Clone, Debug)]
pub struct EncounterSwitchIndex {
    pub links: Vec<EncounterSwitchLink>,
}

impl EncounterSwitchIndex {
    /// Whether `encounter_id` is armed. Off/red switches arm their target;
    /// no linked switch means the encounter is always armed.
    pub fn encounter_armed(&self, encounter_id: &str) -> bool {
        let mut found = false;
        for link in &self.links {
            if link.target_encounter != encounter_id {
                continue;
            }
            found = true;
            if !link.on {
                return true;
            }
        }
        !found
    }

    /// EVERY switch id linked to an encounter, in link order — the auto-green
    /// clear path greens all of them.
    ///
    /// ⛔ THIS RETURNED ONLY THE FIRST UNTIL 2026-09-03, AND THE PAIR WAS
    /// INCOHERENT. [`Self::encounter_armed`] arms on ANY red link, so with two
    /// switches on one encounter, completion greened the first, the second
    /// stayed red, `encounter_armed` stayed true, and the driver's *"a terminal
    /// encounter still armed is reset and started again"* re-armed the fight
    /// under a player still standing in the trigger. Greening one switch could
    /// never satisfy a rule that asks about all of them.
    ///
    /// ⇒ The two halves now share one policy, and it is the arming rule's:
    /// **all green disarms, any red arms.** The alternative — a single
    /// controlling switch — would have meant changing `encounter_armed` instead,
    /// and that rule is the authored one, tested by
    /// `any_off_switch_arms_a_multi_switch_encounter`.
    ///
    /// ⚠ No authored room links two switches to one encounter today, so this
    /// was a latent defect in a supported API rather than a shipped bug. It is
    /// fixed here because the arming side already promises the behaviour.
    pub fn switch_ids_for_encounter(&self, encounter_id: &str) -> Vec<String> {
        self.links
            .iter()
            .filter(|link| link.target_encounter == encounter_id)
            .map(|link| link.switch_id.clone())
            .collect()
    }
}

// ⛔ `rebuild_encounter_switch_index` DID NOT COME WITH THESE TYPES, and the
// reason is the only interesting thing about this move: it reads a switch's
// `FeatureId`, which belongs to `ambition_combat`, and this crate does not
// depend on combat. Taking the system would have bought a dependency edge to
// carry one field read. It stays where the vocabulary it reads lives — see
// `ambition_encounter_features/src/switch_index.rs`.

/// FIFO queue of switch activations produced by the feature systems each frame.
/// The encounter system drains it and applies the matching reset.
///
/// NOT actually drained within the producing frame: the producer runs in
/// `Platformer2dSimulationPhase::GameplayEffects` and the consumer in `EncounterSimulation`,
/// which is ordered EARLIER — so an activation pushed on frame N is applied on
/// frame N+1 and the queue is live state at a rollback save boundary. `Clone`
/// (and its rollback registration) exist for exactly that reason: without them
/// a rewind keeps predicted activations and resimulation pushes them again,
/// double-applying an encounter reset.
///
/// A component of the session root (C03): a press queued in one session is
/// never delivered into another, because a new root starts with an empty queue.
#[derive(bevy::prelude::Component, Default, Clone)]
pub struct SwitchActivationQueue(pub Vec<QueuedSwitchActivation>);

impl From<SwitchActivation> for QueuedSwitchActivation {
    /// A press in the sole live room.
    fn from(activation: SwitchActivation) -> Self {
        Self { activation, room: None, subject: None }
    }
}

/// One press waiting for the drain: what the switch asks for, and the live
/// room the switch is in (OW1 cut 7c). An activation that names no
/// encounter targets its own room's, so the room must reach the drain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedSwitchActivation {
    /// The actor that activated the switch. None for an automatic activation.
    pub subject: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    pub activation: SwitchActivation,
    /// `None`: the sole live room.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

impl SwitchActivationQueue {
    /// Canonical projection for the session checksum: length, then each entry
    /// in queue order.
    ///
    /// ORDER IS PART OF THE VALUE — this is a queue, and two peers holding the
    /// same activations in a different order have diverged.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let Self(entries) = self;
        let mut bytes = Vec::new();
        put_u64(&mut bytes, entries.len() as u64);
        for entry in entries {
            // Destructured so a new field on an activation must be answered for
            // here rather than silently escaping the checksum.
            let QueuedSwitchActivation {
                activation:
                    SwitchActivation {
                        id,
                        action,
                        target_encounter,
                    },
                room,
                subject,
            } = entry;
            ambition_platformer2d_core::snapshot::put_bool(&mut bytes, subject.is_some());
            if let Some(subject) = subject { subject.write_peer_stable_into(&mut bytes); }
            put_str(&mut bytes, id);
            put_str(&mut bytes, action);
            put_str(&mut bytes, target_encounter);
            put_u64(&mut bytes, room.map_or(u64::MAX, |room| u64::from(room.ordinal())));
        }
        checksum_bytes(&bytes)
    }
}

#[cfg(test)]
mod queue_checksum_tests {
    use super::{QueuedSwitchActivation, SwitchActivation, SwitchActivationQueue};

    fn activation(id: &str) -> QueuedSwitchActivation {
        SwitchActivation {
            id: id.into(),
            action: "reset".into(),
            target_encounter: "boss".into(),
        }
        .into()
    }

    /// ⭐ The case the type's doc comment is about: a resimulation that pushes an
    /// activation again must not hash like one that did not.
    #[test]
    fn a_duplicated_activation_moves_the_checksum() {
        let one = SwitchActivationQueue(vec![activation("a")]);
        let twice = SwitchActivationQueue(vec![activation("a"), activation("a")]);
        assert_ne!(one.checksum(), twice.checksum());
    }

    /// A queue's ORDER is part of its value.
    #[test]
    fn reordering_the_queue_moves_the_checksum() {
        let ab = SwitchActivationQueue(vec![activation("a"), activation("b")]);
        let ba = SwitchActivationQueue(vec![activation("b"), activation("a")]);
        assert_ne!(ab.checksum(), ba.checksum());
    }

    /// OW1 cut 7c: the room is part of the value. Two peers that queued one
    /// press for two live rooms have diverged.
    #[test]
    fn the_room_of_an_activation_moves_the_checksum() {
        let first = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION;
        let in_room = |room| {
            SwitchActivationQueue(vec![QueuedSwitchActivation {
                room,
                ..activation("a")
            }])
        };
        assert_ne!(in_room(Some(first)).checksum(), in_room(Some(first.next())).checksum());
        assert_ne!(in_room(None).checksum(), in_room(Some(first)).checksum());
    }

    /// ⛔ And the arm that catches a checksum that can never agree.
    #[test]
    fn equal_queues_agree() {
        let a = SwitchActivationQueue(vec![activation("a"), activation("b")]);
        let b = SwitchActivationQueue(vec![activation("a"), activation("b")]);
        assert_eq!(a.checksum(), b.checksum());
    }
}

#[cfg(test)]
mod switch_index_tests {
    //! Encounter arming from switch state. The authored semantics are
    //! "red (off) = armed, green (on) = disabled", an unlinked encounter
    //! is always armed, and any single off switch arms a multi-switch
    //! encounter. This is the gate the encounter state machine reads.
    use super::*;

    fn link(switch: &str, target: &str, on: bool) -> EncounterSwitchLink {
        EncounterSwitchLink {
            switch_id: switch.into(),
            target_encounter: target.into(),
            on,
        }
    }
    fn index(links: Vec<EncounterSwitchLink>) -> EncounterSwitchIndex {
        EncounterSwitchIndex { links }
    }

    #[test]
    fn unlinked_encounter_is_always_armed() {
        assert!(
            EncounterSwitchIndex::default().encounter_armed("anything"),
            "no linked switch -> always armed"
        );
    }

    #[test]
    fn off_switch_arms_on_switch_disarms() {
        assert!(index(vec![link("s", "enc", false)]).encounter_armed("enc"));
        assert!(!index(vec![link("s", "enc", true)]).encounter_armed("enc"));
    }

    #[test]
    fn any_off_switch_arms_a_multi_switch_encounter() {
        assert!(
            index(vec![link("a", "enc", true), link("b", "enc", false)]).encounter_armed("enc"),
            "one red switch is enough to arm"
        );
        assert!(
            !index(vec![link("a", "enc", true), link("b", "enc", true)]).encounter_armed("enc"),
            "all green -> disabled"
        );
    }

    #[test]
    fn links_for_other_encounters_are_ignored() {
        // An ON switch targeting a different encounter leaves "enc" unlinked -> armed.
        assert!(index(vec![link("s", "other", true)]).encounter_armed("enc"));
    }

    #[test]
    fn switch_ids_for_encounter_returns_every_link_not_the_first() {
        let idx = index(vec![link("a", "enc", true), link("b", "enc", false)]);
        assert_eq!(idx.switch_ids_for_encounter("enc"), vec!["a", "b"]);
        assert!(idx.switch_ids_for_encounter("missing").is_empty());
    }

    /// ⛔ THE TWO HALVES MUST AGREE, IN BOTH DIRECTIONS. Arming asks about every
    /// link; the clear path must therefore green every link, or a completed
    /// encounter stays armed and the driver restarts it under the player.
    #[test]
    fn greening_every_linked_switch_disarms_and_one_red_re_arms() {
        let ids = index(vec![link("a", "enc", false), link("b", "enc", false)])
            .switch_ids_for_encounter("enc");
        assert_eq!(ids, vec!["a", "b"], "the clear path must see BOTH switches");

        // Complete: the adapter greens every id the accessor returned.
        let after_clear = index(ids.iter().map(|id| link(id, "enc", true)).collect());
        assert!(
            !after_clear.encounter_armed("enc"),
            "greening every linked switch must DISARM — this is the bug: \
             greening only the first left `enc` armed and the driver re-started it"
        );

        // And the arming rule still bites the moment one goes back to red.
        let one_re_armed = index(vec![link("a", "enc", true), link("b", "enc", false)]);
        assert!(
            one_re_armed.encounter_armed("enc"),
            "one red switch must re-arm, or a multi-switch fight could never be replayed"
        );
    }
}

use ambition_platformer2d_core as ae;
use bevy::prelude::{Component, Message};

/// The save flag that records this switch was used.
///
/// ⭐ IT WAS SPELLED IN TWO CRATES. `ambition_encounter_features` writes it when a
/// switch resolves; `ambition_content`'s `content_validation` rebuilt the same id
/// from the authored `id` field to enumerate which flags the content can set. The
/// validator's model of the runtime is only as good as those two literals
/// agreeing, and a rename on either side leaves it describing a flag nobody writes
/// while both crates' tests stay green.
///
/// ⚠ A THIRD SPELLING IS AUTHORED CONTENT AND STAYS THAT WAY:
/// `ambition_content/src/intro/route_state.rs` names
/// `switch_gate_official_report_used` in a const table of (trigger, target) flag
/// pairs. That is a deliberate restatement — the table IS the authored chain, and
/// a `const` cannot call a function — so the risk is stated rather than removed:
/// rename this convention and that chain stops firing silently.
pub fn switch_used_flag(switch_id: &str) -> String {
    format!("switch_{switch_id}_used")
}

#[derive(Component, Clone, Debug, PartialEq, Eq)]
#[require(crate::ActivationState)]
pub struct SwitchFeature {
    pub activation: SwitchActivation,
}

impl SwitchFeature {
    pub fn new(activation: SwitchActivation) -> Self {
        Self { activation }
    }
}


/// A Switch interactable was activated. Carries the parsed
/// [`SwitchActivation`] directly — the `switch:<id>:<action>:<target>` wire
/// string lives only at the engine `InteractionKind::Custom` boundary.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SwitchActivated {
    /// The actor that activated the switch. None for an automatic activation.
    pub subject: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    pub activation: SwitchActivation,
    pub pos: ae::Vec2,
    /// The live room the switch is in (OW1 cut 7b). Two live rooms can hold
    /// switches with one id, so a reader that looks up what a switch authored
    /// asks the switch's own room. `None`: the sole live room.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// What a switch activation ASKS FOR, as a value rather than a string.
///
/// ⛔ THE STRING WAS WHY AN UNKNOWN ACTION WAS SILENTLY A NO-OP. The drained
/// activation carries `action: String`, and the single consumer matched it three
/// ways — `== "FlipGravity"`, `strip_prefix("SetGravity")`, then
/// `!matches!(.., "ResetEncounter") { continue }`. Anything else fell through the
/// last guard and did nothing, with no warning and no test that could notice.
/// Parsing once into this enum makes an unhandled kind visible at the parse
/// site instead of invisible at the end of a chain of guards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchAction {
    /// Report native activation without a persisted latch or another built-in action.
    Activate,
    /// Invert ambient gravity.
    FlipGravity,
    /// Set ambient gravity to a cardinal face. The token is the authored
    /// suffix — `Down`, `Up`, `Left`, `Right` — and an unrecognised one means
    /// `Down`, which is the behaviour the string road had.
    SetGravity(GravityFace),
    /// Re-arm or clear an encounter.
    ResetEncounter,
    /// Toggle the switch's persisted state and do nothing else: a lever the
    /// world remembers. Authored as `ToggleFlag`; the flag is the switch's own
    /// entry in the save, which the room reads when it is built again.
    ToggleFlag,
    /// A boss's LIFE, shown and set by a switch (the Hall of Bosses' switches
    /// by its doors, Jon 2026-10-06). The switch stores nothing: it is ON while
    /// the boss its `target_encounter` names (a placement id) is not recorded
    /// defeated. A press asks for the other state: a dead boss revives, a
    /// living one dies on the spot ("If the boss is loaded in the simulation
    /// and the boss-alive switch goes red, it brings the boss health to zero
    /// and kills it immediately, otherwise ... it just marks the boss as
    /// dead"). The boss domain carries it out (`apply_boss_life_switches`).
    BossLife,
    /// A gate network terminal: the press opens the terminal of the ring the
    /// network catalog names for this switch id. The switch stores nothing.
    GateTerminal,
    /// Send the switch-called lift its target names (a moving platform's id
    /// in the switch's own live room) to the stop it is not at. The switch
    /// stores nothing; the platform domain moves the lift.
    MoveLift,
    /// Open or shut the scripted door its target names (a mechanism door's
    /// id in the switch's own live room). The switch stores nothing; the door
    /// keeps whether it is open. `if_clear` (authored `ToggleDoorIfClear`):
    /// the door shuts only when no body is in its space (W4).
    ToggleDoor { if_clear: bool },
    /// Lock the key locks again (door locks): those on the zones its target
    /// names (comma-separated), or, with no target, every key lock in the
    /// switch's own live room. Each closes and wants its key again. The
    /// switch stores nothing.
    ResetDoorLocks,
    /// Authored but not a kind this engine acts on. Carried rather than dropped
    /// so a consumer can report it; the string road could not tell this apart
    /// from a handled action that did nothing.
    Unhandled(String),
}

/// The cardinal faces `SetGravity<Face>` can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityFace {
    Down,
    Up,
    Left,
    Right,
}

impl GravityFace {
    /// The unit direction this face makes "down".
    pub fn direction(self) -> [f32; 2] {
        match self {
            Self::Up => [0.0, -1.0],
            Self::Left => [-1.0, 0.0],
            Self::Right => [1.0, 0.0],
            Self::Down => [0.0, 1.0],
        }
    }
}

impl SwitchAction {
    /// Whether the switch is drawn as a switch. A gate terminal is not: the
    /// console it stands on is its art (Jon, 2026-10-24).
    pub fn draws_a_switch(&self) -> bool {
        !matches!(self, Self::GateTerminal)
    }

    /// Classify an authored action string.
    pub fn parse(action: &str) -> Self {
        if action == "Activate" { return Self::Activate; }
        if action == "FlipGravity" {
            return Self::FlipGravity;
        }
        if let Some(face) = action.strip_prefix("SetGravity") {
            return Self::SetGravity(match face {
                "Up" => GravityFace::Up,
                "Left" => GravityFace::Left,
                "Right" => GravityFace::Right,
                // `Down` and anything else: the string road's own fallback.
                _ => GravityFace::Down,
            });
        }
        if action == "ResetEncounter" {
            return Self::ResetEncounter;
        }
        if action == "ToggleFlag" {
            return Self::ToggleFlag;
        }
        if action == "BossLife" {
            return Self::BossLife;
        }
        if action == "GateTerminal" {
            return Self::GateTerminal;
        }
        if action == "MoveLift" {
            return Self::MoveLift;
        }
        if action == "ToggleDoor" {
            return Self::ToggleDoor { if_clear: false };
        }
        if action == "ToggleDoorIfClear" {
            return Self::ToggleDoor { if_clear: true };
        }
        if action == "ResetDoorLocks" {
            return Self::ResetDoorLocks;
        }
        Self::Unhandled(action.to_string())
    }
}

/// What a [`SwitchAction::BossLife`] switch shows: ON while the boss
/// placement `target` is not recorded defeated. `None` for a switch that names
/// no boss.
pub fn boss_life_switch_on(
    save: &ambition_persistence::save_data::AmbitionGameSaveData,
    target: &str,
) -> Option<bool> {
    (!target.is_empty()).then(|| {
        !save.boss_is_cleared(target)
    })
}

/// One activation, resolved: what was pressed, what it asks for, and — for the
/// kinds that toggle — the switch's value AFTER the toggle.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedSwitchActivation {
    /// The actor that activated the switch. None for an automatic activation.
    pub subject: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    /// The switch's authored id.
    pub id: String,
    /// What it asks for, parsed once.
    pub action: SwitchAction,
    /// The encounter this activation targets, empty for "the active room's".
    pub target_encounter: String,
    /// The live room the switch is in (OW1 cut 7c); `None`: the sole live
    /// room. An activation with no named encounter targets this room's.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    /// The persisted switch value AFTER this tick's toggle.
    ///
    /// ⛔ CARRIED, NOT RE-DERIVED. Every consumer that used to ask
    /// `save.switch(id)` for itself would read a value that depends on whether
    /// it ran before or after the writer. The drain toggles once and publishes
    /// the result, so "is it on now" is the same answer for everyone.
    pub on: bool,
}

impl ResolvedSwitchActivation {
    /// The encounter this activation targets: the one it names, else the one
    /// authored in the active room. `encounters` yields `(id, room_id)`.
    pub fn target_encounter_in<'a>(
        &'a self,
        active_room: &str,
        encounters: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Option<&'a str> {
        if !self.target_encounter.is_empty() {
            return Some(&self.target_encounter);
        }
        encounters
            .into_iter()
            .find_map(|(id, room_id)| (room_id == active_room).then_some(id))
    }
}

/// This tick's activations, resolved — the switch domain's published answer to
/// *"what did the player just press?"*.
///
/// ⚠ REPLACED each tick, never appended: an activation acted on twice is an
/// encounter reset applied twice, which is the defect
/// [`SwitchActivationQueue`]'s rollback registration exists to prevent.
#[derive(bevy::prelude::Resource, Default, Clone, Debug)]
pub struct ResolvedSwitchActivations(pub Vec<ResolvedSwitchActivation>);

/// The save switches presses wrote within the rewind horizon, each with its
/// room, its tick and the value it replaced (ISL-2d). The save is shared by
/// rooms and a replay presses the switch again, so a toggle the rewind kept
/// would be toggled back. Bookkeeping for a rewind, not a fact.
#[derive(Resource, Clone, Debug, Default)]
pub struct SwitchPressesInRooms {
    writes: Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, String, bool)>,
}

impl SwitchPressesInRooms {
    fn record(&mut self, written: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, id: &str, replaced: bool) {
        self.writes.retain(|(write, ..)| !write.beyond_the_horizon(written.tick));
        self.writes.push((written, id.to_owned(), replaced));
    }

    /// Entity-free value projection, in write order.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_bool, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.writes.len() as u64);
        for (written, id, replaced) in &self.writes {
            put_u64(&mut bytes, u64::from(written.room.ordinal()));
            put_u64(&mut bytes, written.tick);
            put_str(&mut bytes, id);
            put_bool(&mut bytes, *replaced);
        }
        checksum_bytes(&bytes)
    }
}

/// The room retractor: `room` rewinds to `saved_at`, so the switches its
/// presses wrote after that tick are put back, newest first.
pub fn retract_room_switch_presses(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    let Some(log) = world.get_resource_mut::<SwitchPressesInRooms>() else {
        return;
    };
    let taken = ambition_platformer2d_shared_tangle::lifecycle::take_rewound(
        log.map_unchanged(|log| &mut log.writes), room, saved_at, |(write, ..)| *write);
    if taken.is_empty() {
        return;
    }
    let Some(mut save) = world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>() else {
        return;
    };
    for (_, id, replaced) in taken {
        save.data_mut().set_switch(&id, replaced);
    }
}

/// The set [`drain_switch_activations`] runs in.
///
/// Consumers of [`ResolvedSwitchActivations`] order `.after()` this rather than
/// against the function, so the drain can move without every reactor moving.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SwitchActivationDrained;

/// Run condition of [`drain_switch_activations`]: an activation waits in the
/// queue, or last tick's resolved list is still to clear. With neither, the
/// drain would leave both as they are; it cleared the list each tick, so the
/// list read as changed each tick.
pub fn an_activation_is_queued_or_resolved(
    queue: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<SwitchActivationQueue>>,
    resolved: bevy::prelude::Res<ResolvedSwitchActivations>,
) -> bool {
    queue.is_some_and(|queue| !queue.0.is_empty()) || !resolved.0.is_empty()
}

/// THE drain. One system takes the queue, parses each action, performs the
/// persisted toggle, and publishes the result.
///
/// ⛔ **ONE ORDERED DRAIN, AND ONE AUTHOR FOR THE TOGGLE.** Order is part of the
/// queue's value — [`SwitchActivationQueue::checksum`] says so, and the queue is
/// rollback-registered because a rewind that re-pushes predicted activations
/// double-applies a reset. Four consumers each draining what interests them
/// would race that order and each would need its own toggle; this drains once,
/// in queue order, and every consumer reads [`ResolvedSwitchActivations`].
pub fn drain_switch_activations(
    mut queue: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<SwitchActivationQueue>,
    mut resolved: bevy::prelude::ResMut<ResolvedSwitchActivations>,
    mut save: bevy::prelude::ResMut<ambition_persistence::save::AmbitionGameSave>,
    // Each press's write, with its room and tick, for a rewind of the room.
    mut presses: Option<bevy::prelude::ResMut<SwitchPressesInRooms>>,
    tick: Option<bevy::prelude::Res<ambition_time::SimTick>>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    resolved.0.clear();
    if queue.0.is_empty() {
        return;
    }
    for QueuedSwitchActivation { activation, room, subject } in std::mem::take(&mut queue.0) {
        let action = SwitchAction::parse(&activation.action);
        if matches!(action, SwitchAction::ResetEncounter | SwitchAction::ToggleFlag | SwitchAction::FlipGravity | SwitchAction::SetGravity(_)) {
            if let (Some(presses), Some(room), Some(tick)) =
                (presses.as_deref_mut(), room.or_else(|| live.sole()), tick.as_deref())
            {
                let written = ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 };
                presses.record(written, &activation.id, save.data().switch(&activation.id));
            }
        }
        // THIS ROAD'S persisted write, in its one place: three arms of one
        // match, so an action's meaning and its durable consequence cannot
        // drift apart. `ResetEncounter` TOGGLES; the gravity kinds latch ON so
        // their sprite reads engaged; an unhandled action must not touch
        // persisted state at all.
        //
        // ⛔⛔ IT IS NOT THE ONLY WRITER OF THE `switches` SAVE FAMILY:
        // `encounter_features`'s `apply_wave_encounter_effects` greens every
        // switch of a completed encounter. But it is the only writer PER PRESS.
        // The falling-sand room used to re-write its four spout switches (authored
        // `ResetEncounter`, so this arm had already toggled them) from a spout
        // copy of its own; the room now reads the save instead, and
        // `a_spout_switch_toggles_once_per_press_and_the_switch_shows_it` pins it.
        let on = match &action {
            SwitchAction::ResetEncounter | SwitchAction::ToggleFlag => {
                let next = !save.data().switch(&activation.id);
                save.data_mut().set_switch(&activation.id, next);
                next
            }
            SwitchAction::FlipGravity => {
                let next = !save.data().switch(&activation.id);
                save.data_mut().set_switch(&activation.id, next);
                next
            }
            SwitchAction::SetGravity(_) => {
                save.data_mut().set_switch(&activation.id, true);
                true
            }
            // The boss's record is the switch's state, and the boss domain
            // writes it (`apply_boss_life_switches`, ordered after this drain):
            // this publishes the state the press asks for, ON = alive.
            SwitchAction::BossLife => {
                boss_life_switch_on(save.data(), &activation.target_encounter)
                    .map(|alive| !alive)
                    .unwrap_or(false)
            }
            SwitchAction::Activate
            | SwitchAction::GateTerminal
            | SwitchAction::MoveLift
            | SwitchAction::ToggleDoor { .. }
            | SwitchAction::ResetDoorLocks
            | SwitchAction::Unhandled(_) => save.data().switch(&activation.id),
        };
        resolved.0.push(ResolvedSwitchActivation {
            subject,
            id: activation.id,
            action,
            target_encounter: activation.target_encounter,
            room,
            on,
        });
    }
}

#[cfg(test)]
mod one_drain_one_author {
    use super::*;
    use ambition_persistence::save::AmbitionGameSave;
    use bevy::prelude::*;

    fn app_with(activations: Vec<SwitchActivation>) -> App {
        let mut app = App::new();
        app.insert_resource(AmbitionGameSave::default());
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            SwitchActivationQueue(activations.into_iter().map(Into::into).collect()),
        );
        app.init_resource::<ResolvedSwitchActivations>();
        app.add_systems(Update, drain_switch_activations);
        app
    }

    /// The drain runs while an activation waits or the resolved list holds
    /// one, so last tick's activation is cleared; then, idle, it writes
    /// nothing.
    #[test]
    fn a_resolved_activation_is_cleared_and_then_the_drain_rests() {
        use bevy::ecs::change_detection::DetectChanges as _;
        let mut app = App::new();
        app.insert_resource(AmbitionGameSave::default());
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            SwitchActivationQueue(vec![activation("lever", "toggle_flag").into()]),
        );
        app.init_resource::<ResolvedSwitchActivations>();
        app.add_systems(Update, drain_switch_activations.run_if(an_activation_is_queued_or_resolved));
        app.update();
        assert_eq!(app.world().resource::<ResolvedSwitchActivations>().0.len(), 1, "the premise: one resolved");
        app.update();
        assert!(app.world().resource::<ResolvedSwitchActivations>().0.is_empty(), "last tick's activation stayed");
        let before = app.world().resource_ref::<ResolvedSwitchActivations>().last_changed();
        app.update();
        assert_eq!(
            app.world().resource_ref::<ResolvedSwitchActivations>().last_changed(),
            before,
            "an idle drain wrote the resolved list"
        );
    }

    fn activation(id: &str, action: &str) -> SwitchActivation {
        SwitchActivation {
            id: id.to_string(),
            action: action.to_string(),
            target_encounter: String::new(),
        }
    }

    /// ⛔ THE TOGGLE HAS EXACTLY ONE AUTHOR, and the evidence is that it happens
    /// exactly ONCE per activation.
    ///
    /// A `ResetEncounter` press flips the persisted switch. While four policies
    /// shared one loop, the flip lived inside it and every reader that wanted to
    /// know "is it on now" either read the loop's local or re-derived it from the
    /// save — and got a different answer depending on whether it ran before or
    /// after. Two authors is the failure this asserts against: run the drain
    /// twice over one queue and the switch must NOT return to where it started,
    /// because the second run has nothing left to drain.
    #[test]
    fn one_activation_toggles_the_switch_once_however_often_the_drain_runs() {
        let mut app = app_with(vec![activation("gate", "ResetEncounter")]);

        app.update();
        let after_one = app.world().resource::<AmbitionGameSave>().data().switch("gate");
        assert!(after_one, "a first press turns the switch on");
        assert_eq!(
            app.world().resource::<ResolvedSwitchActivations>().0.len(),
            1,
            "the drain publishes the activation it consumed"
        );

        app.update();
        assert_eq!(
            app.world().resource::<AmbitionGameSave>().data().switch("gate"),
            after_one,
            "a SECOND drain of an EMPTY queue must not toggle again — a second \
             author, or a re-drained queue, shows up here as the switch flipping \
             back with nobody pressing it"
        );
        assert!(
            app.world().resource::<ResolvedSwitchActivations>().0.is_empty(),
            "the published facts are REPLACED each tick, never appended: an \
             activation acted on twice is an encounter reset applied twice"
        );
    }

    /// The published value is the POST-toggle one, so no consumer re-derives it.
    #[test]
    fn the_published_fact_carries_the_value_after_the_toggle() {
        let mut app = app_with(vec![activation("gate", "ResetEncounter")]);
        app.update();
        let published = app.world().resource::<ResolvedSwitchActivations>().0[0].clone();
        assert_eq!(published.action, SwitchAction::ResetEncounter);
        assert!(
            published.on,
            "the fact must carry the value AFTER the toggle — a consumer that \
             re-derived it from the save would get a different answer depending \
             on whether it ran before or after the writer"
        );
    }

    /// A `ToggleFlag` press flips the switch's persisted state and a second
    /// press flips it back. The unhandled action beside it is the control: the
    /// same drain leaves its switch off.
    #[test]
    fn a_toggle_flag_press_flips_the_persisted_switch_each_time() {
        let mut app = app_with(vec![
            activation("lever", "ToggleFlag"),
            activation("dud", "SummonKraken"),
        ]);
        app.update();
        let save = app.world().resource::<AmbitionGameSave>().data().clone();
        assert!(save.switch("lever"), "one ToggleFlag press turns the lever on");
        assert!(!save.switch("dud"), "the control: an unhandled action flips nothing");
        assert_eq!(
            app.world().resource::<ResolvedSwitchActivations>().0[0].action,
            SwitchAction::ToggleFlag
        );

        ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<SwitchActivationQueue>(
            app.world_mut(),
        )
        .expect("the session root carries the queue")
        .0
        .push(activation("lever", "ToggleFlag").into());
        app.update();
        assert!(
            !app.world().resource::<AmbitionGameSave>().data().switch("lever"),
            "a second press turns it off again"
        );
    }

    /// An action this engine does not act on must not touch persisted state.
    ///
    /// ⚠ The string road could not tell an unhandled action apart from a handled
    /// one that did nothing: it fell through the last `matches!` guard silently.
    #[test]
    fn an_unhandled_action_is_carried_and_changes_no_persisted_state() {
        let mut app = app_with(vec![activation("gate", "SummonKraken")]);
        app.update();
        let published = app.world().resource::<ResolvedSwitchActivations>().0[0].clone();
        assert_eq!(
            published.action,
            SwitchAction::Unhandled("SummonKraken".into()),
            "an unrecognised action is CARRIED, so a consumer can report it"
        );
        assert!(
            !app.world().resource::<AmbitionGameSave>().data().switch("gate"),
            "an action the engine does not handle must not flip a persisted switch"
        );
    }

    /// ⛔ ORDER IS PART OF THE VALUE. The queue's own checksum says so, and it is
    /// rollback-registered because a rewind that re-pushes predicted activations
    /// double-applies a reset. The drain must publish in queue order.
    #[test]
    fn the_drain_publishes_in_queue_order() {
        let mut app = app_with(vec![
            activation("first", "ResetEncounter"),
            activation("second", "FlipGravity"),
            activation("third", "SetGravityLeft"),
        ]);
        app.update();
        let ids: Vec<String> = app
            .world()
            .resource::<ResolvedSwitchActivations>()
            .0
            .iter()
            .map(|a| a.id.clone())
            .collect();
        assert_eq!(
            ids,
            vec!["first", "second", "third"],
            "two peers holding the same activations in a different order have \
             diverged — SwitchActivationQueue::checksum says so"
        );
    }

    /// ⭐ C03: A PRESS QUEUED IN ONE SESSION IS NOT DELIVERED INTO THE NEXT.
    /// The queue crosses one frame on purpose (the drain runs before the
    /// producer), so a session can end with a press in it. Session A's press
    /// is drained on A (the control). A second press waits on A when a
    /// candidate root B, which has no queue, is swapped in; the drain on B
    /// applies nothing. Before C03 the queue was an App resource, and a reset
    /// at the session edge was what kept B from applying A's press.
    #[test]
    fn a_press_queued_in_one_session_is_not_delivered_into_the_next() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            require_on_session_root, session_world_component_mut, CandidateSessionRoot, SessionRoot,
            SessionScopeId,
        };
        let mut app = App::new();
        app.insert_resource(AmbitionGameSave::default());
        app.init_resource::<ResolvedSwitchActivations>();
        require_on_session_root::<SwitchActivationQueue>(&mut app);
        app.add_systems(Update, drain_switch_activations);
        let press = |app: &mut App, id: &str| {
            session_world_component_mut::<SwitchActivationQueue>(app.world_mut())
                .expect("the live root carries a queue")
                .0
                .push(activation(id, "ToggleFlag").into());
        };
        // What the drain resolved this tick, not a flag: a toggle applied twice
        // reads like one never applied.
        let drained = |app: &App| -> Vec<String> {
            app.world().resource::<ResolvedSwitchActivations>().0.iter().map(|a| a.id.clone()).collect()
        };

        // A states its queue, so only B is born from the requirement.
        let a = app.world_mut().spawn((SessionRoot(SessionScopeId(1)), SwitchActivationQueue(Vec::new()))).id();
        press(&mut app, "first");
        app.update();
        assert_eq!(drained(&app), vec!["first"], "the control: A's press, and only it, is drained on A");

        press(&mut app, "second");
        let b = app.world_mut().spawn(CandidateSessionRoot(SessionScopeId(2))).id();
        assert!(
            app.world().get::<SwitchActivationQueue>(b).is_none(),
            "a candidate root is not a session root, so it carries no queue yet"
        );
        app.world_mut().despawn(a);
        app.world_mut().entity_mut(b).remove::<CandidateSessionRoot>();
        app.world_mut().entity_mut(b).insert(SessionRoot(SessionScopeId(2)));
        app.update();
        assert_eq!(drained(&app), Vec::<String>::new(), "A's waiting press was delivered into session B");
    }
}

#[cfg(test)]
mod switch_target_tests {
    use super::{ResolvedSwitchActivation, SwitchAction};

    fn reset(target: &str) -> ResolvedSwitchActivation {
        ResolvedSwitchActivation {
            subject: None,
            id: "gate".into(),
            action: SwitchAction::ResetEncounter,
            target_encounter: target.into(),
            room: None,
            on: false,
        }
    }

    /// An encounter id is not its room. The encounter in `hall` is named
    /// `hall_fight`, and an encounter named `hall` lives in another room.
    const ENCOUNTERS: [(&str, &str); 2] = [("hall", "cellar"), ("hall_fight", "hall")];

    #[test]
    fn an_unnamed_target_is_the_encounter_authored_in_the_active_room() {
        assert_eq!(
            reset("").target_encounter_in("hall", ENCOUNTERS),
            Some("hall_fight")
        );
        assert_eq!(reset("").target_encounter_in("attic", ENCOUNTERS), None);
    }

    #[test]
    fn a_named_target_is_the_encounter_it_names() {
        assert_eq!(
            reset("hall").target_encounter_in("hall", ENCOUNTERS),
            Some("hall")
        );
    }
}

/// Installs the switch press pipeline: the resolved activations, the one
/// drain of the queue ([`SwitchActivationDrained`]) and the retraction of a
/// rewound room's presses.
pub struct SwitchPlugin;

impl bevy::prelude::Plugin for SwitchPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
        use bevy::prelude::IntoScheduleConfigs;
        let sim = app.sim_schedule();
        app.init_resource::<ResolvedSwitchActivations>();
        // A rewound room puts back the switches its presses wrote after the
        // tick it was saved at (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<SwitchPressesInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.switch_presses_in_rooms",
            retract_room_switch_presses,
        );
        // THE one drain of the activation queue, published for every policy
        // that used to read the queue itself. It owns the persisted switch
        // write; see `drain_switch_activations`.
        app.add_systems(
            sim,
            drain_switch_activations
                .run_if(an_activation_is_queued_or_resolved)
                .in_set(SwitchActivationDrained),
        );
    }
}

#[cfg(test)]
mod plugin_tests {
    use bevy::ecs::schedule::{NodeId, Schedules, SystemSet as _};
    use bevy::prelude::App;

    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;

    /// Every system this plugin schedules must be inside a set it MEANT.
    ///
    /// ⛔ Consumers order `.after(SwitchActivationDrained)` to read
    /// `ResolvedSwitchActivations`. A drain that fell out of its set would
    /// still run and still fill the resource, and consumers would read LAST
    /// tick's answer: an encounter re-armed a frame after the press. Nothing
    /// would be red.
    ///
    /// ⚠ ASSERTED BY COUNTING MEMBERS, NOT BY NAMING SYSTEMS: `system.name()`
    /// has no real names in this crate's test build.
    #[test]
    fn every_system_this_plugin_schedules_is_inside_the_set_it_meant() {
        let mut app = App::new();
        app.add_plugins(super::SwitchPlugin);
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("the plugin creates the sim schedule").graph();
        let members_of = |set: bevy::ecs::schedule::InternedSystemSet| -> usize {
            let Some(set_key) = graph.system_sets.get_key(set) else {
                panic!("the set must be registered");
            };
            graph
                .systems
                .iter()
                .filter(|(system_key, _, _)| {
                    graph.hierarchy().graph().contains_edge(NodeId::Set(set_key), NodeId::System(*system_key))
                })
                .count()
        };
        assert_eq!(
            (graph.systems.iter().count(), members_of(super::SwitchActivationDrained.intern())),
            (2, 1),
            "this plugin adds two systems to the simulation: the room write log's \
             forgetter, which the lifecycle places in its own session set, and the \
             switch drain, which must be inside SwitchActivationDrained because \
             consumers order after that set to react to this tick's presses"
        );
    }
}
