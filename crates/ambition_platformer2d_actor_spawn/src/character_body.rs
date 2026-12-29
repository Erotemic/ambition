//! Complete prepared-character body construction.
//!
//! This is construction authority, not a later projection repair: spawn roads and
//! match activation use the same grant primitive so a body is complete on the tick
//! it is created. The actor monolith may project/retract these facts later, but it
//! does not own their construction vocabulary.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::construction::EntityScope;
use ambition_platformer2d_core as ae;

/// Character definition currently projected onto a body, including the catalog
/// generation that produced it so stale projections can be detected.
///
/// TODO(character-projection): record displaced moveset values as well as granted
/// values so removing an authored moveset can restore the body's prior one.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct ProjectedCharacterKit {
    pub id: String,
    /// The cast this body's projected kit was derived from.
    pub generation: ambition_characters::prepared::CharacterCatalogGeneration,
    /// Facts granted by the projected character, recorded so they can be
    /// retracted even if the character changes or leaves the catalog.
    pub granted: GrantedBodyFacts,
}

/// What the projection put on a body, so it can take exactly that back.
///
/// `retract` DESTRUCTURES this struct, so adding a fact here is a COMPILE ERROR
/// until it is retracted too. That is the whole reason it is a struct rather than
/// three fields: the coupling is real, so it should be enforced rather than
/// remembered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantedBodyFacts {
    pub techniques: bool,
    pub hurtboxes: bool,
    /// The character's semantic rig and the pose resolved from it.
    pub body_rig: bool,
    /// The body's pose and gait clock ([`ambition_combat::hurtbox_resolution::BodyPoseClock`]).
    /// Its readers are the rig solve and the authored hurtbox pose profiles,
    /// so a body gets it when it has either.
    pub pose_clock: bool,
    /// The action clock read by the character sheet.
    pub reaction_clock: bool,
    pub movement_tuning: bool,
    /// The contact value replaced by this character. Inner absence removes it.
    pub body_contact: Option<Option<ambition_platformer2d_core::movement::BodyContact>>,
    /// A sprite-authored body: the posed-body marker AND the standing geometry
    /// granted with it, carrying what that geometry displaced.
    pub posed_body: Option<DisplacedGeometry>,
    /// A body sized by its form ([`form_body_for`]): an explicit box, or its
    /// sheet at its standing height. The standing box and the quad granted,
    /// carrying what they displaced.
    pub form_body: Option<DisplacedGeometry>,
    /// The quad on the body ([`ambition_combat::components::ActorRenderSize`])
    /// is this wear's: the character has a sheet and no posed body, so its art
    /// is drawn from the body's box ([`drawn_from_its_box`]). The grant states
    /// the quad when the body carries none; a body its spawn built states the
    /// quad of the same character. The retraction removes it, so the next
    /// character states its own.
    pub drawn_quad: bool,
    /// The art has no left/right variant ([`ambition_platformer2d_core::Unmirrored`]).
    pub unmirrored: bool,
    /// The boxes of the body's smaller forms
    /// ([`ambition_platformer2d_core::BodyForms`]), from the character's row.
    pub forms: bool,
    pub environmental_profile: bool,
    /// The mount classes the character may pilot ([`ambition_mount::CanPilot`]).
    pub pilots: bool,
    /// The game components the character carries
    /// ([`ambition_platformer2d_core::CarriedComponent`]).
    pub carried: Vec<ambition_platformer2d_core::CarriedComponent>,
}

/// The geometry a sprite-authored grant replaced, captured in the grant's own
/// batch. `None` = the body did not carry that component, so retraction
/// removes it rather than inventing a value.
///
/// The standing box is identity: a reset restores the collider from it and a
/// stance divides it. Removing only the marker left the outgoing character's
/// box on a body that no longer wears its art.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplacedGeometry {
    pub base_size: Option<ambition_platformer2d_core::Vec2>,
    pub render_size: Option<ambition_platformer2d_core::Vec2>,
    pub sprite_offset: Option<ambition_platformer2d_core::Vec2>,
}

impl GrantedBodyFacts {
    /// What projecting `prepared` onto a body WILL grant.
    ///
    /// `movement_tuning` is the CALLER's resolved answer, not
    /// `prepared.movement_tuning`: a seat in a match may be granted a body its
    /// character never authored, and a record that read the definition would
    /// then fail to retract exactly the fact that WAS granted. See
    /// [`grant_prepared_character_body`].
    fn of(sprite_content: &ambition_sprite_sheet::SpriteContent,
        prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
        movement_tuning: Option<ambition_platformer2d_core::MovementTuning>,
        pose_clock: bool,
    ) -> Self {
        Self {
            techniques: !prepared.techniques.is_empty(),
            hurtboxes: prepared.hurtboxes.is_some(),
            body_rig: prepared.body_rig.is_some(),
            pose_clock,
            reaction_clock: prepared.sheet.is_some(),
            movement_tuning: movement_tuning.is_some(),
            body_contact: prepared.locomotion.and_then(|motion| motion.body_contact).map(|_| None),
            // Filled by the grant's capture edit, which reads the body.
            posed_body: posed_body_for(&sprite_content, prepared).map(|_| DisplacedGeometry::default()),
            form_body: form_body_for(&sprite_content, prepared).map(|_| DisplacedGeometry::default()),
            drawn_quad: drawn_from_its_box(&sprite_content, prepared).is_some(),
            unmirrored: prepared.unmirrored,
            forms: prepared.forms.is_some(),
            environmental_profile: prepared.environmental_profile != Default::default(),
            pilots: pilot_licence_of(prepared).is_some(),
            carried: prepared.carries.clone(),
        }
    }

    /// Take back exactly what was granted, and nothing else.
    ///
    /// Removing only what THIS system granted is what keeps it from fighting the
    /// worn path, which owns the movement-feel marker for a body whose feel came
    /// from the CATALOG — a case this system cannot see and must not overwrite.
    ///
    /// Retracting a sprite body puts back the geometry it displaced and stands
    /// the live collider in that box (under the body's current stance), feet
    /// planted against `gravity_dir`: no pose pass runs for the body once its
    /// marker is gone, so the retraction is the last writer of its shape. An
    /// incoming sprite character's grant, later in the same batch, re-captures
    /// the restored values and replaces them.
    ///
    /// A carried component is state, not a fact, so it is kept when `incoming`
    /// (what the character the body wears next carries) names the same type:
    /// the same character granted again keeps its state, and so does a body
    /// that changes to another character that carries that type. A type only
    /// the outgoing character carried is removed, so its rules stop reading the
    /// body.
    pub fn retract(
        self,
        scope: &mut EntityScope,
        gravity_dir: ambition_platformer2d_core::Vec2,
        incoming: &[ambition_platformer2d_core::CarriedComponent],
    ) {
        // Exhaustive on purpose: a new fact does not compile until it is handled.
        let Self {
            techniques,
            hurtboxes,
            body_rig,
            pose_clock,
            reaction_clock,
            movement_tuning,
            body_contact,
            posed_body,
            form_body,
            drawn_quad,
            unmirrored,
            forms,
            environmental_profile,
            pilots,
            carried,
        } = self;
        if techniques {
            scope.queue_component_mut::<ambition_characters::action_scheme::ActorTechniques>(|techniques| {
                techniques.set_character(Vec::new());
            });
        }
        for carried in carried.into_iter().filter(|carried| !incoming.contains(carried)) {
            scope.remove_carried(carried);
        }
        if unmirrored {
            scope.remove::<ambition_platformer2d_core::Unmirrored>();
        }
        if forms {
            scope.remove::<ambition_platformer2d_core::BodyForms>();
        }
        if environmental_profile {
            scope.remove::<ambition_platformer2d_core::frame::EnvironmentalProfileRequest>();
        }
        if pilots {
            scope.remove::<ambition_mount::CanPilot>();
        }
        if hurtboxes {
            scope.remove::<ambition_combat::hurtbox_resolution::AuthoredHurtboxes>();
        }
        if body_rig {
            scope.remove::<(ambition_combat::body_rig::BodyRig, ambition_combat::body_rig::BodyRigPose)>();
        }
        if pose_clock {
            scope.remove::<ambition_combat::hurtbox_resolution::BodyPoseClock>();
        }
        if reaction_clock {
            scope.remove::<ambition_combat::hurtbox_resolution::BodyReactionClock>();
        }
        if let Some(contact) = body_contact {
            match contact {
                Some(contact) => { scope.insert(contact); }
                None => { scope.remove::<ambition_platformer2d_core::movement::BodyContact>(); }
            }
        }
        if movement_tuning {
            scope.remove::<ambition_platformer2d_core::AuthoredMovementTuning>();
        }
        if drawn_quad {
            scope.remove::<ambition_combat::components::ActorRenderSize>();
        }
        if posed_body.is_some() {
            scope.remove::<ambition_sprite_sheet::character::SpritePosedBody>();
        }
        if let Some(displaced) = posed_body.or(form_body) {
            let DisplacedGeometry {
                base_size,
                render_size,
                sprite_offset,
            } = displaced;
            match base_size {
                Some(base_size) => {
                    scope.insert(ambition_platformer2d_core::BodyBaseSize { base_size });
                    scope.queue_entity_edit(move |mut body| {
                        let forms = body.get::<ambition_platformer2d_core::BodyForms>().copied().unwrap_or_default();
                        let stance = body
                            .get::<ambition_platformer2d_core::BodyModeState>()
                            .map_or(base_size, |mode| mode.body_mode.shape(base_size, &forms).size);
                        if let Some(mut kin) = body.get_mut::<ambition_platformer2d_core::BodyKinematics>() {
                            if kin.canonical_size != stance {
                                if let Err(fault) = ambition_platformer2d_core::resize_feet_planted(&mut kin, stance, gravity_dir) {
                                    bevy::log::warn!(?fault, "authored body resize refused");
                                }
                            }
                        }
                    });
                }
                None => {
                    scope.remove::<ambition_platformer2d_core::BodyBaseSize>();
                }
            }
            match render_size {
                Some(size) => scope.insert(ambition_combat::components::ActorRenderSize(size)),
                None => scope.remove::<ambition_combat::components::ActorRenderSize>(),
            };
            match sprite_offset {
                Some(offset) => scope.insert(ambition_combat::components::ActorSpriteOffset(offset)),
                None => scope.remove::<ambition_combat::components::ActorSpriteOffset>(),
            };
        }
    }
}

/// The sprite-posed body a definition's authored `body` asks for, if any.
///
/// only `BodySource::SpriteAuthored` resolves here.
///
/// Returns `None` when the character authored no sheet: the posed body reads its
/// rectangles off a sheet manifest, so one without a target has nothing to pose
/// against. Preparation already RESOLVES that target, so a typo is named at load
/// rather than producing a body that silently never poses.
fn posed_body_for(sprite_content: &ambition_sprite_sheet::SpriteContent,
    prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<(
    ambition_sprite_sheet::character::SpritePosedBody,
    ambition_sprite_sheet::character::sheets::PosedBodyGeometry,
)> {
    match prepared.body.as_ref()? {
        ambition_characters::actor::definition::BodySource::SpriteAuthored { world_per_pixel } => {
            let posed = ambition_sprite_sheet::character::SpritePosedBody::new(
                prepared.sheet.as_deref()?,
                *world_per_pixel,
            );
            // The marker and its standing geometry are granted together or not
            // at all: a sheet with no `Idle` rectangle has nothing to stand in,
            // and the pose pass could not project it either.
            let standing = ambition_sprite_sheet::character::sheets::posed_body_geometry(&sprite_content,
                &posed.target,
                ambition_sprite_sheet::character::CharacterAnim::Idle,
                posed.world_per_pixel,
            )?;
            Some((posed, standing))
        }
        ambition_characters::actor::definition::BodySource::Explicit { .. } => None,
    }
}

/// The box a form brings, and the quad it is drawn at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FormBody {
    collision: ambition_platformer2d_core::Vec2,
    /// `None` for an explicit body with no sheet: nothing states its quad.
    render: Option<ambition_platformer2d_core::Vec2>,
}

/// The body of a character that is not posed: the box its author wrote
/// (`BodySource::Explicit`), drawn by its sheet fitted to that box, or else
/// its sheet's published body at its standing height.
///
/// ⭐ A FORM BRINGS ITS OWN SIZE (Q159, ruled 2026-10-19). This is the box an
/// NPC of the character is built in (`BuiltGeometry::resolve`), with no
/// placement box, so a body that becomes the dog is a dog of the dog's size,
/// not a small dog in the box it had. An explicit box outranks the sheet: it
/// is the size its author wrote. A character with neither would be scaled by
/// a placement box, which a live body has not got; it keeps its box and its
/// art is fitted to it ([`drawn_from_its_box`]).
fn form_body_for(sprite_content: &ambition_sprite_sheet::SpriteContent,
    prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<FormBody> {
    if let Some(ambition_characters::actor::definition::BodySource::Explicit { half_extents }) = prepared.body {
        let collision = ambition_platformer2d_core::Vec2::new(half_extents.0 * 2.0, half_extents.1 * 2.0);
        let render = prepared
            .sheet
            .as_deref()
            .and_then(|sheet| ambition_sprite_sheet::character::sheets::fitted_render_size(sprite_content, sheet, collision));
        return Some(FormBody { collision, render });
    }
    if posed_body_for(sprite_content, prepared).is_some() {
        return None;
    }
    let height = prepared.sheet_sizing.as_ref()?.standing_height?;
    ambition_sprite_sheet::character::catalog_join::sprite_body_at_standing_height(sprite_content, prepared.sheet.as_deref()?, height)
        .map(|body| FormBody { collision: body.collision, render: Some(body.render_size) })
}

/// The sheet of a character whose art is drawn from its body's box: it has a
/// sheet that publishes an idle body, no posed body and no standing height.
///
/// The renderer fits the frame of such a body to its standing box
/// (`sheets::sprite_render_size`). A sheet that publishes no idle body is
/// drawn by the catalog's `collision_scale`, which is not known here: a body
/// that wears one states no quad, and the landmark query has no answer for it.
fn drawn_from_its_box<'a>(sprite_content: &ambition_sprite_sheet::SpriteContent, prepared: &'a ambition_characters::prepared::PreparedCharacterDefinition) -> Option<&'a str> {
    if posed_body_for(&sprite_content, prepared).is_some() || form_body_for(&sprite_content, prepared).is_some() {
        return None;
    }
    let sheet = prepared.sheet.as_deref()?;
    ambition_sprite_sheet::character::sheets::fitted_render_size(&sprite_content, sheet, ambition_platformer2d_core::Vec2::ONE)
        .map(|_| sheet)
}

/// Who writes this body's action set and moves — the one axis on which
/// projecting a definition differs between its two callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitOwnership {
    /// Put the definition's kit on the body. Construction always does; the
    /// re-template pass does for a body the persona derive cannot see.
    Grant,
    /// `apply_worn_character_gameplay` owns it.
    PersonaDerive,
    /// The CALLER already resolved this body's kit and inserted it — a match
    /// seat, whose repertoire is the character's overlaid with the match's own
    /// override and so cannot be read off the definition alone.
    ///
    /// everything else is granted, and BOTH applied-template records are stamped. That is
    /// the difference from [`Self::PersonaDerive`], which leaves the gameplay baseline to the
    /// derive because the derive is coming.
    CallerResolved,
}

/// The pilot licence `prepared` authors, or `None` for a character that
/// pilots nothing. Sorted and deduped, so the component is a set rather than
/// an append-order list.
fn pilot_licence_of(
    prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<ambition_mount::CanPilot> {
    let mut classes: Vec<ambition_mount::MountClass> = prepared
        .mount
        .as_ref()?
        .pilotable_classes
        .iter()
        .cloned()
        .map(ambition_mount::MountClass)
        .collect();
    classes.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    classes.dedup_by(|a, b| a.as_str() == b.as_str());
    (!classes.is_empty()).then_some(ambition_mount::CanPilot { classes })
}

/// Put a body's ranged execution on it as components: the charge capability
/// and its per-body state under `ChargedProjectile`, neither under
/// `MovesetVerb`, whose ranged press is an ordinary move.
///
/// Existing charge state is kept, so re-granting the same character does not
/// drop a charge in progress.
pub fn install_ranged_execution(
    scope: &mut EntityScope,
    execution: ambition_characters::brain::RangedExecution,
) {
    if execution.charges_projectiles() {
        scope.insert(ambition_characters::brain::ChargesProjectiles);
        scope.queue_component_upsert(
            ambition_projectiles::PlayerProjectileState::default,
            |_| {},
        );
    } else {
        scope.remove::<(
            ambition_characters::brain::ChargesProjectiles,
            ambition_projectiles::PlayerProjectileState,
        )>();
    }
}

/// Put every fact a prepared character owns onto a body, as ONE batch.
///
/// the ONE place a prepared definition becomes a body, and that is the
/// point of extracting it. Two callers:
///
/// * CONSTRUCTION, so a normal character actor is COMPLETE on the frame it
/// is built. This is the fix and it is the architecture the rule asked for (§3): *"There should be no next-tick persona grant required for correctness."* A body built this way carries the memo already, so the re-template pass below sees it as current and never touches it.
/// * RE-TEMPLATING — a cast hot reload, a deliberate runtime re-wear — which is what the actor runtime re-template pass is for once ordinary spawning stops depending on it.
///
/// the memo goes in the same batch as the grants, deliberately. Splitting them is the shape
/// investigation kept circling: a save taken between the two restores a world claiming to be
/// projected and missing what the projection grants. One batch, one archetype move, one tick.
pub fn grant_prepared_character_body(sprite_content: &ambition_sprite_sheet::SpriteContent,
    boundary: crate::body_seed::BaselineBoundary,
    scope: &mut EntityScope,
    prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
    generation: ambition_characters::prepared::CharacterCatalogGeneration,
    kit: KitOwnership,
    // THE BODY THIS ENTITY PLAYS WITH, already resolved by the caller.
    //
    // NOT read off `prepared` here, and that is the whole point. A seat
    // in a match answers to the MATCH's body as well as its character's, and
    // that weighing belongs in one place (`SeatBodyRules::body_over`) rather than
    // in the materializer, which would then be a second authority on it — the
    // shape the kit already paid for once (`KitOwnership::CallerResolved`).
    // A caller with no match to answer to passes `prepared.movement_tuning`.
    movement_tuning: Option<ambition_platformer2d_core::MovementTuning>,
    // What the body's hand holds as this batch lands, so a granted kit is written
    // already folded with it. Only the `Grant` arm writes a kit to fold.
    hand: ambition_characters::repertoire::Hand<'_>,
) {
    if boundary == crate::body_seed::BaselineBoundary::Construction {
        if let Some(balance) = prepared.starting_wallet {
            scope.insert(ambition_characters::actor::BodyWallet { balance });
        }
    }
    {
        // ⭐⭐ EVERY GRANTED CHARACTER BODY PUBLISHES ITS POSE READ MODEL. Which
        // row it draws, which clip, which frame — `BodyPoseView` is a pure
        // function of sim state, declared rollback-DERIVED, and it costs no
        // renderer. Without this marker the read model was gated on
        // `PlayerVisual`, which only the exploration player's avatar ever
        // receives, so no match fighter had one and a headless diagnostic could
        // not say what the engine intended to DRAW.
        scope.insert(ambition_platformer2d_shared_tangle::lifecycle::PosedBody);
        // Construction writes the gameplay baseline unless persona derivation will
        // do so. A newly constructed body displaced nothing, so its baseline has
        // an empty `displaced` set even when the caller resolved its kit.
        if kit != KitOwnership::PersonaDerive {
            scope.insert(crate::body_seed::PersonaBaseline {
                    id: prepared.id.as_str().to_string(),
                    generation,
                    displaced: Default::default(),
                    form: crate::body_seed::IntrinsicForm::of(Some(prepared)),
                    death_traits_applied: prepared.death_traits.is_some(),
                });
        }
        use ambition_combat::hurtbox_resolution::{BodyPoseClock, GaitCycles};
        let gait_cycles = prepared.sheet.as_deref()
            .and_then(|sheet| ambition_sprite_sheet::baked_landmarks::body_landmarks(sprite_content, sheet))
            .map_or_else(GaitCycles::default, |table| {
                let height = prepared.sheet.as_deref()
                    .and_then(|sheet| ambition_sprite_sheet::character::sheets::record_for_sheet_key(sprite_content, sheet))
                    .and_then(|record| Some(record.body_metrics.as_ref()?.body_pixel_bbox.as_ref()?.h as f32));
                GaitCycles::from_landmarks(&table, height)
            });
        let pose_clock = gait_cycles.has_travel() || prepared.body_rig.is_some()
            || prepared.hurtboxes.as_ref().is_some_and(|doc| !doc.poses.is_empty());
        scope.insert(ProjectedCharacterKit {
            id: prepared.id.as_str().to_string(),
            generation,
            granted: GrantedBodyFacts::of(&sprite_content, prepared, movement_tuning, pose_clock),
        });
        // CONSTRUCTION writes the kit; `apply_worn_character_gameplay` writes it
        // again only on a real transition (a re-wear, a stale cast). Both ask
        // the one kit compiler, `WornKit::of` (linking L1), so the two writers
        // cannot disagree about what a character wears — see
        // `a_moves_only_character_is_granted_and_reworn_as_one_kit`.
        if kit == KitOwnership::Grant {
            // The kit of a body in no match, for every character, authored
            // action set or not. A character that authored only moves used to
            // get them as a live `ActorMoveset` over the seed's EMPTY
            // `IdentityKit`, so the next repertoire fold erased them.
            //
            // THE BASELINE AND THE LIVE PAIR, FROM ONE RESOLUTION: the live
            // `ActionSet` + `ActorMoveset` are the repertoire fold of this
            // identity and the hand, so a body granted while holding
            // something is not written empty-handed and folded again later.
            let identity = ambition_combat::worn_kit::WornKit::of(prepared, Default::default()).identity;
            let live = ambition_characters::repertoire::effective_repertoire(&identity, None, hand);
            scope.insert((
                identity,
                live.action_set,
                ambition_combat::moveset::ActorMoveset(live.moveset),
            ));
        }
        // HOW THIS BODY FIRES goes with the kit it fires. The persona derive
        // installs it on the bodies it owns; a road that owns its own kit gets it
        // here, from the CHARACTER even when a match supplied the action set,
        // because a borrowed set does not change how the borrower fires.
        if kit != KitOwnership::PersonaDerive {
            install_ranged_execution(scope, prepared.ranged_execution);
        }
        if !prepared.techniques.is_empty() {
            let techniques = prepared.techniques.clone();
            scope.queue_component_upsert(
                ambition_characters::action_scheme::ActorTechniques::default,
                move |body| body.set_character(techniques),
            );
        }
        // The rest is what the persona derive does not own on ANY path: the
        // authored silhouette, the movement feel, and the motion model — body
        // facts rather than kit facts, each with a matching retraction above.
        // A body with no mirrored art is built that way, so no tick exists on
        // which a turn flips it.
        if prepared.unmirrored {
            scope.insert(ambition_platformer2d_core::Unmirrored);
        }
        // The size of each smaller form is the character's: in the same
        // batch as its standing box, so the first stance change reads it.
        if let Some(forms) = prepared.forms {
            scope.insert(forms);
        }
        if prepared.environmental_profile != Default::default() {
            scope.insert(ambition_platformer2d_core::frame::EnvironmentalProfileRequest(prepared.environmental_profile));
        }
        // WHICH MOUNT CLASSES THIS BODY MAY PILOT, from the character on every
        // road: the campaign protagonist, a match seat and a placed rider alike.
        if let Some(licence) = pilot_licence_of(prepared) {
            scope.insert(licence);
        }
        // The game's own state of this creature, in the same batch, so no
        // pass has to add it to a built body. A re-grant keeps what the body
        // has; `GrantedBodyFacts::retract` removes a type the next character
        // does not carry.
        for carried in &prepared.carries {
            scope.insert_carried(*carried);
        }
        if let Some(hurtboxes) = prepared.hurtboxes.clone() {
            scope.insert((
                ambition_combat::hurtbox_resolution::AuthoredHurtboxes(hurtboxes),
                ambition_combat::hurtbox_resolution::ResolvedHurtboxes::default(),
                ambition_combat::components::DamageableVolumes::default(),
            ));
        }
        // THE SEMANTIC RIG, in the same batch, so no tick exists on which the
        // body is built and its hands and head are not. The pose starts empty
        // and the simulation resolves it before anything reads it.
        if let Some(rig) = prepared.body_rig.clone() {
            // A rig with hurt parts is a hurtbox source (`RigDefault`), so the
            // body needs the two components that source is published through.
            // Upserted, not inserted: an authored document above may have put
            // them here already, and a re-grant keeps what the body has.
            if !rig.hurt_parts().is_empty() {
                scope.queue_component_upsert(
                    ambition_combat::hurtbox_resolution::ResolvedHurtboxes::default,
                    |_| {},
                );
                scope.queue_component_upsert(
                    ambition_combat::components::DamageableVolumes::default,
                    |_| {},
                );
            }
            scope.insert((
                ambition_combat::body_rig::BodyRig(rig),
                ambition_combat::body_rig::BodyRigPose::default(),
            ));
        }
        if pose_clock {
            scope.queue_component_upsert(BodyPoseClock::default, move |clock| {
                if clock.gait_cycles != gait_cycles {
                    clock.gait_elapsed_s = 0.0;
                }
                clock.gait_cycles = gait_cycles;
            });
        }
        if prepared.sheet.is_some() {
            scope.queue_component_upsert(ambition_combat::hurtbox_resolution::BodyReactionClock::default, |_| {});
        }
        // THE AUTHORED BODY, which had no consumer at all.
        //
        // `CharacterDefinition.body` has existed since §4.11 and nothing read it:
        // a provider could author `SpriteAuthored { world_per_pixel }` and receive
        // a body of some other size entirely.
        //
        // `SpritePosedBody` is the live authority for a sprite-shaped body — it
        // carries exactly this number, and `sync_sprite_posed_bodies` derives the
        // collision box, the sprite quad and its offset from the art every tick.
        // Until now it was inserted from ONE place in the repository: a bespoke
        // app-side system in the Mary-O snake matching on a display name. So body
        // geometry was still declared through a second seam, which is the problem
        // `register_character` exists to delete.
        //
        // The STANDING geometry goes with it, in the same batch: the body's
        // identity box (`BodyBaseSize`, what a reset restores and a stance
        // divides by) and the quad it is drawn with, all from the sheet's `Idle`
        // pose. The pose pass then projects only the pose the body is SHOWING.
        if let Some((posed, standing)) = posed_body_for(&sprite_content, prepared) {
            // What this grant displaces, read in the batch before it is
            // replaced, onto the record `retract` reads.
            scope.queue_entity_edit(|mut body| {
                let displaced = DisplacedGeometry {
                    base_size: body
                        .get::<ambition_platformer2d_core::BodyBaseSize>()
                        .map(|base| base.base_size),
                    render_size: body
                        .get::<ambition_combat::components::ActorRenderSize>()
                        .map(|size| size.0),
                    sprite_offset: body
                        .get::<ambition_combat::components::ActorSpriteOffset>()
                        .map(|offset| offset.0),
                };
                if let Some(mut kit) = body.get_mut::<ProjectedCharacterKit>() {
                    kit.granted.posed_body = Some(displaced);
                }
            });
            scope.insert((
                ambition_platformer2d_core::BodyBaseSize {
                    base_size: standing.collision,
                },
                ambition_combat::components::ActorRenderSize(standing.render),
                ambition_combat::components::ActorSpriteOffset(standing.sprite_offset),
            ));
            scope.insert(posed);
        } else if let Some(form) = form_body_for(&sprite_content, prepared) {
            // The same capture as a posed body's, onto its own record.
            scope.queue_entity_edit(|mut body| {
                let displaced = DisplacedGeometry {
                    base_size: body
                        .get::<ambition_platformer2d_core::BodyBaseSize>()
                        .map(|base| base.base_size),
                    render_size: body
                        .get::<ambition_combat::components::ActorRenderSize>()
                        .map(|size| size.0),
                    sprite_offset: body
                        .get::<ambition_combat::components::ActorSpriteOffset>()
                        .map(|offset| offset.0),
                };
                if let Some(mut kit) = body.get_mut::<ProjectedCharacterKit>() {
                    kit.granted.form_body = Some(displaced);
                }
            });
            scope.insert(ambition_platformer2d_core::BodyBaseSize {
                base_size: form.collision,
            });
            if let Some(render) = form.render {
                scope.insert(ambition_combat::components::ActorRenderSize(render));
            }
            // No pose pass sizes this body, so the grant stands the live
            // collider in the new box, under the body's current stance, feet
            // planted, as the retraction does.
            let base_size = form.collision;
            scope.queue_entity_edit(move |mut body| {
                if body.contains::<crate::body_seed::SizeStatedByRole>() {
                    // The role's size stays: put back what this grant displaced.
                    let displaced = body.get_mut::<ProjectedCharacterKit>().and_then(|mut kit| kit.granted.form_body.take());
                    if let Some(displaced) = displaced {
                        if let (Some(size), Some(mut base)) = (displaced.base_size, body.get_mut::<ambition_platformer2d_core::BodyBaseSize>()) {
                            base.base_size = size;
                        }
                        if let (Some(size), Some(mut render)) = (displaced.render_size, body.get_mut::<ambition_combat::components::ActorRenderSize>()) {
                            render.0 = size;
                        }
                    }
                    return;
                }
                let gravity_dir = body
                    .get::<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>()
                    .map_or(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR, |frame| frame.down());
                let forms = body.get::<ambition_platformer2d_core::BodyForms>().copied().unwrap_or_default();
                let stance = body
                    .get::<ambition_platformer2d_core::BodyModeState>()
                    .map_or(base_size, |mode| mode.body_mode.shape(base_size, &forms).size);
                if let Some(mut kin) = body.get_mut::<ambition_platformer2d_core::BodyKinematics>() {
                    if kin.canonical_size != stance {
                        if let Err(fault) = ambition_platformer2d_core::resize_feet_planted(&mut kin, stance, gravity_dir) {
                                    bevy::log::warn!(?fault, "authored body resize refused");
                                }
                    }
                }
            });
        } else if let Some(sheet) = drawn_from_its_box(&sprite_content, prepared) {
            // THE QUAD OF A BODY DRAWN FROM ITS BOX, when the body carries
            // none: the frame fitted to the box the body stands in as this
            // batch lands, by the renderer's own rule. Only a character with
            // no standing height gets here; one with a height is sized by its
            // sheet above.
            //
            // A body its spawn built carries the seed's quad for this same
            // character, and keeps it. The retraction of the character before
            // this one removed that character's quad earlier in the batch.
            let sheet = sheet.to_owned();
            let sprite_content = sprite_content.clone();
            scope.queue_insert_derived(move |body| {
                if body.contains::<ambition_combat::components::ActorRenderSize>() {
                    return None;
                }
                let standing = body.get::<ambition_platformer2d_core::BodyBaseSize>()?.base_size;
                ambition_sprite_sheet::character::sheets::fitted_render_size(&sprite_content, &sheet, standing)
                    .map(ambition_combat::components::ActorRenderSize)
            });
        }
        // The MOTION MODEL, on the same path and for the X9 reason.
        //
        // The worn-player path resolves this in `apply_worn_character_kit`;
        // wiring only that one is exactly the mistake the action set made — a
        // seated fighter would move by its catalog row while a worn player moved
        // by its definition, for the same character.
        //
        // Applied through `switch_motion_model` rather than by inserting a fresh
        // `MotionModel`: a cross-model change must preserve every shared body
        // fact and initialize only the DESTINATION solver's private state
        // (ADR 0024). Replacing the component wholesale would reset a momentum
        // rider to Airborne mid-stride.
        // The movement FEEL, on the same path and for the same reason as the
        // motion model above.
        //
        // two earlier shapes were both wrong, and the reasons are worth
        // keeping. Removing on `None` HERE made this fight the worn path: for a
        // character with CATALOG tuning and no authored tuning, that path
        // inserts the marker and this removed it on the same tick. Passing the
        // catalog in to resolve both the same way then violated the workspace
        // policy against an OPTIONAL character catalog — and requiring it
        // broke three fixtures that deliberately run character demand with NO
        // catalog, which is a state another test exists to name.
        if let Some(contact) = prepared.locomotion.and_then(|motion| motion.body_contact) {
            scope.queue_entity_edit(|mut body| {
                let displaced = body.get::<ambition_platformer2d_core::movement::BodyContact>().copied();
                if let Some(mut kit) = body.get_mut::<ProjectedCharacterKit>() {
                    kit.granted.body_contact = Some(displaced);
                }
            });
            scope.insert(contact);
        }
        if let Some(tuning) = movement_tuning {
            scope.insert(ambition_platformer2d_core::AuthoredMovementTuning(tuning));
        }
        {
            let spec = prepared.motion_model;
            scope.queue_component_mut(
                move |model: &mut ambition_platformer2d_core::movement::MotionModel| {
                    ambition_platformer2d_core::switch_motion_model(model, spec);
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A prepared character on the admiral's sheet (it publishes a body) with
    /// a standing height, and `body`.
    fn on_a_sheet(body: Option<ambition_characters::actor::definition::BodySource>) -> ambition_characters::prepared::PreparedCharacterDefinition {
        let definition = ambition_characters::actor::definition::CharacterDefinition::new("npc_sized", "Sized", "test");
        let mut prepared = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        )
        .prepared;
        prepared.sheet = Some("pirate_admiral".to_string());
        prepared.sheet_sizing = Some(ambition_characters::prepared::SheetSizing { tuning: None, standing_height: Some(60.0) });
        prepared.body = body;
        prepared
    }

    /// A character with an explicit body and a sheet standing height is the
    /// box its author wrote, drawn by its sheet fitted to that box (review
    /// finding #8, 2026-10-19; CHARACTER-FORM slice 1b). Control: the same
    /// character with no authored body is sized from its sheet.
    #[test]
    fn an_explicit_body_is_its_own_box_not_its_sheets() {
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let sized = form_body_for(&sprite_content, &on_a_sheet(None)).expect("premise: the sheet publishes a body at the height");
        let explicit = ambition_characters::actor::definition::BodySource::Explicit { half_extents: (10.0, 20.0) };
        let form = form_body_for(&sprite_content, &on_a_sheet(Some(explicit))).expect("an explicit body brings its box");
        assert_eq!(form.collision, ambition_platformer2d_core::Vec2::new(20.0, 40.0), "the explicit body is the box its author wrote");
        assert_ne!(form.collision, sized.collision, "premise: the sheet would size it differently");
        assert!(form.render.is_some(), "its sheet draws it fitted to its box");
    }

    #[test]
    fn a_wallet_is_initialized_at_birth_and_survives_character_replacement() {
        use crate::body_seed::BaselineBoundary::{Construction, Replacement};
        use ambition_characters::actor::{BodyWallet, definition::CharacterDefinition};
        use ambition_characters::prepared::{CharacterBindings, prepare_and_finalize_for_test};
        use bevy::prelude::*;
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let definition = CharacterDefinition::new("merchant", "Merchant", "test").with_starting_wallet(7);
        let mut prepared = prepare_and_finalize_for_test(definition, &CharacterBindings::default()).prepared;
        let mut world = World::new();
        let body = world.spawn_empty().id();
        let apply = |world: &mut World, prepared: &ambition_characters::prepared::PreparedCharacterDefinition, boundary| {
            let mut commands = world.commands();
            grant_prepared_character_body(&sprites, boundary, &mut EntityScope::new(&mut commands, body),
                prepared, Default::default(), KitOwnership::Grant, None,
                ambition_characters::repertoire::Hand::Empty);
            world.flush();
        };
        apply(&mut world, &prepared, Construction);
        assert_eq!(world.get::<BodyWallet>(body).unwrap().balance, 7);
        world.get_mut::<BodyWallet>(body).unwrap().balance = 2;
        prepared.starting_wallet = Some(50);
        apply(&mut world, &prepared, Replacement);
        assert_eq!(world.get::<BodyWallet>(body).unwrap().balance, 2);
        prepared.starting_wallet = None;
        apply(&mut world, &prepared, Replacement);
        assert_eq!(world.get::<BodyWallet>(body).unwrap().balance, 2);
        world.entity_mut(body).remove::<BodyWallet>();
        prepared.starting_wallet = Some(10);
        apply(&mut world, &prepared, Replacement);
        assert!(world.get::<BodyWallet>(body).is_none());
        prepared.starting_wallet = Some(0);
        apply(&mut world, &prepared, Construction);
        assert_eq!(world.get::<BodyWallet>(body).unwrap().balance, 0);
    }

}

/// A character's body with a role stated over it (a boss), as construction
/// builds it.
///
/// Construction resolves the character and the body's recorded fate and
/// hands this to the role. The body is its character's: it is built from the
/// character's seed once ([`Self::seed`]) and wears its character once
/// ([`SeededCharacterBody::wear`]), and the role writes what the body is
/// beyond its character before, between and after those two. Each step
/// consumes the one before, so a role cannot skip either.
pub struct CharacterBodyBuild<'w, 's, 'a, 'c> {
    pub sprite_content: &'c ambition_sprite_sheet::SpriteContent,
    pub sheets: &'c ambition_sprite_sheet::character::sheets::AuthoredSheets,
    pub prepared: &'c ambition_characters::prepared::PreparedCharacterRegistry,
    pub held_items: &'c ambition_characters::held_items::HeldItemCatalog,
    /// The character the body is an instance of.
    pub definition: &'c ambition_characters::prepared::PreparedCharacterDefinition,
    /// What the save recorded of this body.
    pub fate: crate::RecordedFate,
    /// The placement's feature id and box.
    pub feature_id: &'c str,
    pub aabb: ae::Aabb,
    scope: ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, 'a>,
}

impl<'w, 's, 'a, 'c> CharacterBodyBuild<'w, 's, 'a, 'c> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sprite_content: &'c ambition_sprite_sheet::SpriteContent,
        sheets: &'c ambition_sprite_sheet::character::sheets::AuthoredSheets,
        prepared: &'c ambition_characters::prepared::PreparedCharacterRegistry,
        held_items: &'c ambition_characters::held_items::HeldItemCatalog,
        definition: &'c ambition_characters::prepared::PreparedCharacterDefinition,
        fate: crate::RecordedFate,
        feature_id: &'c str,
        aabb: ae::Aabb,
        scope: ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, 'a>,
    ) -> Self {
        Self { sprite_content, sheets, prepared, held_items, definition, fate, feature_id, aabb, scope }
    }

    /// The root, for what the role states before the body exists.
    pub fn scope(&mut self) -> ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, '_> {
        self.scope.reborrow()
    }

    /// Build the body from the character's seed, as `blueprint` states it,
    /// with the role's own facts composed over it before it is spawned.
    pub fn seed(
        mut self,
        blueprint: ambition_characters::prepared::CharacterBodyBlueprint<'_>,
        compose: impl FnOnce(&mut crate::body_seed::ActorClusterSeed),
    ) -> SeededCharacterBody<'w, 's, 'a, 'c> {
        let mut seed = crate::body_seed::ActorClusterSeed::new_character_in(
            self.sprite_content,
            self.sheets,
            self.feature_id.to_owned(),
            blueprint,
            self.aabb,
            // A role drives its body itself.
            ambition_entity_catalog::placements::CharacterBrain::Passive,
            &[],
        );
        compose(&mut seed);
        let size = seed.kin.size();
        self.scope.insert(seed.into_components());
        SeededCharacterBody { build: self, size }
    }
}

/// A role's body after its seed was spawned: it has not yet worn its character.
pub struct SeededCharacterBody<'w, 's, 'a, 'c> {
    build: CharacterBodyBuild<'w, 's, 'a, 'c>,
    size: ae::Vec2,
}

impl<'w, 's, 'a, 'c> SeededCharacterBody<'w, 's, 'a, 'c> {
    pub fn scope(&mut self) -> ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, '_> {
        self.build.scope()
    }

    /// The body wears its character: its form, pose read model, silhouette and
    /// movement feel (the grant every character body takes) and the mount
    /// role the character states.
    pub fn wear(mut self, kit: KitOwnership) -> WornCharacterBody<'w, 's, 'a> {
        let build = &mut self.build;
        crate::initialize_prepared_character_with(
            build.sprite_content,
            build.held_items,
            &mut build.scope.reborrow(),
            build.definition,
            build.prepared.generation(),
            kit,
        );
        crate::attach_character_mount_role(build.sprite_content, &mut build.scope.entity_scope(), build.definition, self.size);
        WornCharacterBody { scope: self.build.scope }
    }
}

/// A role's body that has worn its character: what is left is the role's.
pub struct WornCharacterBody<'w, 's, 'a> {
    scope: ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, 'a>,
}

impl<'w, 's, 'a> WornCharacterBody<'w, 's, 'a> {
    pub fn scope(&mut self) -> ambition_platformer2d_shared_tangle::construction::RootScope<'w, 's, '_> {
        self.scope.reborrow()
    }
}
