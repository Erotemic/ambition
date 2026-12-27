//! Game-scoped consequences of participant death (ADR 0033).
//!
//! The engine publishes the death fact; the owning game declares what follows
//! with [`ambition_platformer2d_world::scoped_rules::DeclareRulesExt::declare_rules`], and
//! [`ambition_platformer2d_world::scoped_rules::RulesScope`] selects which rooms a declaration governs, while
//! [`DeathPolicy`](ambition_characters::actor::DeathPolicy) separately controls
//! whether a body's full damage meter kills it. Level reset is roster-level
//! policy through [`LevelReset`], not a consequence attached to one participant.

use bevy::prelude::*;

/// One game's death rules, declared in a
/// [`DeclaredRules`](ambition_platformer2d_world::scoped_rules::DeclaredRules) under the
/// [`RulesScope`](ambition_platformer2d_world::scoped_rules::RulesScope) it governs. Unclaimed rooms
/// use [`DeathRules::default`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathRules {
    /// Seconds a participant's death holds before its consequence runs — the
    /// window content may fill with presentation.
    ///
    /// this does NOT freeze the world, and must never grow into that. In
    /// NSMB the other player is still playing while this one's death animation
    /// runs, so an interlude that held the world would be wrong the moment a
    /// second participant existed. It is strictly THIS participant's window. A
    /// game that wants the world to hold still claims a time scale, which is a
    /// separate statement anything can make.
    pub interlude: f32,
    /// When the level goes back to how it started.
    pub level_reset: LevelReset,
    /// Seconds a participant that falls while another participant plays
    /// waits, beyond `interlude`, before it returns: a partner that falls in
    /// that time makes a full-party wipe, which a return at once would never
    /// leave room for.
    pub recovery_wait: f32,
}

/// What a kill does to the world in one game's rooms, declared in a
/// [`DeclaredRules`](ambition_platformer2d_world::scoped_rules::DeclaredRules): the world holds still
/// `freeze_s` past the blow (the impact freeze) and the screen shakes
/// `shake_px`. A game that declares none has no kill beat.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KillBeat {
    pub freeze_s: f32,
    pub shake_px: f32,
    /// How fast the dead go down. Absent: as their art and gravity say.
    #[serde(default)]
    pub pace: DeathPace,
}

/// How fast a dead body goes down in one game's rooms. It is for the bodies a
/// player defeats on the way: a boss and a player keep their own timing.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathPace {
    /// How many times as fast as authored the death row plays.
    pub row: f32,
    /// A row that is longer than this after `row` plays in this time.
    pub longest_row_s: f32,
    /// What a dead body's gravity is multiplied by.
    pub fall: f32,
}

impl Default for DeathPace {
    fn default() -> Self {
        Self { row: 1.0, longest_row_s: f32::INFINITY, fall: 1.0 }
    }
}

impl DeathPace {
    /// Seconds a row authored for `row_s` plays.
    pub fn row_seconds(&self, row_s: f32) -> f32 {
        (row_s / self.row).min(self.longest_row_s)
    }

    fn is_usable(&self) -> bool {
        self.row.is_finite() && self.row > 0.0 && self.longest_row_s > 0.0 && self.fall.is_finite() && self.fall > 0.0
    }
}

impl KillBeat {
    /// Whether the runtime can use each of its numbers.
    pub(crate) fn is_usable(&self) -> bool {
        self.freeze_s.is_finite() && self.freeze_s >= 0.0 && self.shake_px.is_finite() && self.shake_px >= 0.0 && self.pace.is_usable()
    }
}

/// How a participant's death looks in one game's rooms, declared in a
/// [`DeclaredRules`](ambition_platformer2d_world::scoped_rules::DeclaredRules):
/// the effect drawn where the body is taken when its death window opens, and
/// the one drawn where it comes back into play. A pack names the rows; a game
/// that declares none draws neither.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathLook {
    #[serde(deserialize_with = "fx_by_name")]
    pub departure: ambition_vfx::FxId,
    #[serde(deserialize_with = "fx_by_name")]
    pub arrival: ambition_vfx::FxId,
    /// Seconds into its death after which the body is no longer drawn: the
    /// departure has taken it (a door that shuts on it). Absent: the body is
    /// drawn for the whole window, as its death row plays.
    #[serde(default)]
    pub taken_after_s: Option<f32>,
}

/// What a participant's death costs in one game's rooms (PLAYER-DEATH, Q174's
/// default): the gate network's insurance takes `coins` from the wallet, and
/// what it took lies where the body was taken until someone fetches it. A
/// wallet that cannot pay goes into debt for the rest, and the next currency
/// earned pays the debt first. A game that declares none charges nothing.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathFee {
    pub coins: i32,
    /// The renderer target the lying coins are drawn with. Absent: a coin.
    #[serde(default)]
    pub parcel_art: Option<String>,
}

/// An effect row by its authored name; an empty name names nothing.
fn fx_by_name<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<ambition_vfx::FxId, D::Error> {
    let name = <String as serde::Deserialize>::deserialize(deserializer)?;
    if name.trim().is_empty() {
        return Err(serde::de::Error::custom("an effect row is named by a non-empty name"));
    }
    Ok(ambition_vfx::FxId::new(&name))
}

impl Default for DeathRules {
    /// The conservative answer for a room whose game said nothing: hold for
    /// nothing, reset nothing.
    ///
    /// and it is the right answer for a versus arena, which is why an
    /// unclaimed room is safe. A stage that has no level to put back wants
    /// [`LevelReset::Never`], and a match ruleset that owns its own respawn
    /// (Smash's stocks) wants no interlude in front of it.
    fn default() -> Self {
        Self {
            interlude: 0.0,
            level_reset: LevelReset::Never,
            recovery_wait: 0.0,
        }
    }
}

impl DeathRules {
    /// The classic single-player answer, and the one most games want: hold for
    /// the death beat, then put the level back.
    ///
    /// Named as a constructor because "very very easy to opt in" is a design
    /// requirement, not a nicety — a game should not have to know the
    /// roster vocabulary to get the behaviour every platformer has.
    pub fn replay_level_after(interlude: f32) -> Self {
        Self {
            interlude,
            level_reset: LevelReset::WhenNoParticipantRemains,
            recovery_wait: 0.0,
        }
    }
}

/// When does the LEVEL go back? A question about the roster, never about one
/// death.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelReset {
    /// Never on a death. A versus round, an arena, a multiplayer level that
    /// outlives its participants — the ruleset acts on the death itself and the
    /// level is none of death's business.
    #[default]
    Never,
    /// When the participant who died was the last one standing.
    ///
    /// NSMB and single-player Mary-O are this same value. Co-op resets
    /// when a player dies and every other player is already dead; a roster of one
    /// meets that condition on the first death.
    WhenNoParticipantRemains,
}

/// Where a fallen participant comes back while a partner still plays: a
/// session's choice, frozen when the session is prepared (the player's
/// co-op setting, PARTNER-RECOVERY).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[component(immutable)]
pub enum ParticipantRecovery {
    /// At its room's respawn point while a partner holds that room; alone in
    /// its room, the room goes back with it (COOP-RECOVERY).
    #[default]
    AtRespawnPoint,
    /// Beside a living partner, in the partner's room, and no room goes back
    /// while anyone plays. With nobody in play it is the wipe, as before.
    BesidePartner,
}

/// This participant's attempt is over, and the world must not act on the
/// body.
///
/// While it is held: no control frame, no hurtbox, nothing teleports the body,
/// nothing heals it, nothing resets its anim, and the world's reset gates skip
/// it.
///
/// The ACTOR path has always known this — its gate is written `em.health.alive() && …`, with a
/// comment saying so — and the PLAYER path never got the same guard.
///
/// and it makes "she dies where she died" free. The pose pin, the anim
/// re-arm, the spent-life latch and the scripted control/immunity grants in
/// Mary-O's death beat all existed to claw the body back from a respawn that had
/// already happened. Nothing moves her now, so there is nothing to pin.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutOfPlay;

/// The open window between a participant's death and its consequence.
///
/// Rides the BODY rather than the level, because it is that participant's
/// window: in co-op one player's death beat plays while the other is still
/// running the level.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct DeathInterlude {
    /// Seconds left before the consequence runs. The window closes at zero.
    pub remaining: f32,
    /// This window still owes the game its consequence. Armed when the window
    /// opens, spent once when it closes.
    ///
    /// As a debt the window carries, it rides the same snapshot as the rest of the window, and
    /// spending it is idempotent because it is a STATE rather than an observation of the
    /// previous frame.
    pub consequence_pending: bool,
}

impl DeathInterlude {
    /// Is the window still open? While it is, the death row plays and the
    /// consequence has not run.
    pub fn open(&self) -> bool {
        self.remaining > 0.0
    }
}

/// Count the open windows down on the SIM clock, and play the death row for as
/// long as one is open.
///
/// ⭐ IT LIVES WITH THE COMPONENT IT TICKS. It sat in the monolith's session
/// module while `DeathInterlude` was declared here, which meant the crate that
/// OPENS a window could not advance one — so the stocks beat that needed the
/// same countdown built a second one rather than reach up a layer for this.
/// Nothing in it needs the monolith: a clock, the window, and the anim fact.
///
/// arming the death animation is the ENGINE's job now. `death_anim_timer`
/// had exactly one writer in the workspace — Mary-O's beat — which re-armed it
/// EVERY TICK because the engine's respawn called `BodyAnimFacts::reset()` on
/// the very frame she died. Nothing resets it out from under the interlude any
/// more, and every game's death row plays without each one discovering the timer
/// for itself. The anim view already reads it (`v.dead = death_anim_timer > 0.0`),
/// so "dead" and "out of play with a window open" are now the same fact.
pub fn tick_death_interlude(
    time: Res<ambition_time::WorldTime>,
    mut windows: Query<(
        Entity,
        &mut DeathInterlude,
        Option<&mut ambition_characters::actor::BodyAnimFacts>,
    )>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let shared_dt = time.sim_dt();
    for (body, mut window, anim) in &mut windows {
        let dt = shared_dt * freeze.scale_of(body);
        if window.remaining > 0.0 {
            window.remaining = (window.remaining - dt).max(0.0);
        }
        // only while the window is OPEN. The component OUTLIVES the window
        // (it carries the consequence debt until the body restarts), so arming
        // unconditionally would hold every corpse in its death row forever.
        if let Some(mut anim) = anim {
            if window.open() {
                // At least one frame's worth, so the row is visible on the frame
                // the window closes rather than blinking out one tick early —
                // the same `.max(dt)` Mary-O's beat carried.
                anim.death_anim_timer = window.remaining.max(dt);
            }
        }
    }
}

// ⛔ IT LIVED AT THE ACTOR MONOLITH'S CRATE ROOT UNTIL 2026-08-26, and it was
// never that crate's fact: the runtime, two demos and five app tests read it,
// and its `DeathCause` is built from `HitSource` — combat's own vocabulary,
// beside `BodyKnockedOut` and the death rules in this very module.
//
// ⛔⛔ AND `shared_tangle` COULD NOT TAKE IT, which is the part worth writing
// down. That is where the safe-position memory went an hour earlier and the
// reflex is to send everything there — but `DeathCause` carries
// `ambition_platformer2d::combat::HitSource`, and shared_tangle does not depend on combat.
// Moving it there would have pointed a FOUNDATIONAL crate upward at a domain,
// which is the edge shared_tangle exists to avoid. The destination follows the
// VOCABULARY the type is built from, not the last place a move succeeded.
/// Sandbox-side actor-death notification. Emitted from `death_respawn_player`
/// the frame a controlled actor's HP drops to zero and it respawns at the room
/// spawn. The encounter system reads this through `MessageReader` to fail any
/// in-flight encounter (despawn mobs, drop the lock wall, re-arm the trigger)
/// without sandbox-runtime polling.
///
/// Named for the *actor* role, not "player": the relativity principle wants
/// death framed as a fact about whichever controlled actor died, so this stays
/// correct when more than the local player can die (multiplayer / scripted
/// actors). Today only the controlled player routes through it.
///
/// `pos` carries the impact location for downstream consumers (vfx, future
/// death-replay tooling). `cause` carries the attribution — what dealt the
/// killing blow — so causality exists for future death-replay / multiplayer
/// kill-credit without a downstream consumer having to reconstruct it from the
/// raw [`crate::HitEvent`] stream. Today the encounter system ignores both.
///
/// Replaces the previous `player_died_pending` bool — the Vec-collector →
/// `MessageWriter` pattern matches the rest of the sim → presentation seam
/// (`SfxMessage` / `VfxMessage` / `DebrisBurstMessage`).
#[derive(Message, Clone, Debug)]
pub struct ActorDiedMessage {
    /// WHO died.
    ///
    /// this message carried no victim at all, so a consumer could only take the last death
    /// and assume it was theirs. ⛔ THAT WARNING IS HISTORY, not current behaviour:
    /// `open_death_interlude` reads `death.victim` and queries that entity, so
    /// nothing takes the last death and hopes. The paragraph is kept because the
    /// NEXT sentence is still live — an `Entity` is a same-frame identity.
    ///
    /// an `Entity` is a SAME-FRAME identity, not a durable one. Bevy
    /// recycles indices, so this is right for a consumer filtering "was that my
    /// body, this tick" and wrong for a replay or a peer. A durable
    /// victim identity — participant, or the body's stable
    /// `PresentationSourceId` — is what multiplayer attribution will need, and
    /// naming that here is the point of writing it down rather than discovering
    /// it later.
    pub victim: bevy::prelude::Entity,
    pub pos: ambition_platformer2d_core::Vec2,
    pub cause: DeathCause,
}

/// Attribution for an actor death — what dealt the killing blow.
///
/// Compact by design: the killing hit's [`crate::HitSource`] category plus the
/// attacker entity when the source carries one (player-side hits do; enemy /
/// boss / hazard sources identify by category only today — threading their
/// dealing entity is the deeper actor-attribution work). Reuses `HitSource`
/// rather than a parallel enum so a new attack source needs no second edit.
#[derive(Clone, Debug, PartialEq)]
pub struct DeathCause {
    /// The killing hit's source category (melee / projectile / hazard / …).
    pub source: crate::HitSource,
    /// The entity that dealt the killing blow, when known.
    pub attacker: Option<bevy::prelude::Entity>,
}
