//! Composable temporary body empowerment traits.
//!
//! [`Empowerment::UNTOUCHABLE`] delegates to the body's invulnerability-reason set.
//! [`Empowerment::HARMS_ON_CONTACT`] emits ordinary [`HitEvent`]s for body overlap, so
//! victim-side i-frames, knockback, feedback, and death remain under the normal combat
//! consumer. Contact harm intentionally has no separate hit-memory authority.

use bevy::prelude::*;

use ambition_characters::actor::{BodyCombat, BodyHealth, Invulnerability, CharacterForm};
use ambition_characters::prepared::PreparedCharacterRegistry;
use crate::components::CenteredAabb;
use ambition_characters::actor::ActorFaction;
use crate::events::{
    HitEvent, HitKnockback, HitKnockbackMagnitude, HitMode, HitSource, HitTarget,
};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;

use ambition_characters::actor::Empowerment;

/// What a body is empowered with now: its grant, joined with what the
/// character it wears grants while worn.
///
/// Every reader asks this one question. A form's traits are not copied onto
/// the body: the worn id is canonical state and the prepared cast does not
/// change, so the answer cannot go stale, and a re-wear cannot take away a
/// pickup's grant or keep a form's traits after the form is gone.
pub fn empowerment_of(
    grant: Option<&Empowered>,
    worn: Option<&CharacterForm>,
    cast: Option<&PreparedCharacterRegistry>,
) -> Empowerment {
    let form = worn
        .zip(cast)
        .map_or(Empowerment::none(), |(worn, cast)| cast.empowerment(worn.id()));
    grant.map_or(form, |grant| form.with(grant.traits))
}

/// A body currently empowered, and for how much longer — if that is even a
/// question.
///
/// Snapshot state by the strictest reading: it gates whether hits land AND
/// whether this body deals them, so a rollback that dropped it would disagree
/// with itself about damage. Games register it with their own rollback rows.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Empowered {
    /// Seconds left, or `None` for an empowerment HELD by whatever granted it.
    pub remaining: Option<f32>,
    pub traits: Empowerment,
}

impl Empowered {
    /// Grant `traits` for `seconds`, after which this leaves the body.
    pub fn for_seconds(traits: Empowerment, seconds: f32) -> Self {
        Self {
            remaining: Some(seconds),
            traits,
        }
    }

    /// Grant `traits` until whoever granted them takes them back. Nothing here
    /// expires it — the granting authority owns that, and usually already owns
    /// the state it derives from.
    pub fn held(traits: Empowerment) -> Self {
        Self {
            remaining: None,
            traits,
        }
    }
}

/// How hard a contact-harming body hits, and how far it throws what it hits.
///
/// Engine defaults rather than per-game numbers: a game that wants its own
/// authors them on the component. Deliberately lethal to a one-HP walker, which
/// is what "I flatten everything I run through" means in a platformer.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ContactHarm {
    pub damage: i32,
    /// Feel scale for the separating launch, in the same units every other
    /// knockback in the game is expressed in.
    pub knockback: f32,
}

impl Default for ContactHarm {
    fn default() -> Self {
        Self {
            damage: 100,
            knockback: 1.0,
        }
    }
}

/// Run every empowerment: hold its traits while it lasts, release them when
/// it ends.
///
/// Traits are re-asserted every tick rather than set once at the start. That is
/// not defensive coding — an empowerment is a CONTINUOUS claim ("I am
/// untouchable *now*"), and a system that stated it once would have to be
/// consulted by everything that might overwrite it. Re-stating is what makes the
/// claim true independently of who else writes.
///
/// do not add this to a game's schedule. [`EmpowermentLifecyclePlugin`]
/// installs it in [`EmpowermentExpiry`], and a second registration would tick
/// `remaining` twice per frame — a two-second grant lasting one. Order against
/// the SET instead.
pub fn run_empowerments(
    time: Res<ambition_time::WorldTime>,
    cast: ambition_characters::prepared::SessionCast,
    mut commands: Commands,
    mut bodies: Query<
        (
            Entity,
            Option<&mut Empowered>,
            Option<&CharacterForm>,
            &mut BodyHealth,
        ),
        Or<(With<Empowered>, With<CharacterForm>)>,
    >,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let shared_dt = time.sim_dt();
    let cast = cast.get();
    for (body, grant, worn, mut health) in &mut bodies {
        let mut live_grant = None;
        if let Some(mut empowered) = grant {
            // A HELD empowerment has no clock to run: it is live until its
            // granter removes it, and counting down toward an expiry that must
            // never arrive is how "indefinite" quietly becomes "about five
            // minutes".
            let live = match empowered.remaining {
                Some(remaining) => {
                    let dt = shared_dt * freeze.scale_of(body);
                    let next = remaining - dt;
                    empowered.remaining = Some(next);
                    next > 0.0
                }
                None => true,
            };
            if live {
                live_grant = Some(*empowered);
            } else {
                commands.entity(body).remove::<Empowered>();
            }
        }

        // ── Untouchable ───────────────────────────────────────────────────
        // Our reason only. A transformation beat overlapping this keeps its own,
        // and neither can strip the other by ending first. Written only when it
        // changes, because every worn body passes here each tick.
        let untouchable =
            empowerment_of(live_grant.as_ref(), worn, cast).holds(Empowerment::UNTOUCHABLE);
        if health.health.invulnerable.holds(Invulnerability::EMPOWERED) != untouchable {
            health
                .health
                .invulnerable
                .set(Invulnerability::EMPOWERED, untouchable);
        }
    }
}

/// Everything an empowered body touches takes the hit.
///
/// The `HARMS_ON_CONTACT` half, and the mirror of `apply_actor_contact_damage`:
/// that one is an actor's body hurting what it walks into, this is a body
/// hurting what it runs THROUGH. Same primitive, opposite direction, and both
/// end in a [`HitEvent`] the victim's own consumer resolves.
///
/// Who may be hit is decided relationally, by the shared
/// [`damage_lands_between`](crate::targeting::damage_lands_between) —
/// the same predicate every swing in the game asks. That is what makes this
/// actor-generic rather than a player rule: an empowered NPC flattens what an
/// NPC may flatten, without this system knowing what a player is.
///
/// a corpse is skipped, and so is a body its own vulnerability rule protects (i-frames, a dodge
/// roll, a parry).
///
/// A game that wants it runs it in `CombatSet::Materialize`, before the hit is resolved: the hit
/// channel is cleared on a rewind, so its reader must run later in the same tick. There it reads
/// the grant as the tick before left it, after that tick's [`EmpowermentExpiry`], so the frame an
/// empowerment ends is not a frame it flattens something.
pub fn apply_contact_harm(
    mut hit_events: crate::HitWriter<'_, '_>,
    cast: ambition_characters::prepared::SessionCast,
    empowered: Query<
        (
            Entity,
            (Option<&Empowered>, Option<&CharacterForm>),
            &ae::BodyKinematics,
            &ActorFaction,
            Option<&ambition_characters::control::DrivingParticipant>,
            Option<&ContactHarm>,
            Option<&crate::targeting::MatchTeam>,
        ),
        Or<(With<Empowered>, With<CharacterForm>)>,
    >,
    victims: Query<(
        Entity,
        &CenteredAabb,
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
        &BodyHealth,
        &ae::BodyMotionFacts,
        &ambition_platformer2d_core::BodyShieldState,
        &BodyCombat,
        Option<&crate::targeting::MatchTeam>,
        // The world's hands are off this body — a contact-harm empowerment does
        // not reach it either.
        (
            bevy::prelude::Has<crate::death_rules::OutOfPlay>,
            Option<&ambition_platformer2d_core::DepthPlane>,
        ),
    )>,
    // The rules of the striker's own live room, and the room it touches in.
    tuning: crate::rules::CombatTuningOf,
) {
    for (striker, (grant, worn), kin, striker_faction, striker_driver, harm, striker_team) in &empowered {
        if !empowerment_of(grant, worn, cast.get()).holds(Empowerment::HARMS_ON_CONTACT) {
            continue;
        }
        // A body touches only bodies of its own live room (OW1): two live
        // rooms share one local frame.
        let striker_room = tuning.room_of(striker);
        let friendly_fire = tuning.in_room(striker_room).map(|t| t.damage_policy()).unwrap_or_default();
        let harm = harm.copied().unwrap_or_default();
        // "Everything I touch" is literally this body's collision box.
        let volume = kin.aabb();
        for (
            victim,
            victim_aabb,
            victim_faction,
            victim_driver,
            victim_health,
            facts,
            shield,
            combat,
            victim_team,
            (victim_out_of_play, victim_plane),
        ) in &victims
        {
            if victim == striker || tuning.room_of(victim) != striker_room {
                continue;
            }
            if crate::util::body_is_untouchable(Some(victim_health), victim_out_of_play, victim_plane) {
                continue;
            }
            if !crate::targeting::damage_lands_between(
                tuning.relations(),
                crate::targeting::Combatant {
                    faction: *striker_faction,
                    driver: striker_driver,
                    team: striker_team,
                },
                crate::targeting::Combatant {
                    faction: *victim_faction,
                    driver: victim_driver,
                    team: victim_team,
                },
                friendly_fire,
                None,
                victim,
            ) {
                continue;
            }
            if !crate::util::body_vulnerable(
                victim_health.health.invulnerable,
                facts.evading(),
                shield,
                combat,
            ) {
                continue;
            }
            let victim_body = victim_aabb.aabb();
            if !volume.strict_intersects(victim_body) {
                continue;
            }
            // Thrown away from the striker along the world side axis. A contact
            // that produced no separation would leave the victim inside the
            // volume, taking the hit again the moment its i-frames lapse.
            let dir = if victim_body.center().x >= kin.pos.x {
                1.0
            } else {
                -1.0
            };
            hit_events.write(HitEvent { status: None,
                origin: None,
                properties: Default::default(),
                contact: None,
                pieces: Vec::new(),
                strike_sfx: None,
                volume: volume.into(),
                damage: harm.damage,
                source: HitSource::Contact,
                attacker: Some(striker),
                room: None,
                target: HitTarget::Body(victim),
                mode: HitMode::Knockback,
                knockback: Some(HitKnockback {
                    // An ordinary hit: it stuns.
                    reaction: ambition_platformer2d_core::hit_response::HitReaction::Strike,
                    dir,
                    magnitude: HitKnockbackMagnitude::FeelScale(harm.knockback),
                    source_pos: kin.pos,
                    impact_pos: victim_body.center(),
                    launch_dir: None,
                    follow: None,
                    guard: Default::default(),
                }),
                ignored_targets: Vec::new(),
                            attacker_move_instance: None,
            });
        }
    }
}

#[cfg(test)]
mod tests;

/// Schedule slot for [`run_empowerments`]. The engine owns expiry semantics; games order grants
/// before this set and effects that must observe expiry after it. It runs in `GameplayEffects`,
/// after grant sites; combat reads its result on the next tick ([`apply_contact_harm`]).
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct EmpowermentExpiry;

/// Installs empowerment ticking and removal cleanup. Removing [`Empowered`] sets the
/// `Invulnerability::EMPOWERED` projection back to what the worn character alone grants, whether
/// removal came from expiry, a granter, despawn, or rollback restoration.
pub struct EmpowermentLifecyclePlugin;

impl Plugin for EmpowermentLifecyclePlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::{
            Platformer2dSimulationPhase, SimScheduleExt,
        };
        app.add_observer(release_empowerment_projection);
        let sim = app.sim_schedule();
        app.configure_sets(
            sim,
            EmpowermentExpiry.in_set(Platformer2dSimulationPhase::GameplayEffects),
        );
        app.add_systems(sim, run_empowerments.in_set(EmpowermentExpiry));
    }
}

fn release_empowerment_projection(
    removal: On<bevy::ecs::lifecycle::Remove, Empowered>,
    cast: ambition_characters::prepared::SessionCast,
    mut bodies: Query<(&mut BodyHealth, Option<&CharacterForm>)>,
) {
    if let Ok((mut health, worn)) = bodies.get_mut(removal.entity) {
        let form_stays = empowerment_of(None, worn, cast.get()).holds(Empowerment::UNTOUCHABLE);
        health
            .health
            .invulnerable
            .set(Invulnerability::EMPOWERED, form_stays);
    }
}
