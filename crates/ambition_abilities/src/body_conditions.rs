//! Authored BODY-CAPABILITY conditions — "can the body do this verb at all?"
//!
//! `body.can(verb)` is the route-facing reader of [`AbilitySet`], the fifth of
//! the gate families in
//! `docs/planning/engine/capability-progression-and-world-gating.md` to become
//! reachable from a route. It exists because a gated lock wall may now name its
//! own condition (`gated_by = "body.can wall_climb"`); publishing this before
//! that landed would have been a condition no author could ask.
//!
//! ⭐ IT READS THE EFFECTIVE SET, NOT THE AUTHORED BASE. [`BodyAbilities`] is
//! what the movement kernel actually reads, and
//! [`AbilityBase`](ambition_platformer2d_core::body_clusters::AbilityBase) is
//! the intrinsic kit it derives from — so a session mask or a story lockout that
//! turns a verb off must close the route it opens, or the wall and the world
//! disagree about what the player can do. A gate that asked the base would open
//! for a body that cannot make the jump.
//!
//! ⛔ IT IS NOT `ActionSet::gated_by`. That narrows a brain's ACTION set on
//! `attack`/`shield` — what a body may attempt this tick. This answers what the
//! world should let it reach. The two read the same vocabulary deliberately and
//! must not come to disagree about what a field MEANS; they are not sharing a
//! predicate because they are not asking the same question.

use ambition_platformer2d_core::abilities::AbilitySet;
use ambition_platformer2d_core::body_clusters::{BodyAbilities, BodyKinematics};
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, WhyNot,
};
use bevy::prelude::World;

/// The domain segment every condition in this file is published under.
pub const DOMAIN: &str = "body";

const VERB: ParamSpec = ParamSpec {
    name: "verb",
    kind: ParamKind::Name,
    summary: "an `AbilitySet` field name, spelled exactly (`wall_climb`, `double_jump`, `fly`)",
};

/// `body.can(verb)` — may the player's body use this verb at all?
pub fn can_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "can"),
        summary: "true while the body the player is driving has this ability GRANTED \
                  — a capability, so it does not change with what the body is doing",
        params: &[VERB],
    }
}

/// `body.can` — see [`can_descriptor`]. An unknown verb is `Unanswerable`; a
/// known verb the body does not have is `NotSatisfied`.
///
/// ⚠ ANY PLAYER OR DRIVEN BODY SATISFIES IT, which is `inventory.holds`' rule
/// and is the same choice for the same reason: possession moves the participant
/// between bodies, so "the player" is a population and not an entity. ⛔ A
/// consequence worth stating: while a participant drives a vessel that can
/// climb, a wall gated on climbing opens — and that is the intent, because the
/// body meeting the route is the one that would climb it.
pub fn can(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(verb) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`verb` must be a name");
    };
    // Asked against the DEFAULT set first, so an unknown verb is a content
    // diagnostic even in a composition with no body in it. Resolving the body
    // first would report "nothing is driving" for a misspelling.
    if ability_named(&AbilitySet::default(), verb).is_none() {
        return ConditionOutcome::unanswerable(format!(
            "no ability is spelled `{verb}`; `body.can` reads `AbilitySet` field names exactly"
        ));
    }
    let enabled = |set: &BodyAbilities| ability_named(&set.abilities, verb) == Some(true);
    ConditionOutcome::from_bool(driven_bodies(world, enabled), || {
        WhyNot::new("body.can", verb, "no body a participant is driving has it")
    })
}

/// `body.can`, asked of one body: may THIS body use the verb? A route gate
/// reads this per actor (Q54), so a wall gated on climbing is open for the body
/// that climbs and solid for the body beside it that does not.
pub fn can_for(world: &World, subject: bevy::prelude::Entity, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(verb) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`verb` must be a name");
    };
    if ability_named(&AbilitySet::default(), verb).is_none() {
        return ConditionOutcome::unanswerable(format!(
            "no ability is spelled `{verb}`; `body.can` reads `AbilitySet` field names exactly"
        ));
    }
    let enabled = world
        .get::<BodyAbilities>(subject)
        .is_some_and(|set| ability_named(&set.abilities, verb) == Some(true));
    ConditionOutcome::from_bool(enabled, || WhyNot::new("body.can", verb, "this body does not have it"))
}

/// EVERY BODY A PARTICIPANT IS ACTUALLY DRIVING — the population both conditions
/// in this file ask, and the one thing they must not get wrong.
///
/// ⛔⛔ IT IS NOT `PlayerEntity`. Possession MOVES control:
/// `control/authority.rs:39` removes `DrivingParticipant` from the home avatar
/// and inserts it on the possessed target, and the home avatar KEEPS
/// `PlayerEntity` throughout. So a predicate that accepted either marker
/// answered from the resting body — a home avatar that can wall-climb would
/// open a climbing route for a vessel that cannot, and a 30-unit home would open
/// a crawlspace for an 80-unit vessel. Measured against the possession authority
/// rather than assumed.
///
/// ⭐ These are `ambition_platformer2d_interaction::DrivenBodies`' semantics — the controlled
/// subject plus real seat holders — reached without that `SystemParam`, because
/// an authored condition is a plain `fn(&World, &[AuthoredArg])` and cannot take
/// one. The AUTHORITY is shared even though the access is not; if that struct's
/// definition of driven changes, this must follow it.
///
/// ⚠ IT IS STILL EXISTENTIAL, and that is a deliberate non-decision. With one
/// participant the population is one body. What "any driven body qualifies"
/// should mean when several participants drive different bodies is the co-op
/// gate question `capability-progression-and-world-gating.md` leaves open, and
/// answering it here by accident would settle it in the wrong place.
fn driven_bodies<'w, T: bevy::prelude::Component>(
    world: &'w World,
    mut predicate: impl FnMut(&T) -> bool,
) -> bool {
    let controlled = world
        .get_resource::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
        .and_then(|subject| subject.0)
        .and_then(|entity| world.get_entity(entity).ok())
        .and_then(|entity| entity.get::<T>())
        .is_some_and(&mut predicate);
    if controlled {
        return true;
    }
    // ⛔⛔ THE FALLBACK IS AN EXISTENTIAL, AND IN CO-OP THAT IS A RULING NOBODY
    // TOOK. With one participant it names the one driven body and there is
    // nothing to decide. With two seats it answers YES when EITHER driver's body
    // satisfies the condition — so a wall gated on climbing opens for the seat
    // that cannot climb, because the other one can.
    //
    // ⭐ THAT IS EXACTLY THE OPEN DESIGN QUESTION this page's owner plan lists
    // ("how should co-op gates behave when one participant can traverse and
    // another cannot") — see awaiting-maintainer-decision.md #54. It is named
    // here rather than settled here, because a gate solid is a property of the
    // WORLD and a per-participant answer would need the wall to stop being one:
    // that is a mechanism change, not a predicate change.
    //
    // ⚠ Widening the population is what made this live: while the predicate read
    // `PlayerEntity`, the same OR was there and was equally a ruling. The bug it
    // hid was worse, so this is not a regression — it is a latent decision that
    // moving to the driven population made visible.
    world
        .try_query_filtered::<&T, bevy::prelude::With<
            ambition_characters::control::DrivingParticipant,
        >>()
        .is_some_and(|mut bodies| bodies.iter(world).any(predicate))
}


/// One `AbilitySet` field, by its authored name — `None` for a name the set has
/// no field for. The names are `AbilitySet::verb_mut`'s, whose destructure
/// makes a new field a compile error until it has one.
fn ability_named(set: &AbilitySet, verb: &str) -> Option<bool> {
    let mut set = *set;
    set.verb_mut(verb).map(|granted| *granted)
}

const OPENING: ParamSpec = ParamSpec {
    name: "height",
    kind: ParamKind::Number,
    summary: "the vertical opening in world units; the body fits when it is no taller",
};

/// `body.fits(height)` — can the body pass through this opening?
///
/// The second body-property gate family, and the one Ambition's goal names
/// first: *"gate routes through body size."*
pub fn fits_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "fits"),
        summary: "true while a stance the body the player is driving can take (standing, and \
                  the crouch or morph ball its abilities grant) is no taller than this opening",
        params: &[OPENING],
    }
}

/// The height of the shortest stance `body` can take, in world units: its
/// standing box, and each smaller form its abilities grant (a crouch, the
/// morph ball), at the body's scale. `None` for a body with no kinematics.
///
/// ⭐ A CAPABILITY, NOT A POSTURE (Q58). The body family reads what a body
/// can do and what it is, not what it is doing: a body that can crouch fits
/// a crawlspace whether or not it is crouching on the tick the wall asks, and
/// a body that cannot crouch does not fit it by being squashed for a frame.
/// A gate that means "is crouching now" is a different mechanism.
///
/// ⛔ IT IS THE BODY'S OWN-FRAME HEIGHT, WHICH IS NOT THE SAME AS ITS
/// WORLD-SPACE ONE. Under sideways gravity the collision footprint swaps width
/// and height; a route reads the creature's own height, so one authored wall
/// does not open and close as gravity flips.
///
/// ⛔ ONE PARAMETER, DELIBERATELY. A width question is a different condition,
/// not a second argument.
pub fn shortest_stance(world: &World, body: bevy::prelude::Entity) -> Option<f32> {
    use ambition_platformer2d_core::body_clusters::BodyBaseSize;
    use ambition_platformer2d_core::{BodyForms, BodyMode};
    let kinematics = world.get::<BodyKinematics>(body)?;
    let base = world.get::<BodyBaseSize>(body).map_or(kinematics.canonical_size, |base| base.base_size);
    let forms = world.get::<BodyForms>(body).copied().unwrap_or(BodyForms::ENGINE);
    let abilities = world.get::<BodyAbilities>(body).map(|set| set.abilities);
    let scale = if kinematics.canonical_size.y > 0.0 { kinematics.size().y / kinematics.canonical_size.y } else { 1.0 };
    let granted = |grant: fn(&AbilitySet) -> bool| abilities.as_ref().is_some_and(grant);
    let mut shortest = base.y;
    if granted(|set| set.crouch) {
        shortest = shortest.min(BodyMode::Crouching.shape(base, &forms).size.y);
    }
    if granted(|set| set.morph) {
        shortest = shortest.min(BodyMode::MorphBall.shape(base, &forms).size.y);
    }
    Some(shortest * scale)
}

fn opening_of(args: &[AuthoredArg]) -> Result<f32, ConditionOutcome> {
    let Some(opening) = args[0].as_number() else {
        return Err(ConditionOutcome::unanswerable("`height` must be a number"));
    };
    // ⚠ A NEGATIVE OR ZERO OPENING IS UNANSWERABLE rather than false: no body
    // has a non-positive height, so `false` would hide an authoring mistake
    // behind a wall that correctly never opens.
    if !(opening > 0.0) {
        return Err(ConditionOutcome::unanswerable(format!(
            "`{opening}` is not an opening; `body.fits` takes a positive height in world units"
        )));
    }
    Ok(opening as f32)
}

/// `body.fits` — see [`fits_descriptor`] and [`shortest_stance`].
pub fn fits(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let opening = match opening_of(args) {
        Ok(opening) => opening,
        Err(refusal) => return refusal,
    };
    let fits = |body: bevy::prelude::Entity| shortest_stance(world, body).is_some_and(|height| height <= opening);
    // The DRIVEN population, for the reason [`driven_bodies`] states: a
    // possessed vessel's stances are the ones that have to fit, not the
    // resting home avatar's.
    let controlled = world
        .get_resource::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
        .and_then(|subject| subject.0)
        .filter(|body| world.get_entity(*body).is_ok());
    let answer = match controlled {
        Some(body) if fits(body) => true,
        _ => world
            .try_query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_characters::control::DrivingParticipant>>()
            .is_some_and(|mut bodies| bodies.iter(world).any(fits)),
    };
    ConditionOutcome::from_bool(answer, || {
        WhyNot::new("body.fits", format!("{opening}"), "no body a participant is driving has a stance that short")
    })
}

/// `body.fits`, asked of one body: can THIS body take a stance that short?
/// The per-actor form a route gate reads (Q54).
pub fn fits_for(world: &World, subject: bevy::prelude::Entity, args: &[AuthoredArg]) -> ConditionOutcome {
    let opening = match opening_of(args) {
        Ok(opening) => opening,
        Err(refusal) => return refusal,
    };
    let fits = shortest_stance(world, subject).is_some_and(|height| height <= opening);
    ConditionOutcome::from_bool(fits, || WhyNot::new("body.fits", format!("{opening}"), "this body has no stance that short"))
}

/// Publishes the body domain's conditions.
///
/// One plugin for one registration line, matching
/// the actor monolith's `world_facts::WorldFactConditionsPlugin`
/// and the inventory's: composition adds it, and nothing else in the engine
/// learns that a body can be asked what it is capable of.
pub struct BodyCapabilityConditionsPlugin;

impl bevy::prelude::Plugin for BodyCapabilityConditionsPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::authored_logic::PublishCondition;
        app.publish_subject_condition(can_descriptor(), can, can_for);
        app.publish_subject_condition(fits_descriptor(), fits, fits_for);
    }
}

#[cfg(test)]
mod tests;
