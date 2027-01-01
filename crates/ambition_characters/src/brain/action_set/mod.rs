//! `ActionSet` — per-entity capability.
//!
//! A brain emits abstract intent into [`crate::actor::control::ActorControlFrame`]
//! (`melee_pressed = true`, `fire = Some(dir)`). The actor's
//! `ActionSet` translates that intent into a concrete effect
//! (`spawn a Swipe hitbox`, `launch a Rock projectile`). Two actors
//! can share the same brain template and look completely different
//! because their ActionSets resolve differently.
//!
//! The same data structure works for players, NPCs, enemies, and
//! bosses. A player possessing a goblin keeps the goblin's
//! ActionSet — pressing Attack still resolves to "leap" because that
//! is the goblin's `melee_attack` spec.
//!
//! Telegraphs aren't a separate concept; each attack spec owns its
//! full windup → active → recover animation timing.

use ambition_platformer2d_core as ae;
use bevy::ecs::component::Component;

/// Per-entity capability set. Resolves abstract brain intent
/// (control-frame fields) into concrete effect requests
/// ([`ActionRequest`]) that the EFFECTS-stage spawn systems consume.
///
/// Construct via [`ActionSet::peaceful`] for a "no attacks" baseline
/// and override only the slots that exist for this actor.
///
/// Requires [`ResolvedTechniqueEdges`](crate::action_scheme::ResolvedTechniqueEdges):
/// the control gate routes every body that has an action set, and a technique
/// can come from the rules as well as from the body, so each such body needs
/// somewhere to receive a technique's edge.
#[derive(Component, Clone, Debug, Default, PartialEq, serde::Serialize)]
#[require(crate::action_scheme::ResolvedTechniqueEdges, crate::action_scheme::DerivedActionScheme)]
pub struct ActionSet {
    /// What a press of `BodyVerb::Melee` resolves to. `None` means
    /// the actor has no melee at all (peaceful patroller, puppy slug,
    /// etc.); the brain may still set `melee_pressed = true` but the
    /// EFFECTS stage spawns nothing.
    pub melee: Option<MeleeActionSpec>,
    /// What `frame.fire = Some(dir)` resolves to. `None` = no ranged
    /// capability.
    pub ranged: Option<RangedActionSpec>,
    /// How locomotion looks. Walk is the conservative default; brain
    /// templates that emit `desired_vel` get their motion drawn via
    /// this style.
    pub move_style: MoveStyleSpec,
    /// CAPABILITY marker: `Some(Special(move_id))` means this body HAS a signature special —
    /// the brain reads `special.is_some()` to decide whether to press `special_pressed`.
    /// Sourced from the archetype's `signature_move` at spawn. `None` = no special.
    pub special: Option<SpecialActionSpec>,
}

/// A body's kit before equipment — what its IDENTITY alone grants.
///
/// Worn equipment may grant action verbs, and a grant has to be revocable: a row
/// that is consumed, downgraded, or unequipped must take its verb with it. That is
/// only possible against a known un-granted baseline, because "the live
/// `ActionSet` minus this row's grants" is not recoverable once two rows have
/// overlaid the same slot.
///
/// So the identity derivation writes what it produced HERE, and the live
/// [`ActionSet`] / `ActorMoveset` become a pure function of
/// `identity + worn equipment`, recomputed whenever either side changes. Any
/// equipment mutation — from a pickup, a menu, or a hit that spends armor and
/// splices in a downgrade — reconciles through that one derivation, for any body
/// and any controller.
#[derive(Component, Clone, Debug, Default)]
pub struct IdentityKit {
    /// The action set the body's identity derived, before any grant overlay.
    pub action_set: ActionSet,
    /// The moveset the body's identity derived, before any granted verb overlay.
    /// Held as the derivation base so a REVOKED verb's move disappears with it
    /// rather than lingering in an overlay-only rebuild.
    pub moveset: ambition_entity_catalog::MovesetContract,
}

impl IdentityKit {
    /// Publish what identity alone derived, from the pair it derived.
    ///
    /// Both construction paths built this struct literally — the spawn bundle and the persona
    /// derive — which is two places deciding what "the baseline" contains.
    ///
    /// One constructor, so the pair that defines a baseline is stated once.
    pub fn of(action_set: ActionSet, moveset: ambition_entity_catalog::MovesetContract) -> Self {
        Self {
            action_set,
            moveset,
        }
    }

}

impl ActionSet {
    /// "I don't attack" baseline. Used for peaceful NPCs, puppy
    /// slugs, and other passive actors.
    pub fn peaceful() -> Self {
        Self::default()
    }

    /// True iff this ActionSet has at least one offensive capability
    /// (melee or ranged). Daytime HUD / faction logic uses this to
    /// distinguish "passive observer" actors from "could attack
    /// if asked" actors without re-checking three Option<>s.
    #[allow(dead_code, reason = "diagnostic + daytime-consumer helper")]
    pub fn can_attack(&self) -> bool {
        self.melee.is_some() || self.ranged.is_some()
    }
}

/// What a plain `Attack` does to / with a held item — authored on the spec
/// instead of a hardcoded id-chain in `item_pickup::throw_held_item_system`
/// (Refactor 5). The narrow vocabulary the "Pick-up / throw held items" item
/// named; not a generic plugin system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum HeldUseBehavior {
    /// Derive from the verbs: an item WITH a melee/ranged verb keeps on use
    /// (swing/fire); a verb-LESS item throws on use (the legacy
    /// `is_pure_throwable` rule). The default, so existing RON item rows need
    /// no new field.
    #[default]
    Auto,
    /// Keep the item; its verb fires on `Attack` (explicit; `Auto` already
    /// covers a verb-bearing weapon).
    #[serde(rename = "Keep")]
    KeepOnUse,
    /// Using it (a plain `Attack`) THROWS it — the javelin's classic
    /// thrown-item feel.
    #[serde(rename = "Throw")]
    ThrowOnUse,
    /// A bespoke `*_system` consumes the plain `Attack` (blink / grapple /
    /// mark / summon / shockwave / volley); the item is KEPT and only thrown
    /// on the explicit `Shield + Attack`.
    #[serde(rename = "System")]
    UseSystem,
}

/// An item in a hand. Held items are gameplay capabilities, not just visuals:
/// they can grant melee and/or ranged actions to the actor's `ActionSet`. A
/// game states its items as data ([`crate::held_items`]).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct HeldItemSpec {
    /// Stable authored id used by visuals / projectile routing / future drops.
    pub id: String,
    /// Optional melee verb granted by the held item.
    #[serde(default)]
    pub melee: Option<MeleeActionSpec>,
    /// Optional ranged verb granted by the held item.
    #[serde(default)]
    pub ranged: Option<RangedActionSpec>,
    /// What a plain `Attack` does to/with this item (Refactor 5). `#[serde(default)]`
    /// keeps older RON rows loadable: missing → `Auto`.
    #[serde(default)]
    pub use_behavior: HeldUseBehavior,
    /// Verb → a move of the holder's own table, while the item is in the hand:
    /// how a held weapon has its own attacks, as a worn stance does
    /// (`EquipmentRow::rebinds`). A holder without the move keeps its own.
    #[serde(default)]
    pub rebinds: std::collections::BTreeMap<String, String>,
    /// The selector of the script that takes the use of the item, if it is not
    /// the id. Many items can have one script.
    #[serde(default)]
    pub script: Option<String>,
}

impl HeldItemSpec {
    /// What a script's `wielded_use` trigger names to get this item.
    pub fn script_selector(&self) -> &str {
        self.script.as_deref().unwrap_or(&self.id)
    }

    /// Whether a plain (non-shield) `Attack` throws this item, per its
    /// [`HeldUseBehavior`]. The single source the throw system reads instead of
    /// a hardcoded id-chain.
    pub fn throws_on_plain_attack(&self) -> bool {
        match self.use_behavior {
            HeldUseBehavior::Auto => self.melee.is_none() && self.ranged.is_none(),
            HeldUseBehavior::ThrowOnUse => true,
            HeldUseBehavior::KeepOnUse | HeldUseBehavior::UseSystem => false,
        }
    }
}

impl HeldItemSpec {
    /// Whether the item is only a thing to carry: a plain `Attack` neither uses it
    /// nor throws it, so the press is the body's own.
    pub fn is_only_carried(&self) -> bool {
        self.use_behavior == HeldUseBehavior::KeepOnUse && self.melee.is_none() && self.ranged.is_none() && self.rebinds.is_empty()
    }

    pub fn grants_ranged(&self) -> bool {
        self.ranged.is_some()
    }
}

/// The namespace a held-item id resolves in: the ids of the process's
/// [`HeldItemCatalog`](crate::held_items::HeldItemCatalog).
///
/// The room sweep does not resolve it. A ground item that names an unregistered
/// held item does not degrade: room construction refuses the room, and this
/// namespace lets that refusal name the ids that were available.
pub struct HeldItemId;

impl ambition_binding::Namespace for HeldItemId {
    const NAME: &'static str = "held item";
}

/// Concrete melee actions an actor can perform. Each variant carries
/// its own animation timing (windup → active → recover) — there
/// is no separate `TelegraphSpec`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[allow(
    dead_code,
    reason = "spec variants surface to per-actor EFFECTS consumers"
)]
#[derive(serde::Serialize)]
pub enum MeleeActionSpec {
    /// Generic short swing. Used by Striker / standard goblin melee.
    Swipe(SwipeSpec),
    /// Heavy lunging step + strike. Used by Brute / large mob melee.
    Lunge(LungeSpec),
    /// Pounce + slam. Used by FastFall and the puppy-slug aerial dive
    /// (when applicable). Today no actor uses this; reserved for
    /// future Wanderer-with-aggression archetypes.
    Slam(SlamSpec),
    /// Jaw-snap bite. Used by puppy slug aggressive variants and
    /// sharks if/when they get melee.
    Bite(BiteSpec),
    /// Light reactive punch — a quick jab thrown back when struck (for reactive
    /// strikers; a passive practice target does NOT use this).
    PunchWeak(PunchSpec),
    /// A swing of the thing in the hand (a pool noodle, a bat): the item is
    /// what hits, and it is what the swing shows. The move has no blade arc
    /// and its own sounds, and the item turns through the swing in the hand
    /// (`moveset_prefabs::ITEM_SWING_CLIP`).
    Batter(BatterSpec),
    /// A riff on the instrument in the hand (`moveset_prefabs::riff`): the
    /// notes hit whoever stands before its player, and a press on a note
    /// hits a little harder.
    Riff(RiffSpec),
    /// A fuse, then the body ends itself (`ambition_entity_catalog::detonate`):
    /// it plants and swells for the fuse, and its own death traits make the
    /// blast. The move carries no hit volume; the blast is the death's.
    Detonate(DetonateSpec),
}

/// How a shot FLIES once it leaves the barrel — the authored physics of a
/// projectile, independent of who fired it.
///
/// This is the authoring seam for the rest: content states the arc, the bounce policy, and the
/// lifetime it wants, and the shared projectile body steps exactly that. Nothing here names an
/// ability or a firer.
///
/// A file states only the fields that differ from [`Self::STRAIGHT`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectileFlight {
    #[serde(default)]
    pub properties: ambition_hit_spec::HitProperties,
    #[serde(default)]
    pub guard: ambition_hit_spec::HitGuard,
    /// Downward acceleration along gravity, px/s². `0` flies straight.
    pub gravity: f32,
    /// How many times the shot may bounce off a valid support face before it
    /// expires. `0` with [`Self::bounce_on_world_contact`] false is a shot that
    /// dies on first contact.
    pub bounces: u8,
    /// Whether world contact bounces the shot (vs. expiring it).
    pub bounce_on_world_contact: bool,
    /// Seconds before the shot expires on its own.
    pub max_lifetime: f32,
    /// Half-extent of the shot's body.
    pub half_extent: ae::Vec2,
    /// Seconds until this shot has stopped and starts coming BACK, or `None`
    /// for a shot that flies on — which is every shot in the game but one.
    ///
    /// ⭐ THE BOOMERANG, AS ONE NUMBER. Jon, 2026-08-27: *"I think the
    /// projectile polygon should be able to use her ponytail as a boomarang for
    /// her side-b."* It is resolved into a constant acceleration back along the
    /// launch axis at spawn, so a thrown tail slows, stops, and comes home the
    /// way it went out — and needs no reference to the thrower, which is what
    /// keeps a returning shot inside the projectile stepper's pure signature.
    ///
    /// ⛔ THE TIME TO THE TURNAROUND, NOT THE TIME HOME. The return leg costs
    /// the same as the outbound one, so a shot authored at `0.4` passes back
    /// through the launch point at `0.8` and wants a lifetime a little past
    /// that. [`Self::boomerang`] does that arithmetic.
    pub boomerang_return_s: Option<f32>,
    /// Half-extent of the burst this shot deals where it lands, or `0.0` for a
    /// shot that hits only what it touched. The fireball's splash. Authored
    /// here so a fireball is a bolt with a splash on the ONE projectile road,
    /// not a second projectile simulation keyed on its item id.
    #[serde(default)]
    pub splash_half_extent: f32,
}

impl Default for ProjectileFlight {
    fn default() -> Self {
        Self::STRAIGHT
    }
}

impl ProjectileFlight {
    /// A straight, non-bouncing shot — the historical default every ranged pool
    /// hardcoded before flight was authorable.
    pub const STRAIGHT: Self = Self {
        properties: ambition_hit_spec::HitProperties::ORDINARY,
        guard: ambition_hit_spec::HitGuard::Blockable { extra_shield_damage: 0 },
        gravity: 0.0,
        bounces: 0,
        bounce_on_world_contact: false,
        max_lifetime: 2.4,
        half_extent: ae::Vec2::new(10.0, 8.0),
        boomerang_return_s: None,
        splash_half_extent: 0.0,
    };

    /// A shot that goes out, stops, and comes back — `out_s` to the turnaround.
    ///
    /// The lifetime is the ROUND TRIP EXACTLY, so the tail expires at the hand
    /// that threw it rather than sailing off behind her.
    ///
    /// ⭐⭐ AND THE ROUND TRIP IS ANALYTIC, not a guess. The return is a constant
    /// acceleration `-v0 / out_s` (resolved at spawn from the launch velocity),
    /// so the shot's displacement is `v0·t − v0·t²/2·out_s` and it is back at
    /// the throw point at exactly `t = 2·out_s`. There is nothing to tune.
    ///
    /// ⛔⛔ IT USED TO CARRY `+ 0.15` FOR "just past the hand", and 0.15s of a
    /// shot that is accelerating backwards is not a little — measured against the
    /// real 60Hz integrator at the ponytail's own 430 px/s and `out_s = 0.34`,
    /// the tail expired **79.2 px BEHIND the launch point travelling 603 px/s
    /// backwards**. A fast rearward projectile, where the
    /// doc said "caught". Deleting the term lands it 1.4 px past the hand, and
    /// the same deletion holds across the range: `out_s` 0.25 → 7.2 px, 0.5 →
    /// 0.0 px, against 82 and 73 before.
    pub const fn boomerang(out_s: f32) -> Self {
        Self {
            boomerang_return_s: Some(out_s),
            max_lifetime: out_s * 2.0,
            ..Self::STRAIGHT
        }
    }

    /// An arcing shot that skips off floors — gravity plus a bounce budget.
    pub const fn arcing(gravity: f32, bounces: u8) -> Self {
        Self {
            gravity,
            bounces,
            bounce_on_world_contact: true,
            ..Self::STRAIGHT
        }
    }

    pub const fn with_lifetime(mut self, seconds: f32) -> Self {
        self.max_lifetime = seconds;
        self
    }

    pub const fn with_half_extent(mut self, half_extent: ae::Vec2) -> Self {
        self.half_extent = half_extent;
        self
    }

    /// A shot that bursts where it lands, over a box of this half-extent.
    pub const fn with_splash(mut self, half_extent: f32) -> Self {
        self.splash_half_extent = half_extent;
        self
    }
}

/// The CADENCE archetype of a ranged action — how long the body takes to draw and
/// recover. Distinct from the shot's flight: a slow-drawn bow and a snap pistol
/// can fire projectiles that behave identically, and one archetype's cadence can
/// launch wildly different shots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
pub enum RangedStyle {
    /// Thrown rock (skirmishers / peaceful-turned-hostile NPCs).
    Rock,
    /// Drawn arrow. Slower windup than Rock, more damage.
    Arrow,
    /// Pistol snap-shot (pirate skirmishers).
    Pistol,
    /// Magical bolt (bosses).
    #[default]
    Bolt,
}

impl RangedStyle {
    /// The look of this style's shot when neither the action nor the body
    /// that fires it names one. A thrown rock is a rock and an arrow is an
    /// arrow; a magic bolt has no look of its own (the empty id, which a game
    /// may give a look: `ProjectileVisualCatalog::resolve`).
    pub const fn default_visual(self) -> &'static str {
        match self {
            Self::Rock => ROCK_VISUAL,
            Self::Arrow => ARROW_VISUAL,
            Self::Pistol => PISTOL_ROUND_VISUAL,
            Self::Bolt => "",
        }
    }
}

/// A concrete ranged action: a cadence, a shot, and optionally how that shot flies
/// and what it looks like.
///
/// `flight` / `visual` are `None` for "whatever the firing pool's default is",
/// which is what every ranged action did before they existed. Authoring either one
/// is how content gives a granted ranged verb its own identity without the
/// projectile stepper learning a single ability name.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct RangedActionSpec {
    #[serde(default)]
    pub style: RangedStyle,
    /// Launch speed. The brain emits `frame.fire = Some(dir)`; the EFFECTS stage
    /// reads this to set the projectile speed.
    pub speed: f32,
    /// Damage on hit.
    pub damage: i32,
    /// Authored flight physics. `None` = the pool's straight default.
    #[serde(default)]
    pub flight: Option<ProjectileFlight>,
    /// Authored `ProjectileVisualId`. `None` = the firer's default look.
    #[serde(default)]
    pub visual: Option<String>,
    /// How a CHARGED release of this shot differs from a tap. `None` = a shot
    /// that does not charge, which is every ranged action that has not opted in.
    #[serde(default)]
    pub charge: Option<RangedCharge>,
    /// The growing launch this shot deals on a hit: `base` px/s plus `growth`
    /// per point of the victim's percent, resolved by the strike law. `None`
    /// is the fixed nudge every shot has always dealt, which is right for a
    /// world where damage is health; a fighter's shot that should kill at
    /// percent states one.
    #[serde(default)]
    pub launch: Option<ProjectileLaunchSpec>,
    /// Seconds the WEAPON needs between shots.
    ///
    /// ⭐⭐ THIS IS THE WEAPON'S RECHARGE, NOT THE MOVE'S RECOVERY, and keeping
    /// them apart is the whole point of the field. A firing move authors how
    /// long the fighter is committed to the animation; this authors how long
    /// the weapon is unavailable. They used to be one number by accident, so
    /// making a shot come out faster also took the fighter's legs away for
    /// longer.
    ///
    /// ⛔⛔ IT IS CHECKED WHERE THE MOVE IS ACCEPTED, never where the shot is
    /// spawned. A move accepted with a hot weapon is guaranteed to fire: the
    /// old arrangement accepted the move and then vetoed its projectile
    /// downstream, which meant the animation played, the sound played, and
    /// nothing came out.
    #[serde(default = "default_ranged_refire_s")]
    pub refire_s: f32,
    /// How far this weapon will BEND a shot toward a target the shooter was
    /// already pointing at. `None` = a shot that goes exactly where it was
    /// aimed, which is every ranged action that has not opted in.
    #[serde(default)]
    pub aim_assist: Option<AimAssist>,
    /// How this shot LEAVES the weapon — muzzle, cue, kick. `None` = the plain
    /// discharge every ranged action had before weapons could state one.
    #[serde(default)]
    pub discharge: Option<Discharge>,
    /// How many of this body's weapon shots may fly at once (the classic
    /// "two on screen" rule). `None` = no limit.
    ///
    /// It is checked where `refire_s` is, when the firing is accepted, so a
    /// shot that the limit refuses starts no move. A shot counts until it is
    /// gone or another body takes it over (`ambition_projectiles::WeaponShot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_live: Option<u8>,
}

/// HOW A SHOT LEAVES THE WEAPON — the choices that are about the discharge
/// rather than about what the shot does on arrival.
///
/// ⭐⭐ AUTHORED, BECAUSE IT WAS A STRING COMPARE. `brain_effects` decided the
/// projectile visual, the muzzle, the fire cue and the recoil from
/// `held_item_id == Some("gun_sword")`, so R. Badely's side-B — which
/// draws `admiral_gun_sword`, a row whose own comment says *"same art, same
/// discharge, same hand"* — got none of them. A comment stating a rule the code
/// contradicts is the tell.
///
/// ⛔ AND THE ANSWER IS NOT A SECOND STRING COMPARE. Two weapons sharing a
/// discharge share THIS, and keep their own damage, speed and aim assist; a
/// third weapon that wants the look and not the kick authors the difference
/// instead of asking to be added to a list in another crate.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Discharge {
    /// Where the shot is born.
    pub muzzle: Muzzle,
    /// The cue that plays the moment it fires. `None` = the weapon says nothing
    /// of its own, which is every ranged action that has not opted in.
    pub fire_sfx: Option<String>,
    /// How hard firing shoves the shooter back, in world px/s along the negative
    /// fire direction.
    pub recoil: f32,
}

/// The generic body's recoil. Small on purpose: it is a bit of feedback, not a
/// movement option.
pub const DEFAULT_RANGED_RECOIL: f32 = 60.0;

impl Default for Discharge {
    fn default() -> Self {
        Self {
            muzzle: Muzzle::default(),
            fire_sfx: None,
            recoil: DEFAULT_RANGED_RECOIL,
        }
    }
}

/// Where a shot is born.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum Muzzle {
    /// A little above the body's own origin — what a body with no weapon in
    /// view does, and what every ranged action did before this existed.
    #[default]
    BodyOrigin,
    /// The barrel is `ahead` pixels along the shot and `above` pixels above
    /// the grip in the body frame.
    Hand {
        ahead: f32,
        #[serde(default)]
        above: f32,
    },
    /// A point on the BODY the action names for itself — the cannon, the mouth,
    /// the shoulder — as a fraction of body height.
    ///
    /// ⭐⭐ THE ONE THAT LETS A CHARACTER'S SILHOUETTE BE TRUE. Every ranged
    /// action that is not a drawn weapon fired from [`Self::BodyOrigin`], which
    /// is the midriff, so a beast whose whole identity is a head-mounted cannon
    /// launched its shot from its stomach and the charge art had to be drawn to
    /// disguise it. ⇒ The move states where its own muzzle is.
    ///
    /// ⛔ FRACTIONS OF BODY HEIGHT, NOT PIXELS, and that is the same decision
    /// the hand offset already made (`FIXED_HAND_OFFSET`, `(0.18, -0.05)`): a
    /// pixel offset authored against one fighter's height is silently wrong on
    /// every other body that shares the action, and every sprite tier rescales
    /// the body underneath it.
    ///
    /// ⛔ `x` IS FORWARD and flips with facing; `y` IS UP when NEGATIVE, matching
    /// the hand and [`Self::BodyOrigin`]'s own `-8.0`. Both are then resolved
    /// through the acceleration frame, so a fighter under sideways gravity fires
    /// from the same point on its body rather than the same point on the screen.
    Offset { x: f32, y: f32 },
}

/// A service pistol's shot LOOKS like a bullet — brass slug, hot tip, short
/// wake, authored travelling +x so `FlipToTravel` mirrors it correctly.
///
/// ⛔ NAMED HERE BECAUSE the id is a contract
/// between a weapon that fires and the content catalog that registers the look,
/// and a bare string at each end drifts silently — an unregistered id does not
/// fail, it quietly draws the engine's generic quad.
pub const PISTOL_ROUND_VISUAL: &str = "pistol_round";

/// A thrown rock's shot LOOKS like a rock. Named here for the reason
/// [`PISTOL_ROUND_VISUAL`] is.
pub const ROCK_VISUAL: &str = "thrown_rock";

/// A drawn arrow's shot LOOKS like an arrow.
pub const ARROW_VISUAL: &str = "arrow";

/// A weapon's willingness to correct the shooter's aim.
///
/// ⭐ THE COMMANDED DIRECTION IS STILL THE DECISION. Jon, 2026-08-27, on the
/// pirate's gun-sword: *"When the side-b resolves it should locate the nearest
/// opponent and angle the equipped gun and shot so it fires in their direction
/// IF THEY ARE IN THE HALF PLANE the side-b was directed towards."* The player
/// chooses a side; the weapon chooses an angle within it. A fighter behind you
/// is not a target for a shot you aimed forwards, and that is what makes the
/// move a read rather than a homing missile.
///
/// ⛔ IT BENDS THE DIRECTION AND NOTHING ELSE. The shot still travels, can still
/// be shielded, still misses a target that moves — this is a firing ANGLE, not a
/// guarantee of contact.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct AimAssist {
    /// The widest angle from the commanded direction that still counts as "the
    /// way I was pointing", in radians. `FRAC_PI_2` is Jon's half-plane.
    pub max_angle_rad: f32,
    /// How far a target may be and still attract the shot, in world px. Past
    /// this the shot goes where it was aimed.
    pub max_range: f32,
}

impl AimAssist {
    /// The half-plane the commanded direction faces, out to `max_range`.
    pub const fn half_plane(max_range: f32) -> Self {
        Self {
            max_angle_rad: std::f32::consts::FRAC_PI_2,
            max_range,
        }
    }
}

/// The recharge a ranged action gets when it authors none.
///
/// ⭐ THIS NUMBER IS THE GAME THAT WAS PLAYTESTED. It began life as a generic
/// anti-spam floor on every ranged ATTEMPT, one layer below anything a
/// character could author — but four months of play happened underneath it, so
/// it is now also the de facto cadence of ranged combat. Measured 2026-08-23:
/// 22 of 28 authored ranged events in the duel arena were being refused by it,
/// and removing it made every ranged fighter fire ~3.7x faster and stop
/// meleeing altogether.
///
/// ⛔ SO IT MOVED RATHER THAN DIED. Per-character tuning starts from this
/// baseline, one weapon at a time — not from whatever falls out of deleting it.
pub const DEFAULT_RANGED_REFIRE_S: f32 = 1.1;

fn default_ranged_refire_s() -> f32 {
    DEFAULT_RANGED_REFIRE_S
}

/// The ladder a held shot climbs.
///
/// ⭐ THE SHOT IS THE PAYOFF, which is what makes this its own type rather than
/// another `charge_mult`. A charged melee swing pays in one number: the
/// volume it already spawns hits harder. A charged shot pays in an OBJECT — it
/// leaves bigger, faster, and looking like a different thing — and a player has
/// to be able to read which one is coming at them before it arrives.
///
/// ⛔ THE TIERS ARE THE VISUAL'S, not the damage's. Damage and speed interpolate
/// smoothly from `1.0` at a tap to their multipliers at a full hold, because a
/// charge is continuous; the LOOK steps, because a stepped look is what a player
/// can actually read at a glance on a busy stage. Nothing reconciles the two on
/// purpose.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RangedCharge {
    /// Damage at a FULL hold, as a multiple of the uncharged shot.
    pub damage_mult: f32,
    /// The launch (`RangedActionSpec::launch`, base and growth alike) at a
    /// FULL hold, as a multiple. `1.0`, the default, leaves it unchanged.
    #[serde(default = "one")]
    pub launch_mult: f32,
    /// Launch speed at a full hold, as a multiple.
    pub speed_mult: f32,
    /// Half-extent at a full hold, as a multiple. A charged shot that hits in
    /// the same box it always did reads as a lie the moment it is drawn bigger.
    pub size_mult: f32,
    /// One `ProjectileVisualId` per tier, WEAKEST FIRST. Empty = one look at
    /// every charge, which is the honest answer for a shot whose art does not
    /// change.
    pub visuals: Vec<String>,
}

fn one() -> f32 {
    1.0
}

/// A shot's growing launch, as its weapon authors it. See
/// [`RangedActionSpec::launch`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileLaunchSpec {
    /// Launch speed at 0% (px/s).
    pub base: f32,
    /// Launch speed added per point of the victim's percent (px/s).
    pub growth: f32,
}

impl RangedCharge {
    /// Which tier a `0..=1` charge fraction lands in. `None` for a ladder with
    /// no rungs.
    fn tier(&self, fraction: f32) -> Option<&str> {
        let count = self.visuals.len();
        if count == 0 {
            return None;
        }
        // `min(count - 1)` and not a clamp on the fraction: a full charge is
        // exactly `1.0`, and `1.0 * count` indexes one past the end.
        let index = ((fraction.clamp(0.0, 1.0) * count as f32) as usize).min(count - 1);
        Some(&self.visuals[index])
    }
}

impl RangedActionSpec {
    pub fn new(style: RangedStyle, speed: f32, damage: i32) -> Self {
        Self {
            style,
            speed,
            damage,
            flight: None,
            visual: None,
            charge: None,
            launch: None,
            refire_s: DEFAULT_RANGED_REFIRE_S,
            aim_assist: None,
            discharge: None,
            max_live: None,
        }
    }

    pub fn rock(speed: f32, damage: i32) -> Self {
        Self::new(RangedStyle::Rock, speed, damage)
    }
    pub fn arrow(speed: f32, damage: i32) -> Self {
        Self::new(RangedStyle::Arrow, speed, damage)
    }
    pub fn pistol(speed: f32, damage: i32) -> Self {
        Self::new(RangedStyle::Pistol, speed, damage)
    }
    pub fn bolt(speed: f32, damage: i32) -> Self {
        Self::new(RangedStyle::Bolt, speed, damage)
    }

    /// Author how this action's shot flies.
    pub fn with_flight(mut self, flight: ProjectileFlight) -> Self {
        self.flight = Some(flight);
        self
    }

    /// Author the `ProjectileVisualId` this action's shot carries.
    pub fn with_visual(mut self, visual: impl Into<String>) -> Self {
        self.visual = Some(visual.into());
        self
    }

    /// Author how far this weapon will bend a shot toward a target.
    /// State how this shot leaves the weapon. See [`Discharge`].
    pub fn with_discharge(mut self, discharge: Discharge) -> Self {
        self.discharge = Some(discharge);
        self
    }

    /// State WHERE this shot leaves the body, keeping the rest of the discharge.
    ///
    /// ⭐ THE COMMON CASE, and without it an author changing only the muzzle has
    /// to spell out a whole `Discharge` with `..Default::default()` — which the
    /// officer's table does, and which quietly re-states the recoil and the cue
    /// as if this action had an opinion about them. Preserves an existing
    /// discharge rather than replacing it, so order of authoring does not
    /// matter.
    pub fn with_muzzle(mut self, muzzle: Muzzle) -> Self {
        let mut discharge = self.discharge.unwrap_or_default();
        discharge.muzzle = muzzle;
        self.discharge = Some(discharge);
        self
    }

    pub fn with_aim_assist(mut self, assist: AimAssist) -> Self {
        self.aim_assist = Some(assist);
        self
    }

    /// Author how long this weapon takes to recharge between shots.
    pub fn with_refire(mut self, refire_s: f32) -> Self {
        self.refire_s = refire_s.max(0.0);
        self
    }

    /// Author how many of this weapon's shots may fly at once.
    pub fn with_max_live(mut self, max_live: u8) -> Self {
        self.max_live = Some(max_live);
        self
    }

    /// Whether this weapon may fire while `live` of its shots fly.
    pub fn has_room_for_a_shot(&self, live: usize) -> bool {
        self.max_live.is_none_or(|max| live < usize::from(max))
    }

    /// Effective launch speed.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Damage on hit.
    pub fn damage(&self) -> i32 {
        self.damage
    }

    /// Author how a held release of this shot differs from a tap.
    pub fn with_charge(mut self, charge: RangedCharge) -> Self {
        self.charge = Some(charge);
        self
    }

    /// This shot as released at `fraction` of a full charge.
    ///
    /// ⭐ THE ONE PLACE A CHARGE BECOMES A SHOT. The fire site asks for the spec
    /// at the fraction the move's playback froze and spawns whatever comes back,
    /// so a charged weapon and an ordinary one leave through identical code.
    ///
    /// A spec with no ladder returns itself unchanged at every fraction, which
    /// is byte-parity for every ranged action that existed before charging did.
    pub fn at_charge(&self, fraction: f32) -> Self {
        let Some(charge) = self.charge.as_ref() else {
            return self.clone();
        };
        let f = fraction.clamp(0.0, 1.0);
        let lerp = |mult: f32| 1.0 + f * (mult - 1.0);
        let mut out = self.clone();
        out.damage = ((self.damage as f32) * lerp(charge.damage_mult)).round() as i32;
        out.speed = self.speed * lerp(charge.speed_mult);
        if let Some(flight) = out.flight.as_mut() {
            flight.half_extent *= lerp(charge.size_mult);
        }
        if let Some(launch) = out.launch.as_mut() {
            let mult = lerp(charge.launch_mult);
            launch.base *= mult;
            launch.growth *= mult;
        }
        if let Some(visual) = charge.tier(f) {
            out.visual = Some(visual.to_string());
        }
        out
    }
}

impl MeleeActionSpec {
    /// Total swing duration (windup + active + recover) in seconds.
    /// Cooldown systems / animation pickers use this to gate the
    /// "can swing again" question.
    #[allow(dead_code, reason = "diagnostic helper for EFFECTS consumers")]
    pub fn total_duration_s(self) -> f32 {
        match self {
            Self::Swipe(s) => s.windup_s + s.active_s + s.recover_s,
            Self::Lunge(s) => s.windup_s + s.active_s + s.recover_s,
            Self::Slam(s) => s.windup_s + s.active_s + s.recover_s,
            Self::Bite(s) => s.windup_s + s.active_s + s.recover_s,
            Self::PunchWeak(s) => s.windup_s + s.active_s + s.recover_s,
            Self::Batter(s) => s.windup_s + s.active_s + s.recover_s,
            Self::Riff(_) => crate::moveset_prefabs::RIFF_S,
            Self::Detonate(s) => s.fuse_s + DetonateSpec::ACTIVE_S,
        }
    }

    /// Damage dealt on a clean hit.
    #[allow(dead_code, reason = "diagnostic helper for EFFECTS consumers")]
    pub fn damage(self) -> i32 {
        match self {
            Self::Swipe(s) => s.damage,
            Self::Lunge(s) => s.damage,
            Self::Slam(s) => s.damage,
            Self::Bite(s) => s.damage,
            Self::PunchWeak(s) => s.damage,
            Self::Batter(s) => s.damage,
            Self::Riff(s) => s.damage,
            // The blast's damage is the body's death trait, not the move's.
            Self::Detonate(_) => 0,
        }
    }

    /// Reach (hitbox forward extent) in px from the actor's anchor.
    #[allow(dead_code, reason = "diagnostic helper for EFFECTS consumers")]
    pub fn reach_px(self) -> f32 {
        match self {
            Self::Swipe(s) => s.reach_px,
            Self::Lunge(s) => s.reach_px,
            Self::Slam(s) => s.reach_px,
            Self::Bite(s) => s.reach_px,
            Self::PunchWeak(s) => s.reach_px,
            Self::Batter(s) => s.reach_px,
            Self::Riff(s) => s.reach_px,
            Self::Detonate(s) => s.reach_px,
        }
    }

    /// The full authored timeline as `(windup_s, active_s, recover_s, damage, reach_px)`.
    /// The single accessor the melee→moveset subsumption reads to author a body's
    /// basic swing as a data-driven `"attack"` [`MoveSpec`](ambition_entity_catalog::MoveSpec)
    /// — Startup/Active(forward volume)/Recovery on the owner's proper-time clock —
    /// so a plain melee runs through the SAME moveset runtime as its specials
    /// (fable review §A1 / §3a). The one variant-specific extra, the Lunge's
    /// windup step, is [`Self::windup_step_px`].
    pub fn timeline(self) -> (f32, f32, f32, i32, f32) {
        match self {
            Self::Swipe(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::Lunge(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::Slam(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::Bite(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::PunchWeak(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::Batter(s) => (s.windup_s, s.active_s, s.recover_s, s.damage, s.reach_px),
            Self::Riff(s) => {
                let [first, .., last] = crate::moveset_prefabs::RIFF_NOTES_S;
                (first, last - first, crate::moveset_prefabs::RIFF_S - last, s.damage, s.reach_px)
            }
            Self::Detonate(s) => (s.fuse_s, DetonateSpec::ACTIVE_S, 0.0, 0, s.reach_px),
        }
    }

    /// Half the height of the hit volume, about the middle of the body.
    pub fn half_height(self) -> f32 {
        match self {
            Self::Swipe(s) => s.half_height_px,
            Self::Lunge(s) => s.half_height_px,
            _ => SWING_HALF_HEIGHT_PX,
        }
    }

    /// The swing of an item in the hand, when this is one.
    pub fn batter(self) -> Option<BatterSpec> {
        match self {
            Self::Batter(spec) => Some(spec),
            _ => None,
        }
    }

    /// The fuse before the body ends itself, when this is a detonation.
    pub fn detonate(self) -> Option<DetonateSpec> {
        match self {
            Self::Detonate(spec) => Some(spec),
            _ => None,
        }
    }

    /// How far forward the body rushes over its strike, when the swing authors
    /// a rush (a charging Lunge).
    pub fn strike_rush_px(self) -> Option<f32> {
        match self {
            Self::Lunge(s) => Some(s.rush_px),
            Self::Swipe(_) | Self::Slam(_) | Self::Bite(_) | Self::PunchWeak(_) | Self::Batter(_) | Self::Riff(_) | Self::Detonate(_) => None,
        }
    }

    /// The upward speed a rush leaves the ground with (a pounce), `0.0` for
    /// none.
    pub fn strike_leap_speed(self) -> f32 {
        match self {
            Self::Lunge(s) => s.leap_speed,
            Self::Swipe(_) | Self::Slam(_) | Self::Bite(_) | Self::PunchWeak(_) | Self::Batter(_) | Self::Riff(_) | Self::Detonate(_) => 0.0,
        }
    }

    /// How far forward the body steps during windup, when the swing authors a
    /// step (only a Lunge does).
    pub fn windup_step_px(self) -> Option<f32> {
        match self {
            Self::Lunge(s) => Some(s.step_px),
            Self::Swipe(_) | Self::Slam(_) | Self::Bite(_) | Self::PunchWeak(_) | Self::Batter(_) | Self::Riff(_) | Self::Detonate(_) => None,
        }
    }

    /// Whether the swing goes through hits once committed: super armor from
    /// halfway through the windup to the end of the strike. A hit still deals
    /// its damage. The first half of the windup is the read, and a hit there
    /// still interrupts; the recovery is the punish.
    pub fn armored(self) -> bool {
        match self {
            Self::Swipe(s) => s.armored,
            Self::Lunge(s) => s.armored,
            Self::Slam(s) => s.armored,
            Self::Bite(_) | Self::PunchWeak(_) | Self::Batter(_) | Self::Riff(_) | Self::Detonate(_) => false,
        }
    }
}

/// How an actor's locomotion looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum MoveStyleSpec {
    /// Two-legged walk (default for humanoids).
    #[default]
    Walk,
    /// Heavy slow walk — used by Brute.
    WalkHeavy,
    /// Hop forward in arcs (used by FastFall).
    Hop,
    /// Strafing sideways motion (used by Skirmisher).
    Strafe,
    /// Crawls along surfaces (used by puppy slug). The actor's
    /// `surface_normal` rotates the rendered motion.
    Slither,
    /// Floats / hovers (used by aerial bosses, sharks).
    Float,
}

/// The key of the special that IS the guard: the body raises its shield for as
/// long as the move plays (`sustain_bubble_shield`). It is not an action out
/// of the shield, so a rule for actions out of shield does not refuse it.
pub const BUBBLE_SHIELD_SPECIAL: &str = "bubble_shield";

/// Per-entity signature move.
///
/// Specials are content-defined string keys. A content-owned *Technique*
/// recognizes the key and owns the params + behavior. Not `Copy` — the key is
/// an owned `String`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SpecialActionSpec {
    /// An open, content-defined special. The `String` is the special
    /// key (snake_case, e.g. `"overfit_volley"`); the matching
    /// content-owned *Technique* reads its own params + emits the
    /// effects. The brain emits this when a `BossAttackProfile::Special`
    /// beat strikes (see `BossAttackProfile::special_key`). The old
    /// per-boss variants (`DebrisRain`, `MemorizedVolley`, `LockOnBeam`,
    /// `PitTrap`, `RotatingCross`, `MinionCascade`) collapsed here — the
    /// engine names no boss special.
    Special(String),
    // `ShockwaveSlam` moved off this enum onto the generic effect seam
    // (`ambition_combat::damage_box::DamageBoxRequest`): an actor-generic
    // ground-slam is now an emitted effect, not a Special variant. It was the
    // first actor-generic special; the rest migrate the same way.
}

// --- Concrete attack spec timings ---
//
// Each spec carries (windup, active, recover) in seconds, plus
// damage + a hitbox half-extent. Today these values mirror the
// pre-refactor enemy archetype constants so Chunk 3's migration is
// a one-for-one move. Chunk 4 / data-table work shrinks duplication.

/// What a riff's notes do (`moveset_prefabs::riff`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RiffSpec {
    /// Of each note but the last, which does twice as much.
    pub damage: i32,
    /// Of a press on a note, on top.
    pub press_damage: u32,
    /// How far the notes reach before the player.
    pub reach_px: f32,
    /// The launch of the last note.
    pub knockback: f32,
}

/// Light melee swing. Striker default.
/// The swing of an item in the hand: its timeline, and how far it sends what
/// it hits. A light item sends a body far and hurts it little.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct BatterSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
    pub knockback: f32,
    /// A local contact region that the item and the pose depict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<ambition_entity_catalog::VolumeShape>,
}

/// Half the height of a generic swing that does not state its own: the torso
/// of a body of about 48 units.
pub const SWING_HALF_HEIGHT_PX: f32 = 16.0;

fn swing_half_height() -> f32 {
    SWING_HALF_HEIGHT_PX
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SwipeSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
    /// Half the height of the hit volume, about the middle of the body. A tall
    /// body states more, or its swing goes over a short one.
    #[serde(default = "swing_half_height")]
    pub half_height_px: f32,
    /// Super armor through the committed half of the swing (see
    /// [`MeleeActionSpec::armored`]).
    #[serde(default)]
    pub armored: bool,
}

impl SwipeSpec {
    pub const STRIKER_DEFAULT: Self = Self {
        windup_s: 0.28,
        active_s: 0.08,
        recover_s: 0.32,
        damage: 1,
        reach_px: 28.0,
        half_height_px: SWING_HALF_HEIGHT_PX,
        armored: false,
    };
}

/// Heavy lunging strike. Brute default.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct LungeSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
    /// Half the height of the hit volume, about the middle of the body. A tall
    /// body states more, or its swing goes over a short one.
    #[serde(default = "swing_half_height")]
    pub half_height_px: f32,
    /// Forward step (px) the actor takes during windup.
    pub step_px: f32,
    /// Forward rush (px) over the strike, the active window: a charge. The
    /// windup stands still (the telegraph is read), then the body runs the
    /// distance with its strike live, and is open through its recovery.
    #[serde(default)]
    pub rush_px: f32,
    /// Upward speed (px/s) the rush leaves the ground with: a pounce, an arc
    /// under the body's gravity. `0.0` charges along the ground.
    #[serde(default)]
    pub leap_speed: f32,
    /// Super armor through the committed half of the swing (see
    /// [`MeleeActionSpec::armored`]).
    #[serde(default)]
    pub armored: bool,
}

impl LungeSpec {
    pub const BRUTE_DEFAULT: Self = Self {
        windup_s: 0.45,
        active_s: 0.12,
        recover_s: 0.45,
        damage: 2,
        reach_px: 40.0,
        half_height_px: SWING_HALF_HEIGHT_PX,
        step_px: 18.0,
        rush_px: 0.0,
        leap_speed: 0.0,
        armored: false,
    };
}

/// Pounce + slam. Reserved for future hostile aerial archetypes.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct SlamSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
    /// Super armor through the committed half of the swing (see
    /// [`MeleeActionSpec::armored`]).
    #[serde(default)]
    pub armored: bool,
}

/// Jaw bite — short reach, fast.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct BiteSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
}

/// A lit fuse: the body plants for `fuse_s`, then ends itself in its own
/// death blast. `reach_px` is how close it wants its foe before it lights.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct DetonateSpec {
    pub fuse_s: f32,
    pub reach_px: f32,
}

impl DetonateSpec {
    /// The one frame the move outlives its detonation by, so the event at the
    /// end of the fuse is inside the move.
    pub const ACTIVE_S: f32 = 0.05;
}

/// Light reactive punch — a reactive counter-jab (not used by passive targets).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct PunchSpec {
    pub windup_s: f32,
    pub active_s: f32,
    pub recover_s: f32,
    pub damage: i32,
    pub reach_px: f32,
}

impl PunchSpec {
    pub const SANDBAG_DEFAULT: Self = Self {
        windup_s: 0.15,
        active_s: 0.08,
        recover_s: 0.40,
        damage: 1,
        reach_px: 22.0,
    };
}

/// Whether a ranged request is a controller POLL or a shot a move already
/// committed to.
///
/// ⭐⭐ TWO ROADS REACH ONE CONSUMER, and they owe different things. A brain
/// emits `fire` on every in-band tick and never rate-limits itself, so its
/// request is an ATTEMPT and the weapon's recharge is the only thing standing
/// between it and a stream of projectiles. A moveset `Ranged` event is the
/// other road: the body already accepted a move, paid for it with its
/// recharge, and has been playing the animation for a quarter of a second.
///
/// ⛔ WITHOUT THIS DISTINCTION THE CONSUMER HAS TO GUESS, and it guessed the
/// same way for both — which is how an accepted Charge Shot could play its
/// windup, flash its muzzle, and fire nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangedCommitment {
    /// A controller poll. The weapon's recharge refuses it silently, which is
    /// correct: nothing was promised and nothing was shown.
    #[default]
    Attempt,
    /// A move the body ACCEPTED authored this shot. The weapon was spent at
    /// acceptance, so the shot is guaranteed here.
    ///
    /// ⭐⭐ IT ALSO NAMES THE USE OF THAT MOVE. "A move made this shot" is not
    /// a full answer. You must know which use of the move.
    ///
    /// One body plays moves in sequence. A shot can land after its move stops.
    /// Without this value, the next move gets the hit. That is the A12 defect.
    /// `MovePlayback::instance` holds the fact. This field carries it.
    ///
    /// ⛔ THE REQUEST CARRIES THE VALUE. NO CONSUMER READS IT AGAIN. A consumer
    /// that reads the owner's playback at spawn time gets the move that plays
    /// at that time. That repeats the defect at the reader.
    CommittedMove { instance: u32, mirrored: bool },
}

/// Concrete effect a brain's abstract intent resolves to, after
/// reading the actor's `ActionSet`. The EFFECTS-stage spawn systems
/// consume this list per actor per tick and translate each into a
/// real hitbox / projectile / FX.
///
/// ⭐ THIS IS A LIVE SEAM, NOT A PROPOSED ONE — the comment here said
/// otherwise until 2026-09-03, describing itself as "the *shape* of the
/// resolver output" whose wiring "lands in Chunk 3 when an actor first
/// uses a brain". That wiring landed. Carried by `ActorActionMessage`,
/// this type is consumed in production by the traversal abilities
/// (`abilities/traversal/{flyline,trapdoor,teleport}`), by
/// `features/ecs/brain_effects` and by `ambition_held_items`.
///
/// ⛔ AND THE STALE VERSION COST SOMETHING REAL. A planning page listed
/// "typed action vocabulary rather than free-form mutation" as an unmet
/// requirement of a future agentic-character runtime, because the seam's
/// own comment disclaimed it — a reader who trusts the type would have
/// designed this twice.
// Not `Copy`: the `Special` variant carries an owned `SpecialActionSpec`
// (open `String` key). Cloned at the few emit sites; cheap (specials are rare).
#[derive(Clone, Debug, PartialEq)]
pub enum ActionRequest {
    /// Spawn a melee hitbox in front of the actor.
    Melee {
        spec: MeleeActionSpec,
        origin: ae::Vec2,
        facing: f32,
        /// body-LOCAL, and typed so the request cannot lose the frame the
        /// control frame already established. It was `Vec2`, so the resolver had
        /// to call `.vec()` on a typed field and hand the request a vector that
        /// no longer said which space it was in — a round trip through an
        /// untyped seam for no gain.
        ///
        /// nothing in production READS this today; the directional resolution
        /// the doc on `ActorControlFrame::attack_axis` describes happens in
        /// `ambition_platformer2d::combat::moveset`, from the frame directly. Kept rather than
        /// deleted because that is a design question about where the resolution
        /// belongs, not a cleanup.
        attack_axis: ae::LocalAxes,
    },
    /// Spawn a projectile traveling in `dir`. Used by NPC / enemy /
    /// boss ranged: a single "fire now" edge resolved from
    /// `frame.fire = Some(...)` by [`resolve`]. Player ranged uses
    /// `PlayerProjectileTick` instead so the EFFECTS consumer can
    /// drive the charge state machine + motion-recognition buffer.
    Ranged {
        spec: RangedActionSpec,
        origin: ae::Vec2,
        /// The brain's fire request as it was made: the direction, its frame
        /// (consumers convert at their own simulation seam, where the actor's
        /// current acceleration frame is known) and the point it aimed at.
        fire: crate::actor::control::ActorFireRequest,
        /// WHO IS ASKING — and it is the only thing that decides whether the
        /// weapon's recharge may still refuse this shot. See
        /// [`RangedCommitment`].
        commitment: RangedCommitment,
    },
    /// Trigger the actor's special. Resolved by the per-actor
    /// special handler (player ability system, boss encounter
    /// driver, etc.).
    ///
    /// `params` carries the triggering [`EffectRef`](ambition_entity_catalog::EffectRef)'s
    /// opaque payload (A1 / R2.2): a moveset `Effect` event bridges its
    /// `effect.params` in here so the content technique keyed by `spec` can
    /// [`hydrate`](ambition_entity_catalog::ParamValue::hydrate) its own typed
    /// params. Brain-emitted specials (bubble_shield, a boss `Special(key)`
    /// beat) carry the empty default — they name a paramless technique.
    Special {
        spec: SpecialActionSpec,
        params: ambition_entity_catalog::ParamValue,
    },
    /// Per-tick player projectile signal — drives the player
    /// projectile EFFECTS consumer's charge state machine + motion
    /// recognition buffer. Emitted by a dedicated player-projectile
    /// emit system (not by [`resolve`]) because the per-player
    /// charge tiers / projectile kinds live in the projectile
    /// system's own config rather than as a per-actor `ActionSet`
    /// capability. Keeps the player's combat verbs flowing through
    /// the same `ActorActionMessage` channel as melee and NPC
    /// ranged.
    ///
    /// The variant intentionally omits `origin` and `facing` — the
    /// projectile EFFECTS consumer reads those from its
    /// `BodyKinematics` query (the authoritative source of player
    /// body position / facing), so dragging them through the
    /// message would just duplicate state and force the emit side
    /// to query Transform too.
    PlayerProjectileTick {
        /// Movement axis sample (mirrors `ActorControlFrame::
        /// desired_vel`). Pushed into the motion-recognition buffer
        /// every tick so QCF / half-circle detection survives the
        /// migration.
        axis: ae::Vec2,
        /// Aim direction in the controlled actor's local frame. Zero = use facing.
        aim: ae::Vec2,
        /// Rising edge: projectile button pressed this tick.
        press: bool,
        /// Sustain: projectile button held this tick.
        held: bool,
        /// Falling edge: projectile button released this tick.
        released: bool,
        /// A ranged INTENT with no button edge this tick — how an autonomous
        /// driver says "shoot" (`ActorControlFrame::fire` alone). The charge
        /// path owns this body's ranged press, so it serves the intent as a
        /// tap; a human's release carries `released` and is not an intent.
        intent: bool,
    },
}

impl std::fmt::Display for ActionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Melee { origin, facing, .. } => {
                write!(f, "{}(at {:?} facing {:+.0})", self.label(), origin, facing,)
            }
            Self::Ranged { origin, fire, .. } => {
                write!(
                    f,
                    "{}(from {:?} dir {:?} {:?})",
                    self.label(),
                    origin,
                    fire.dir,
                    fire.dir_policy,
                )
            }
            Self::Special { .. } => write!(f, "{}", self.label()),
            Self::PlayerProjectileTick {
                press,
                held,
                released,
                ..
            } => {
                let edge = if *press {
                    "press"
                } else if *released {
                    "release"
                } else if *held {
                    "held"
                } else {
                    "sample"
                };
                write!(f, "{}({})", self.label(), edge)
            }
        }
    }
}

impl ActionRequest {
    /// Short label naming the request kind ("melee_swipe",
    /// "ranged_bolt", "special", …). Useful for
    /// trace logs, debug overlays, and grep-friendly diagnostics
    /// without the verbose Debug rendering.
    #[allow(dead_code, reason = "diagnostic helper for the EFFECTS-flip migration")]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Melee { spec, .. } => match spec {
                MeleeActionSpec::Swipe(_) => "melee_swipe",
                MeleeActionSpec::Lunge(_) => "melee_lunge",
                MeleeActionSpec::Slam(_) => "melee_slam",
                MeleeActionSpec::Bite(_) => "melee_bite",
                MeleeActionSpec::PunchWeak(_) => "melee_punch_weak",
                MeleeActionSpec::Batter(_) => "melee_batter",
                MeleeActionSpec::Riff(_) => "melee_riff",
                MeleeActionSpec::Detonate(_) => "melee_detonate",
            },
            Self::Ranged { spec, .. } => match spec.style {
                RangedStyle::Rock => "ranged_rock",
                RangedStyle::Arrow => "ranged_arrow",
                RangedStyle::Pistol => "ranged_pistol",
                RangedStyle::Bolt => "ranged_bolt",
            },
            Self::Special { spec, .. } => match spec {
                // Open content special — the key carries the specific
                // identity (e.g. `overfit_volley`); this static label is
                // just the kind.
                SpecialActionSpec::Special(_) => "special",
            },
            Self::PlayerProjectileTick { .. } => "player_projectile_tick",
        }
    }
}

fn requests_melee(frame: &crate::actor::control::ActorControlFrame) -> bool {
    frame.melee_pressed() || frame.pogo_pressed()
}

/// Check for control that can produce an action request.
pub fn requests_action(frame: &crate::actor::control::ActorControlFrame) -> bool {
    requests_melee(frame) || frame.fire.is_some()
}

/// Read the body's melee and ranged requests in that order. Use its current
/// pose as the source. The moveset resolves the special press.
pub fn resolve<'a>(
    actions: &'a ActionSet,
    frame: &'a crate::actor::control::ActorControlFrame,
    body: &'a ae::BodyKinematics,
) -> impl Iterator<Item = ActionRequest> + 'a {
    let melee = actions.melee
        .filter(|_| requests_melee(frame))
        .into_iter()
        .map(|spec| ActionRequest::Melee {
            spec,
            origin: body.pos,
            facing: body.facing,
            attack_axis: frame.attack_axis,
        });
    let ranged = actions.ranged.as_ref().zip(frame.fire)
        .into_iter()
        .map(|(spec, fire)| ActionRequest::Ranged {
            spec: spec.clone(),
            origin: body.pos,
            fire,
            commitment: RangedCommitment::Attempt,
        });
    melee.chain(ranged)
}

#[cfg(test)]
mod tests;

/// Derivation-time choice for how a body's ranged input executes. This is the
/// sole switch for folding ranged/special presets, applying ranged presentation,
/// and installing charge-projectile runtime state. `ChargesProjectiles` remains
/// the runtime marker.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum RangedExecution {
    /// A chargeable projectile owns the ranged press; do not also fold the
    /// action set's ranged verb into the moveset.
    ChargedProjectile,
    /// A moveset verb derived from the action set's own `ranged` preset.
    ///
    /// What content-authored personas use. They have no charge mechanic and no
    /// shell `special` marker, so their special is authored into their moves
    /// rather than folded from the set.
    MovesetVerb,
}

impl RangedExecution {
    /// Whether a body executing this way carries the charge capability.
    pub fn charges_projectiles(self) -> bool {
        matches!(self, Self::ChargedProjectile)
    }
}
