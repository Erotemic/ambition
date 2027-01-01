//! Character registration and preparation.
//!
//! [`register_character`] accepts a decomposable authored [`CharacterDefinition`].
//! Preparation validates references and derives partial overrides; finalization folds in
//! catalog defaults once to produce a complete immutable runtime definition. Runtime
//! gameplay therefore does not re-run inheritance or string searches. Derived cue/art
//! dependencies come from the definition rather than parallel hand-maintained lists.

use std::collections::{BTreeMap, BTreeSet};

use crate::actor::definition::{BodySource, CharacterDefinition, Lineage, Vitals};
use ambition_binding::{BindingLedger, BindingReport, Namespace, Resolver};
use ambition_entity_catalog::{HurtboxDoc, MoveEventKind, MovesetContract};

pub use crate::session_cast::{session_cast, ActiveSessionCast, SessionCast};
pub use crate::binding_namespaces::{
    MoveId, PortraitTarget, RangedPayload, SfxCueId, SheetTarget, VerbId, VfxTag,
};

/// What one authored definition OVERRIDES, before the catalog is folded in.
///
/// The output of [`prepare_character`], and the input to finalization — never a
/// runtime value. Every kit field here is an `Option` whose `None` means *the
/// author said nothing*, which is a question and not an answer: the body cannot
/// act on it without also consulting the catalog row.
///
/// # This type is deliberately unnameable outside this module
///
/// Not `pub`, not `pub(crate)`, and that visibility is the entire mechanism. A seated fighter and a
/// worn player wearing the same character disagreed about that character's kit for a day.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
struct PreparedCharacterOverrides {
    id: String,
    display_name: String,
    provider: String,
    lineage: Option<Lineage>,
    sheet: Option<String>,
    portrait: Option<String>,
    body: Option<BodySource>,
    hurtboxes: Option<HurtboxDoc>,
    /// See [`CharacterDefinition::body_rig`]. VALIDATED at preparation: a rig
    /// that does not prepare is reported in `unresolved` and dropped here, so
    /// this holds only a rig that [`BodyRigDefinition::prepare`] accepts. It
    /// has no catalog counterpart.
    ///
    /// Skipped when absent, so a cast with no rig renders the same
    /// [`StagedCharacterOverrides::deterministic_dump`] (and so the same
    /// content identity) it rendered before rigs existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    body_rig: Option<crate::actor::BodyRigDefinition>,
    /// See [`CharacterDefinition::fighter_rig`]. Validated as `body_rig` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    fighter_rig: Option<crate::actor::BodyRigDefinition>,
    vitals: Vitals,
    /// See [`CharacterDefinition::death_traits`]. FOLDED at finalize: this,
    /// else the catalog row's.
    death_traits: Option<crate::actor::CharacterDeathTraits>,
    /// See [`CharacterDefinition::abilities`]. FOLDED at finalize: this, else
    /// the catalog row's grants.
    abilities: Option<ambition_platformer2d_core::AbilitySet>,
    /// See [`CharacterDefinition::locomotion`]. FOLDED with the catalog row's.
    locomotion: Option<crate::actor::CharacterLocomotion>,
    /// See [`CharacterDefinition::contact_damage`]. FOLDED with the catalog row's.
    contact_damage: Option<crate::actor::ContactDamage>,
    /// See [`CharacterDefinition::autonomous_policy`]. Carried as authored; the
    /// NAMED form is RESOLVED at preparation, so nothing downstream ever sees a
    /// name.
    autonomous_policy: Option<crate::actor::AutonomousPolicy>,
    /// See [`CharacterDefinition::ranged_vfx`]. FOLDED with the catalog row's.
    ranged_vfx: Option<String>,
    /// See [`CharacterDefinition::ranged_execution`]. FOLDED with the catalog row's.
    ranged_execution: Option<crate::brain::RangedExecution>,
    /// See [`CharacterDefinition::provoked_profile_ref`]. FOLDED with the
    /// catalog row's, then RESOLVED at finalize.
    provoked_profile_ref: Option<crate::brain::BrainProfileRef>,
    /// See [`CharacterDefinition::practice_target`]. OR-ed with the catalog row's.
    practice_target: bool,
    /// See [`CharacterDefinition::empowered`]. Joined with the catalog row's.
    empowered: crate::actor::Empowerment,
    /// See [`CharacterDefinition::wallet_shield`]. OR-ed with the catalog row's.
    wallet_shield: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    starting_wallet: Option<i32>,
    /// See [`CharacterDefinition::held_item`]. FOLDED with the catalog row's.
    held_item: Option<String>,
    /// See [`CharacterDefinition::dream_seed`]. FOLDED with the catalog row's.
    dream_seed: Option<f32>,
    /// See [`CharacterDefinition::preserves_mirror_symmetry`]. OR-ed with the
    /// catalog row's.
    preserves_mirror_symmetry: bool,
    /// See [`CharacterDefinition::mount`]. FOLDED with the catalog row's.
    mount: Option<crate::actor::CharacterMount>,
    /// See [`CharacterDefinition::unmirrored`]. OR-ed with the catalog row's.
    unmirrored: bool,
    /// See [`CharacterDefinition::carries`]. Code states it; a catalog row
    /// cannot, because a row cannot name a Rust type.
    carries: Vec<ambition_platformer2d_core::CarriedComponent>,
    /// See [`CharacterDefinition::hands`]. FOLDED with the catalog row's.
    hands: Option<crate::actor::CharacterHands>,
    moveset: Option<MovesetContract>,
    /// See [`CharacterDefinition::scaled_moves`].
    scaled_moves: crate::move_damage::ScaledMoves,
    /// See [`CharacterDefinition::fighter_body`].
    fighter_body: Option<crate::smash_fighter::FighterBodyAuthoring>,
    /// The authored action set, carried through preparation unchanged.
    ///
    /// `None` and `Some(empty)` mean different things all the way to the body —
    /// see [`CharacterDefinition::action_set`].
    action_set: Option<crate::brain::ActionSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    techniques: Option<Vec<ambition_entity_catalog::action_scheme::ActionSpec>>,
    /// The authored movement policy, carried through preparation unchanged.
    /// `None` leaves the catalog row in charge.
    motion_model: Option<ambition_platformer2d_core::MotionModelSpec>,
    /// The authored movement feel, carried through preparation unchanged.
    movement_tuning: Option<ambition_platformer2d_core::MovementTuning>,
    /// DERIVED (§4.6): every cue this character can emit, read off its moves.
    /// Sorted, so two peers assemble byte-identical inventories.
    cue_dependencies: BTreeSet<String>,
    /// DERIVED: every vfx tag its moves request.
    vfx_dependencies: BTreeSet<String>,
    /// Namespaces preparation actually RESOLVED, carried on the published value.
    ///
    /// This lived only on the transient [`PreparedCharacter`] and was dropped on
    /// the floor by registration, so once a character was published there was no
    /// way to ask whether its cues had been checked against a real vocabulary or
    /// whether nobody had looked. Those must never read the same — that confusion
    /// is the entire reason the binding boundary exists — and a distinction that
    /// survives only until the value is stored is not a distinction.
    #[serde(skip)]
    checked: Vec<&'static str>,
    /// References a resolver was supplied for and REJECTED, formatted for a reader.
    ///
    /// [`Self::checked`] says a vocabulary was consulted; it says nothing about the
    /// verdict, so a typo'd sheet target read as "verified" — which is how four
    /// shipped characters declared `<name>_spritesheet` (the sheet FILE) instead of
    /// the sheet TARGET and drew placeholders while every check stayed green.
    /// Registration still publishes (a placeholder beats a session that refuses to
    /// boot); carrying the failures onto the published value is what lets a guard
    /// be red about them without making the runtime fatal.
    unresolved: Vec<String>,
}

/// Where a prepared character's fighting kit comes from.
///
/// The one honest answer to "what does this character reach for", decided ONCE
/// at finalization instead of re-decided by each construction path. Both
/// variants resolve to one [`Self::baseline`]; the variant is provenance —
/// whether an action set was authored — not a decision left to a body.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum PreparedKit {
    /// Content decided: this action set, these moves.
    ///
    /// The moveset is never `None` here. An authored one wins; otherwise it is
    /// DERIVED from the winning action set, which is what a body that authored
    /// capabilities and no explicit timeline needs in order to swing at all.
    Authored {
        action_set: crate::brain::ActionSet,
        moveset: MovesetContract,
    },
    /// No action set was authored: the body wears a peaceful set and exactly
    /// the moves the character authored, already filtered for who owns the
    /// ranged press under its `ranged_execution`.
    Unauthored {
        authored_moveset: Option<MovesetContract>,
    },
}

/// Everything construction needs to build this character's body, gathered
/// once so a constructor never has to rediscover what a character is.
///
///  presentation and authoring metadata are deliberately absent (sheet,
/// portrait, voice, cue/vfx dependency inventories, the checked/unresolved
/// report). They belong to a prepared definition and not to a body, and a
/// constructor that could see them would eventually read one.
/// The catalog tags that make a body a machine. No character ID appears
/// here: a body is a machine because its catalog row SAYS so, which is what
/// keeps a second provider's robot working without teaching the engine its
/// name.
pub const MECHANICAL_BODY_TAGS: [&str; 4] = ["robot", "automaton", "mechanical", "synthetic"];

#[derive(Clone, Copy, Debug)]
pub struct CharacterBodyBlueprint<'a> {
    pub character_id: &'a str,
    pub display_name: &'a str,
    /// The pool this body spawns with. Resolved rather than borrowed as
    /// `Vitals`, because a MATCH may legitimately overrule it (a seat's pool is
    /// the match's business) and an overridable field is honest about that where
    /// a borrowed authored value would not be.
    pub max_health: i32,
    ///  not `Option` — this is what completeness MEANS. A body that cannot
    /// say how it moves is not a body, and the whole point of
    /// [`PreparedCharacterDefinition::body_blueprint`] is that the question is
    /// answered once, at the boundary, rather than by every reader unwrapping.
    pub locomotion: crate::actor::CharacterLocomotion,
    pub contact_damage: Option<crate::actor::ContactDamage>,
    pub dream_seed: Option<f32>,
    /// Do this character's autonomous twins share one cognitive stream? See
    /// [`CharacterDefinition::preserves_mirror_symmetry`].
    ///
    ///  carried on the blueprint rather than looked up later, for the reason
    /// this whole type exists: the brain is chosen at construction on three
    /// separate roads (a seat, a room spawn, a rewind rebuild), and a fact one
    /// road reads from a registry the others cannot reach is a fact that goes
    /// missing on two of them.
    pub preserves_mirror_symmetry: bool,
    pub practice_target: bool,
    pub autonomous_profile: Option<crate::brain::BrainProfile>,
    pub mount: Option<&'a crate::actor::CharacterMount>,
    pub held_item: Option<&'a str>,
    pub death_traits: Option<&'a crate::actor::CharacterDeathTraits>,
    /// [`crate::actor::definition::Vitals::knockback_weight`]: `None` leaves the
    /// constructor's reference weight.
    pub knockback_weight: Option<f32>,
    /// [`crate::actor::definition::Vitals::poise`]: the armor this body holds
    /// while no move's window grants one.
    pub resting_armor: crate::actor::ArmorPolicy,
    /// [`PreparedCharacterDefinition::actor_abilities`]: resolved, so a
    /// constructor has no default to reach for.
    pub abilities: ambition_platformer2d_core::AbilitySet,
    /// [`PreparedCharacterDefinition::actor_footwork`].
    pub footwork: ambition_platformer2d_core::ActorFootwork,
    /// What this body's ranged verb LOOKS like. See
    /// [`CharacterDefinition::ranged_vfx`].
    pub ranged_vfx: Option<&'a str>,
    /// ⛔⛤ **WHERE THIS BODY'S GEOMETRY COMES FROM, CARRIED INTO CONSTRUCTION —
    /// ADDED 2026-09-21.** This type says it holds *"everything construction
    /// needs to build this character's body"* and did not hold the one field
    /// that says how big the body IS. So construction re-derived the size from
    /// the catalog/sheet join while the later grant installed `SpritePosedBody`
    /// from THIS value — two derivations of one authored scale, and they
    /// disagree: for Mary-O's Solid Snake the seed said 108x48 (the catalog's
    /// default `Standard` standing height) and the sheet said 21.3x9.5.
    pub body: Option<&'a crate::actor::definition::BodySource>,
    pub environmental_profile: ambition_platformer2d_core::frame::EnvironmentalProfile,
    /// The sheet target [`Self::body`] is resolved against. Carried beside it
    /// because `BodySource::SpriteAuthored` names a SCALE and the sheet names
    /// the rectangles that scale applies to — neither answers alone. This crate
    /// cannot see `ambition_sprite_sheet`, so it hands both declarations to
    /// construction rather than resolving them here.
    pub sheet: Option<&'a str>,
    /// [`PreparedCharacterDefinition::sheet_sizing`].
    pub sheet_sizing: Option<SheetSizing>,
    /// [`PreparedCharacterDefinition::mechanical`].
    pub mechanical: bool,
}

/// Why this character cannot build a body on its own, named rather than
/// counted.
///
///  this replaces `is_complete_body -> bool`.
///
/// Naming the facts costs one struct and buys the diagnostic: "goblin is not
/// character-complete: locomotion" is a sentence somebody can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingCharacterFacts {
    pub character_id: String,
    /// The absent facts, in a stable order.
    pub missing: Vec<&'static str>,
}

impl std::fmt::Display for MissingCharacterFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "character `{}` cannot build a body on its own; it has not authored: {}",
            self.character_id,
            self.missing.join(", ")
        )
    }
}

impl PreparedCharacterDefinition {
    /// Return the body blueprint only when every fact required by
    /// character-first construction is authored.
    ///
    /// Required construction facts belong in this checklist. Missing facts are
    /// reported explicitly so callers can choose their compatibility path rather
    /// than treating a character id alone as sufficient.
    pub fn body_blueprint(&self) -> Result<CharacterBodyBlueprint<'_>, MissingCharacterFacts> {
        let mut missing = Vec::new();
        if self.locomotion.is_none() {
            missing.push("locomotion");
        }
        if !missing.is_empty() {
            return Err(MissingCharacterFacts {
                character_id: self.id.as_str().to_string(),
                missing,
            });
        }
        Ok(self.blueprint_with_locomotion(self.locomotion.expect("checked above")))
    }

    /// The blueprint a MATCH SEAT builds, with the stage supplying anything
    /// the character has not stated.
    ///
    ///  this is the one legitimate caller of a default top speed, and it is
    /// separated from [`Self::body_blueprint`] so it cannot be reached by
    /// accident. A stage has to give a body that never said how fast it is
    /// SOMETHING or it stands still on the platform; a ROOM must not, because
    /// there the honest answer is that the character is not migrated yet and the
    /// archetype road still owns it.
    pub fn seat_blueprint(&self, fallback_run_speed: f32) -> CharacterBodyBlueprint<'_> {
        self.blueprint_with_locomotion(self.locomotion.unwrap_or(
            crate::actor::CharacterLocomotion {
                run_speed: fallback_run_speed,
                ..Default::default()
            },
        ))
    }

    /// The blueprint of a ROLE that states its own locomotion over the
    /// character's other facts: a boss, which floats and steers by commanding
    /// an exact velocity whatever its character walks at elsewhere. The role
    /// is an override stated before construction, so no body is built and
    /// then repaired.
    pub fn role_blueprint(&self, locomotion: crate::actor::CharacterLocomotion) -> CharacterBodyBlueprint<'_> {
        self.blueprint_with_locomotion(locomotion)
    }

    fn blueprint_with_locomotion(
        &self,
        locomotion: crate::actor::CharacterLocomotion,
    ) -> CharacterBodyBlueprint<'_> {
        CharacterBodyBlueprint {
            locomotion,
            character_id: self.id.as_str(),
            display_name: &self.display_name,
            //  the ONE default for a body no authority describes, shared with
            // the peaceful-NPC seed. It was `1` here and `1` there and `4` inside
            // generic provocation, which is how "being hit changes your HP pool"
            // got to look reasonable. See `DEFAULT_UNAUTHORED_BODY_HEALTH`.
            max_health: self
                .vitals
                .max_health
                .unwrap_or(crate::actor::DEFAULT_UNAUTHORED_BODY_HEALTH),
            contact_damage: self.contact_damage,
            dream_seed: self.dream_seed,
            preserves_mirror_symmetry: self.preserves_mirror_symmetry,
            practice_target: self.practice_target,
            autonomous_profile: self.autonomous_profile,
            mount: self.mount.as_ref(),
            held_item: self.held_item.as_deref(),
            death_traits: self.death_traits.as_ref(),
            knockback_weight: self.vitals.knockback_weight,
            resting_armor: self.vitals.resting_armor(),
            abilities: self.actor_abilities,
            footwork: self.actor_footwork,
            ranged_vfx: self.ranged_vfx.as_deref(),
            body: self.body.as_ref(),
            environmental_profile: self.environmental_profile,
            sheet: self.sheet.as_deref(),
            sheet_sizing: self.sheet_sizing,
            mechanical: self.mechanical,
        }
    }
}

impl PreparedKit {
    /// The action set content decided on, or `None` when only a body can say.
    pub fn action_set(&self) -> Option<&crate::brain::ActionSet> {
        match self {
            Self::Authored { action_set, .. } => Some(action_set),
            Self::Unauthored { .. } => None,
        }
    }

    /// Whether the kit has an attack: a verb of its action set, or a move
    /// that is bound to one.
    fn can_hurt(&self) -> bool {
        let (actions, moveset) = self.baseline();
        actions.can_attack() || actions.special.is_some() || !moveset.verbs.is_empty()
    }

    /// The kit a body wearing this character starts from — the ONE answer the
    /// spawn grant and the persona derive both consume.
    pub fn baseline(&self) -> (crate::brain::ActionSet, MovesetContract) {
        match self {
            Self::Authored {
                action_set,
                moveset,
            } => (action_set.clone(), moveset.clone()),
            Self::Unauthored { authored_moveset } => (
                crate::brain::ActionSet::peaceful(),
                authored_moveset.clone().unwrap_or_default(),
            ),
        }
    }

    /// The moves this character carries, when it carries any.
    pub fn projectable_moveset(&self) -> Option<&MovesetContract> {
        match self {
            Self::Authored { moveset, .. } => Some(moveset),
            Self::Unauthored { authored_moveset } => authored_moveset.as_ref(),
        }
    }
}

/// One authored fact the admission pass refuses, and whose definition it
/// therefore may not publish: an effect this composition cannot support, a
/// reference it cannot resolve, or a technique flow the interpreter cannot run.
///
/// ⚠ `character` is what makes REFUSAL possible rather than merely reportable:
/// the fold withholds exactly the definitions named here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionRefusal {
    /// The prepared character whose moveset carries the effect.
    pub character: String,
    /// The full human-readable refusal, naming move, site and cause.
    pub detail: String,
}

/// Everything in `prepared` that admission refuses: every authored effect
/// `installed` will not support, and every structurally invalid technique flow.
///
/// ⛔⛔ **A FLOW THE INTERPRETER CANNOT RUN IS REFUSED HERE, NOT REPORTED.** This
/// used to be reported by `prepare_character` and published anyway, so a
/// `PreparedCharacterDefinition` could carry a flow with an edge past the end of
/// its node list, a `Wait` that never expires, a cycle, or a node nothing
/// reaches, and `#[non_exhaustive]` on the type only stopped OTHER crates
/// building such a value, not the authorized road publishing one. The structural
/// rules of `TechniqueFlow::problems` are what the interpreter relies on (its
/// step guard is "an invariant failure: report and cancel", not a handled case),
/// so a value that claims to be prepared must have passed them.
///
/// ⭐ The three admission sites (the boot barrier's fixpoint, a revision, a
/// revision over a candidate catalog) all call this one function, so the policy
/// follows each road's unit: the barrier withholds the CHARACTER, a revision is
/// refused whole. Authored data stays permissive (a flow deserializes whatever
/// it says, and the refusal carries every problem, so an author sees them all);
/// the admitted registry does not.
///
/// ⛔⛔ **`TechniqueSupport::admit` HAD NO PRODUCTION CALLER OVER AUTHORED
/// EFFECTS, AND NEITHER DID `MoveSpec::effect_refs`.** Both halves existed since
/// A11a/A11b and nothing joined them, so a misspelled `smash.teleprot` matched
/// no handler, fell out of every consumer, and surfaced as a `warn!` in the
/// middle of a fight on a move that plays and does nothing. This is the join.
///
/// ⭐ `effect_refs` is the exhaustive visitor — it destructures without `..` at
/// every level, so a fifth effect site is a compile error rather than a silent
/// gap.
///
/// ⚠ `kit`'s moveset, NOT `authored_moveset`: the kit always carries one
/// (derived from the action set when the character authored no timelines), so
/// this is the full set of effects a body wearing that character can reach.
pub fn admission_refusals(
    installed: &ambition_entity_catalog::TechniqueSupport,
    prepared: &PreparedCharacterRegistry,
    held_items: &crate::held_items::HeldItemCatalog,
) -> Vec<AdmissionRefusal> {
    let mut refusals: Vec<AdmissionRefusal> = Vec::new();
    for (id, definition) in prepared.iter() {
        let Some(moveset) = definition.kit.projectable_moveset() else {
            continue;
        };
        for mv in &moveset.moves {
            if let Some(flow) = mv.flow.as_ref() {
                for problem in flow.problems() {
                    refusals.push(AdmissionRefusal {
                        character: id.to_string(),
                        detail: format!("{id} / {} / flow: {problem}", mv.id),
                    });
                }
            }
            for problem in mv.beats.iter().flat_map(|beats| beats.problems(mv.duration_s)) {
                refusals.push(AdmissionRefusal {
                    character: id.to_string(),
                    detail: format!("{id} / {} / beats: {problem}", mv.id),
                });
            }
            for (site, effect) in mv.effect_refs() {
                // ⭐ THE SITE TRAVELS WITH THE EFFECT. `effect_refs` went to the
                // trouble of labelling every reference and this call discarded
                // it, so a technique authored somewhere its handler never reads
                // passed validation and answered nothing at runtime.
                if let Err(refusal) = installed.admit_at(Some(&site), effect) {
                    refusals.push(AdmissionRefusal {
                        character: id.to_string(),
                        detail: format!("{id} / {} / {site:?}: {refusal}", mv.id),
                    });
                    // The key is not supported, so its params were never a
                    // contract; asking what they NAME would report one defect
                    // as two.
                    continue;
                }
                // ⛔⛔ **THE NESTED REFERENCE, CHECKED WHERE THE CAST IS KNOWN.**
                // `SummonRideParams::character_id` names another authored
                // definition, and nothing checked it until FIRE TIME —
                // `preflight_planned_bodies` logs "summon batch rejected before
                // mutation" and returns, so the move plays, the rider mounts
                // nothing, and the only evidence is a log line during a fight.
                //
                // ⭐ THE OFFER SAYS WHAT IT NAMES, so this loop never learns a
                // technique's name. Matching on `smash.summon_ride` here would
                // be the service locator the owner document forbids.
                let Some(offer) = installed.offer(&effect.key) else {
                    continue;
                };
                // The held items the effect names, against the catalog that
                // answers them when the move fires.
                for named in offer.references.held_items(effect) {
                    if held_items.get(&named).is_none() {
                        refusals.push(AdmissionRefusal {
                            character: id.to_string(),
                            detail: format!(
                                "{id} / {} / {site:?}: effect '{}' names held item \
                                 '{named}', which no registered held item answers \
                                 to — the object it drops could not be picked up",
                                mv.id, effect.key
                            ),
                        });
                    }
                }
                for nested in offer.references.effects(effect) {
                    if let Err(refusal) = installed.admit_at(None, &nested) {
                        refusals.push(AdmissionRefusal {
                            character: id.to_string(),
                            detail: format!(
                                "{id} / {} / {site:?}: effect '{}' answers with '{}': {refusal}",
                                mv.id, effect.key, nested.key
                            ),
                        });
                    }
                }
                for named in offer.references.characters(effect) {
                    if prepared.get(&named).is_none() {
                        refusals.push(AdmissionRefusal {
                            character: id.to_string(),
                            detail: format!(
                                "{id} / {} / {site:?}: effect '{}' names character \
                                 '{named}', which this composition prepared no \
                                 definition for",
                                mv.id, effect.key
                            ),
                        });
                    }
                }
            }
        }
    }
    refusals
}

// ─────────────────────────────────────────────────────────────────────────────
// A11c — THE LATER CAST CHANGE, AS AN EXPLICIT TRANSACTION.
//
// ⛔⛔ **THERE WAS NO PRODUCTION REPUBLICATION ROAD AT ALL, AND THAT IS WHY AN
// ACCEPTANCE ROW COULD NOT BE WRITTEN.** `PreparedCharacterRegistry` has exactly
// one production writer — the barrier, guarded to run once — and
// `stage_authored_character` PANICS after it closes, pointing at a design note
// in a directory that has since been deleted. So "a rejected edit leaves the
// active generation unchanged" was untestable: nothing could produce a second
// generation to leave unchanged. Three attempts at that fixture stopped on
// different obstacles, and this is the prerequisite all three were missing.
//
// ⭐ THE PANIC'S OWN SENTENCE IS THE DESIGN: *"A later cast change is a separate
// explicit transaction."* Not a second road into the barrier — a revision that
// is staged, admitted, and then activated at a boundary the session chooses.
// ─────────────────────────────────────────────────────────────────────────────

/// Edits staged for a LATER cast, after the preparation barrier closed.
#[derive(bevy::prelude::Resource, Default)]
pub struct StagedCastRevision {
    by_id: BTreeMap<ambition_entity_catalog::CharacterId, StagedCharacter>,
    /// The held items of the generation this cast belongs to, when it changes
    /// them: a move can name an item that the same edit adds. `None`: the App's.
    pub held_items: Option<crate::held_items::HeldItemCatalog>,
}

// ⚠ `cfg(test)` ALONE, unlike every other `test-support` item in this file.
// Those are `pub` and exist for other crates' fixtures; this one is
// `pub(crate)`, so the feature can never make it reachable from outside. Under
// `test-support` WITHOUT `test` — which is what `--workspace` feature
// unification produces — it compiled with its only caller excluded and went
// dead, and `-D warnings` is red on that while `cargo test -p` cannot see it.
#[cfg(test)]
impl StagedCastRevision {
    /// Stage a prepared contribution directly, for a fixture that does not have
    /// an `App` to hand.
    pub(crate) fn insert_for_test(
        &mut self,
        id: ambition_entity_catalog::CharacterId,
        staged: StagedCharacter,
    ) {
        self.by_id.insert(id, staged);
    }
}

/// What an activation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionOutcome {
    /// Nothing was staged; the active cast is untouched.
    NothingStaged,
    /// The revision was admitted and published under a new generation.
    Activated {
        generation: CharacterCatalogGeneration,
        /// How many definitions the edit replaced or added.
        changed: usize,
    },
    /// The revision was refused. **The active registry and its generation are
    /// unchanged** — the last-good cast is still the published one.
    Refused { refusals: Vec<AdmissionRefusal> },
    /// Every staged definition is byte-for-byte what the live cast was built
    /// from, so nothing was published and **the generation did not move**.
    ///
    /// ⭐⭐ **A NO-OP IS NOT AN ACTIVATION, AND A RELOAD LOOP MAKES THAT MATTER**
    /// (fast-iteration I3a's *"no-op identity"*). A file watcher fires on a
    /// SAVE, not on a CHANGE: touch a file, re-run a formatter, save with no
    /// edit, and the same bytes arrive again. Publishing them would bump
    /// `CharacterCatalogGeneration`, and a generation is what every staleness
    /// check in the session keys on — so an idle editor would invalidate live
    /// bodies, cached plans and rollback diagnoses for no reason.
    ///
    /// ⚠ IT IS A CLAIM ABOUT THE SOURCE, NOT THE FOLD. The catalog and brain
    /// profiles are folded in at activation, so a catalog that moved underneath
    /// could make identical sources produce a different registry. That is a
    /// different transaction on a different road; this says only *"this revision
    /// proposes nothing new"*.
    Unchanged {
        generation: CharacterCatalogGeneration,
    },
}

/// Stage a character edit for a later explicit activation.
///
/// ⚠ THIS DOES NOT PUBLISH. It contributes to the next revision; nothing sees
/// the edit until [`activate_staged_revision`] runs at a boundary the session
/// chooses. That is the whole difference between this and
/// `stage_authored_character`, which contributes to a cast that has not been
/// built yet.
pub fn stage_character_revision(
    app: &mut bevy::app::App,
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> Result<(), CharacterRegistrationError> {
    stage_character_revision_in(app.world_mut(), definition, bindings)
}

/// [`stage_character_revision`] for a caller that holds a `World` (a reload).
pub fn stage_character_revision_in(
    world: &mut bevy::ecs::world::World,
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> Result<(), CharacterRegistrationError> {
    world.get_resource_or_insert_with(StagedCastRevision::default).stage(definition, bindings)
}

impl StagedCastRevision {
    /// Stage one character edit in this revision. A reload preparing a
    /// revision of its own stages into a value it holds, so admitting it
    /// ([`admit_revision_with_catalog`]) consumes no other caller's edits.
    pub fn stage(
        &mut self,
        definition: CharacterDefinition,
        bindings: &CharacterBindings,
    ) -> Result<(), CharacterRegistrationError> {
        if definition.id.as_str().trim().is_empty() {
            return Err(CharacterRegistrationError::BlankId);
        }
        let staged = prepare_for_registration(definition, bindings).staged;
        self.by_id.insert(ambition_entity_catalog::CharacterId::new(staged.id()), staged);
        Ok(())
    }
}

/// Activate the staged revision, or refuse it and keep the last-good cast.
///
/// ⛔⛔ **A REFUSED REVISION CHANGES NOTHING, and that is a different rule from
/// initial activation.** At the barrier there IS no last-good, so a refused
/// definition is withheld and the rest of the cast still publishes
/// (`admit_and_finalize_cast`). A revision is a TRANSACTION over a cast that
/// is already live: applying half of it would leave the session in a state no
/// author asked for, so the whole edit is refused and the previous registry —
/// generation included — remains the published one. That is the
/// last-good-prepared-definition retention the packet requires.
///
/// ⚠ AND IT IS NOT LAST-GOOD-WORLD RETENTION. Nothing here rolls back anything
/// a body already did with the previous definitions; the packet is explicit that
/// arbitrary world retention after a destructive native failure is NOT required.
pub fn activate_staged_revision(
    world: &mut bevy::ecs::world::World,
    // ⛔ The composition's support table, and an EMPTY one is a legitimate value
    // meaning "this host installs nothing" — not a reason to skip admission. See
    // `admit_and_finalize_cast`.
    support: &ambition_entity_catalog::TechniqueSupport,
) -> RevisionOutcome {
    let admission = take_admitted_revision(world, support);
    match admission {
        RevisionAdmission::NothingStaged => RevisionOutcome::NothingStaged,
        RevisionAdmission::Unchanged { generation } => RevisionOutcome::Unchanged { generation },
        RevisionAdmission::Refused { refusals, previous } => {
            bevy::prelude::error!(
                "a staged cast revision was REFUSED and the previous cast is still \
                 active ({previous}); {} admission refusal(s):\n    {}",
                refusals.len(),
                refusals
                    .iter()
                    .map(|refusal| refusal.detail.as_str())
                    .collect::<Vec<_>>()
                    .join("\n    ")
            );
            world.insert_resource(AuthoredAdmissionRefusals(refusals.clone()));
            RevisionOutcome::Refused { refusals }
        }
        RevisionAdmission::Admitted(admitted) => publish_admitted_revision(world, admitted),
    }
}

/// Admit the staged revision AND SPEND IT, handing the verdict to the caller.
///
/// ⭐⭐ **THIS IS HOW A CALLER KEEPS THE ADMITTED VALUE INSTEAD OF RE-ASKING FOR
/// IT.** [`admit_staged_revision`] deliberately mutates nothing, which means it
/// also leaves the edits staged for whoever activates next. A coordinator that
/// wants to hold an [`AdmittedRevision`] across a lifecycle boundary must take
/// them out of the world at the same moment, or a second publication in between
/// silently ABSORBS the edit — measured 2026-09-11: a reload's staged revision
/// was drained by an unrelated publication and the reload's own boundary then
/// found `NothingStaged` and published nothing.
///
/// ⛔⛤ **THE TRANSACTION IS SPENT ON EVERY VERDICT BUT `NothingStaged`.** A
/// refused or stale revision that stayed staged would be retried against an even
/// newer base on the next activation — the same defect one tick later, and now
/// invisible because nobody staged it. That rule lives HERE, once:
/// [`activate_staged_revision`] used to spell it out itself, which made this
/// function impossible to add without a second copy of it.
pub fn take_admitted_revision(
    world: &mut bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
) -> RevisionAdmission {
    let admission = admit_staged_revision(world, support);
    if !matches!(admission, RevisionAdmission::NothingStaged) {
        if let Some(mut revision) = world.get_resource_mut::<StagedCastRevision>() {
            *revision = StagedCastRevision::default();
        }
    }
    admission
}

/// A cast revision, hydrated and ADMITTED, and not yet published.
///
/// ⭐⭐ **THE VALUE I3a ASKS FOR BY NAME** — *"factor candidate
/// construction/validation from the current character activation function;
/// return a prepared candidate without publishing it"*. Holding one means every
/// question that can refuse ordinary authored content has already been asked and
/// answered YES.
///
/// ⛔ CONSTRUCTING ONE MUTATES NOTHING. Not the registry, not the source, not the
/// staged transaction, not an epoch. A caller may therefore ask *"would this
/// publish?"* without having to undo anything when the answer is no — which is
/// what lets a reload REFUSE at request time instead of discovering invalidity
/// at a commit boundary.
pub struct AdmittedRevision {
    candidate: PreparedCharacterRegistry,
    staged: Vec<StagedCharacter>,
    previous: CharacterCatalogGeneration,
    /// The catalog this revision publishes with the cast, when it changes the
    /// catalog. See [`admit_staged_revision_with_catalog`].
    catalog: Option<CandidateCatalog>,
}

/// A character catalog a revision publishes with its cast: the provider
/// registry with the candidate fragment in it, and what that assembles.
#[derive(Clone, Debug)]
pub struct CandidateCatalog {
    pub registry: crate::actor::character_catalog::CharacterCatalogRegistry,
    pub assembled: crate::actor::character_catalog::AssembledCharacterCatalog,
    /// The characters this catalog stops building: their authored definitions
    /// leave the cast and the stored source with this revision. Named by the
    /// provider that builds them, because only it knows which rows it builds.
    /// Empty when the catalog retires nobody.
    pub retired: Vec<ambition_entity_catalog::CharacterId>,
}

impl AdmittedRevision {
    /// The candidate cast itself, BEFORE publication.
    ///
    /// ⛔⛤ **THE VALUE A PREPARATION MUST BUILD FROM, AND THE REASON IT WAS
    /// UNREACHABLE IS THE REASON THE DEFECT EXISTED.** `candidate` was private,
    /// so the only way to obtain the N+1 cast was to publish it — and the whole
    /// point of holding an `AdmittedRevision` is NOT publishing it yet. A
    /// preparation running inside the transaction therefore read the App's
    /// published registry, which is still N, and froze the last-good cast into a
    /// session whose identity names N+1.
    ///
    /// ⚠ **BORROWED, NOT TAKEN.** The commit boundary still consumes `self` to
    /// publish. A reader that could take the candidate out could leave the
    /// transaction with nothing to commit.
    pub fn candidate(&self) -> &PreparedCharacterRegistry {
        &self.candidate
    }

    /// The catalog this revision publishes with its cast, BEFORE publication,
    /// or `None` when it changes no catalog. The cast is a projection of this
    /// catalog, and construction reads both (a catalog tag decides a body's
    /// hurt material; a placement names a brain profile), so a preparation
    /// that reads the candidate cast reads this beside it.
    pub fn candidate_catalog(&self) -> Option<&CandidateCatalog> {
        self.catalog.as_ref()
    }

    /// How many definitions this revision replaces.
    pub fn changed(&self) -> usize {
        self.staged.len()
    }

    /// The generation it was admitted against.
    pub fn previous(&self) -> CharacterCatalogGeneration {
        self.previous
    }
}

/// What asking *"would the staged revision publish?"* answers.
///
/// ⚠ EVERY VARIANT BUT `Admitted` IS A REFUSAL THE COMMIT PATH MUST NEVER HAVE
/// TO MAKE. A publication boundary that can still discover ordinary authored
/// invalidity is a half-transaction waiting to happen: the engine's half commits
/// and the cast's does not.
pub enum RevisionAdmission {
    NothingStaged,
    Unchanged {
        generation: CharacterCatalogGeneration,
    },
    Refused {
        refusals: Vec<AdmissionRefusal>,
        previous: CharacterCatalogGeneration,
    },
    Admitted(AdmittedRevision),
}

/// A character a live body wears that `candidate` no longer prepares: the
/// body would keep a kit from the old generation beside the new cast (Q103).
/// The generation is refused instead.
fn worn_ids_dropped_by(
    world: &bevy::ecs::world::World,
    candidate: &PreparedCharacterRegistry,
) -> Vec<AdmissionRefusal> {
    let Some(active) = world.get_resource::<PreparedCharacterRegistry>() else {
        return Vec::new();
    };
    let Some(mut forms) = world.try_query::<&crate::actor::worn::CharacterForm>() else {
        return Vec::new();
    };
    // Dropped, not merely absent: a body the active generation did not prepare
    // either (an unprepared starting id) is session admission's question.
    let dropped: BTreeSet<&str> = forms
        .iter(world)
        .map(|form| form.id())
        .filter(|id| active.get(id).is_some() && candidate.get(id).is_none())
        .collect();
    dropped
        .into_iter()
        .map(|id| AdmissionRefusal {
            character: id.to_string(),
            detail: format!("{id}: a live body wears it, and this generation does not prepare it"),
        })
        .collect()
}

/// Hydrate and admit the staged revision WITHOUT publishing or spending it.
///
/// ⛔ `&World`, not `&mut World`, and that signature is the contract: the
/// compiler refuses a version of this that mutates.
pub fn admit_staged_revision(
    world: &bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
) -> RevisionAdmission {
    let staged: Vec<StagedCharacter> = match world.get_resource::<StagedCastRevision>() {
        Some(revision) if !revision.by_id.is_empty() => {
            revision.by_id.values().cloned().collect()
        }
        _ => return RevisionAdmission::NothingStaged,
    };
    let Some(active) = world.get_resource::<PreparedCharacterRegistry>() else {
        // No cast has been published, so there is nothing to revise and nothing
        // to protect; the barrier has not run.
        return RevisionAdmission::NothingStaged;
    };
    let previous = active.generation();

    // ⛔⛔ **THERE IS NO CAST-LEVEL STALENESS CHECK HERE, AND ITS REMOVAL IS
    // THE POINT** (see queue.md's two-base-clocks row). The fact *"which
    // generation was this prepared against"* has ONE recorder:
    // `CandidateGeneration.base`, in pack-fingerprint units, refused by
    // `admit_candidate` before anything is staged. A second recorder in
    // cast-generation units could only ever agree with it — MEASURED
    // 2026-09-12: exactly two production writers of `PreparedCharacterRegistry`
    // (the boot barrier and this transaction's own commit, which also installs
    // the selection), so the cast cannot move without the pack.
    //
    // ⛔⛤ AND IT COULD NOT REFUSE ANYWAY. The stamp was read out of the live
    // world one line before it was compared, in the same synchronous call, so
    // it always equalled what it was checked against. The parameter that was
    // added to fix that was then fed from the live world by its only caller.
    // **A knob nobody supplies honestly is worse than no knob**, because it
    // reads as protection.

    // ⭐⭐ **A REVISION THAT PROPOSES NOTHING NEW DOES NOT MOVE THE GENERATION**
    // (fast-iteration I3a, "no-op identity"). Asked of the SOURCE the live
    // registry is a fold of, not of the fold: two folds can coincide while the
    // authored values differ, and the source is the authority.
    //
    // ⛔ BEFORE THE ADMISSION GATE AND BEFORE THE FOLD, deliberately. A no-op is
    // by definition content that is already live and already admitted, so
    // re-admitting it would be work; and a fold that ran would produce a
    // candidate identical to the published one, which is a clone of the whole
    // cast for nothing. A watcher firing on every SAVE is the ordinary case.
    if let Some(overrides) = world.get_resource::<StagedCharacterOverrides>() {
        let nothing_new = staged.iter().all(|character| {
            overrides
                .by_id
                .get(&ambition_entity_catalog::CharacterId::new(character.id()))
                == Some(character)
        });
        if nothing_new {
            return RevisionAdmission::Unchanged {
                generation: previous,
            };
        }
    }

    let mut authorities = CastAuthorities::from_world(world);
    if let Some(held_items) = world.get_resource::<StagedCastRevision>().and_then(|revision| revision.held_items.as_ref()) {
        authorities.held_items = held_items.clone();
    }

    // The candidate: the live cast with the edits folded over it. Built as a
    // separate value so a refusal cannot have touched the published one.
    let mut candidate = active.clone();
    for character in &staged {
        candidate.insert(finalize_character(character.inner.clone(), &authorities));
    }

    // ⚠ ADMITTED AGAINST THE WHOLE CANDIDATE, not against the edit alone: a
    // summon in an edited move may name a character the edit did not touch, and
    // an edit may REMOVE the definition some untouched move was naming.
    let mut refusals = admission_refusals(support, &candidate, &authorities.held_items);
    refusals.extend(worn_ids_dropped_by(world, &candidate));
    if !refusals.is_empty() {
        return RevisionAdmission::Refused { refusals, previous };
    }
    RevisionAdmission::Admitted(AdmittedRevision {
        candidate,
        staged,
        previous,
        catalog: None,
    })
}

/// [`admit_staged_revision`] against a CANDIDATE catalog: the revision a
/// catalog edit makes. Nothing is mutated.
///
/// ⛔ THE WHOLE CAST IS FOLDED AGAIN, not only the staged characters. A
/// catalog row feeds the fold of its character (and its provider's
/// declarations feed every character of that provider), so folding only the
/// edited definitions over the live registry would leave every other character
/// at the old catalog's values under the new catalog. The cast is the authored
/// source with the staged edits in it, plus a bare definition for each row of
/// the candidate catalog nobody authored — what the barrier folds
/// (`cast_with_catalog_rows`).
pub fn admit_staged_revision_with_catalog(
    world: &bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
    catalog: &CandidateCatalog,
) -> RevisionAdmission {
    let none = StagedCastRevision::default();
    let revision = world.get_resource::<StagedCastRevision>().unwrap_or(&none);
    admit_revision_with_catalog(world, support, catalog, revision)
}

/// [`admit_staged_revision_with_catalog`] of a revision the caller holds,
/// not the world's staged one: it reads the world and changes nothing, so a
/// reload can admit its cast before it decides to publish anything.
pub fn admit_revision_with_catalog(
    world: &bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
    catalog: &CandidateCatalog,
    revision: &StagedCastRevision,
) -> RevisionAdmission {
    use crate::actor::character_catalog as cc;
    let Some(overrides) = world.get_resource::<StagedCharacterOverrides>() else {
        return RevisionAdmission::NothingStaged;
    };
    let Some(active) = world.get_resource::<PreparedCharacterRegistry>() else {
        return RevisionAdmission::NothingStaged;
    };
    let previous = active.generation();
    let staged: Vec<StagedCharacter> = revision.by_id.values().cloned().collect();
    let assembled = &catalog.assembled;
    let same_authorities = world.get_resource::<cc::CharacterCatalog>() == Some(&assembled.catalog)
        && world.get_resource::<cc::BrainProfileRegistry>() == Some(&assembled.brain_profiles)
        && world.get_resource::<cc::ProviderDeclarations>() == Some(&assembled.declarations);
    let same_source = staged.iter().all(|character| {
        overrides.by_id.get(&ambition_entity_catalog::CharacterId::new(character.id())) == Some(character)
    });
    if same_authorities && same_source {
        return RevisionAdmission::Unchanged {
            generation: previous,
        };
    }
    let authorities = CastAuthorities {
        catalog: Some(assembled.catalog.clone()),
        profiles: Some(assembled.brain_profiles.clone()),
        declarations: Some(assembled.declarations.clone()),
        held_items: revision.held_items.as_ref().unwrap_or(crate::held_items::held_items(world)).clone(),
    };
    let mut authored = overrides.by_id.clone();
    for character in &staged {
        authored.insert(ambition_entity_catalog::CharacterId::new(character.id()), character.clone());
    }
    // A retired character leaves the fold. Without this its authored
    // definition would stay in the cast under a catalog that no longer builds it.
    for id in &catalog.retired {
        authored.remove(id);
    }
    let candidate = finalize_cast(
        cast_with_catalog_rows(authored, Some(&assembled.catalog)),
        &authorities,
        previous,
    );
    let mut refusals = admission_refusals(support, &candidate, &authorities.held_items);
    refusals.extend(worn_ids_dropped_by(world, &candidate));
    if !refusals.is_empty() {
        return RevisionAdmission::Refused { refusals, previous };
    }
    RevisionAdmission::Admitted(AdmittedRevision {
        candidate,
        staged,
        previous,
        catalog: Some(catalog.clone()),
    })
}

/// [`take_admitted_revision`] against a candidate catalog.
pub fn take_admitted_revision_with_catalog(
    world: &mut bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
    catalog: &CandidateCatalog,
) -> RevisionAdmission {
    let admission = admit_staged_revision_with_catalog(world, support, catalog);
    if !matches!(admission, RevisionAdmission::NothingStaged) {
        if let Some(mut revision) = world.get_resource_mut::<StagedCastRevision>() {
            *revision = StagedCastRevision::default();
        }
    }
    admission
}

/// Publish a revision that has ALREADY been admitted.
///
/// ⛔⛤ **THERE IS NO REFUSAL IN HERE, AND THAT IS THE POINT.** Every question
/// that could say no was asked by [`admit_staged_revision`]; a commit path that
/// can still discover ordinary authored invalidity leaves the engine's half of a
/// generation committed and the cast's half refused.
pub fn publish_admitted_revision(
    world: &mut bevy::ecs::world::World,
    admitted: AdmittedRevision,
) -> RevisionOutcome {
    let AdmittedRevision {
        mut candidate,
        staged,
        previous,
        catalog,
    } = admitted;
    let changed = staged.len();
    candidate.stamp_after(previous);
    let generation = candidate.generation();

    // ⛔⛔ **THE SOURCE IS UPDATED TOO, AND SKIPPING THIS IS A SECOND AUTHORITY
    // THAT DRIFTS SILENTLY.** `StagedCharacterOverrides::by_id` is the authored
    // truth the registry is a FOLD of. Publishing to the registry alone would
    // leave the source at its pre-revision value, so the NEXT revision — which
    // reads the source to build its edit — would silently revert this one. The
    // drift is invisible until somebody revises the same character twice, which
    // is precisely what a content-iteration loop does all day.
    if let Some(mut overrides) = world.get_resource_mut::<StagedCharacterOverrides>() {
        for character in staged {
            let id = ambition_entity_catalog::CharacterId::new(character.id());
            overrides.by_id.insert(id, character);
        }
        // And the source forgets a retired character, or the next revision
        // (which folds the source) would bring it back.
        if let Some(catalog) = &catalog {
            for id in &catalog.retired {
                overrides.by_id.remove(id);
            }
        }
    }

    // The catalog the cast was folded against lands at the same boundary,
    // every resource its assembly publishes
    // (`CharacterCatalogAppExt::try_register_character_catalog_fragment`).
    if let Some(CandidateCatalog { registry, assembled, .. }) = catalog {
        world.insert_resource(registry);
        world.insert_resource(assembled.catalog);
        world.insert_resource(assembled.defaults);
        world.insert_resource(assembled.declarations);
        world.insert_resource(assembled.owners);
        world.insert_resource(assembled.brain_profiles);
    }
    world.insert_resource(AuthoredAdmissionRefusals(Vec::new()));
    world.insert_resource(candidate);
    RevisionOutcome::Activated {
        generation,
        changed,
    }
}

/// Why a moveset revision could not even be STAGED.
///
/// ⚠ Distinct from [`RevisionOutcome::Refused`], which is a revision that was
/// staged and then failed admission. This is "there is nothing here to revise".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovesetRevisionError {
    /// A move edit names a character this build did not prepare.
    UnknownCharacter(String),
    /// The preparation barrier has not run, so there is no cast to revise.
    NoStagedCast,
}

impl std::fmt::Display for MovesetRevisionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCharacter(id) => write!(
                f,
                "no character `{id}` is staged: a move edit names a character \
                 this build did not prepare, and inventing a definition to hang \
                 it on would publish a fighter nobody authored"
            ),
            Self::NoStagedCast => f.write_str(
                "the preparation barrier has not run, so there is no cast to \
                 revise (a revision is a transaction over a cast already live)",
            ),
        }
    }
}

impl std::error::Error for MovesetRevisionError {}

/// Replace ONE character's authored moveset and re-fold the cast.
///
/// ⭐⭐ **THE ENTRY POINT A LOADABLE MOVE ARTIFACT NEEDS** (fast-iteration I2,
/// step 4/6). An artifact carries a move section, not whole character
/// definitions; the revision road takes a whole `CharacterDefinition`; and
/// nothing could reconstruct the rest of a live character's definition to apply
/// a move-only edit to it. This is the third way out, and it is a PURE FUNCTION
/// of state already held rather than any new state: the authored source is
/// retained past the barrier, so the edit is "replace a field and re-run the
/// fold".
///
/// ⛔ IT GOES THROUGH THE EXISTING REVISION ROAD, deliberately. That road is
/// already transactional — a refused revision changes nothing and the previous
/// registry, generation included, stays published — and it already admits
/// against installed technique support. A second publication path would be a
/// second answer to "may this cast go live", which is the authority split this
/// packet exists to avoid.
///
/// ⚠ AN UNKNOWN ID IS REFUSED rather than created. A move edit naming a
/// character this build did not prepare is an unresolved reference, and
/// inventing a definition to hang it on would publish a fighter nobody authored.
pub fn revise_staged_moveset(
    world: &mut bevy::ecs::world::World,
    id: &str,
    moveset: MovesetContract,
) -> Result<(), MovesetRevisionError> {
    let key = ambition_entity_catalog::CharacterId::new(id);
    let Some(overrides) = world.get_resource::<StagedCharacterOverrides>() else {
        return Err(MovesetRevisionError::NoStagedCast);
    };
    let Some(staged) = overrides.by_id.get(&key) else {
        return Err(MovesetRevisionError::UnknownCharacter(id.to_string()));
    };
    let mut revised = staged.clone();
    revised.inner.moveset = Some(moveset);
    world
        .get_resource_or_insert_with(StagedCastRevision::default)
        .by_id
        .insert(key, revised);
    Ok(())
}

/// Stage one complete authored move section as one revision.
///
/// Validate every character id before staging anything. Report all
/// errors, and leave staged state unchanged on refusal. This step does
/// not activate content or authorize installed techniques. The content
/// pack owns the candidate generation baseline.
pub fn stage_move_section(
    world: &mut bevy::ecs::world::World,
    section: &ambition_entity_catalog::move_section::MoveSectionData,
) -> Vec<MovesetRevisionError> {
    let Some(overrides) = world.get_resource::<StagedCharacterOverrides>() else {
        return vec![MovesetRevisionError::NoStagedCast];
    };
    let unknown: Vec<MovesetRevisionError> = section
        .keys()
        .filter(|id| {
            !overrides
                .by_id
                .contains_key(&ambition_entity_catalog::CharacterId::new(id.as_str()))
        })
        .map(|id| MovesetRevisionError::UnknownCharacter(id.clone()))
        .collect();
    if !unknown.is_empty() {
        return unknown;
    }
    for (id, contract) in section {
        // Cannot fail: every id was checked above, and nothing has mutated the
        // source since.
        let _ = revise_staged_moveset(world, id, contract.clone());
    }
    Vec::new()
}

/// Every admission refusal the preparation barrier made, as a published fact:
/// an authored effect this composition does not support, a nested reference that
/// does not resolve, or a technique flow the interpreter cannot run.
///
/// ⭐ EMPTY IS THE CLAIM WORTH ASSERTING. The shipped composition must prepare a
/// cast admission refuses nothing of; a fixture can read this instead of
/// scraping a log, and an inspector can show an author exactly which move or
/// character was withheld, and why.
///
/// ⛔⛤ **THIS SAID THE OPPOSITE OF WHAT THE CODE DOES, CORRECTED 2026-09-19.**
/// It read *"Its presence does NOT mean the definitions were withheld — today
/// they are published anyway and this reports."* They are withheld:
/// `finalize_prepared_cast` logs *"The definitions carrying them were NOT
/// published"*, and `admit_and_finalize_cast` is documented as *"the fold, plus
/// admission, with the definitions it refuses withheld"*. ⇒ A refusal here
/// means a definition did not reach the registry, not that a move went inert.
///
/// ⚠ The two sentences sat 1,970 lines apart in one file, and this one NAMED
/// `Q97` — so a reader checking that question's *"current admission refuses per
/// definition"* against the nearest comment would have concluded the question
/// was wrong about its own status quo. Whether refusing is the right POLICY is
/// still `Q97`; what it does today is not in doubt.
#[derive(bevy::prelude::Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct AuthoredAdmissionRefusals(pub Vec<AdmissionRefusal>);

/// The catalog facts that size a body from its sheet: the frame is scaled so the
/// visible body is `standing_height` tall, else by the placement box times the
/// tuning's `collision_scale`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct SheetSizing {
    pub tuning: Option<crate::actor::character_catalog::SpriteTuningSpec>,
    /// The row's standing height, else its body kind's default.
    pub standing_height: Option<f32>,
}

/// A prepared character: flat, immutable, and COMPLETE.
///
/// The session consumes resolved values. That is the real invariant behind §4.3 —
/// not "sharing must live in a generator", but that nothing downstream re-derives
/// a character from parents, patches, or a string search.
///
/// Now the fold happens ONCE, at the finalization barrier, and what a body reads has no questions
/// left in it.
///
/// ⛔ `#[non_exhaustive]`: the preparation barrier is the only constructor. A
/// struct literal in another crate would build a "prepared" definition no
/// check ever saw; the fields stay readable and a test may still edit a
/// prepared value's fields, but it cannot conjure one.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[non_exhaustive]
pub struct PreparedCharacterDefinition {
    pub id: ambition_entity_catalog::CharacterId,
    pub display_name: String,
    pub techniques: Vec<ambition_entity_catalog::action_scheme::ActionSpec>,
    pub provider: String,
    pub lineage: Option<Lineage>,
    /// The body that can wear this published generation.
    pub skin_of: Option<ambition_entity_catalog::CharacterId>,
    /// The sheet target this character wears: its definition's, else its
    /// catalog row's. Art, sizing and residency read this one answer.
    pub sheet: Option<String>,
    /// How [`Self::sheet`] sizes a body that does not author its own geometry.
    /// `Some` only for a character with a catalog row, because the row holds
    /// the standing height and the sprite tuning.
    pub sheet_sizing: Option<SheetSizing>,
    /// The hand the art of [`Self::sheet`] makes a gesture with: the catalog
    /// row's, and the near hand for a character with no row.
    pub gesture_hand: crate::actor::GestureHand,
    /// The outline of this character's ground rings: the catalog row's.
    pub ground_ring: ambition_entity_catalog::ground_ring::RingShape,
    /// The effect of this character's jump off the air, and its size: the catalog row's.
    pub air_jump_vfx: Option<(String, f32)>,
    /// The character's sounds from the catalog generation prepared with this cast.
    pub cues: crate::actor::character_catalog::CharacterCues,
    /// Whether this character carries a nameplate.
    pub nameplate: bool,
    /// How this character takes being petted, from the catalog generation
    /// prepared with this cast; `None` refuses the pet.
    pub petting: Option<crate::actor::character_catalog::PettingSpec>,
    /// What this character says, with the voices it falls back to, from the
    /// catalog generation prepared with this cast.
    pub voice: crate::actor::character_catalog::CharacterVoice,
    /// The row of its sheet a body of this character draws at rest when no
    /// other system pins one (the catalog row's `rest_row`).
    pub rest_row: Option<String>,
    /// Whether a talk turns a standing body of it (the catalog row's `in_talk`).
    pub in_talk: crate::actor::character_catalog::InTalk,
    /// The character this one is a look of (the catalog row's `form_of`).
    pub form_of: Option<String>,
    /// The arrival row on this look's sheet.
    pub transform_clip: Option<String>,
    pub portrait: Option<String>,
    pub body: Option<BodySource>,
    pub hurtboxes: Option<HurtboxDoc>,
    /// This body's semantic rig, validated and shared by every body of the
    /// character. See [`crate::actor::body_rig`].
    pub body_rig: Option<std::sync::Arc<crate::actor::PreparedBodyRig>>,
    /// The rig a match seat gives this body when it has no `body_rig`. See
    /// [`CharacterDefinition::fighter_rig`].
    pub fighter_rig: Option<std::sync::Arc<crate::actor::PreparedBodyRig>>,
    pub vitals: Vitals,
    /// What this body does when it dies, if it authored anything. See
    /// [`CharacterDefinition::death_traits`] — `None` stays `None`
    /// through the fold, because the catalog has no counterpart for it.
    pub death_traits: Option<crate::actor::CharacterDeathTraits>,
    /// The verbs this body has, as content authored them: the definition's
    /// [`CharacterDefinition::abilities`], else its catalog row's grants. `None`
    /// means neither stated any, and a construction path that has a legacy source for verbs (an
    /// archetype's movement kit, a match's declared set) still uses it.
    pub abilities: Option<ambition_platformer2d_core::AbilitySet>,
    /// The verbs an ACTOR body wearing this character has: [`Self::abilities`],
    /// else its provider's declared actor default, else none. Resolved here so
    /// no constructor holds a default of its own. The player seat and a match
    /// seat still read [`Self::abilities`], because each has its own answer
    /// for silence.
    pub actor_abilities: ambition_platformer2d_core::AbilitySet,
    /// The footwork its provider declared for its actors.
    pub actor_footwork: ambition_platformer2d_core::ActorFootwork,
    /// How this body moves, as the character authored it. `None` leaves a
    /// legacy source (an archetype row, a construction default) in charge.
    pub locomotion: Option<crate::actor::CharacterLocomotion>,
    /// What touching this body costs, as the character authored it.
    pub contact_damage: Option<crate::actor::ContactDamage>,
    /// The parts of this body that turn strikes aside, from its catalog row
    /// ([`crate::actor::guard`]).
    pub guards: Vec<crate::actor::GuardSpec>,
    /// The POLICY this character runs when nothing else drives it — the
    /// controller authority, carried as a value rather than as a name.
    ///
    /// Every road that needs to know what this body does when nobody drives it reads THIS, and
    /// lowers it against the body (`enemy_default_brain`): spawn, rewind and live restore all
    /// make the same call, which is why they cannot disagree.
    ///
    /// `None` leaves the archetype's projection in charge, which is every
    /// character that has not migrated.
    ///
    /// [`BrainProfile`]: crate::brain::BrainProfile
    pub autonomous_profile: Option<crate::brain::BrainProfile>,
    /// See [`CharacterDefinition::ranged_vfx`].
    pub ranged_vfx: Option<String>,
    /// HOW this character fires — see
    /// [`CharacterDefinition::ranged_execution`]. Read by the persona derive so
    /// the charge is a fact about the CHARACTER rather than about which arm of
    /// [`PreparedKit`] built it.
    pub ranged_execution: crate::brain::RangedExecution,
    /// The policy this creature adopts when provoked, RESOLVED: its named
    /// [`CharacterDefinition::provoked_profile_ref`], else its own policy if that
    /// one fights, else (a body with an attack) its provider's
    /// declared default. `None` means it cannot be provoked.
    pub provoked_profile: Option<crate::brain::BrainProfile>,
    /// The same policy's CANONICAL ID, kept beside the value.
    ///
    ///  the value drives the body at the moment of the provoke; the id is what
    /// a REWIND resolves later (`AutonomousSource::ProvokedProfile`). Resolving
    /// both from one preparation is what stops them disagreeing — a provoke that
    /// installed one policy and restored another would be a desync nobody could
    /// read.
    pub provoked_profile_id: Option<ambition_entity_catalog::BrainProfileId>,
    /// See [`CharacterDefinition::practice_target`].
    pub practice_target: bool,
    /// What wearing this character grants the body, the definition's traits
    /// joined with its catalog row's. See [`CharacterDefinition::empowered`].
    pub empowered: crate::actor::Empowerment,
    /// See [`CharacterDefinition::wallet_shield`]. OR-ed with the catalog row's.
    pub wallet_shield: bool,
    /// Optional wallet balance at birth. It is not a replacement grant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starting_wallet: Option<i32>,
    /// See [`CharacterDefinition::held_item`].
    pub held_item: Option<String>,
    /// The goods each body carries for itself (the catalog row's `goods`):
    /// item ids and counts. The item domain resolves them against the App's
    /// item catalog when a body is built ([`crate::actor::CarriedGoods`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<(String, u32)>,
    /// Deep-dream visual jitter seed. See
    /// [`CharacterDefinition::dream_seed`] — presentation, true of every
    /// instance, and until now reachable only through an archetype row.
    pub dream_seed: Option<f32>,
    /// Do this character's autonomous twins share one cognitive stream? See
    /// [`CharacterDefinition::preserves_mirror_symmetry`] for the trait and for
    /// what it deliberately does not do.
    pub preserves_mirror_symmetry: bool,
    /// Mount and pilot capabilities. See [`CharacterDefinition::mount`].
    pub mount: Option<crate::actor::CharacterMount>,
    /// See [`CharacterDefinition::unmirrored`].
    pub unmirrored: bool,
    /// Is this body a machine? Its catalog row says so by a tag
    /// ([`MECHANICAL_BODY_TAGS`]): a strike that knows materials lands on it
    /// as a machine hit. Resolved here, so construction reads the admitted
    /// cast and not whichever catalog the App holds now.
    pub mechanical: bool,
    /// The boxes of the body's ordinary smaller forms, from the catalog row
    /// (`forms`). `None`: the engine's.
    pub forms: Option<ambition_platformer2d_core::BodyForms>,
    pub environmental_profile: ambition_platformer2d_core::frame::EnvironmentalProfile,
    /// See [`CharacterDefinition::carries`]. Every road that grants this
    /// character's body inserts them in the same batch.
    pub carries: Vec<ambition_platformer2d_core::CarriedComponent>,
    /// See [`CharacterDefinition::hands`].
    pub hands: Option<crate::actor::CharacterHands>,
    /// What this character fights with — resolved, not inherited.
    pub kit: PreparedKit,
    /// The move timelines the CHARACTER ITSELF stated, if it stated any.
    ///
    ///  distinct from `kit`'s moveset, and the difference decides a real
    /// question. `kit` always carries a moveset — derived from the action set
    /// when the character authored no timelines — so it cannot answer *"did
    /// this character say what its moves ARE?"*. A match that grants a borrowed
    /// cast a fighter's action set (`MatchParticipant::action_set`) must
    /// override a DERIVED moveset and must not override an authored one: the
    /// stage may say *"you may attack on this stage"* and may not say what the
    /// attack is. Without this field the two cases are indistinguishable and
    /// the grant wins over both.
    pub authored_moveset: Option<MovesetContract>,
    /// Its moves in each damage scale other than its moveset's own. See
    /// [`CharacterDefinition::scaled_moves`]. Preparation has checked each
    /// scale against the authored moves; a problem is in
    /// [`Self::unresolved_references`].
    pub scaled_moves: crate::move_damage::ScaledMoves,
    /// See [`CharacterDefinition::fighter_body`]: the patch, not yet laid over
    /// any base, because the base is the match's.
    pub fighter_body: Option<crate::smash_fighter::FighterBodyAuthoring>,
    /// The movement policy, resolved. Every body already carries exactly one
    /// explicit model, so this is a value rather than a question.
    pub motion_model: ambition_platformer2d_core::MotionModelSpec,
    /// The movement feel, resolved.
    ///
    ///  still an `Option`, and its `None` is now an ANSWER rather than a
    /// question: "this character has no authored feel, so a body wearing it runs
    /// on the shared dev tuning and must NOT carry the authored-tuning marker".
    /// Before the fold, `None` here meant the catalog might still have one.
    pub movement_tuning: Option<ambition_platformer2d_core::MovementTuning>,
    /// DERIVED (§4.6): every cue this character can emit, read off its moves.
    /// Sorted, so two peers assemble byte-identical inventories.
    cue_dependencies: BTreeSet<String>,
    /// DERIVED: every vfx tag its moves request.
    vfx_dependencies: BTreeSet<String>,
    /// Namespaces preparation actually RESOLVED, carried on the published value.
    ///
    /// This lived only on the transient [`PreparedCharacter`] and was dropped on
    /// the floor by registration, so once a character was published there was no
    /// way to ask whether its cues had been checked against a real vocabulary or
    /// whether nobody had looked. Those must never read the same — that confusion
    /// is the entire reason the binding boundary exists — and a distinction that
    /// survives only until the value is stored is not a distinction.
    checked: Vec<&'static str>,
    /// References a resolver was supplied for and REJECTED, formatted for a reader.
    ///
    /// [`Self::checked`] says a vocabulary was consulted; it says nothing about the
    /// verdict, so a typo'd sheet target read as "verified" — which is how four
    /// shipped characters declared `<name>_spritesheet` (the sheet FILE) instead of
    /// the sheet TARGET and drew placeholders while every check stayed green.
    /// Registration still publishes (a placeholder beats a session that refuses to
    /// boot); carrying the failures onto the published value is what lets a guard
    /// be red about them without making the runtime fatal.
    #[serde(skip)]
    unresolved: Vec<String>,
}

impl PreparedCharacterDefinition {
    /// The moves this character carries as a game that plays in `scale`
    /// reads them: that scale's facets over the one table
    /// ([`Self::scale_moveset`]). `None` when it carries no moves.
    ///
    /// What a seat in that scale wears (`WornKit::of` with no borrowed kit).
    /// A tool or a test that asks what a fighter's button plays on a
    /// platform-fighter stage reads this, and not `kit.projectable_moveset()`:
    /// that is the character at home.
    pub fn moveset_in(&self, scale: crate::move_damage::DamageScale) -> Option<MovesetContract> {
        let moveset = self.kit.projectable_moveset()?.clone();
        Some(self.scale_moveset(moveset.clone(), scale).unwrap_or(moveset))
    }

    /// `moveset` as a game that plays in `scale` reads it: that scale's
    /// damage, verbs, clocks and knockback, in that order, over the same
    /// moves. THE ONE PLACE THE SCALE'S FACETS ARE APPLIED (linking L1): the
    /// kit a body wears (`WornKit::of`) and a tool's question
    /// ([`Self::moveset_in`]) both ask it, so they cannot apply a different
    /// order or a different failure rule.
    ///
    /// All or nothing: when any facet names a move or verb the table does not
    /// have, the scale is refused with every problem, and the caller keeps the
    /// unscaled moves, so a body never plays a mix of two games' values.
    /// Preparation reports the same problems on the published value
    /// ([`Self::unresolved_references`]). A scale with no facets is the moves
    /// unchanged.
    pub fn scale_moveset(
        &self,
        moveset: MovesetContract,
        scale: crate::move_damage::DamageScale,
    ) -> Result<MovesetContract, Vec<String>> {
        let Some(scaled) = self.scaled_moves.get(&scale) else { return Ok(moveset) };
        let mut problems = Vec::new();
        let mut moveset = moveset;
        let mut apply = |moveset: &mut MovesetContract, step: Result<MovesetContract, Vec<String>>| match step {
            Ok(scaled) => *moveset = scaled,
            Err(found) => problems.extend(found),
        };
        if !scaled.damage.is_empty() {
            let step = crate::move_damage::move_damage_over(&scaled.damage, moveset.clone());
            apply(&mut moveset, step);
        }
        if !scaled.verbs.is_empty() {
            let step = crate::move_damage::verb_moves_over(&scaled.verbs, moveset.clone());
            apply(&mut moveset, step);
        }
        if !scaled.timing.is_empty() {
            let step = crate::move_damage::move_timing_over(&scaled.timing, moveset.clone());
            apply(&mut moveset, step);
        }
        if !scaled.knockback.is_empty() {
            let step = crate::move_damage::move_knockback_over(&scaled.knockback, moveset.clone());
            apply(&mut moveset, step);
        }
        if problems.is_empty() {
            Ok(moveset)
        } else {
            Err(problems)
        }
    }
}

impl PreparedCharacterDefinition {
    /// Every reference preparation could check and rejected. Empty is the only
    /// acceptable state for shipped content.
    pub fn unresolved_references(&self) -> impl ExactSizeIterator<Item = &str> {
        self.unresolved.iter().map(String::as_str)
    }
}

impl PreparedCharacterDefinition {
    /// Every cue this character can emit. Derived at preparation, never authored.
    pub fn cue_dependencies(&self) -> impl ExactSizeIterator<Item = &str> {
        self.cue_dependencies.iter().map(String::as_str)
    }

    pub fn vfx_dependencies(&self) -> impl ExactSizeIterator<Item = &str> {
        self.vfx_dependencies.iter().map(String::as_str)
    }

    //  `checked_namespaces()` was here — the plural twin of `was_checked()`
    // below, written for symmetry and never called (compiler-verified,
    // ). `was_checked` asks the question consumers actually have.

    /// Was this namespace actually verified for this character?
    ///
    /// `false` means NOT CHECKED — no resolver was supplied — and says nothing
    /// about whether the references are good.
    pub fn was_checked(&self, namespace: &str) -> bool {
        self.checked.iter().any(|name| *name == namespace)
    }

    /// The token the engine materializer demands for this character's art.
    ///
    /// Its own id: the sheet table is keyed by catalog id and display name, and a
    /// character that shares a sibling's sheet by reference still demands under
    /// its own id so the load ledger names the right character.
    pub fn art_load_token(&self) -> &str {
        self.id.as_str()
    }
}

/// Derive the cue and vfx inventory from a moveset.
///
/// §4.6: a hand-maintained cue list beside the moves it describes will drift, so
/// this reads the moves themselves — event cues, and the strike sound a hit volume
/// carries. Blank cues are skipped: an empty cue is authored silence, not a
/// reference to a cue named "".
fn derive_presentation_dependencies(
    moveset: &MovesetContract,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut cues = BTreeSet::new();
    let mut vfx = BTreeSet::new();
    for spec in &moveset.moves {
        vfx.extend(spec.vfx_effects().filter(|effect| !effect.is_empty()).map(str::to_owned));
        for event in &spec.events {
            match &event.kind {
                MoveEventKind::Sfx { cue } if !cue.is_empty() => {
                    cues.insert(cue.clone());
                }
                _ => {}
            }
        }
        for window in &spec.windows {
            for volume in &window.volumes {
                if let Some(strike) = volume.hit_sfx.as_ref().filter(|s| !s.is_empty()) {
                    cues.insert(strike.clone());
                }
                if let Some(tag) = volume.vfx.as_ref().filter(|s| !s.is_empty()) {
                    vfx.insert(tag.clone());
                }
            }
        }
    }
    (cues, vfx)
}

/// What preparation had available to check against.
///
/// An ABSENT resolver means NOT CHECKED, and [`PreparedCharacter::checked`] says
/// which namespaces were — "we did not look" must never read like "we looked and
/// it was fine", which is the failure the binding boundary exists to prevent.
#[derive(Default, Clone)]
pub struct CharacterBindings {
    cues: Option<Resolver<SfxCueId>>,
    /// Shared: a composition registers each of its characters against the
    /// same art vocabulary, and a vocabulary holds thousands of ids.
    sheets: Option<std::sync::Arc<Resolver<SheetTarget>>>,
    portraits: Option<std::sync::Arc<Resolver<PortraitTarget>>>,
    vfx: Option<Resolver<VfxTag>>,
}

impl CharacterBindings {
    /// Check authored cues against the session's authorized cue set.
    pub fn with_authorized_cues<I, S>(mut self, cues: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.cues = Some(Resolver::new(cues));
        self
    }

    /// Check authored sheet targets against what the composition can resolve.
    pub fn with_available_sheets<I, S>(mut self, targets: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.sheets = Some(std::sync::Arc::new(Resolver::new(targets)));
        self
    }

    /// It is the ONLY way to populate `self.portraits`, so the field is `None`
    /// in every composition, `PortraitTarget::NAME` never joins
    /// `checked_namespaces`, and preparation's report says *"we did not look"*
    /// about portraits — permanently, and correctly, which is what makes it
    /// invisible. A character naming a portrait nobody authored is a fault
    /// nothing can currently raise.
    ///
    ///  kept deliberately. Deleting it would delete the only road to the
    /// check rather than the reason it is unused: `with_available_sheets` beside
    /// it IS wired, so the pattern works and this one was simply never
    /// connected.
    pub fn with_available_portraits<I, S>(mut self, targets: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.portraits = Some(std::sync::Arc::new(Resolver::new(targets)));
        self
    }

    /// Take each art vocabulary (sheets, portraits) that these bindings do not
    /// have from `shared`. The resolvers are shared, not copied: a caller
    /// builds `shared` once and registers each of its characters with it.
    pub fn with_missing_art_vocabularies_from(mut self, shared: &CharacterBindings) -> Self {
        if self.sheets.is_none() {
            self.sheets = shared.sheets.clone();
        }
        if self.portraits.is_none() {
            self.portraits = shared.portraits.clone();
        }
        self
    }

    /// Whether a caller already supplied a SHEET vocabulary.
    ///
    ///  this exists because the two `with_engine_*_vocabulary` methods had to stop being
    /// INHERENT (P1.7 sub-case (a)). They filled these resolvers from
    /// `ambition_sprite_sheet`, and that crate DEPENDS ON `ambition_characters` — so an
    /// inherent method on a type living there would be a cycle the moment the model moves down.
    ///
    ///  they are free functions at the REGISTRATION SEAM now
    /// (`with_engine_vocabularies`), which is also where the doc always said
    /// they belonged: *"this is the registration seam's job, because
    /// registration is where the engine is"*. What they need from the type is
    /// only this question — "did the caller already say?" — which is a QUERY and
    /// not a policy, so it is the part that stays.
    pub fn has_sheet_vocabulary(&self) -> bool {
        self.sheets.is_some()
    }

    /// Whether a caller already supplied a PORTRAIT vocabulary. See
    /// [`Self::has_sheet_vocabulary`] for why this is a predicate rather than a
    /// filler.
    pub fn has_portrait_vocabulary(&self) -> bool {
        self.portraits.is_some()
    }

    /// Check the DERIVED vfx inventory against the tags renderers know.
    pub fn with_known_vfx_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.vfx = Some(Resolver::new(tags));
        self
    }

    fn checked(&self) -> Vec<&'static str> {
        // `MoveId` is always checkable: a verb and a hurtbox override resolve
        // against the character's OWN moves, so no session vocabulary is needed.
        // Everything else is only checked when a resolver was supplied, and its
        // absence from this list is the honest report of "we did not look".
        //
        // NOT listed, deliberately: `BodySource` is an inline enum, not a reference —
        // `SpriteAuthored { world_per_pixel }` and `Explicit { half_extents }` name nothing outside
        // the character — so there is no "body" namespace to resolve.
        let mut out = vec![MoveId::NAME];
        if self.cues.is_some() {
            out.push(SfxCueId::NAME);
        }
        if self.sheets.is_some() {
            out.push(SheetTarget::NAME);
        }
        if self.portraits.is_some() {
            out.push(PortraitTarget::NAME);
        }
        if self.vfx.is_some() {
            out.push(VfxTag::NAME);
        }
        out
    }
}

/// A prepared character plus what preparation could and could not verify.
///
/// Module-private for the same reason `PreparedCharacterOverrides` is (unlinked:
/// that type is module-private too, so a public doc cannot point at it): it
/// carries one, and a type that leaks a partial value leaks the partial phase.
struct PreparedCharacter {
    prepared: PreparedCharacterOverrides,
    report: BindingReport,
    /// Namespaces that were actually resolved.
    #[allow(dead_code)]
    checked: Vec<&'static str>,
}

impl PreparedCharacter {
    /// True when every reference preparation COULD check did resolve.
    #[allow(dead_code)]
    fn is_clean(&self) -> bool {
        self.report.is_empty()
    }
}

/// Validate and flatten one authored definition.
///
/// Not fatal on an unresolved reference: the report is what makes the degradation loud, and a
/// character that draws a placeholder and says why beats a session that refuses to boot. Every
/// input verb the moveset runtime resolves.
///
/// The four bases the trigger path asks for, each with the directional and
/// airborne suffixes `directional_verb_chain` produces. Built rather than
/// listed so it cannot drift from the chain that consumes it: if a fifth base
/// or a fifth direction is added, this is the one place that has to learn about
/// it, and every character's registration starts checking against it for free.
fn runtime_verb_vocabulary() -> Vec<String> {
    //  the CONTRACT's crate, not the runtime's: a verb name is authoring vocabulary.
    use ambition_entity_catalog::{ATTACK_VERB, RANGED_VERB, SMASH_VERB, SPECIAL_VERB};
    let mut vocabulary = Vec::new();
    for base in [ATTACK_VERB, SMASH_VERB, RANGED_VERB, SPECIAL_VERB] {
        for dir in [
            ambition_entity_catalog::AttackDir::Neutral,
            ambition_entity_catalog::AttackDir::Forward,
            ambition_entity_catalog::AttackDir::Up,
            ambition_entity_catalog::AttackDir::Down,
            ambition_entity_catalog::AttackDir::Back,
        ] {
            for grounded in [true, false] {
                vocabulary.extend(ambition_entity_catalog::directional_verb_chain(
                    base, dir, grounded,
                ));
            }
        }
    }
    //  THE REPERTOIRE'S OWN VOCABULARY, ASKED FOR RATHER THAN RESTATED.
    //
    //  the cost of the second list was two shipped defects in three days.
    // `prepare_character` reports an unresolved verb and PUBLISHES ANYWAY, so a verb the table
    // binds and this list has never heard of is a move authored onto a button the runtime says
    // does not exist — visible only in the binding report until somebody presses it.
    //
    //  still FLAT, and that is the repertoire's shape rather than an
    // exemption here. A throw is not `grab_forward` and a taunt has no
    // direction: running either through `directional_verb_chain` would invent
    // `capture_throw_up_air`, and would let a fighter that authored only throws
    // light up its grab slot through the directional matcher. The chain above
    // stays because it is a generative RULE over the four directional bases —
    // which every character has, smash repertoire or not.
    vocabulary.extend(
        ambition_entity_catalog::smash_repertoire::REPERTOIRE_VERBS
            .iter()
            .copied()
            .map(str::to_owned),
    );
    // The grab press resolves through `move_for_flat_verb`, which prefers
    // `{base}_air` in the air (the polygon fighters' tether lash).
    vocabulary.push(format!("{}_air", ambition_entity_catalog::GRAB_VERB));
    vocabulary.push(ambition_entity_catalog::ATTACK_SWIM_VERB.to_owned());
    vocabulary.push(ambition_entity_catalog::ATTACK_GETUP_VERB.to_owned());
    vocabulary.push(ambition_entity_catalog::ATTACK_LEDGE_VERB.to_owned());
    vocabulary.sort();
    vocabulary.dedup();
    vocabulary
}

fn prepare_character(
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> PreparedCharacter {
    let mut ledger = BindingLedger::new();
    let declared_by = format!("character `{}`", definition.id);

    let (cue_dependencies, vfx_dependencies) = definition
        .moveset
        .as_ref()
        .map(derive_presentation_dependencies)
        .unwrap_or_default();

    // Every verb must name a move THIS character declares. A verb pointing at a
    // move id that does not exist resolves to "this character has no attack",
    // which is indistinguishable from a peaceful character at runtime.
    if let Some(moveset) = definition.moveset.as_ref() {
        let moves = Resolver::<MoveId>::new(moveset.moves.iter().map(|m| m.id.as_str()));
        // And every VERB must be one the runtime can actually press. A verb
        // outside the vocabulary binds a perfectly valid move to a button that
        // does not exist, and the move is simply never triggered — the same
        // "this character has no attack" outcome as a dangling move id, reached
        // from the other side and just as silent.
        let verb_vocabulary = runtime_verb_vocabulary();
        let verbs = Resolver::<VerbId>::new(verb_vocabulary.iter().map(String::as_str));
        for (verb, target) in &moveset.verbs {
            if moves.bind(target).is_none() {
                ledger.record(moves.explain(target, format!("{declared_by} verb `{verb}`")));
            }
            if verbs.bind(verb).is_none() {
                ledger.record(verbs.explain(verb, format!("{declared_by} moveset verb")));
            }
        }
        // The moveset and the action set have to agree about RANGED. (C3)
        //
        // A move on the `ranged` verb needs a projectile to throw, and the
        // projectile specification lives on the ACTION SET, not on the move. So
        // a character authoring both — the case the C3 precedence work makes
        // possible — can now author a ranged move and an action set with no
        // ranged payload, and the two are individually valid: the verb is real,
        // the move is real, the set is real. The button does nothing.
        //
        // This is preparation's job precisely because neither half is wrong on its own; only
        // the PAIR is, and preparation is the only place both are in hand.
        //
        // Only checked when the definition authored a set. Falling through to
        // the catalog is the migration path, and its rows are resolved
        // elsewhere; complaining here would be complaining about a value this
        // definition never claimed.
        if let Some(action_set) = definition.action_set.as_ref() {
            if action_set.ranged.is_none() {
                let ranged_verb = ambition_entity_catalog::RANGED_VERB;
                for (verb, target) in &moveset.verbs {
                    if verb.as_str() != ranged_verb {
                        continue;
                    }
                    ledger.record(ambition_binding::UnresolvedRef {
                        namespace: RangedPayload::NAME,
                        id: target.clone(),
                        declared_by: format!("{declared_by} verb `{verb}`"),
                        // Nothing WAS available, and saying so is the whole report: the
                        // character authored an action set and left `ranged` empty, so there is
                        // no candidate to suggest and no typo to find.
                        available: Vec::new(),
                        did_you_mean: None,
                    });
                }
            }
        }
        // Move-time hurtbox overrides must name a declared move too, or the
        // override is dead data nothing will ever sample.
        if let Some(hurtboxes) = definition.hurtboxes.as_ref() {
            for move_id in hurtboxes.moves.keys() {
                if moves.bind(move_id).is_none() {
                    ledger
                        .record(moves.explain(move_id, format!("{declared_by} hurtbox override")));
                }
            }
        }
    }

    // Cues, against the session's authorized set when one was supplied.
    if let Some(cue_resolver) = bindings.cues.as_ref() {
        for cue in &cue_dependencies {
            if cue_resolver.bind(cue).is_none() {
                ledger.record(cue_resolver.explain(cue, declared_by.clone()));
            }
        }
    }

    // The art references. Each is checked only when the composition supplied the
    // vocabulary; `checked` reports which ones it could.
    if let (Some(resolver), Some(sheet)) = (bindings.sheets.as_ref(), definition.sheet.as_deref()) {
        if resolver.bind(sheet).is_none() {
            ledger.record(resolver.explain(sheet, declared_by.clone()));
        }
    }
    if let (Some(resolver), Some(portrait)) =
        (bindings.portraits.as_ref(), definition.portrait.as_deref())
    {
        if resolver.bind(portrait).is_none() {
            ledger.record(resolver.explain(portrait, declared_by.clone()));
        }
    }
    // The DERIVED vfx inventory, resolved the same way the derived cue inventory
    // is. §4.6 derived this list and then nothing looked at it.
    if let Some(resolver) = bindings.vfx.as_ref() {
        for tag in &vfx_dependencies {
            if resolver.bind(tag).is_none() {
                ledger.record(resolver.explain(tag, declared_by.clone()));
            }
        }
    }

    let report = ledger.finish();
    // ⛔ A technique flow's structure is NOT checked here. It used to be, as a
    // report carried onto a definition that was published anyway; it is an
    // ADMISSION refusal now (`admission_refusals`), because a flow the
    // interpreter cannot run must not become a prepared value. One authority
    // for the fact: a flow problem on a published definition would be a second
    // statement of it, and could only disagree.
    let mut unresolved: Vec<String> = report
        .unresolved()
        .iter()
        .map(|reference| {
            let mut line = format!(
                "unknown {} `{}` declared by `{}`",
                reference.namespace, reference.id, reference.declared_by
            );
            if let Some(suggestion) = &reference.did_you_mean {
                line.push_str(&format!(" — did you mean `{suggestion}`?"));
            }
            line
        })
        .collect();
    // A rig that does not validate is REPORTED and DROPPED: the body is built
    // without articulated geometry rather than with geometry nothing can solve.
    let mut validated = |rig: Option<crate::actor::BodyRigDefinition>, name: &str| {
        rig.filter(|rig| match rig.prepare() {
            Ok(_) => true,
            Err(error) => {
                unresolved.push(format!("{name}: {error}"));
                false
            }
        })
    };
    let body_rig = validated(definition.body_rig, "body rig");
    let fighter_rig = validated(definition.fighter_rig, "fighter rig");
    let prepared = PreparedCharacterOverrides {
        id: definition.id.as_str().to_string(),
        display_name: definition.display_name,
        provider: definition.provider,
        lineage: definition.lineage,
        sheet: definition.sheet,
        portrait: definition.portrait,
        body: definition.body,
        hurtboxes: definition.hurtboxes,
        body_rig,
        fighter_rig,
        vitals: definition.vitals,
        death_traits: definition.death_traits,
        abilities: definition.abilities,
        locomotion: definition.locomotion,
        contact_damage: definition.contact_damage,
        autonomous_policy: definition.autonomous_policy.clone(),
        ranged_vfx: definition.ranged_vfx.clone(),
        techniques: definition.techniques.clone(),
        ranged_execution: definition.ranged_execution,
        provoked_profile_ref: definition.provoked_profile_ref.clone(),
        practice_target: definition.practice_target,
        empowered: definition.empowered,
        wallet_shield: definition.wallet_shield,
        starting_wallet: definition.starting_wallet,
        held_item: definition.held_item.clone(),
        dream_seed: definition.dream_seed,
        preserves_mirror_symmetry: definition.preserves_mirror_symmetry,
        mount: definition.mount,
        unmirrored: definition.unmirrored,
        carries: definition.carries,
        hands: definition.hands,
        moveset: definition.moveset,
        scaled_moves: definition.scaled_moves,
        fighter_body: definition.fighter_body,
        action_set: definition.action_set,
        motion_model: definition.motion_model,
        movement_tuning: definition.movement_tuning,
        cue_dependencies,
        vfx_dependencies,
        checked: bindings.checked(),
        // The COMPACT form, not the resolver's `Display`. That one appends every
        // available id so a single log line can be acted on without a debugger,
        // which is right for a log and wrong for a value stored per character:
        // one unresolved sheet carries 400 ids, and a guard listing several of
        // them buries its own verdict. The log already printed the long form.
        unresolved,
    };
    let checked = prepared.checked.clone();
    PreparedCharacter {
        prepared,
        report,
        checked,
    }
}

/// Fold one character's overrides against the catalog into a complete value.
///
/// `catalog: None` is a real composition, not a degraded one: a bare engine App
/// that registers characters and installs no catalog has nothing to inherit FROM,
/// which is the same answer as "this id is not in the catalog" — the case the
/// runtime already handled by installing the host compatibility kit.
/// What the fold resolves a character against, all published by catalog
/// assembly and read together so no road folds against part of the set.
#[derive(Clone, Default)]
pub(crate) struct CastAuthorities {
    catalog: Option<crate::actor::character_catalog::CharacterCatalog>,
    /// The POLICY authority, published beside the catalog.
    profiles: Option<crate::actor::character_catalog::BrainProfileRegistry>,
    declarations: Option<crate::actor::character_catalog::ProviderDeclarations>,
    held_items: crate::held_items::HeldItemCatalog,
}

impl CastAuthorities {
    fn from_world(world: &bevy::ecs::world::World) -> Self {
        use crate::actor::character_catalog as cc;
        Self {
            catalog: world.get_resource::<cc::CharacterCatalog>().cloned(),
            profiles: world.get_resource::<cc::BrainProfileRegistry>().cloned(),
            declarations: world.get_resource::<cc::ProviderDeclarations>().cloned(),
            held_items: crate::held_items::held_items(world).clone(),
        }
    }
}

/// A rig of the cast, ready to share. Preparation validated it, so this cannot
/// fail; the `expect` names the broken promise if it ever does.
fn prepared_rig(rig: crate::actor::BodyRigDefinition) -> std::sync::Arc<crate::actor::PreparedBodyRig> {
    std::sync::Arc::new(rig.prepare().expect("preparation keeps only a body rig that prepares"))
}

fn finalize_character(
    overrides: PreparedCharacterOverrides,
    authorities: &CastAuthorities,
) -> PreparedCharacterDefinition {
    use crate::brain::ActionSet;

    let catalog = authorities.catalog.as_ref();
    let profiles = authorities.profiles.as_ref();

    let PreparedCharacterOverrides {
        id,
        display_name,
        provider,
        lineage,
        sheet,
        portrait,
        body,
        hurtboxes,
        body_rig,
        fighter_rig,
        vitals,
        death_traits,
        abilities,
        locomotion,
        contact_damage,
        autonomous_policy,
        dream_seed,
        preserves_mirror_symmetry,
        mount,
        unmirrored,
        carries,
        hands,
        moveset,
        scaled_moves,
        fighter_body,
        action_set,
        techniques,
        motion_model,
        movement_tuning,
        cue_dependencies,
        vfx_dependencies,
        checked,
        unresolved,
        held_item,
        practice_target,
        empowered,
        wallet_shield,
        starting_wallet,
        ranged_vfx,
        ranged_execution,
        provoked_profile_ref,
    } = overrides;

    // Folded like health: a catalog row states a body's verbs too
    // (`abilities: Some([RunJump])`), and the Hall's Mary-O and Sanic author
    // theirs ONLY there. Left unfolded, the player road read the row while
    // every actor road read this field, so the same character could run as
    // the player and not as an NPC.
    let catalog_row = catalog.and_then(|catalog| catalog.get(&id));
    let voice = catalog.map(|catalog| catalog.voice(&id)).unwrap_or_default();
    let skin_of = catalog_row.and_then(|row| {
        row.generation.as_ref()?;
        row.form_of.as_deref().map(ambition_entity_catalog::CharacterId::new)
    });
    let techniques = techniques.unwrap_or_else(|| catalog_row.map_or_else(Vec::new, |row| row.techniques.clone()));
    let ranged_execution = ranged_execution
        .or_else(|| catalog_row?.ranged_execution)
        .unwrap_or(crate::brain::RangedExecution::MovesetVerb);
    // Provenance, folded like every other row fact.
    let lineage = lineage.or_else(|| {
        Some(Lineage {
            derived_from: Some(catalog_row?.derived_from.clone()?),
            generator_revision: None,
            source_fingerprint: None,
        })
    });
    let abilities = abilities.or_else(|| catalog?.ability_set(&id));
    let mut actor_abilities = abilities.unwrap_or_else(|| {
        use ambition_platformer2d_core::AbilitySet;
        let base = authorities.declarations.as_ref()
            .and_then(|d| d.actor_abilities(&provider))
            .unwrap_or(AbilitySet::NONE);
        catalog_row.map_or(base, |row| base.union(AbilitySet::compose(&row.actor_default_grants)))
    });
    // Swimming is the provider's rule, not one more grant: a list without
    // `Swim` says nothing about water.
    if catalog_row.and_then(|row| row.in_water).is_some() {
        actor_abilities.swim = false;
    } else if authorities.declarations.as_ref().is_some_and(|d| d.actors_swim(&provider)) {
        actor_abilities.swim = true;
    }
    let mut actor_footwork = authorities.declarations.as_ref()
        .map(|d| d.actor_footwork(&provider))
        .unwrap_or_default();
    if !catalog_row.is_some_and(|row| row.tumbles) {
        actor_footwork.tumble_speed = 0.0;
    }
    let own_provoked_profile = provoked_profile_ref
        .or_else(|| {
            let name = catalog_row?.provoked_profile.clone()?;
            Some(crate::brain::BrainProfileRef::new(name))
        });

    // THE KIT. Decided here once rather than by whichever construction path
    // reaches it first, and derived under the character's own `ranged_execution`
    // so every road that wears it inherits one answer to who owns the ranged
    // press.
    let authored_moveset = moveset.clone();
    let kit = match action_set {
        // The definition authored capabilities. Nothing else gets a vote.
        Some(set) => PreparedKit::Authored {
            moveset: derive_moveset(&id, &set, moveset, ranged_execution, strike_cues(catalog_row).as_ref(), catalog_row.and_then(|row| row.attack_clip.as_deref())),
            action_set: set,
        },
        //  the question is "does the catalog know this id" (AC6.3). It was
        // `playable_kit_source(&id)`, whose `Option<PlayableKitSource>` had one
        // variant and was therefore already only answering membership.
        None if catalog_row.is_some() && skin_of.is_none() => {
            let set = catalog
                .and_then(|catalog| {
                    let row = catalog.get(&id)?;
                    catalog.data().action_set_presets.get(&row.default_action_set)
                        .map(action_presets::action_set_from_preset)
                })
                .unwrap_or_else(|| {
                    // A known row whose preset does not resolve is malformed
                    // content. Reported ONCE here rather than every time a body
                    // wears it, and the body still gets a safe peaceful kit
                    // rather than silent host privileges.
                    bevy::log::error!(
                        "character `{id}` has a catalog row whose default_action_set does \
                         not resolve; preparing a safe peaceful kit"
                    );
                    ActionSet::peaceful()
                });
            PreparedKit::Authored {
                moveset: derive_moveset(&id, &set, moveset, ranged_execution, strike_cues(catalog_row).as_ref(), catalog_row.and_then(|row| row.attack_clip.as_deref())),
                action_set: set,
            }
        }
        // An id the catalog does not know, or no catalog at all: nobody authored
        // an action set. The body wears a peaceful set and exactly the moves the
        // character authored — nothing is decided later by a body.
        _ => PreparedKit::Unauthored {
            authored_moveset: moveset
                .map(|moveset| owned_by_execution(&id, moveset, ranged_execution)),
        },
    };

    // The art is asked once, here: a definition that names no sheet wears its
    // catalog row's, and only a catalog row can size a body from its sheet.
    // A registered definition's own answer, else its catalog row's, like the
    // health below. A game can then state a whole creature in its row.
    let locomotion = locomotion.or_else(|| catalog?.locomotion(&id));
    let contact_damage = contact_damage.or_else(|| catalog_row?.contact_damage);
    let autonomous_policy = autonomous_policy.or_else(|| {
        let row = catalog_row?;
        match (&row.autonomous_profile, &row.named_autonomous_profile) {
            (Some(profile), _) => Some(crate::actor::AutonomousPolicy::Inline(*profile)),
            (None, Some(name)) => Some(crate::actor::AutonomousPolicy::Named(
                crate::brain::BrainProfileRef::new(name.clone()),
            )),
            (None, None) => None,
        }
    });
    // See `resolve_autonomous_profile`: provider-relative, inline XOR named, and
    // a name nobody authored is a refusal.
    let autonomous_profile = resolve_autonomous_profile(&id, &provider, autonomous_policy.as_ref(), profiles);
    // The policy a provocation installs, with the id a binding records: the one
    // the character names for it, else its own way to fight, else its
    // provider's declared default, else none, and a character with none is not
    // provokable. The default is a fighter's, so only a body that can hurt
    // takes it: one with nothing to hit with chased its foe and did nothing.
    let named = |reference: &crate::brain::BrainProfileRef| {
        (resolve_named_profile(&id, &provider, reference, profiles), reference.resolve_in(&provider))
    };
    let provoked = match (&own_provoked_profile, autonomous_profile.filter(crate::brain::BrainProfile::fights)) {
        (Some(reference), _) => Some(named(reference)),
        (None, Some(own)) => Some((own, match &autonomous_policy {
            Some(crate::actor::AutonomousPolicy::Named(reference)) => reference.resolve_in(&provider),
            // An inline policy has no name of its own: its character's.
            _ => crate::brain::BrainProfileRef::new(format!("{id}.own")).resolve_in(&provider),
        })),
        (None, None) if kit.can_hurt() || contact_damage.is_some() => authorities.declarations.as_ref()
            .and_then(|declarations| declarations.provoked_profile(&provider)).map(named),
        (None, None) => None,
    };
    let death_traits = death_traits.or_else(|| catalog_row?.death_traits.clone());
    let mount = mount.or_else(|| catalog_row?.mount.clone());
    let hands = hands.or_else(|| catalog_row?.hands.clone());
    let dream_seed = dream_seed.or_else(|| catalog_row?.dream_seed);
    let held_item = held_item.or_else(|| catalog_row?.held_item.clone());
    let goods = catalog_row.map(|row| row.goods.clone()).unwrap_or_default();
    let ranged_vfx = ranged_vfx.or_else(|| catalog_row?.ranged_vfx.clone());
    let hurtboxes = hurtboxes.or_else(|| catalog_row?.hurtboxes.clone());
    let sheet = sheet.or_else(|| catalog_row?.manifest_target().map(str::to_string));
    // A trait that either the row or a registered definition can state.
    let practice_target = practice_target || catalog_row.is_some_and(|row| row.practice_target);
    let empowered = catalog_row.map_or(empowered, |row| empowered.with(row.empowered));
    let starting_wallet = starting_wallet.or_else(|| catalog_row.and_then(|row| row.starting_wallet));
    let wallet_shield = wallet_shield || catalog_row.is_some_and(|row| row.wallet_shield);
    let preserves_mirror_symmetry =
        preserves_mirror_symmetry || catalog_row.is_some_and(|row| row.preserves_mirror_symmetry);
    let unmirrored = unmirrored || catalog_row.is_some_and(|row| row.unmirrored);
    let mechanical = catalog_row.is_some_and(|row| {
        row.tags
            .iter()
            .any(|tag| MECHANICAL_BODY_TAGS.contains(&tag.as_str()))
    });
    let forms = catalog_row.and_then(|row| row.forms);
    let sheet_sizing = catalog_row.map(|row| SheetSizing {
        tuning: row.sprite_tuning,
        standing_height: row
            .standing_height
            .or_else(|| row.body_kind.default_standing_height()),
    });
    let mut prepared = PreparedCharacterDefinition {
        // HEALTH FOLDS LIKE EVERY OTHER KIT FIELD, and it is the last one
        // that did not. The catalog row has carried `max_health: Option<i32>`
        // with exactly this `None`-means-unauthored meaning since it was added,
        // and `session::setup` read it directly — so a registered character's
        // authored pool and a catalog row's authored pool were two authorities
        // that never met. Folding here is what lets ONE applier serve the worn
        // player and the seated fighter. Mass folds the same way.
        vitals: Vitals {
            max_health: vitals
                .max_health
                .or_else(|| catalog?.max_health(&id))
                // A pool of zero or less is dead on arrival and no author means
                // it. Clamped once, at the barrier, so no consumer has to.
                .map(|max| max.max(1)),
            mass: vitals.mass.or_else(|| catalog_row?.mass),
            poise: vitals.poise.or_else(|| catalog_row?.poise),
            ..vitals
        },
        // An authored model, else the policy the authored locomotion names,
        // else the catalog's. ⛔ The middle arm was missing: the catalog answers
        // only axis-swept or momentum, so every character authoring
        // `surface_walker` (all 18 shipped Puppy Slugs) was built a crawler and
        // switched back to axis-swept by the construction grant. Its params are
        // only a start: the actor integration refreshes them each tick from the
        // live tuning and the driver's policy.
        motion_model: motion_model
            .or_else(|| catalog?.custom_motion(&id))
            .or_else(|| {
                locomotion.filter(|locomotion| locomotion.surface_walker).map(|locomotion| {
                    ambition_platformer2d_core::MotionModelSpec::AdhesiveCrawler(
                        ambition_platformer2d_core::CrawlerParams {
                            crawl_speed: locomotion.run_speed,
                            ..Default::default()
                        },
                    )
                })
            })
            .unwrap_or_else(|| match catalog {
                Some(catalog) => catalog.motion_model_spec(&id),
                None => ambition_platformer2d_core::MotionModelSpec::AxisSwept(Default::default()),
            }),
        movement_tuning: movement_tuning.or_else(|| catalog?.axis_tuning(&id)),
        death_traits,
        abilities,
        actor_abilities,
        actor_footwork,
        // A prepared definition that still needs the catalog to say whether a body flies is only
        // partly prepared.
        //
        // `Option<bool>` still carries the distinction the field's own doc names, and
        // preparation is where silence becomes an ANSWER: `None` resolves to `Some(false)`, so
        // a prepared character is never mute about flight and no constructor downstream has a
        // second authority to consult.
        locomotion: locomotion.map(|locomotion| crate::actor::CharacterLocomotion {
            //  `body_kind` IS NOT LOCOMOTION AUTHORITY (,
            // ). This read
            // `locomotion.baseline_free_flight || body_kind(&id) == Floating`, so a
            // presentation/footprint enum decided whether a body flies — and
            // the character had no way to disagree, because `flies` was a
            // bare `bool` whose `false` meant "did not say".
            //
            //  `Floating` still answers a real question, and keeping that
            // straight is the whole fix: it supplies no
            // `default_standing_height`, meaning *the SHEET decides how tall
            // this is* — which is why the PCA's body is 68px and not the 48px
            // `Standard` hands out. Geometry and locomotion were coupled
            // through this one enum; only the locomotion edge is cut.
            //
            //  silence now resolves to GROUNDED, and the three characters
            // that genuinely fly say so on their own definitions (the parrot,
            // the burning shark, and both plane swarms).
            baseline_free_flight: Some(locomotion.baseline_free_flight.unwrap_or(false)),
            ..locomotion
        }),
        contact_damage,
        guards: catalog_row.map_or_else(Vec::new, |row| row.guards.clone()),
        autonomous_profile,
        ranged_vfx,
        ranged_execution,
        provoked_profile: provoked.as_ref().map(|(profile, _)| *profile),
        provoked_profile_id: provoked.map(|(_, id)| id),
        practice_target,
        empowered,
        wallet_shield,
        starting_wallet,
        held_item,
        goods,
        dream_seed,
        preserves_mirror_symmetry,
        mount,
        unmirrored,
        mechanical,
        forms,
        environmental_profile: catalog_row.map_or(Default::default(), |row| row.environmental_profile),
        carries,
        hands,
        authored_moveset,
        scaled_moves,
        fighter_body,
        // Resolve canonical identity during preparation from the definition's provider. Spawn
        // consumes the prepared identity and does not reinterpret authored references.
        id: ambition_entity_catalog::CharacterId::new(id),
        display_name,
        techniques,
        provider,
        lineage,
        skin_of,
        sheet,
        sheet_sizing,
        gesture_hand: catalog_row.map(|row| row.gesture_hand).unwrap_or_default(),
        ground_ring: catalog_row.map(|row| row.ground_ring).unwrap_or_default(),
        air_jump_vfx: catalog_row.and_then(|row| row.air_jump_vfx.clone()),
        cues: catalog_row.map(|row| row.cues.clone()).unwrap_or_default(),
        nameplate: catalog_row.is_none_or(|row| row.nameplate),
        petting: catalog_row.and_then(|row| row.petting.clone()),
        voice,
        rest_row: catalog_row.and_then(|row| row.rest_row.clone()),
        in_talk: catalog_row.map(|row| row.in_talk).unwrap_or_default(),
        form_of: catalog_row.and_then(|row| row.form_of.clone()),
        transform_clip: catalog_row.and_then(|row| row.transform_clip.clone()),
        portrait,
        body,
        hurtboxes,
        body_rig: body_rig.map(prepared_rig),
        fighter_rig: fighter_rig.map(prepared_rig),
        kit,
        cue_dependencies,
        vfx_dependencies,
        checked,
        unresolved,
    };
    // A match applies each scale to the moves this kit carries, so each scale
    // is checked here by the rule the match uses (`scale_moveset`), over the
    // same moves: a scale naming a move only the action set derives fits, and
    // a character with no moves reports every move a scale names.
    let scales: Vec<_> = prepared.scaled_moves.keys().copied().collect();
    let moves = prepared.kit.projectable_moveset().cloned().unwrap_or_default();
    for scale in scales {
        if let Err(problems) = prepared.scale_moveset(moves.clone(), scale) {
            prepared.unresolved.extend(problems.into_iter().map(|problem| format!("{}: {problem}", scale.0)));
        }
    }
    prepared
}

/// Resolve the character's autonomous policy.
///
/// Inline and named policies are mutually exclusive. Named references are
/// provider-qualified and an explicit missing reference is an error. If no
/// profile registry is assembled, shared policy resolution is unavailable.
fn resolve_autonomous_profile(
    id: &str,
    provider: &str,
    policy: Option<&crate::actor::AutonomousPolicy>,
    // Autonomous policy resolves from the profile registry, not the character
    // catalog; sharing a provider fragment does not merge those authorities.
    profiles: Option<&crate::actor::character_catalog::BrainProfileRegistry>,
) -> Option<crate::brain::BrainProfile> {
    // ⛔⛤ **THERE USED TO BE A FOURTH ARM HERE AND IT WAS A `panic!`.** Inline
    // and named arrived as two separate `Option`s, so `(Some(_), Some(_))` was
    // reachable and the only thing standing between it and a silent merge was a
    // crash at preparation, in a shipped build, for a state the TYPE handed the
    // author. `AutonomousPolicy` spells three cases and no more, so the refusal
    // has nothing left to refuse and this function has no way to fail on shape.
    match policy {
        None => None,
        Some(crate::actor::AutonomousPolicy::Inline(inline)) => Some(*inline),
        Some(crate::actor::AutonomousPolicy::Named(named)) => {
            Some(resolve_named_profile(id, provider, named, profiles))
        }
    }
}

/// Resolve a NAMED shared policy, or refuse.
///
/// ⛔ AN UNRESOLVED NAME IS AN ERROR, NOT AN ABSENCE. Resolving it to nothing
/// would leave the body on its archetype while the definition says otherwise.
fn resolve_named_profile(
    id: &str,
    provider: &str,
    named: &crate::brain::BrainProfileRef,
    profiles: Option<&crate::actor::character_catalog::BrainProfileRegistry>,
) -> crate::brain::BrainProfile {
    // An explicitly named profile must resolve. No registry is valid only for
    // characters that name no shared profile; treating an unresolved reference
    // as absence would contradict the authored definition.
    let profiles = profiles.filter(|profiles| !profiles.is_empty());
    let Some(profiles) = profiles else {
        panic!(
            "character `{id}` (provider `{provider}`) names the shared autonomous \
             profile `{named}`, and this composition published no profile registry \
             for it to live in. An explicitly named policy needs an authority to \
             resolve it — resolving it to nothing would leave this body on its \
             archetype while the definition says otherwise. Publish the provider's \
             `BrainProfileRegistry`, or author the profile inline"
        )
    };
    let resolved = named.resolve_in(provider);
    match profiles.get(&resolved) {
        Some(profile) => *profile,
        None => panic!(
            "character `{id}` (provider `{provider}`) names the autonomous profile \
             `{named}`, which resolves to `{resolved}` and is not published. An \
             explicitly named policy that does not exist is a content error, not an \
             absence — resolving it to nothing would leave this body on its \
             archetype while the definition says otherwise. Published: [{}]",
            profiles.ids().collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Take the ranged press away from a moveset whose body fires through the charge path.
///
/// Returns the verb bindings removed, in sorted order, for the caller to name.
///
/// The whole ranged FAMILY, not the base verb alone. `directional_verb_chain`
/// resolves a press through `ranged_air_forward` → `ranged_forward` →
/// `ranged_air` → `ranged`, so a moveset binding any suffixed form owns the press
/// for that direction exactly as the base form owns the neutral one. A guard
/// that watched only `"ranged"` would have let `ranged_air` through — the same
/// double-fire, one direction over, and invisible until somebody shot while
/// jumping.
///
/// Only the VERB bindings go. The move itself stays: a timeline nothing presses
/// is inert, and pruning it would delete authored content on the strength of a
/// reachability argument, which is the more expensive mistake. It keeps its cues
/// in the derived inventory, so the session loads a sound it will not play —
/// cheap, and honest about what the author wrote.
fn revoke_charge_owned_ranged(moveset: &mut MovesetContract) -> Vec<String> {
    let base = ambition_entity_catalog::RANGED_VERB;
    let prefix = format!("{base}_");
    let revoked: Vec<String> = moveset
        .verbs
        .keys()
        .filter(|verb| verb.as_str() == base || verb.starts_with(&prefix))
        .cloned()
        .collect();
    for verb in &revoked {
        moveset.verbs.remove(verb);
    }
    revoked
}

/// The sounds a character's strikes make ([`CharacterCues`](crate::actor::character_catalog::CharacterCues)).
/// A flyer that hangs before its dive (`dive_tell_s`) is heard telling then,
/// from its brain's beat, so its strike does not tell again as the bite
/// winds up: one warning per attack.
fn strike_cues(
    row: Option<&crate::actor::character_catalog::CharacterCatalogEntry>,
) -> Option<crate::actor::character_catalog::CharacterCues> {
    let row = row?;
    let mut cues = row.cues.clone();
    if row.autonomous_profile.as_ref().is_some_and(|profile| profile.tactics.dive_tell_s > 0.0) {
        cues.tell = None;
    }
    Some(cues)
}

/// An authored moveset if there is one, otherwise the moves the action set implies.
///
/// Deriving rather than leaving it empty is the other half of H1: a character can
/// legitimately author *what it can reach for* and leave the timelines to the
/// prefab builder, and a body that got the capability without the timeline
/// advertises an attack it cannot perform.
///
/// The public API does not require one: a definition may carry `action_set.special = Some(..)`
/// and no moveset at all, and `ActionSet ::special`'s own doc says the brain reads
/// `special.is_some()` to decide whether to press it while the execution "is a data-driven move
/// in the body's `ActorMoveset`".
///
/// Folding it here cannot double-fire: this branch runs ONLY when there is no
/// authored moveset, so there is no second declaration to collide with. A
/// persona that authored its moves still overrides everything derived.
fn derive_moveset(
    id: &str,
    action_set: &crate::brain::ActionSet,
    authored: Option<MovesetContract>,
    execution: crate::brain::RangedExecution,
    cues: Option<&crate::actor::character_catalog::CharacterCues>,
    attack_clip: Option<&str>,
) -> MovesetContract {
    //  THE LOW CRATE'S, not this monolith's. This read
    // `crate::combat::moveset::build_actor_moveset`, and `ambition_combat`
    // depends on `ambition_characters` — so preparation calling UP was the last
    // thing keeping the authoritative character model from following the model
    // down. The derivation lives in `crate::moveset_prefabs` now;
    // `ambition_combat` re-exports it, so its own call sites are unchanged.
    //
    // Under `ChargedProjectile` the charge path owns the ranged press, so the
    // ranged preset derives no move — the same rule the worn-kit compiler
    // applies to a borrowed match set (`ambition_combat::worn_kit`).
    let ranged = match execution {
        crate::brain::RangedExecution::ChargedProjectile => None,
        crate::brain::RangedExecution::MovesetVerb => action_set.ranged.as_ref(),
    };
    let mut derived = crate::moveset_prefabs::build_actor_moveset(
        None,
        action_set.melee.as_ref(),
        ranged,
        action_set.special.as_ref(),
    )
    .unwrap_or_default();
    if let Some(clip) = attack_clip {
        crate::moveset_prefabs::show_strikes_as(clip, &mut derived);
    }
    let mut moveset = owned_by_execution(id, overlay_authored_moves(derived, authored), execution);
    // The character's own sounds on its strikes, its authored moves' too.
    if let Some(cues) = cues {
        crate::moveset_prefabs::voice_moveset(cues, &mut moveset);
    }
    moveset
}

/// Enforce who owns the ranged press on a finished moveset: under
/// `ChargedProjectile` the charge path does, so any authored `ranged` verb
/// binding is dropped (reported) rather than letting one press fire twice.
/// Under `MovesetVerb` the moveset owns ranged and nothing is touched.
fn owned_by_execution(
    id: &str,
    mut moveset: MovesetContract,
    execution: crate::brain::RangedExecution,
) -> MovesetContract {
    if execution.charges_projectiles() {
        let revoked = revoke_charge_owned_ranged(&mut moveset);
        if !revoked.is_empty() {
            bevy::log::error!(
                "character `{id}` fires through the charge path \
                 (`ranged_execution: ChargedProjectile`) AND authored the ranged verb(s) \
                 {revoked:?}; one press would have fired both, so those verb bindings are \
                 DROPPED and the charge path keeps the press. Author `MovesetVerb` to own \
                 ranged from the moveset instead"
            );
        }
    }
    moveset
}

/// AUTHORED MOVES OVERLAY THE KIT'S, they do not REPLACE it.
///
/// Authored wins on collision, in both halves: naming a move id or a verb the
/// kit also produces is a deliberate statement about that one thing. A character
/// that authors an `"attack"` move means that swing rather than the derived one;
/// a character that authors none keeps whatever the kit folded.
///
/// This is the ONE statement of the rule. Preparation (above) and the worn-kit
/// compiler in `ambition_combat::worn_kit` each carried their own copy, and the
/// second was written after the first had "learned" the overlay — so the rule
/// was once true in one of them and silently total replacement in the other.
pub fn overlay_authored_moves(
    derived: MovesetContract,
    authored: Option<MovesetContract>,
) -> MovesetContract {
    let Some(authored) = authored else {
        return derived;
    };
    let authored_ids: std::collections::BTreeSet<&str> =
        authored.moves.iter().map(|mv| mv.id.as_str()).collect();
    let mut merged = MovesetContract {
        moves: authored.moves.clone(),
        verbs: derived.verbs,
    };
    merged.moves.extend(
        derived
            .moves
            .into_iter()
            .filter(|mv| !authored_ids.contains(mv.id.as_str())),
    );
    merged.verbs.extend(authored.verbs);
    merged
}

/// One character, prepared and finalized, outside an `App`.
#[cfg(any(test, feature = "test-support"))]
pub struct FinalizedCharacter {
    pub prepared: PreparedCharacterDefinition,
    pub report: BindingReport,
    pub checked: Vec<&'static str>,
}

#[cfg(any(test, feature = "test-support"))]
impl FinalizedCharacter {
    /// True when every reference preparation COULD check did resolve.
    pub fn is_clean(&self) -> bool {
        self.report.is_empty()
    }
}

/// Test-only finalization seam. Production finalization waits until the composition's catalog is
/// complete; exposing this path to production would permit order-dependent early folding.
#[cfg(any(test, feature = "test-support"))]
pub fn prepare_and_finalize_for_test(
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> FinalizedCharacter {
    prepare_and_finalize_against_for_test(definition, bindings, None)
}

/// The same, with a catalog to inherit from — the case the barrier exists for.
#[cfg(any(test, feature = "test-support"))]
pub fn prepare_and_finalize_against_for_test(
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
    catalog: Option<&crate::actor::character_catalog::CharacterCatalog>,
) -> FinalizedCharacter {
    //  a fixture that hands over a catalog is modelling a composition that
    // assembled one, and assembly publishes the policy registry beside it — so
    // the profiles come from the SAME source rather than being absent, which
    // would silently exercise the no-registry branch.
    let profiles = catalog.map(|catalog| {
        crate::actor::character_catalog::BrainProfileRegistry::from_catalog_for_test(
            //  the provider a fixture's own characters name, so a
            // provider-relative policy reference resolves the way it will in
            // production rather than only when the key happens to be bare.
            &definition.provider,
            catalog,
        )
    });
    let PreparedCharacter {
        prepared, report, ..
    } = prepare_character(definition, bindings);
    let checked = prepared.checked.clone();
    let authorities = CastAuthorities {
        catalog: catalog.cloned(),
        profiles,
        declarations: None,
        held_items: Default::default(),
    };
    FinalizedCharacter {
        prepared: finalize_character(prepared, &authorities),
        report,
        checked,
    }
}

/// The cast a barrier publishes for `definitions` against `catalog`: each
/// authored definition folded over its row, and every row nobody authored
/// prepared as its bare definition.
#[cfg(any(test, feature = "test-support"))]
pub fn prepare_cast_for_test(
    catalog: &crate::actor::character_catalog::CharacterCatalog,
    definitions: impl IntoIterator<Item = CharacterDefinition>,
) -> PreparedCharacterRegistry {
    let authored = definitions
        .into_iter()
        .map(|definition| {
            let staged = prepare_for_registration(definition, &CharacterBindings::default()).staged;
            (ambition_entity_catalog::CharacterId::new(staged.id()), staged)
        })
        .collect();
    // The same rule as `prepare_and_finalize_against_for_test`: a fixture that
    // hands over a catalog models a composition that assembled it, and assembly
    // publishes the catalog's policies beside it, under each provider in the cast.
    let cast = cast_with_catalog_rows(authored, Some(catalog));
    let profiles = crate::actor::character_catalog::BrainProfileRegistry::from_catalog_under_for_test(
        cast.iter().map(StagedCharacter::provider),
        catalog,
    );
    let authorities = CastAuthorities {
        catalog: Some(catalog.clone()),
        profiles: Some(profiles),
        declarations: None,
        held_items: Default::default(),
    };
    finalize_cast(
        cast,
        &authorities,
        CharacterCatalogGeneration::default(),
    )
}

/// Prepared character authority keyed by stable id.
///
/// Authored definition values override catalog fallbacks for kit fields; `None`
/// means use the catalog value, while `Some(empty)` is an explicit empty value.
/// Sprite declarations, cue authorization, presentation source, moveset,
/// hurtbox, action set, and motion model are derived from this registry. Display
/// metadata and remaining catalog tuning stay catalog-owned.
#[derive(bevy::prelude::Resource, Debug, Clone, Default)]
pub struct PreparedCharacterRegistry {
    definitions: ambition_platformer2d_core::snapshot::canonical::PreparedValue<CharacterDefinitions>,
    generation: CharacterCatalogGeneration,
}

#[derive(Debug, Clone, Default)]
struct CharacterDefinitions {
    // Body lookups use hash keys; the order cache serves sorted iteration.
    by_id: bevy::platform::collections::HashMap<ambition_entity_catalog::CharacterId, PreparedCharacterDefinition>,
    order: Vec<ambition_entity_catalog::CharacterId>,
    empowerments: bevy::platform::collections::HashMap<ambition_entity_catalog::CharacterId, crate::actor::Empowerment>,
}

impl serde::Serialize for CharacterDefinitions {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.by_id.iter())
    }
}

/// Which version of the cast a value was built from.
///
/// One generation per publication, carried across rebuilds — a counter that restarted would
/// republish generation 1 over a body stamped with generation 1 from the previous cast, and every
/// staleness check would read "still current".
///
/// A monotonic counter, not a hash: two registries with identical contents
/// assembled at different times are legitimately different generations, and a
/// consumer caching against a hash would silently keep a value across a
/// replacement that happened to produce the same cast. Cheap enough to stamp,
/// and it is rollback-safe because it only ever moves forward within a session
/// and is rebuilt with the registry on a load.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CharacterCatalogGeneration(u64);

impl CharacterCatalogGeneration {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for CharacterCatalogGeneration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cast generation {}", self.0)
    }
}

impl PreparedCharacterRegistry {
    /// Which version of the cast this is.
    ///
    /// Increments on every published change. A consumer that derived something
    /// from the registry can hold this beside it and know, cheaply and without
    /// comparing contents, whether its derivation is still about the cast that
    /// exists now.
    pub fn generation(&self) -> CharacterCatalogGeneration {
        self.generation
    }

    /// Whether both casts share the same retained definitions.
    pub fn shares_definitions(&self, other: &Self) -> bool {
        std::ptr::eq(&*self.definitions, &*other.definitions)
    }

    /// Identity of the retained definitions, independent of local publication history.
    pub fn mechanics_digest(&self) -> Result<u64, ambition_platformer2d_core::snapshot::canonical::Error> {
        self.definitions.digest()
    }

    /// Start computing [`Self::mechanics_digest`] on another thread. The digest
    /// is cached on the shared version, so a reader that asks before the thread
    /// is done waits for it instead of encoding again.
    pub fn mechanics_digest_in_background(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let definitions = self.definitions.clone();
            let _ = std::thread::Builder::new()
                .name("character-digest".into())
                .spawn(move || drop(definitions.digest()));
        }
    }

    pub fn get(&self, id: &str) -> Option<&PreparedCharacterDefinition> {
        self.definitions.by_id.get(id)
    }

    /// The continuous empowerment granted by a prepared form.
    pub fn empowerment(&self, id: &str) -> crate::actor::Empowerment {
        self.definitions.empowerments.get(id).copied().unwrap_or_default()
    }

    pub fn ids(&self) -> impl ExactSizeIterator<Item = &str> {
        self.definitions.order.iter().map(ambition_entity_catalog::CharacterId::as_str)
    }

    /// The definitions in id order.
    fn definitions(&self) -> impl Iterator<Item = &PreparedCharacterDefinition> {
        self.definitions.order.iter().map(|id| &self.definitions.by_id[id])
    }

    /// The stable id of the character presented under `display_name`.
    ///
    /// The registration seam is the ONLY place a registered-only character's
    /// display name is written down, and rooms, LDtk entities and roster entries
    /// all legitimately name characters that way. Without this the alias is
    /// resolvable exclusively through the sprite table — which forgets it once the
    /// sheet decodes, and does not exist at all in an art-free build.
    ///
    /// A linear scan: the registry is a per-composition cast list (single digits
    /// to low tens), and a second index would be a second thing to keep true.
    pub fn id_for_display_name(&self, display_name: &str) -> Option<&str> {
        self.definitions()
            .find(|prepared| prepared.display_name == display_name)
            .map(|prepared| prepared.id.as_str())
    }

    pub fn len(&self) -> usize {
        self.definitions.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.by_id.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &PreparedCharacterDefinition)> {
        self.definitions.order.iter().map(|id| (id.as_str(), &self.definitions.by_id[id]))
    }

    /// The union of every prepared character's derived cue inventory.
    ///
    /// §4.6: this is the CAST's contribution to a session's authorized set, not
    /// the whole of it — stage, ruleset, announcer, world-object, UI and shell
    /// dependencies join it at session level.
    pub fn cast_cue_dependencies(&self) -> BTreeSet<&str> {
        self.definitions()
            .flat_map(PreparedCharacterDefinition::cue_dependencies)
            .collect()
    }

    /// Publish a prepared definition directly.
    ///
    /// Named for what it is: the registration seam is the door (it rejects
    /// duplicate ids and ambiguous display names), and this is the hatch a
    /// focused test uses when it wants a registry without an `App`.
    ///
    ///  behind `test-support`, and that feature is what keeps it off the
    /// production surface now that the callers are in another crate. It was
    /// `#[cfg(test)] pub(crate)`, which is stronger — but `#[cfg(test)]` items
    /// do not cross a crate boundary, and the alternative was making the hatch
    /// an ordinary `pub` method, which is the mechanical relocation deciding the
    /// public architecture (P1.7 sub-case (b)).
    #[cfg(any(test, feature = "test-support"))]
    pub fn insert_prepared(&mut self, prepared: PreparedCharacterDefinition) {
        let generation = self.generation;
        // ⛔⛔ THIS ONE REPLACES, AND THAT IS THE RULING RATHER THAN AN
        // OVERSIGHT — measured 2026-09-05 by making it refuse and counting what
        // fell. FOUR tests, and their names are the whole argument:
        // `deleting_an_override_in_a_hot_reload_gives_the_body_its_own_numbers_back`,
        // `a_new_cast_generation_refreshes_a_seated_fighters_kit`,
        // `a_character_that_stops_authoring_hurtboxes_has_them_retracted`,
        // `replacing_the_cast_reprojects_a_body_wearing_the_same_character`.
        // ⇒ Every one of them re-registers ONE id on purpose, because that is
        // what a hot reload IS, and refusing the second write would pin the
        // registry to the pre-reload definition — the opposite of the defect a
        // silent-overwrite audit is looking for.
        //
        // ⭐ THE TWO ROADS ANSWER DIFFERENTLY AND BOTH ARE RIGHT. The PRODUCTION
        // door (`register_character`) refuses a duplicate as
        // `CharacterRegistrationError::DuplicateId`, because there a second
        // write means two PROVIDERS claimed one stable id and somebody has to
        // lose. Here a second write means the SAME author published again, which
        // is a republication and is the line directly below.
        //
        // ⚠ What that costs, said in place: a fixture that registers two
        // genuinely different characters under one id keeps the second silently.
        // Nothing distinguishes that from a reload, and it cannot — the hatch
        // sees one definition, not an intent.
        self.insert(prepared);
        // Each hatched insert is its own publication: a test using the hatch has
        // no barrier to publish for it.
        self.stamp_after(generation);
    }

    fn insert(&mut self, prepared: PreparedCharacterDefinition) -> Option<String> {
        let id = prepared.id.clone();
        let definitions = self.definitions.make_mut();
        if let Err(at) = definitions.order.binary_search(&id) {
            definitions.order.insert(at, id.clone());
        }
        if prepared.empowered == crate::actor::Empowerment::none() {
            definitions.empowerments.remove(&id);
        } else {
            definitions.empowerments.insert(id.clone(), prepared.empowered);
        }
        match definitions.by_id.insert(id, prepared) {
            Some(previous) => Some(previous.provider),
            None => None,
        }
    }

    /// Stamp this registry as the publication that follows `previous`.
    ///
    /// It takes the previous generation rather than starting from its own zero,
    /// and that is the load-bearing part: a rebuilt registry is a fresh
    /// `Default`, so without this a hot reload would republish generation 1 over
    /// a body stamped with generation 1 from the PREVIOUS cast, and every
    /// staleness check would read "still current". A monotonic counter that
    /// restarts is worse than no counter, because it looks like one.
    fn stamp_after(&mut self, previous: CharacterCatalogGeneration) {
        self.generation = CharacterCatalogGeneration(previous.0 + 1);
    }
}

/// Why a character could not be published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CharacterRegistrationError {
    BlankId,
    /// Two providers authored the same stable id. Not a merge: a stable id is the
    /// thing saves, replays, and the network key on, so a silent last-one-wins
    /// would make two sessions disagree about who a character is.
    DuplicateId {
        character_id: String,
        first_provider: String,
        second_provider: String,
    },
    /// Two DIFFERENT characters present under the same display name.
    ///
    /// Rejected rather than disambiguated, for the same reason as a duplicate id:
    /// picking a winner means two authorities can pick differently.
    AmbiguousDisplayName {
        display_name: String,
        first_id: String,
        second_id: String,
    },
}

impl std::fmt::Display for CharacterRegistrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BlankId => write!(f, "a character definition has a blank id"),
            Self::DuplicateId {
                character_id,
                first_provider,
                second_provider,
            } => write!(
                f,
                "character `{character_id}` is authored by both `{first_provider}` and \
                 `{second_provider}`; a stable id is what saves, replays, and peers key on, \
                 so one of them must be renamed (a crossover variant is its own product with \
                 its own id — see §4.3)"
            ),
            Self::AmbiguousDisplayName {
                display_name,
                first_id,
                second_id,
            } => write!(
                f,
                "`{first_id}` and `{second_id}` both present as `{display_name}`. Content                  addresses characters by display name — a room's `enemy.name`, an                  interactable's `character_id`, a roster entry — and the registry, the                  catalog, and the sprite alias table each resolve that name their own way,                  so an ambiguous one can stage one character and decode another's art.                  Give one of them a distinct display name"
            ),
        }
    }
}

impl std::error::Error for CharacterRegistrationError {}

/// Prepared character state held behind the registration/finalization barrier.
///
/// Production callers contribute definitions and read the finished
/// [`PreparedCharacterRegistry`]; the private lifecycle controls when staged
/// definitions are folded. The accessors below expose only identity needed for
/// duplicate validation before staging completes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StagedCharacter {
    inner: PreparedCharacterOverrides,
}

impl StagedCharacter {
    /// The stable id this registration will publish under.
    fn id(&self) -> &str {
        &self.inner.id
    }

    /// The display name this registration claims.
    fn display_name(&self) -> &str {
        &self.inner.display_name
    }

    /// Which provider authored it — the answer a rejected duplicate id owes its
    /// caller ("`x` was already registered by `y`").
    fn provider(&self) -> &str {
        &self.inner.provider
    }
}

/// What [`prepare_for_registration`] hands back: the staged value and what
/// preparation could and could not verify.
pub(crate) struct StagedRegistration {
    /// The partial. Opaque — see [`StagedCharacter`].
    pub(crate) staged: StagedCharacter,
    /// Every reference a resolver was supplied for and could not resolve.
    report: BindingReport,
}

/// Validate and flatten one authored definition, without folding it.
///
/// The first half of registration. It is a pure function of its arguments — no
/// catalog, no baked globals — which is what lets the same definition prepare
/// identically in every build. What it CANNOT do is inherit, because the catalog
/// is not knowable at registration time; that is [`finalize_cast`]'s job and the
/// whole reason the two are separate.
pub(crate) fn prepare_for_registration(
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> StagedRegistration {
    let PreparedCharacter {
        prepared, report, ..
    } = prepare_character(definition, bindings);
    StagedRegistration {
        staged: StagedCharacter { inner: prepared },
        report,
    }
}

/// Fold a whole staged cast against the assembled catalog, transactionally.
///
/// The second half. It takes the cast rather than one character on purpose: the
/// registry it returns is published in one write, so a reader can never observe
/// a registry holding half of one generation.
///
/// `previous` is the generation the outgoing registry was stamped with, so the
/// new one sorts after it — a cast hot reload must be distinguishable from the
/// boot cast by more than its contents.
fn finalize_cast(
    staged: impl IntoIterator<Item = StagedCharacter>,
    authorities: &CastAuthorities,
    previous: CharacterCatalogGeneration,
) -> PreparedCharacterRegistry {
    let mut registry = PreparedCharacterRegistry::default();
    for character in staged {
        registry.insert(finalize_character(character.inner, authorities));
    }
    registry.stamp_after(previous);
    registry
}

/// The cast a barrier folds: every authored definition, plus a BARE one for
/// each catalog row nobody authored.
///
/// A catalog row is a character already: an id, a provider, art, and the row's
/// facts. Left out of the cast, a body wearing one had no prepared entry, so its
/// readers asked the catalog again at wear time, and its provider's declarations
/// (actor abilities, the provoked policy) reached only authored characters. A
/// bare definition authors nothing, so the ordinary fold gives it exactly its
/// row plus its provider's declarations, and the registry answers for every id
/// the catalog knows.
///
/// Not written into [`StagedCharacterOverrides::by_id`]: that table is what
/// providers AUTHORED, and a revision compares against it.
fn cast_with_catalog_rows(
    authored: BTreeMap<ambition_entity_catalog::CharacterId, StagedCharacter>,
    catalog: Option<&crate::actor::character_catalog::CharacterCatalog>,
) -> Vec<StagedCharacter> {
    let mut cast = authored;
    for (id, entry) in catalog.into_iter().flat_map(|catalog| catalog.iter()) {
        cast.entry(ambition_entity_catalog::CharacterId::new(id.as_str()))
            .or_insert_with(|| {
                let bare = CharacterDefinition::new(
                    id.as_str(),
                    entry.display_name.as_str(),
                    entry.provider.as_str(),
                );
                // The art its row names, as a provider's own bare registration
                // states it.
                let bare = match entry.manifest_target() {
                    Some(sheet) => bare.with_sheet(sheet),
                    None => bare,
                };
                prepare_for_registration(bare, &CharacterBindings::default()).staged
            });
    }
    cast.into_values().collect()
}

// ─────────────────────────────────────────────────────────────────────────────
// THE LIFECYCLE. Staging, the barrier, and the fold it closes over.
//
// The only structure that makes early folding unspellable by ordinary production code is the one
// where the fold and the thing that decides WHEN to fold are the same module's private business.
//
// What crosses the boundary instead is intent: `stage_authored_character` (a
// contribution) and `PreparedCharacterRegistry` (the finished read). A host that
// wants to enrich a registration — the engine's baked sheet and portrait
// vocabularies, say — does that to the `CharacterBindings` it passes IN, which is
// why `ambition_platformer2d_actor::character_runtime` still owns
// `with_engine_vocabularies` and this crate has never heard of a sprite sheet.
// ─────────────────────────────────────────────────────────────────────────────

/// The single registration seam. (§4.1)
///
/// Prepares the definition and stages it for the barrier. A provider makes ONE
/// call and does not have to know that sheets, cues, and gameplay numbers are
/// consumed by different subsystems.
///
/// # Registration is DECLARATIVE — it does not load anything
///
/// The binding report is logged rather than returned as an error: see
/// `prepare_character` for why an unresolved reference degrades loudly instead of
/// Canonical generation material for the cast this App staged, or `None` if it
/// staged none.
///
/// ⛔ THE PRE-FOLD SOURCE, not the published registry — see
/// `StagedCharacterOverrides::deterministic_dump` for why the fold is the wrong
/// material. Read by the provider preparation to bind the prepared cast into
/// `PreparedContentIdentity`.
pub fn staged_cast_declaration(
    world: &bevy::ecs::world::World,
) -> Option<Result<String, String>> {
    world
        .get_resource::<StagedCharacterOverrides>()
        .map(StagedCharacterOverrides::deterministic_dump)
}

/// refusing.
pub fn stage_authored_character(
    app: &mut bevy::app::App,
    definition: CharacterDefinition,
    bindings: &CharacterBindings,
) -> Result<(), CharacterRegistrationError> {
    if definition.id.as_str().trim().is_empty() {
        return Err(CharacterRegistrationError::BlankId);
    }
    if !app.is_plugin_added::<CharacterPreparationPlugin>() {
        app.add_plugins(CharacterPreparationPlugin);
    }
    let provider = definition.provider.clone();
    let StagedRegistration {
        staged: prepared,
        report,
    } = prepare_for_registration(definition, bindings);
    let id = prepared.id().to_string();

    // Transactional: every check reads the staged table as it stands, and the
    // insert is the one write, after them. A rejected registration leaves the
    // previous authority untouched. (It used to clone the whole table per
    // registration, which made staging a cast quadratic in its size.)
    let staged_so_far = app.world().get_resource::<StagedCharacterOverrides>();
    if staged_so_far.is_some_and(|staged| staged.finalized) {
        panic!(
            "character `{id}` was registered after the preparation barrier closed. \
             Authoring is a `Plugin::build` operation: a contribution that arrives \
             after finalization would be folded against a catalog the published cast \
             was already built without, so half the session would know a character the \
             other half does not. A later cast change is a separate explicit \
             transaction: stage it with `stage_character_revision` and apply it with \
             `activate_staged_revision` at a session boundary, which admits the edit \
             and keeps the last-good cast if it is refused."
        );
    }
    // A display name already spoken for by a DIFFERENT id is rejected before the
    // insert, so the registry can never hold the ambiguity that
    // `id_for_display_name` would then have to resolve arbitrarily.
    if let Some(staged) = staged_so_far {
        if let Some(first_id) = staged.id_for_display_name(prepared.display_name()) {
            if first_id != prepared.id() {
                return Err(CharacterRegistrationError::AmbiguousDisplayName {
                    display_name: prepared.display_name().to_string(),
                    first_id: first_id.to_string(),
                    second_id: prepared.id().to_string(),
                });
            }
        }
        if let Some(first) = staged.by_id.get(&ambition_entity_catalog::CharacterId::new(prepared.id())) {
            return Err(CharacterRegistrationError::DuplicateId {
                character_id: id,
                first_provider: first.provider().to_string(),
                second_provider: provider,
            });
        }
    }
    app.world_mut()
        .get_resource_or_insert_with(StagedCharacterOverrides::default)
        .insert(prepared);

    if !report.is_empty() {
        report.log(&format!("preparing character `{id}`"));
    }
    Ok(())
}

/// What providers have authored, before the catalog exists to fold against.
///
/// The preparation-phase half of the registry. Holds partial values and is
/// consumed by `CharacterPreparationPlugin::finish`.
///
///  PRIVATE, and that is the barrier's second half. A resource this crate does not export
/// cannot be read, taken, or reconstructed by a host — so there is no route to a
/// `StagedCharacter` at all outside this module, let alone to folding one.
#[derive(bevy::ecs::resource::Resource, Debug, Clone, Default)]
pub struct StagedCharacterOverrides {
    /// The authored, pre-fold definitions — THE SOURCE, retained past the
    /// barrier rather than consumed by it.
    ///
    /// ⛔⛤ **THE BARRIER USED TO `std::mem::take` THIS, AND THE TAKE WAS
    /// INCIDENTAL.** Idempotence is owned by [`Self::finalized`], added
    /// precisely because the consumption made a second barrier call republish an
    /// empty registry. So nothing depended on the table being emptied — and
    /// emptying it destroyed the only flattened pre-fold definition in the
    /// process, which is exactly what a MOVESET-ONLY revision needs.
    ///
    /// ⚠ **A SAFEGUARD THAT OUTLIVES ITS REASON BECOMES A CONSTRAINT NOBODY
    /// CHOSE.** Reconstructing a definition from `PreparedCharacterDefinition`
    /// plus the catalog is not possible: `autonomous_profile_ref` and
    /// `action_set` are lost outright, and `motion_model`, `movement_tuning`,
    /// `vitals.max_health` and `locomotion.baseline_free_flight` are FOLDED —
    /// "authored nothing" and "authored exactly the row's value" become the same
    /// prepared value.
    ///
    /// ⛔⛔ **SO THIS IS THE AUTHORITY AND THE REGISTRY IS ITS FOLD**, which is
    /// only true while every activated revision writes back here. A revision
    /// that published to the registry alone would leave this stale, and the NEXT
    /// revision would silently revert it — two authorities, drifting, with the
    /// drift invisible until somebody revised twice.
    ///
    /// ⚠ MEMORY: the whole cast's pre-fold overrides now stay resident. MEASURED
    /// nowhere; the shipped host prepares 58 characters, and if that ever matters
    /// the answer is to shrink what an override holds, not to go back to
    /// destroying it.
    by_id: BTreeMap<ambition_entity_catalog::CharacterId, StagedCharacter>,
    /// Set when the barrier closes, so a late contribution is a panic rather than
    /// a value nobody will ever fold.
    finalized: bool,
    /// WHICH ROAD CLOSED IT: `true` when the fold was handed a
    /// [`ambition_entity_catalog::TechniqueSupport`] and therefore CHECKED the
    /// authored effects, `false` when the unchecked backstop won the race.
    ///
    /// ⛔⛔ **THE ORDERING GUARANTEE HAD NO WITNESS UNTIL THIS.** The checked
    /// fold and the backstop are two systems racing a `finalized` flag, so the
    /// ORDER is the entire guarantee — and if the backstop won, admission simply
    /// would not happen. Nothing could see that: the app-level admission guard
    /// re-derives `admit_at` itself against `InstalledTechniques`, so it passes
    /// whether or not the barrier ever consulted them. A silent bypass that
    /// every test agrees with is exactly what this packet exists to remove.
    closed_with_admission: bool,
}

impl StagedCharacterOverrides {
    /// Produce deterministic identity material for the staged character cast.
    ///
    /// Serialize the complete pre-fold authored entries as ordered RON.
    /// Do not use `Debug`, hand-picked mechanical fields, or a lossy
    /// folded registry. Refuse on serialization failure: an error
    /// message is not a valid fingerprint for a prepared generation.
    pub fn deterministic_dump(&self) -> Result<String, String> {
        use bevy::tasks::{AsyncComputeTaskPool, ParallelSlice, TaskPool};
        // Each character's text is its own, so the pool writes them and the
        // parts are joined in id order.
        let cast: Vec<_> = self.by_id.iter().collect();
        let parts = cast.par_splat_map(AsyncComputeTaskPool::get_or_init(TaskPool::default), None, |_, cast| {
            let mut out = String::new();
            for (id, staged) in cast {
                let rendered = ron::to_string(&staged.inner).map_err(|error| {
                    format!(
                        "the staged cast cannot be rendered as canonical generation \
                         material: character `{}`: {error}",
                        id.as_str()
                    )
                })?;
                out.push_str(id.as_str());
                out.push('=');
                out.push_str(&rendered);
                out.push('\n');
            }
            Ok(out)
        });
        parts.into_iter().collect::<Result<String, String>>()
    }

    fn id_for_display_name(&self, display_name: &str) -> Option<&str> {
        self.by_id
            .values()
            .find(|staged| staged.display_name() == display_name)
            .map(StagedCharacter::id)
    }

    /// Returns the previous author when the id was already spoken for.
    fn insert(&mut self, staged: StagedCharacter) -> Option<String> {
        self.by_id
            .insert(staged.id().to_string().into(), staged)
            .map(|previous| previous.provider().to_string())
    }
}

/// Bevy runs every plugin's `build` during registration and every `finish` once
/// all of them are ready. That ordering is the whole reason this is a plugin
/// rather than a startup system or an eager fold at registration time: a provider
/// registering its cast before the App installs `CharacterCatalog` would otherwise
/// inherit an empty row and bake the absence in permanently. Which provider goes
/// first is a composition detail no provider can see.
///
/// Installed automatically by [`stage_authored_character`].
///
///  `App::update` does not run `finish` — Bevy's runners do. A hand-driven
/// App (every headless test, every fixture, every tool in this repository) must
/// call `ambition_platformer2d_runtime::finalize` or it will have a staged cast
/// and no published one. That is not silent: `PreparedCharacterRegistry` is
/// absent rather than empty, and absent already means "no registered characters"
/// to every consumer.
pub struct CharacterPreparationPlugin;

impl bevy::app::Plugin for CharacterPreparationPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.init_resource::<StagedCharacterOverrides>();
        // THE BACKSTOP, for the apps Bevy's runner never touches.
        //
        // `App::update` does not run `finish` — runners do — and this repository drives
        // `update` by hand almost everywhere: every headless test, the external-consumer
        // fixture, the rollback harnesses, the tools.
        //
        // Not a second authority: it calls the SAME finalizer, guarded by the
        // same `finalized` flag, so whichever trigger fires first wins and the
        // other is a no-op. And it is not a weaker barrier — `PreStartup` runs
        // after every plugin's `build`, which is the entire ordering hazard
        // `finish` exists to remove. What `finish` still buys is that the
        // registry exists before ANY system runs, including `Startup`.
        use bevy::ecs::schedule::IntoScheduleConfigs as _;
        app.add_systems(
            bevy::app::PreStartup,
            close_preparation_barrier.in_set(PreparationBarrier),
        );
    }

    fn finish(&self, app: &mut bevy::app::App) {
        // ⛔⛔⛔ THE BACKSTOP STANDS DOWN WHEN A CHECKED CLOSER EXISTS, AND
        // BEFORE THIS IT DID NOT — WHICH WAS A PRODUCTION BYPASS, NOT A RACE.
        //
        // The comment on `build` above said *"whichever trigger fires first wins
        // and the other is a no-op"*, and treated that as a mitigation. It is the
        // defect. Bevy's runner does `finish()` → `cleanup()` → the first
        // `update()`, and `PreStartup` lives inside that first update — so in
        // every app that reaches `App::run` (the windowed game and the browser
        // composition both do, through `cli.rs`) **the same trigger always fires
        // first, and it is the unchecked one.** Every authored effect in the
        // shipped game was published without being checked against the
        // techniques its composition installs.
        //
        // ⚠ AND EVERY GUARD AGREED, BECAUSE THEY ALL DRIVE `update()` BY HAND.
        // `App::update` does not run `finish`, so a hand-driven fixture lets the
        // checked `PreStartup` system win a race it loses in production. The
        // witness that says so is
        // `the_barrier_closes_through_the_checked_road_under_the_real_lifecycle`,
        // which differs from its green sibling only by calling `finish()` and
        // `cleanup()` first. **Same assertion, two orderings, opposite verdicts.**
        // (GPT review, 2026-09-10.)
        //
        // ⇒ ONE AUTHORITY, DECLARED. A composition that installs technique
        // handlers calls `checks_authored_effects_at_the_barrier`, and this
        // backstop then does nothing at all rather than racing it. What is lost
        // is that the registry no longer exists during a LATER PLUGIN'S `finish`
        // — `PreStartup` still runs before `Startup`, so no SYSTEM can tell.
        if app
            .world()
            .contains_resource::<ChecksAuthoredEffectsAtTheBarrier>()
        {
            return;
        }
        finalize_prepared_cast(
            app.world_mut(),
            &ambition_entity_catalog::TechniqueSupport::default(),
        );
    }
}

/// **This composition will close the preparation barrier through the CHECKED
/// road, so the unchecked backstop must not.**
///
/// ⛔ Inserted during `build`, read during `finish`. Bevy runs every plugin's
/// `build` before any plugin's `finish`, so a composition can declare this from
/// any plugin in any registration order and
/// `CharacterPreparationPlugin::finish` is guaranteed to see it. **That is the
/// whole reason this is a resource rather than a construction parameter** — the
/// declaring crate and the declared-about crate cannot see each other's plugin
/// order.
#[derive(bevy::prelude::Resource, Debug, Default, Clone, Copy)]
pub struct ChecksAuthoredEffectsAtTheBarrier;

/// Declare that this composition closes the preparation barrier with an
/// admission check, so the unchecked backstop stands down.
///
/// ⚠ **A COMPOSITION THAT CALLS THIS OWES A CLOSER.** Nothing else folds the
/// cast afterwards: if the caller does not actually install a system that closes
/// the barrier before `Startup`, `PreparedCharacterRegistry` is absent and every
/// consumer reads "no registered characters". Call it from the same `build` that
/// adds the closing system, never on its own.
pub fn checks_authored_effects_at_the_barrier(app: &mut bevy::app::App) {
    app.insert_resource(ChecksAuthoredEffectsAtTheBarrier);
}

/// Did the preparation barrier close through the CHECKED road?
///
/// `false` means the unchecked backstop folded the cast — legitimate in a
/// composition that installs no techniques, and a silent bypass in one that
/// does. ⭐ Exported because the resource behind it is deliberately private and
/// a host cannot otherwise tell which of the two racing systems won.
pub fn barrier_closed_with_admission(world: &bevy::ecs::world::World) -> bool {
    world
        .get_resource::<StagedCharacterOverrides>()
        .is_some_and(|staged| staged.closed_with_admission)
}

/// **WHERE THE PREPARATION BARRIER CLOSES.** A host that admits authored
/// techniques runs its checked fold BEFORE this set; the unchecked backstop is
/// inside it.
///
/// ⛔⛔ **PUBLISHED BECAUSE A SEQUENCING FACT BELONGS TO THE CRATE THAT OWNS
/// IT.** `combat_schedule` needs its admitting barrier to close first, and it
/// said so with `.before(ambition_characters::prepared::close_preparation_barrier)`
/// — a foreign crate ordering against another crate's private function path.
/// That reached across the boundary for a fact this crate is the authority on,
/// and it moved the foreign-ordering ratchet 77 → 78; the ratchet is a RATCHET
/// and its own comment forbids re-baselining upward to make a new edge green,
/// which is the correct rule and caught this.
///
/// ⇒ The edge was real and the SPELLING was wrong. Ordering against a named set
/// this crate exposes on purpose says the same thing, survives the system being
/// renamed or split in two, and is the one road a host is meant to use.
#[derive(bevy::ecs::schedule::SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PreparationBarrier;

/// The `PreStartup` half of [`CharacterPreparationPlugin`]'s backstop.
///
/// ⛔⛔ **CHECKED AGAINST AN EMPTY TABLE, NOT UNCHECKED — AND THE DIFFERENCE IS
/// THE LAST A11 BLOCKER.** This used to pass `None`, and `None` carried two
/// meanings that must not be conflated:
///
/// - *"this composition supports zero techniques"* — a legitimate production
///   state, and one every authored native effect should be REFUSED against;
/// - *"skip installed-technique validation entirely"* — which is not an
///   admission mode at all.
///
/// ⇒ **A composition that installs no technique handlers does not have an
/// UNKNOWN support set. It has the EMPTY one.** A character naming a native
/// effect there has a move that plays and answers nothing, which is exactly what
/// A11 exists to prevent — so it is withheld, loudly, at startup. (GPT review,
/// 2026-09-10.)
///
/// ⚠ **MEASURED BEFORE CHANGING: the whole workspace passes either way** — 178
/// blocks, 7703 passed, 0 failed with the empty table in place. **No composition
/// in this repository was relying on the unchecked reading**, which is what makes
/// this a free correction rather than a policy change with a cost.
///
/// A host that installs techniques drives [`close_preparation_barrier_admitting`]
/// with its own table; the `finalized` guard makes whichever fires first the only
/// one that folds.
pub fn close_preparation_barrier(world: &mut bevy::ecs::world::World) {
    finalize_prepared_cast(world, &ambition_entity_catalog::TechniqueSupport::default());
}

/// **Fold the cast WITHOUT admission, for a low-level test that is asking a
/// question about a character definition rather than about a composition.**
///
/// ⛔⛔ **EXPLICIT, AND THAT IS THE ENTIRE POINT.** A GPT review (2026-09-10)
/// closed the last A11 blocker by removing the implicit escape — admission took
/// `Option<&TechniqueSupport>` and returned the whole cast unexamined on `None`,
/// so *"skip validation"* was selectable by passing nothing, and the unchecked
/// backstop selected it in production. The review's own instruction: *"if an
/// unchecked/raw preparation road is useful for low-level tests, make it
/// EXPLICIT rather than attaching it to the normal Bevy lifecycle."* This is
/// that road, named so it cannot be reached by accident and can be found by
/// grep.
///
/// ⚠ **WHAT IT IS FOR:** `ambition_content`'s catalog fixtures build a bare
/// `App`, register a cast, and ask whether a definition prepared with the
/// intrinsics its author gave it. **They install no technique handlers**, so
/// under real admission every character naming a native effect is correctly
/// withheld — which is the right answer to a question they are not asking.
///
/// ⛔ **IT IS NOT FOR A SHIPPING COMPOSITION.** A host that installs handlers
/// calls [`close_preparation_barrier_admitting`]; a host that installs none gets
/// [`close_preparation_barrier`], which checks against an EMPTY table and
/// withholds — because a composition supporting zero techniques has the empty
/// support set, not an unknown one.
/// ⛔⛔ GATED, BECAUSE AN UNGATED `pub` HERE IS A SECOND PUBLIC PATH TO
/// ACTIVATING UNVALIDATED AUTHORED DATA — exactly what A11 exists to forbid.
/// This sets `finalized`, marks the close unchecked, and publishes a registry
/// through raw `finalize_cast` with no refusal filtering; once it has run the
/// checked closer sees `finalized` and CANNOT correct the publication. No
/// shipped app called it, and the contract is violated by REACHABILITY rather
/// than by use (`authored-technique-admission.md:114-119`).
///
/// ⭐ MEASURED 2026-09-10, because the obvious objection is that this feature
/// buys nothing: the workspace is `resolver = "2"`, and ALL FOUR crates that
/// enable `ambition_characters/test-support` do so from `[dev-dependencies]`.
/// Under resolver 2 a dev-dependency's features do not unify into a normal
/// build, so a shipping app compiles with `test-support` OFF and this function
/// does not exist for it. ⚠ It IS on under `--all-targets`, which is a
/// different build and the one that made `insert_for_test` dead code; do not
/// read that case as evidence that this gate is inert.
#[cfg(any(test, feature = "test-support"))]
pub fn close_preparation_barrier_without_admission(world: &mut bevy::ecs::world::World) {
    let support = ambition_entity_catalog::TechniqueSupport::default();
    let Some(mut staged) = world.get_resource_mut::<StagedCharacterOverrides>() else {
        return;
    };
    if staged.finalized {
        return;
    }
    // Mark it closed FIRST, then fold with an empty table but skip the refusal
    // filtering: the caller has declared this is not an admission question.
    staged.finalized = true;
    staged.closed_with_admission = false;
    // ⛔⛤ CLONED, NOT TAKEN — see `StagedCharacterOverrides::by_id`.
    let staged_cast = staged.by_id.clone();
    let _ = support;
    let authorities = CastAuthorities::from_world(world);
    let previous = world
        .get_resource::<PreparedCharacterRegistry>()
        .map(|registry| registry.generation())
        .unwrap_or_default();
    let cast = cast_with_catalog_rows(staged_cast, authorities.catalog.as_ref());
    let registry = finalize_cast(cast, &authorities, previous);
    world.insert_resource(registry);
}

/// The barrier a composition that INSTALLED techniques drives, passing its own
/// support table in.
///
/// ⭐ THE COMPOSITION KEEPS THE FACT AND HANDS IT OVER. `InstalledTechniques` is
/// a Bevy resource owned by runtime/combat — which native handlers the selected
/// application composition installed is composition state, not a property of a
/// character definition. This crate never names that resource; it takes the
/// plain `TechniqueSupport` value as an argument, so neither dependency
/// reverses. It briefly did the opposite, and GPT review #9 was right to call
/// that dependency convenience wearing ownership's clothes.
pub fn close_preparation_barrier_admitting(
    world: &mut bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
) {
    finalize_prepared_cast(world, support);
}

/// Fold the staged cast and publish it. Idempotent; runs at most once.
fn finalize_prepared_cast(
    world: &mut bevy::ecs::world::World,
    support: &ambition_entity_catalog::TechniqueSupport,
) {
    let Some(mut staged) = world.get_resource_mut::<StagedCharacterOverrides>() else {
        return;
    };
    // Without a guard, a second call republished an EMPTY registry: the staged
    // overrides had already been consumed, so the whole cast silently vanished on
    // the fixture's second step. The barrier has to be idempotent itself;
    // nothing upstream makes it so.
    if staged.finalized {
        return;
    }
    staged.finalized = true;
    // ⛔⛤ **A NON-EMPTY TABLE, NOT `support.is_some()` — AND KEEPING THIS
    // DISTINCTION IS WHY BLOCKER 2 IS NOT A ONE-LINE CHANGE.** The support
    // argument is no longer optional, so `is_some()` would now be a constant
    // `true` and this witness would be VACUOUS: `barrier_closed_with_admission`
    // exists precisely to tell a composition that checked against installed
    // techniques from one that did not, and a change that makes it always answer
    // yes removes the guard while looking like a simplification.
    //
    // ⇒ A composition with an EMPTY table is checked against NOTHING, which is
    // the honest reading of "installs no admission authority" and is still not
    // the same as having one.
    staged.closed_with_admission = support.keys().next().is_some();
    // ⛔⛤ CLONED, NOT TAKEN — see `StagedCharacterOverrides::by_id`. ⚠ BOTH
    // barrier roads, together: retaining in one and not the other would make a
    // shipping app and a test build disagree about whether a revision is
    // possible at all, and the unchecked backstop is `cfg`-gated to test builds.
    let staged = staged.by_id.clone();
    let authorities = CastAuthorities::from_world(world);
    // TRANSACTIONAL: the whole cast is folded and only then published, so a
    // reader can never observe a registry that holds half of one generation.
    let previous = world
        .get_resource::<PreparedCharacterRegistry>()
        .map(PreparedCharacterRegistry::generation)
        .unwrap_or_default();
    // Validate all move effect references before publishing the cast.
    // `TechniqueSupport::admit_all` reports the complete set of unknown
    // techniques at startup. A missing technique may belong to another
    // composition; the shipped composition tests require zero refusals.
    // Inspect the resolved kit moveset, including derived default moves.
    let staged = cast_with_catalog_rows(staged, authorities.catalog.as_ref());
    // ⭐ THE SUPPORT TABLE ARRIVES AS AN ORDINARY ARGUMENT. It is
    // composition/runtime state and stays owned there; this crate names only
    // `TechniqueSupport`, a plain data type in `ambition_entity_catalog` that it
    // already depends on. Nothing about the dependency graph reverses, and the
    // unchecked path below is what a composition WITHOUT an admission authority
    // gets — which is also a composition with no installed techniques to check.
    let admitted = admit_and_finalize_cast(staged, &authorities, previous, support);
    if !admitted.refusals.is_empty() {
        bevy::prelude::error!(
            "{} admission refusal(s) (an effect this composition does not support, a \
             reference that does not resolve, or a technique flow that cannot run). \
             The definitions carrying them were NOT published:\n    {}",
            admitted.refusals.len(),
            admitted
                .refusals
                .iter()
                .map(|refusal| refusal.detail.as_str())
                .collect::<Vec<_>>()
                .join("\n    ")
        );
    }
    world.insert_resource(AuthoredAdmissionRefusals(admitted.refusals));
    // The first room's construction plan names this digest. Encoding every
    // definition took about 110 ms of the first session frame; the boot has
    // time to spare before that frame.
    admitted.registry.mechanics_digest_in_background();
    world.insert_resource(admitted.registry);
}

/// The fold, plus admission, with the definitions it refuses withheld.
///
/// `#[non_exhaustive]` for the reason [`PreparedCharacterDefinition`] is: the
/// admission pass is the only thing that may say what this composition supports.
#[non_exhaustive]
pub struct AdmittedCast {
    /// Exactly the definitions admission accepts: supported effects, resolving
    /// references and runnable flows.
    pub registry: PreparedCharacterRegistry,
    /// Why each withheld definition was withheld.
    pub refusals: Vec<AdmissionRefusal>,
}

/// Fold the staged cast and publish only what admission accepts.
///
/// ⛔⛔ **DETECTING AND THEN PUBLISHING ANYWAY IS NOT ADMISSION — IT IS STARTUP
/// LINTING, and that is what this did until GPT review #9 said so.** The pass
/// walked every expanded move, accumulated refusals, logged them, and then
/// inserted the registry unconditionally — so the moves still "play and do
/// nothing", which is precisely the runtime failure A11 exists to prevent. The
/// owner contract requires the checked result BEFORE active-definition
/// publication, and the queue's acceptance row says invalid or uninstalled calls
/// cannot publish definitions.
///
/// ⇒ A refused definition is WITHHELD. `PreparedCharacterRegistry` is absent
/// rather than empty when nothing registered, and absent already means "no such
/// character" to every consumer — so a withheld definition degrades the same way
/// an unregistered one does, loudly and at startup, instead of shipping a move
/// that silently answers nothing.
///
/// ⚠ PER DEFINITION, NOT PER CAST. Refusing the whole cast because one character
/// names a technique this host did not install would take down compositions over
/// a content/composition mismatch they did not create; refusing exactly the
/// definitions that carry the unsupported effects is the literal reading of
/// "invalid calls cannot publish definitions" and leaves every valid character
/// registered.
///
/// ⛔⛔ **IT IS A FIXPOINT NOW, AND THE ONE-PASS VERSION INVALIDATED ITS OWN
/// PROOF.** This comment used to say *"one pass, not a fixpoint… the case needs
/// a real example before its cost is worth paying"* — and GPT review 2026-09-10
/// supplied the example by reading the algorithm rather than by finding a
/// character:
///
/// 1. A carries a supported summon naming character B;
/// 2. that reference RESOLVES, because validation examines the full candidate
///    registry;
/// 3. B carries an unsupported effect and is refused;
/// 4. A is retained;
/// 5. the published registry contains A referring to a B that is not in it.
///
/// ⇒ **The published registry is exactly the artifact the check was supposed to
/// make safe, and the filtering step happened AFTER the proof.** The invariant
/// has to be *references resolve in the PUBLISHED registry*, not *in the
/// original candidate registry*. Construction catches it much later — at the
/// summon, as "body character not registered" — which is *"play the move, summon
/// nothing"*, the state A11 exists to eliminate.
///
/// ⚠ **IT TERMINATES BECAUSE EACH ROUND STRICTLY SHRINKS THE KEPT SET**: a
/// non-empty refusal names at least one character that is in `kept` (the
/// refusals are derived from a registry folded from `kept`), so the loop runs at
/// most once per staged character. The shrink is ASSERTED rather than assumed —
/// a round that refuses somebody and removes nobody would otherwise spin
/// forever, and that would be a defect in `admission_refusals`
/// reporting a character it was not given.
pub(crate) fn admit_and_finalize_cast(
    staged: Vec<StagedCharacter>,
    authorities: &CastAuthorities,
    previous: CharacterCatalogGeneration,
    // ⛔⛤ **NOT `Option`, AND THAT WAS THE LAST A11 BLOCKER.** This took
    // `Option<&TechniqueSupport>` and returned the whole cast unexamined on
    // `None` — so a caller could select "admit everything" by passing nothing,
    // and the unchecked backstop did exactly that in production. ⇒ **A
    // composition that installs no technique handlers does not have an UNKNOWN
    // support set; it has the EMPTY one**, and a character naming a native
    // effect there must be refused like any other. An empty table says that;
    // `None` said "do not ask".
    support: &ambition_entity_catalog::TechniqueSupport,
) -> AdmittedCast {
    let mut kept = staged;
    let mut refusals: Vec<AdmissionRefusal> = Vec::new();
    loop {
        // ⚠ REFERENCES RESOLVE AGAINST THE CAST AS IT WOULD BE PUBLISHED, which
        // is why the fold is inside the loop: a summon may name a character
        // staged after its rider, and it may name one this round is about to
        // withhold.
        let candidate = finalize_cast(kept.iter().cloned(), authorities, previous);
        let round = admission_refusals(support, &candidate, &authorities.held_items);
        if round.is_empty() {
            return AdmittedCast {
                registry: candidate,
                refusals,
            };
        }
        let refused: std::collections::BTreeSet<String> =
            round.iter().map(|r| r.character.clone()).collect();
        let before = kept.len();
        kept.retain(|character| !refused.contains(character.id()));
        let named = refused.len();
        assert!(
            kept.len() < before,
            "admission refused {named} character(s) — {refused:?} — and removed \
             none of them from a kept set of {before}. The refusals are derived \
             from a registry folded from `kept`, so every refused id must be in \
             it; a round that shrinks nothing would loop forever, and this says \
             which names could not be found instead."
        );
        refusals.extend(round);
    }
}

#[cfg(test)]
#[path = "prepared_tests.rs"]
mod prepared_tests;

mod catalog_registration;
pub use catalog_registration::CharacterCatalogAppExt;

pub mod action_presets;
