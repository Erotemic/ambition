//! The combat rules a match plays under — resolved, not borrowed. (AE6)
//!
//! A route mutating global tuning and undoing it afterwards is a lifecycle borrowing an authority
//! it does not own. So a game DECLARES its rules ([`CombatRules`]) for the rooms it governs, with
//! `declare_rules` (see [`ambition_platformer2d_world::scoped_rules`]). A projection folds the active room's rules over
//! the world's baseline every tick, and combat reads the result ([`ResolvedCombatTuning`]).
//! Nothing is written back and nothing is published or released, so leaving the rooms IS the exit.
//!
//! ## Why the type is here and the projection is not
//!
//! `ResolvedCombatTuning` has to live at or below `ambition_combat`, because
//! `on_hit`, `hitbox` and `targeting` are its readers. Its INPUTS do not both
//! live there — `di_max_angle` belongs to `ambition_platformer2d_actor`' feel tuning — so
//! the projection system lives in `ambition_platformer2d_actor`, one layer up, where both
//! inputs are visible. Ownership travels down with the type; the fold happens
//! where the facts are.

use bevy::prelude::Resource;

/// WHO KEEPS A CONTESTED LEDGE. See
/// [`CombatRules::ledge_occupancy`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum LedgeOccupancy {
    /// The NEWEST grab wins and the older holder is knocked off — Ultimate's
    /// rule, and what every ledge in this engine did before the knob existed.
    #[default]
    Trump,
    /// The body already on the edge KEEPS it and the newcomer loses — Melee's
    /// rule, and the one that makes hogging an edge a real denial.
    Hog,
}

/// ⭐⭐ **THE CURVE LIVES IN THE CATALOG NOW, BECAUSE THE FIGHTER BRAIN HAS TO
/// SPEND THE SAME ONE THE HIT RESOLVER DOES AND CANNOT SEE THIS CRATE.** This
/// module still owns WHICH curve a stage declares — that is a ruleset fact and
/// stays here — and [`ambition_entity_catalog::launch`] owns what a curve DOES.
/// See its module doc for the measurement that separated them.
pub use ambition_entity_catalog::launch::GrowthBaseCurve;

/// The combat rules one game states for the rooms it governs.
///
/// A game states them once, with `declare_rules(scope, rules)`, when its plugin
/// is built. A room that no game claimed plays the world's baseline.
///
/// Most fields are not `Option`: a game that does not care about a rule states
/// the value its game plays under. Stating "the baseline's value" would make the
/// declaration a copy of the world at build time, which is the borrow again.
/// A game that wants the world's DI declares no combat rules at all.
///
/// A game's pack states them as the `combat` block of its `room_rules` source
/// (`crate::room_rules`): each field that is not an `Option` is required, and
/// an unknown field is a refusal.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatRules {
    /// How far a launched body may steer its own trajectory (CM2). `0.0`
    /// disables directional influence entirely, which is Ambition's PvE answer.
    pub di_max_angle: f32,
    /// How much a launch GROWS with the victim's accumulated damage, as a
    /// fraction of the move's own base launch speed per point of damage.
    ///
    /// `0.01` means *a hit doubles its launch at 100 damage* — the platform
    /// fighter's whole loop, where a fresh opponent is unlaunchable and a
    /// hundred-percent one dies to the same jab. `0.0` is flat knockback, which
    /// is Ambition's PvE answer and the engine baseline.
    ///
    /// a RULESET fact, not a per-move one, and that is the point. A move may still author its
    /// own `knockback_growth` on a hit volume and that wins outright; this is what a stage says
    /// when its moves author none.
    ///
    /// it scales the move's BASE launch rather than being an absolute
    /// px/s-per-point, so a jab grows less than a smash out of one number. That
    /// is the property a per-move table would otherwise have to restate for
    /// every move.
    pub knockback_growth: f32,
    /// What a DOWNWARD hit does to the attacker.
    ///
    /// one move, two games. The robot's
    /// down-air is one authored swing with one hitbox and one launch direction —
    /// and Ambition reads it as a POGO that bounces the attacker up off whatever
    /// it hit, while a platform fighter reads it as a SPIKE that drives the
    /// victim down and ends a stock offstage. Both readings are correct for
    /// their game, and neither belongs on the move.
    ///
    /// this is what stopped the protagonist carrying its own repertoire.
    /// Attaching the canonical moveset to `player_robot_v3` turned
    /// `gravity_symmetry::pogo_bounces_away_from_gravity_under_both_orientations`
    /// red, and the wrong fix
    /// — authoring the robot a second, Ambition-only down-air — is the
    /// duplicate-moves outcome §16 explicitly forbids.
    ///
    /// [`DownwardHitStyle::Pogo`] is the baseline BECAUSE it is today's
    /// behaviour: the effect is authored on the volume, so an undeclared world
    /// keeps firing it. A stage that wants spikes says so.
    pub downward_hit: DownwardHitStyle,
    /// How long a body spiked out of the AIR cannot recover (seconds).
    /// `0.0` — the baseline — is no meteor rule at all, which is what an
    /// exploration game wants: a downward hit there is a pogo or a shove, not a
    /// sentence.
    ///
    /// it belongs beside [`Self::downward_hit`] and nowhere else. That
    /// field already decides whether this game reads a downward hit as a rebound
    /// or a SPIKE; how long the spiked body is silent is the same question one
    /// step further, and a game that declares `Spike` is exactly the game that
    /// wants to answer it. It briefly lived on the global feel tuning, where it
    /// had no way to be true for one experience and false for another.
    ///
    /// what the genre calls "meteor cancel" is this window ENDING. There is no
    /// second verb to press.
    pub meteor_lock_time: f32,
    /// RAGE — how much a body's OWN accumulated damage raises the knockback it
    /// DEALS, per point. `0.0` (the baseline) is no rage at all.
    ///
    /// the mirror of the percent mechanic and the reason a losing fighter is
    /// dangerous: a body already scales the knockback it TAKES by its own
    /// damage, so without this the fighter behind is punished twice — easier to
    /// launch and no harder to be launched by. Rage is what makes a comeback a
    /// thing the rules produce rather than a thing a player hopes for.
    ///
    /// capped by [`Self::rage_max_scale`], because uncapped it turns the last
    /// stock into a coin flip.
    pub rage_per_damage: f32,
    /// The ceiling on [`Self::rage_per_damage`], as a multiplier. `1.0` = rage
    /// can never help, whatever the per-point rate says.
    pub rage_max_scale: f32,
    /// STALING — how much of its strength a move loses per recent landing of
    /// the same move. `0.0` (the baseline) is no staling.
    ///
    /// it exists to stop one good answer being the ONLY answer. A fighter
    /// with a reliable kill move should have to vary, and a fighter who has
    /// worn one out should find the others suddenly worth throwing.
    pub stale_step: f32,
    /// The floor [`Self::stale_step`] cannot take a move below, as a multiplier.
    /// `1.0` = staling can never weaken anything.
    pub stale_floor: f32,
    /// How much of [`Self::stale_step`]'s weakening reaches the KNOCKBACK a
    /// stale move deals, in `0..=1`. `None` (the baseline) = all of it.
    ///
    /// ⛔ STALING IS ONE NUMBER WITH TWO JOBS, and treating it as one job is a
    /// bug this knob exists to fix. A worn-out move SHOULD deal less damage —
    /// that is the whole anti-spam point — but a worn-out move that also
    /// launches proportionally less is being punished twice in a mechanic
    /// where launch is what ends a stock. At the authored floor the second
    /// punishment was throwing away nearly half of every launch, which is how
    /// a match reaches 700% with nobody dying.
    ///
    /// `0.30` says: wear the damage down in full, but let only 30% of that
    /// weakening reach the launch. The damage scale is untouched by this knob.
    pub stale_knockback_influence: Option<f32>,
    /// A dimensionless multiplier on the VICTIM-PERCENT growth term alone —
    /// the `growth * percent / weight` half of the knockback law, never the
    /// base. `None` (the baseline) = `1.0`, the law as first written.
    ///
    /// ⭐ THIS IS THE PERCENT CURVE'S STEEPNESS, and it is a ruleset's knob
    /// rather than a moveset's on purpose: the alternative to it is editing
    /// every fighter's authored knockback, which asks each author to re-derive
    /// one global decision and guarantees they will disagree. A stage saying
    /// "percent matters more here" is one number in one place.
    ///
    /// ⛔ It cannot make a 0% hit stronger. The term it scales is already zero
    /// there, so a poke stays a poke at any value — see
    /// [`ambition_entity_catalog::launch::launch_speed`].
    pub victim_percent_knockback_scale: Option<f32>,
    /// A HEAVY HIT'S PERCENT CURVE IS STEEPER THAN A LIGHT ONE'S — see
    /// [`GrowthBaseCurve`] for the measurement that motivates it, the knob it
    /// is NOT, and the price it charges.
    ///
    /// `None` is IDENTITY: every undeclared world — which is every Ambition
    /// room — resolves byte-for-byte as before.
    pub growth_base: Option<GrowthBaseCurve>,
    /// A dimensionless multiplier on a GROWING launch's `base`: how hard every
    /// hit throws a fresh body. `None` (the baseline) = `1.0`.
    ///
    /// The other half of [`Self::victim_percent_knockback_scale`]: that knob
    /// steepens the percent curve and cannot move a 0% hit; this one moves the
    /// 0% hit and leaves the curve's slope. Hitstun rides the launch, so it
    /// also decides whether a low-percent connect leaves the attacker ahead.
    /// A set launch (`Some(0.0)` growth) declines it.
    pub base_knockback_scale: Option<f32>,
    /// THE SAKURAI ANGLE: the stage's angle for a near-horizontal launch,
    /// flat on the ground under a weak hit and lifted by a strong one. See
    /// [`ambition_platformer2d_core::hit_response::SakuraiAngle`]. `None` (the
    /// baseline) = each launch at the angle its hit states.
    pub sakurai_angle: Option<ambition_platformer2d_core::hit_response::SakuraiAngle>,
    /// The least width AND height a hit area taken from a character's art may
    /// have, as a fraction of its owner's height. `None` (the baseline) = the
    /// art's area as drawn.
    ///
    /// A sheet that publishes its hit areas draws them pixel-true round the
    /// limb, and a limb is a sliver: measured on the Smash roster, art areas of
    /// normals ran down to 0.03 of a body height squared where the authored
    /// volumes sit near 0.35. A floor grows only the slivers; an area already
    /// that big is untouched, so a big sweep is not made bigger.
    pub art_hit_area_min: Option<f32>,
    /// CROUCH CANCEL — what a CROUCHING victim multiplies an incoming launch
    /// by. `1.0` (the baseline) = crouching buys nothing but a shorter
    /// hurtbox.
    ///
    /// it makes ducking a defensive READ rather than only a shape. flat,
    /// with no percent threshold, because the threshold is emergent: 85% of a
    /// kill move is still a kill, so the option stops mattering by itself
    /// exactly where the genre stops using it.
    pub crouch_cancel_scale: f32,
    /// POST-HIT MERCY WINDOW, as a fraction of the one this game's own feel
    /// tuning authors. `1.0` (the baseline) keeps each damage road's window
    /// exactly as it was; `0.0` says this game has NO blanket window at all.
    ///
    /// ⭐ the window and a strike's own per-target dedup are two answers to one
    /// question, and a platform fighter needs the second. `HitboxHits` already
    /// stops a lingering volume re-hitting, and SEPARATED authored Active
    /// windows are meant to re-hit — that is what a multi-hit move IS. A
    /// blanket window longer than the gap an author wrote makes the later pulse
    /// unreachable: George Booul's `bivalence` authors a weak pop at 0.30s and
    /// a launcher at 0.42s, and the launcher could never land on the body the
    /// pop had hit, because a 0.2s window outlives a 0.12s gap. The kill move
    /// in the demo's most-watched mode had never once connected.
    ///
    /// A SCALE rather than an absolute so the undeclared identity is exactly
    /// today's behaviour on both roads, which arm different windows: the actor
    /// road's is a repeat guard and the player road's is Mario-style mercy
    /// invincibility, and neither is wrong for the game that authored it.
    pub hit_repeat_window_scale: f32,
    /// How long a grab holds a body at 0%, in seconds. Ultimate's 90 frames.
    pub grab_hold_base_seconds: f32,
    /// How much longer per point of the CAPTIVE's damage. Ultimate's 1.7
    /// frames per percent, so a fighter at 100% is held roughly twice as long.
    ///
    /// it makes the grab a percent mechanic like everything else here: the
    /// body that is losing is the body a grab is worth throwing at.
    ///
    /// read ONCE, when the hold begins — pummelling does not extend it, which
    /// is the genre's rule and the reason a pummel is a decision rather than a
    /// free extension of your own advantage.
    pub grab_hold_per_damage: f32,
    /// The ceiling on a hold however hurt the captive is. Also the answer to
    /// *"what ends a hold nobody ends"*: a captor who grabs and then does
    /// nothing must not hold a body for the rest of the match.
    pub grab_hold_max_seconds: f32,
    /// What one mash press buys the captive, in seconds off the hold.
    /// Ultimate's 14.4 frames.
    pub grab_mash_seconds: f32,
    /// Whether same-faction bodies damage each other.
    ///
    /// a match with declared TEAMS should leave this `false`.
    pub friendly_fire: bool,
    /// CLANK: how close two opposed attacks' damage must be for both to be
    /// refused. A difference STRICTLY GREATER than this and the stronger attack
    /// wins outright, continuing untouched while the weaker one is cancelled.
    ///
    /// ⭐ THE GENRE'S NUMBER IS ABOUT NINE, and it is research rather than a
    /// decision: Melee, Brawl, Smash 4 and Ultimate all resolve two grounded
    /// attacks meeting by comparing their damage, and all four use a threshold
    /// in this neighbourhood. Where they differ is detail nobody sees, so this
    /// is a KNOB with the genre's value as its default rather than one game's
    /// frame data transcribed.
    ///
    /// `0.0` disables clanking entirely — every attack passes through every
    /// other, which is what every game in this engine did before this field
    /// existed and what a non-fighter should keep doing.
    pub clank_damage_window: f32,
    /// How hard a traded attack throws its own thrower BACKWARD, in engine
    /// units per second.
    ///
    /// ⭐ THE REBOUND IS WHAT MAKES A CLANK A MECHANIC. Without it two attacks
    /// simply vanish and both fighters stand where they were, mid-animation,
    /// with nothing having happened — which reads as the game dropping inputs.
    /// The genre pushes both bodies apart and takes their moves away, so a trade
    /// resets the exchange instead of freezing it.
    ///
    /// `0.0` = a clank cancels the attacks and moves nobody. Irrelevant while
    /// [`Self::clank_damage_window`] is zero, because then nothing clanks.
    pub clank_rebound_speed: f32,
    /// EDGE CANCEL: does an aerial's landing lag SURVIVE losing the ground
    /// under it?
    ///
    /// `None`/`false` keeps what every body did before this existed — the lag
    /// is a timer and it runs out wherever the body happens to be, including
    /// halfway down a pit. `Some(true)` ends it the moment ground support
    /// disappears.
    ///
    /// ⭐ IT IS THE SAME COMMITMENT SEEN FROM THE OTHER SIDE. Landing lag
    /// exists because an aerial that touches down mid-move should cost you; a
    /// body sliding off a platform lip is no longer touched down, so there is
    /// nothing left for it to be paying. Charging it anyway freezes a body in
    /// mid-air, which is the one place the lag never meant to describe.
    ///
    /// ⛔ A RULE, NOT A PER-MOVE FIELD. Every move's lag cancels or none does;
    /// authoring it per move would be an exemption list, and the genre applies
    /// it to the whole cast.
    pub edge_cancel_recovery: Option<bool>,
    /// B-REVERSE: does a special started with a BACK press turn the fighter
    /// around? `None`/`false` is what every body did — a special comes out the
    /// way you were already facing.
    ///
    /// ⭐ THE SPECIAL'S OWN RESOLVED DIRECTION decides it, not the live stick:
    /// `AttackDir::Back` already means "away from facing" and is republished
    /// for the whole buffered window, so a press read after the stick centres
    /// still means what it meant.
    ///
    /// ⛔ FACING ONLY. The momentum half is [`Self::special_turn_reverses_drift`]
    /// and it is deliberately separate: the genre has both, and a game that
    /// wants the turn without the launch-cancel should not have to take both.
    pub special_turn: Option<bool>,
    /// Does a Back+Special ALSO reverse the fighter's drift?
    ///
    /// ⛔⛔ INDEPENDENT OF [`Self::special_turn`], and that is the point. It was
    /// gated behind the turn until 2026-08-25, which made one real technique
    /// undeclarable — the WAVEBOUNCE, where momentum reverses and the facing
    /// does NOT:
    ///
    /// ```text
    /// turn  drift   technique
    /// ────  ─────   ──────────────────────────────────────────────
    /// no    no      an ordinary special
    /// yes   no      turnaround-B — you come out facing the other way
    /// yes   yes     B-reverse — facing AND momentum turn
    /// no    yes     a wavebounce — momentum turns, facing does not
    /// ```
    ///
    /// Four outcomes from two bits of ONE special-start rule, rather than four
    /// mechanics — which is what keeps any of them from becoming a
    /// fighter-specific velocity hack.
    ///
    /// ⚠ A GAME DECLARES WHICH ONE ITS BACK+SPECIAL PERFORMS. The genre lets a
    /// player pick per press, by the ORDER of stick and button; this seam is
    /// handed one already-resolved direction and cannot see that order.
    pub special_turn_reverses_drift: Option<bool>,
    /// SUDDEN DEATH: the damage every surviving fighter starts on when a timed
    /// match runs out genuinely level. `None` = no sudden death, and a level
    /// timeout is simply a draw.
    ///
    /// ⭐⭐ IT IS NOT AN OUTCOME, IT IS THE MATCH CONTINUING. A tie is entered
    /// INSTEAD of being decided — the match was never settled, so nothing has to
    /// mutate a finished match back into a running one, which is the trap this
    /// mechanic is usually built into. The clock stops applying, both sides are
    /// put on the edge of death, and the fight decides it the ordinary way:
    /// last side standing.
    ///
    /// ⚠ THE NUMBER IS THE GENRE'S SHAPE, not one game's: every Smash puts the
    /// survivors at very high damage so the next clean hit ends it. What is
    /// authored is the damage, because that is the knob that says how short
    /// "short" is.
    pub sudden_death_damage: Option<i32>,
    /// How often a struck body SAYS something, `0.0..=1.0`. `None` — and the
    /// resolved default — is `1.0`: every hit barks, which is what every body
    /// did before this existed.
    ///
    /// ⭐⭐ IT IS A RATE, NOT A COOLDOWN. Jon, 2026-08-24: *"not have barks
    /// happen every time a character is hit. Make it a more rare event. Not
    /// never, but I'd like it to happen less often."* A cooldown would make the
    /// FIRST hit of every exchange bark and the rest silent, which is a rhythm;
    /// a rate keeps them unpredictable, which is what "rare" sounds like.
    ///
    /// ⛔ THE DRAW IS `sim_random`, never a stream: a bark that differed between
    /// peers would desync nothing and look like a bug forever. See
    /// [`ambition_platformer2d_core::sim_random`].
    pub bark_chance: Option<f32>,
    /// LEDGE TRUMP POP — how fast a body that has just had its ledge STOLEN is
    /// thrown off it, engine units/s. `None` and `0.0` drop it in place, which
    /// is what every trump did before this existed.
    ///
    /// ⭐⭐ THE KNOB IS THE POINT, because this is where the GAMES DIFFER.
    /// Trumping exists in every platform fighter; being popped outward and
    /// briefly committed does not. Ambition's own answer is to drop, and a stage
    /// that wants the harsher rule says so — shipping one of them as the law
    /// would be choosing a game rather than building an engine.
    ///
    /// ⛔ OUTWARD MEANS AWAY FROM THE WALL, resolved from the hang's own
    /// `wall_normal_x`. Reading it off the trumped body's facing would be wrong
    /// the moment a body hangs facing out.
    pub ledge_trump_pop: Option<f32>,
    /// LEDGE TRUMP LOCKOUT: how long a body that lost its ledge to a trump
    /// cannot act, in seconds (`BodyCombat::ledge_trump_lock_timer`). `None`
    /// and `0.0` leave it in control, which is what every trump did before
    /// this existed. A game rule like the pop beside it: Ultimate holds the
    /// trumped fighter, and a game that does not says nothing.
    pub ledge_trump_lockout: Option<f32>,
    /// WHO KEEPS A CONTESTED EDGE — the newcomer or the body already on it?
    ///
    /// `None` is [`LedgeOccupancy::Trump`], which is what every ledge did
    /// before this knob: the newest grab wins and the older holder is knocked
    /// off. [`LedgeOccupancy::Hog`] is the older generation's answer — the body
    /// that got there first keeps it, and the newcomer loses instead.
    ///
    /// ⭐⭐ THIS IS WHERE THE GAMES DIFFER, which is exactly what should be a
    /// knob rather than a decision: Melee lets you hog an edge and deny a
    /// recovery outright, Ultimate lets the recovering fighter steal it back.
    /// Both are coherent games and neither is a bug.
    ///
    /// ⛔ ONE AUTHORITY EITHER WAY. The policy chooses which holder SURVIVES;
    /// it adds no second rule about who may grab. `resolve_ledge_trumps` still
    /// owns the edge and the loser is knocked off by the same path, with the
    /// same [`Self::ledge_trump_pop`].
    pub ledge_occupancy: Option<LedgeOccupancy>,
    /// THE DOUBLE-JUMP CANCEL: does throwing an aerial out of a jump spent in
    /// the air kill the rest of that jump's rise?
    ///
    /// `None`/`false` is what every body did — an air jump runs its full arc
    /// whatever you throw out of it.
    ///
    /// ⭐ IT TURNS A DOUBLE JUMP FROM A COMMITMENT INTO AN APPROACH: rise,
    /// throw, and land where you chose rather than at the top of the arc. That
    /// is the whole reason the technique has a name.
    ///
    /// ⛔ IT CANCELS A RISE THE JUMP OWNS, and the bound lives in
    /// `BodyMotionFacts::air_jump_rise_owned` rather than here — an AMOUNT, so
    /// the cancel sheds exactly what the jump put in and leaves a launch the
    /// fighter is riding alone.
    pub double_jump_cancel: Option<bool>,
    /// THE HITLAG LAW: how long both bodies freeze on a connect, from the
    /// damage. `None` keeps the engine's scaled law (a share of the world's
    /// `hitlag_time`). A platform fighter declares the affine law in frames:
    /// Ultimate's is `0.65 × damage + 6`, so `base_s: 0.1, per_damage_s:
    /// 0.0108`. The freeze is the "crunch" of a hit; it is also the window a
    /// defender has to SDI, so `sdi_step` moves with it.
    pub hitlag: Option<ambition_platformer2d_core::hit_response::HitlagLaw>,
    /// Does hitstun take EVERY action? `None`/`false` is the engine's rule: a
    /// struck body keeps the attack verb once the short recoil lock clears.
    /// `true` is the genre's: a body in hitstun can DI and nothing else, which
    /// is what makes a landed hit an advantage. See
    /// `crate::feel::FeelTuning::hitstun_locks_actions`.
    pub hitstun_locks_actions: Option<bool>,
    /// Does a connect freeze the WORLD (`impact_hitstop`: the sim clock, for
    /// every body in the match)? `None`/`true` is the engine's rule, the beat
    /// of a hit in a game whose fights are one body against the room. `false`
    /// is a platform fighter's: hitlag is per body (`hitlag`), the two bodies
    /// in the exchange hold while the rest of the stage plays on — and the
    /// clock ladder's ease never turns a freeze into a slow-motion dip.
    pub world_freezes_on_hit: Option<bool>,
    /// Hitstun a reference-strength launch
    /// (`hit_response::STANDARD_LAUNCH_SPEED`) charges, in seconds; the stun
    /// scales with the launch from there. `None` keeps the world's
    /// `enemy_hitstun_time`. Ultimate's `0.4 × knockback` frames is 0.185 s at
    /// the reference on the Smash stage's scale.
    pub hitstun_time: Option<f32>,
}

/// The rules combat actually reads this tick.
///
/// Derived every tick from [`CombatRules`] folded over the world's
/// baseline. A reader must never consult the baseline resources directly: that
/// is how a stage's rules and the world's rules got to disagree.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct ResolvedCombatTuning {
    /// What the room states of its feel.
    pub feel: Option<crate::feel::RoomFeel>,
    pub di_max_angle: f32,
    /// See [`CombatRules::knockback_growth`]. `0.0` = flat knockback.
    pub knockback_growth: f32,
    /// See [`CombatRules::downward_hit`].
    pub downward_hit: DownwardHitStyle,
    /// See [`CombatRules::meteor_lock_time`].
    pub meteor_lock_time: f32,
    /// See [`CombatRules::rage_per_damage`].
    pub rage_per_damage: f32,
    /// See [`CombatRules::rage_max_scale`].
    pub rage_max_scale: f32,
    /// See [`CombatRules::stale_step`].
    pub stale_step: f32,
    /// See [`CombatRules::stale_floor`].
    pub stale_floor: f32,
    /// See [`CombatRules::stale_knockback_influence`]. `1.0` = a stale
    /// move's launch is weakened as hard as its damage is.
    pub stale_knockback_influence: f32,
    /// See [`CombatRules::victim_percent_knockback_scale`]. `1.0` = the
    /// percent term as first written.
    pub victim_percent_knockback_scale: f32,
    /// See [`CombatRules::growth_base`].
    /// [`GrowthBaseCurve::IDENTITY`] = the law exactly as it was first written.
    pub growth_base: GrowthBaseCurve,
    /// See [`CombatRules::base_knockback_scale`]. `1.0` = the base as authored.
    pub base_knockback_scale: f32,
    /// See [`CombatRules::sakurai_angle`].
    pub sakurai_angle: Option<ambition_platformer2d_core::hit_response::SakuraiAngle>,
    /// See [`CombatRules::art_hit_area_min`]. `0.0` = the art's area as drawn.
    pub art_hit_area_min: f32,
    /// See [`CombatRules::crouch_cancel_scale`].
    pub crouch_cancel_scale: f32,
    /// See [`CombatRules::hit_repeat_window_scale`].
    pub hit_repeat_window_scale: f32,
    /// See [`CombatRules::edge_cancel_recovery`].
    pub edge_cancel_recovery: bool,
    /// See [`CombatRules::special_turn`].
    pub special_turn: bool,
    /// See [`CombatRules::special_turn_reverses_drift`].
    pub special_turn_reverses_drift: bool,
    /// See [`CombatRules::clank_damage_window`]. `0.0` = attacks pass
    /// through each other, which is what an undeclared world does.
    pub clank_damage_window: f32,
    /// See [`CombatRules::clank_rebound_speed`].
    pub clank_rebound_speed: f32,
    /// See [`CombatRules::sudden_death_damage`].
    pub sudden_death_damage: Option<i32>,
    /// See [`CombatRules::bark_chance`]. RESOLVED, so `1.0` — every hit
    /// barks — is what a world that declared nothing gets, which is what every
    /// body did before the knob existed.
    pub bark_chance: f32,
    /// See [`CombatRules::ledge_trump_pop`]. RESOLVED, so `0.0` — drop
    /// the trumped body in place — is what a world that declared nothing gets.
    pub ledge_trump_pop: f32,
    /// See [`CombatRules::ledge_trump_lockout`]. RESOLVED, so `0.0` (the
    /// trumped body stays in control) is what a world that declared nothing
    /// gets.
    pub ledge_trump_lockout: f32,
    /// See [`CombatRules::ledge_occupancy`].
    pub ledge_occupancy: LedgeOccupancy,
    /// See [`CombatRules::double_jump_cancel`].
    pub double_jump_cancel: bool,
    /// See [`CombatRules::hitlag`].
    pub hitlag: ambition_platformer2d_core::hit_response::HitlagLaw,
    /// See [`CombatRules::hitstun_locks_actions`].
    pub hitstun_locks_actions: bool,
    /// See [`CombatRules::world_freezes_on_hit`].
    pub world_freezes_on_hit: bool,
    /// See [`CombatRules::hitstun_time`].
    pub hitstun_time: Option<f32>,
    /// See [`CombatRules::grab_hold_base_seconds`].
    pub grab_hold_base_seconds: f32,
    /// See [`CombatRules::grab_hold_per_damage`].
    pub grab_hold_per_damage: f32,
    /// See [`CombatRules::grab_hold_max_seconds`].
    pub grab_hold_max_seconds: f32,
    /// The tallest body a grab can hold, as a multiple of its captor's own
    /// height. `0.0` = no limit, which is what a declared ruleset has: its cast
    /// is chosen to fight each other. An undeclared world has giants in it.
    pub grab_height_limit: f32,
    /// See [`CombatRules::grab_mash_seconds`].
    pub grab_mash_seconds: f32,
    pub friendly_fire: bool,
    pub participant_friendly_fire: Option<bool>,
    /// The line between this room's light and heavy hits, where its game
    /// stated one ([`crate::strike_weight`]). Declared apart from
    /// [`CombatRules`], so [`Self::resolve`] leaves it `None` and the projection
    /// sets it with [`Self::with_strike_weight`].
    pub strike_weight: Option<crate::strike_weight::StrikeWeightRules>,
    /// This room's share of each move's landing lag, where its game stated
    /// one ([`crate::landing_lag`]). Declared apart from [`CombatRules`], as
    /// [`Self::strike_weight`] is, and set with [`Self::with_landing_lag`].
    pub landing_lag: Option<crate::landing_lag::LandingLagRules>,
}

/// The rules one live room's combat reads: that room's declared rules folded
/// over the world's baseline. A derived component on each live room root,
/// rebuilt every `WorldPrep` (OW1).
///
/// Per live room, because two live rooms can be governed by two games: Bob's
/// room can be Smash's while Alice's is Ambition's. One session-wide value can
/// hold the rules of only one of them, and with two rooms live it held the
/// rules of neither.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct RoomCombatTuning(pub ResolvedCombatTuning);

/// The combat rules for a subject: the [`RoomCombatTuning`] of the live room
/// it is in, by the rule of `LiveRooms::of`.
///
/// Where no live room answers (no session, a root not projected yet, or an
/// unstamped body while two rooms are live), it answers the
/// [`ResolvedCombatTuning`] resource: the rules that govern no room. `None`
/// when neither is installed, which a reader takes as the baseline it always
/// took for an absent resource.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CombatTuningOf<'w, 's> {
    rooms: bevy::prelude::Query<
        'w,
        's,
        (
            &'static ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &'static RoomCombatTuning,
        ),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    roomless: Option<bevy::prelude::Res<'w, ResolvedCombatTuning>>,
    relations: Option<bevy::prelude::Res<'w, crate::targeting::FactionRelations>>,
}

impl CombatTuningOf<'_, '_> {
    /// The rules of the live room `entity` is in.
    pub fn of(&self, entity: bevy::prelude::Entity) -> Option<ResolvedCombatTuning> {
        self.in_room(self.live.of(entity))
    }

    /// The rules of live room `room`; with no room, the rules of no room.
    pub fn in_room(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<ResolvedCombatTuning> {
        room.and_then(|room| {
            self.rooms
                .iter()
                .find(|(live, _)| **live == room)
                .map(|(_, tuning)| tuning.0)
        })
        .or_else(|| self.roomless.as_deref().copied())
    }

    /// The live room, while only one is live.
    pub fn the_one_room(&self) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.rooms.single().ok().map(|(room, _)| *room)
    }

    /// The faction relations a strike is judged under, beside the rules: the
    /// damage side asks them whether the striker fights beside its victim
    /// ([`crate::targeting::damage_lands_between`]).
    pub fn relations(&self) -> Option<&crate::targeting::FactionRelations> {
        self.relations.as_deref()
    }

    /// Which live room `entity` is in, by the rule [`Self::of`] reads with.
    pub fn room_of(
        &self,
        entity: bevy::prelude::Entity,
    ) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.live.of(entity)
    }
}

/// How this game reads a downward attack. See
/// [`CombatRules::downward_hit`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum DownwardHitStyle {
    /// The ATTACKER rebounds off what it hit — Hollow Knight's down-slash, and
    /// Ambition's. The default, because it is what an authored `pogo_bounce`
    /// effect already does and an undeclared world must not change.
    #[default]
    Pogo,
    /// The attacker keeps falling and the VICTIM is driven down — a platform
    /// fighter's spike, which is a kill offstage and would be nonsense if it
    /// also bounced you back to safety.
    Spike,
}

/// The tallest body that a grab holds in a world with no ruleset, as a multiple
/// of its captor's height ([`ResolvedCombatTuning::grab_height_limit`]). A
/// person is held and thrown; a giant is not.
pub const UNDECLARED_GRAB_HEIGHT_LIMIT: f32 = 2.0;
/// A grab in a room without combat rules has no damage bonus.
pub const FLAT_GRAB_HOLD_SECONDS: f32 = 1.5;
/// Five presses in half a second can beat a pummel and a delayed throw.
pub const FLAT_GRAB_MASH_SECONDS: f32 = 0.2;

impl ResolvedCombatTuning {
    /// Fold the match's rules into the feel row the hit path reads.
    ///
    /// ONE fold for every road (the body resolver, the monolith's damage road,
    /// the input gate): the stage's rule is the authority and the baseline is
    /// only what an undeclared world keeps. A field added here reaches every
    /// reader; a field folded at one site reached one.
    pub fn fold_into_feel(&self, feel: &mut crate::feel::FeelTuning) {
        if let Some(stated) = &self.feel {
            stated.fold_into(feel);
        }
        feel.di_max_angle = self.di_max_angle;
        feel.sakurai_angle = self.sakurai_angle;
        feel.meteor_lock_time = self.meteor_lock_time;
        feel.crouch_cancel_scale = self.crouch_cancel_scale;
        feel.hit_repeat_window_scale = self.hit_repeat_window_scale;
        feel.hitlag_law = self.hitlag;
        // Every strength readout divides by `hitlag_time`, so under the affine
        // law it becomes that law's ordinary freeze and a jab still reads weak.
        feel.hitlag_time = self.hitlag.reference_s(feel.hitlag_time);
        feel.hitstun_locks_actions = self.hitstun_locks_actions;
        feel.world_freezes_on_hit = self.world_freezes_on_hit;
        if let Some(stun) = self.hitstun_time {
            feel.enemy_hitstun_time = stun;
            feel.boss_hitstun_time = stun;
        }
    }

    /// What a move is worth after `occurrences` recent landings of it, as a
    /// multiplier, floored. `1.0` for a game that declares no staling and for a
    /// move nobody has thrown lately.
    pub fn stale_scale(self, occurrences: u32) -> f32 {
        if self.stale_step <= 0.0 || occurrences == 0 {
            return 1.0;
        }
        (1.0 - self.stale_step * occurrences as f32).max(self.stale_floor.clamp(0.0, 1.0))
    }

    /// What a stale move's PERCENT-GROWTH TERM is multiplied by, given the
    /// damage-staling scale [`Self::stale_scale`] returned.
    ///
    /// ⭐ ONE NUMBER, TWO JOBS, SEPARATED HERE. `stale_scale` is the DAMAGE
    /// answer and keeps its full strength; this attenuates that same weakening
    /// on its way to the launch by the declared influence. A ruleset declaring
    /// no influence gets the full weakening, so nothing moves by default.
    ///
    /// Worked, at Smash's authored numbers: a fully stale move sits at the
    /// `stale_floor` of `0.55`, and an influence of `0.30` gives
    /// `1 - 0.30 * (1 - 0.55) = 0.865` — the damage still falls to 55%, while
    /// the percent term keeps 86.5% of its reach.
    pub fn knockback_stale_scale(self, stale_damage_scale: f32) -> f32 {
        let influence = self.stale_knockback_influence.clamp(0.0, 1.0);
        (1.0 - influence * (1.0 - stale_damage_scale)).clamp(0.0, 1.0)
    }

    /// What an attacker's own damage multiplies its knockback by, capped.
    /// `1.0` for a game that declares no rage, and for a fresh fighter in one
    /// that does.
    pub fn rage_scale(self, attacker_damage_taken: i32) -> f32 {
        if self.rage_per_damage <= 0.0 {
            return 1.0;
        }
        (1.0 + self.rage_per_damage * attacker_damage_taken.max(0) as f32)
            .min(self.rage_max_scale.max(1.0))
    }

    /// How long a grab holds a body at this damage, in seconds, capped.
    ///
    /// the caller asks ONCE, as the hold begins, and stores the answer: this
    /// is the captive's percent AT THE GRAB, so damage dealt during the hold
    /// does not extend it.
    pub fn grab_hold_seconds(self, captive_damage_taken: i32) -> f32 {
        (self.grab_hold_base_seconds
            + self.grab_hold_per_damage * captive_damage_taken.max(0) as f32)
            .min(self.grab_hold_max_seconds)
    }

    /// The fold over the baseline resources a world has. An absent baseline
    /// resource stands at its type's default, so a world without the tuning
    /// resources resolves the same as one with them untouched.
    pub fn resolve_over(
        declared: Option<CombatRules>,
        baseline_feel: Option<&crate::feel::FeelTuning>,
        baseline_ff: Option<&crate::targeting::FriendlyFire>,
    ) -> Self {
        let baseline_di = baseline_feel.map_or_else(
            || crate::feel::FeelTuning::default().di_max_angle,
            |feel| feel.di_max_angle,
        );
        let baseline_ff = baseline_ff.copied().unwrap_or_default().enabled;
        Self::resolve(declared, baseline_di, baseline_ff)
    }

    /// The fold: a declaration wins outright, the baseline stands otherwise.
    pub fn resolve(
        declared: Option<CombatRules>,
        baseline_di: f32,
        baseline_ff: bool,
    ) -> Self {
        match declared {
            Some(rules) => Self {
                feel: None,
                di_max_angle: rules.di_max_angle,
                knockback_growth: rules.knockback_growth,
                downward_hit: rules.downward_hit,
                meteor_lock_time: rules.meteor_lock_time,
                rage_per_damage: rules.rage_per_damage,
                rage_max_scale: rules.rage_max_scale,
                stale_step: rules.stale_step,
                stale_floor: rules.stale_floor,
                // ⛔ UNDECLARED MEANS "AS HARD AS THE DAMAGE", not "not at
                // all". A ruleset that stales but says nothing about launch
                // gets the strongest weakening this law can express, which is
                // the closest thing to the single-multiplier behaviour it
                // replaces — so declining to speak never silently BUYS a
                // stronger knockback curve.
                stale_knockback_influence: rules
                    .stale_knockback_influence
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0),
                victim_percent_knockback_scale: rules
                    .victim_percent_knockback_scale
                    .unwrap_or(1.0)
                    .max(0.0),
                // ⛔ A DECLARED RULESET THAT SAYS NOTHING HERE GETS THE LAW
                // UNCHANGED, which is the same contract every other `Option`
                // above keeps: declining to speak must never silently buy a
                // steeper kill curve. The pivot defaults to `1.0` only so the
                // division is well-formed; with the exponent at `0.0` it is
                // unreachable.
                growth_base: rules.growth_base.unwrap_or(GrowthBaseCurve::IDENTITY),
                base_knockback_scale: rules.base_knockback_scale.unwrap_or(1.0).max(0.0),
                sakurai_angle: rules.sakurai_angle,
                art_hit_area_min: rules.art_hit_area_min.unwrap_or(0.0).max(0.0),
                crouch_cancel_scale: rules.crouch_cancel_scale,
                hit_repeat_window_scale: rules.hit_repeat_window_scale,
                grab_hold_base_seconds: rules.grab_hold_base_seconds,
                grab_hold_per_damage: rules.grab_hold_per_damage,
                grab_hold_max_seconds: rules.grab_hold_max_seconds,
                grab_height_limit: 0.0,
                grab_mash_seconds: rules.grab_mash_seconds,
                friendly_fire: rules.friendly_fire,
                participant_friendly_fire: None,
                clank_damage_window: rules.clank_damage_window,
                clank_rebound_speed: rules.clank_rebound_speed,
                edge_cancel_recovery: rules.edge_cancel_recovery.unwrap_or(false),
                special_turn: rules.special_turn.unwrap_or(false),
                special_turn_reverses_drift: rules.special_turn_reverses_drift.unwrap_or(false),
                sudden_death_damage: rules.sudden_death_damage,
                // A world that declared no rate barks on every hit, which is
                // what every body did before the knob existed.
                bark_chance: rules.bark_chance.unwrap_or(1.0).clamp(0.0, 1.0),
                ledge_trump_pop: rules.ledge_trump_pop.unwrap_or(0.0).max(0.0),
                ledge_trump_lockout: rules.ledge_trump_lockout.unwrap_or(0.0).max(0.0),
                ledge_occupancy: rules.ledge_occupancy.unwrap_or_default(),
                double_jump_cancel: rules.double_jump_cancel.unwrap_or(false),
                hitlag: rules.hitlag.unwrap_or_default(),
                hitstun_locks_actions: rules.hitstun_locks_actions.unwrap_or(false),
                world_freezes_on_hit: rules.world_freezes_on_hit.unwrap_or(true),
                hitstun_time: rules.hitstun_time.filter(|t| *t > 0.0),
                strike_weight: None,
                landing_lag: None,
            },
            // growth has NO world baseline to fall back to, unlike DI and
            // friendly fire: nothing outside a declaration authors it, so an
            // undeclared world is flat — which is every Ambition room today.
            None => Self {
                feel: None,
                di_max_angle: baseline_di,
                knockback_growth: 0.0,
                // an undeclared world POGOS, because that is what the authored
                // effect already does. Anything else would change every Ambition
                // room to buy a Smash feature.
                downward_hit: DownwardHitStyle::Pogo,
                meteor_lock_time: 0.0,
                rage_per_damage: 0.0,
                rage_max_scale: 1.0,
                stale_step: 0.0,
                stale_floor: 1.0,
                // both inert here: with `stale_step: 0.0` there is no weakening
                // to attenuate, and `1.0` leaves the percent term exactly as
                // the law first wrote it. An undeclared world is flat anyway
                // (`knockback_growth: 0.0` above), so the percent term is zero
                // whatever this says.
                stale_knockback_influence: 1.0,
                victim_percent_knockback_scale: 1.0,
                // An undeclared world's percent curve is the law as written.
                // Every Ambition room is undeclared, and its knockback must not
                // move to buy a platform-fighter feature — the same reasoning
                // `downward_hit` and `clank_damage_window` state above.
                growth_base: GrowthBaseCurve::IDENTITY,
                base_knockback_scale: 1.0,
                sakurai_angle: None,
                art_hit_area_min: 0.0,
                crouch_cancel_scale: 1.0,
                hit_repeat_window_scale: 1.0,
                grab_hold_base_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_hold_per_damage: 0.0,
                grab_hold_max_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_height_limit: UNDECLARED_GRAB_HEIGHT_LIMIT,
                grab_mash_seconds: FLAT_GRAB_MASH_SECONDS,
                friendly_fire: baseline_ff,
                participant_friendly_fire: None,
                // ⛔ AN UNDECLARED WORLD DOES NOT CLANK. Ambition's rooms are
                // not a fighting game: two swings meeting there have always both
                // landed, and turning that on to buy a Smash feature is the
                // mistake `downward_hit` above already names.
                clank_damage_window: 0.0,
                clank_rebound_speed: 0.0,
                // ⛔ AN UNDECLARED WORLD KEEPS ITS LAG. Nothing outside a
                // platform fighter was tuned expecting recovery to vanish at a
                // ledge — the same reasoning `clank_damage_window` states above.
                edge_cancel_recovery: false,
                // ⛔ AN UNDECLARED WORLD'S SPECIALS COME OUT THE WAY IT FACES.
                special_turn: false,
                special_turn_reverses_drift: false,
                sudden_death_damage: None,
                bark_chance: 1.0,
                ledge_trump_pop: 0.0,
                ledge_trump_lockout: 0.0,
                ledge_occupancy: LedgeOccupancy::Trump,
                double_jump_cancel: false,
                hitlag: ambition_platformer2d_core::hit_response::HitlagLaw::Scaled,
                hitstun_locks_actions: false,
                world_freezes_on_hit: true,
                hitstun_time: None,
                strike_weight: None,
                landing_lag: None,
            },
        }
    }

    /// These rules with `weight` as the room's line between light and heavy
    /// hits. See [`Self::strike_weight`].
    pub fn with_strike_weight(
        mut self,
        weight: Option<crate::strike_weight::StrikeWeightRules>,
    ) -> Self {
        self.strike_weight = weight;
        self
    }

    /// These rules with `share` as the room's share of each move's landing
    /// lag. See [`Self::landing_lag`].
    pub fn with_landing_lag(mut self, share: Option<crate::landing_lag::LandingLagRules>) -> Self {
        self.landing_lag = share;
        self
    }

    /// These rules with what the room states of its feel.
    pub fn with_feel(mut self, feel: Option<crate::feel::RoomFeel>) -> Self {
        self.feel = feel;
        self
    }

    /// These rules with the room's hit feel folded in: its hitlag law and its
    /// knockback scale, where it states them, replace the ruleset's. See
    /// [`crate::hit_feel`].
    pub fn with_hit_feel(mut self, feel: Option<crate::hit_feel::HitFeelRules>) -> Self {
        if let Some(law) = feel.and_then(|feel| feel.hitlag) {
            self.hitlag = law;
        }
        if let Some(scale) = feel.and_then(|feel| feel.knockback_scale) {
            self.base_knockback_scale = scale;
        }
        if let Some(chance) = feel.and_then(|feel| feel.bark_chance) {
            self.bark_chance = chance;
        }
        self
    }

    /// What this volume's own `base` does to its percent curve.
    ///
    /// `(base / pivot).max(1.0) ^ exponent`, and `1.0` whenever the ruleset
    /// declined to declare one. Three properties the callers depend on:
    ///
    /// * ⛔ IDENTITY IS EXACT, not approximate. At `exponent == 0.0` this
    ///   returns `1.0` by an early return rather than by `powf(0.0)`, so an
    ///   undeclared world is byte-identical and not merely close.
    /// * ⛔ IT NEVER RETURNS LESS THAN `1.0`. The `.max(1.0)` on the ratio means
    ///   a move lighter than the pivot is left alone instead of being weakened.
    /// * ⭐ IT READS `base` AND NOTHING ELSE, so it is a pure function of the
    ///   volume — no role, no verb, no move id. That is what lets it reach every
    ///   authored road at once: literals, named constants, `charge()` wrappers,
    ///   derived movesets and the ruleset fallback alike.
    pub fn growth_base_scale(&self, base: f32) -> f32 {
        self.growth_base.scale(base)
    }

    /// The room's complete ally damage policy.
    pub fn damage_policy(self) -> crate::targeting::DamagePolicy {
        crate::targeting::DamagePolicy {
            allies: self.friendly_fire,
            participants: self.participant_friendly_fire,
        }
    }

}

impl Default for ResolvedCombatTuning {
    /// What a world that declared nothing and installed no baseline resources
    /// resolves to: the fold over the baselines' own defaults. A composition
    /// that never installs the projection still resolves, rather than reading
    /// `None` as "zero rules".
    fn default() -> Self {
        Self::resolve_over(None, None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An absent baseline resource stands at its type's default: a world that
    /// installed the tuning resources and left them alone resolves the same as
    /// a world without them, and both are `Default`.
    #[test]
    fn a_world_without_its_baselines_resolves_as_one_with_them_untouched() {
        let untouched = ResolvedCombatTuning::resolve_over(
            None,
            Some(&crate::feel::FeelTuning::default()),
            Some(&crate::targeting::FriendlyFire::default()),
        );
        assert_eq!(ResolvedCombatTuning::resolve_over(None, None, None), untouched);
        assert_eq!(ResolvedCombatTuning::default(), untouched);
    }

    /// The curve every Ambition room outside the smash demo plays under is a
    /// NO-OP, and that is checked at bases spanning the whole roster rather
    /// than at one convenient number.
    #[test]
    fn an_undeclared_curve_changes_no_launch_at_any_base() {
        for base in [1.0, 40.0, 48.0, 120.0, 160.0, 367.2, 10_000.0] {
            assert_eq!(
                GrowthBaseCurve::IDENTITY.scale(base),
                1.0,
                "the identity curve moved a base-{base} volume, so every \
                 undeclared world just had its knockback retuned"
            );
        }
        assert_eq!(
            ResolvedCombatTuning::resolve(None, 0.12, false).growth_base,
            GrowthBaseCurve::IDENTITY,
            "an undeclared world resolved to something other than the identity"
        );
    }

    /// A JAB KEEPS ITS CURVE AND A SMASH DOES NOT. This is the entire point of
    /// the knob, and the 1.351 is the number the calibration rests on.
    #[test]
    fn the_smash_curve_separates_a_kill_move_from_a_poke() {
        let curve = GrowthBaseCurve {
            pivot: 48.0,
            exponent: 0.25,
            ceiling: 1.40,
        };
        // AT AND BELOW THE PIVOT, EXACTLY UNTOUCHED. 40.0 is the roster's
        // lightest measured jab; it must not move by so much as a float.
        assert_eq!(curve.scale(48.0), 1.0, "the pivot is not its own fixed point");
        assert_eq!(
            curve.scale(40.0),
            1.0,
            "the roster's lightest jab took a steepening it should be below"
        );
        // ABOVE IT, STRICTLY INCREASING IN BASE.
        let tilt = curve.scale(78.0);
        let smash = curve.scale(160.0);
        assert!(
            1.0 < tilt && tilt < smash,
            "the curve stopped being monotone in base: tilt {tilt}, smash {smash}"
        );
        // AND THE MEASURED FACTOR THE WHOLE CALIBRATION RESTS ON. A base-160
        // forward smash is the reference cell in BASELINE.md.
        assert!(
            (smash - 1.3512).abs() < 0.001,
            "the base-160 forward-smash factor is {smash}, not the 1.3512 the \
             KO thresholds were calibrated against"
        );
    }

    /// THE CEILING BINDS — proved by first showing the outlier it exists for
    /// genuinely overshoots without it.
    #[test]
    fn the_ceiling_holds_the_huge_base_finishers_where_their_author_put_them() {
        let curve = GrowthBaseCurve {
            pivot: 48.0,
            exponent: 0.25,
            ceiling: 1.40,
        };
        let uncapped = GrowthBaseCurve {
            ceiling: f32::INFINITY,
            ..curve
        };
        // `bivalence`, base 367.2, authors growth/base = 0.0093 — it opted OUT
        // of percent scaling, so it must not collect the biggest multiplier.
        let overshoot = uncapped.scale(367.2);
        assert!(
            overshoot > 1.6,
            "the outlier this ceiling exists for no longer overshoots \
             ({overshoot}), so this test would pass on a ceiling that never binds"
        );
        assert_eq!(
            curve.scale(367.2),
            1.40,
            "the ceiling let a huge-base finisher through"
        );
    }

    /// THE CURVE CAN ONLY EVER STEEPEN — both floors, each reachable from a
    /// plausible typo rather than from malice.
    #[test]
    fn a_curve_never_weakens_a_light_hit() {
        // A pivot above every authored base: everything is "below the jab".
        let high_pivot = GrowthBaseCurve {
            pivot: 10_000.0,
            exponent: 0.25,
            ceiling: f32::INFINITY,
        };
        for base in [1.0, 48.0, 160.0, 367.2] {
            assert_eq!(
                high_pivot.scale(base),
                1.0,
                "a base-{base} volume was WEAKENED by a mistyped pivot"
            );
        }
        // A ceiling below 1.0 is a nerf spelled as a cap.
        let sub_unit = GrowthBaseCurve {
            pivot: 48.0,
            exponent: 0.25,
            ceiling: 0.5,
        };
        assert_eq!(
            sub_unit.scale(160.0),
            1.0,
            "a sub-unit ceiling turned the kill curve into a nerf"
        );
    }

    /// A GRAB HOLDS THE HURT FIGHTER LONGER, AND STILL LETS GO.
    ///
    /// three points and not one: the base alone would pass with the rate at
    /// zero, and the rate alone would pass with no ceiling — which is the shape
    /// that turns a grab at high percent into a body removed from the match.
    #[test]
    fn a_grab_holds_longer_the_more_damage_the_captive_has_taken() {
        let rules = ResolvedCombatTuning {
            grab_hold_base_seconds: 1.5,
            grab_hold_per_damage: 0.02,
            grab_hold_max_seconds: 3.0,
            ..Default::default()
        };
        assert_eq!(rules.grab_hold_seconds(0), 1.5);
        assert_eq!(rules.grab_hold_seconds(50), 2.5);
        assert_eq!(
            rules.grab_hold_seconds(999),
            3.0,
            "a hold at high percent outlived its own ceiling"
        );
        // an undeclared world is FLAT, not zero: a rate of zero here would be
        // an instant release rather than "no percent mechanic".
        let flat = ResolvedCombatTuning::default();
        assert_eq!(flat.grab_hold_seconds(0), flat.grab_hold_seconds(300));
        assert!(flat.grab_hold_seconds(0) > 0.0);
    }

    #[test]
    fn an_undeclared_world_reads_its_own_baseline() {
        let resolved = ResolvedCombatTuning::resolve(None, 0.12, true);
        assert_eq!(resolved.di_max_angle, 0.12);
        assert!(resolved.friendly_fire);
    }

    /// The case the borrow could not express: a match's rules apply WITHOUT the
    /// baseline changing, so the world an experience authored is still there
    /// when the match ends.
    #[test]
    fn a_declaration_wins_without_disturbing_the_baseline() {
        let baseline_di = 0.12;
        let resolved = ResolvedCombatTuning::resolve(
            Some(CombatRules {
                stale_knockback_influence: None,
                victim_percent_knockback_scale: None,
                // This fixture is about a declaration not disturbing the
                // baseline, so it declines the kill-curve knob like the rest.
                growth_base: None,
                base_knockback_scale: None,
                sakurai_angle: None,
                art_hit_area_min: None,
                bark_chance: None,
                ledge_trump_pop: None,
                ledge_trump_lockout: None,
                ledge_occupancy: None,
                double_jump_cancel: None,
                hitlag: None,
                hitstun_locks_actions: None,
                world_freezes_on_hit: None,
                hitstun_time: None,
                di_max_angle: 0.30,
                knockback_growth: 0.0,
                downward_hit: DownwardHitStyle::Pogo,
                meteor_lock_time: 0.0,
                rage_per_damage: 0.0,
                rage_max_scale: 1.0,
                stale_step: 0.0,
                stale_floor: 1.0,
                crouch_cancel_scale: 1.0,
                hit_repeat_window_scale: 1.0,
                grab_hold_base_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_hold_per_damage: 0.0,
                grab_hold_max_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_mash_seconds: FLAT_GRAB_MASH_SECONDS,
                friendly_fire: false,
                clank_damage_window: 0.0,
                clank_rebound_speed: 0.0,
                edge_cancel_recovery: None,
                special_turn: None,
                special_turn_reverses_drift: None,
                sudden_death_damage: None,
            }),
            baseline_di,
            true,
        );
        assert_eq!(resolved.di_max_angle, 0.30);
        assert!(!resolved.friendly_fire);
        // The baseline is a value this function READ; there is no path by which
        // it could have been written. That is the whole point of the seam, and
        // asserting it here is the cheapest place to say so.
        assert_eq!(baseline_di, 0.12);
    }

    /// Dropping the declaration is the exit. No restore step, so no window in
    /// which the restore has not happened yet.
    #[test]
    fn dropping_the_declaration_returns_to_the_baseline_with_no_restore_step() {
        let declared = Some(CombatRules {
            stale_knockback_influence: None,
            victim_percent_knockback_scale: None,
            growth_base: None,
            base_knockback_scale: None,
            sakurai_angle: None,
            art_hit_area_min: None,
            bark_chance: None,
            ledge_trump_pop: None,
            ledge_trump_lockout: None,
            ledge_occupancy: None,
            double_jump_cancel: None,
            hitlag: None,
            hitstun_locks_actions: None,
            world_freezes_on_hit: None,
            hitstun_time: None,
            di_max_angle: 0.30,
            knockback_growth: 0.0,
            downward_hit: DownwardHitStyle::Pogo,
            meteor_lock_time: 0.0,
            rage_per_damage: 0.0,
            rage_max_scale: 1.0,
            stale_step: 0.0,
            stale_floor: 1.0,
            crouch_cancel_scale: 1.0,
            hit_repeat_window_scale: 1.0,
            grab_hold_base_seconds: FLAT_GRAB_HOLD_SECONDS,
            grab_hold_per_damage: 0.0,
            grab_hold_max_seconds: FLAT_GRAB_HOLD_SECONDS,
            grab_mash_seconds: FLAT_GRAB_MASH_SECONDS,
            friendly_fire: true,
            clank_damage_window: 0.0,
            clank_rebound_speed: 0.0,
            edge_cancel_recovery: None,
            special_turn: None,
            special_turn_reverses_drift: None,
            sudden_death_damage: None,
        });
        assert_eq!(
            ResolvedCombatTuning::resolve(declared, 0.12, false).di_max_angle,
            0.30
        );
        assert_eq!(
            ResolvedCombatTuning::resolve(None, 0.12, false),
            ResolvedCombatTuning {
                feel: None,
                di_max_angle: 0.12,
                // ⭐ SPELLED OUT RATHER THAN DEFAULTED: `Default` IS this fold,
                // so only a literal can pin what an undeclared world plays
                // under. `1.0` each is the law as first written — see the None
                // arm above.
                stale_knockback_influence: 1.0,
                victim_percent_knockback_scale: 1.0,
                // ...and identity for the base-referenced kill curve, which is
                // a no-op at every base.
                growth_base: GrowthBaseCurve::IDENTITY,
                base_knockback_scale: 1.0,
                sakurai_angle: None,
                art_hit_area_min: 0.0,
                // An undeclared world barks on every hit.
                bark_chance: 1.0,
                ledge_trump_pop: 0.0,
                ledge_trump_lockout: 0.0,
                ledge_occupancy: LedgeOccupancy::Trump,
                double_jump_cancel: false,
                hitlag: ambition_platformer2d_core::hit_response::HitlagLaw::Scaled,
                hitstun_locks_actions: false,
                world_freezes_on_hit: true,
                hitstun_time: None,
                knockback_growth: 0.0,
                downward_hit: DownwardHitStyle::Pogo,
                meteor_lock_time: 0.0,
                rage_per_damage: 0.0,
                rage_max_scale: 1.0,
                stale_step: 0.0,
                stale_floor: 1.0,
                crouch_cancel_scale: 1.0,
                hit_repeat_window_scale: 1.0,
                grab_hold_base_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_hold_per_damage: 0.0,
                grab_hold_max_seconds: FLAT_GRAB_HOLD_SECONDS,
                grab_height_limit: UNDECLARED_GRAB_HEIGHT_LIMIT,
                grab_mash_seconds: FLAT_GRAB_MASH_SECONDS,
                friendly_fire: false,
                participant_friendly_fire: None,
                clank_damage_window: 0.0,
                clank_rebound_speed: 0.0,
                // ⛔ AN UNDECLARED WORLD KEEPS ITS LAG. Nothing outside a
                // platform fighter was tuned expecting recovery to vanish at a
                // ledge — the same reasoning `clank_damage_window` states above.
                edge_cancel_recovery: false,
                // ⛔ AN UNDECLARED WORLD'S SPECIALS COME OUT THE WAY IT FACES.
                special_turn: false,
                special_turn_reverses_drift: false,
                sudden_death_damage: None,
                // ⛔ NO GAME, NO HEAVY HITS: the engine draws no line.
                strike_weight: None,
                landing_lag: None,
            }
        );
    }
}

#[cfg(test)]
mod rage_tests {
    use super::*;

    fn raging(per_damage: f32, max_scale: f32) -> ResolvedCombatTuning {
        ResolvedCombatTuning {
            rage_per_damage: per_damage,
            rage_max_scale: max_scale,
            ..ResolvedCombatTuning::default()
        }
    }

    /// A LOSING FIGHTER HITS HARDER, UP TO A CEILING.
    ///
    /// the reason rage exists at all: a body already scales the knockback it
    /// TAKES by its own damage, so without this the fighter behind is punished
    /// twice — easier to launch and no harder to launch with. And the cap is not
    /// decoration: uncapped, the last stock stops being a fight.
    #[test]
    fn rage_grows_with_the_attackers_own_damage_and_stops_at_the_cap() {
        let rules = raging(0.01, 1.5);
        assert_eq!(rules.rage_scale(0), 1.0, "a fresh fighter got a bonus");
        assert_eq!(rules.rage_scale(50), 1.5);
        assert!(rules.rage_scale(20) > 1.0 && rules.rage_scale(20) < 1.5);
        assert_eq!(
            rules.rage_scale(500),
            1.5,
            "rage ran past its ceiling, so the last stock is a coin flip"
        );
        assert_eq!(rules.rage_scale(-7), 1.0, "healed below zero paid a bonus");
    }

    /// AND A GAME THAT DECLARES NO RAGE NEVER GETS ANY.
    ///
    /// the floor that keeps Ambition's PvE unchanged: the baseline declares
    /// `0.0`, and a rate of zero must be exactly `1.0` however hurt the attacker
    /// is — not `1.0 + 0.0 * n` rounded, but the early return.
    #[test]
    fn an_undeclared_world_has_no_rage() {
        let plain = ResolvedCombatTuning::default();
        assert_eq!(plain.rage_per_damage, 0.0);
        for damage in [0, 1, 50, 999] {
            assert_eq!(plain.rage_scale(damage), 1.0);
        }
        // and a rate with a ceiling of 1.0 cannot help either, whatever the
        // rate says — the cap is the authority.
        assert_eq!(raging(0.05, 1.0).rage_scale(200), 1.0);
    }
}

#[cfg(test)]
mod stale_tests {
    use super::*;

    /// STALING WEARS THE DAMAGE DOWN IN FULL AND THE LAUNCH DOWN A LITTLE.
    ///
    /// ⭐ The arithmetic of the split, pinned at the numbers Smash actually
    /// declares: a fully stale move sits at the `0.55` floor, and an influence
    /// of `0.30` leaves the percent term at `1 - 0.30 * (1 - 0.55)` = `0.865`.
    /// Damage still falls to 55% — `stale_scale` is untouched and asserted
    /// here beside it, because the WHOLE point is that these two numbers are
    /// now allowed to differ.
    #[test]
    fn a_declared_influence_softens_the_launch_without_softening_the_damage() {
        let rules = ResolvedCombatTuning {
            stale_step: 0.05,
            stale_floor: 0.55,
            stale_knockback_influence: 0.30,
            ..ResolvedCombatTuning::default()
        };
        // nine landings reach the floor: 1 - 0.05*9 = 0.55.
        let damage_scale = rules.stale_scale(9);
        assert_eq!(damage_scale, 0.55, "the damage answer moved");
        assert!(
            (rules.knockback_stale_scale(damage_scale) - 0.865).abs() < 1e-6,
            "a fully stale launch kept {} of its reach, not 0.865",
            rules.knockback_stale_scale(damage_scale)
        );
        // ⛔ AND THE LAUNCH IS NOT NEARLY HALVED — acceptance item (E). The
        // defect this split repairs was the launch losing 45% alongside the
        // damage; the repaired law may weaken it, but not like that.
        assert!(
            rules.knockback_stale_scale(damage_scale) > 0.8,
            "full staleness still gutted the launch"
        );
        // A FRESH move is untouched on both axes, exactly.
        assert_eq!(rules.stale_scale(0), 1.0);
        assert_eq!(rules.knockback_stale_scale(1.0), 1.0);
    }

    /// ⛔ DECLINING TO SPEAK GETS THE FULL WEAKENING, NOT NONE OF IT.
    ///
    /// the direction of the default matters: an undeclared influence must be
    /// the strongest weakening this law can express, so a ruleset that says
    /// nothing can never silently BUY itself a stronger knockback curve by
    /// omission. `1.0` makes `knockback_stale_scale` the identity on the
    /// damage scale, which is the closest this shape gets to the single
    /// multiplier it replaced.
    #[test]
    fn an_undeclared_influence_passes_the_damage_staling_straight_through() {
        let plain = ResolvedCombatTuning::default();
        assert_eq!(plain.stale_knockback_influence, 1.0);
        for damage_scale in [0.0, 0.55, 0.75, 1.0] {
            assert_eq!(
                plain.knockback_stale_scale(damage_scale),
                damage_scale,
                "an undeclared influence altered the weakening"
            );
        }
        // and `resolve` agrees with `default` — the two baselines are one
        // answer spelled twice, which is the bug this asserts against.
        let resolved = ResolvedCombatTuning::resolve(None, 0.0, false);
        assert_eq!(resolved.stale_knockback_influence, 1.0);
        assert_eq!(resolved.victim_percent_knockback_scale, 1.0);
    }

    /// A ZERO INFLUENCE DIVORCES THEM COMPLETELY, and an out-of-range one is
    /// clamped rather than inverting the launch.
    #[test]
    fn the_influence_is_bounded_at_both_ends() {
        let none = ResolvedCombatTuning {
            stale_knockback_influence: 0.0,
            ..ResolvedCombatTuning::default()
        };
        for damage_scale in [0.0, 0.55, 1.0] {
            assert_eq!(none.knockback_stale_scale(damage_scale), 1.0);
        }
        // Above 1.0 cannot make staling weaken the launch MORE than it weakens
        // the damage; below 0.0 cannot turn staling into a bonus.
        let over = ResolvedCombatTuning {
            stale_knockback_influence: 4.0,
            ..ResolvedCombatTuning::default()
        };
        assert_eq!(over.knockback_stale_scale(0.55), 0.55);
        let under = ResolvedCombatTuning {
            stale_knockback_influence: -2.0,
            ..ResolvedCombatTuning::default()
        };
        assert_eq!(under.knockback_stale_scale(0.55), 1.0);
    }

    fn staling(step: f32, floor: f32) -> ResolvedCombatTuning {
        ResolvedCombatTuning {
            stale_step: step,
            stale_floor: floor,
            ..ResolvedCombatTuning::default()
        }
    }

    /// A MOVE THROWN AGAIN AND AGAIN IS WORTH LESS, DOWN TO A FLOOR.
    #[test]
    fn staling_falls_with_repetition_and_stops_at_the_floor() {
        let rules = staling(0.1, 0.5);
        assert_eq!(rules.stale_scale(0), 1.0, "a fresh move was already stale");
        assert!((rules.stale_scale(1) - 0.9).abs() < 1e-6);
        assert!((rules.stale_scale(3) - 0.7).abs() < 1e-6);
        assert_eq!(
            rules.stale_scale(9),
            0.5,
            "staling ran past its floor, so a worn move stops being a move"
        );
    }

    /// AND AN UNDECLARED WORLD NEVER STALES ANYTHING.
    #[test]
    fn an_undeclared_world_has_no_staling() {
        let plain = ResolvedCombatTuning::default();
        assert_eq!(plain.stale_step, 0.0);
        for n in [0, 1, 5, 9] {
            assert_eq!(plain.stale_scale(n), 1.0);
        }
        // A floor of 1.0 cannot weaken anything either, whatever the step says.
        assert_eq!(staling(0.2, 1.0).stale_scale(9), 1.0);
    }
}

/// A game's bounds and room observers for native hit reception.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HitReceptionRules {
    pub max_events: u32,
    pub room_observers: Vec<String>,
}
impl Default for HitReceptionRules {
    fn default() -> Self { Self { max_events: 64, room_observers: Vec::new() } }
}
impl HitReceptionRules {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.max_events == 0 { problems.push("hit_receptions.max_events must be positive".into()); }
        if self.room_observers.iter().any(|key| key.trim().is_empty()) {
            problems.push("hit_receptions.room_observers must have nonempty selectors".into());
        }
        problems
    }
}

/// A game's bounds and room observers for native projectile outcomes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectileOutcomeRules {
    pub max_events: u32,
    pub room_observers: Vec<String>,
}
impl Default for ProjectileOutcomeRules {
    fn default() -> Self { Self { max_events: 64, room_observers: Vec::new() } }
}
impl ProjectileOutcomeRules {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.max_events == 0 { problems.push("projectile_outcomes.max_events must be positive".into()); }
        if self.room_observers.iter().any(|key| key.trim().is_empty()) {
            problems.push("projectile_outcomes.room_observers must have nonempty selectors".into());
        }
        problems
    }
}
