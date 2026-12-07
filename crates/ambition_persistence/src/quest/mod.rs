//! Quest data types and progression rules.
//!
//! Progression is driven by *advance events* (the sandbox feeds them in from gameplay): talking
//! to an NPC, defeating a boss, picking up an item, entering a room. Each step declares the
//! events that satisfy it; when the current step's predicate is met, the quest advances.
//!
//! This module is intentionally Bevy-free so the same data can be
//! serialized into the save file (`PersistedQuest`) and used from
//! tests / headless / RL drivers.
//!
//! Failure paths (timed quests, mutually-exclusive choices, side
//! quests that gate later content) are not modeled yet — the quest
//! state machine only encodes the simplest "do these in order"
//! pattern. When real quests demand more, extend `QuestStepCondition`
//! with disjunction / failure variants.

use serde::{Deserialize, Serialize};

use crate::save_data::PersistedQuestState;

#[cfg(feature = "content_pack")]
pub mod content_schema;
pub mod registry;
pub use registry::{apply_quest_advance_events, LastQuestRoom, QuestRegistry};

/// A single advance event the sandbox emits during gameplay.
///
/// String ids are used (not integer keys) so authoring can stay
/// data-driven. Keep the spelling in sync with the LDtk entity ids
/// and actor/enemy ids when matching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestAdvanceEvent {
    /// Player talked to an NPC with id `npc_id`.
    NpcTalked(String),
    /// Player picked up an item by id `item_id`.
    ItemCollected(String),
    /// Player defeated a named boss.
    BossDefeated(String),
    /// Player cleared a named encounter.
    EncounterCleared(String),
    /// A world flag flipped to on. Use this to wire one-shot quest
    /// triggers without inventing a new variant per condition.
    FlagSet(String),
    /// Player entered a named room.
    RoomEntered(String),
}

impl QuestAdvanceEvent {
    pub fn label(&self) -> String {
        match self {
            Self::NpcTalked(id) => format!("npc_talked:{id}"),
            Self::ItemCollected(id) => format!("item_collected:{id}"),
            Self::BossDefeated(id) => format!("boss_defeated:{id}"),
            Self::EncounterCleared(id) => format!("encounter_cleared:{id}"),
            Self::FlagSet(id) => format!("flag_set:{id}"),
            Self::RoomEntered(id) => format!("room_entered:{id}"),
        }
    }
}

/// What an event payload must look like for a step to advance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestStepCondition {
    NpcTalked(String),
    ItemCollected(String),
    BossDefeated(String),
    EncounterCleared(String),
    FlagSet(String),
    RoomEntered(String),
}

impl QuestStepCondition {
    /// True when `event` satisfies this step.
    pub fn matches(&self, event: &QuestAdvanceEvent) -> bool {
        matches!((self, event),
            (Self::NpcTalked(a), QuestAdvanceEvent::NpcTalked(b)) if a == b,
        ) || matches!((self, event),
            (Self::ItemCollected(a), QuestAdvanceEvent::ItemCollected(b)) if a == b,
        ) || matches!((self, event),
            (Self::BossDefeated(a), QuestAdvanceEvent::BossDefeated(b)) if a == b,
        ) || matches!((self, event),
            (Self::EncounterCleared(a), QuestAdvanceEvent::EncounterCleared(b)) if a == b,
        ) || matches!((self, event),
            (Self::FlagSet(a), QuestAdvanceEvent::FlagSet(b)) if a == b,
        ) || matches!((self, event),
            (Self::RoomEntered(a), QuestAdvanceEvent::RoomEntered(b)) if a == b,
        )
    }
}

/// One step in a quest. The `description` is shown in the quest log;
/// `condition` decides when this step is satisfied.
// `deny_unknown_fields`: a pack authors these, and a misspelt field must be
// refused, not read as its default. Neither type is in the save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestStepSpec {
    pub description: String,
    pub condition: QuestStepCondition,
}

impl QuestStepSpec {
    pub fn new(description: impl Into<String>, condition: QuestStepCondition) -> Self {
        Self {
            description: description.into(),
            condition,
        }
    }
}

/// A complete quest: title, summary shown in the menu, and ordered
/// steps. Quests advance one step at a time; once the last step's
/// condition fires, the quest moves to `Completed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestSpec {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub steps: Vec<QuestStepSpec>,
    /// Start this quest as soon as the registry initialises, so it has a HUD
    /// entry from the first frame. Starting is idempotent.
    ///
    /// ⭐ THE FLAG LIVES ON THE QUEST because the alternative was a SEPARATE
    /// LIST OF IDS that had to agree with these specs by hand
    /// (`AUTO_START_QUESTS` in `ambition_content`). The consumer looked its
    /// ids up with `if let Some(q) = registry.quests.get_mut(id)`, so an id
    /// that stopped matching a spec — a rename, a deleted quest — SILENTLY
    /// auto-started nothing and no test or log said so. ⇒ a quest that cannot
    /// be named in that list cannot be missing from it.
    #[serde(default)]
    pub auto_start: bool,
    /// What the quest pays when it completes. The payout is taken back if
    /// the quest stops being complete (a replay retracts the event it
    /// depended on).
    #[serde(default)]
    pub reward: Option<QuestReward>,
}

/// What a quest pays on completion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestReward {
    /// The banner the payout shows.
    pub banner: String,
    pub items: Vec<RewardItem>,
}

/// One item of a payout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardItem {
    /// The item's `dialog_id` in the pack's item catalog.
    pub item: String,
    pub count: u32,
}

impl QuestSpec {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        summary: impl Into<String>,
        steps: Vec<QuestStepSpec>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            summary: summary.into(),
            steps,
            auto_start: false,
            reward: None,
        }
    }

    /// The save flag that records this quest's payout, so it is paid once
    /// across save and reload. `<quest id>_reward_granted`.
    pub fn reward_flag(&self) -> String {
        format!("{}_reward_granted", self.id)
    }

    /// Mark this quest to start as soon as the registry initialises.
    ///
    /// ⭐ A BUILDER rather than a fifth `new()` argument: every existing caller
    /// keeps compiling, and the quests that DO auto-start say so at their own
    /// definition instead of in a list somewhere else.
    ///
    /// ⚠ NAMED `starting_at_boot`, NOT `auto_start`. Rust would allow a method
    /// and a field to share that name, and a reader meeting `spec.auto_start`
    /// and `spec.auto_start()` in the same file has to know which is which.
    #[must_use]
    pub fn starting_at_boot(mut self) -> Self {
        self.auto_start = true;
        self
    }
}

/// Live quest state — what the runtime mutates as the player progresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestState {
    pub spec: QuestSpec,
    pub progression: PersistedQuestState,
    /// Index of the active step. Valid while `progression == InProgress`.
    /// For `Completed`/`Failed` it's clamped to `steps.len()`; for
    /// `NotStarted` it's 0.
    pub step: u8,
}

impl QuestState {
    pub fn new(spec: QuestSpec) -> Self {
        Self {
            spec,
            progression: PersistedQuestState::NotStarted,
            step: 0,
        }
    }

    /// Hydrate from the save resource. Out-of-range step values clamp
    /// to the last step so a corrupt save doesn't crash the runtime.
    pub fn apply_persisted(&mut self, state: PersistedQuestState, step: u8) {
        let max = self.spec.steps.len() as u8;
        self.progression = state;
        self.step = step.min(max.saturating_sub(1));
        if matches!(
            state,
            PersistedQuestState::Completed | PersistedQuestState::Failed
        ) {
            self.step = max.saturating_sub(1);
        }
    }

    /// Begin the quest. No-op if it's already started or finished.
    pub fn start(&mut self) -> bool {
        if !matches!(self.progression, PersistedQuestState::NotStarted) {
            return false;
        }
        if self.spec.steps.is_empty() {
            self.progression = PersistedQuestState::Completed;
        } else {
            self.progression = PersistedQuestState::InProgress;
            self.step = 0;
        }
        true
    }

    /// Try to advance the quest with one event. Returns true when the
    /// event consumed a step (caller should refresh the save).
    pub fn try_advance(&mut self, event: &QuestAdvanceEvent) -> bool {
        if !matches!(self.progression, PersistedQuestState::InProgress) {
            return false;
        }
        let Some(step) = self.spec.steps.get(self.step as usize) else {
            return false;
        };
        if !step.condition.matches(event) {
            return false;
        }
        let next = self.step.saturating_add(1);
        if (next as usize) >= self.spec.steps.len() {
            self.progression = PersistedQuestState::Completed;
            self.step = self.spec.steps.len().saturating_sub(1) as u8;
        } else {
            self.step = next;
        }
        true
    }

    pub fn current_step(&self) -> Option<&QuestStepSpec> {
        self.spec.steps.get(self.step as usize)
    }

    pub fn is_active(&self) -> bool {
        matches!(self.progression, PersistedQuestState::InProgress)
    }

    pub fn is_complete(&self) -> bool {
        matches!(self.progression, PersistedQuestState::Completed)
    }

    pub fn hud_summary(&self) -> String {
        match self.progression {
            PersistedQuestState::NotStarted => format!("[ ] {}", self.spec.title),
            PersistedQuestState::InProgress => match self.current_step() {
                Some(step) => format!("[…] {} — {}", self.spec.title, step.description),
                None => format!("[…] {}", self.spec.title),
            },
            PersistedQuestState::Completed => format!("[✓] {}", self.spec.title),
            PersistedQuestState::Failed => format!("[✗] {}", self.spec.title),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_steps_quest() -> QuestSpec {
        QuestSpec::new(
            "first_steps",
            "First Steps",
            "Find your bearings in the hub.",
            vec![
                QuestStepSpec::new(
                    "Talk to the warden in the hub.",
                    QuestStepCondition::NpcTalked("hub_warden".into()),
                ),
                QuestStepSpec::new(
                    "Clear the goblin encounter.",
                    QuestStepCondition::EncounterCleared("goblin_encounter".into()),
                ),
                QuestStepSpec::new(
                    "Defeat the gradient sentinel.",
                    QuestStepCondition::BossDefeated("gradient_sentinel".into()),
                ),
            ],
        )
    }

    #[test]
    fn cannot_advance_before_start() {
        let mut quest = QuestState::new(first_steps_quest());
        assert!(!quest.try_advance(&QuestAdvanceEvent::NpcTalked("hub_warden".into())));
        assert_eq!(quest.progression, PersistedQuestState::NotStarted);
    }

    #[test]
    fn started_quest_advances_through_each_step_in_order() {
        let mut quest = QuestState::new(first_steps_quest());
        assert!(quest.start());
        assert!(quest.is_active());
        assert_eq!(quest.step, 0);

        // Wrong event: no advance.
        assert!(!quest.try_advance(&QuestAdvanceEvent::NpcTalked("librarian".into())));
        assert_eq!(quest.step, 0);

        assert!(quest.try_advance(&QuestAdvanceEvent::NpcTalked("hub_warden".into())));
        assert_eq!(quest.step, 1);

        assert!(quest.try_advance(&QuestAdvanceEvent::EncounterCleared(
            "goblin_encounter".into()
        )));
        assert_eq!(quest.step, 2);

        assert!(quest.try_advance(&QuestAdvanceEvent::BossDefeated("gradient_sentinel".into())));
        assert!(quest.is_complete());
    }

    #[test]
    fn completed_quest_does_not_re_advance() {
        let mut quest = QuestState::new(QuestSpec::new(
            "trivial",
            "Trivial",
            "summary",
            vec![QuestStepSpec::new(
                "go",
                QuestStepCondition::FlagSet("done".into()),
            )],
        ));
        quest.start();
        quest.try_advance(&QuestAdvanceEvent::FlagSet("done".into()));
        assert!(quest.is_complete());
        // A second matching event must not cycle the state.
        assert!(!quest.try_advance(&QuestAdvanceEvent::FlagSet("done".into())));
        assert!(quest.is_complete());
    }

    #[test]
    fn empty_quest_completes_immediately_on_start() {
        let mut quest = QuestState::new(QuestSpec::new("empty", "Empty", "", vec![]));
        quest.start();
        assert!(quest.is_complete());
    }

    #[test]
    fn apply_persisted_clamps_step_index() {
        let mut quest = QuestState::new(first_steps_quest());
        quest.apply_persisted(PersistedQuestState::InProgress, 99);
        assert_eq!(quest.step, 2);
    }

    #[test]
    fn quest_advance_event_label_uses_kind_prefix() {
        assert_eq!(
            QuestAdvanceEvent::NpcTalked("guide".into()).label(),
            "npc_talked:guide"
        );
        assert_eq!(
            QuestAdvanceEvent::BossDefeated("sentinel".into()).label(),
            "boss_defeated:sentinel"
        );
        assert_eq!(
            QuestAdvanceEvent::FlagSet("met_any_hub_npc".into()).label(),
            "flag_set:met_any_hub_npc"
        );
    }

    #[test]
    fn step_condition_matches_only_compatible_event_kinds() {
        let cond = QuestStepCondition::NpcTalked("guide".into());
        assert!(cond.matches(&QuestAdvanceEvent::NpcTalked("guide".into())));
        // Different kind: no match.
        assert!(!cond.matches(&QuestAdvanceEvent::FlagSet("guide".into())));
        // Same kind, different id: no match.
        assert!(!cond.matches(&QuestAdvanceEvent::NpcTalked("librarian".into())));
    }

    /// Full 6×6 matrix: each condition kind matches *only* its corresponding event kind (same
    /// id), and nothing else.
    #[test]
    fn every_step_condition_matches_only_its_own_event_kind() {
        use QuestAdvanceEvent as E;
        use QuestStepCondition as C;
        let id = "target";
        let conds = [
            C::NpcTalked(id.into()),
            C::ItemCollected(id.into()),
            C::BossDefeated(id.into()),
            C::EncounterCleared(id.into()),
            C::FlagSet(id.into()),
            C::RoomEntered(id.into()),
        ];
        let events = [
            E::NpcTalked(id.into()),
            E::ItemCollected(id.into()),
            E::BossDefeated(id.into()),
            E::EncounterCleared(id.into()),
            E::FlagSet(id.into()),
            E::RoomEntered(id.into()),
        ];
        for (i, cond) in conds.iter().enumerate() {
            for (j, ev) in events.iter().enumerate() {
                assert_eq!(
                    cond.matches(ev),
                    i == j,
                    "condition {cond:?} vs event {ev:?}: expected match = {}",
                    i == j
                );
            }
        }
        // Same kind, different id must never match.
        assert!(!C::BossDefeated("a".into()).matches(&E::BossDefeated("b".into())));
        assert!(!C::RoomEntered("a".into()).matches(&E::RoomEntered("b".into())));
    }

    #[test]
    fn cannot_start_already_started_quest() {
        let mut quest = QuestState::new(first_steps_quest());
        assert!(quest.start());
        // Second start is a no-op.
        assert!(!quest.start());
    }
}

/// Feed a structured quest event into `QuestRegistry`: the event, and the
/// live room (its ordinal) and tick of the act in a room it came from, when
/// it was one. Where rooms rewind alone, the effect bus holds such an event
/// until that tick is confirmed; `None` is an event no one room owns.
#[derive(bevy::prelude::Message, Clone, Debug, PartialEq)]
pub struct QuestAdvanceRequested(pub QuestAdvanceEvent, pub Option<(u32, u64)>);

impl QuestAdvanceRequested {
    /// An event no one room owns.
    pub fn new(event: QuestAdvanceEvent) -> Self {
        Self(event, None)
    }
}

/// Set a saved flag and report an enabled flag to quest progression.
pub fn write_flag(
    save: &mut crate::save::AmbitionGameSave,
    quests: &mut crate::quest::QuestRegistry,
    id: String,
    on: bool,
) {
    write_flag_caused_by(save, quests, id, on, None);
}

/// [`write_flag`], with the quest advance queued under `cause` when there is
/// one, so that retracting the cause puts back the steps the flag moved
/// ([`crate::quest::QuestRegistry::retract_caused_by`]).
pub fn write_flag_caused_by(
    save: &mut crate::save::AmbitionGameSave,
    quests: &mut crate::quest::QuestRegistry,
    id: String,
    on: bool,
    cause: Option<String>,
) {
    if on {
        let event = crate::quest::QuestAdvanceEvent::FlagSet(id.clone());
        match cause {
            Some(cause) => quests.push_event_caused_by(event, cause),
            None => quests.push_event(event),
        }
    }
    save.data_mut().set_flag(id, on);
}
