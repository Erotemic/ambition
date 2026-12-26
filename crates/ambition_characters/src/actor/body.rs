//! Body-generic ECS vocabulary shared by player, enemy, NPC, and boss simulation.

use bevy::prelude::Component;

use super::Health;

/// Optional coin/credit wallet carried by a body.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BodyWallet {
    pub balance: i32,
}

/// Marks a body whose positive wallet balance absorbs one incoming hit.
///
/// The shared victim resolver spends the entire balance before HP or death is
/// evaluated, then publishes a `WalletShieldSpent` fact for game-specific
/// presentation. This is deliberately body vocabulary rather than a Sanic
/// special case: any persona may author a wallet-backed shield without adding
/// another damage pipeline.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BodyWalletShield;

impl BodyWallet {
    /// Credit the wallet. A negative `amount` stops at zero, and a wallet in
    /// debt (a negative balance, see [`Self::charge`]) pays the debt first.
    pub fn add(&mut self, amount: i32) {
        self.balance = self.balance.saturating_add(amount).max(self.balance.min(0));
    }

    /// Take a fee of `amount`: the coins the wallet holds pay first, and the
    /// rest is debt that later credits pay. The debt never grows past one fee.
    /// Returns the coins taken.
    pub fn charge(&mut self, amount: i32) -> i32 {
        let amount = amount.max(0);
        let paid = self.balance.clamp(0, amount);
        self.balance = self.balance.saturating_sub(amount).max(-amount).min(self.balance);
        paid
    }

    /// Spend `amount` if affordable; returns `true` and debits on success.
    pub fn try_spend(&mut self, amount: i32) -> bool {
        if amount >= 0 && self.balance >= amount {
            self.balance -= amount;
            true
        } else {
            false
        }
    }
}

/// How the accumulated-damage meter relates to death.
/// `BodyHealth::damage_taken` is the meter; this policy decides whether filling the pool kills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeathPolicy {
    /// The health pool kills the body when depleted.
    #[default]
    HpDepleted,
    /// The meter never kills by itself; world/OOB rules own death.
    /// The health pool stays full while accumulated damage may grow past 100%.
    Unbounded,
}

impl DeathPolicy {
    /// Whether filling the health pool kills this body.
    pub fn kills_at_max(self) -> bool {
        matches!(self, DeathPolicy::HpDepleted)
    }
}

/// The health component shared by every body.
/// The pool and accumulated-damage meter are distinct: under `Unbounded` the pool stays full
/// while the meter continues to grow.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyHealth {
    pub health: Health,
    /// Total damage this body has accumulated, uncapped — the smash-percent
    /// axis. Not derived from the pool: see the type docs for why it cannot be.
    accumulated: i32,
    /// Whether filling the pool kills this body. Travels WITH the health so
    /// every body has one, including the player.
    policy: DeathPolicy,
}

impl BodyHealth {
    /// Construct a fresh body under the default `HpDepleted` policy.
    pub fn new(health: Health) -> Self {
        Self {
            health,
            accumulated: 0,
            policy: DeathPolicy::default(),
        }
    }

    /// The same body under a declared death policy.
    pub fn with_policy(mut self, policy: DeathPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Restore health, accumulated damage, and death policy exactly from rollback state.
    pub fn restored(health: Health, damage_taken: i32, policy: DeathPolicy) -> Self {
        Self {
            health,
            accumulated: damage_taken,
            policy,
        }
    }

    pub fn policy(self) -> DeathPolicy {
        self.policy
    }

    /// Change death policy without changing the current accumulated-damage meter.
    pub fn set_policy(&mut self, policy: DeathPolicy) {
        self.policy = policy;
    }

    pub fn current(self) -> i32 {
        self.health.current
    }

    pub fn max(self) -> i32 {
        self.health.max
    }

    /// Accumulated damage this body has taken, uncapped. Knockback growth
    /// scales off this, so a heavily-damaged body launches farther under the
    /// same hit — and keeps launching farther past 100%.
    pub fn damage_taken(self) -> i32 {
        self.accumulated
    }

    /// The meter as a fraction of the pool, UNCLAMPED. `1.88` is a legal
    /// answer and is how a HUD prints `188%`; `Health::ratio` cannot express it
    /// because it clamps to `0..=1` and is about the POOL, not the meter.
    pub fn damage_percent(self) -> f32 {
        if self.health.max <= 0 {
            0.0
        } else {
            self.accumulated as f32 / self.health.max as f32
        }
    }

    /// Healing repays the meter as well as refilling the pool — otherwise a
    /// healed body would keep launching as if it were still hurt.
    pub fn heal(&mut self, amount: i32) {
        if amount > 0 {
            self.accumulated = (self.accumulated - amount).max(0);
        }
        self.health.heal(amount);
    }

    /// Apply damage and report whether this call killed the body.
    /// Accumulated damage advances independently of whether the pool is the death condition.
    pub fn damage(&mut self, amount: i32) -> bool {
        if self.health.invulnerable.any() || amount <= 0 {
            return false;
        }
        self.accumulated = self.accumulated.saturating_add(amount);
        if self.policy.kills_at_max() {
            self.health.damage(amount)
        } else {
            // Under `Unbounded`, the pool is not the death condition and does not drain.
            false
        }
    }

    /// A lethal hit: the meter takes `amount` and the pool empties, whatever
    /// health was left and whatever the death policy. Returns whether this
    /// call killed the body. The caller has already decided the hit lands.
    pub fn take_lethal(&mut self, amount: i32) -> bool {
        if !self.alive() {
            return false;
        }
        self.accumulated = self.accumulated.saturating_add(amount.max(0));
        self.health.current = 0;
        true
    }

    /// PAY health for something, never falling below `floor`.
    ///
    /// ⭐⭐ A COST IS NOT AN INJURY, and the whole reason this is not
    /// [`Self::damage`] is the list of things damage does that a price must not.
    /// Damage consults invulnerability — a fighter still holding respawn
    /// protection would get her special FREE, which is not a discount anybody
    /// authored. Damage reports a kill — a move that could end the match by
    /// being pressed is not a cost, it is a suicide button. And damage is
    /// attributed: something hit you.
    ///
    /// ⭐ WHAT IT KEEPS IS THE METER. Spending health advances `accumulated`
    /// exactly as an injury would, because in a platform fighter the meter is
    /// the real currency: a Medic who has bought three bursts of tempo launches
    /// farther for the rest of the stock, and that is the price. Charging the
    /// pool and not the meter would make the cost invisible at the only moment
    /// it matters.
    ///
    /// ⛔ IT PAYS WHAT IT CAN AFFORD. At or below the floor it takes nothing
    /// and the move still happens — deliberately. The alternative is a fighter
    /// whose special stops existing at low health, which is when she needs it;
    /// a body down to its last point of margin has already paid.
    ///
    /// Returns what was actually taken.
    pub fn spend(&mut self, amount: i32, floor: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let floor = floor.max(1);
        let affordable = (self.health.current - floor).max(0);
        let paid = amount.min(affordable);
        if paid == 0 {
            return 0;
        }
        self.health.current -= paid;
        self.accumulated = self.accumulated.saturating_add(paid);
        paid
    }

    /// STATE the meter outright — a ruleset placing a body at an authored
    /// starting damage."""
    ///
    /// ⛔⛔ NOT A HIT, AND THE DIFFERENCES ARE THE POINT. It does not consult
    /// invulnerability (nobody attacked), it does not drain the pool (a starting
    /// state is not an injury), and it does not report a death. Sudden death's
    /// 150% is the customer: both survivors are placed on the edge of a launch
    /// so the next clean connect ends the match, and routing that through
    /// [`Self::damage`] would refuse it for a body still holding respawn
    /// protection — which is exactly the body a level timeout can leave standing.
    ///
    /// ⛔ negative is clamped away: the meter is accumulated damage and there is
    /// no such thing as less than none.
    pub fn set_damage_taken(&mut self, damage: i32) {
        self.accumulated = damage.max(0);
    }

    /// Back to full: an empty meter and a full pool. The policy is a property of
    /// the body, not of its current state, so it survives.
    pub fn reset(&mut self) {
        self.accumulated = 0;
        self.health.reset();
    }

    pub fn alive(self) -> bool {
        self.health.alive()
    }
}

/// How long a body counts as recently struck after a registered strike.
///
/// One policy for every gameplay reader (bark dedup, chatter suppression), so
/// none of them depends on how long any flash is drawn.
pub const RECENT_STRIKE_SECS: f32 = 0.2;

/// The hitstun left, in seconds, below which a body no longer shows its hit
/// recoil ([`BodyCombat::shows_hit_recoil`]).
pub const RECOIL_PICTURE_MIN_HITSTUN: f32 = 0.05;

/// Shared combat-reaction and presentation status for every body.
/// Reaction timers use one decay and reset path across all controller/body kinds.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyCombat {
    /// Presentation flash (damage hit-blink) — the one field for every body,
    /// decayed for every body by [`Self::decay_reaction_timers`].
    ///
    /// ⛔ Presentation only. Its length is a visual choice made at each writer;
    /// gameplay that asks "was this body just hit" reads
    /// [`Self::recently_struck`], whose window is one stated policy.
    pub hit_flash: f32,
    /// Seconds left in this body's recent-strike window. Set to
    /// [`RECENT_STRIKE_SECS`] by [`Self::note_struck`] on every registered
    /// strike; bark dedup and chatter suppression read it.
    pub struck_recently: f32,
    /// How many strikes this body has registered ([`Self::note_struck`]),
    /// wrapping. A new value is a new hit: a recoil picture asks for its row
    /// with it, so a second hit on the same row starts the row again.
    pub struck_occurrence: u32,
    // Body reaction and control-lock timers.
    /// Unscaled seconds left in this body's hitstop.
    pub hitstop_timer: f32,
    /// THIS BODY OWES ONE AUTOMATIC DISPLACEMENT — banked while its hitlag
    /// runs, spent on the first step after the freeze lifts
    /// ([`ambition_platformer2d_core::TraversalAbilityTuning::asdi_step`]).
    ///
    /// The latch keeps the pending displacement until the first body step
    /// after the freeze ends. It does not depend on the timer step size.
    ///
    /// A fresh hit that re-arms the freeze mid-flight simply banks it again,
    /// which is right: that is a new hit and it owes its own displacement.
    ///
    /// ⭐ ONE PAYMENT PER FREEZE EPISODE, NOT PER HIT, and the `bool` states that
    /// exactly. Hits arriving during hitlag EXTEND one freeze rather than
    /// queueing behind it, so the body is displaced once when that episode ends
    /// — the beat a player actually reads. A per-hit counter would pay a
    /// multihit several displacements out of a single freeze, which is a
    /// different mechanic and not this one.
    pub asdi_owed: bool,
    /// The SDI scale of the contact that owns the remaining freeze. `None` is
    /// a freeze that no hit on this body owns (its own hit landed): the body
    /// does not shift.
    pub hitlag_sdi_scale: Option<f32>,
    /// Landing lag: the authored recovery an aerial move owes for touching
    /// down before it finished.
    ///
    /// A HARD control lock while positive, exactly like [`Self::recoil_lock_timer`] — and
    /// deliberately NOT that field.
    ///
    /// `0.0` for a body whose move authored no landing lag, which is every move
    /// that has not opted in — an aerial that lands is an ordinary landing
    /// unless the move says otherwise.
    pub landing_lag_timer: f32,
    /// Invulnerability window after taking damage.
    pub damage_invuln_timer: f32,
    /// The strike use that opened [`Self::damage_invuln_timer`]
    /// (`HitEvent::strike_use`), or `0` when something else did. The later
    /// pulses of that use are not held off by its own window.
    pub damage_invuln_use: u64,
    /// Partial-control penalty after knockback.
    pub hitstun_timer: f32,
    /// Short HARD control-lock at the start of a knockback (no input authority).
    pub recoil_lock_timer: f32,
    /// A HARD control lock while positive: the body lost a ledge to a trump
    /// (`ambition_combat::ledge_trump`), and the ruleset's
    /// `CombatRules::ledge_trump_lockout` says how long it cannot act. Its own
    /// field, for the reason [`Self::landing_lag_timer`] gives: the lock is
    /// shared and the cause is not.
    pub ledge_trump_lock_timer: f32,
    /// ASLEEP: a control status a MOVE put this body into, not a consequence of
    /// being hit.
    ///
    /// A HARD control lock while positive, exactly like
    /// [`Self::recoil_lock_timer`] — and deliberately NOT that field, for the
    /// reason the landing lag beside it gives: the LOCK is shared and the CAUSE
    /// is not. "Why is this fighter helpless" must keep one answer per cause, or
    /// presentation and a trace both have to guess.
    ///
    /// ⛔ NOT `BodyShieldState::break_timer` EITHER, which is the shortcut this
    /// field exists to refuse. That timer is the dizzy a broken guard owes and
    /// presentation draws it as one; a sleep borrowing it would render as a
    /// shield break and read in a trace as one.
    ///
    /// ⚠ ~~THIS IS A DISABLE, NOT YET A SLEEP~~ — HALF ANSWERED 2026-09-06, and
    /// the half that remains is named so the next reader knows which. It buys
    /// "cannot act for a duration" and wake-on-damage; the MASH ESCAPE now
    /// exists too (`ambition_demo_smash::paralysis::mash_out_of_holds` — a sleeping
    /// fighter's press burns 0.05s off this timer, one credit per tick, read
    /// off `ActorControl` because `apply_post_hit_input_gates` blanks the
    /// derived input while this is positive).
    ///
    /// ⛔ WHAT IS STILL MISSING IS THE POSE, and it is the half a PLAYER sees.
    /// ⚠ MEASURED RATHER THAN COUNTED OFF THIS `max`, because my first draft
    /// said "five causes, one silhouette" — a count of the SIM causes folded
    /// here, offered as a claim about presentation. **Three** of them lack a
    /// player-visible fact: this one, `landing_lag_timer` (published only to
    /// `combat_geometry_view`, a debugger's read-model) and `recoil_lock_timer`
    /// (which reaches presentation only as `LaunchedBodyFact::launch_beat_secs`,
    /// a field OF the launch row, so it cannot answer for a body that is not
    /// launched). Shieldstun has a shield flare, a guard break has a
    /// `GuardBreakBeat`, and launch/hitstun share one published fact.
    /// ⇒ So a slept fighter stands like one in landing lag or a recoil lock, and
    /// a 1v1 cannot tell those three apart. That is a presentation row and it is
    /// not expressible as a timer in a `max` — which is the sentence this
    /// comment has always been making, now about one thing instead of two.
    ///
    /// `0.0` for every body nothing has put to sleep, which is all of them
    /// until a move says otherwise.
    pub sleep_timer: f32,
    /// PARALYZED: seconds left in which this body is held where it was struck
    /// and cannot act (a hit with `HitStatusKind::Paralyze`). Unlike a sleep the body does
    /// not fall or drift: its step is frozen, as in hitlag, and the stun and
    /// recoil lock of the hit wait for the end of it ([`Self::is_paralyzed`]).
    /// A real hit ends it, and so does the game's mash rule. `0.0` for every
    /// body nothing has paralyzed.
    pub paralysis_timer: f32,
    /// BURIED: seconds left in which this body is driven into the floor it
    /// stood on (a hit with `HitStatusKind::Bury`). It is held where it is and cannot act;
    /// the burial REPLACES the hit's launch and stun, which its lowering
    /// drops. A real hit ends it, and so does the game's mash rule. Only the
    /// drawn body sinks ([`Self::is_buried`] is read by presentation): the
    /// body's box stays on the floor, so no collision is embedded. `0.0` for
    /// every body nothing has buried.
    pub bury_timer: f32,
    /// FROZEN: seconds left in which this body is encased (a `HitStatusKind::Freeze`
    /// hit) and cannot act or steer. Unlike a paralysis it is NOT held: the
    /// block keeps its hit's launch and falls and slides as a body does, so it
    /// is a gameplay freeze and not hitlag. A real hit shatters it, and the
    /// game's mash rule thaws it. `0.0` for every body nothing has frozen.
    pub freeze_timer: f32,
    /// CRUMPLING: seconds left in which this body sags where it stood (a
    /// `HitStatusKind::Crumple` hit), held and unable to act, before it collapses to
    /// the floor. Like a burial it REPLACES the hit's launch and stun. A real
    /// hit ends it, and that hit launches the body instead. `0.0` for every
    /// body nothing has crumpled.
    pub crumple_timer: f32,
    /// The collapse a crumple owes: set with the crumple, spent by the body
    /// step on the first step after the sag, which puts a body that has a
    /// floor game (`tumble_speed`) prone. Cleared with the crumple by a hit.
    pub crumple_collapse_owed: bool,
    /// SLOWED: seconds left in which this body moves at [`Self::slow_scale`]
    /// of its own speed (honey, glue). Not a control lock: the body acts and
    /// steers, only slower. Applied by [`Self::slow`]; the body step reads it
    /// ([`Self::move_speed_scale`]).
    pub slow_timer: f32,
    /// The fraction of its own speed a slowed body keeps. Read only while
    /// [`Self::slow_timer`] runs.
    pub slow_scale: f32,
    /// ARMOR: what an authored `WindowTag::Armor` window on the move this body
    /// is playing does to a hit that lands inside it. See [`ArmorPolicy`].
    ///
    /// Not invulnerability, and deliberately not carried as one: an armoured
    /// body IS hit and takes the damage, it simply does not answer for it — no
    /// launch, no hitstun, no recoil lock. It lives here rather than being
    /// threaded to the reaction because `apply_body_hit_reaction` already holds
    /// this component and both damage roads reach it; a parameter would have to
    /// be plumbed through two twelve-argument call chains and could be forgotten
    /// on one of them.
    ///
    /// DERIVED, republished every tick from the live `MovePlayback` by
    /// `ambition_platformer2d::combat::moveset::project_move_defense_windows` — so a move
    /// ending retracts it by being rewritten rather than by anyone remembering
    /// to clear it. With no window open it is the character's poise
    /// (`ActorTuning::resting_armor`). Never write it from anywhere else.
    ///
    /// ⛔⛤ **THIS WAS A `bool` AND A BOOLEAN CANNOT SAY WHAT S0.5 ASKS.**
    /// *"Suppress the reaction"* and *"suppress the reaction for hits under
    /// this size"* are the same bit in that encoding, so threshold armor was not
    /// a feature the type could hold badly — it was one the type could not hold
    /// at all. [`ArmorPolicy::Super`] is exactly the old `true` and
    /// [`ArmorPolicy::None`] exactly the old `false`.
    pub armor: ArmorPolicy,
    /// WHERE the last damaging hit landed on this body: px above its centre,
    /// along its own up (negative is below). Written by the hit resolver when
    /// a hit is accepted, never by an overlap. A picture fact: the recoil row
    /// is chosen from it, and no gameplay reads it.
    pub struck_height: f32,
    // ── Actor status / attack-timeline presentation ──
    pub training_dummy: bool,
}

/// What a move's armor window does to a hit that lands inside it.
///
/// ⭐⭐ **ARMOR IS ABOUT AUTHORITY, NOT DAMAGE, AND EVERY VARIANT KEEPS THAT.**
/// An armoured body IS hit and pays the percent in full; what it keeps is its
/// trajectory and its control — no launch, no carry, no hitstun, no recoil lock.
/// A variant that reduced damage would be a different mechanic wearing this
/// name.
///
/// ⛔ THE THRESHOLD IS THE HIT'S SIZE, NOT A POOL THAT DEPLETES. Nothing here
/// accumulates: each hit is judged alone, so two small hits never add up to a
/// break. That is the platform-fighter reading of "armor with a threshold" and
/// it is also the only one that survives rollback without a second authority
/// for how much armor is left.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum ArmorPolicy {
    /// No armor window is open. Exactly the old `armored: false`.
    #[default]
    None,
    /// SUPER ARMOR: every hit is absorbed, whatever it carries. Exactly the old
    /// `armored: true`, and the compatibility path the S0.5 contract preserves —
    /// `WindowTag::Armor` still lowers to this unless a move says otherwise.
    Super,
    /// Absorbs a hit that deals LESS than `breaks_at` damage; one at or above it
    /// breaks through and the body answers for it normally.
    ///
    /// ⚠ `>=` BREAKS, not `>`: an authored threshold reads as *"this much gets
    /// through"*, so a move authored to survive 9 damage and break on 10 is
    /// written `breaks_at: 10`.
    Damage { breaks_at: i32 },
}

// ⛔⛤ **THERE IS NO `Knockback { breaks_at }` VARIANT, AND ITS ABSENCE IS A
// MEASUREMENT RATHER THAN AN OMISSION (2026-09-12).** S0.5's contract asks for
// damage- AND knockback-threshold armor. The damage half is above. The knockback
// half cannot be written honestly against the code as it stands, for two
// reasons found by trying:
//
// 1. ⛔ **THE AUTHORED MAGNITUDE HAS TWO UNITS.**
//    `ae::hit_response::HitKnockbackMagnitude` is `FeelScale(f32)` — a
//    dimensionless multiplier over the VICTIM's own feel vector — or
//    `LaunchSpeed(f32)` in px/s, and its own doc says the split exists so that
//    *"an authored value such as `120.0 px/s` is not misread as a `120x` feel
//    multiplier."* A bare `breaks_at: f32` here would reintroduce exactly the
//    untyped scalar that type forbids, and a threshold that silently compares
//    against whichever unit arrived is a defect wearing a feature's name.
//
// 2. ⛔ **THE COMPARABLE QUANTITY EXISTS ONLY BELOW THIS GATE.** The one number
//    both units resolve to is the launch velocity, and
//    `ae::hit_response::knockback_velocity` is called AFTER the armor decision
//    in `apply_body_hit_reaction` — because the early return there also serves
//    the `knockback: None` case, which is D203's subject (*"no knockback is not
//    zero knockback"*: writing a zero launch erases the velocity a body already
//    had). Judging a knockback threshold means resolving first and deciding
//    second, which is a restructure of that function's control flow, not a new
//    variant.
//
// ⇒ **Whoever takes it decides which of those two roads to walk**, and it is a
// real choice: (a) split the early return so the `None` path leaves first and
// armor is judged on the RESOLVED launch in px/s, or (b) give the threshold the
// unit-bearing type and refuse a mismatch — which needs a ruling on what an
// author writes. Filed rather than guessed.

impl ArmorPolicy {
    /// Does this policy hold the body through a hit of this size?
    ///
    /// `damage` is what the hit dealt, which the caller has already paid out —
    /// armor never touches the percent.
    pub fn absorbs(self, damage: i32) -> bool {
        match self {
            Self::None => false,
            Self::Super => true,
            Self::Damage { breaks_at } => damage < breaks_at,
        }
    }

    /// Is any armor window open at all?
    ///
    /// ⚠ NOT "does it absorb this hit" — a threshold policy is ARMED and still
    /// lets a big hit through. Readers that only want to know whether the move
    /// declared armor (presentation, traces) want this; the damage road wants
    /// [`Self::absorbs`].
    pub fn is_armed(self) -> bool {
        !matches!(self, Self::None)
    }
}

impl BodyCombat {
    /// Time that a hit prevents all input. A later hit can end a status early.
    pub fn hit_lock_timer(&self) -> f32 {
        self.recoil_lock_timer
            .max(self.sleep_timer)
            .max(self.paralysis_timer)
            .max(self.bury_timer)
            .max(self.freeze_timer)
            .max(self.crumple_timer)
    }

    /// Hitstun alone permits limited control.
    pub fn hard_lock_timer(&self) -> f32 {
        self.hit_lock_timer()
            .max(self.landing_lag_timer)
            .max(self.ledge_trump_lock_timer)
    }

    /// Whether a hit is moving this body now: its recoil lock or its hitstun
    /// runs.
    ///
    /// The one rule for a beat two bodies share (a conversation, a pet): a
    /// hit breaks it because it MOVES a participant, so the signal is the
    /// control lock and not a health change. A poison tick leaves both bodies
    /// where they stand, and the beat goes on.
    pub fn is_knocked(&self) -> bool {
        self.recoil_lock_timer > 0.0 || self.hitstun_timer > 0.0
    }

    /// Whether this body is in hitstun now.
    pub fn is_in_hitstun(&self) -> bool {
        self.hitstun_timer > 0.0
    }

    /// Whether this body is asleep now.
    pub fn is_asleep(&self) -> bool {
        self.sleep_timer > 0.0
    }

    /// Whether this body is held by a paralysis now: its step is frozen and it
    /// cannot act.
    pub fn is_paralyzed(&self) -> bool {
        self.paralysis_timer > 0.0
    }

    /// Whether this body is buried now: held in the floor, unable to act.
    pub fn is_buried(&self) -> bool {
        self.bury_timer > 0.0
    }

    /// Whether this body is encased now: it cannot act, and it still moves.
    pub fn is_frozen(&self) -> bool {
        self.freeze_timer > 0.0
    }

    /// Whether this body is sagging in a crumple now.
    pub fn is_crumpling(&self) -> bool {
        self.crumple_timer > 0.0
    }

    /// Whether this body is held where it is by a reaction (a paralysis, a
    /// burial or a crumple's sag): its step is frozen.
    pub fn is_held_in_place(&self) -> bool {
        self.is_paralyzed() || self.is_buried() || self.is_crumpling()
    }

    /// Whether this body is currently in hitlag.
    pub fn is_in_hitlag(&self) -> bool {
        self.hitstop_timer > 0.0
    }

    /// The share of this step's proper interval the body's action may spend,
    /// in `[0, 1]`: [`Self::released_action_dt`] over `proper_dt`. Read BEFORE
    /// the timers decay. A step with no proper time releases all of nothing,
    /// unless a hold is running.
    pub fn released_action_share(&self, proper_dt: f32, unscaled_dt: f32) -> f32 {
        if proper_dt > 0.0 {
            (self.released_action_dt(proper_dt, unscaled_dt) / proper_dt).clamp(0.0, 1.0)
        } else if self.hitstop_timer > 0.0 || self.paralysis_timer > 0.0 {
            0.0
        } else {
            1.0
        }
    }

    /// The proper time this step releases to a body's recovery once its holds
    /// are spent, read BEFORE [`Self::decay_reaction_timers`] decrements them.
    ///
    /// Each hold is spent in its own units: hitstop in unscaled seconds,
    /// paralysis in proper seconds. With a proper-time rate `r = proper /
    /// unscaled`, hitstop `h` leaves `r * max(0, unscaled - h)`, not
    /// `proper - h`; the two agree only at `r == 1`. A zero rate releases
    /// nothing.
    pub fn released_action_dt(&self, proper_dt: f32, unscaled_dt: f32) -> f32 {
        let hitstop = self.hitstop_timer.max(0.0);
        let paralysis = self.paralysis_timer.max(0.0);
        // The hitstop remainder as proper seconds. With no unscaled step a
        // positive hitstop holds the whole of it.
        let hitstop_proper = if unscaled_dt > 0.0 {
            proper_dt * (hitstop / unscaled_dt)
        } else if hitstop > 0.0 {
            f32::INFINITY
        } else {
            0.0
        };
        let held = hitstop_proper.max(paralysis);
        let released = (proper_dt - held).max(0.0);
        // At a tick boundary, repeated subtraction can leave a few nanoseconds.
        // A step too short to change position can still cancel a grounded launch.
        if held > 0.0 && released <= f32::EPSILON { 0.0 } else { released }
    }

    pub fn vulnerable(&self) -> bool {
        self.damage_invuln_timer <= 0.0
    }

    /// Protect this body for at least `seconds` from every source.
    pub fn grant_protection(&mut self, seconds: f32) {
        self.damage_invuln_timer = self.damage_invuln_timer.max(seconds);
        self.damage_invuln_use = 0;
    }

    /// A strike registered on this body: open its recent-strike window.
    pub fn note_struck(&mut self) {
        self.struck_recently = RECENT_STRIKE_SECS;
        self.struck_occurrence = self.struck_occurrence.wrapping_add(1);
    }

    /// Was this body struck within [`RECENT_STRIKE_SECS`]?
    pub fn recently_struck(&self) -> bool {
        self.struck_recently > 0.0
    }

    /// Does this body show its hit recoil? The picture's question, asked by
    /// every recoil row: a hitstun with more than [`RECOIL_PICTURE_MIN_HITSTUN`]
    /// left. Gameplay that asks whether a body is still stunned reads
    /// `hitstun_timer` itself.
    pub fn shows_hit_recoil(&self) -> bool {
        self.hitstun_timer > RECOIL_PICTURE_MIN_HITSTUN
    }

    /// Slow this body to `scale` of its speed for `seconds`. A body already
    /// slowed keeps the longer time and the stronger slow.
    pub fn slow(&mut self, scale: f32, seconds: f32) {
        let scale = scale.clamp(0.05, 1.0);
        self.slow_scale = if self.slow_timer > 0.0 { self.slow_scale.min(scale) } else { scale };
        self.slow_timer = self.slow_timer.max(seconds);
    }

    /// The fraction of its own speed this body moves at now: 1 unless slowed.
    pub fn move_speed_scale(&self) -> f32 {
        if self.slow_timer > 0.0 {
            self.slow_scale.clamp(0.05, 1.0)
        } else {
            1.0
        }
    }

    /// Advance recovery in body proper time and hitstop in unscaled step time.
    /// Hitstop expiry must advance while the simulation clock is stopped.
    pub fn decay_reaction_timers(&mut self, proper_dt: f32, unscaled_dt: f32) {
        // ⛔⛔ THE STUN OF A HIT BEGINS WHEN ITS FREEZE ENDS. A body in hitlag
        // keeps its hitstun and its recoil lock whole: the launch they belong
        // to has not started yet. Decayed through the freeze, a hit's stun was
        // spent before the body moved (MEASURED 2026-10-31, `ko_envelope
        // feel`: a jab's 0.148 s of stun ran out one frame after its 8-frame
        // freeze), so a victim acted as soon as the freeze lifted, before the
        // attacker's move was over.
        // A freeze that ends inside this step leaves the rest of the step to
        // the stun.
        // A paralysis is a longer freeze of the same kind: the stun waits for
        // it as it waits for the hitlag.
        let thawed_dt = self.released_action_dt(proper_dt, unscaled_dt);
        self.damage_invuln_timer = (self.damage_invuln_timer - proper_dt).max(0.0);
        self.hit_flash = (self.hit_flash - proper_dt).max(0.0);
        self.struck_recently = (self.struck_recently - proper_dt).max(0.0);
        self.hitstun_timer = (self.hitstun_timer - thawed_dt).max(0.0);
        self.recoil_lock_timer = (self.recoil_lock_timer - thawed_dt).max(0.0);
        self.ledge_trump_lock_timer = (self.ledge_trump_lock_timer - proper_dt).max(0.0);
        self.sleep_timer = (self.sleep_timer - proper_dt).max(0.0);
        self.paralysis_timer = (self.paralysis_timer - proper_dt).max(0.0);
        self.bury_timer = (self.bury_timer - proper_dt).max(0.0);
        self.freeze_timer = (self.freeze_timer - proper_dt).max(0.0);
        self.crumple_timer = (self.crumple_timer - proper_dt).max(0.0);
        self.slow_timer = (self.slow_timer - proper_dt).max(0.0);
        self.hitstop_timer = (self.hitstop_timer - unscaled_dt).max(0.0);
        if self.hitstop_timer == 0.0 && !self.asdi_owed {
            self.hitlag_sdi_scale = None;
        }
        self.landing_lag_timer = (self.landing_lag_timer - proper_dt).max(0.0);
    }

    /// Clear reaction timers while preserving construction-owned `training_dummy`.
    ///
    /// `armored` is NOT cleared here and must not be: it is republished from the
    /// live move every tick, so clearing it would be undone within the frame and
    /// would read as a rule this function does not own.
    pub fn reset(&mut self) {
        self.hit_flash = 0.0;
        self.struck_recently = 0.0;
        self.hitstop_timer = 0.0;
        self.asdi_owed = false;
        self.hitlag_sdi_scale = None;
        self.damage_invuln_timer = 0.0;
        self.damage_invuln_use = 0;
        self.hitstun_timer = 0.0;
        self.recoil_lock_timer = 0.0;
        self.ledge_trump_lock_timer = 0.0;
        self.landing_lag_timer = 0.0;
        // A fighter who respawns still asleep from the stock before is helpless
        // on arrival with nothing on screen explaining why.
        self.sleep_timer = 0.0;
        // Nor held by a paralysis from the stock before.
        self.paralysis_timer = 0.0;
        // Nor buried, nor frozen.
        self.bury_timer = 0.0;
        self.freeze_timer = 0.0;
        // Nor crumpling, and it owes no collapse.
        self.crumple_timer = 0.0;
        self.crumple_collapse_owed = false;
        // A body put back to spawn is out of the honey.
        self.slow_timer = 0.0;
        self.slow_scale = 0.0;
    }
}

/// Start a body again at `spawn`: its movement state through
/// [`reset_body_clusters`](ambition_platformer2d_core::reset_body_clusters),
/// which also announces `BodyRestarted`, and its combat reactions through
/// [`BodyCombat::reset`], on the same tick. A caller that grants respawn
/// protection or a reset flash writes it after.
pub fn restart_body(
    model: &mut ambition_platformer2d_core::movement::MotionModel,
    clusters: &mut ambition_platformer2d_core::BodyClustersMut<'_>,
    combat: &mut BodyCombat,
    spawn: ambition_platformer2d_core::Vec2,
    facing: ambition_platformer2d_core::ResetFacing,
    air_jumps_default: u8,
) {
    ambition_platformer2d_core::reset_body_clusters(model, clusters, spawn, facing, air_jumps_default);
    combat.reset();
}

/// ACT2: the share of this step's interval a body's ACTION may spend, resolved
/// once at the reaction cut before hitstop and paralysis decay
/// (`advance_body_reactions`). Travel, move playback and the physical pose
/// clock each scale their own proper interval by it, so all three resume on
/// the step the stun starts to thaw instead of each reconstructing the held
/// fraction. Derived every step; a rollback rebuilds it at the same cut.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BodyActionStep {
    pub released: f32,
}

impl Default for BodyActionStep {
    fn default() -> Self {
        Self { released: 1.0 }
    }
}

impl BodyActionStep {
    /// The share a reader spends this step. A body held in place spends none;
    /// a body with no resolved step yet (built after the reaction cut) falls
    /// back to the post-decay hold, as the body step reads it.
    pub fn share(step: Option<&Self>, combat: &BodyCombat) -> f32 {
        if combat.is_held_in_place() {
            return 0.0;
        }
        match step {
            Some(step) => step.released,
            None if combat.is_in_hitlag() => 0.0,
            None => 1.0,
        }
    }
}

/// The sheet rows a petting body is drawn from, in preference order
/// ([`BodyAnimFacts::petting`]). The pet's script asks for the hand's place in
/// the same rows, so the place it plans for is of the row on screen.
pub const PETTING_CLIPS: &[&str] = &["pet", "interact", "idle"];

/// The sheet rows a petted body is drawn from, in preference order
/// ([`BodyAnimFacts::petted`]).
pub const PETTED_CLIPS: &[&str] = &["petted", "happy", "idle"];

/// How long the wall-jump push-off pose holds after the WallJump op fires: the
/// whole kick off the wall is drawn over it, and it clears before the apex of
/// the jump arc so the regular `Jump` row picks back up.
pub const WALL_JUMP_ANIM_HOLD_SECS: f32 = 0.3;

/// How long a landing may go on being drawn after the touchdown. Longer than
/// any authored landing row (Scout's hard landing runs 0.76 s); the row ends
/// itself at its authored end, and this only bounds the window.
pub const LAND_PICTURE_SECS: f32 = 1.0;

/// Time window for the air-jump row. The row can end before this window closes.
pub const AIR_JUMP_PICTURE_SECS: f32 = 1.0;

pub const BLINK_ARRIVAL_POSE_SECS: f32 = 0.34;

/// A short reaction to a change in the hold. This does not lock controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureReaction {
    Pummel,
    Escape,
    Release,
}

pub const CAPTURE_REACTION_SECS: f32 = 0.20;

/// The grip and claw follow the move clock, including hitstop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrabLine {
    pub grip: bevy::prelude::Vec2,
    pub tip: bevy::prelude::Vec2,
    pub phase: GrabLinePhase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GrabLinePhase {
    /// Fraction of the distance to the selected body or the clear tip.
    Cast(f32),
    Open,
    Retract,
    /// Fraction of the pull that has elapsed.
    Reel(f32),
}

/// Authoritative body-generic animation facts.
/// These fields are presentation-only and independent of gameplay reaction timers.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct BodyAnimFacts {
    pub capture_reaction: Option<(CaptureReaction, f32)>,
    /// Time remaining for the arrival pose of a movement blink.
    pub blink_arrival_left: f32,
    /// Time remaining for the slash animation row.
    pub slash_anim_timer: f32,
    /// Time remaining for the post-touchdown landing pose.
    pub land_anim_timer: f32,
    /// True when the landing was fast enough for the hard-impact row.
    pub land_anim_hard: bool,
    /// Seconds left in the landing's PICTURE window, which outlasts the
    /// gameplay hold above: the landing row plays to its authored end while
    /// the body stays still on the ground, on the clock
    /// [`Self::land_picture_secs`] reads. Armed with [`LAND_PICTURE_SECS`].
    pub land_picture_left: f32,
    /// Time remaining for the brief dash pre-roll pose.
    pub dash_startup_timer: f32,
    pub anim_prev_dashing: bool,
    /// Time remaining for the projectile-release `Shoot` pose. Armed by
    /// `charge_projectile_input` whenever a projectile request is accepted (any
    /// kind — Fireball/Hadouken/HadoukenSuper). Single-shot, short.
    pub shoot_anim_timer: f32,
    /// Set each frame by `charge_projectile_input` to mirror
    /// `PlayerProjectileState.charging.is_some()`. While true the
    /// player is holding a charge and the `Aim` row plays.
    pub aim_anim_active: bool,
    /// Time remaining for the wall-jump push-off pose. Armed by
    /// `arm_movement_anim_overlays` on a `MovementOp::WallJump` op. Distinct
    /// from `Jump` so the wall departure reads as a kick-off rather
    /// than a ground arc. The row plays over the hold
    /// ([`WALL_JUMP_ANIM_HOLD_SECS`]).
    pub wall_jump_anim_timer: f32,
    /// Time remaining in the air-jump picture window.
    pub air_jump_picture_left: f32,
    /// True during ascent from an air jump that can still play a fall entry.
    pub air_jump_apex_armed: bool,
    /// Time remaining in the air-jump fall-entry picture window.
    pub air_jump_fall_picture_left: f32,
    /// Time remaining for the interact-gesture pose. Armed when an
    /// interaction (door, NPC, pickup) consumes
    /// `interact_buffer_timer`.
    pub interact_anim_timer: f32,
    /// The body is petting another. A STATE mirror like `held`, not a timer:
    /// the pet's one record (the monolith's `PetBeat`) owns the gesture and
    /// its length, and its projection re-derives this every tick.
    pub petting: bool,
    /// The body is being petted: the other half of the same gesture.
    pub petted: bool,
    /// The body is curled into a persistent rolling ball (spin dash roll,
    /// morph ball). A STATE mirror like `aim_anim_active`, not a timer:
    /// whatever verb owns the curl re-derives it every frame, and the picker
    /// plays the looping `Roll` row while it holds.
    pub rolling: bool,
    /// Whether this body is currently held, re-derived each frame from the capture relation.
    /// The sim publishes this fact so presentation does not query combat relations directly.
    pub held: bool,
    /// Turn of the captive sprite in radians.
    pub capture_roll: f32,
    /// Whether this body currently holds another body.
    pub holding: bool,
    /// World positions of the grip and the end of the line.
    pub tether: Option<GrabLine>,
    /// Time remaining on the death pose, which may outlive the liveness transition itself.
    pub death_anim_timer: f32,
}

/// Advance a body's presentation overlay timers one frame.
///
/// ⭐⭐ **IT LIVES WITH THE COMPONENT IT TICKS, AND THAT MOVE IS A4's LAST NAMED
/// TASK (2026-09-12).** This was
/// `ambition_platformer2d_actor::body::movement_fx`, which meant the
/// monolith's `control/input_systems.rs` reached across into `crate::features`
/// for a function that touches **nothing but [`BodyAnimFacts`] fields and one
/// local constant**. Two callers, one import edge, and no reason for either.
///
/// ⛔⛤ **IT IS NOT COSMETIC, WHICH IS THE TRAP A4's OWN WORDING SET.** Measured
/// before the move: [`BodyAnimFacts`] is rollback-registered as
/// `actor.animation_facts`, so everything here writes **canonical simulation
/// state restored on every rewind** — this must run in the deterministic sim, and
/// must not be reclassified as presentation on the strength of the field names.
/// Strike geometry uses the move's clip and active window time.
///
/// ⚠ **ARMING LIVES ELSEWHERE ON PURPOSE.** `arm_movement_anim_overlays` and
/// `arm_ground_contact_anim_overlay` (`ambition_platformer2d_runtime::movement_fx`,
/// beside the body feedback system that calls them) read engine events; this
/// only DECAYS what they armed, and detects the dash rising
/// edge. ⚠ `death_anim_timer` additionally has a second writer that WINS while it
/// is armed: `ambition_combat::death_rules::tick_death_interlude` re-arms it every
/// frame the death window is open, so this decay governs it only afterward.
pub fn advance_body_anim_overlays(dashing: bool, anim: &mut BodyAnimFacts, frame_dt: f32) {
    /// Brief pre-roll for the dash startup pose (below the dash's own duration so
    /// the streaking dash row still gets airtime).
    const DASH_STARTUP_SECS: f32 = 0.05;

    // Op-armed poses just decay here (armed by attack / projectile / movement ops).
    anim.slash_anim_timer = (anim.slash_anim_timer - frame_dt).max(0.0);
    if let Some((beat, elapsed)) = anim.capture_reaction {
        let next = elapsed + frame_dt;
        anim.capture_reaction = (next < CAPTURE_REACTION_SECS).then_some((beat, next));
    }
    anim.blink_arrival_left = (anim.blink_arrival_left - frame_dt).max(0.0);
    anim.shoot_anim_timer = (anim.shoot_anim_timer - frame_dt).max(0.0);
    anim.wall_jump_anim_timer = (anim.wall_jump_anim_timer - frame_dt).max(0.0);
    anim.air_jump_picture_left = (anim.air_jump_picture_left - frame_dt).max(0.0);
    anim.air_jump_fall_picture_left = (anim.air_jump_fall_picture_left - frame_dt).max(0.0);
    anim.interact_anim_timer = (anim.interact_anim_timer - frame_dt).max(0.0);
    anim.death_anim_timer = (anim.death_anim_timer - frame_dt).max(0.0);

    anim.land_anim_timer = (anim.land_anim_timer - frame_dt).max(0.0);
    anim.land_picture_left = (anim.land_picture_left - frame_dt).max(0.0);

    // Dash rising edge: no dash last frame, a dash this frame.
    if dashing && !anim.anim_prev_dashing {
        anim.dash_startup_timer = DASH_STARTUP_SECS;
    } else {
        anim.dash_startup_timer = (anim.dash_startup_timer - frame_dt).max(0.0);
    }

    anim.anim_prev_dashing = dashing;
}


impl BodyAnimFacts {
    /// Whether the dash edge or an overlay timer needs a tick.
    ///
    /// Every timer that [`advance_body_anim_overlays`] decays must be in this
    /// test. If a timer is not here, it stops decaying while all the other
    /// timers are zero, and its pose stays until some other event arms a
    /// timer. The blink arrival timer was not here: the `BlinkIn` row stayed
    /// in the air until the landing armed `land_anim_timer`. The destructure
    /// has no `..`, so a new field does not compile until it is put in a group.
    pub fn overlays_need_advance(&self, dashing: bool) -> bool {
        let Self {
            // Timers that `advance_body_anim_overlays` decays.
            blink_arrival_left,
            slash_anim_timer,
            land_anim_timer,
            land_picture_left,
            dash_startup_timer,
            shoot_anim_timer,
            wall_jump_anim_timer,
            air_jump_picture_left,
            air_jump_fall_picture_left,
            interact_anim_timer,
            death_anim_timer,
            // The dash edge.
            anim_prev_dashing,
            // State mirrors and flags that this tick does not change.
            land_anim_hard: _,
            air_jump_apex_armed: _,
            aim_anim_active: _,
            petting: _,
            petted: _,
            rolling: _,
            held: _,
            capture_roll: _,
            holding: _,
            tether: _,
            capture_reaction,
        } = self;
        capture_reaction.is_some()
            || *anim_prev_dashing != dashing
            || [
                blink_arrival_left,
                slash_anim_timer,
                land_anim_timer,
                land_picture_left,
                dash_startup_timer,
                shoot_anim_timer,
                wall_jump_anim_timer,
                air_jump_picture_left,
                air_jump_fall_picture_left,
                interact_anim_timer,
                death_anim_timer,
            ]
            .into_iter()
            .any(|timer| timer.to_bits() != 0)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Seconds since the touchdown while the landing's picture window is
    /// open ([`Self::land_picture_left`]), and whether it was hard.
    pub fn land_picture_secs(&self) -> Option<(f32, bool)> {
        (self.land_picture_left > 0.0).then(|| (LAND_PICTURE_SECS - self.land_picture_left, self.land_anim_hard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_of_frozen_ticks_does_not_release_a_partial_step() {
        let dt = 1.0 / 60.0;
        let mut combat = BodyCombat { hitstop_timer: 19.0 * dt, ..Default::default() };
        for _ in 0..19 {
            assert_eq!(combat.released_action_share(dt, dt), 0.0);
            combat.decay_reaction_timers(dt, dt);
        }
        assert_eq!(combat.released_action_share(dt, dt), 1.0);
    }

    /// ACT2: a freeze that ends inside a step releases the rest of it in
    /// proper time. Hitstop is spent in unscaled seconds, so at a proper rate
    /// of 0.5 a 0.004 s remainder of a 0.016 s step leaves 0.012 unscaled
    /// seconds, which is 0.006 proper seconds, not `0.008 - 0.004`.
    #[test]
    fn a_freeze_that_ends_inside_a_step_releases_the_rest_in_proper_time() {
        let ending = BodyCombat { hitstop_timer: 0.004, ..Default::default() };
        assert!((ending.released_action_dt(0.008, 0.016) - 0.006).abs() < 1e-7);
        assert!((ending.released_action_share(0.008, 0.016) - 0.75).abs() < 1e-6);
        let held = BodyCombat { hitstop_timer: 0.02, ..Default::default() };
        assert_eq!(held.released_action_share(0.016, 0.016), 0.0);
        assert_eq!(BodyCombat::default().released_action_share(0.016, 0.016), 1.0);
    }

    /// Each decaying timer alone makes the overlay tick run. The blink arrival
    /// timer alone did not, so the `BlinkIn` pose held until the body landed.
    #[test]
    fn each_overlay_timer_alone_needs_an_advance() {
        assert!(!BodyAnimFacts::default().overlays_need_advance(false));
        let armed: [fn(&mut BodyAnimFacts); 10] = [
            |a| a.blink_arrival_left = 0.1,
            |a| a.slash_anim_timer = 0.1,
            |a| a.land_anim_timer = 0.1,
            |a| a.land_picture_left = 0.1,
            |a| a.dash_startup_timer = 0.1,
            |a| a.shoot_anim_timer = 0.1,
            |a| a.wall_jump_anim_timer = 0.1,
            |a| a.air_jump_picture_left = 0.1,
            |a| a.interact_anim_timer = 0.1,
            |a| a.death_anim_timer = 0.1,
        ];
        for (i, arm) in armed.iter().enumerate() {
            let mut anim = BodyAnimFacts::default();
            arm(&mut anim);
            assert!(anim.overlays_need_advance(false), "timer #{i} alone did not need an advance");
            let before = anim.clone();
            advance_body_anim_overlays(false, &mut anim, 0.05);
            assert_ne!(anim, before, "timer #{i} did not decay");
        }
    }

    /// Shared reaction decay advances every timer and clamps at zero.
    #[test]
    fn reaction_decay_advances_timers_and_clamps_at_zero() {
        let mut combat = BodyCombat {
            hit_flash: 0.30,
            hitstop_timer: 0.02, // < dt → clamps to 0
            damage_invuln_timer: 0.50,
            hitstun_timer: 0.07,
            recoil_lock_timer: 0.05,
            ..Default::default()
        };
        combat.decay_reaction_timers(0.10, 0.10);
        assert!((combat.hit_flash - 0.20).abs() < 1e-6);
        assert_eq!(combat.hitstop_timer, 0.0, "under-dt timer clamps to zero");
        assert!((combat.damage_invuln_timer - 0.40).abs() < 1e-6);
        // The stuns decay by the 0.08 s left after the freeze.
        assert_eq!(combat.hitstun_timer, 0.0);
        assert_eq!(combat.recoil_lock_timer, 0.0);
    }

    /// A HIT'S STUN BEGINS WHEN ITS FREEZE ENDS: hitstun and the recoil lock
    /// hold through hitlag, and a freeze that ends mid-step leaves the rest
    /// of the step to them.
    #[test]
    fn hitstun_waits_for_the_freeze() {
        let mut combat = BodyCombat {
            hitstop_timer: 0.10,
            hitstun_timer: 0.20,
            recoil_lock_timer: 0.05,
            ..Default::default()
        };
        combat.decay_reaction_timers(1.0 / 60.0, 1.0 / 60.0);
        assert_eq!(combat.hitstun_timer, 0.20, "the stun ran during the freeze");
        assert_eq!(combat.recoil_lock_timer, 0.05);
        let mut ending = BodyCombat {
            hitstop_timer: 0.01,
            hitstun_timer: 0.20,
            ..Default::default()
        };
        ending.decay_reaction_timers(0.04, 0.04);
        assert!((ending.hitstun_timer - 0.17).abs() < 1e-6, "{}", ending.hitstun_timer);
    }
}

#[cfg(test)]
mod hard_lock_tests {
    use super::*;

    /// Exhaustive destructuring forces every `BodyCombat` field to declare decay ownership.
    #[allow(dead_code)]
    fn every_timer_declares_whether_the_shared_decay_ticks_it(combat: &BodyCombat) {
        let BodyCombat {
            // Decayed by `decay_reaction_timers`.
            damage_invuln_timer: _,
            hit_flash: _,
            struck_recently: _,
            hitstun_timer: _,
            recoil_lock_timer: _,
            ledge_trump_lock_timer: _,
            // Ticked with the rest: a sleep runs down on the same clock as
            // every other reaction, so nothing has to remember it separately.
            sleep_timer: _,
            paralysis_timer: _,
            bury_timer: _,
            freeze_timer: _,
            crumple_timer: _,
            crumple_collapse_owed: _,
            // A slow runs down with the rest; its scale is read only while it does.
            slow_timer: _,
            slow_scale: _,
            hitstop_timer: _,
            landing_lag_timer: _,

            // Not a timer: it is a WINDOW the live move republishes every tick,
            // so it expires by being rewritten rather than by counting down.
            armor: _,

            // Not a timer: a LATCH, banked while the freeze runs and spent by
            // the body step on the far side of it. Decaying it would spend the
            // displacement on whichever system happened to run first.
            asdi_owed: _,
            hitlag_sdi_scale: _,

            // Not a timer: where the last hit landed, read only while the
            // hitstun it came with runs.
            struck_height: _,

            // Not a timer: who opened the window, read only while it runs.
            damage_invuln_use: _,

            // Not a timer: a count of strikes, only ever compared for change.
            struck_occurrence: _,

            // Not a timer.
            training_dummy: _,
        } = combat;
    }

    /// Exhaustive destructuring forces every `BodyCombat` field to declare reset ownership.
    #[allow(dead_code)]
    fn every_field_declares_whether_reset_clears_it(combat: &BodyCombat) {
        let BodyCombat {
            // Cleared by `reset()`.
            damage_invuln_use: _,
            hit_flash: _,
            struck_recently: _,
            hitstop_timer: _,
            damage_invuln_timer: _,
            hitstun_timer: _,
            recoil_lock_timer: _,
            ledge_trump_lock_timer: _,
            landing_lag_timer: _,
            // ⭐ CLEARED, and it must be: a fighter who respawns still asleep
            // from the stock before is helpless on arrival with nothing on
            // screen explaining why.
            sleep_timer: _,
            // Cleared, for the same reason as the sleep.
            paralysis_timer: _,
            bury_timer: _,
            freeze_timer: _,
            crumple_timer: _,
            crumple_collapse_owed: _,
            // Cleared: a body put back to spawn is out of the honey.
            slow_timer: _,
            slow_scale: _,

            // NOT cleared, deliberately: `project_move_defense_windows`
            // republishes it from the live move every tick, so clearing it here
            // would be undone inside the frame and would read as a rule this
            // function does not own.
            armor: _,

            // Cleared by `reset()`: a body put back to spawn owes nothing from
            // a freeze that is no longer happening.
            asdi_owed: _,
            hitlag_sdi_scale: _,

            // NOT cleared: read only while a hitstun runs, and reset clears
            // the hitstun.
            struck_height: _,

            // NOT cleared: a count read only for change. Restarting it at zero
            // could hand the first hit after a respawn the value a picture
            // already saw, and that hit would not restart its row.
            struck_occurrence: _,

            // Construction-owned; reset does not change body identity.
            training_dummy: _,
        } = combat;
    }

    /// A body that steps from one puddle of honey into another keeps the
    /// longer time and the stronger slow, and is free once the time runs out.
    #[test]
    fn a_slow_keeps_the_longer_time_and_the_stronger_slow() {
        let mut combat = BodyCombat::default();
        assert_eq!(combat.move_speed_scale(), 1.0);
        combat.slow(0.4, 0.5);
        combat.slow(0.7, 1.0);
        assert_eq!((combat.move_speed_scale(), combat.slow_timer), (0.4, 1.0));
        combat.decay_reaction_timers(1.0, 1.0);
        assert_eq!(combat.move_speed_scale(), 1.0);
        // A new slow after the last ran out is its own.
        combat.slow(0.7, 1.0);
        assert_eq!(combat.move_speed_scale(), 0.7);
    }

    /// Hitlag is body state independent of controller kind.
    #[test]
    fn hitlag_is_a_body_question_and_both_roads_ask_it() {
        let mut combat = BodyCombat::default();
        assert!(
            !combat.is_in_hitlag(),
            "a body with no hitstop reports hitlag, so the assertion below cannot \
             tell a freeze from a default"
        );
        combat.hitstop_timer = 0.07;
        assert!(
            combat.is_in_hitlag(),
            "a body carrying hitstop does not report hitlag — the predicate stopped \
             reading the timer the damage path arms"
        );
    }

    /// the expression was `recoil_lock.max(landing_lag)` written at the call
    /// site, so reducing it to `recoil_lock` alone would have stopped landing lag
    /// locking anything and no test would have said so. That was not
    /// hypothetical: the ACTOR road passed exactly that reduced form.
    ///
    /// it cannot any more, and the type is why —
    /// `engine_input_from_actor_control` takes `&BodyCombat` instead of two
    /// loose `f32`s, so there is no parameter a caller can fill with the wrong
    /// field. This test guards the remaining half: that the method itself keeps
    /// asking for both.
    #[test]
    fn landing_lag_alone_still_locks_control() {
        let mut combat = BodyCombat::default();
        assert_eq!(
            combat.hard_lock_timer(),
            0.0,
            "a body with no stagger reports a lock, so the assertions below \
             cannot tell a lock from a default"
        );

        combat.landing_lag_timer = 0.28;
        assert_eq!(
            combat.hard_lock_timer(),
            0.28,
            "landing lag alone does not lock control — an aerial's authored cost \
             is being dropped, which is precisely what the actor road does"
        );

        // The larger of the two wins, both ways round.
        combat.recoil_lock_timer = 0.40;
        assert_eq!(combat.hard_lock_timer(), 0.40);
        combat.landing_lag_timer = 0.55;
        assert_eq!(combat.hard_lock_timer(), 0.55);

        // hitstun is a DIFFERENT gate — it reduces authority rather than
        // removing it, and folding it in here would silently harden it.
        combat.recoil_lock_timer = 0.0;
        combat.landing_lag_timer = 0.0;
        combat.hitstun_timer = 1.0;
        assert_eq!(
            combat.hard_lock_timer(),
            0.0,
            "hitstun became a HARD lock; it is supposed to leave reduced movement \
             authority, which is the distinction the input gate keeps"
        );
    }
}

#[cfg(test)]
mod recent_strike_tests {
    use super::*;

    /// "Recently struck" is its own fact with its own window: a flash without
    /// a strike is not a strike, and a strike's window does not follow the
    /// flash's length.
    #[test]
    fn recently_struck_follows_the_strike_not_the_flash() {
        let mut combat = BodyCombat {
            hit_flash: 1.0,
            ..Default::default()
        };
        assert!(!combat.recently_struck(), "a flash alone is not a strike");

        combat.hit_flash = 0.0;
        combat.note_struck();
        assert!(combat.recently_struck(), "a strike with no flash drawn still counts");

        combat.decay_reaction_timers(RECENT_STRIKE_SECS * 0.5, RECENT_STRIKE_SECS * 0.5);
        assert!(combat.recently_struck());
        combat.decay_reaction_timers(RECENT_STRIKE_SECS, RECENT_STRIKE_SECS);
        assert!(!combat.recently_struck(), "the window closes on its own policy");
    }
}


#[cfg(test)]
mod wallet_tests {
    use super::BodyWallet;

    #[test]
    fn full_range_wallets_keep_credit_and_fee_arithmetic_defined() {
        let mut credit = BodyWallet { balance: i32::MAX };
        credit.add(1);
        assert_eq!(credit.balance, i32::MAX);
        assert!(credit.try_spend(i32::MAX));
        assert_eq!(credit.balance, 0);
        credit.add(i32::MIN);
        assert_eq!(credit.balance, 0);
        let mut debt = BodyWallet { balance: i32::MIN };
        assert_eq!(debt.charge(i32::MAX), 0);
        assert_eq!(debt.balance, i32::MIN);
        debt.add(i32::MAX);
        assert_eq!(debt.balance, -1);
        debt.add(1);
        assert_eq!(debt.balance, 0);
    }
}
