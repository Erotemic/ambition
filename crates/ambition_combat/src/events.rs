//! Combat message/event vocabulary and small shared value types.

use super::*;


#[derive(Clone, Copy, Debug)]
pub struct FeatureCombatTuning {
    pub enemy_attack_windup: f32,
    pub enemy_attack_active: f32,
    pub boss_attack_windup: f32,
    pub boss_attack_active: f32,
}

/// Default attack-phase timings (seconds). Single source of truth, shared by
/// [`FeatureCombatTuning::default`] and `FeelTuning::default` (which
/// projects them back out via `FeelTuning::feature_combat_tuning`).
pub const DEFAULT_ENEMY_ATTACK_WINDUP: f32 = 0.36;
pub const DEFAULT_ENEMY_ATTACK_ACTIVE: f32 = 0.20;
pub const DEFAULT_BOSS_ATTACK_WINDUP: f32 = 0.52;
pub const DEFAULT_BOSS_ATTACK_ACTIVE: f32 = 0.32;

impl Default for FeatureCombatTuning {
    fn default() -> Self {
        Self {
            enemy_attack_windup: DEFAULT_ENEMY_ATTACK_WINDUP,
            enemy_attack_active: DEFAULT_ENEMY_ATTACK_ACTIVE,
            boss_attack_windup: DEFAULT_BOSS_ATTACK_WINDUP,
            boss_attack_active: DEFAULT_BOSS_ATTACK_ACTIVE,
        }
    }
}

/// Victim reaction mode for `HitEvent`s landing on a player. Ignored
/// for non-player targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitMode {
    /// Normal combat damage: preserve the room and apply knockback
    /// plus hitstun.
    #[default]
    Knockback,
    /// Lava / spike-pit style recovery: put the player back on the
    /// last safe platform.
    SafeRespawn,
}

// Combat remains the event vocabulary's front door; producers keep naming them from here.
pub use ambition_platformer2d_core::hit_response::{HitKnockback, HitKnockbackMagnitude};

/// Relationship/AI stimuli observed by actors.
///
/// Damage systems should emit facts such as "this actor was damaged by that
/// entity". Aggression/relationship systems decide whether that means fight,
/// flee, ignore, call for help, or future faction-specific behavior.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorStimulus {
    DamagedBy {
        actor: Entity,
        source: Option<Entity>,
        damage: i32,
    },
    /// The actor was explicitly challenged to a fight (e.g. the player picked
    /// the "challenge" dialogue option). Provokes the actor into combat
    /// unconditionally — bypassing the strike-threshold gate that `DamagedBy`
    /// respects — because the challenge IS the deliberate consent to fight.
    ///
    /// ⛔ THE VARIANT SAYS A PLAYER CHALLENGED; `challenger` SAYS WITH WHICH
    /// BODY. `challenger` is the body the player talked through, the chase
    /// target and grudge; while the player possesses a body, it is that body,
    /// and it wears that body's faction, not the player's.
    Challenged {
        actor: Entity,
        challenger: Option<Entity>,
    },
}

// Cross-system gameplay effects use typed messages with focused consumers.
// Do not reintroduce a generic effect enum or side-channel vectors.

/// Apply one batch of save flags through the quest owner. No system can
/// observe a partial batch. The consumer publishes one optional result after
/// all changes and their quest mirrors are applied.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SetFlagsRequested {
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
    pub changes: Vec<(String, bool)>,
    /// The room and tick a body's act in a room set it from, when it was one
    /// (a pickup, a chest, a death, a switch, a room's cutscene). Where rooms
    /// rewind alone, such a write is held until that tick is confirmed
    /// ([`HeldFlagWrites`]). `None` for a cutscene of the whole world, and
    /// anything else no one room owns.
    pub written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
}

/// The quest events rooms queued within the rewind horizon (a pickup's
/// `ItemCollected`), each with its room and tick, its quest cause, and the
/// event's label, in the order queued (SIMULATION-ISLANDS ISL-2d). A rewind of
/// the room retracts each cause, and not where a later event with the same
/// label stands: that one would have moved the step had this one not.
///
/// Rollback state with a real value: a pickup changes it on a tick.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestCausesInRooms {
    causes: Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, String, String)>,
}

impl QuestCausesInRooms {
    /// The cause an event with `label` queued from `written` is queued under.
    pub fn cause_of(written: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, label: &str) -> String {
        format!("quest event {label} from room {} at tick {}", written.room.ordinal(), written.tick)
    }

    /// Log an event with `label` queued from `written`, and return its cause.
    pub fn record(&mut self, written: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, label: String) -> String {
        let cause = Self::cause_of(written, &label);
        self.causes.push((written, cause.clone(), label));
        cause
    }

    /// Drop the causes no rewind can reach at tick `now`, and return them, so
    /// the quest registry can forget them.
    pub fn prune(&mut self, now: u64) -> Vec<String> {
        ambition_platformer2d_shared_tangle::lifecycle::take_beyond_the_horizon(&mut self.causes, now, |(at, ..)| at.tick)
            .into_iter()
            .map(|(_, cause, _)| cause)
            .collect()
    }

    /// `room` rewinds to `saved_at`: take out the causes it logged after that
    /// tick, newest first, each with whether a later event with the same
    /// label still stands.
    pub fn retract_room(
        &mut self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        saved_at: u64,
    ) -> Vec<(String, bool)> {
        ambition_platformer2d_shared_tangle::lifecycle::take_rewound_superseded(
            &mut self.causes,
            room,
            saved_at,
            |(written, ..)| *written,
            |later, taken| later.2 == taken.2,
        )
        .into_iter()
        .map(|((_, cause, _), superseded)| (cause, superseded))
        .collect()
    }

    /// Entity-free value projection.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.causes.len() as u64);
        for (written, cause, label) in &self.causes {
            put_u64(&mut bytes, u64::from(written.room.ordinal()));
            put_u64(&mut bytes, written.tick);
            put_str(&mut bytes, cause);
            put_str(&mut bytes, label);
        }
        checksum_bytes(&bytes)
    }
}

/// Save-flag writes from rooms that rewind alone, held until their tick is
/// confirmed, and what each settled write replaced (CW3).
///
/// A room that rewinds alone does not write the shared save from a tick it
/// may simulate again: its flag write is held here, a rewind of the room
/// takes back what it held after its save, and the world applies the rest
/// once the confirmed boundary passes their tick, in the order written. So a
/// flag another room acts on is never taken back. Each settled write keeps
/// the value it replaced for the rewind horizon, so a room replaying a tick
/// before it reads the flag as it read live ([`Self::present_as_of`]).
///
/// Not rollback state: under one rollback authority nothing is held.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldFlagWrites {
    held: Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, String, bool)>,
    /// `(tick, flag, before)`: the live tick a held write applied on, and the
    /// value it replaced.
    replaced: Vec<(u64, String, bool)>,
    /// The live values of the replaced flags while a room replay presents
    /// older ones.
    live: Option<Vec<(String, bool)>>,
}

impl HeldFlagWrites {
    /// Writes waiting for their tick to be confirmed.
    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Whether settling has work: a write to apply or a replaced row to age.
    pub fn has_work(&self) -> bool {
        !self.held.is_empty() || !self.replaced.is_empty()
    }

    /// Hold a write of `id` to `on` from `written`.
    pub fn hold(&mut self, written: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, id: String, on: bool) {
        self.held.push((written, id, on));
    }

    /// `room` rewinds to `saved_at`: drop what it held after that tick.
    pub fn retract_room(&mut self, room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, saved_at: u64) {
        self.held.retain(|(written, ..)| !written.retracted_by(room, saved_at));
    }

    /// Take the held writes `confirmed` says no room can simulate again, in
    /// the order written, and forget replaced rows beyond the rewind horizon.
    pub fn take_settled(&mut self, now: u64, confirmed: impl Fn(u64) -> bool) -> Vec<(String, bool)> {
        ambition_platformer2d_shared_tangle::lifecycle::take_beyond_the_horizon(&mut self.replaced, now, |(tick, ..)| *tick);
        let (ready, waiting) = std::mem::take(&mut self.held).into_iter().partition(|(written, ..)| confirmed(written.tick));
        self.held = waiting;
        ready.into_iter().map(|(_, id, on)| (id, on)).collect::<Vec<_>>()
    }

    /// Note that a settled write of `id` replaced `before` on live tick `now`.
    pub fn note_replaced(&mut self, now: u64, id: String, before: bool) {
        self.replaced.push((now, id, before));
    }

    /// Before a replayed tick `tick`: the value each replaced flag had when
    /// that tick ran live, as `(flag, value)`. A write settles at the end of
    /// a live tick and is read from the next one, so a flag reads the value
    /// its first write settled on `tick` or later replaced, or its live value.
    /// The first call of a replay keeps the live values for [`Self::live_values`].
    pub fn present_as_of(&mut self, tick: u64, current: impl Fn(&str) -> bool) -> Vec<(String, bool)> {
        let live = self.live.get_or_insert_with(|| {
            let mut ids: Vec<String> = self.replaced.iter().map(|(_, id, _)| id.clone()).collect();
            ids.sort();
            ids.dedup();
            ids.into_iter().map(|id| { let on = current(&id); (id, on) }).collect()
        });
        live.iter()
            .map(|(id, on)| {
                let then = self.replaced.iter().find(|(at, flag, _)| *at >= tick && flag == id).map_or(*on, |(_, _, before)| *before);
                (id.clone(), then)
            })
            .collect()
    }

    /// After a replay: the live values [`Self::present_as_of`] kept.
    pub fn live_values(&mut self) -> Vec<(String, bool)> {
        self.live.take().unwrap_or_default()
    }
}

/// Where a save-flag write goes: held, when it comes from a room that
/// rewinds alone, or applied now by the caller ([`HeldFlagWrites`]).
#[derive(bevy::ecs::system::SystemParam)]
pub struct FlagHold<'w> {
    held: Option<bevy::prelude::ResMut<'w, HeldFlagWrites>>,
    islands: Option<bevy::prelude::Res<'w, ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>>,
}

impl FlagHold<'_> {
    /// Hold a write of `id` to `on` from `written` where rooms rewind alone
    /// ([`ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands`]),
    /// or give it back for the caller to apply now: a write no room owns, or
    /// any write under one rollback authority.
    pub fn hold_or_apply(
        &mut self,
        id: String,
        on: bool,
        written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
    ) -> Option<(String, bool)> {
        match (written, self.held.as_deref_mut(), self.islands.is_some()) {
            (Some(written), Some(held), true) => {
                held.hold(written, id, on);
                None
            }
            _ => Some((id, on)),
        }
    }
}

/// Standalone audio-only gameplay effect. Use typed presentation vectors for
/// sounds that also imply VFX/progression, and this message for bare audio.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct GameplaySfxRequested {
    pub id: ambition_sfx::SfxId,
    pub pos: ae::Vec2,
    /// The live room it sounds in; `None` reaches every listener.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// Why a room reset fired. Lets a consumer treat a player DEATH differently from
/// a deliberate MANUAL reset — e.g. the portal adapter preserves the player's gun
/// portals across a death but clears them on a manual reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomResetReason {
    /// The player died / fell out of the world (engine-raised reset). Portals are
    /// PRESERVED so a death doesn't wipe the player's gun-portal setup.
    PlayerDeath,
    /// A deliberate reset: the manual delete-key reset or a scripted room replay.
    /// The gun's portals are cleared (authored level portals are always spared by
    /// `clear_portals_on_reset`). Default so any plain construction clears.
    #[default]
    Manual,
}

/// A room replay admitted into the lifecycle commit slot.
///
/// `Some(subject)` records a transition carrying that body; `None`
/// records a bodyless room reconstitution. Both are admitted operations.
/// Replay consequences listen to this event, never to a request that
/// may still be refused. `admit_room_replay` is the sole producer.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct RoomReplayAdmitted {
    /// Why the room is being replayed. Policy differs by it: a death preserves
    /// the player's placed gun portals, a deliberate retry clears them.
    pub reason: RoomResetReason,
    /// The body the replay is FOR, by its live identity (its id and its live
    /// room), resolved once at admission. The live room is part of the name
    /// because two live rooms can hold a body with the same id.
    ///
    /// ⛔ NOT RE-DERIVED LATER, for the reason `RoomTransitionIntent` gives
    /// about its own subject: control can move, end, or the body can die during
    /// the wait. `None` only where a composition genuinely has no controlled
    /// body and the replay is a room rebuild with nobody in it.
    pub subject: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    /// An admitted request asked for a re-fight of the room's bosses. Content
    /// that owns a re-fight (cut-rope's "try again") reads it here, and only
    /// here: a refused request leaves nothing behind.
    pub refight: bool,
    /// The replay is a checkpoint restore (a death's resume, or a New Game).
    /// A consequence kept since the checkpoint goes back wherever it happened,
    /// as the bag does, except in the [`Self::spared`] rooms.
    pub to_checkpoint: bool,
    /// The live rooms a checkpoint restore does not take back: those another
    /// participant holds. A death is local to its participant and room (Q151),
    /// so Bob's boss defeat in his live room stays when Alice dies in hers.
    /// Empty for a New Game, which restarts the whole session, and for an
    /// ordinary replay, which is of one room.
    pub spared: Vec<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    /// The participants a checkpoint restore does not take back: every one
    /// but the participant whose death it is. A defeat one of them won stays
    /// also after its room retired, except in the dying participant's own
    /// room (Q151). Empty for a New Game and for an ordinary replay.
    pub spared_participants: Vec<ambition_characters::control::PlayerSlot>,
}

/// The replay of a checkpoint restore whose room was published, while its
/// consequences run ([`RestoreConsequences`]).
///
/// ⛔⛔ A CHECKPOINT RESTORE IS NOT ANNOUNCED AT ITS ADMISSION. The admission
/// pins this value with the operation (`AcceptedRestore::replay`). Until
/// 2026-10-05 the admission wrote it as a message, and fourteen systems acted
/// on it before the room was prepared: the subject went back to spawn and the
/// boss was undefeated in the save. A restore that was then cancelled had
/// changed the live world (review 2026-10-05, P1). Now the consequences run
/// when the room's publication is accepted, before the old room is replaced,
/// and a restore that ends without a commit has changed nothing.
///
/// Present only while [`RestoreConsequences`] runs.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct CommittedRestoreReplay(pub RoomReplayAdmitted);

/// The replay of the checkpoint restore being pinned
/// (`lifecycle::CheckpointDomainPin`): who it is for and who it spares. A
/// domain's pin reads it to decide what the restore keeps. Absent for a
/// restore with no replay (the session-start resume).
///
/// Present only while that schedule runs. It is not an announcement either:
/// a pin system writes its pin and nothing else.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct ReplayUnderPin(pub RoomReplayAdmitted);

/// The consequences of a checkpoint restore whose room publication was
/// accepted: the same systems that answer an admitted [`RoomReplayAdmitted`],
/// run one time with [`CommittedRestoreReplay`] as their replay. Run by the
/// publication (`verify_and_publish`) after its verdict and before the old room
/// is replaced, so each system sees the world the replay was admitted against,
/// as it did at the admission.
#[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RestoreConsequences;

/// The order in [`RestoreConsequences`], the order of the simulation phases
/// the same systems run in for an ordinary replay.
#[derive(bevy::ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RestoreConsequenceSet {
    /// `ContentRoomReplayResetSet`: what the content and the horizon take back
    /// (boss defeats and their rewards, timers, consumed occurrences).
    ReplayContent,
    /// `RoomReplayConsequences`: the subject back at spawn.
    Subject,
    /// `RoomTransition`: the residue of the attempt, and the content room
    /// resets (arena, portals, gravity).
    RoomReset,
    /// Later phases: hits, departures.
    Gameplay,
}

/// The replays a consequence answers: in the simulation, the admitted
/// [`RoomReplayAdmitted`] messages; in [`RestoreConsequences`], the one
/// [`CommittedRestoreReplay`] and no message.
///
/// ⛔ ONLY THE PINNED REPLAY IN THAT SCHEDULE. Its copy of each system has its
/// own message cursor, and a message an ordinary replay wrote this frame is
/// already answered by the simulation's copy.
#[derive(bevy::ecs::system::SystemParam)]
pub struct AdmittedReplays<'w, 's> {
    messages: bevy::ecs::message::MessageReader<'w, 's, RoomReplayAdmitted>,
    committed: Option<Res<'w, CommittedRestoreReplay>>,
}

/// Run condition of a system that answers [`AdmittedReplays`]: a replay
/// message waits, or a committed restore's replay is pinned. Otherwise its
/// reader would yield nothing. It peeks the channel rather than reading it
/// (see `ambition_platformer2d_core::a_message_waits`).
pub fn a_replay_is_admitted(
    messages: Option<Res<bevy::ecs::message::Messages<RoomReplayAdmitted>>>,
    committed: Option<Res<CommittedRestoreReplay>>,
) -> bool {
    committed.is_some() || messages.is_some_and(|messages| !messages.is_empty())
}

impl AdmittedReplays<'_, '_> {
    /// Each replay to answer now.
    pub fn read(&mut self) -> Box<dyn Iterator<Item = &RoomReplayAdmitted> + '_> {
        match &self.committed {
            Some(committed) => Box::new(std::iter::once(&committed.0)),
            None => Box::new(self.messages.read()),
        }
    }
}

/// "A fresh attempt at this room begins here" — the union of a room LOAD and an
/// admitted room REPLAY, as one question.
///
/// ⭐ THIS EXISTS BECAUSE THE UNION WAS DERIVED IN FOUR PLACES AND ONE OF THEM
/// GOT IT WRONG. Per-attempt state — a broken brick, a spent power block, a
/// tripped monitor, a queued player hit — must be retracted both when the room
/// is rebuilt by a load and when an admitted replay redoes the attempt in place.
/// Every consumer of that fact was reading the two messages itself and
/// re-solving the same cursor rule below, in its own words.
///
/// ⚠ It answers "in ANY room" or "in a named definition", never "in which live
/// room". Per-attempt state that must be kept per live room
/// (`AttemptScoped`: the broken bricks, spent power blocks and spent monitors)
/// is keyed by `LiveRoomInstance` and reads no message; a queued player hit is
/// the remaining customer.
///
/// ⛔⛔ THE CURSOR RULE, which is the whole reason this is a type and not a
/// convention: BOTH readers must be drained EVERY frame, unconditionally. The
/// natural spelling short-circuits —
///
/// ```ignore
/// let crossed = replays.read().count() > 0 || loads.read().count() > 0; // ⛔ WRONG
/// ```
///
/// — and a `MessageReader` whose cursor does not advance re-reads that message
/// on a later frame, retracting state a second time for a boundary that was
/// already handled. Three of the four call sites carried a comment warning about
/// exactly this; the fourth (`void_pending_player_hits_at_lifecycle_boundaries`)
/// was written with the short-circuit and the comments could not stop it.
/// ⇒ Here the two `.count()` calls are bound to locals BEFORE the `||`, so both
/// cursors always advance and a caller cannot reintroduce the defect.
///
/// ⚠ NOT every replay reader wants this. Most `RoomReplayAdmitted` readers
/// deliberately do NOT answer a load — retracting a boss defeat
/// or a gravity override on an ordinary room entry would undo progress the
/// player kept. The two messages are different facts and this is only their
/// union; a system that wants one of them should still say so.
#[derive(bevy::ecs::system::SystemParam)]
pub struct FreshAttempt<'w, 's> {
    loads: bevy::ecs::message::MessageReader<
        'w,
        's,
        ambition_platformer2d_world::rooms::RoomLoaded,
    >,
    replays: AdmittedReplays<'w, 's>,
}

impl FreshAttempt<'_, '_> {
    /// Did a fresh attempt begin this frame, in ANY room?
    ///
    /// The right question for state that is per-attempt but not per-room: you
    /// can only stand in one room, so any boundary re-arms everything.
    pub fn began(&mut self) -> bool {
        let loaded = self.loads.read().count() > 0;
        let replayed = self.replays.read().count() > 0;
        loaded || replayed
    }

    /// Did a fresh attempt begin this frame for the NAMED room?
    ///
    /// A replay is always in the room you are in, so it counts regardless; only
    /// the load leg is filtered.
    pub fn began_in(&mut self, room_id: &str) -> bool {
        // ⛔⛔ `fold`, NOT `any`. `any` STOPS AT THE FIRST MATCH, leaving later
        // messages unread -- which is precisely the cursor defect this type was
        // built to make unrepresentable, committed inside the type itself. A
        // GPT review found it 2026-09-05. `fold` visits every message, so the
        // cursor is fully drained whatever the answer turns out to be.
        let loaded = self
            .loads
            .read()
            .fold(false, |seen, message| seen || message.room_id == room_id);
        let replayed = self.replays.read().count() > 0;
        loaded || replayed
    }
}

impl RoomReplayAdmitted {
    /// A replay admitted for nobody in particular — the room comes back, and no
    /// body is returned to spawn. The ordinary shape for a fixture, and the real
    /// shape for a composition with no controlled body.
    ///
    /// ⛔ There is deliberately no `Default`. A replay's subject and reason are
    /// both decisions, and a default would let a producer forget to make either.
    pub fn because(reason: RoomResetReason) -> Self {
        Self {
            reason,
            subject: None,
            refight: false,
            to_checkpoint: false,
            spared: Vec::new(),
            spared_participants: Vec::new(),
        }
    }

    /// Mark this replay as a checkpoint restore ([`Self::to_checkpoint`]).
    #[must_use]
    pub fn to_the_checkpoint(mut self) -> Self {
        self.to_checkpoint = true;
        self
    }

    /// A checkpoint restore that leaves these live rooms as they are.
    #[must_use]
    pub fn sparing(
        mut self,
        rooms: Vec<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Self {
        self.spared = rooms;
        self
    }

    /// A checkpoint restore that leaves what these participants won.
    #[must_use]
    pub fn sparing_participants(
        mut self,
        participants: Vec<ambition_characters::control::PlayerSlot>,
    ) -> Self {
        self.spared_participants = participants;
        self
    }

    /// A deliberate retry with no named subject.
    pub fn manual() -> Self {
        Self::because(RoomResetReason::Manual)
    }

    /// Name the body this replay is for.
    #[must_use]
    pub fn for_subject(
        mut self,
        subject: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
    ) -> Self {
        self.subject = Some(subject);
        self
    }
}

/// Runtime HUD banner state owned directly by Bevy ECS.
///
/// Gameplay systems either mutate this resource directly or emit
/// [`GameplayBannerRequested`] when their parameter list is already large.
///
/// A banner is shown to every player ([`Self::show`]) or to the views of one
/// live room ([`Self::show_in`]): a chest opened in Alice's room is not
/// announced in Bob's (ISL-1b).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GameplayBanner {
    /// The banner every player sees.
    pub text: String,
    pub timer: f32,
    /// Each live room's banner, for the players whose view frames it.
    pub rooms: std::collections::BTreeMap<
        ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        (String, f32),
    >,
}

impl GameplayBanner {
    /// Show `text` to every player.
    pub fn show(&mut self, text: impl Into<String>, duration: f32) {
        self.text = text.into();
        self.timer = duration.max(0.0);
    }

    /// Show `text` to the players of `room`, or to every player with `None`.
    pub fn show_in(
        &mut self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        text: impl Into<String>,
        duration: f32,
    ) {
        match room {
            Some(room) => {
                self.rooms.insert(room, (text.into(), duration.max(0.0)));
            }
            None => self.show(text, duration),
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.timer = 0.0;
        self.rooms.clear();
    }

    /// Whether the banner every player sees is up.
    pub fn visible(&self) -> bool {
        self.timer > 0.0 && !self.text.is_empty()
    }

    /// The banner a player whose view frames `room` sees: the room's own,
    /// else the one every player sees.
    pub fn visible_in(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<&str> {
        room.and_then(|room| self.rooms.get(&room))
            .filter(|(text, timer)| *timer > 0.0 && !text.is_empty())
            .map(|(text, _)| text.as_str())
            .or_else(|| self.visible().then_some(self.text.as_str()))
    }

    /// Every banner up, in any room or for every player.
    pub fn shown(&self) -> impl Iterator<Item = &str> {
        self.visible()
            .then_some(self.text.as_str())
            .into_iter()
            .chain(self.rooms.values().filter(|(text, timer)| *timer > 0.0 && !text.is_empty()).map(|(text, _)| text.as_str()))
    }

    /// Whether any banner shows or holds a timer to run down.
    pub fn is_up(&self) -> bool {
        self.timer > 0.0 || !self.text.is_empty() || !self.rooms.is_empty()
    }

    pub fn tick(&mut self, dt: f32) {
        self.timer = (self.timer - dt).max(0.0);
        if self.timer <= 0.0 {
            self.text.clear();
        }
        for (_, timer) in self.rooms.values_mut() {
            *timer = (*timer - dt).max(0.0);
        }
        self.rooms.retain(|_, (_, timer)| *timer > 0.0);
    }
}

/// Message form for indirect banner requests.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct GameplayBannerRequested {
    pub text: String,
    pub duration: f32,
    /// The live room whose players see it; `None` shows it to every player.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

impl GameplayBannerRequested {
    /// A banner for every player.
    pub fn new(text: impl Into<String>, duration: f32) -> Self {
        Self {
            text: text.into(),
            duration,
            room: None,
        }
    }

    /// A banner for the players of `room` (`None`: every player).
    pub fn in_room(
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        text: impl Into<String>,
        duration: f32,
    ) -> Self {
        Self {
            text: text.into(),
            duration,
            room,
        }
    }
}

/// Semantic cause of a live strike and each [`HitEvent`] it resolves. Attacker identity comes from
/// [`HitEvent::attacker`], victim routing from the named target, and launch
/// strength from authored hit data. Add new attack causes here rather than
/// creating parallel hit channels.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitSource {
    /// A body-owned strike — a swing, a slash, a lunge corridor. Whose swing
    /// it is comes from [`HitEvent::attacker`]; how hard it lands comes from the
    /// attacker's own weight and the strike's authored [`HitKnockback`].
    #[default]
    Melee,
    /// A fired shot. Kept distinct from [`Self::Melee`] because a victim
    /// genuinely wants to know whether it took a contact swing or a ranged shot
    /// — that is a real difference in the world, unlike who fired it.
    Projectile,
    /// A body's own footprint harmed what it touched — walking into an
    /// enemy, a star-powered runner flattening what it passes through, a charger
    /// that rams a wall and bursts. Contact harm runs in both directions and
    /// always has; the striker is whoever's footprint it was.
    Contact,
    /// Environmental hazard (spike, lava, falling debris). Victim reaction
    /// depends on [`HitEvent::mode`] — `SafeRespawn` returns the body to the
    /// last safe platform; `Knockback` applies hitstun + knockback.
    Hazard,
    /// The body left the world past the stage's blast margin — the pit, the
    /// void, the blast zone. Distinct from [`Self::Hazard`] because nothing
    /// touched this body: the stage simply ended, and whoever knocked it out
    /// there is credited by [`HitEvent::attacker`], not by geometry. A platform
    /// fighter scores on exactly this source, so collapsing it into `Hazard` (as
    /// the kernel's reset gate once did) makes the genre unbuildable.
    LeftTheWorld,
    /// A rebound from room geometry. The hit names the feature that
    /// supplied that geometry. Body rebounds use a resolved body hit.
    Pogo,
}

impl HitSource {
    /// Whether this unresolved strike still needs victim resolution.
    /// Resolved `HitTarget::Body` events already name their victim.
    pub fn seeks_victims(&self) -> bool {
        matches!(
            self,
            HitSource::Melee
                | HitSource::Projectile
                | HitSource::Pogo
                | HitSource::Contact
        )
    }

}

/// The resolved recipient of a hit, or its non-body feature remainder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitTarget {
    /// One pre-resolved body victim. Explicit victim identity is the complete routing answer.
    Body(bevy::prelude::Entity),
    /// Orb-AABB match (pogo). Only the breakable whose AABB
    /// approximately equals `volume` is hit; actors / bosses are
    /// skipped.
    OrbMatch,
    /// Remainder of a strike after body victims were resolved by identity.
    /// Consumers must scan only non-body targets here or bodies receive duplicate damage.
    /// TODO(compat-remove): remove once bosses and breakables are directly resolvable victims.
    ///
    /// ⚠ THE PROJECTILE ROAD NO LONGER WRITES THIS — see [`Self::Feature`].
    /// Melee and area callers still do, and they have their own scope: a swing
    /// legitimately hunts for everything it overlaps.
    UnresolvedFeatures,
    /// One pre-resolved NON-BODY recipient: a boss or a breakable, named by the
    /// contact that selected it.
    ///
    /// ⛔⛔ **IT EXISTS BECAUSE A BROADCAST CHOOSES A DIFFERENT VICTIM THAN THE
    /// CONTACT DID.** A projectile's swept contact picks the earliest feature it
    /// reaches; [`Self::UnresolvedFeatures`] then handed the applier a VOLUME and
    /// the applier damaged every breakable that volume overlapped — so one shot
    /// through two adjacent crates broke both, and which boss a multi-part
    /// encounter credited was a query-order answer. A direct contact fixes its
    /// recipient before damage; this is that recipient.
    ///
    /// ⚠ EXACTLY ONE RECEIVER OWNS IT. A boss and a breakable cannot be the same
    /// entity, so the two folds are disjoint by construction; a consumer that
    /// found both would be a diagnostic, not a broadcast fallback.
    Feature(bevy::prelude::Entity),
}

/// One hit waiting in the cross-frame FIFO, with the STABLE IDENTITIES of the
/// two bodies it connects.
///
/// ⛔⛔ THE IDS EXIST BECAUSE THE CHECKSUM CANNOT ASK THE WORLD. A registered
/// checksum is a bare `fn(&T) -> u64` with no `World`, so the only identity it
/// can see is whatever the queue itself carries — and the queue carried
/// `Entity`, which is allocator identity and must never be hashed. So the
/// projection reduced the attacker to `is_some()` and the victim to the tag
/// `Body`, and "A hits X" fingerprinted the same as "B hits Y" with every other
/// field equal. The desync oracle could not see WHO a staged hit connects,
/// which is most of what a staged hit is.
///
/// ⭐ RESOLVED AT STAGING, WHERE THE WORLD IS IN HAND. Both are written once, by
/// the one system that fills this queue, and then rewound with it — so they
/// cannot drift from the `Entity` handles beside them the way a lazily
/// recomputed copy would.
///
/// ⭐ THE ENTITIES ARE STILL THE RUNTIME ANSWER. `MapEntities` fixes them across
/// a rollback and the consumer routes on them exactly as before; these ids are
/// the FINGERPRINT's, not a second routing authority. One thing decides where a
/// hit lands.
///
/// ⚠ `None` MEANS UNIDENTIFIED, AND TWO UNIDENTIFIED BODIES STILL COLLIDE. Every
/// body in a composed match carries a `SimId`; a hand-built fixture can spawn one
/// that does not, and for those the oracle is no blinder than it was. Stated
/// rather than papered over with an allocator-derived fallback, which would trade
/// blindness for false desync reports.
#[derive(Clone, Debug)]
pub struct StagedPlayerHit {
    pub event: HitEvent,
    /// Who dealt it. `None` for a hit with no attacker entity, or one whose
    /// attacker carries no stable identity.
    pub attacker_id: Option<ambition_platformer2d_shared_tangle::sim_id::SimId>,
    /// Who it was routed to, for a `HitTarget::Body` hit. `None` for every
    /// target that names no body.
    pub victim_id: Option<ambition_platformer2d_shared_tangle::sim_id::SimId>,
}

/// Rollback-registered FIFO for victim-side hits that intentionally cross a frame boundary.
/// Bevy message buffers and reader cursors are not rollback state.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct PendingPlayerHitEvents(pub Vec<StagedPlayerHit>);

impl bevy::ecs::entity::MapEntities for PendingPlayerHitEvents {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        for staged in &mut self.0 {
            let event = &mut staged.event;
            if let Some(attacker) = event.attacker.as_mut() {
                *attacker = mapper.get_mapped(*attacker);
            }
            if let HitTarget::Body(entity) = &mut event.target {
                *entity = mapper.get_mapped(*entity);
            }
        }
    }
}

/// An accepted spatial contact. Reception still owns damage and guard policy.
#[derive(Clone, Debug, PartialEq)]
pub struct HitContact {
    pub time: f64,
    pub point: ae::Vec2,
    pub normal: ae::Vec2,
    pub target_path: Vec<u32>,
}

impl From<&ae::frame::material_cast::SampledPieceHit> for HitContact {
    fn from(hit: &ae::frame::material_cast::SampledPieceHit) -> Self {
        Self { time: hit.world_time, point: hit.point, normal: hit.normal, target_path: hit.target_path.clone() }
    }
}

/// Canonical world-space hit message. `target` states the victim-resolution mode.
#[derive(Message, Clone, Debug)]
pub struct HitEvent {
    /// Source identity and credit, retained through deferred reception.
    pub origin: Option<crate::HitOrigin>,
    pub properties: ambition_hit_spec::HitProperties,
    /// An accepted contact for the named recipient. Area queries have none.
    pub contact: Option<HitContact>,
    /// World-space volume the hit covers. For broadcast / orb-match
    /// hits this is the broadcast / orb volume; for resolved single-
    /// victim hits this is the volume at the impact location. A
    /// [`CombatVolume`] so an attack can carry an effect-shaped (rotated
    /// or convex) hitbox; the common case is still an axis-aligned box
    /// (`Aabb` converts via `.into()`).
    pub volume: ae::CombatVolume,
    /// Where `volume` is when a portal pair cut it
    /// (`docs/planning/engine/portals-a-body-in-two-places.md`): its pieces,
    /// a part of it carried through a pair among them. Empty: `volume` is
    /// whole, where it is. Ask [`Self::meets`], not `volume`.
    pub pieces: Vec<ae::frame::thread::VolumePiece>,
    /// Damage to apply.
    pub damage: i32,
    /// Who or what dealt the hit.
    pub source: HitSource,
    pub attacker: Option<bevy::prelude::Entity>,
    /// The live room the hit happens in, when the writer knows it apart from
    /// the attacker. Read it through [`Self::live_room`].
    ///
    /// ⛔ A SEPARATE FIELD, NOT A USE OF `attacker`. A bomb's blast and a
    /// shot's landing splash have a place and no attacker. Without this, a
    /// hit that names no victim and no attacker is in the sole live room, and
    /// in no room when two are live, so it hits nothing. `None` means "the
    /// attacker's room".
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    /// Hint for how the consumer resolves the victim. See
    /// [`HitTarget`].
    pub target: HitTarget,
    /// Reaction mode for player victims (`Knockback` / `SafeRespawn`).
    /// Ignored for non-player targets.
    pub mode: HitMode,
    /// Knockback carried by this hit. `None` means the hit does not push its victim.
    pub knockback: Option<HitKnockback>,
    /// The status this hit installs if its receiver accepts it, beside the
    /// launch rather than inside it: a status with no launch is still asked
    /// for (CR1).
    pub status: Option<ambition_hit_spec::HitStatus>,
    /// Target keys that have already been hit by this one-hit-per-
    /// target source. Empty for ordinary one-frame projectiles /
    /// hazards / pogos.
    pub ignored_targets: Vec<String>,
    /// Authored contact-sound id. `None` uses the victim feedback default.
    pub strike_sfx: Option<ambition_sfx::SfxId>,
    /// WHICH USE of the attacker's move produced this hit, when a move did.
    ///
    /// ⛔⛔ **THE VERDICT CHANNEL COULD NOT SAY, AND A LATE VERDICT WAS CREDITED
    /// TO THE MOVE THAT REPLACED THE ONE THAT EARNED IT.**
    /// `mark_move_playback_resolved_hits` keys on the attacker ENTITY alone,
    /// and one body plays one move after another on that entity, so a verdict
    /// draining after its move has been replaced landed on the successor. It
    /// travels from `AttackerMoveInstance` on the volume, through here, onto
    /// `ResolvedBodyHit` / `BlockedBodyHit`.
    ///
    /// ⛔ `Option<u32>` AND NOT `u32`, deliberately. This channel is broader
    /// than strikes — contact attrition, hazards, the blast zone — and `None`
    /// here means *no move claimed this*, never *instance 0*. A defaulted zero
    /// would credit the FIRST use of every move and be strictly worse than
    /// carrying nothing.
    pub attacker_move_instance: Option<u32>,
}

impl HitEvent {
    /// Return a contact only for the recipient that the spatial query selected.
    pub fn contact_for(&self, recipient: Entity) -> Option<&HitContact> {
        match self.target {
            HitTarget::Body(body) | HitTarget::Feature(body) if body == recipient => self.contact.as_ref(),
            _ => None,
        }
    }
    /// Test the hit against material in its current physical chart.
    pub fn meets_piece(&self, part: &ae::frame::thread::VolumePiece) -> bool {
        self.pieces.iter().any(|piece| piece.meets(part))
            || (self.pieces.is_empty()
                && part.meets(&ae::frame::thread::VolumePiece::whole(self.volume.clone())))
    }

    /// Test an explicit world-space region.
    pub fn meets(&self, part: &ae::CombatVolume) -> bool {
        self.meets_piece(&ae::frame::thread::VolumePiece::whole(part.clone()))
    }

    /// Place feedback between the material regions that meet.
    pub fn impact_on_piece(&self, part: &ae::frame::thread::VolumePiece) -> ae::Vec2 {
        let from = self
            .pieces
            .iter()
            .find(|piece| piece.meets(part))
            .map_or(self.volume.center(), |piece| piece.center());
        (from + part.center()) * 0.5
    }

    /// Does the hit reach the box `part`?
    pub fn meets_aabb(&self, part: ae::Aabb) -> bool {
        if self.pieces.is_empty() {
            return self.volume.intersects_aabb(part);
        }
        self.meets(&ae::CombatVolume::aabb(part))
    }

    /// Where the hit touches `part` (which it [`Self::meets`]): between the
    /// part and the piece of the hit that reaches it.
    pub fn impact_on(&self, part_center: ae::Vec2, part: &ae::CombatVolume) -> ae::Vec2 {
        let from = self.piece_meeting(part).map_or(self.volume.center(), |piece| piece.center());
        (from + part_center) * 0.5
    }

    /// Where the hit touches the box `part` (which it meets), for its spark:
    /// on the body, in the overlap of the box and the bounds of the piece of
    /// the hit that reaches it, on the side the blow came from (the knockback's
    /// `source_pos`, clamped into the overlap and eased a third of the way
    /// to its centre). A blade that covers the whole body would otherwise mark
    /// its middle. Half way between the two centres when the bounds miss.
    pub fn contact_on_box(&self, part: ae::Aabb) -> ae::Vec2 {
        let strike = self
            .piece_meeting(&ae::CombatVolume::aabb(part))
            .map_or_else(|| self.volume.bounds(), |piece| piece.world_volume().bounds());
        let (min, max) = (strike.min.max(part.min), strike.max.min(part.max));
        if !(min.x <= max.x && min.y <= max.y) {
            return (strike.min + strike.max + part.min + part.max) * 0.25;
        }
        let centre = (min + max) * 0.5;
        let Some(source) = self.knockback.as_ref().map(|knockback| knockback.source_pos) else {
            return centre;
        };
        source.clamp(min, max).lerp(centre, 1.0 / 3.0)
    }

    /// Get the contact and approach in the recipient chart.
    /// A native melee volume does not describe a swept blade edge.
    pub fn scenery_contact(
        &self, recipient: Entity, bounds: ae::Aabb, source: Option<ae::Vec2>,
    ) -> Option<(ae::Vec2, ae::Vec2)> {
        if let Some(contact) = self.contact_for(recipient) {
            return Some((contact.point, -contact.normal));
        }
        let target = ae::CombatVolume::aabb(bounds);
        let admitted = self.piece_meeting(&target);
        let attack = match admitted {
            Some(piece) => piece.world_volume().bounds(),
            None if self.pieces.is_empty() => self.volume.bounds(),
            None => return None,
        };
        let min = attack.min.max(bounds.min);
        let max = attack.max.min(bounds.max);
        if !min.cmple(max).all() {
            return None;
        }
        let contact = (min + max) * 0.5;
        let source = source.or(self.knockback.as_ref().map(|knockback| knockback.source_pos));
        let direction = if let Some(source) = source {
            let source = match admitted { Some(piece) => piece.carry(source).ok()?, None => source };
            (contact - source).normalize_or_zero()
        } else {
            (target.center() - (attack.min + attack.max) * 0.5).normalize_or_zero()
        };
        Some((contact, direction))
    }

    /// Map an authored launch direction into the chart of the hit piece.
    pub fn scenery_launch(&self, bounds: ae::Aabb) -> Option<ae::Vec2> {
        let direction = self.knockback.as_ref()?.launch_dir?.world();
        if self.pieces.is_empty() {
            return Some(direction);
        }
        self.piece_meeting(&ae::CombatVolume::aabb(bounds))?.carry_dir(direction)
            .ok()?.try_normalize()
    }

    fn piece_meeting(&self, part: &ae::CombatVolume) -> Option<&ae::frame::thread::VolumePiece> {
        let whole = ae::frame::thread::VolumePiece::whole(part.clone());
        self.pieces.iter().find(|piece| piece.meets(&whole))
    }

    /// The live room this hit is in: its own [`Self::room`], else its
    /// attacker's, else the sole live room. A hit that names no victim
    /// reaches only bodies of this room. Every consumer asks this one rule.
    pub fn live_room(
        &self,
        rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    ) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.room.or_else(|| {
            self.attacker
                .map_or_else(|| rooms.sole(), |attacker| rooms.of(attacker))
        })
    }
}

#[cfg(test)]
mod resolution_direction_tests {
    use crate::events::HitSource;

    /// Only unresolved strike causes seek victims; hazards and world exit arrive at a victim.
    #[test]
    fn a_strike_seeks_victims_and_the_world_does_not() {
        for hunting in [
            HitSource::Melee,
            HitSource::Projectile,
            HitSource::Pogo,
            HitSource::Contact,
        ] {
            assert!(hunting.seeks_victims(), "{hunting:?} is a strike looking for a victim");
        }
        for arriving in [HitSource::Hazard, HitSource::LeftTheWorld] {
            assert!(
                !arriving.seeks_victims(),
                "{arriving:?} happens TO a body; it is not out looking for one"
            );
        }
    }
}

#[cfg(test)]
mod fresh_attempt_cursor_tests {
    use super::*;
    use bevy::prelude::*;

    /// ⛔⛔ TWO MATCHING LOADS IN ONE FRAME MUST BOTH BE CONSUMED.
    ///
    /// `began_in` used `.any(..)`, which stops at the first match and leaves the
    /// rest of the frame's traffic in the reader. The second message would then
    /// be delivered on a LATER frame and read as another fresh attempt --
    /// retracting per-attempt state for a boundary that already happened. That
    /// is the exact cursor defect `FreshAttempt` exists to make unrepresentable,
    /// committed inside `FreshAttempt`. Found by a GPT review 2026-09-05.
    ///
    /// ⭐⭐ THE WITNESS IS TWO CALLS IN ONE FRAME, and the first version of this
    /// test could not see the defect at all. Writing two messages and reading
    /// across two `update()`s proved nothing: `add_message` registers the
    /// double-buffer sweep, so the message a short-circuit left behind is
    /// DROPPED before the next frame reads it, and the poisoned code returned
    /// the same answers as the fixed code. Asking twice in ONE frame is immune
    /// to that -- a fully drained reader must answer `false` the second time.
    #[test]
    fn began_in_drains_every_matching_load_not_just_the_first() {
        #[derive(Resource, Default)]
        struct Answers(Vec<bool>);

        let mut app = App::new();
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        app.add_message::<RoomReplayAdmitted>();
        app.init_resource::<Answers>();

        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<Messages<ambition_platformer2d_world::rooms::RoomLoaded>>()
                .write(ambition_platformer2d_world::rooms::RoomLoaded {
                    room_id: "cove".to_string(),
                });
        }

        fn ask_twice(mut attempt: FreshAttempt, mut seen: ResMut<Answers>) {
            seen.0.push(attempt.began_in("cove"));
            seen.0.push(attempt.began_in("cove"));
        }

        app.add_systems(Update, ask_twice);
        app.update();

        assert_eq!(
            app.world().resource::<Answers>().0.as_slice(),
            &[true, false],
            "the second ask in the SAME frame still saw a fresh attempt, so the \
             first ask stopped at the first matching message and left the rest of \
             the frame's traffic in the reader"
        );
    }
}

#[cfg(test)]
mod replay_gate_tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Answered(usize);

    fn answer(mut replays: AdmittedReplays, mut answered: ResMut<Answered>) {
        answered.0 += replays.read().count();
    }

    fn replay() -> RoomReplayAdmitted {
        RoomReplayAdmitted {
            reason: RoomResetReason::Manual,
            subject: None,
            refight: false,
            to_checkpoint: false,
            spared: Vec::new(),
            spared_participants: Vec::new(),
        }
    }

    /// A pass gated on [`a_replay_is_admitted`] answers every replay its
    /// [`AdmittedReplays`] would yield: an admitted message, and a committed
    /// restore's pinned replay, which comes with no message.
    #[test]
    fn a_gated_replay_answer_sees_both_roads() {
        let mut app = App::new();
        app.add_message::<RoomReplayAdmitted>();
        app.init_resource::<Answered>();
        app.add_systems(Update, answer.run_if(a_replay_is_admitted));
        app.update();
        assert_eq!(app.world().resource::<Answered>().0, 0);
        app.world_mut().write_message(replay());
        app.update();
        assert_eq!(app.world().resource::<Answered>().0, 1);
        app.insert_resource(CommittedRestoreReplay(replay()));
        app.update();
        assert_eq!(app.world().resource::<Answered>().0, 2);
    }
}
