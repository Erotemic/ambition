//! Reusable autonomous-controller policy.
//!
//! A [`BrainProfile`] describes how an autonomous controller chooses; body
//! capabilities remain authoritative on the body. A profile may express normalized
//! effort and spatial thresholds, but it must not manufacture abilities or duplicate
//! body limits such as absolute movement speed.
//!
//! The same profile can therefore drive different bodies while respecting each
//! body's live capabilities and movement parameters.

use super::CharacterBrainTemplate;

/// A firing cycle chosen by a controller. The held weapon owns the shot rate.
/// The controller only chooses how long it aims, shoots, and cools.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RangedVolley {
    /// Seconds of warning before the first shot.
    pub windup_s: f32,
    /// Seconds in which the controller holds the fire intent.
    pub firing_s: f32,
    /// Seconds after a volley before the next windup.
    pub recovery_s: f32,
    /// The lane the driver selects before it starts the warning.
    #[serde(default)]
    pub aim: VolleyAim,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub enum VolleyAim {
    #[default]
    Target,
    /// Line up with the target and fire parallel to the local floor.
    Level { height_tolerance_px: f32 },
}

/// A developer's standing override of what every AUTHORED actor's brain is.
///
/// ⭐⭐ THE INVERSION D33 ASKED FOR: *the sim reads a SESSION-OWNED override that
/// the dev tool WRITES, never the dev crate itself.* Until 2026-09-02 the
/// simulation called `ambition_dev_tools::brain_override::forced_profile()` and
/// `forced_preset()` while BUILDING A LIVE BRAIN — the actor kernel reaching UP
/// into a developer crate to decide what the world contains, which is the
/// authority that carve exists to remove. `ClockScaleRequest` had already shown
/// the shape for slow-motion; this is the same move for brains.
///
/// ⛔ ABSENT AND DEFAULT BOTH MEAN "THE AUTHOR DECIDES", which is exactly what an
/// unset environment variable meant before. A composition with no developer
/// tools installs nothing and every placement resolves its own brain.
///
/// ⚠ AND IT STOPS BEING A HIDDEN PROCESS INPUT. The old road was a `OnceLock`
/// over `std::env::var`, resolved once per PROCESS: a fixture could not set it,
/// two tests in one binary could not disagree about it, and the value steering a
/// run appeared in no snapshot. A resource is ordinary state — a test sets it,
/// and what a measurement was taken under is visible to the census that prints
/// it.
///
/// ⛔ IT CHANGES THE ROOM, AND THAT IS THE POINT — see
/// `ambition_dev_tools::brain_override`, which still owns the environment names
/// and the reason the knob exists. This type owns only the VALUE.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct AuthoredBrainOverride {
    /// Force every authored actor's brain PRESET. `None` = the placement decides.
    pub preset: Option<String>,
    /// Force every authored actor's autonomous PROFILE. `None` = the author decides.
    ///
    /// ⭐ A SECOND FIELD AND NOT A MODE OF THE FIRST, because the preset road
    /// cannot reach the brains that perceive: every catalog preset lowers to an
    /// arm `tick_simple_state_machine` answers, and that takes no `WorldView`.
    /// `Fighter` is reachable only through a character's autonomous profile.
    pub profile: Option<String>,
}

impl AuthoredBrainOverride {
    /// The preset every authored actor is forced to, or `None`.
    pub fn preset(&self) -> Option<&str> {
        self.preset.as_deref()
    }

    /// The autonomous profile every authored actor is forced to, or `None`.
    pub fn profile(&self) -> Option<&str> {
        self.profile.as_deref()
    }
}

fn default_turns_at_walls() -> bool {
    true
}

/// The middle rung: a profile that names the fighter template and nothing else
/// gets a fighter rather than a refusal.
fn default_fighter_level() -> u8 {
    5
}

/// An unhurried patrol: half the body's top speed. The number the runtime
/// hard-coded before a profile could state one.
fn default_patrol_effort() -> f32 {
    0.5
}

/// A chase is everything the body has, which is what makes noticing you matter.
fn default_chase_effort() -> f32 {
    1.0
}

/// The neutral game a Smash-template driver starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum SmashBase {
    /// A light grunt that closes and camps (`SmashCfg::STRIKER_DEFAULT`).
    #[default]
    Striker,
    /// A longer reach and a slower chase (`SmashCfg::BRUTE_DEFAULT`).
    Heavy,
    /// Footsies, neutral hops and a spacing and retreat rhythm
    /// (`SmashCfg::DUELIST_DEFAULT`).
    Duelist,
}

/// How an autonomous participant driving this body decides what to do.
///
/// Reusable across characters by design: several distinct bodies may name the
/// same profile, and the same body may be driven by a different one in a
/// different context. Nothing here says what the body can physically do.
///
///  AND NOTHING HERE SAYS WHO THIS BODY'S ENEMIES ARE. This answers *how
/// aggressively do I close, how far away do I notice, which attack do I prefer,
/// how do I patrol* — never *is that a target*. Hostility is a relationship, and
/// a relationship belongs to the PLACEMENT and the session: `SpawnDisposition`,
/// factions, teams. The driver is handed eligible targets and decides what to do
/// about them.
///
/// The giant GNU was its motivating case and it is the proof it was unnecessary — the mount is
/// a `StandStill` driver with a zero aggro radius, so its POLICY already said it never seeks
/// anybody, and its placement now says `Peaceful` because that is where "this creature is not
/// your enemy" belongs.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct BrainProfile {
    /// Which motion / decision policy the brain instantiates.
    pub template: CharacterBrainTemplate,
    /// Distance (px) inside which this driver engages a foe it knows of.
    ///
    /// ⭐ IT DOES NOT DECIDE WHAT THE BODY KNOWS. The body's senses do
    /// (`perception_of` in the actor kernel): a sighted body knows a foe in its
    /// view or in its memory, and the brain's target position is that belief.
    /// This radius is a preference applied to the known foe, so a foe at 400 px
    /// can be seen and left alone, and a radius past the viewport keeps a
    /// chase going toward a remembered foe. It can never name a foe the body
    /// does not know, because the distance it compares is the distance to the
    /// belief.
    #[serde(default)]
    pub aggro_radius: f32,
    /// Distance (px) at which this driver commits to an attack.
    #[serde(default)]
    pub attack_range: f32,
    /// Simple walkers turn away from a semantic side contact.
    ///
    /// Control policy, consumed by the Patrol/Wanderer templates through
    /// `BrainSnapshot` — the movement kernel only publishes the wall-contact
    /// fact and never changes facing. It lives here rather than on the body so
    /// that human control, a Smash fighter brain, scripted control and a future
    /// remote/RL controller do not inherit a hidden locomotion policy merely by
    /// inhabiting the same body.
    #[serde(default = "default_turns_at_walls")]
    pub turns_at_walls: bool,
    /// Simple walkers turn back where their ground runs out (a pit lip, a
    /// block's corner, a slope too steep to climb) instead of walking off it.
    ///
    /// Off by default: a Mary-O crony walking off a ledge is the genre. A
    /// Sanic badnik pacing its hill is the other genre. Same ownership as
    /// `turns_at_walls`: the kernel publishes the fact, the brain decides.
    #[serde(default)]
    pub turns_at_ledges: bool,
    /// Patrol effort as a fraction of the body's own top speed. Profiles
    /// author normalized effort rather than world-space speed.
    #[serde(default = "default_patrol_effort")]
    pub patrol_effort: f32,
    /// The same, for a committed chase.
    #[serde(default = "default_chase_effort")]
    pub chase_effort: f32,
    /// The driver goes to a foe that stands on another surface by the room's
    /// routes (jumps and drops), and does not only run at it. Read by the
    /// `MeleeBrute` template; it needs the navigation advisor. A decision
    /// about how to PLAY a body, so it is here and not on the body.
    #[serde(default)]
    pub navigates: bool,
    /// Which rung of the fighter ladder a [`CharacterBrainTemplate::Fighter`]
    /// driver plays at — difficulty, which is a controller fact. Ignored by
    /// every other template.
    #[serde(default = "default_fighter_level")]
    pub fighter_level: u8,
    /// The driver raises the body's guard against a swing. Read by the
    /// `Fighter` and `Smash` templates. Off by default: a body can own a shield
    /// that only a person uses. The seats of a match turn it on.
    #[serde(default)]
    pub raises_guard: bool,
    /// What a [`CharacterBrainTemplate::Dummy`] does. Ignored by every other
    /// template.
    #[serde(default)]
    pub dummy: super::dummy::DummyHabit,
    /// The neutral game a [`CharacterBrainTemplate::Smash`] driver starts from.
    /// Ignored by every other template.
    #[serde(default)]
    pub smash_base: SmashBase,
    /// Smash-template dash-to-close: a richer option set that dashes to close a
    /// large gap.
    #[serde(default)]
    pub smash_sprint_to_close: bool,
    /// When provoked from peaceful, force an aggressive MeleeBrute policy with
    /// at least this aggro radius. `None` = use the template's default
    /// aggressive brain.
    #[serde(default)]
    pub provoke_forced_brute_min_aggro: Option<f32>,
    /// How long this driver waits after starting a melee swing before it may
    /// commit to another, in seconds. Armed onto the body's melee floor when a
    /// brain-driven swing starts, and closed on the brain's swing gates.
    ///
    /// It reads as a body number and is not one, by exactly the argument already made for
    /// `aggro_radius` and `attack_range`: a radius at which a driver notices, a range at which it
    /// commits, and a rate at which it commits again are all decisions about how to PLAY a body,
    /// and a human or scripted controller in the same body must not inherit them.
    ///
    /// Unauthored is `0.0`: no floor. The engine holds no pacing number of its own.
    #[serde(default)]
    pub attack_cooldown_s: f32,
    /// Optional volley timing for a ranged skirmisher. The weapon still gates
    /// every shot with its own `refire_s`. Other templates ignore this policy.
    #[serde(default)]
    pub ranged_volley: Option<RangedVolley>,
    /// This driver CALLS OUT what it sees to allies that share sightings too,
    /// and hears theirs: a foe one of them sees becomes a remembered sighting
    /// for every ally within the caller's view (see
    /// [`crate::perception::WorldMemory::hear`]). A crew, not a set of
    /// strangers. Senses stay bounded — word travels only between bodies that
    /// can see each other, and hearsay fades like any memory.
    ///
    /// Off by default: sharing trades away some of the juking bounded
    /// perception exists for, so a character opts in.
    #[serde(default)]
    pub shares_sightings: bool,
    /// This driver has EYES: it notices a foe only ahead of it and with
    /// nothing solid between. Once it has noticed, it turns and keeps the foe
    /// while nothing solid is between, and after that its memory fades as any
    /// does. A blow tells it who struck. So a player can go past its back or
    /// behind a wall.
    ///
    /// Off by default: a body notices each foe within `aggro_radius`.
    #[serde(default)]
    pub watches: bool,
    /// After each swing, a `MeleeBrute` backs away from its foe this long, in
    /// seconds, before it comes in again: hit and run. The rhythm makes a
    /// fight readable, and the back-off is the player's opening. `0.0` (the
    /// default) presses on.
    #[serde(default)]
    pub retreat_after_swing_s: f32,
    /// How a melee body fights besides closing and swinging
    /// ([`MeleeTactics`]): read by `MeleeBrute`. The default is none of it.
    #[serde(default)]
    pub tactics: MeleeTactics,
}

/// How a melee body fights, besides closing and swinging (Jon, 2026-10-18:
/// enemies "get stuck if you are on a platform above them ... they all move
/// towards you, there is never any defensive move away, and they cluster a
/// bit together"). Each is off by default, so a body states what it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeTactics {
    /// A foe above it, out of its reach and of its routes, is waited for
    /// this far to its own side of the foe (px), facing up at it, and not
    /// stood under. `0.0` stands under.
    #[serde(default)]
    pub lurk_px: f32,
    /// With an ally between it and its foe, it hangs back out of reach and
    /// waits its turn, so a pack spreads out and does not stack on the foe.
    #[serde(default)]
    pub waits_its_turn: bool,
    /// Step away to bring the foe in front of the attack and past its near edge.
    #[serde(default)]
    pub backs_out_of_melee_gap: bool,
    /// It holds just out of reach, then commits in, swings, and backs out
    /// again ([`Footsies`]). `None` closes straight in.
    #[serde(default)]
    pub footsies: Option<Footsies>,
    /// When it is hit it backs away this long (s). `0.0` stands its ground.
    #[serde(default)]
    pub flinch_back_s: f32,
    /// When its guard turns a strike aside, it answers ([`Counter`]) while
    /// the body that swung is locked out. `None` does not answer.
    #[serde(default)]
    pub counter: Option<Counter>,
    /// Between its swings it is FADED (a spirit, Jon 2026-10-22: the
    /// spectral wolf "fades between attacks"): drawn faint, nothing hits it,
    /// and its touch does not hurt. It is solid from the start of a swing to
    /// the end of its recovery, and while it reels from a hit. The rule is
    /// `ambition_combat::fade`.
    #[serde(default)]
    pub fades: bool,
    /// When it first sees its foe it stops and looks (s): the startle before
    /// the chase, as Hollow Knight's enemies do (Jon, 2026-10-30: "notice,
    /// space, telegraph, attack"). Its sheet's `notice` row is drawn over the
    /// beat when it has one. It notices again after it has lost its foe.
    /// `0.0` gives chase at once. A `Fighter` with a notice beat is a room's
    /// enemy, and fights only a foe inside its aggro radius (`FighterEngagement`);
    /// a `Fighter` with none fights at any distance, as a match seat does.
    #[serde(default)]
    pub notice_s: f32,
    /// A flyer lined up over its foe hangs still this long before it dives
    /// (s): the tell. Its sheet's `windup` row is drawn over it. `0.0` dives
    /// at once.
    #[serde(default)]
    pub dive_tell_s: f32,
    /// A crawler targets a foe up to this distance below its ceiling grip.
    /// A value of zero disables the drop.
    #[serde(default)]
    pub ceiling_drop_px: f32,
}

/// The answer to a deflected strike ([`MeleeTactics::counter`]).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Counter {
    /// How long after the deflect it answers (s): the tell. Shorter than the
    /// guard's lockout, or the answer comes too late to punish.
    #[serde(default)]
    pub after_s: f32,
    /// The verb it answers with.
    #[serde(default)]
    pub with: CounterVerb,
}

/// The verb of a [`Counter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum CounterVerb {
    /// Its melee swing.
    #[default]
    Melee,
    /// Its special: a move of its own for the answer (a shield bash).
    Special,
}

/// Holding just out of reach ([`MeleeTactics::footsies`]).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Footsies {
    /// How far from its foe it holds (px), past its reach.
    pub hold_px: f32,
    /// How long it holds before it commits in (s); each body waits a little
    /// more or less, and each wait differs from the last.
    pub wait_s: f32,
}

impl Default for BrainProfile {
    fn default() -> Self {
        Self {
            template: CharacterBrainTemplate::MeleeBrute,
            aggro_radius: 0.0,
            attack_range: 0.0,
            turns_at_walls: true,
            turns_at_ledges: false,
            patrol_effort: default_patrol_effort(),
            chase_effort: default_chase_effort(),
            navigates: false,
            fighter_level: default_fighter_level(),
            raises_guard: false,
            dummy: Default::default(),
            smash_base: SmashBase::Striker,
            smash_sprint_to_close: false,
            provoke_forced_brute_min_aggro: None,
            attack_cooldown_s: 0.0,
            ranged_volley: None,
            shares_sightings: false,
            watches: false,
            retreat_after_swing_s: 0.0,
            tactics: MeleeTactics::default(),
        }
    }
}

impl BrainProfile {
    /// Whether this policy engages a foe and attacks it, and does not only
    /// stand, wander or react.
    pub fn fights(&self) -> bool {
        use CharacterBrainTemplate as T;
        self.aggro_radius > 0.0 && match self.template {
            T::MeleeBrute | T::Skirmisher | T::Sniper | T::ChargeCrash | T::Smash | T::Aerial | T::Fighter => true,
            T::StandStill | T::TurnToVisitors | T::Dummy | T::Wanderer => false,
        }
    }

    /// The speed this driver patrols a body at: its effort against the body's
    /// own top speed. Computed where a driver is lowered, never stored, so a
    /// policy swapped in later (a provocation) paces the body by its own effort.
    pub fn patrol_speed(&self, body_top_speed: f32) -> f32 {
        body_top_speed * self.patrol_effort
    }

    /// The same, for a committed chase.
    pub fn chase_speed(&self, body_top_speed: f32) -> f32 {
        body_top_speed * self.chase_effort
    }

    /// A profile that only names its template — every policy knob at its
    /// default. The shape a peaceful or scripted body wants.
    pub fn from_template(template: CharacterBrainTemplate) -> Self {
        Self {
            template,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A template-only profile is complete and receives the runtime defaults.
    #[test]
    fn a_template_only_profile_keeps_the_runtime_defaults() {
        let profile: BrainProfile = ron::from_str("(template: Wanderer)")
            .expect("a profile may author nothing but its template");
        assert_eq!(profile.template, CharacterBrainTemplate::Wanderer);
        assert!(
            profile.turns_at_walls,
            "a walker that authors nothing still turns at walls"
        );
        assert_eq!(profile.fighter_level, 5, "the middle rung, not rung zero");
        assert_eq!(profile.patrol_effort, 0.5, "the runtime's old hard-code");
        assert_eq!(profile.chase_effort, 1.0);
    }

    #[test]
    fn volley_is_opt_in_and_round_trips_through_a_brain_profile() {
        let plain: BrainProfile = ron::from_str("(template: Skirmisher)").unwrap();
        assert_eq!(plain.ranged_volley, None);
        let authored: BrainProfile = ron::from_str(
            "(template: Skirmisher, ranged_volley: Some((windup_s: 0.55, firing_s: 0.78, recovery_s: 1.45)))"
        ).unwrap();
        assert_eq!(authored.ranged_volley, Some(RangedVolley {
            windup_s: 0.55,
            firing_s: 0.78,
            recovery_s: 1.45,
            aim: VolleyAim::Target,
        }));
        let parsed: BrainProfile = ron::from_str(&ron::to_string(&authored).unwrap()).unwrap();
        assert_eq!(parsed, authored);
    }

    /// An authored value beats the default, so the test above is not
    /// measuring a struct that ignores its input.
    #[test]
    fn authored_policy_wins_over_the_default() {
        let profile: BrainProfile = ron::from_str(
            "(template: Smash, aggro_radius: 220.0, attack_range: 36.0, \
             turns_at_walls: false, fighter_level: 9, smash_base: Duelist, \
             patrol_effort: 0.4783, chase_effort: 0.8)",
        )
        .expect("the authored form parses");
        assert_eq!(profile.aggro_radius, 220.0);
        assert_eq!(profile.attack_range, 36.0);
        assert!(!profile.turns_at_walls);
        assert_eq!(profile.fighter_level, 9);
        assert_eq!(profile.smash_base, SmashBase::Duelist);
        assert_eq!(profile.patrol_effort, 0.4783, "a tuned amble survives");
        assert_eq!(profile.chase_effort, 0.8);
    }

    /// A misspelled knob is a REFUSAL, not a silent no-op.
    ///
    /// The same contract `ArchetypeSpec` learned the hard way: without
    /// `deny_unknown_fields` an authored `agro_radius` compiles clean and the
    /// mechanic never fires, which looks identical to authoring nothing.
    #[test]
    fn an_unknown_knob_is_rejected() {
        let parsed: Result<BrainProfile, _> =
            ron::from_str("(template: Wanderer, agro_radius: 220.0)");
        assert!(
            parsed.is_err(),
            "a misspelled policy knob must fail to parse, not vanish"
        );
    }
}
