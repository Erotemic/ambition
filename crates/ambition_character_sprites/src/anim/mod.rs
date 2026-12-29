//! Animation pickers over gameplay-core actor/player state.

#[allow(
    unused_imports,
    reason = "`non_looping` is read by this module's tests"
)]
use ambition_sprite_sheet::character::{non_looping, CharacterAnim};

use ambition_platformer2d_core as ae;

/// Below this speed in canonical body units per second along its run axis,
/// a player's sprite shows its Idle row.
/// A presentation dead band: the gameplay gait has one band for every body
/// (`ambition_combat::hurtbox_resolution::STANDING_BELOW`).
pub const PLAYER_IDLE_BELOW: f32 = 12.0;
/// A cling that goes down its wall faster than this (canonical body units/s) is a slide.
pub const WALL_SLIDE_ABOVE: f32 = 40.0;
/// Below this speed in canonical body units per second along its run axis,
/// an actor's sprite shows its Idle row.
pub const ACTOR_IDLE_BELOW: f32 = 8.0;
/// A body in the run gait at or above this fraction of its OWN top speed
/// ([`MotionSpeeds::top_speed`], without a timed boost) shows its `sprint`
/// row. A picture choice only: the gait the simulation and the hurt geometry
/// read stays `Running`. A sheet with no `sprint` row draws its `run` row
/// (`CharacterAnim::Sprint` falls back to `Run`).
///
/// The Sonic 2 rule (Jon, 2026-10-25: "It should play very similar to Sonic
/// 2"): the full-speed run plays AT top speed. Held input stops exactly at
/// the top speed, so a run on the flat that reaches it holds the row with no
/// flicker; a climb that slows the body below it shows the run again. The
/// small margin below `1.0` absorbs float rounding only.
pub const SPRINT_FRAC: f32 = 0.98;

/// What a body's motion model says about its speed, for the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionSpeeds {
    /// The body's canonical top speed without a timed boost
    /// (`MotionModel::unboosted_top_speed`), or `0.0` when the body has no
    /// model (it never sprints).
    pub top_speed: f32,
    /// The world speed along the surface the body rides (`MotionModel::ground_speed`),
    /// or `None` when it rides none. On a wall or a loop this is the speed of
    /// the run; the run component along the gravity frame's side is not.
    pub ground_speed: Option<f32>,
}

impl MotionSpeeds {
    pub fn of(model: Option<&ae::MotionModel>, velocity: ae::Vec2) -> Self {
        model.map_or_else(Self::default, |model| Self {
            top_speed: model.unboosted_top_speed(),
            ground_speed: model.ground_speed(velocity),
        })
    }
}

use ambition_characters::actor::body::BodyAnimFacts;
use ambition_combat::components::MeleeSwing;

/// Pick the player's animation from ECS animation state and engine state.
///
/// Priority: hit > blink-in/out > slash > fly > dash > airborne (jump/fall) > run/walk/idle.
/// Free-flight overrides ground/airborne motion because the engine integrator already disables
/// gravity in flight; the visual should reflect the active mode rather than whatever fall/run
/// inertia happens to read. Whatever owns the death beat arms `BodyAnimFacts::death_anim_timer`
/// and the `Death` row plays above everything until it runs out. `BlinkOut` is used while the
/// blink button is held/aiming, and `BlinkIn` is held briefly after a committed blink so
/// VFX/camera have time to sell the arrival.
///
/// `anim` is the authoritative ECS component for presentation timers.
/// `combat` provides `hitstun_timer` (now on `BodyCombat`).
/// `attack` is the active swing from `player::BodyMelee`; `None` when idle.
///
/// Phase 2 migration: the remaining player state (velocity, ground,
/// wall, blink/aim, flight, dash, ledge) comes in as five cluster
/// component references so this helper has no dependency on the
/// legacy `ae::Player` aggregate.
/// Compact-body silhouette mode the picker reads at low priority (mirrors the
/// engine `BodyMode` subset that has its own sprite row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompactBody {
    #[default]
    None,
    Slide,
    Crawl,
    Crouch,
}

/// A resolved ledge read (already mapped from hang/getup-kind to its row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgeRead {
    Grab,
    Getup,
    Roll,
    GetupAttack,
}

impl LedgeRead {
    fn anim(self) -> CharacterAnim {
        match self {
            LedgeRead::Grab => CharacterAnim::LedgeGrab,
            LedgeRead::Getup => CharacterAnim::LedgeGetup,
            LedgeRead::Roll => CharacterAnim::LedgeRoll,
            LedgeRead::GetupAttack => CharacterAnim::LedgeGetupAttack,
        }
    }
}

/// Whether the locomotion tail reads as a ground walker or an aerial flyer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locomotion {
    #[default]
    Grounded,
    Aerial,
}

/// Archetype-agnostic animation facts: everything the ONE anim-priority ladder
/// ([`pick_body_anim`]) reads, in no particular field order. A player fills the
/// rich set from its `Body*` clusters; an enemy/NPC fills a sparse set (the
/// states it can't be in stay at their inert defaults). So an actor "rises" to a
/// richer animation as it gains state, instead of each archetype carrying its
/// own priority ladder — the relativity principle, applied to presentation.
///
/// Built per frame by [`pick_player_anim`] / [`pick_actor_anim`] (the thin
/// per-body adapters), which is also where the per-body quirks live: the attack
/// row a swing maps to, the locomotion speed metric (the RUN component along the
/// body's own `side` axis when grounded, vs total speed when aerial), and the
/// speed thresholds.
#[derive(Clone, Copy, Debug, Default)]
pub struct BodyAnimView {
    pub dead: bool,
    pub hit: bool,
    pub dodge_roll: bool,
    /// The AERIAL evade, distinct from the ground roll on purpose: it picks the `Roll` row,
    /// whose own fallback is `DodgeRoll`, so a sheet with one curl still animates and a sheet with
    /// two shows two maneuvers.
    pub air_dodge: bool,
    /// Launched and helpless — the struck pose held through the arc.
    pub tumbling: bool,
    /// Prone on the floor after an unteched landing.
    pub knocked_down: bool,
    /// Standing up out of a knockdown or a tech (the invulnerable beat).
    pub getting_up: bool,
    pub blink_in: bool,
    pub blocking: bool,
    /// Actor charge→thrust special (glider zoning); highest combat read after hit.
    pub special: bool,
    pub shooting: bool,
    /// The melee row to play while mid-swing (directional for the player,
    /// Punch/Slash for actors). `None`  not attacking.
    pub melee_attack: Option<CharacterAnim>,
    pub aiming: bool,
    pub wall_jump: bool,
    pub interacting: bool,
    pub blink_out: bool,
    pub ledge: Option<LedgeRead>,
    pub flying: bool,
    pub swimming: bool,
    /// Persistent curled ball (spin dash roll / morph ball). Outranks the
    /// dash + airborne reads: a ball flying off a ramp is still a ball.
    pub rolling: bool,
    /// Held in another body's hands. Outranks every locomotion read: a captive
    /// is not walking, falling or idling, whatever its velocity says.
    pub held: bool,
    /// The guard shattered and this body is dizzy. Outranks `blocking` for the
    /// obvious reason — there is no guard to draw — and sits with the reeling
    /// reads because that is what it is.
    pub guard_broken: bool,
    pub dash_startup: bool,
    pub dashing: bool,
    pub ladder_climbing: bool,
    pub wall_grab: bool,
    /// Clinging to a wall and sliding down it faster than a hold.
    pub wall_sliding: bool,
    /// Climbing a wall the body clings to (the `wall_climb` ability).
    pub wall_climbing: bool,
    pub gliding: bool,
    pub airborne: bool,
    /// Only read while `airborne`: up  Jump, else Fall.
    pub moving_up: bool,
    /// `Some(hard)` while a landing-recovery pose is held (grounded only).
    pub landing: Option<bool>,
    /// Grounded braking against travel (`BodyMotionFacts::skidding`).
    pub skidding: bool,
    pub compact: CompactBody,
    pub locomotion: Locomotion,
    /// Locomotion speed in canonical body units per second. Grounded is the
    /// speed along the run axis or ridden surface; aerial is total speed.
    ///
    /// it was `|vel.x|` until, which is the same number only while
    /// gravity is vertical — see [`body_view_from_body`] for the wall case that
    /// exposed it.
    pub speed: f32,
    /// Grounded: `speed < idle_below`  Idle.
    pub idle_below: f32,
    /// Grounded: this body is in a RUN (`BodyMotionFacts::running`).
    ///
    /// this replaces a `run_above: Option<f32>` whose two setters
    /// DISAGREED, along the player/actor line. `pick_player_anim` set
    /// `Some(220.0)` and `pick_actor_anim` set `None`, and `None` means
    /// *cap at Walk* — so the protagonist could run and every CPU fighter in
    /// the game was capped at a walk, drawing `walk` at full sprint. The `run`
    /// row every fighter sheet draws was unreachable for the bodies that do most
    /// of the running.
    ///
    /// and a raw speed threshold was the wrong question anyway: `220.0` is an
    /// absolute px/s, so a slow heavy could never run and a fast character was
    /// always running. A gait is speed against THIS body's own top speed, which
    /// is what `MovementTuning::run_commit_frac` asks and the kernel publishes.
    pub running: bool,
    /// Grounded: this body's speed as a fraction of its own unboosted top
    /// speed. A run at or above [`SPRINT_FRAC`] is a sprint. `0.0` when the
    /// top speed is not known, which never sprints.
    pub top_speed_frac: f32,
    /// Grounded: standing on the brink of a ledge
    /// (`BodyMotionFacts::teetering`). A body that would stand still there
    /// teeters.
    pub teetering: bool,
    /// Aerial: `speed > fly_above`  Fly, else Idle (hover).
    pub fly_above: f32,
}

/// The single animation-priority ladder every body runs. Each archetype's
/// adapter builds a [`BodyAnimView`] and calls this; the ordering here is the
/// player's full ladder, with the actor-only reads (`dead`, `special`, the
/// Punch swing row) folded in at their priorities. Inert states (a `None`
/// ledge, `false` flags) fall straight through, so a sparse actor view lands on
/// the shared locomotion tail.
/// The two fighter facts that are not the movement kernel's, taken beside
/// [`BodyMotionFacts`](ambition_platformer2d_core::BodyMotionFacts) by
/// [`body_state_clip`].
///
/// they are separate because they are owned elsewhere: `held` is combat's
/// capture relation mirrored onto `BodyAnimFacts`, and `guard_break` is the
/// shield cluster's. Neither is something the movement kernel publishes about
/// itself, and folding them into the motion facts would say it does.
/// Which beat of a shield break a body is in.
///
/// the genre draws a break as a SEQUENCE — launched off the ground, falling,
/// collapsed, recovering — and the simulation publishes ONE countdown. The beat
/// is derived from that countdown and the length it started at
/// (`BodyShieldState::break_phase`), so four poses cost no new state.
///
/// the boundaries live HERE and nowhere else. They are presentation
/// timing, not feel: a sheet that draws the four rows wants them apportioned the
/// way the art was drawn, and a sheet that draws none is unaffected because
/// every chain falls back to `dizzy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardBreakBeat {
    /// The shatter itself — the body is thrown off the ground.
    Launch,
    /// Falling back down from the shatter.
    Fall,
    /// Face-down and helpless. The long middle, and the beat that reads as the
    /// punish window.
    Collapse,
    /// Coming back up, still unable to act.
    Recover,
}

impl GuardBreakBeat {
    /// `phase` is `0.0` at the shatter, approaching `1.0` at recovery.
    pub fn from_phase(phase: f32) -> Self {
        if phase < Self::Fall.start_phase() {
            Self::Launch
        } else if phase < Self::Collapse.start_phase() {
            Self::Fall
        } else if phase < Self::Recover.start_phase() {
            Self::Collapse
        } else {
            Self::Recover
        }
    }

    /// The fraction of the full shield break at which this beat starts.
    pub const fn start_phase(self) -> f32 {
        match self {
            Self::Launch => 0.0,
            Self::Fall => 0.12,
            Self::Collapse => 0.30,
            Self::Recover => 0.85,
        }
    }

    /// every chain ends at `dizzy`, so a sheet that draws none of the four
    /// rows is answered exactly as it was before the sequence existed.
    pub fn clip_chain(self) -> &'static [&'static str] {
        match self {
            Self::Launch => &["shield_break_launch", "shield_break_fall", "dizzy", "hit", "idle"],
            Self::Fall => &["shield_break_fall", "dizzy", "hit", "idle"],
            Self::Collapse => &["shield_break_collapse", "dizzy", "hit", "idle"],
            Self::Recover => &["shield_break_recover", "dizzy", "hit", "idle"],
        }
    }
}

/// Which recoil a hit that did not launch is drawn with: where on the body it
/// landed, or in the air. Melee draws a hit high, mid or low on the ground
/// from the hurtbox it struck, and one aerial recoil off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recoil {
    High,
    Mid,
    Low,
    Air,
}

impl Recoil {
    /// The recoil of a hit that landed `struck_height` px above the centre of
    /// a body `body_height` px tall (`BodyCombat::struck_height`). The body's
    /// top and bottom thirds are high and low.
    pub fn of(struck_height: f32, body_height: f32, airborne: bool) -> Self {
        let third = body_height / 6.0;
        if airborne {
            Self::Air
        } else if struck_height > third {
            Self::High
        } else if struck_height < -third {
            Self::Low
        } else {
            Self::Mid
        }
    }

    /// The rows it asks for, new pose first, then the one recoil every sheet
    /// drew before.
    pub fn clip_chain(self) -> &'static [&'static str] {
        match self {
            Self::High => &["hit_high", "hit", "idle"],
            Self::Mid => &["hit_mid", "hit", "idle"],
            Self::Low => &["hit_low", "hit", "idle"],
            Self::Air => &["hit_air", "hit", "fall", "idle"],
        }
    }
}

const LAUNCH_UP_CLIPS: &[&str] = &["launch_up", "launch", "tumble", "hit", "fall", "idle"];
const LAUNCH_SIDE_CLIPS: &[&str] = &["launch_horizontal", "launch", "tumble", "hit", "fall", "idle"];
const LAUNCH_DOWN_CLIPS: &[&str] = &["launch_down", "meteor", "launch", "tumble", "hit", "fall", "idle"];
const TUMBLE_CLIPS: &[&str] = &["tumble", "hit", "fall", "idle"];

/// The body clock that owns a reaction chain.
pub fn reaction_beat_for_clip(chain: &[&str]) -> Option<ambition_combat::hurtbox_resolution::ReactionBeat> {
    use ambition_combat::hurtbox_resolution::ReactionBeat;
    if pictures_a_recoil(chain) {
        Some(ReactionBeat::Recoil)
    } else if [LAUNCH_UP_CLIPS, LAUNCH_SIDE_CLIPS, LAUNCH_DOWN_CLIPS].contains(&chain) {
        Some(ReactionBeat::Launch)
    } else if chain == TUMBLE_CLIPS {
        Some(ReactionBeat::Tumble)
    } else {
        None
    }
}

fn pictures_a_recoil(chain: &[&str]) -> bool {
    [Recoil::High, Recoil::Mid, Recoil::Low, Recoil::Air]
        .iter()
        .any(|recoil| recoil.clip_chain() == chain)
}

/// The extent of a body of `size` along `dir`, for an axis-aligned `dir`.
pub fn extent_along(size: ae::Vec2, dir: ae::Vec2) -> f32 {
    size.x * dir.x.abs() + size.y * dir.y.abs()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterClipFacts {
    /// This body is in another body's hands.
    pub held: bool,
    /// This body has somebody in ITS hands.
    pub holding: bool,
    /// This body's guard shattered, and WHICH BEAT of the break it is in.
    /// `None` when no break is running.
    ///
    /// a beat rather than a bool because the sheets draw four poses for one
    /// timer; see [`GuardBreakBeat`].
    pub guard_break: Option<GuardBreakBeat>,
    /// This body's PERFECT-SHIELD window is live
    /// (`BodyShieldState::parrying()`).
    ///
    /// under `ParryTiming::OnRelease` the window is live while the guard is
    /// DOWN, so this is deliberately not conditioned on the guard being raised.
    pub parrying: bool,
    /// This body's guard TOOK a hit and is paying shieldstun for it
    /// (`BodyShieldState::stun_timer`).
    ///
    /// not [`Self::guard_break`] — the shield HELD. A break is the
    /// floor game; this is the beat a blocked hit costs a defender.
    pub guard_stunned: bool,
    /// This body is drawn struck by a hit that did not launch it, and where.
    /// `None` when it is not drawn struck. Each road asks it with the read its
    /// own `hit` uses, so the recoil replaces the frames that drew `hit`.
    pub recoil: Option<Recoil>,
    /// This body is petting another (`BodyAnimFacts::petting`).
    pub petting: bool,
    /// This body is being petted (`BodyAnimFacts::petted`).
    pub petted: bool,
}

impl FighterClipFacts {
    /// The social-gesture half of these facts, read off a body's animation facts.
    pub fn with_gestures(mut self, anim: Option<&ambition_characters::actor::BodyAnimFacts>) -> Self {
        self.petting = anim.is_some_and(|anim| anim.petting);
        self.petted = anim.is_some_and(|anim| anim.petted);
        self
    }
}

/// The rows of a floor recovery of `kind`, preferred first.
pub fn recovery_clip(kind: ambition_platformer2d_core::movement::knockdown::GetupKind) -> &'static [&'static str] {
    use ambition_platformer2d_core::movement::knockdown::GetupKind;
    match kind {
        GetupKind::Tech => &["tech", "getup", "land_recovery", "idle"],
        GetupKind::TechRoll => &["tech_roll", "roll", "tech", "getup", "idle"],
        GetupKind::GetupRoll => &["getup_roll", "roll", "getup", "idle"],
        // Caught on a wall or a ceiling, the body is in the air. The two are
        // drawn apart where a sheet authors both (the Polygon libraries,
        // George); a ceiling tech borrows the wall's row where only that is
        // drawn, and falls where neither is.
        GetupKind::WallTech => &["wall_tech", "fall", "idle"],
        GetupKind::CeilingTech => &["ceiling_tech", "wall_tech", "fall", "idle"],
        GetupKind::Getup | GetupKind::GetupAttack => &["getup", "land_recovery", "idle"],
    }
}

/// The authored ROW a body's fighter state asks to be drawn as, when the new
/// sheets have one, with the fallback chain for the sheets that do not.
///
/// sprite redirect P2. The engine already produces these states and
/// [`pick_body_anim`] already reads them — but it can only answer in
/// [`CharacterAnim`], which has no variant for `air_dodge`, `tumble`,
/// `knockdown` or `getup`, so all four collapse onto `Roll` / `Hit` / `LandHard`
/// / `LandRecovery`. The new fighter sheets draw them separately. This is the
/// same clip-request seam a MOVE uses, for a state that has no `MoveSpec`.
///
/// the facts are READ, never inferred. No velocity heuristics, no
/// "it looks airborne so it must be tumbling" — every term here is a flag the
/// movement kernel publishes about itself.
///
/// the priority order mirrors `pick_body_anim`'s exactly, and that is not
/// tidiness: a knocked-down body is still inside its hitstun, so answering the
/// tumble first would draw the launched pose through the whole prone beat and
/// the knockdown would never be seen.
///
/// The floor game's three pictures are the kernel's facts: which way a launch
/// threw the body (`launched`), which way up it lies (`prone_face_down`) and
/// which way out it took (`getup`). Each row names its new pose first and the
/// row a sheet drew before it after, so a sheet without the new pose draws
/// what it drew before. A sheet with no floor row lies down with its death, which
/// holds its last frame; a character whose death leaves no body on the floor
/// must not state `tumbles`.
pub fn body_state_clip(
    facts: &ambition_platformer2d_core::BodyMotionFacts,
    fighter: FighterClipFacts,
) -> Option<&'static [&'static str]> {
    // ABOVE the floor game, for the same reason `pick_body_anim` puts it
    // there: a body in somebody's hands is not doing anything else.
    if fighter.held {
        return Some(&["grabbed", "hit", "idle"]);
    }
    if facts.knocked_down {
        return Some(if facts.prone_face_down {
            &["prone_face_down", "knockdown", "prone", "death_idle", "death", "land_hard", "hit", "idle"]
        } else {
            &["prone_face_up", "knockdown", "prone", "death_idle", "death", "land_hard", "hit", "idle"]
        });
    }
    // The recovery's own episode, not its invulnerability: the two are
    // separate windows (ACT3), and the picture is the action's.
    if let Some(getup) = facts.getup {
        return Some(recovery_clip(getup.kind));
    }
    // FOUR beats out of ONE timer, and no new simulation state: the sim still
    // publishes one `break_timer`, and `BodyShieldState::break_total` records how
    // long THIS break was, so the phase — and the beat — is derived.
    if let Some(beat) = fighter.guard_break {
        return Some(beat.clip_chain());
    }
    // The launch, while it holds the body helpless: drawn the way the hit
    // threw it, decided once at the launch. The rest of the tumble, with
    // control back, is the tumble row.
    if facts.tumbling {
        use ambition_platformer2d_core::movement::knockdown::LaunchDirection;
        return Some(match facts.launched {
            Some(LaunchDirection::Up) => LAUNCH_UP_CLIPS,
            Some(LaunchDirection::Side) => LAUNCH_SIDE_CLIPS,
            Some(LaunchDirection::Down) => LAUNCH_DOWN_CLIPS,
            None => TUMBLE_CLIPS,
        });
    }
    // BELOW everything above it: a captor that got knocked down is not holding
    // anybody any more, and a captor mid-throw has a MOVE, which outranks every
    // state row. What is left is the beat between the grab and the decision,
    // which drew the standing pose.
    if fighter.holding {
        return Some(&["grab_hold", "grab", "idle"]);
    }
    // A pet holds both bodies still for its whole length, so nothing below can
    // be happening; a hit or a floor-game state above ends it on screen.
    if fighter.petting {
        return Some(ambition_characters::actor::body::PETTING_CLIPS);
    }
    if fighter.petted {
        return Some(ambition_characters::actor::body::PETTED_CLIPS);
    }
    if facts.air_dodging {
        return Some(&["air_dodge", "roll", "fall", "idle"]);
    }
    // ABOVE no floor-game state and below all of them: a spot dodge is an
    // ordinary grounded action, and the only thing it has to outrank is the ROLL
    // it shares a timer with. `CharacterAnim` answers both as `DodgeRoll`, so
    // without this row a body that stood its ground is drawn rolling.
    if facts.spot_dodging {
        return Some(&["spot_dodge", "crouch", "roll", "idle"]);
    }
    // A body that gets up from a ledge: the row is timed to the getup
    // (`LedgeFacts::progress`), so the body stands when the picture does.
    if let Some(ledge) = facts.ledge.filter(|ledge| ledge.climbing) {
        return Some(ledge_getup_clip(ledge.getup_kind));
    }
    // The ground roll, travel and endlag as one picture: the row is timed to
    // the roll (`dodge_roll_progress`), so the body comes out of the roll as
    // the roll ends rather than snapping upright. A back roll has its own row.
    if facts.dodge_roll_progress.is_some() && facts.ledge.is_none() {
        return Some(if facts.dodge_roll_back { &["roll_back", "roll", "idle"] } else { &["roll", "idle"] });
    }
    // THE PERFECT SHIELD, and it is a REFINEMENT of the block — the same
    // shape as `spot_dodge` refining the roll above. `pick_body_anim` answers
    // every guarding body with one `Block`, so a guard merely held and a guard
    // that caught something perfectly drew the identical pose. The sheets have
    // drawn them apart the whole time.
    //
    // ABOVE the shieldstun row: both can be live on the same tick, and the
    // parry is the thing the PLAYER did.
    if fighter.parrying {
        return Some(&["parry", "block", "idle"]);
    }
    // the guard took a hit and HELD — distinct from `guard_broken` far above,
    // which is the floor game. This is the beat a blocked hit costs a defender,
    // and it is what makes shieldstun visible rather than merely true.
    if fighter.guard_stunned {
        return Some(&["shield_hit", "block", "idle"]);
    }
    // BELOW the guard rows: a blocked hit can arm the same flash, and the
    // guard that held it is the picture.
    if let Some(recoil) = fighter.recoil {
        return Some(recoil.clip_chain());
    }
    // LAST, because it is the least urgent thing a body can be doing and every
    // state above it can overlap the squat's few frames. It is here at all
    // because the squat is a COMMITMENT the player can see coming — the beat a
    // short hop is decided in — and it drew the standing pose.
    if facts.jump_squatting {
        return Some(&["jump_squat", "crouch", "idle"]);
    }
    None
}

pub fn pick_body_anim(v: &BodyAnimView) -> CharacterAnim {
    use CharacterAnim::*;
    if v.dead {
        return Death;
    }
    // the floor game outranks the hit flash. A knocked-down body is still inside its
    // hitstun, so reading `hit` first would draw the struck pose for the whole prone beat and
    // the knockdown would be invisible. ABOVE the floor game and the hit flash: a body in
    // somebody's hands is not doing anything else, and its velocity is the captor's.
    if v.held {
        return Hit;
    }
    if v.knocked_down {
        return LandHard;
    }
    if v.getting_up {
        return LandRecovery;
    }
    // a shattered guard reads as reeling, which is the closest row this
    // 56-variant vocabulary owns. this is the TAIL of the ladder, not the
    // answer: `body_state_clip` asks the sheet for `dizzy` first, and a fighter
    // sheet has that row. This arm is what a sheet without one lands on.
    if v.hit || v.tumbling || v.guard_broken {
        return Hit;
    }
    if v.dodge_roll {
        return DodgeRoll;
    }
    if v.air_dodge {
        return Roll;
    }
    if v.blink_in {
        return BlinkIn;
    }
    if v.blocking {
        return Block;
    }
    if v.special {
        return Special;
    }
    if v.shooting {
        return Shoot;
    }
    if let Some(swing) = v.melee_attack {
        return swing;
    }
    if v.wall_jump {
        return WallJump;
    }
    if v.interacting {
        return Interact;
    }
    if v.blink_out {
        return BlinkOut;
    }
    if let Some(ledge) = v.ledge {
        return ledge.anim();
    }
    if v.flying {
        return Fly;
    }
    if v.swimming {
        return Swim;
    }
    if v.rolling {
        return Roll;
    }
    if v.dash_startup {
        return DashStartup;
    }
    if v.dashing {
        return Dash;
    }
    if v.ladder_climbing {
        return LadderClimb;
    }
    if v.wall_grab {
        return WallGrab;
    }
    if v.wall_sliding {
        return WallSlide;
    }
    if v.wall_climbing {
        return WallClimb;
    }
    if v.gliding {
        return FloatGlide;
    }
    if v.airborne {
        // A crouch that leaves the ground is a crouch jump, and it is a real
        // move in the games this borrows from. Asked BEFORE the plain airborne
        // answer, because this branch used to run first and swallowed it.
        if matches!(v.compact, CompactBody::Crouch) && v.moving_up {
            return CrouchJump;
        }
        return if v.moving_up { Jump } else { Fall };
    }
    if let Some(hard) = v.landing {
        return if hard { LandHard } else { LandRecovery };
    }
    if v.skidding {
        return Skid;
    }
    match v.compact {
        CompactBody::Slide => return Slide,
        CompactBody::Crawl => return Crawl,
        // A crouch that is MOVING is a crouch walk. The compact stance used to
        // answer with one row for both, so a shuffling duck was a statue.
        CompactBody::Crouch => {
            return if v.speed > v.idle_below {
                CrouchWalk
            } else {
                Crouch
            }
        }
        CompactBody::None => {}
    }
    match v.locomotion {
        // ⭐ AIM IS THE STANDING POSE, NOT A BODY STATE. A held charge is a
        // button, and the legs still do what the body does: aiming outranked
        // every locomotion row, so a body that walked while it charged slid
        // along in one still frame. The charge itself is drawn apart from
        // the pose, where its shot will be born.
        Locomotion::Aerial => {
            if v.speed > v.fly_above {
                Fly
            } else if v.aiming {
                Aim
            } else {
                Idle
            }
        }
        // The simulation's gait rule with this picker's own dead band
        // (`idle_below`), so outside the band the row agrees with the rig clip
        // the body's hurt geometry is solved from (`BodyPoseClock::gait`, whose
        // band is `hurtbox_resolution::STANDING_BELOW` for every body). A skid
        // has already returned above.
        Locomotion::Grounded => match ambition_combat::hurtbox_resolution::grounded_gait(
            v.speed,
            v.running,
            false,
            v.idle_below,
        ) {
            ambition_combat::hurtbox_resolution::Gait::Standing => {
                if v.aiming {
                    Aim
                } else if v.teetering {
                    Teeter
                } else {
                    Idle
                }
            }
            ambition_combat::hurtbox_resolution::Gait::Walking => Walk,
            // The same gait, refined for the picture only: the hurt geometry
            // and the rig clip read it as `Running`.
            ambition_combat::hurtbox_resolution::Gait::Running | ambition_combat::hurtbox_resolution::Gait::Sprinting => {
                if v.top_speed_frac >= SPRINT_FRAC {
                    Sprint
                } else {
                    Run
                }
            }
            ambition_combat::hurtbox_resolution::Gait::Skidding => Skid,
        },
    }
}

/// The rows of a getup from a ledge, the best first.
pub fn ledge_getup_clip(kind: ae::LedgeGetupKind) -> &'static [&'static str] {
    match kind {
        ae::LedgeGetupKind::Climb | ae::LedgeGetupKind::Vault => &["ledge_getup", "ledge_climb", "ledge_grab"],
        ae::LedgeGetupKind::Roll => &["ledge_roll", "roll"],
        ae::LedgeGetupKind::Attack => &["ledge_getup_attack", "ledge_attack", "ledge_getup"],
    }
}

/// Resolve the published ledge facts ([`ae::LedgeFacts`]) into the visual ledge
/// read (`None`  not on a ledge): a held hang is `Grab`; once committed the
/// getup-kind selects the climb / roll / attack getup. SHARED by every body —
/// the player and any actor that grows a ledge-grab limb route through this one
/// mapping.
fn ledge_read(ledge: Option<ae::LedgeFacts>) -> Option<LedgeRead> {
    ledge.map(|s| {
        if !s.climbing {
            LedgeRead::Grab
        } else {
            match s.getup_kind {
                ae::LedgeGetupKind::Climb | ae::LedgeGetupKind::Vault => LedgeRead::Getup,
                ae::LedgeGetupKind::Roll => LedgeRead::Roll,
                ae::LedgeGetupKind::Attack => LedgeRead::GetupAttack,
            }
        }
    })
}

/// Map the engine `BodyMode` subset that owns a compact-silhouette sprite row.
fn compact_from_mode(mode: ambition_platformer2d_core::player_state::BodyMode) -> CompactBody {
    use ambition_platformer2d_core::player_state::BodyMode;
    match mode {
        BodyMode::Sliding => CompactBody::Slide,
        BodyMode::Crawling => CompactBody::Crawl,
        BodyMode::Crouching => CompactBody::Crouch,
        _ => CompactBody::None,
    }
}

/// Fill every [`BodyAnimView`] field that is derived purely from the shared
/// `Body*` clusters + the published [`ae::BodyMotionFacts`] projection — the
/// reads that are IDENTICAL for every body, player or brain-driven actor. This is the convergence seam: whatever
/// state a body's brain drives its real clusters into (a dash, a blink, flight,
/// a shield, a ladder climb, a wall-grab, a crouch/slide) animates the same way
/// for everyone, because everyone reads it here.
///
/// The per-archetype adapter ([`pick_player_anim`] / [`pick_actor_anim`]) then
/// overlays the fields this builder deliberately leaves at their inert defaults:
/// the `dead` / `hit` source (player combat-cluster vs actor status), the melee
/// row, the presentation-timer reads the player feeds itself (shoot / aim /
/// wall-jump / interact / dash-startup / landing / blink-in), and the locomotion
/// metric + speed thresholds. `speed` is seeded with the grounded metric
/// (the run component along the body's own `side` axis); an aerial adapter
/// overrides it with total speed.
///
/// `motion` is what the body's motion model says about its speed
/// ([`MotionSpeeds::of`]).
pub fn body_view_from_body(
    kinematics: &ae::BodyKinematics,
    ground: &ae::BodyGroundState,
    facts: &ae::BodyMotionFacts,
    flight: &ae::BodyFlightState,
    body_mode: &ae::BodyModeState,
    env_contact: &ae::BodyEnvironmentContact,
    abilities: &ae::BodyAbilities,
    shield: &ae::BodyShieldState,
    frame: ae::AccelerationFrame,
    motion: MotionSpeeds,
) -> BodyAnimView {
    use ambition_platformer2d_core::player_state::BodyMode;
    // THE THREE READS BELOW ARE FRAME-RELATIVE, AND EACH WAS A WORLD-AXIS
    // TEST THAT ONLY LOOKED RIGHT UNDER VERTICAL GRAVITY.
    //
    // row never played — but upside-down on a ceiling it did. Turn gravity sideways and the run
    // axis becomes world-y: a body at full sprint reads `|vel.x| ≈ 0`, lands under `idle_below`,
    // and stands still.
    //
    // At unit scale and with `down == (0, 1)`, these tests give the
    // same result as the original world-axis tests.
    // Convert world velocities to canonical body units before the pose tests.
    // The motion kernel restores canonical tuning after each step.
    let scale = kinematics.material.scale();
    let velocity = kinematics.vel / scale;
    let ground_speed = motion.ground_speed.map(|speed| speed / scale);
    let along_run = velocity.dot(frame.side);
    let along_fall = velocity.dot(frame.down);
    BodyAnimView {
        // The dodge↔ledge guard: a roll that is part of a ledge getup keeps the
        // dedicated `LedgeRoll` row instead of the grounded `DodgeRoll`.
        dodge_roll: facts.dodge_rolling && facts.ledge.is_none(),
        air_dodge: facts.air_dodging,
        tumbling: facts.tumbling && !facts.knocked_down,
        knocked_down: facts.knocked_down,
        // The getup beat is the recovery that follows standing up or teching,
        // and only while the body is NOT already prone again.
        getting_up: facts.getup.is_some() && !facts.knocked_down,
        blocking: shield.active && abilities.abilities.shield,
        guard_broken: shield.broken(),
        blink_out: facts.blink_telegraph,
        ledge: ledge_read(facts.ledge),
        flying: flight.fly_enabled,
        swimming: env_contact.is_swimming(&abilities.abilities),
        dashing: facts.dashing,
        skidding: facts.skidding,
        // High-priority climb (ladder/vine) vs the low-priority compact silhouette
        // (slide/crawl/crouch) are distinct fields checked at distinct priorities.
        ladder_climbing: matches!(body_mode.body_mode, BodyMode::Climbing),
        // A cling that holds or rises is a grab; one that goes down the wall
        // faster than a hold is a slide.
        wall_grab: !ground.on_ground
            && facts.wall_clinging
            && !facts.wall_climbing
            && along_fall < WALL_SLIDE_ABOVE,
        wall_sliding: !ground.on_ground
            && facts.wall_clinging
            && !facts.wall_climbing
            && along_fall >= WALL_SLIDE_ABOVE,
        wall_climbing: !ground.on_ground && facts.wall_clinging && facts.wall_climbing,
        gliding: facts.gliding,
        airborne: !ground.on_ground,
        // Rising = moving AGAINST gravity. (Under `down == (0,1)` this is the
        // old `vel.y < -10.0` at unit scale.)
        moving_up: along_fall < -10.0,
        compact: compact_from_mode(body_mode.body_mode),
        // the grounded metric is the RUN component, not total speed: a body
        // sliding straight down its own wall must stay Idle, not walk in place.
        // A body that RIDES a surface runs along it, so its ground speed is the
        // metric: on the wall of a loop the side component is near zero, and
        // a full-speed lap read as Idle.
        speed: ground_speed.unwrap_or(along_run.abs()),
        running: facts.running || facts.initial_dashing,
        teetering: facts.teetering,
        // Speed along the ground, not the run-axis metric: on a slope or a
        // loop the run axis foreshortens it.
        top_speed_frac: if motion.top_speed > 0.0 {
            ground_speed.unwrap_or_else(|| velocity.length()) / motion.top_speed
        } else {
            0.0
        },
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn pick_player_anim(
    anim: &BodyAnimFacts,
    combat: &ambition_characters::actor::BodyCombat,
    attack: Option<&MeleeSwing>,
    kinematics: &ae::BodyKinematics,
    ground: &ae::BodyGroundState,
    facts: &ae::BodyMotionFacts,
    flight: &ae::BodyFlightState,
    body_mode: &ae::BodyModeState,
    env_contact: &ae::BodyEnvironmentContact,
    abilities: &ae::BodyAbilities,
    shield: &ae::BodyShieldState,
    frame: ae::AccelerationFrame,
    motion: MotionSpeeds,
) -> CharacterAnim {
    // Movement/ability fields come from the shared cluster builder (identical to
    // every actor); the player overlays its combat-cluster hit read, its own
    // presentation-timer reads, and its grounded thresholds. Each line below is
    // the exact predicate the old per-branch ladder used.
    let mut v = body_view_from_body(
        kinematics,
        ground,
        facts,
        flight,
        body_mode,
        env_contact,
        abilities,
        shield,
        frame,
        motion,
    );
    // The player is ALIVE again by the time anything draws it — the respawn is
    // immediate — so its death cannot be read off liveness the way an actor's is.
    // The beat that owns the death arms this timer; see `death_anim_timer`.
    v.dead = anim.death_anim_timer > 0.0;
    v.hit = combat.shows_hit_recoil();
    v.shooting = anim.shoot_anim_timer > 0.0;
    // Gate the attack row on the live swing's PHASE (startup/active), the same
    // read `pick_actor_anim` uses — NOT `slash_anim_timer`. Every body melees
    // through the moveset runtime, which gives the swing but never arms
    // `slash_anim_timer`, so reading the timer left the body stuck on its
    // locomotion row for the whole swing; the phase read is the melee row source.
    v.melee_attack = attack
        .filter(|s| {
            matches!(
                s.phase(),
                Some(ambition_combat::AttackPhase::Startup | ambition_combat::AttackPhase::Active)
            )
        })
        .map(|s| directional_attack_anim(Some(s)));
    v.blink_in = anim.blink_arrival_left > 0.0 && v.melee_attack.is_none() && !v.shooting;
    v.aiming = anim.aim_anim_active;
    v.wall_jump = anim.wall_jump_anim_timer > 0.0;
    v.interacting = anim.interact_anim_timer > 0.0;
    v.rolling = anim.rolling;
    v.held = anim.held;
    v.dash_startup = anim.dash_startup_timer > 0.0;
    v.landing = (anim.land_anim_timer > 0.0 && !facts.initial_dashing).then_some(anim.land_anim_hard);
    v.idle_below = PLAYER_IDLE_BELOW;
    v.fly_above = 0.0;
    pick_body_anim(&v)
}

/// Map the active player attack intent onto the directional swing rows.
///
/// The engine's `AttackIntent` is finer-grained than the visible swing
/// shapes — multiple intents share one row because the sprite already
/// flips with the player's facing.
fn directional_attack_anim(attack: Option<&MeleeSwing>) -> CharacterAnim {
    use ambition_combat::AttackIntent;
    let Some(attack) = attack else {
        // Defensive fallback: slash_anim_timer is set but no attack
        // state — keep the old side-swing read until the timer drains.
        return CharacterAnim::AttackSide;
    };
    match attack.spec.intent {
        AttackIntent::Up => CharacterAnim::AttackUp,
        AttackIntent::Down => CharacterAnim::AttackDown,
        AttackIntent::AirUp => CharacterAnim::AirUp,
        AttackIntent::AirDown => CharacterAnim::AirDown,
        AttackIntent::AirForward => CharacterAnim::AirForward,
        AttackIntent::AirBack => CharacterAnim::AirBack,
        AttackIntent::Neutral
        | AttackIntent::Forward
        | AttackIntent::Back
        | AttackIntent::DashForward
        | AttackIntent::WallOut => CharacterAnim::AttackSide,
    }
}

/// The actor-only animation facts that DON'T live in the shared movement
/// clusters — the disposition reads ([`pick_actor_anim`] pulls everything else,
/// the rich movement/ability state, straight from the actor's real `Body*`
/// clusters via [`body_view_from_body`], exactly like the player). "Enemy"
/// and "NPC" were never different animation contracts, just dispositions: both
/// walk, attack, fly, take a hit, and die from the SAME cluster reads, so what an
/// actor shows is its real ECS state, not its label.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActorAnimState {
    /// Liveness (from `ActorStatus.alive`) → `Death`. The body's combat cluster
    /// drives the player's death; an actor's liveness lives on its status.
    pub alive: bool,
    /// Recent-hit flash (from `ActorStatus.hit_flash`) → `Hit`. The actor's
    /// damage path uses `hit_flash` where the player uses `BodyCombat.hitstun`.
    pub hit_flash: bool,
    /// Gravity-free FLIGHT archetype (sky parrot / shark): the locomotion tail
    /// reads `Fly` while moving and `Idle` while hovering, and the airborne
    /// (Jump/Fall) gate is suppressed. A non-aerial actor knocked off the ground
    /// is NOT aerial — it falls through to the Jump/Fall gate like the player.
    pub aerial: bool,
    /// Movement-driven presentation overlays, read from the actor's
    /// [`BodyAnimFacts`] — the SAME poses the player shows, now
    /// available to any body (fable review §A9). `landing` carries hard-vs-soft.
    /// A sheet without a given row falls back through `resolve_anim`, so these are
    /// always safe to request.
    pub wall_jump: bool,
    pub dash_startup: bool,
    pub landing: Option<bool>,
    pub shooting: bool,
    /// A ranged aim held by this body's controller.
    pub aiming: bool,
    /// Persistent curled ball (`BodyAnimFacts::rolling`) — the same read the
    /// player overlays, so a brain-driven body that curls up shows its ball.
    pub rolling: bool,
    /// Held in another body's hands (`BodyAnimFacts::held`). A CPU fighter is
    /// grabbed exactly as often as a human one, so this rides the actor road
    /// too — the alternative is a captive that reads as held only when a person
    /// is playing it.
    pub held: bool,
}

/// Pick any brain-driven actor's animation through the shared [`pick_body_anim`]
/// ladder, building the FULL [`BodyAnimView`] from the actor's real `Body*`
/// clusters — the same clusters and the same builder the player uses. So any
/// ability a brain (or an LLM) drives an actor's clusters into — dash, blink,
/// flight, shield, ladder climb, wall-grab, dodge-roll, crouch/slide — animates
/// with no per-archetype branch; the sheet's anim set ([`CharacterSheetSpec::
/// resolve_anim`]) decides how richly each pose reads.
///
/// The actor overlays only what isn't in those clusters: liveness / hit-flash
/// (from `ActorStatus`), its melee row (the swing's own intent, shared with the
/// player via [`directional_attack_anim`]), and the aerial locomotion metric +
/// metric (total speed), with the grounded gait taken from the published
/// `BodyMotionFacts::running` rather than a threshold.
pub fn pick_actor_anim(
    kinematics: &ae::BodyKinematics,
    ground: &ae::BodyGroundState,
    facts: &ae::BodyMotionFacts,
    flight: &ae::BodyFlightState,
    body_mode: &ae::BodyModeState,
    env_contact: &ae::BodyEnvironmentContact,
    abilities: &ae::BodyAbilities,
    shield: &ae::BodyShieldState,
    swing: Option<&MeleeSwing>,
    state: ActorAnimState,
    frame: ae::AccelerationFrame,
    motion: MotionSpeeds,
) -> CharacterAnim {
    let mut v = body_view_from_body(
        kinematics,
        ground,
        facts,
        flight,
        body_mode,
        env_contact,
        abilities,
        shield,
        frame,
        motion,
    );
    v.dead = !state.alive;
    v.hit = state.hit_flash;
    // Melee shares the player's directional mapping: the in-flight swing's own
    // intent picks the row, and `resolve_anim` walks it down to whatever swing
    // pose the actor's sheet actually owns (a slash-only sheet still reads its
    // slash; a sheet that drew `attack_up` reads the up-tilt distinctly). Gated to
    // the telegraph + hit window (startup/active), like the old actor read — the
    // recovery tail falls back to locomotion rather than holding the swing pose.
    v.melee_attack = swing
        .filter(|s| {
            matches!(
                s.phase(),
                Some(ambition_combat::AttackPhase::Startup | ambition_combat::AttackPhase::Active)
            )
        })
        .map(|s| directional_attack_anim(Some(s)));
    // Movement-driven overlays from the actor's BodyAnimFacts — the SAME reads
    // `pick_player_anim` applies, so an AI fighter shows wall-jump / dash-startup /
    // landing / shoot poses (whatever its sheet owns) instead of only the base
    // ladder (fable review §A9).
    v.wall_jump = state.wall_jump;
    v.dash_startup = state.dash_startup;
    v.landing = state.landing.filter(|_| !facts.initial_dashing);
    v.shooting = state.shooting;
    v.aiming = state.aiming;
    v.rolling = state.rolling;
    v.held = state.held;
    if state.aerial {
        // A flyer reads Fly/Idle from the locomotion tail; suppress the airborne
        // Jump/Fall gate (it floats — `on_ground` is false but it isn't falling).
        v.airborne = false;
        v.locomotion = Locomotion::Aerial;
        v.speed = (kinematics.vel / kinematics.material.scale()).length();
    }
    v.idle_below = ACTOR_IDLE_BELOW;
    v.fly_above = 12.0;
    pick_body_anim(&v)
}

#[cfg(test)]
mod state_clip_tests {
    use ambition_platformer2d_core::BodyMotionFacts;

    /// Fighter-specific guard and shield-break clips precede generic animation
    /// fallbacks. Shield-break beat is derived from the existing timer, and every
    /// beat chain ends in `dizzy` so sheets without fighter rows retain fallback art.
    #[test]
    fn a_shield_break_is_four_beats_that_all_fall_back_to_dizzy() {
        use super::GuardBreakBeat;
        let first = |phase: f32| {
            super::body_state_clip(
                &BodyMotionFacts::default(),
                super::FighterClipFacts {
                    guard_break: Some(GuardBreakBeat::from_phase(phase)),
                    ..Default::default()
                },
            )
            .map(|chain| chain[0].to_string())
        };

        assert_eq!(first(0.0), Some("shield_break_launch".to_string()));
        assert_eq!(first(0.2), Some("shield_break_fall".to_string()));
        assert_eq!(first(0.5), Some("shield_break_collapse".to_string()));
        assert_eq!(first(0.95), Some("shield_break_recover".to_string()));

        // NON-VACUITY: the four must be DISTINCT. A `from_phase` that
        // returned one beat for everything would satisfy "it returns something"
        // at every phase above, and this is a sequence or it is nothing.
        let beats: std::collections::BTreeSet<String> = [0.0, 0.2, 0.5, 0.95]
            .into_iter()
            .filter_map(first)
            .collect();
        assert_eq!(beats.len(), 4, "the four beats collapsed onto {beats:?}");

        // THE FLOOR. A sheet with no break art must still reach `dizzy`,
        // which is what every chain ends at.
        for phase in [0.0, 0.2, 0.5, 0.95] {
            let chain = super::body_state_clip(
                &BodyMotionFacts::default(),
                super::FighterClipFacts {
                    guard_break: Some(GuardBreakBeat::from_phase(phase)),
                    ..Default::default()
                },
            )
            .expect("a broken guard names a chain");
            assert!(
                chain.contains(&"dizzy"),
                "the {phase} beat cannot fall back to `dizzy`, so a sheet \
                 without break art loses the pose it already had: {chain:?}"
            );
        }

        // and no break, no rows: a body whose guard is intact is untouched.
        assert_eq!(
            super::body_state_clip(&BodyMotionFacts::default(), Default::default()),
            None,
        );
    }

    #[test]
    fn a_parry_and_a_struck_guard_are_not_the_same_pose_as_holding_one() {
        let fighter = |f: super::FighterClipFacts| {
            super::body_state_clip(&BodyMotionFacts::default(), f).map(|chain| chain[0].to_string())
        };

        assert_eq!(
            fighter(super::FighterClipFacts {
                parrying: true,
                ..Default::default()
            }),
            Some("parry".to_string()),
        );
        assert_eq!(
            fighter(super::FighterClipFacts {
                guard_stunned: true,
                ..Default::default()
            }),
            Some("shield_hit".to_string()),
        );

        // the poison, and it is the REAL case rather than a contrived one:
        // a perfect shield that catches a hit has a live parry window AND the
        // shieldstun that hit costs, on the same tick. The parry is what the
        // player did, so it has to win.
        assert_eq!(
            fighter(super::FighterClipFacts {
                parrying: true,
                guard_stunned: true,
                ..Default::default()
            }),
            Some("parry".to_string()),
            "a perfect shield drew the struck-guard pose, so the beat the player \
             earned is invisible exactly when they earn it"
        );

        // and a SHATTERED guard outranks both — it is the floor game.
        // the row is the BEAT now, not `dizzy`; what is asserted is still that
        // the break wins, which is why the fixture keeps both losers set.
        assert_eq!(
            fighter(super::FighterClipFacts {
                guard_break: Some(super::GuardBreakBeat::Collapse),
                parrying: true,
                guard_stunned: true,
                ..Default::default()
            }),
            Some("shield_break_collapse".to_string()),
        );

        assert_eq!(
            fighter(super::FighterClipFacts::default()),
            None,
            "an ordinary held guard was handed a clip, which takes `Block` away \
             from every sheet that has no fighter rows"
        );
    }

    /// the ORDER is the assertion that matters. A knocked-down body is
    /// still inside its hitstun, so `tumbling` and `knocked_down` are true
    /// together — answering the tumble first would draw the launched pose for
    /// the whole prone beat and the knockdown would never be seen. That is the
    /// same priority `pick_body_anim` already encodes, and the two must not
    /// drift.
    #[test]
    fn a_fighter_state_asks_for_its_own_row_in_priority_order() {
        let head = |facts: &BodyMotionFacts| {
            super::body_state_clip(facts, Default::default()).map(|chain| chain[0].to_string())
        };
        let fighter = |f: super::FighterClipFacts| {
            super::body_state_clip(&BodyMotionFacts::default(), f).map(|chain| chain[0].to_string())
        };

        assert_eq!(
            head(&BodyMotionFacts::default()),
            None,
            "a body doing none of \
             these draws its ordinary pose, and must not be handed a clip"
        );

        let tumbling = BodyMotionFacts {
            tumbling: true,
            ..Default::default()
        };
        assert_eq!(head(&tumbling), Some("tumble".to_string()));

        // the poison: both true at once is the REAL case, not a contrived one.
        let downed = BodyMotionFacts {
            tumbling: true,
            knocked_down: true,
            ..Default::default()
        };
        assert_eq!(
            head(&downed),
            Some("prone_face_up".to_string()),
            "a knocked-down body drew its LAUNCH pose for the whole prone beat"
        );

        assert_eq!(
            head(&BodyMotionFacts {
                air_dodging: true,
                ..Default::default()
            }),
            Some("air_dodge".to_string())
        );
        assert_eq!(
            head(&BodyMotionFacts {
                getup: Some(Default::default()),
                ..Default::default()
            }),
            Some("getup".to_string())
        );
        // `spot_dodging` is a REFINEMENT of `dodge_rolling`, so both are true
        // together and the pair is the assertion: the spot dodge must win, or a
        // body that stood its ground is drawn rolling.
        assert_eq!(
            head(&BodyMotionFacts {
                dodge_rolling: true,
                spot_dodging: true,
                ..Default::default()
            }),
            Some("spot_dodge".to_string())
        );

        // the two facts the movement kernel does NOT publish, and the pair of
        // them is the assertion: both drew `hit` before this seam existed, so a
        // captive and a fighter with a shattered guard were the same picture.
        assert_eq!(
            fighter(super::FighterClipFacts {
                held: true,
                ..Default::default()
            }),
            Some("grabbed".to_string())
        );
        assert_eq!(
            fighter(super::FighterClipFacts {
                guard_break: Some(super::GuardBreakBeat::Collapse),
                ..Default::default()
            }),
            Some("shield_break_collapse".to_string())
        );
        assert_eq!(
            fighter(super::FighterClipFacts {
                holding: true,
                ..Default::default()
            }),
            Some("grab_hold".to_string())
        );
        assert_eq!(
            head(&BodyMotionFacts {
                jump_squatting: true,
                ..Default::default()
            }),
            Some("jump_squat".to_string())
        );
        // and it LOSES to everything: a body knocked down during its own
        // squat is knocked down, not squatting.
        assert_eq!(
            head(&BodyMotionFacts {
                jump_squatting: true,
                knocked_down: true,
                ..Default::default()
            }),
            Some("prone_face_up".to_string())
        );
        // and the priority poison: a body knocked down while STILL held is
        // held — the captor's pose owns it, the way `pick_body_anim` orders it.
        assert_eq!(
            super::body_state_clip(
                &BodyMotionFacts {
                    knocked_down: true,
                    ..Default::default()
                },
                super::FighterClipFacts {
                    held: true,
                    ..Default::default()
                }
            )
            .map(|chain| chain[0].to_string()),
            Some("grabbed".to_string()),
            "a held body drew the floor game it is not in"
        );
    }

    /// THE FLOOR GAME'S PICTURES ARE THE KERNEL'S FACTS, and each new row
    /// keeps the row a sheet drew before it in its chain, so a sheet without
    /// the new pose draws exactly what it drew.
    #[test]
    fn a_reaction_is_drawn_from_the_fact_that_names_it() {
        use ambition_platformer2d_core::movement::knockdown::{GetupKind, LaunchDirection};
        let chain = |facts: BodyMotionFacts, fighter: super::FighterClipFacts| {
            super::body_state_clip(&facts, fighter).map(|chain| chain.to_vec())
        };
        let launched = |direction| BodyMotionFacts {
            tumbling: true,
            launched: Some(direction),
            ..Default::default()
        };
        assert_eq!(chain(launched(LaunchDirection::Up), Default::default()).unwrap()[0], "launch_up");
        assert_eq!(chain(launched(LaunchDirection::Side), Default::default()).unwrap()[0], "launch_horizontal");
        let down = chain(launched(LaunchDirection::Down), Default::default()).unwrap();
        assert_eq!(down[0], "launch_down");
        assert!(down.contains(&"tumble"), "a sheet without the launch rows drew its tumble");

        let prone = |face_down| BodyMotionFacts {
            knocked_down: true,
            prone_face_down: face_down,
            ..Default::default()
        };
        assert_eq!(chain(prone(false), Default::default()).unwrap()[0], "prone_face_up");
        let face_down = chain(prone(true), Default::default()).unwrap();
        assert_eq!(face_down[0], "prone_face_down");
        assert_eq!(face_down[1], "knockdown", "a sheet without the prone rows drew its knockdown");
        let at = |row| face_down.iter().position(|name| *name == row).unwrap();
        assert!(at("prone") < at("death_idle") && at("death") < at("land_hard"), "a floored body lies, before it stands in a landing");

        let getup = |kind| BodyMotionFacts {
            getup: Some(ambition_platformer2d_core::movement::knockdown::FloorRecovery { kind, ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(chain(getup(GetupKind::Tech), Default::default()).unwrap()[0], "tech");
        assert_eq!(chain(getup(GetupKind::Getup), Default::default()).unwrap()[0], "getup");
        assert_eq!(chain(getup(GetupKind::GetupRoll), Default::default()).unwrap()[0], "getup_roll");
        assert!(
            !chain(getup(GetupKind::WallTech), Default::default()).unwrap().contains(&"tech"),
            "a body that caught a wall drew the floor tech in the air"
        );

        let struck = |recoil| super::FighterClipFacts {
            recoil: Some(recoil),
            ..Default::default()
        };
        for (recoil, row) in [
            (super::Recoil::High, "hit_high"),
            (super::Recoil::Mid, "hit_mid"),
            (super::Recoil::Low, "hit_low"),
            (super::Recoil::Air, "hit_air"),
        ] {
            let rows = chain(BodyMotionFacts::default(), struck(recoil)).unwrap();
            assert_eq!(rows[0], row);
            assert!(rows.contains(&"hit"), "{row}: a sheet without it drew no recoil");
        }
        // A blocked hit that armed the flash is the guard that held it.
        assert_eq!(
            chain(
                BodyMotionFacts::default(),
                super::FighterClipFacts {
                    guard_stunned: true,
                    recoil: Some(super::Recoil::Mid),
                    ..Default::default()
                }
            )
            .unwrap()[0],
            "shield_hit"
        );
    }

    /// The body's top and bottom thirds are high and low, and the air is one
    /// recoil wherever the hit lands.
    #[test]
    fn a_recoil_is_where_the_hit_landed_on_the_body() {
        use super::Recoil;
        assert_eq!(Recoil::of(30.0, 120.0, false), Recoil::High);
        assert_eq!(Recoil::of(10.0, 120.0, false), Recoil::Mid);
        assert_eq!(Recoil::of(-30.0, 120.0, false), Recoil::Low);
        assert_eq!(Recoil::of(30.0, 120.0, true), Recoil::Air);
    }

    /// EVERY CHAIN ENDS SOMEWHERE A LEAN SHEET CAN REACH.
    ///
    /// expressiveness is opt-in: a character with only `idle`, `walk`, `slash`
    /// and `hit` must still draw something for every one of these states, or the
    /// new vocabulary becomes a requirement rather than an opportunity.
    #[test]
    fn every_state_chain_ends_at_idle() {
        for facts in [
            BodyMotionFacts {
                knocked_down: true,
                ..Default::default()
            },
            BodyMotionFacts {
                getup: Some(Default::default()),
                ..Default::default()
            },
            BodyMotionFacts {
                tumbling: true,
                ..Default::default()
            },
            BodyMotionFacts {
                air_dodging: true,
                ..Default::default()
            },
            BodyMotionFacts {
                dodge_rolling: true,
                spot_dodging: true,
                ..Default::default()
            },
            BodyMotionFacts {
                jump_squatting: true,
                ..Default::default()
            },
        ] {
            let chain = super::body_state_clip(&facts, Default::default())
                .expect("this state asks for a row");
            assert_eq!(
                chain.last(),
                Some(&"idle"),
                "chain {chain:?} can fall through to nothing on a lean sheet"
            );
        }
        for f in [
            super::FighterClipFacts {
                held: true,
                ..Default::default()
            },
            super::FighterClipFacts {
                guard_break: Some(super::GuardBreakBeat::Collapse),
                ..Default::default()
            },
            super::FighterClipFacts {
                holding: true,
                ..Default::default()
            },
        ] {
            let chain = super::body_state_clip(&BodyMotionFacts::default(), f)
                .expect("this state asks for a row");
            assert_eq!(
                chain.last(),
                Some(&"idle"),
                "chain {chain:?} can fall through to nothing on a lean sheet"
            );
        }
    }
}

#[cfg(test)]
mod tests;
