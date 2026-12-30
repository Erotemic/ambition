//! Boss phase schema and trigger-driven progression.
//!
//! Attack selection belongs to `BossPatternSchedule`; movement and combat live
//! in their runtime systems. This module owns only phase state and transition
//! rules. Game-specific boss specs live in `ambition_boss_encounter::roster`.

use serde::{Deserialize, Serialize};

// The phase enum lives in `crate::brain::boss_pattern` (bosses are
// actors, ADR 0016); re-exported here so the encounter machinery is
// importable as one module.
pub use crate::brain::BossEncounterPhase;

/// Authored thresholds + timings driving phase transitions.
///
/// No intrinsic trigger enters `BossEncounterPhase::Stagger`; a boss that
/// wants one authors it in `extra_phase_triggers`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossEncounterSpec {
    pub id: String,
    /// Boss display name. HUD shows this above the health bar.
    pub name: String,
    pub max_hp: i32,
    /// HP fraction at which Phase1 ends and Transition begins.
    /// Default 0.66.
    /// Phase2 begins when the `transition_seconds` tell beat ends; the beat
    /// is invulnerable, so there is no second HP threshold.
    pub phase1_to_transition_hp: f32,
    /// HP fraction at which Enrage triggers from Phase2. Default
    /// 0.20.
    pub phase2_to_enrage_hp: f32,
    pub intro_seconds: f32,
    pub transition_seconds: f32,
    /// A beat before the enrage, as `transition_seconds` is before phase 2:
    /// for this many seconds after its health crosses
    /// `phase2_to_enrage_hp`, the boss is invulnerable and runs no move (the
    /// encounter is `between_phases`), then the enrage begins. GNU-ton's
    /// giant blasts off into space in it. 0 (the default) goes straight in.
    #[serde(default)]
    pub enrage_seconds: f32,
    /// Enable the standard damage pulse when a combat phase starts.
    #[serde(default = "phase_shockwave_default")]
    pub phase_shockwave: bool,
    /// Music track ids per phase. Empty disables the swap.
    pub music_intro: String,
    pub music_phase1: String,
    pub music_phase2: String,
    pub music_enrage: String,
    /// The cutscene that holds the boss's room while its intro plays, the
    /// first time: a `cutscene_library` id. `None` plays the intro without
    /// one.
    #[serde(default)]
    pub intro_scene: Option<String>,
    /// Seconds into the intro before `music_intro` starts: the intro opens in
    /// silence (a death, a rise) and its track comes in at a moment of it.
    /// The Inugami's comes in when his head tears off his body (Jon,
    /// 2026-10-22: "When it tears off"). 0 starts it with the intro.
    #[serde(default)]
    pub music_intro_from: f32,
    /// Authored phase triggers appended to the intrinsic HP / time-in-phase
    /// ones (`intrinsic_from_spec`). This is the content seam for `External`
    /// gates a boss can't derive from HP alone — e.g. a mounted boss's
    /// `External("mount_died")` flip into an on-foot mini-phase (ADR 0020; G2).
    /// Empty (the serde default) for every existing boss, so their phase graphs
    /// are byte-unchanged; a rider boss authors one row here.
    #[serde(default)]
    pub extra_phase_triggers: Vec<PhaseTrigger>,
    /// The boss sleeps (`Dormant`) until a player in its room comes this
    /// near its middle, in world units; then its intro starts. `None` wakes
    /// it with its room.
    #[serde(default)]
    pub wake_radius: Option<f32>,
    /// The killing blow slows time (`ambition_boss_encounter::finish`): the
    /// world hangs while the boss falls, drained of its colour but the boss,
    /// and comes back up to speed. For the boss that ends a fight; one whose
    /// death hands the fight to another (Wolfenstein to the Inugami) does not.
    #[serde(default)]
    pub slow_motion_finish: bool,
    /// Leave the last sound and picture to the conductor when the boss yields.
    #[serde(default)]
    pub quiet_finish: bool,
    /// When its name card shows. Every boss gets one: the encounter's own
    /// beat by default, or its conductor's.
    #[serde(default)]
    pub name_card: BossNameCardCue,
    /// When a boss that wakes after this one (`BossSpawnSpec::wakes_after`)
    /// wakes: when this one is cleared, or already when it enrages.
    #[serde(default)]
    pub successors_wake: SuccessorWake,
    /// The size of this encounter's boss against its character: its body and
    /// its quad are its character's, times this. An occurrence override, so a
    /// fight can stage a character larger than he stands elsewhere without a
    /// second definition of him. 1 (the default) is the character's own size.
    #[serde(default = "unit_scale")]
    pub scale: f32,
    /// The boss stands beside the one it wakes after (`wakes_after`) rather
    /// than being fought: no hit lands on it, it shows no health bar, and it
    /// falls when that predecessor is cleared. GNU2 escorts GNU-ton: the
    /// fight is the rider, and two giants with one bar read as a mistake.
    #[serde(default)]
    pub escort: bool,
    /// Its first transition is a checkpoint, and a try after a death opens
    /// there: the boss wakes at the health that starts its transition, with
    /// no intro and no first phase. For a boss that wakes after another and
    /// turns the fight into something else there (the Inugami's hunt). A
    /// practice copy keeps the whole fight: it commits no checkpoint.
    #[serde(default)]
    pub retry_from_transition: bool,
}

fn unit_scale() -> f32 {
    1.0
}

fn phase_shockwave_default() -> bool {
    true
}

/// When the bosses that wake after a boss wake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuccessorWake {
    /// When the save records it cleared: the successor rises from its fall
    /// (the Inugami out of Wolfenstein).
    #[default]
    Cleared,
    /// When it enrages, or is cleared without one: the successor joins its
    /// last phase (GNU-ton calls GNU2 through a portal at his).
    Enraged,
}

/// When a boss's name card (its name large across the screen, its title under
/// it) is shown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum BossNameCardCue {
    /// The encounter shows it this many seconds after the boss wakes: it comes
    /// in, holds and goes ([`BossNameCardCue::card`]).
    At(f32),
    /// Its conductor stages the card (`ambition.boss.stage`), timed to its own
    /// intro (Wolfenstein's roar, the Inugami's rise). The encounter shows
    /// none, so the card is never shown twice.
    Conducted,
}

impl Default for BossNameCardCue {
    fn default() -> Self {
        Self::At(0.4)
    }
}

const NAME_CARD_IN_S: f32 = 0.35;
const NAME_CARD_HOLD_S: f32 = 2.2;
const NAME_CARD_OUT_S: f32 = 0.5;

impl BossNameCardCue {
    /// How far the encounter's own card has come in, 0 to 1, for a boss in
    /// `state` whose encounter authors `intro_seconds`. A function of the
    /// boss's phase state, so a rewind, a replay and a retry each show it
    /// again on the same frames.
    pub fn card(self, intro_seconds: f32, state: &ActorPhaseState) -> f32 {
        let Self::At(at) = self else {
            return 0.0;
        };
        let Some(since) = state.seconds_since_wake(intro_seconds) else {
            return 0.0;
        };
        let t = since - at;
        let smooth = |u: f32| {
            let u = u.clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        if t < 0.0 {
            0.0
        } else if t < NAME_CARD_IN_S {
            smooth(t / NAME_CARD_IN_S)
        } else if t < NAME_CARD_IN_S + NAME_CARD_HOLD_S {
            1.0
        } else {
            1.0 - smooth((t - NAME_CARD_IN_S - NAME_CARD_HOLD_S) / NAME_CARD_OUT_S)
        }
    }

    /// The seconds after waking at which the card is fully gone; `None` for a
    /// conducted card.
    pub fn gone_after(self) -> Option<f32> {
        match self {
            Self::At(at) => Some(at + NAME_CARD_IN_S + NAME_CARD_HOLD_S + NAME_CARD_OUT_S),
            Self::Conducted => None,
        }
    }
}

// Entity-local phase state. Health stays on `BodyHealth`; phase progression
// stays on `ActorPhaseState`; encounter presentation remains outside both.

/// The condition under which a [`PhaseTrigger`] fires.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PhaseTriggerCondition {
    /// Fire once the boss's HP fraction is at or below `frac` (the common
    /// "phase up at 66% / 20% HP" case).
    HpBelow(f32),
    /// Fire after `secs` spent in the current phase. Timed intro beats are
    /// opt-in through this trigger.
    TimeInPhase(f32),
    /// Fire when a named external `gate` message arrives (room switch, "all
    /// adds dead", a scripted cutscene cue). This is the gauntlet / scripted
    /// hook — fired via [`ActorPhaseState::notify_external`].
    External(String),
}

/// A pluggable, data-driven phase transition. Intrinsic triggers live as DATA
/// on the boss (a `Vec<PhaseTrigger>`), so flipping a boss between "has phases"
/// and "no phases" is editing data, never code — the key requirement from
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhaseTrigger {
    /// The condition that fires this trigger.
    pub when: PhaseTriggerCondition,
    /// Only evaluate while the boss is in one of these phases. Empty  any
    /// non-dormant, non-dead phase. Keeps a `Phase2 → Enrage` HP trigger from
    /// firing back in `Phase1`.
    pub from: Vec<BossEncounterPhase>,
    /// The phase to enter when the trigger fires.
    pub to: BossEncounterPhase,
    /// `0.0`  swap instantly.
    pub lock: f32,
}

impl PhaseTrigger {
    pub fn hp_below(
        frac: f32,
        from: BossEncounterPhase,
        to: BossEncounterPhase,
        lock: f32,
    ) -> Self {
        Self {
            when: PhaseTriggerCondition::HpBelow(frac),
            from: vec![from],
            to,
            lock,
        }
    }

    pub fn time_in_phase(
        secs: f32,
        from: BossEncounterPhase,
        to: BossEncounterPhase,
        lock: f32,
    ) -> Self {
        Self {
            when: PhaseTriggerCondition::TimeInPhase(secs),
            from: vec![from],
            to,
            lock,
        }
    }

    pub fn external(
        gate: impl Into<String>,
        from: BossEncounterPhase,
        to: BossEncounterPhase,
        lock: f32,
    ) -> Self {
        Self {
            when: PhaseTriggerCondition::External(gate.into()),
            from: vec![from],
            to,
            lock,
        }
    }

    /// True if this trigger may evaluate while the boss is in `phase`.
    pub fn matches_from(&self, phase: BossEncounterPhase) -> bool {
        self.from.is_empty() || self.from.contains(&phase)
    }

    /// Derive intrinsic triggers from a [`BossEncounterSpec`].
    ///
    /// A positive `intro_seconds` authors a timed intro; the phase-1 transition
    /// duration becomes the trigger lock. Stagger remains an encounter/combat
    /// concern rather than an intrinsic phase trigger.
    pub fn intrinsic_from_spec(spec: &BossEncounterSpec) -> Vec<PhaseTrigger> {
        use BossEncounterPhase::{Enrage, Intro, Phase1, Phase2};
        let mut triggers = Vec::new();
        if spec.intro_seconds > 0.0 {
            triggers.push(PhaseTrigger::time_in_phase(
                spec.intro_seconds,
                Intro,
                Phase1,
                0.0,
            ));
        }
        triggers.push(PhaseTrigger::hp_below(
            spec.phase1_to_transition_hp,
            Phase1,
            Phase2,
            spec.transition_seconds.max(0.0),
        ));
        triggers.push(PhaseTrigger::hp_below(
            spec.phase2_to_enrage_hp,
            Phase2,
            Enrage,
            spec.enrage_seconds.max(0.0),
        ));
        // Authored External / bespoke triggers (ADR 0020 mount_died flip, etc.)
        // ride on top of the intrinsic HP graph.
        triggers.extend(spec.extra_phase_triggers.iter().cloned());
        triggers
    }
}

/// A phase-mechanism event. Deliberately distinct from [`BossEncounterEvent`]:
/// the encounter owns the bespoke music/banner reactions, the entity owns the
/// raw phase mechanics. R3 bridges these into the existing publisher.
#[derive(Clone, Debug, PartialEq)]
pub enum BossPhaseEvent {
    /// The invulnerable tell beat started; `to` is entered when it expires.
    TransitionLockStarted { to: BossEncounterPhase },
    /// The exposed phase changed (after any tell beat).
    PhaseChanged {
        from: BossEncounterPhase,
        to: BossEncounterPhase,
    },
}

/// Entity-local boss phase state + its trigger-driven transition mechanism.
///
/// The ENTITY half of the old `BossEncounterState`. Carries the current phase,
/// a `transition_lock` tell timer, and the intrinsic phase triggers as DATA.
/// HP is NOT here (it lives on the body's shared `BodyHealth`); `tick` takes the HP
/// fraction as an argument so the two stay decoupled.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorPhaseState {
    /// Current exposed phase the brain reads. `Dormant` until [`wake`]d.
    ///
    /// [`wake`]: ActorPhaseState::wake
    pub phase: BossEncounterPhase,
    /// Seconds in the current phase; resets on every swap.
    pub phase_elapsed: f32,
    /// Brief invulnerable "tell/scream" beat between phases. Its OWN timer —
    /// NOT the player's `recoil_lock`; boss-phase code stays decoupled from
    /// combat-feel code. While `> 0` the boss is invulnerable and `pending`
    /// holds the phase entered on expiry.
    pub transition_lock: f32,
    /// Intrinsic phase triggers as DATA. Empty  the boss never phases up; it
    /// fights until `health == 0` (a boss reused as a plain enemy).
    pub triggers: Vec<PhaseTrigger>,
    /// The phase entered on [`wake`]: `Intro` when an intro tell is authored,
    /// else `Phase1` (fight immediately — no forced intro invulnerability).
    ///
    /// [`wake`]: ActorPhaseState::wake
    pub start_phase: BossEncounterPhase,
    /// Phase queued behind an active `transition_lock`.
    pending: Option<BossEncounterPhase>,
    /// An escort (`BossEncounterSpec::escort`) takes no hit in any phase.
    /// Spec data, so not in the rollback cursor.
    pub escort: bool,
}

impl ActorPhaseState {
    /// Build from an explicit trigger list. An empty list is valid (and means
    /// "no phases — fight to death").
    pub fn new(triggers: Vec<PhaseTrigger>) -> Self {
        // Opt-in intro: start in `Intro` iff a trigger leaves `Intro` (an
        // intro tell was authored), else fight immediately from `Phase1`.
        let start_phase = if triggers
            .iter()
            .any(|t| t.from.contains(&BossEncounterPhase::Intro))
        {
            BossEncounterPhase::Intro
        } else {
            BossEncounterPhase::Phase1
        };
        Self {
            phase: BossEncounterPhase::Dormant,
            phase_elapsed: 0.0,
            transition_lock: 0.0,
            triggers,
            start_phase,
            pending: None,
            escort: false,
        }
    }

    /// Seconds since the boss woke, while it is in the phase it woke into or
    /// in the first phase after its intro. `None` asleep and after that: the
    /// count is for the first beats of a fight, which is all its name card
    /// needs.
    pub fn seconds_since_wake(&self, intro_seconds: f32) -> Option<f32> {
        use BossEncounterPhase::{Dormant, Intro, Phase1};
        if self.phase == Dormant {
            None
        } else if self.phase == self.start_phase {
            Some(self.phase_elapsed)
        } else {
            (self.start_phase == Intro && self.phase == Phase1).then(|| intro_seconds + self.phase_elapsed)
        }
    }

    /// Build the intrinsic triggers a legacy [`BossEncounterSpec`] implies.
    pub fn from_spec(spec: &BossEncounterSpec) -> Self {
        Self { escort: spec.escort, ..Self::new(PhaseTrigger::intrinsic_from_spec(spec)) }
    }

    /// The health fraction at which the boss next leaves its current phase:
    /// the highest `HpBelow` trigger eligible from it, which is the first one
    /// falling health reaches. `None` when no HP trigger leaves this phase, so
    /// the next HP boundary is death.
    pub fn next_hp_boundary(&self) -> Option<f32> {
        self.triggers
            .iter()
            .filter(|trigger| trigger.matches_from(self.phase))
            .filter_map(|trigger| match trigger.when {
                PhaseTriggerCondition::HpBelow(frac) => Some(frac),
                _ => None,
            })
            .reduce(f32::max)
    }

    /// Whether the boss currently rejects player damage. True during the
    /// `transition_lock` tell beat, plus the phases the vocabulary marks
    /// invulnerable (`Dormant` / `Intro` / `Transition` / `Death`) — so the
    /// intro title-card + the legacy transition beat stay invulnerable. An
    /// escort always is.
    pub fn boss_invulnerable(&self) -> bool {
        self.escort || self.transition_lock > 0.0 || self.phase.boss_invulnerable()
    }

    /// True once the boss is dead and simulation time has run since it died.
    /// The death-resolution system records the defeat on the tick this
    /// becomes true, which is the tick of the kill or the first tick after it
    /// with a running clock. So the defeat and the drops of the killing hit
    /// are in the same checkpoint. A stopped clock does not settle a death, as
    /// it fires no phase trigger. `phase_elapsed` keeps advancing during
    /// `Death` (see [`tick`](Self::tick)).
    pub fn death_settled(&self) -> bool {
        matches!(self.phase, BossEncounterPhase::Death) && self.phase_elapsed > 0.0
    }

    /// Force the boss straight to `Death` (environmental kills / lethal damage
    /// bypassing the tell beat). Returns the phase event for the caller to
    /// bridge.
    pub fn kill(&mut self) -> Vec<BossPhaseEvent> {
        self.transition_lock = 0.0;
        self.pending = None;
        self.enter(BossEncounterPhase::Death)
    }

    /// Wake the boss: `Dormant → start_phase`. No-op if already awake.
    pub fn wake(&mut self) -> Vec<BossPhaseEvent> {
        if !matches!(self.phase, BossEncounterPhase::Dormant) {
            return Vec::new();
        }
        self.enter(self.start_phase)
    }

    /// Advance the mechanism by `dt`, reading the boss's current `hp_fraction`
    /// (from the body's `BodyHealth`). Returns the phase events to react to.
    pub fn tick(&mut self, dt: f32, hp_fraction: f32) -> Vec<BossPhaseEvent> {
        let dt = dt.max(0.0);
        if matches!(self.phase, BossEncounterPhase::Dormant) {
            return Vec::new();
        }
        self.phase_elapsed += dt;
        // Death advances its timer (for `death_settled`) but fires
        // no further triggers — it is terminal.
        if matches!(self.phase, BossEncounterPhase::Death) {
            return Vec::new();
        }
        // Resolve an in-flight tell beat first; stay invulnerable + ignore
        // fresh triggers until it expires.
        if self.transition_lock > 0.0 {
            self.transition_lock = (self.transition_lock - dt).max(0.0);
            if self.transition_lock == 0.0 {
                if let Some(to) = self.pending.take() {
                    return self.enter(to);
                }
            }
            return Vec::new();
        }
        // Fire the first auto (HP / time) trigger whose `from` matches.
        let fired = self.triggers.iter().find_map(|trig| {
            if !trig.matches_from(self.phase) {
                return None;
            }
            let hit = match &trig.when {
                PhaseTriggerCondition::HpBelow(frac) => hp_fraction <= *frac,
                PhaseTriggerCondition::TimeInPhase(secs) => self.phase_elapsed >= *secs,
                // External triggers fire via `notify_external`, not here.
                PhaseTriggerCondition::External(_) => false,
            };
            hit.then_some((trig.to, trig.lock))
        });
        match fired {
            Some((to, lock)) => self.fire(to, lock),
            None => Vec::new(),
        }
    }

    /// Fire any `External(gate)` trigger eligible from the current phase. The
    /// gauntlet / scripted hook (R2's encounter script drives this).
    ///
    /// A gate says a thing once, so one that arrives in a tell beat is not
    /// dropped: it is asked of the phase that the beat leads to, and the beat
    /// then leads to where the gate goes.
    pub fn notify_external(&mut self, gate: &str) -> Vec<BossPhaseEvent> {
        if matches!(self.phase, BossEncounterPhase::Dormant | BossEncounterPhase::Death) {
            return Vec::new();
        }
        let from = self.pending.unwrap_or(self.phase);
        let hit = self.triggers.iter().find_map(|trig| {
            if !trig.matches_from(from) {
                return None;
            }
            match &trig.when {
                PhaseTriggerCondition::External(g) if g == gate => Some((trig.to, trig.lock)),
                _ => None,
            }
        });
        match hit {
            Some((to, lock)) if self.transition_lock > 0.0 => {
                self.transition_lock = self.transition_lock.max(lock);
                self.pending = Some(to);
                vec![BossPhaseEvent::TransitionLockStarted { to }]
            }
            Some((to, lock)) => self.fire(to, lock),
            None => Vec::new(),
        }
    }

    fn fire(&mut self, to: BossEncounterPhase, lock: f32) -> Vec<BossPhaseEvent> {
        if lock > 0.0 {
            self.transition_lock = lock;
            self.pending = Some(to);
            vec![BossPhaseEvent::TransitionLockStarted { to }]
        } else {
            self.enter(to)
        }
    }

    fn enter(&mut self, to: BossEncounterPhase) -> Vec<BossPhaseEvent> {
        if to == self.phase {
            return Vec::new();
        }
        let from = self.phase;
        self.phase = to;
        self.phase_elapsed = 0.0;
        vec![BossPhaseEvent::PhaseChanged { from, to }]
    }
}

#[cfg(test)]
mod phase_mechanism_tests;

/// Per-spawn boss tweaks: the data behind "spawn boss X with tweaks Z at
/// position Y".
///
/// Carried on the spawned boss entity and read at seed time by
/// `update_boss_encounters` (hp / size / phase triggers) and by
/// `sync_boss_encounter_entities` (the encounter opt-out). `Default` is no
/// tweaks (use the archetype profile).
#[derive(bevy::prelude::Component, Clone, Debug, Default, serde::Serialize)]
pub struct BossOverrides {
    /// Override max HP (also the starting HP). `None`  the profile's `max_hp`.
    pub max_hp: Option<i32>,
    /// Override the combat/contact box size. `None` uses the profile's
    /// `combat_size`.
    pub combat_size: Option<ambition_platformer2d_core::Vec2>,
    /// Override the intrinsic phase triggers as data. `Some(vec![])` means the
    /// boss never phases up (it fights to death, for example a boss reused as
    /// a plain tough enemy); `None` uses the profile-derived triggers.
    pub phase_triggers: Option<Vec<PhaseTrigger>>,
    /// Spawn the boss without an encounter wrapper, as a plain tough enemy:
    /// no HUD, no lock-walls, no win/lose (`sync_boss_encounter_entities`
    /// skips it). The creature still fights and dies normally.
    pub no_encounter: bool,
}
