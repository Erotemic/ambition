//! The kit a body wears: what a character id resolves to when a body puts it on.
//!
//! One resolver for spawn, runtime re-wear and match seating, so no two roads can
//! disagree about what a character IS. Every field is a deterministic function of
//! the identity, the body's `AbilitySet`, and (only for a seated fighter) the
//! stage's borrowed repertoire — never of the body's prior kit.
//!
//! This is content compilation, and it used to live in the actor kernel's
//! `avatar` module. The kernel now consumes the [`WornKit`] value and writes it
//! onto components; it no longer decides what a character's kit is.

use ambition_characters::brain::action_set::IdentityKit;
use ambition_characters::brain::{ActionSet, RangedExecution};
use ambition_characters::prepared::{overlay_authored_moves, PreparedCharacterDefinition};
use ambition_characters::move_damage::DamageScale;
use ambition_entity_catalog::MovesetContract;

use crate::moveset::build_actor_moveset;

/// What a MATCH says about the kit a seated fighter wears.
///
/// `Default` is a body in no match: its character's own kit, dealing its
/// moveset's own damage. That is every body outside a match.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeatTerms<'a> {
    /// The stage's borrowed repertoire. It replaces the action set; see
    /// [`WornKit::of`].
    pub action_set: Option<&'a ActionSet>,
    /// The scale the fighter plays in on this stage: the damage its moves
    /// deal, and the move each of its verbs names. `None` is each moveset's
    /// own damage and its own verbs.
    pub move_damage: Option<DamageScale>,
}

impl<'a> SeatTerms<'a> {
    /// A seat whose stage lends it `action_set` and says nothing else.
    pub fn borrowing(action_set: &'a ActionSet) -> Self {
        Self {
            action_set: Some(action_set),
            ..Self::default()
        }
    }
}

/// The rule for the body a match seat plays on. The match writes it, and the
/// seating and the re-wear of a seated body both read it, so the two cannot
/// disagree.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeatBodyRules {
    /// The few body numbers the match writes over every fighter's body (the
    /// jump squat, the evades, the shield). See [`Self::body_over`].
    pub body: Option<ambition_platformer2d_core::MatchBody>,
    /// The whole body a fighter plays on when neither its seat nor its
    /// character states one: the game's default fighter. `None` leaves such a
    /// fighter on the actor body its config builds, which is a wandering
    /// enemy's, not a fighter's.
    pub base_body: Option<ambition_platformer2d_core::MovementTuning>,
    /// The health pool every seat plays on, whatever its character's own is.
    /// A percent is of this pool.
    pub health_pool: Option<i32>,
}

impl SeatBodyRules {
    /// The whole body a seat plays on before [`Self::body_over`] lays the
    /// stage's numbers over it. First answer wins:
    ///
    /// 1. the seat's own (`seat_body`), an explicit override;
    /// 2. the character's FIGHTER body (its `smash_fighter` facet), a patch
    ///    over this match's default fighter;
    /// 3. the character's feel everywhere (a catalog `axis_tuning`);
    /// 4. this match's default fighter ([`Self::base_body`]);
    /// 5. none: the actor body the seed builds.
    ///
    /// This is not a precedence choice like a health pool. A body has many
    /// numbers and a mode sets only a few;
    /// [`MatchBody`](ambition_platformer2d_core::MatchBody) holds exactly
    /// those. The character keeps its gait, jump arc, and gravity whether or
    /// not it authored a `MovementTuning`.
    pub fn seat_body(
        &self,
        seat_body: Option<ambition_platformer2d_core::MovementTuning>,
        definition: &PreparedCharacterDefinition,
    ) -> Option<ambition_platformer2d_core::MovementTuning> {
        seat_body
            .or_else(|| {
                definition.fighter_body.map(|body| {
                    body.over(self.base_body.unwrap_or(ambition_platformer2d_core::DEFAULT_TUNING))
                })
            })
            .or(definition.movement_tuning)
            .or(self.base_body)
    }

    /// The movement a seat fights with: [`Self::seat_body`] under the
    /// stage's body ([`Self::body_over`]), and then the fighter's own crawl.
    ///
    /// ⭐ THE CRAWL IS THE ONE FIGHTER FACT THE STAGE DOES NOT WRITE OVER. The
    /// stage's `crouch_speed_frac` is what a crouch costs a fighter without a
    /// crawl; a fighter that authors one (`FighterBodyAuthoring::crawl_speed_frac`)
    /// keeps it, with no fighter named here.
    pub fn seat_movement(
        &self,
        seat_body: Option<ambition_platformer2d_core::MovementTuning>,
        definition: &PreparedCharacterDefinition,
        built: ambition_platformer2d_core::MovementTuning,
    ) -> Option<ambition_platformer2d_core::MovementTuning> {
        let crawl = definition.fighter_body.and_then(|body| body.crawl_speed_frac);
        self.body_over(self.seat_body(seat_body, definition), built).map(|mut tuning| {
            if let Some(crawl) = crawl {
                tuning.crouch_speed_frac = crawl;
            }
            tuning
        })
    }

    /// The movement policy a seat fights by, where its character's is `authored`
    /// and [`Self::seat_movement`] answered `movement`.
    ///
    /// A surface rider in a match that states a body takes the axis body: the
    /// shield, the evades, the tumble, the techs and the ledge are the axis
    /// model's, and a rider has none of them. Its speed is its fighter body's.
    pub fn seat_motion_model(
        &self,
        authored: ambition_platformer2d_core::MotionModelSpec,
        movement: Option<ambition_platformer2d_core::MovementTuning>,
    ) -> ambition_platformer2d_core::MotionModelSpec {
        use ambition_platformer2d_core::MotionModelSpec;
        match (authored, movement) {
            (MotionModelSpec::Custom { kernel, params, .. }, Some(movement)) => {
                MotionModelSpec::Custom { kernel, params, walker: movement.axis_swept_params() }
            }
            (MotionModelSpec::SurfaceMomentum(_), Some(movement)) if self.body.is_some() => {
                MotionModelSpec::AxisSwept(movement.axis_swept_params())
            }
            _ => authored,
        }
    }

    /// The stage's numbers over `authored`, or over `built` when nothing is
    /// authored. With no stage numbers, `authored` is the answer.
    pub fn body_over(
        &self,
        authored: Option<ambition_platformer2d_core::MovementTuning>,
        built: ambition_platformer2d_core::MovementTuning,
    ) -> Option<ambition_platformer2d_core::MovementTuning> {
        match self.body {
            Some(body) => Some(body.over(authored.unwrap_or(built))),
            None => authored,
        }
    }
}

/// What the published match says about one seat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublishedSeat {
    /// The repertoire the stage lends the seat.
    pub action_set: Option<ActionSet>,
    /// The seat's own body, an explicit override. See
    /// [`SeatBodyRules::seat_body`].
    pub body: Option<ambition_platformer2d_core::MovementTuning>,
}

/// The terms of each seat of the published match, by seat index.
///
/// The match domain writes it from its roster each tick. The actor
/// kernel reads a seated body's terms from it, so the kernel does not read the
/// roster itself. `Default` is no published match: every body plays its own
/// kit and its own movement.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct SeatTermsBook(Option<PublishedSeatTerms>);

#[derive(Clone, Debug, PartialEq)]
struct PublishedSeatTerms {
    seats: Vec<PublishedSeat>,
    move_damage: Option<DamageScale>,
    body: SeatBodyRules,
}

impl SeatTermsBook {
    /// A published match: `seats[seat]` is what it says about that seat, every
    /// seat deals `move_damage`, and `body` decides each seat's movement.
    pub fn published(seats: Vec<PublishedSeat>, move_damage: Option<DamageScale>, body: SeatBodyRules) -> Self {
        Self(Some(PublishedSeatTerms {
            seats,
            move_damage,
            body,
        }))
    }

    /// Whether this book already publishes exactly these seats, damage and
    /// body rule. A writer that runs every tick asks this first, so an
    /// unchanged roster costs a comparison and not a copy.
    pub fn holds<'a>(
        &self,
        seats: impl ExactSizeIterator<Item = (Option<&'a ActionSet>, Option<ambition_platformer2d_core::MovementTuning>)>,
        move_damage: Option<DamageScale>,
        body: SeatBodyRules,
    ) -> bool {
        let Some(published) = &self.0 else {
            return false;
        };
        published.move_damage == move_damage
            && published.body == body
            && published.seats.len() == seats.len()
            && published
                .seats
                .iter()
                .zip(seats)
                .all(|(held, (action_set, seat_body))| held.action_set.as_ref() == action_set && held.body == seat_body)
    }

    /// The kit terms of the body in `seat`. A body with no seat, or no
    /// published match, plays its own kit. A seat past the roster's end
    /// borrows nothing but still deals the match's damage.
    pub fn terms(&self, seat: Option<usize>) -> SeatTerms<'_> {
        let (Some(published), Some(seat)) = (&self.0, seat) else {
            return SeatTerms::default();
        };
        SeatTerms {
            action_set: published.seats.get(seat).and_then(|seat| seat.action_set.as_ref()),
            move_damage: published.move_damage,
        }
    }

    /// Whether the body in `seat` plays on the match's health pool. A change of
    /// form then leaves its health alone.
    pub fn owns_health_pool(&self, seat: Option<usize>) -> bool {
        seat.is_some() && self.0.as_ref().is_some_and(|published| published.body.health_pool.is_some())
    }

    /// The movement the body in `seat` fights with when it wears `definition`,
    /// over the body its config builds (`built`). `None` when the body is not a
    /// seat of the published match: its character's own movement applies.
    /// `Some(None)` is a seat the match leaves on its built body.
    pub fn seat_movement(
        &self,
        seat: Option<usize>,
        definition: &PreparedCharacterDefinition,
        built: ambition_platformer2d_core::MovementTuning,
    ) -> Option<Option<ambition_platformer2d_core::MovementTuning>> {
        let (Some(published), Some(seat)) = (&self.0, seat) else {
            return None;
        };
        let entry = published.seats.get(seat)?;
        Some(published.body.seat_movement(entry.body, definition, built))
    }
}

impl SeatTermsBook {
    /// [`SeatBodyRules::seat_motion_model`] under the published match. With no
    /// match, a body moves by its character's own policy.
    pub fn seat_motion_model(
        &self,
        authored: ambition_platformer2d_core::MotionModelSpec,
        movement: Option<ambition_platformer2d_core::MovementTuning>,
    ) -> ambition_platformer2d_core::MotionModelSpec {
        self.0.as_ref().map_or(authored, |published| published.body.seat_motion_model(authored, movement))
    }
}

/// What a body carries once it wears a character.
#[derive(Clone, Debug)]
pub struct WornKit {
    pub action_set: ActionSet,
    pub moveset: MovesetContract,
    /// The un-granted baseline the brain reads: the action set and the moveset
    /// it was built beside, before equipment and granted verbs overlay them.
    pub identity: IdentityKit,
    /// HOW the resolved persona fires. The kernel's ECS derive synchronizes the
    /// charge marker and its mutable state from this.
    pub execution: RangedExecution,
}

impl WornKit {
    /// The kit the prepared character `prepared` puts on a body. The body's
    /// abilities are not an input: what the character IS does not depend on
    /// what this body may currently do (that is the per-frame action scheme's
    /// question).
    ///
    /// The kit is the row's `PreparedKit::baseline` and its own
    /// `ranged_execution` — the answer the spawn grant writes. Authored
    /// repertoire is what a character IS; what a ruleset currently permits it
    /// to use is the per-frame action scheme over `BodyAbilities`, not a
    /// narrowing of the kit (census DUP-CHARACTER-KIT, decided 2026-09-23).
    ///
    /// ⛔ ONLY A PREPARED CHARACTER HAS A KIT (Q103, 2026-10-03). The input is
    /// the prepared definition, not an id, so no road can ask for the kit of an
    /// id the cast does not hold. A character admitted into simulation was
    /// prepared for that generation: there is no engine-default kit and no read
    /// of another catalog. A caller that holds only an id looks it up in the
    /// cast, and for an id that is not there it leaves the body as it is and
    /// reports the refusal (`wear_character`).
    ///
    /// A MATCH OUTRANKS THE PERSONA, and only a match: `match_kit` is a rule of
    /// the stage the fighter stands on, not another opinion about who the
    /// character is, so it replaces the action set outright. How the borrower
    /// FIRES is still the character's own fact — a robot seated with a stage's
    /// generic set still charges if the robot charges — and a character's own
    /// authored timelines still overlay the borrowed set's derived moves.
    ///
    /// A MATCH ALSO SAYS WHICH DAMAGE ITS HITS DEAL (`terms.move_damage`): a
    /// platform-fighter stage reads the character's `smash_fighter` damage over
    /// the same moves, and that facet's verbs (which move a button plays). Resolved here and not at seating, so a fighter that
    /// re-wears its character during the match keeps the stage's damage.
    pub fn of(prepared: &PreparedCharacterDefinition, terms: SeatTerms<'_>) -> Self {
        let execution = prepared.ranged_execution;

        let (set, derived) = match terms.action_set {
            Some(kit) => {
                let derived =
                    derive_persona_moveset(kit, execution, prepared.authored_moveset.clone());
                (kit.clone(), derived)
            }
            // The prepared baseline, exactly as the spawn grant writes it.
            None => prepared.kit.baseline(),
        };
        // The stage's scale over the same moves: its damage, the move each
        // button plays, its clocks and knockback, by the one rule
        // (`PreparedCharacterDefinition::scale_moveset`). Resolved here and not
        // at seating, so a fighter that re-wears its character during the match
        // keeps the stage's values.
        let derived = match terms.move_damage {
            Some(scale) => match prepared.scale_moveset(derived.clone(), scale) {
                Ok(scaled) => scaled,
                // Preparation already reported this on the published value
                // (`unresolved_references`). The body keeps its moveset's own
                // values for every move rather than a mix of two games'.
                Err(problems) => {
                    bevy::log::error!(
                        "character '{}' keeps its moveset's own values on this stage: {problems:?}",
                        prepared.id.as_str(),
                    );
                    derived
                }
            },
            None => derived,
        };
        Self {
            identity: IdentityKit::of(set.clone(), derived.clone()),
            moveset: derived,
            action_set: set,
            execution,
        }
    }
}

/// Derive a persona's moves from its action set, given HOW it fires.
///
/// Under `ChargedProjectile` the charge mechanic already owns the ranged press,
/// so the ranged preset contributes no move; under `MovesetVerb` the ranged
/// preset IS the ranged verb. The `authored` contract overlays the derivation
/// ([`overlay_authored_moves`]).
///
/// HOW A BODY FIRES SAYS NOTHING ABOUT HOW IT SOUNDS. A derived move carries the
/// builder's cues on this road and in preparation alike. A character with its
/// own sound family authors it in its moveset, as `player_robot.ron` does.
///
/// `pub` for fixtures: a body's swing is built HERE, at spawn, from its action
/// set, so a harness that mutates `ActionSet.melee` afterwards changes nothing
/// the runtime reads.
pub fn derive_persona_moveset(
    set: &ActionSet,
    execution: RangedExecution,
    authored: Option<MovesetContract>,
) -> MovesetContract {
    let (ranged, special) = match execution {
        RangedExecution::ChargedProjectile => (None, set.special.as_ref()),
        RangedExecution::MovesetVerb => (set.ranged.as_ref(), set.special.as_ref()),
    };
    let derived =
        build_actor_moveset(None, set.melee.as_ref(), ranged, special).unwrap_or_default();
    overlay_authored_moves(derived, authored)
}

/// The host-code action set, derived from a body's `AbilitySet`:
///
/// - `melee = Some(Swipe)` iff `abilities.attack` — with NO windup: the hand the
///   player is holding comes out on the press, unlike a Striker it is meant to
///   read;
/// - `ranged = Some(bolt)` always — the fireball path is itself gated by
///   `projectile`, and there is no separate ability flag for it;
/// - `special = Some(Special("bubble_shield"))` iff `abilities.shield`.
///
/// The resolver emits no request for a capability the body lacks, so effects
/// consumers can read the set as "what this body can actually do right now".
///
/// ⚠ A FIXTURE KIT. No shipped body is built with it: every body wears its
/// character's prepared kit. It stays public because other crates' tests build
/// the from-scratch home body with it; a runtime caller would be a fallback
/// inventing a kit the character never authored.
pub fn default_player_action_set(abilities: ambition_platformer2d_core::AbilitySet) -> ActionSet {
    use ambition_characters::brain::{
        MeleeActionSpec, MoveStyleSpec, RangedActionSpec, SpecialActionSpec, SwipeSpec,
    };
    ActionSet {
        melee: abilities
            .attack
            .then_some(MeleeActionSpec::Swipe(SwipeSpec {
                windup_s: 0.0,
                active_s: 0.10,
                recover_s: 0.18,
                damage: 1,
                reach_px: 36.0,
                half_height_px: ambition_characters::brain::action_set::SWING_HALF_HEIGHT_PX,
                armored: false,
            })),
        ranged: Some(RangedActionSpec::bolt(600.0, 1)),
        move_style: MoveStyleSpec::Walk,
        special: abilities
            .shield
            .then_some(SpecialActionSpec::Special("bubble_shield".to_string())),
    }
}
