//! Animation enum + per-actor animation pickers.
//!
//! `CharacterAnim` is the union of all animation rows a character sheet can
//! define. The boss has its own row set (`ambition_sprite_sheet::boss::BossAnim`).
//! A sheet need not define every row: `CharacterSheetSpec::resolve_anim` falls
//! back for rows the sheet does not have.

/// Animation ids that a character sheet may define.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterAnim {
    Idle = 0,
    Walk = 1,
    Run = 2,
    Jump = 3,
    Fall = 4,
    Slash = 5,
    Hit = 6,
    Death = 7,
    BlinkOut = 8,
    BlinkIn = 9,
    Dash = 10,
    /// Free-flight pose (jets or hover). Generator row `hover`.
    Fly = 11,
    /// Idle gesture for hostile NPCs (generator row `taunt`). No picker selects
    /// it yet. The variant keeps atlas indexing aligned with the PNG.
    Taunt = 12,
    /// Hang on a ledge. Selected by `pick_player_anim` while
    /// `Player::ledge_grab` is `Some` and not climbing.
    LedgeGrab = 13,
    /// Slow climb loop against an overhead grip. `pick_player_anim` does not
    /// select it; mantle pop-ups use `LedgeGetup`.
    LedgeClimb = 14,
    /// Mantle pop-up from grip to standing. Selected by `pick_player_anim`
    /// when `Player::ledge_grab.climbing == true`.
    LedgeGetup = 15,
    /// Wall cling with no slide or climb. Different from `wall_slide`, the
    /// downward-scrape state.
    WallGrab = 16,
    /// Held-jump glide pose. Selected by `player.gliding`. Different from
    /// `Fly` (jets) and `Fall`.
    FloatGlide = 17,
    /// Heavy landing. Selected by `pick_player_anim` while
    /// `BodyAnimFacts::land_anim_timer` is positive and `land_anim_hard` is set.
    LandHard = 18,
    /// Recovery after a landing. Plays while `land_anim_timer` is positive and
    /// `land_anim_hard` is false, or in the tail of a hard landing.
    LandRecovery = 19,
    /// Brief animation-only dash pre-roll.
    DashStartup = 20,
    /// Grounded side swing. Used for the `Forward`, `Neutral`, `Back`,
    /// `DashForward`, and `WallOut` attack intents. The sprite flips with facing.
    AttackSide = 21,
    /// Grounded up-tilt — overhead arc.
    AttackUp = 22,
    /// Grounded down-tilt — sweep down to the floor.
    AttackDown = 23,
    /// Aerial neutral spin-slash. No `AttackIntent::AirNeutral` exists yet, so
    /// no picker selects this row.
    AirNeutral = 24,
    /// Aerial forward swing.
    AirForward = 25,
    /// Aerial backward swing (no engine intent yet — placeholder row).
    AirBack = 26,
    /// Aerial down-thrust (spike).
    AirDown = 27,
    /// Aerial up-thrust.
    AirUp = 28,
    /// Ledge roll with invulnerability frames. Selected by `pick_player_anim`
    /// when `ledge_grab.climbing && getup_kind == Roll`.
    LedgeRoll = 29,
    /// Ledge getup attack. Selected by `pick_player_anim` when
    /// `ledge_grab.climbing && getup_kind == Attack`. The slash op fires at the
    /// start of the transition, so the sprite should peak the swing mid-clip.
    LedgeGetupAttack = 30,
    /// Crouch pose. Selected while `body_mode.body_mode == BodyMode::Crouching`
    /// and the body is not walking. Generator row `crouch`.
    Crouch = 31,
    /// Hands-and-knees crawl. Selected while
    /// `body_mode.body_mode == BodyMode::Crawling`. Falls back to `crouch_walk`.
    Crawl = 32,
    /// Ground slide. Selected while `body_mode.body_mode == BodyMode::Sliding`.
    /// Generator row `slide`.
    Slide = 33,
    /// Ladder or vine climb. Selected while
    /// `body_mode.body_mode == BodyMode::Climbing`. Generator row `climb`.
    LadderClimb = 34,
    /// Swim stroke. Selected while `env_contact.water.is_some()` and the `swim`
    /// ability is on. Generator row `swim`.
    Swim = 35,
    /// Projectile release pose. Generator row `shoot`. Not selected yet; needs
    /// a `shoot_anim_timer` on `BodyAnimFacts`.
    Shoot = 36,
    /// Projectile charge or aim pose. Generator row `aim`. Not selected yet;
    /// needs the charge state as a presentation flag.
    Aim = 37,
    /// Melee wind-up pose. Generator row `charge`. No engine intent maps to it.
    Charge = 38,
    /// Shield-up pose. Generator row `block`. Needs the shield-held state on
    /// `BodyAnimFacts` (the input is `ControlFrame.shield_held` +
    /// `AbilitySet::shield`).
    Block = 39,
    /// Ground dodge roll with invulnerability frames. Generator row `roll`.
    /// Needs the dodge-roll timer on `BodyAnimFacts`. `LedgeRoll` is the ledge
    /// variant.
    DodgeRoll = 40,
    /// Wall-jump push-off. Generator row `wall_jump`. Not selected yet; needs a
    /// `wall_jump_anim_timer` set by the wall-jump op.
    WallJump = 41,
    /// Interaction gesture. Generator row `interact`. Not selected yet; needs
    /// an `interact_anim_timer` set when the interact buffer fires.
    Interact = 42,
    /// Heavy melee (generator row `punch`). The quick `jab` aliases to `Slash`.
    /// Not selected yet: `BodyMelee`/`AttackSpec` have no heavy tag, so the
    /// picker uses the directional swing.
    Punch = 43,
    /// Charge-and-release special (generator row `special`). Used by the glider
    /// zoning verb. Not selected yet: no actor cluster has a "special active"
    /// flag. The `special` field on [`BodyAnimView`] is already in the ladder.
    Special = 44,
    /// Looping ball locomotion (spin dash, morph ball). Generator row `ball`.
    /// It loops; [`Self::DodgeRoll`] is one-shot. Selected while
    /// `BodyAnimFacts::rolling` is set.
    Roll = 45,
    /// Braking against travel. Generator row `skid`. Selected while
    /// `BodyMotionFacts::skidding` is set.
    Skid = 46,
    /// Shelled enemy pulls into its shell (generator row `retreat`). One-shot
    /// into [`Self::ShellIdle`]. A content state machine forces it with an
    /// animation override; the shared picker does not.
    Retreat = 47,
    /// At rest inside the shell (generator row `boxed_idle`). The kickable pose.
    ShellIdle = 48,
    /// Wary look out of the shell (generator row `peek`). One-shot into
    /// [`Self::Emerge`].
    Peek = 49,
    /// Climb out of the shell (generator row `emerge`). One-shot.
    Emerge = 50,
    /// An aggravated hiss/telegraph (generator row `hiss`).
    Hiss = 51,
    // --- Form transitions -------------------------------------------------
    //
    // Clips for a body that changes form (power tier, stage). All are one-shot
    // and hold the arrived form. Each clip is on the sheet of the arrived form,
    // so the body plays it after the identity swap and nothing defers the swap.
    // `transform_beat` holds the pose while it runs.
    //
    // These are not aliases of [`Self::Hit`]. The beat picks the transition and
    // the locomotion picker reads hitstun; an alias made the hit read replay
    // the form-change flicker.
    /// Arrive at a larger form (generator row `grow`).
    Grow = 52,
    /// Arrive at a smaller form, one tier down (generator row `shrink`).
    /// Falls back to [`Self::Hit`].
    Shrink = 53,
    /// Arrive two tiers down at once (generator row `big_shrink`).
    BigShrink = 54,
    /// Arrive at a different form of the same size (generator row
    /// `transform`), usually a palette flash.
    Transform = 55,
    /// Crouch-walk (generator row `crouch_walk`).
    ///
    /// Not an alias of [`Self::Crawl`]: crawling is a different body mode with
    /// a different box. `Crawl` falls back to this row.
    CrouchWalk = 56,
    /// Crouching and airborne (generator row `crouch_jump`).
    CrouchJump = 57,
    Bark = 58,
    SitDown = 59,
    SitIdle = 60,
    StandUp = 61,
    /// Climb up or down a wall the body clings to (the `wall_climb` ability).
    /// Generator row `wall_climb`; falls back to [`Self::WallGrab`]. The body
    /// plays it at the distance it climbs.
    WallClimb = 62,
    /// Slide down a wall the body clings to, faster than a hold. Generator row
    /// `wall_slide`; falls back to [`Self::WallGrab`].
    WallSlide = 63,
    /// Come onto a wall: the first moments of a cling or a slide, slaved to
    /// the time on the wall. Generator row `wall_land`; falls back to
    /// [`Self::WallGrab`].
    WallLand = 64,
    /// A run at the body's top speed: the legs go round faster than a run
    /// can show (generator row `sprint`). Falls back to [`Self::Run`].
    Sprint = 65,
    /// Standing on the brink of a ledge with the body's centre near its end
    /// (`BodyMotionFacts::teetering`): arms out, wobbling (generator row
    /// `teeter`). Falls back to [`Self::Idle`].
    Teeter = 66,
}

/// Which way a follow-through carries the hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingToward {
    /// Down and forward: the arms keep falling after the body has landed, so
    /// an arm held out drops and an arm hanging down swings forward (a pure
    /// "down" turns two hanging arms apart, one each way).
    DownAndForward,
    /// The way the body faces: it stopped (a brake) or was knocked back (a
    /// blow) and its arms keep going.
    Forward,
}

/// What a pose sets swinging when the body comes into it (POSE-CONTINUITY
/// item 3): the arms turn `arms_deg` at most toward `toward`, and the head
/// nods `head_deg` (forward positive, back negative), over a short arc that
/// starts and ends at the pose itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowThrough {
    pub toward: SwingToward,
    pub arms_deg: f32,
    pub head_deg: f32,
}

impl CharacterAnim {
    /// The follow-through this pose sets off when the body comes into it, or
    /// `None`. A landing swings the arms down and forward and nods the head; a brake
    /// swings them forward; a blow knocks the body back, so its arms swing
    /// forward and its head snaps back. The swing starts at nothing, so the
    /// pose's first frame (the impact) is drawn as authored.
    pub const fn follow_through(self) -> Option<FollowThrough> {
        let (toward, arms_deg, head_deg) = match self {
            Self::LandHard => (SwingToward::DownAndForward, 14.0, 6.0),
            Self::LandRecovery => (SwingToward::DownAndForward, 9.0, 4.0),
            Self::Skid => (SwingToward::Forward, 9.0, 5.0),
            Self::Hit => (SwingToward::Forward, 12.0, -8.0),
            _ => return None,
        };
        Some(FollowThrough { toward, arms_deg, head_deg })
    }

    /// The limb ends (body-rig attachments) this pose plants on the world:
    /// while a change into it blends, they are held where the pose draws them
    /// and the limb is solved to them (POSE-CONTINUITY's planted contacts).
    /// A ledge catch's hands are on the ledge from its first frame; they do
    /// not slide there from where the fall held them.
    pub const fn planted_contacts(self) -> &'static [&'static str] {
        match self {
            Self::LedgeGrab => &["hand_near", "hand_far"],
            _ => &[],
        }
    }

    /// May a change INTO this pose be drawn as a short blend from the pose
    /// before it (POSE-CONTINUITY)? Yes for the body's carriage between
    /// actions: standing, moving, airborne, on a wall or a ledge, reeling.
    /// No for a strike, a landing impact, a blink, a death or a dodge: those
    /// read by being sharp, and a blend would smooth away the contact.
    pub const fn blends_in(self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::Walk
                | Self::Run
                | Self::Jump
                | Self::Fall
                | Self::Fly
                | Self::FloatGlide
                | Self::LedgeGrab
                | Self::LedgeClimb
                | Self::LedgeGetup
                | Self::WallGrab
                | Self::Crouch
                | Self::Crawl
                | Self::LadderClimb
                | Self::Swim
                | Self::Hit
        )
    }

    /// Map a generator row name (`rows[*].animation` in `*_spritesheet.ron`)
    /// to its variant. Returns `None` for unknown names; the sheet spec drops
    /// that row.
    ///
    /// Aliases:
    /// - `hurt` -> `Hit`.
    /// - `hover` -> `Fly`.
    /// - `opening` -> `Idle`, `stable` / `spin` -> `Walk`, `closing` -> `Run`.
    ///   Gate portal and ring sheets use these slots for their phase rows; see
    ///   `GATE_PORTAL_SHEET` / `GATE_RING_SHEET` in `sheets.rs`.
    pub fn from_name(name: &str) -> Option<Self> {
        // Exact matches against the generator strings.
        Some(match name {
            // `rest` (boss sheets) and `front_idle` / `side_idle` (facing-split
            // sheet) alias to Idle so the catalog can load every character.
            "idle" | "opening" | "rest" | "front_idle" | "side_idle" => Self::Idle,
            "walk" | "stable" | "spin" | "side_walk" => Self::Walk,
            "run" | "closing" => Self::Run,
            "sprint" => Self::Sprint,
            "teeter" => Self::Teeter,
            "jump" => Self::Jump,
            "fall" => Self::Fall,
            // `jab` is the quick poke; it shares the generic `Slash` read.
            // `punch` is the committal heavy with its own row.
            "slash" | "jab" => Self::Slash,
            "punch" => Self::Punch,
            // Full charge-and-release beat; `Charge` is only the wind-up.
            "special" => Self::Special,
            "hit" | "hurt" => Self::Hit,
            "grow" => Self::Grow,
            "shrink" => Self::Shrink,
            "big_shrink" => Self::BigShrink,
            "transform" => Self::Transform,
            "death" => Self::Death,
            "bark" => Self::Bark,
            "sit_down" => Self::SitDown,
            "sit_idle" => Self::SitIdle,
            "stand_up" => Self::StandUp,
            "blink_out" => Self::BlinkOut,
            "blink_in" => Self::BlinkIn,
            "dash" => Self::Dash,
            "fly" | "hover" => Self::Fly,
            "taunt" => Self::Taunt,
            "ledge_grab" => Self::LedgeGrab,
            "ledge_climb" => Self::LedgeClimb,
            "ledge_getup" => Self::LedgeGetup,
            "wall_grab" => Self::WallGrab,
            "wall_climb" => Self::WallClimb,
            "wall_slide" => Self::WallSlide,
            "wall_land" => Self::WallLand,
            "float_glide" => Self::FloatGlide,
            "land_hard" => Self::LandHard,
            "land_recovery" => Self::LandRecovery,
            "dash_startup" => Self::DashStartup,
            "attack_side" => Self::AttackSide,
            "attack_up" => Self::AttackUp,
            "attack_down" => Self::AttackDown,
            "air_neutral" => Self::AirNeutral,
            "air_forward" => Self::AirForward,
            "air_back" => Self::AirBack,
            "air_down" => Self::AirDown,
            "air_up" => Self::AirUp,
            "ledge_roll" => Self::LedgeRoll,
            "ledge_getup_attack" | "ledge_attack" => Self::LedgeGetupAttack,
            "crouch" => Self::Crouch,
            "crouch_walk" => Self::CrouchWalk,
            "crouch_jump" => Self::CrouchJump,
            "crawl" => Self::Crawl,
            "slide" => Self::Slide,
            "climb" | "ladder_climb" => Self::LadderClimb,
            "swim" => Self::Swim,
            "shoot" => Self::Shoot,
            "aim" => Self::Aim,
            "charge" => Self::Charge,
            "block" | "shield" | "shield_hold" => Self::Block,
            "roll" | "dodge_roll" | "roll_forward" => Self::DodgeRoll,
            // `ball` is the looping curl; `roll` stays the one-shot dodge.
            "ball" => Self::Roll,
            "skid" => Self::Skid,
            // Shell cycle. A content state machine drives it with an override.
            "retreat" => Self::Retreat,
            "boxed_idle" => Self::ShellIdle,
            "peek" => Self::Peek,
            "emerge" => Self::Emerge,
            "hiss" => Self::Hiss,
            "wall_jump" => Self::WallJump,
            "interact" => Self::Interact,
            _ => return None,
        })
    }

    /// The generator's name for this pose: [`Self::from_name`] gives the pose
    /// back. A road that draws by row names (a pin) asks for a pose by it.
    pub const fn row_name(self) -> &'static str {
        use CharacterAnim::*;
        match self {
            Idle => "idle",
            Walk => "walk",
            Run => "run",
            Sprint => "sprint",
            Teeter => "teeter",
            Jump => "jump",
            Fall => "fall",
            Slash => "slash",
            Punch => "punch",
            Special => "special",
            Hit => "hit",
            Grow => "grow",
            Shrink => "shrink",
            BigShrink => "big_shrink",
            Transform => "transform",
            Death => "death",
            Bark => "bark",
            SitDown => "sit_down",
            SitIdle => "sit_idle",
            StandUp => "stand_up",
            BlinkOut => "blink_out",
            BlinkIn => "blink_in",
            Dash => "dash",
            Fly => "fly",
            Taunt => "taunt",
            LedgeGrab => "ledge_grab",
            LedgeClimb => "ledge_climb",
            LedgeGetup => "ledge_getup",
            WallGrab => "wall_grab",
            WallClimb => "wall_climb",
            WallSlide => "wall_slide",
            WallLand => "wall_land",
            FloatGlide => "float_glide",
            LandHard => "land_hard",
            LandRecovery => "land_recovery",
            DashStartup => "dash_startup",
            AttackSide => "attack_side",
            AttackUp => "attack_up",
            AttackDown => "attack_down",
            AirNeutral => "air_neutral",
            AirForward => "air_forward",
            AirBack => "air_back",
            AirDown => "air_down",
            AirUp => "air_up",
            LedgeRoll => "ledge_roll",
            LedgeGetupAttack => "ledge_getup_attack",
            Crouch => "crouch",
            CrouchWalk => "crouch_walk",
            CrouchJump => "crouch_jump",
            Crawl => "crawl",
            Slide => "slide",
            LadderClimb => "ladder_climb",
            Swim => "swim",
            Shoot => "shoot",
            Aim => "aim",
            Charge => "charge",
            Block => "block",
            DodgeRoll => "roll",
            Roll => "ball",
            Skid => "skid",
            Retreat => "retreat",
            ShellIdle => "boxed_idle",
            Peek => "peek",
            Emerge => "emerge",
            Hiss => "hiss",
            WallJump => "wall_jump",
            Interact => "interact",
        }
    }

    /// The next less specific pose, or `None` at `Idle`.
    ///
    /// This is a taxonomy, not a list of which poses an actor has. The actor's
    /// set is the rows in its manifest RON ([`CharacterSheetSpec::maps`]).
    /// [`CharacterSheetSpec::resolve_anim`] walks this chain to the most
    /// specific pose the sheet has. A sheet with only `slash` shows `slash` for
    /// an up-tilt; add an `attack_up` row and up-tilts use it with no code
    /// change.
    pub fn base_pose(self) -> Option<Self> {
        use CharacterAnim::*;
        Some(match self {
            Idle => return None,
            // Ground locomotion.
            Walk => Idle,
            Run => Walk,
            Sprint => Run,
            Teeter => Idle,
            Crouch => Idle,
            CrouchWalk => Crouch,
            // Through `crouch_walk`: sheets that author only one author this one.
            Crawl => CrouchWalk,
            Slide => Run,
            // Air.
            Jump => Fall,
            Fall => Idle,
            FloatGlide => Fall,
            Fly => Idle,
            WallJump => Jump,
            WallGrab => Idle,
            WallClimb => WallGrab,
            WallSlide => WallGrab,
            WallLand => WallGrab,
            // Dash.
            DashStartup => Dash,
            Dash => Run,
            // Directional and aerial swings refine the side swing, then slash.
            AttackUp => AttackSide,
            AttackDown => AttackSide,
            AttackSide => Slash,
            AirNeutral => Slash,
            AirForward => AttackSide,
            AirBack => AttackSide,
            AirUp => AttackUp,
            AirDown => AttackDown,
            Punch => Slash,
            Special => Slash,
            Slash => Idle,
            LedgeGetupAttack => LedgeGetup,
            // Ranged / charge.
            Shoot => Idle,
            Charge => Aim,
            // A body without a separate aim row can use its braced shoot pose.
            Aim => Shoot,
            // Defensive / utility.
            Block => Idle,
            // Without a ball row, the held last tumble frame is better than a run.
            Roll => DodgeRoll,
            Skid => Run,
            DodgeRoll => Idle,
            Interact => Idle,
            Swim => Idle,
            LadderClimb => Idle,
            // Ledge.
            LedgeClimb => LedgeGrab,
            LedgeGetup => LedgeGrab,
            LedgeRoll => DodgeRoll,
            LedgeGrab => Idle,
            // Blink.
            BlinkIn => Idle,
            BlinkOut => Idle,
            // Reactions.
            Death => Hit,
            Hit => Idle,
            // Form transitions: same-size goes to grow, grow to stand. A power
            // loss goes to the hurt reaction.
            Transform => Grow,
            CrouchJump => Jump,
            Grow => Idle,
            BigShrink => Shrink,
            Shrink => Hit,
            LandHard => LandRecovery,
            LandRecovery => Idle,
            // Idle-variant gesture.
            Taunt => Idle,
            // Shell cycle falls to the boxed pose, then Idle.
            ShellIdle => Idle,
            Retreat => ShellIdle,
            Peek => ShellIdle,
            Emerge => ShellIdle,
            Hiss => Idle,
            Bark | SitDown | SitIdle | StandUp => Idle,
        })
    }
}

pub fn non_looping(anim: CharacterAnim) -> bool {
    matches!(
        anim,
        CharacterAnim::BlinkOut
            | CharacterAnim::BlinkIn
            | CharacterAnim::Slash
            | CharacterAnim::Hit
            | CharacterAnim::Death
            | CharacterAnim::LedgeClimb
            | CharacterAnim::LedgeGetup
            | CharacterAnim::LedgeRoll
            | CharacterAnim::LedgeGetupAttack
            | CharacterAnim::LandHard
            | CharacterAnim::LandRecovery
            | CharacterAnim::DashStartup
            | CharacterAnim::AttackSide
            | CharacterAnim::AttackUp
            | CharacterAnim::AttackDown
            | CharacterAnim::AirNeutral
            | CharacterAnim::AirForward
            | CharacterAnim::AirBack
            | CharacterAnim::AirDown
            | CharacterAnim::AirUp
            // One-shot action poses hold the last frame.
            | CharacterAnim::Shoot
            | CharacterAnim::DodgeRoll
            | CharacterAnim::WallJump
            | CharacterAnim::WallLand
            | CharacterAnim::Interact
            | CharacterAnim::Punch
            | CharacterAnim::Special
            // Shell transitions are one-shot; only `ShellIdle` and `Hiss` loop.
            | CharacterAnim::Retreat
            | CharacterAnim::Peek
            | CharacterAnim::Emerge
            // Form transitions hold the arrived form; a loop would flicker.
            | CharacterAnim::Grow
            | CharacterAnim::Shrink
            | CharacterAnim::BigShrink
            | CharacterAnim::Transform
            | CharacterAnim::Bark
            | CharacterAnim::SitDown
            | CharacterAnim::StandUp
    )
}

/// Get the default loop mode for a row without a rig clip.
/// A mirror row uses the mode of its main row.
pub fn row_loops(name: &str) -> bool {
    let name = name.split_once('~').map_or(name, |(source, _)| source);
    CharacterAnim::from_name(name).is_some_and(|anim| !non_looping(anim))
}

/// Content-driven animation pin for a body.
///
/// The locomotion picker knows nothing about content states. A content state
/// machine that needs a pose the picker cannot infer (for example a shell
/// withdraw) inserts this component. The anim-index rebuild uses it over the
/// picked pose. Remove it to return to normal picking.
///
/// The content system derives it from rollback state each tick, so it is not
/// snapshot state: a resim recomputes it before the anim index reads it.
///
/// It lives here, not in the actor crate, because it only wraps this crate's
/// vocabulary and all its readers sit above the actor crate.
///
/// Written only as the projection of [`PoseClaims`]: the winning claim's
/// row, or no override when nothing claims the body.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorAnimOverride(
    pub CharacterAnim,
    /// A row of the body's own sheet, drawn before that of the animation.
    pub Option<&'static str>,
);

/// One application's proposed pose: the row, and its priority. The highest
/// priority wins; equal priorities fall to the lower application key, never
/// to the order the claims arrived in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoseTerm {
    /// The pose that the rules read, and the row of a sheet without `clip`.
    pub anim: CharacterAnim,
    /// A row of the body's own sheet that no [`CharacterAnim`] names ([`clip_name`]).
    pub clip: Option<&'static str>,
    pub priority: i8,
}

impl PoseTerm {
    pub const fn of(anim: CharacterAnim, priority: i8) -> Self {
        Self { anim, clip: None, priority }
    }

    /// The pose of a row by its name. A name that is not of a [`CharacterAnim`]
    /// is a row of the body's own sheet: a sheet without it draws the body at ease.
    pub fn named(row: &str, priority: i8) -> Self {
        match CharacterAnim::from_name(row) {
            Some(anim) => Self::of(anim, priority),
            None => Self { anim: CharacterAnim::Idle, clip: Some(clip_name(row)), priority },
        }
    }
}

/// One `'static` copy of the name of a row, for the `Copy` values that name one.
/// It keeps one for each distinct name, so a reload adds nothing.
pub fn clip_name(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(kept) = names.get(name) {
        return kept;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(kept);
    kept
}

/// A scripted pose's priority.
pub const SCRIPT_POSE_PRIORITY: i8 = 0;

/// The poses applications propose for a body, one per application key.
/// A losing proposal is kept, so it shows when the winner lets go.
#[derive(bevy::prelude::Component, Clone, Debug, PartialEq)]
pub struct PoseClaims(pub ambition_platformer2d_core::applications::OwnedTerms<PoseTerm>);

impl PoseClaims {
    /// The proposal shown: highest priority, then lowest key.
    pub fn winner(&self) -> Option<PoseTerm> {
        let mut best: Option<PoseTerm> = None;
        for (_, term) in self.0.iter() {
            if best.is_none_or(|best| term.priority > best.priority) {
                best = Some(*term);
            }
        }
        best
    }

    /// Entity-free value projection.
    pub fn checksum(&self) -> u64 {
        self.0.checksum(|term, out| {
            ambition_platformer2d_core::snapshot::put_str(out, &format!("{:?}", term.anim));
            if let Some(clip) = term.clip {
                ambition_platformer2d_core::snapshot::put_str(out, clip);
            }
            ambition_platformer2d_core::snapshot::put_i32(out, i32::from(term.priority));
        })
    }
}

fn project_pose(entity: &mut bevy::prelude::EntityWorldMut) {
    let winner = entity.get::<PoseClaims>().and_then(PoseClaims::winner).map(|term| ActorAnimOverride(term.anim, term.clip));
    match winner {
        Some(shown) if entity.get::<ActorAnimOverride>() != Some(&shown) => {
            entity.insert(shown);
        }
        Some(_) => {}
        None => {
            entity.remove::<(ActorAnimOverride, PoseClaims)>();
        }
    }
}

/// **`key` proposes `term` for this body**, replacing its own earlier
/// proposal and leaving every other application's.
pub fn claim_pose(
    commands: &mut bevy::prelude::Commands,
    body: bevy::prelude::Entity,
    key: ambition_platformer2d_core::applications::ApplicationKey,
    term: PoseTerm,
) {
    commands.entity(body).queue_silenced(move |mut entity: bevy::prelude::EntityWorldMut| {
        match entity.get_mut::<PoseClaims>() {
            Some(mut claims) => {
                if !claims.0.claim(key, term) {
                    return;
                }
            }
            None => {
                let mut claims = ambition_platformer2d_core::applications::OwnedTerms::default();
                claims.claim(key, term);
                entity.insert(PoseClaims(claims));
            }
        }
        project_pose(&mut entity);
    });
}

/// **`key` withdraws its pose, and only its pose.**
pub fn release_pose(
    commands: &mut bevy::prelude::Commands,
    body: bevy::prelude::Entity,
    key: ambition_platformer2d_core::applications::ApplicationKey,
) {
    commands.entity(body).queue_silenced(move |mut entity: bevy::prelude::EntityWorldMut| {
        let released = entity.get_mut::<PoseClaims>().is_some_and(|mut claims| claims.0.release(&key));
        if released {
            project_pose(&mut entity);
        }
    });
}

/// The suffix of an authored row for a compact stance.
pub const CROUCH_VARIANT_SUFFIX: &str = "_crouch";

/// The authored row for a compact stance.
pub fn stance_row(row: &str, crouched: bool) -> String {
    if crouched { format!("{row}{CROUCH_VARIANT_SUFFIX}") } else { row.to_owned() }
}

/// The row of a body with an item in its hand, for the ordinary `row`: at ease
/// the item is held low and the free hand makes the gesture, and near a foe it
/// is held ready. `None`: the row is the same with an item. A sheet that does
/// not author the answer draws the ordinary row.
pub fn holding_row(row: &str) -> Option<&'static str> {
    match row {
        "idle" => Some("item_idle"),
        "walk" => Some("item_walk"),
        "run" => Some("item_run"),
        "sprint" => Some("item_sprint"),
        "wave" => Some("item_wave"),
        "fight_idle" => Some("item_hold"),
        "fight_walk" => Some("item_fight_walk"),
        _ if row == "talk" || row.starts_with("talk_") => {
            Some(if row.ends_with(CROUCH_VARIANT_SUFFIX) { "item_talk_crouch" } else { "item_talk" })
        }
        _ => None,
    }
}

/// Whether a body puts by the item in its hand while it draws `row`: it sits
/// on a chair or it sleeps, and its hands are free or at rest.
pub fn puts_item_by(row: &str) -> bool {
    row.starts_with("chair_") || row.starts_with("sleep") || row == "wake"
}

/// How many layers a body wears over its row at one time.
pub const LAYER_SLOTS: usize = 3;

/// A body drawn as a NAMED sheet row, pinned by content: the rows no picker can
/// name — a scholar's tumble, a gnu's buck, a fist driven into the floor.
///
/// Read by both presentation roads: an actor's pose index (as its clip, ahead
/// of its move's) and a boss's frame index (ahead of its fixed slot rows). The
/// first of `rows` the body's sheet HAS is drawn; a sheet with none of them
/// draws as though nothing were pinned, so a pin can never blank a body.
///
/// Same contract as [`ActorAnimOverride`]: content derives it from rollback
/// state every tick, so it is not snapshot state. `elapsed` is that content's
/// own clock, which is what makes the drawn frame a function of sim state.
#[derive(bevy::prelude::Component, Clone, Debug, Default, PartialEq)]
pub struct PinnedRow {
    /// Preference order; empty means nothing is pinned.
    pub rows: Vec<String>,
    /// Seconds into the pinned row.
    pub elapsed: f32,
    /// Loop the row (a daze), or hold its last frame (a buck, a fall).
    pub looping: bool,
    /// `elapsed` is the phase of the row's owner, `0.0` to `1.0`, and not
    /// seconds: the row is fit to the owner's length, as a move's row is
    /// fit to the move ([`Self::pin_phase`]). Every reader of the pin's
    /// time reads it through [`Self::frame_in`] or [`Self::seconds_in`].
    pub phase: bool,
    /// The system that wrote this pin, when it names itself ([`Self::pin_as`]).
    /// `None` for a pin written with [`Self::pin`]. A fallback writer asks
    /// this, and not the row, whether the pin is still its own: a conductor
    /// can pin the same row with its own clock.
    pub writer: Option<&'static str>,
    /// Rows drawn OVER the pinned one, each on a clock of its own
    /// ([`PinnedLayer`]), a later slot over an earlier; kept when the row is
    /// pinned again or cleared.
    pub layers: [Option<PinnedLayer>; LAYER_SLOTS],
    /// The pinned row is the body above its hips: its legs keep the pose the
    /// body is in under it (it walks, runs, jumps or falls), as a held aim's
    /// do. A body that fires its eye laser while it walks keeps walking.
    /// `false`: the row is the whole body ([`Self::pin_over_legs`] sets it).
    pub over_legs: bool,
    /// World displacement of the drawn pose.
    pub world_offset: bevy::math::Vec2,
}

/// A named row a part-drawn body wears over the row it is drawn in, with its
/// own clock: a ward of spirits that circles a head through every row the
/// head is drawn in, and does not start again when the row changes (Jon,
/// 2026-10-25, the Inugami's flame ring "jumping where one warded row hands
/// over to the next").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PinnedLayer {
    /// Preference order: the first the body's sheet has is drawn.
    pub rows: Vec<String>,
    /// Seconds into the layer's row.
    pub elapsed: f32,
    pub looping: bool,
}

impl PinnedRow {
    /// Draw the first of `rows` the sheet has over the body's row, in layer
    /// `slot`, `elapsed` seconds in; with no rows, draw none there. `false`
    /// when there is no such slot.
    pub fn pin_layer(&mut self, slot: usize, rows: &[&str], elapsed: f32, looping: bool) -> bool {
        let Some(layer) = self.layers.get_mut(slot) else { return false };
        *layer = (!rows.is_empty()).then(|| PinnedLayer { rows: rows.iter().map(|r| (*r).to_string()).collect(), elapsed, looping });
        true
    }

    /// Whether any layer is drawn.
    pub fn has_layer(&self) -> bool {
        self.layers.iter().any(Option::is_some)
    }

    pub fn pin(&mut self, rows: &[&str], elapsed: f32, looping: bool) {
        if !self.rows.iter().map(String::as_str).eq(rows.iter().copied()) {
            self.rows.clear();
            self.rows.extend(rows.iter().map(|r| (*r).to_string()));
        }
        self.elapsed = elapsed;
        self.looping = looping;
        self.phase = false;
        self.writer = None;
        self.over_legs = false;
        self.world_offset = bevy::math::Vec2::ZERO;
    }

    /// [`Self::pin`] on `phase` (`0.0` to `1.0`) of the owner of the rows: a
    /// move's row drawn whole over the move, whatever its authored length.
    pub fn pin_phase(&mut self, rows: &[&str], phase: f32) {
        self.pin(rows, phase, false);
        self.phase = true;
    }

    /// Seconds into a row `row_s` long that the pin draws.
    pub fn seconds_in(&self, row_s: f32) -> f32 {
        if self.phase { self.elapsed.clamp(0.0, 1.0) * row_s } else { self.elapsed }
    }

    /// The frame of a row of `count` frames, `frame_s` each, that the pin
    /// draws: looping or held on its last frame.
    pub fn frame_in(&self, count: usize, frame_s: f32) -> usize {
        let count = count.max(1);
        let step = if self.phase {
            phase_frame_position(self.elapsed, count)
        } else {
            self.elapsed.max(0.0) / frame_s.max(1e-3)
        };
        let step = if step.is_finite() { step as usize } else { 0 };
        if self.looping { step % count } else { step.min(count - 1) }
    }

    /// [`Self::pin`], the row drawn above the hips over the pose the body's
    /// legs are in ([`Self::over_legs`]).
    pub fn pin_over_legs(&mut self, rows: &[&str], elapsed: f32, looping: bool) {
        self.pin(rows, elapsed, looping);
        self.over_legs = true;
    }

    /// [`Self::pin`], by `writer`, which [`Self::written_by`] then answers.
    pub fn pin_as(&mut self, writer: &'static str, rows: &[&str], elapsed: f32, looping: bool) {
        self.pin(rows, elapsed, looping);
        self.writer = Some(writer);
    }

    /// A pin is held, and `writer` wrote it.
    pub fn written_by(&self, writer: &str) -> bool {
        self.is_pinned() && self.writer == Some(writer)
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.writer = None;
        self.over_legs = false;
        self.world_offset = bevy::math::Vec2::ZERO;
    }

    pub fn is_pinned(&self) -> bool {
        !self.rows.is_empty()
    }
}

/// Frame position for a normalized clip phase. The integer part gives the frame.
pub fn phase_frame_position(phase: f32, frame_count: usize) -> f32 {
    let position = phase.clamp(0.0, 1.0) * frame_count as f32;
    let next = position.ceil();
    // The phase division and frame multiplication can put a boundary just below its frame.
    if next - position <= position * f32::EPSILON {
        next
    } else {
        position
    }
}

#[cfg(test)]
mod pin_tests {
    use super::{phase_frame_position, CharacterAnim, PinnedRow};

    #[test]
    fn an_active_frame_starts_at_the_authored_boundary() {
        let mut pin = PinnedRow::default();
        for (elapsed, frame) in [(0.6399, 7), (0.64, 8), (0.6401, 8), (1.44, 17)] {
            pin.pin_phase(&["attack_side"], elapsed / 1.44);
            assert_eq!(pin.frame_in(18, 0.08), frame);
        }
        assert_eq!(phase_frame_position(0.64 / 1.44, 18), 8.0);
        assert_eq!(phase_frame_position(0.385 / 0.99, 18), 7.0);
    }

    /// A pin on its owner's phase draws the row whole, whatever the row's
    /// length: its first frame at the start, its last at the end.
    #[test]
    fn a_phase_pin_fits_the_row_to_its_owner() {
        let mut pin = PinnedRow::default();
        for (phase, frame) in [(0.0, 0), (0.55, 4), (0.99, 7), (1.0, 7)] {
            pin.pin_phase(&["jab"], phase);
            assert_eq!(pin.frame_in(8, 0.05), frame, "phase {phase}");
            assert_eq!(pin.frame_in(8, 0.5), frame, "phase {phase}, a row ten times as long");
        }
        pin.pin(&["jab"], 0.5, false);
        assert_eq!(pin.frame_in(8, 0.05), 7, "a pin in seconds is not a phase pin");
    }

    /// A pose's row name gives the pose back.
    #[test]
    fn a_pose_row_name_gives_the_pose() {
        use CharacterAnim::*;
        for pose in [Idle, Jump, Fall, Block, DodgeRoll, Roll, ShellIdle, LandHard] {
            assert_eq!(CharacterAnim::from_name(pose.row_name()), Some(pose));
        }
    }
}

#[cfg(test)]
mod shell_anim_tests {
    use super::{non_looping, CharacterAnim};

    /// The shell rows map to their own variants, so the sheet spec keeps them.
    #[test]
    fn the_shell_rows_map_to_their_own_variants() {
        assert_eq!(
            CharacterAnim::from_name("retreat"),
            Some(CharacterAnim::Retreat)
        );
        assert_eq!(
            CharacterAnim::from_name("boxed_idle"),
            Some(CharacterAnim::ShellIdle)
        );
        assert_eq!(CharacterAnim::from_name("peek"), Some(CharacterAnim::Peek));
        assert_eq!(
            CharacterAnim::from_name("emerge"),
            Some(CharacterAnim::Emerge)
        );
        assert_eq!(CharacterAnim::from_name("hiss"), Some(CharacterAnim::Hiss));
    }

    /// The withdraw/re-emerge transitions hold their final frame; only the at-rest
    /// shell (and the hiss telegraph) loop.
    #[test]
    fn the_shell_transitions_are_one_shot_but_the_boxed_pose_loops() {
        assert!(non_looping(CharacterAnim::Retreat));
        assert!(non_looping(CharacterAnim::Peek));
        assert!(non_looping(CharacterAnim::Emerge));
        assert!(!non_looping(CharacterAnim::ShellIdle));
        assert!(!non_looping(CharacterAnim::Hiss));
    }

    /// A missing shell row falls to the boxed pose, then Idle.
    #[test]
    fn missing_shell_rows_degrade_toward_idle() {
        assert_eq!(
            CharacterAnim::Retreat.base_pose(),
            Some(CharacterAnim::ShellIdle)
        );
        assert_eq!(
            CharacterAnim::ShellIdle.base_pose(),
            Some(CharacterAnim::Idle)
        );
    }
}
