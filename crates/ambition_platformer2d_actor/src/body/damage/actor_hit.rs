//! Apply accepted hits and publish their combat stimuli.
//! Combat standing determines damage, knockback and death.
//! Branches on `ActorDisposition`, not an actor type — every actor is the same
//! unified cluster.

use bevy::prelude::Entity;

use super::super::ae;
use ambition_combat::components::ActorDisposition;
use ambition_combat::events::{GameplayBanner, HitEvent, HitSource, SetFlagsRequested};
use ambition_combat::loot::{DefeatSpoils, EconomySpoils};
use ambition_combat::events::ActorStimulus;
use ambition_sfx::SfxMessage;
use ambition_vfx::vfx::VfxMessage;

use super::*;

/// Peel-off speed (px/s) applied along the surface normal when a struck
/// surface-walker loses its cling. Enough to visibly pop off a wall/ceiling
/// before gravity takes over; tuned well under the patrol speed's order so it
/// reads as a knock, not a launch.
const CLING_DETACH_POP_SPEED: f32 = 180.0;

fn emit_guard_contact(
    writers: &mut FeatureHitWriters<'_, '_>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    victim: Option<&ambition_sfx::PresentationSourceId>,
    pos: ae::Vec2,
) {
    writers.sfx.in_space(ambition_vfx::sfx_space(room)).write_for_body(
        victim,
        SfxMessage::Play { id: ambition_sfx::ids::WORLD_ROCK_HIT, emitter: pos.into() },
    );
    writers.vfx.write_in(room, VfxMessage::Impact { pos, blow: ambition_vfx::ImpactBlow::PLAIN });
    writers.vfx.write_in(room, VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::ArmouredHit, pos)));
}

/// What a kill does to the dead body's own lifecycle.
///
/// A decision, extracted so it can be stated and tested rather than inferred
/// from the order of an `if`-chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum KillDisposition {
    /// The authored `RespawnPolicy::InPlace` arm: this body comes back where it
    /// fell, after this many seconds.
    RespawnInPlace(f32),
    /// Defeated in the world: the exploration economy pays out (bounty coin,
    /// heart, death explosion, split offspring) and the body stays down.
    Defeated,
    /// Gone. The body left the world, and there is no "in place" for it to come
    /// back to — its position is OUTSIDE the room, so an in-place respawn would
    /// put it straight back where the blast gate is waiting. It would die again
    /// on the next tick, respawn again, and the room would acquire a body whose
    /// whole behaviour is dying, each death arming a hitstop, which is a global
    /// clock beat paid by every other body in the room.
    ///
    /// An enemy that walks into a pit is simply gone, which is what the genre
    /// has always done with them.
    GoneFromTheWorld,
}

impl KillDisposition {
    pub(crate) fn is_gone(self) -> bool {
        matches!(self, Self::GoneFromTheWorld)
    }
}

/// Decide [`KillDisposition`] from what killed the body and what its archetype
/// authored. Leaving the world OUTRANKS the authored respawn policy, because
/// the policy's own precondition — that there is somewhere to come back to —
/// is exactly what leaving the world destroys.
pub(crate) fn kill_disposition(
    source: &HitSource,
    respawn: ambition_entity_catalog::placements::RespawnPolicy,
) -> KillDisposition {
    if matches!(source, HitSource::LeftTheWorld) {
        return KillDisposition::GoneFromTheWorld;
    }
    match respawn {
        ambition_entity_catalog::placements::RespawnPolicy::InPlace(seconds) => {
            KillDisposition::RespawnInPlace(seconds)
        }
        _ => KillDisposition::Defeated,
    }
}

/// The save flag that a death under `policy` writes, or `None` for a policy
/// that keeps no record. Room construction reads the same spellings back
/// (`PersistedFates::enemy_fate`). An authored death (a cutscene's `Fall`)
/// writes the same flag.
pub fn enemy_death_flag(
    policy: ambition_entity_catalog::placements::RespawnPolicy,
    id: &str,
) -> Option<String> {
    use ambition_entity_catalog::placements::DeathRecord;
    use ambition_persistence::save_data as flags;
    policy.death_record().map(|record| match record {
        DeathRecord::Forever => flags::enemy_dead_flag(id),
        DeathRecord::UntilRest => flags::enemy_dead_until_rest_flag(id),
    })
}

#[cfg(test)]
mod death_flag_tests {
    use super::*;
    use ambition_entity_catalog::placements::RespawnPolicy as P;
    use ambition_persistence::save_data as flags;

    /// The flag that a death writes is a flag that a load looks for, and the
    /// two policies that keep no record write none. The second half stops a
    /// summon from inheriting the death of an earlier summon with its id.
    #[test]
    fn a_policy_that_writes_a_flag_writes_one_a_load_looks_for() {
        assert_eq!(
            enemy_death_flag(P::DeadStaysDead, "EnemySpawn-1"),
            Some(flags::enemy_dead_flag("EnemySpawn-1"))
        );
        assert_eq!(
            enemy_death_flag(P::OnRest, "EnemySpawn-1"),
            Some(flags::enemy_dead_until_rest_flag("EnemySpawn-1"))
        );
        assert_eq!(enemy_death_flag(P::OnRoomReenter, "EnemySpawn-1"), None);
        assert_eq!(enemy_death_flag(P::InPlace(2.0), "EnemySpawn-1"), None);
    }
}

/// The root of the mortality tree's draws, apart from the death tree's (`0`),
/// so one hit's two trees do not draw the same number.
const MORTALITY_PATH: u64 = 0x6d6f_7274;

/// A dead hostile actor returns `false` (no-op).
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_actor_hit(
    event: &HitEvent,
    // The facts the body's mortality and death trees draw against beyond the
    // hit itself.
    fates: super::HitFates,
    cast: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    actor_entity: Entity,
    disposition: ActorDisposition,
    // Does a RULESET own this body's death? A match fighter's KO belongs to the
    // match, not to the world's exploration economy.
    ruleset_owns_death: bool,
    active_combatant: bool,
    em: &mut ambition_platformer2d_actor_spawn::body_seed::clusters::ActorMut<'_>,
    // The body's explicit movement policy, for typed policy operations (the
    // crawler cling-break detach).
    motion_model: &mut ambition_platformer2d_core::movement::MotionModel,
    // The body's combat state — the ONE post-hit i-frame authority for every
    // body (the player gates re-hits on the same `BodyCombat.damage_invuln_timer`).
    combat: &mut ambition_characters::actor::BodyCombat,
    // What a landed blow does to its motion (`CombatTuning::blows`).
    blows: ambition_combat::components::BlowResponse,
    wallet_shield: Option<ambition_damage::WalletArmor<'_>>,
    banner: &mut GameplayBanner,
    // Knockback feel values (§A2 step 6) — the same tuning the player's
    // knockback resolution reads.
    feel: ambition_combat::feel::FeelTuning,
    // The struck actor's held locomotion (local frame) for DI (CM2) — the SAME
    // `ActorControl` the brain writes, so a brain/RL victim DIs like a human.
    di_input_local: ae::Vec2,
    // CM8: how THIS body reacts to being hurt (its `CombatTuning.hurt_feedback`,
    // the ENEMY default today). The victim owns its spray/debris; the attack owns
    // only the strike sound.
    hurt: ambition_vfx::HurtFeedback,
    // The room's line between light and heavy hits (its game's rule). Only
    // the strike SOUND reads it.
    strike_weight: Option<ambition_combat::strike_weight::StrikeWeightRules>,
    // Does this hit come off a HEAVY attacker? — the heavier launch and the
    // longer hitstun (`feel.boss_*`).
    //
    // That is a source-specific formula for a fact about the ATTACKER, and it could only ever be
    // true for a body the vocabulary happened to have a word for — so a heavy NPC, a possessed
    // boss, or a match fighter with boss-class weight was unrepresentable. The caller asks the
    // attacker entity now.
    heavy_attacker: bool,
    // Is this body inside an EVADE? The published maneuver fact
    // (`BodyMotionFacts::evading`), resolved by the system that holds the
    // queries — the same shape `heavy_attacker` above already uses, and for the
    // same reason: the actor cluster is at Bevy's column ceiling and this is a
    // read of one component by entity.
    evading: bool,
    // Does another authority own where this body is (`PoseOwnedExternally`)?
    // Then its hit reaction stages the launch and writes no velocity.
    pose_held: bool,
    // ⭐ MAY THIS HIT SPEAK? — drawn by the caller, for the same reason
    // `heavy_attacker` and `evading` above are resolved there: the draw needs
    // the tick and the match, and this resolver holds neither.
    //
    // Jon, 2026-08-24: *"not have barks happen every time a character is hit.
    // Make it a more rare event."* `true` is every world that declared no rate.
    bark_allowed: bool,
    // The use of the move this body is playing, for the reaction to interrupt
    // (ACT1). Read by the caller, which holds the move query.
    playing_move: Option<u32>,
    writers: &mut FeatureHitWriters<'_, '_>,
) -> bool {
    let session_scope = writers.spawn_scope_from(actor_entity);
    // The struck body's live room: every effect of the hit is drawn there.
    let room = session_scope.room();
    // What the body's owner holds about how it takes a hit.
    let (held_floor, turns) = writers.reception_facts(actor_entity);
    // A body that turns blows gives an honest strike and takes no harm.
    if turns.turns(&event.source) {
        writers.receptions.record(actor_entity, event, ambition_damage::BodyHitResolution::Protected);
        if turns == ambition_combat::components::TurnsBlows::Visibly {
            combat.hit_flash = combat.hit_flash.max(0.18);
        }
        combat.note_struck();
        let impact = event.contact_on_box(em.kin.aabb());
        let victim_source = writers.source_of(Some(actor_entity));
        emit_guard_contact(writers, room, victim_source.as_ref(), impact);
        return true;
    }
    // THE QUESTION IS COMBAT STANDING, NOT SOCIAL MOOD. This asked
    // `disposition.is_peaceful()`, which made
    // `ActorDisposition` answer two things at once: *how does this actor regard
    // combat* and *may this body be hurt*. A fighter somebody entered into a
    // match had to stay `Hostile` merely to be damageable — and two
    // participant-driven fighters hold no AI target, so both stood down and neither
    // could hurt the other.
    //
    // being IN a fight is the stated decision, and it outranks whatever this
    // body's brain currently thinks. The provoke-before-damage behaviour a town
    // NPC needs is unchanged, because a town NPC is in no fight.
    //
    // and it is `ActiveCombatant`, not `RulesetOwnsDeath` — this asked the
    // death-ownership marker, which correlates and does not mean the same thing.
    // An eliminated fighter's body keeps standing, its death still belongs to
    // the match, and it is not fighting; the correlation breaks exactly there.
    if !ambition_combat::components::CombatStanding::of(disposition, active_combatant)
        .takes_damage()
    {
        // Body-generic post-hit i-frame — the same consume-time gate
        // `resolve_body_hit` applies to a hostile body: a body that registered
        // a hit within the last `ACTOR_DAMAGE_IFRAME_S` ignores further hits,
        // collapsing a sustained 60 fps overlap (lingering attack volume, body
        // contact, dialog-pinned body next to an enemy) to one hit per window.
        // An i-framed repeat returns false so the caller's
        // `actor_hit_this_event` stays unset (no feedback or hit bookkeeping).
        if !combat.vulnerable() {
            writers.receptions.record(actor_entity, event, ambition_damage::BodyHitResolution::Ignored);
            return false;
        }
        writers.receptions.record(actor_entity, event, ambition_damage::BodyHitResolution::Protected);
        // A protected body registers the hit without health damage. The
        // stimulus consumer owns retaliation, strike counts and speech.
        combat.hit_flash = combat.hit_flash.max(0.18);
        combat.note_struck();
        combat.damage_invuln_timer = ambition_platformer2d_actor_spawn::body_seed::clusters::ACTOR_DAMAGE_IFRAME_S;
        let impact = event.contact_on_box(em.kin.aabb());
        // A13: the authored strike sound is the ATTACKER's cue; the hurt fallback is
        // the VICTIM's, so both are resolved before the emitter borrows the writers.
        let attacker_source = writers.source_of(event.attacker);
        let victim_source = writers.source_of(Some(actor_entity));
        ambition_combat::util::emit_hit_feedback(
            &mut writers.sfx,
            &mut writers.vfx.for_room(room),
            &mut writers.debris,
            hurt,
            event.strike_sfx,
            event.damage,
            strike_weight,
            impact,
            event.knockback.and_then(|knockback| knockback.launch_dir.map(|dir| dir.world())),
            attacker_source.as_ref(),
            victim_source.as_ref(),
        );
        writers.actor_stimuli.write(ActorStimulus::DamagedBy {
            actor: actor_entity,
            source: event.attacker,
            damage: event.damage,
        });
        true
    } else {
        // Read the repeat window before the hit resets it. A block can
        // also speak. The room sets the chance for each eligible hit.
        let reaction = event.knockback.as_ref().map_or(Default::default(), |hit| hit.reaction);
        let gust = reaction == ae::hit_response::HitReaction::Windbox;
        let should_bark = !gust && !combat.recently_struck() && bark_allowed;
        // G1: resolved once for the whole branch, because every reaction below is
        // one of the two bodies' own — this actor's block clang, its hurt spray, its
        // death — and each was previously attributed to whoever owned the session.
        let attacker_source = writers.source_of(event.attacker);
        let victim_source = writers.source_of(Some(actor_entity));
        // Damage can increase after the health pool is empty.
        let rotation = em.health.damage_taken().max(0) as u32;
        let gravity_dir = -em
            .surface
            .surface_normal
            .normalize_or(ae::Vec2::new(0.0, -1.0));
        let caps = em.caps.clone();
        // What the body is actually holding, captured beside `caps` and for
        // the same reason: the death branch below runs after the resolver has
        // borrowed `em` mutably, and this is a read of pre-death state.
        // Only the body's own equipment becomes a dropped object. A hand that
        // holds an object leaves it by custody (`return_released_items`); a
        // bag's quantity stays the bag's; a move's prop is nobody's.
        let held_at_death = em
            .held_item
            .filter(|held| held.source == ambition_combat::held_items::HeldSource::Own)
            .map(|held| held.spec.clone());
        // THE shared victim-side mechanics (§A2): consume-time i-frame gate,
        // the reactive shield block (the body's RESOLVED guard — a possessing
        // human and an AI brain block identically, invariants I2/I3; the same
        // frame-agnostic directional rule the player uses), damage, death
        // flag, and hit-flash/i-frame arming. Actors pass multiplier 1.0 —
        // difficulty scaling is player policy.
        // Resolved BEFORE the shared mechanics, because it decides whether they
        // apply at all: the blast zone is not a hit anything can defend against.
        let the_world_kills = event.source.is_the_worlds_kill();
        // What this hit may do to the body's life: its mortality tree's answer
        // (`ambition_characters::actor::mortality`). The engine's own rule comes
        // first: leaving the world, and drowning, kill. A tree with no answer is the default.
        let facts = event.mortality_facts(fates.last_survivor);
        let outcome = {
            use ambition_characters::actor::mortality::{self as fate, MortalityOutcome};
            if the_world_kills {
                MortalityOutcome::Kill
            } else {
                caps.mortality
                    .as_deref()
                    .and_then(|tree| fate::evaluate(tree, &facts, &|_| true, &mut fates.draw(), MORTALITY_PATH))
                    .unwrap_or(MortalityOutcome::Dies)
            }
        };
        let (mortality, beaten_at, held_at) = {
            use ambition_characters::actor::mortality::MortalityOutcome;
            use ambition_damage::HitMortality;
            match outcome {
                MortalityOutcome::Kill => (HitMortality::Kill, None, None),
                MortalityOutcome::Dies => (HitMortality::Dies, None, None),
                MortalityOutcome::Survive => (HitMortality::Survive, None, None),
                MortalityOutcome::Beaten { at } => (HitMortality::Dies, Some(at), None),
                MortalityOutcome::Floor { at } => (HitMortality::Dies, None, Some(at)),
            }
        };
        let shield_tuning = motion_model.shield_tuning();
        // `Copy` reads taken before the guard borrows the velocity.
        let victim_facing = em.kin.facing;
        let victim_pos = em.kin.pos;
        let victim_size = em.kin.size();
        // A body beaten at a floor takes no more than brings it there; the
        // blast zone is not a blow, and still ends it.
        // The higher of the scene's floor and the one the body's owner holds;
        // else the floor its death traits state.
        let held = (held_floor.0 > 0).then_some(held_floor.0);
        let floor = match (em.scene_damage_floor.map(|floor| floor.0), held) {
            (Some(scene), Some(held)) => Some(scene.max(held)),
            (scene, held) => scene.or(held),
        }
        .or(beaten_at)
        .max(held_at);
        // The victim's worn damage factor (an aura form's defense, SM12).
        let taken = ambition_characters::equipment::scaled_damage(
            event.damage,
            ambition_characters::equipment::damage_scale(
                writers.gear.get(actor_entity).ok(),
                ambition_characters::equipment::body_param::DAMAGE_TAKEN,
            ),
        );
        let damage = match floor {
            Some(floor) if mortality != ambition_damage::HitMortality::Kill => {
                taken.min((em.health.current() - floor).max(0))
            }
            _ => taken,
        };
        let resolution = if event.mode == ambition_combat::HitMode::Capture {
            ambition_damage::resolve_capture_damage(Some(&mut *em.health), damage, mortality)
        } else {
            ambition_damage::resolve_body_hit(
                reaction,
                combat,
                Some(&mut *em.health),
                // No actor archetype wears equipment armor today; the resolver
                // supports it generically, but nothing threads a `WornEquipment` here.
                None,
                wallet_shield,
                ambition_damage::GuardUnderFire::offered_to(
                    event.knockback.as_ref(),
                    &mut *em.shield,
                    shield_tuning,
                    &mut em.kin.vel,
                    victim_size,
                ),
                victim_facing,
                victim_pos,
                event.guard_position(event.volume.center(), gravity_dir),
                gravity_dir,
                damage,
                1.0,
                mortality,
                ambition_damage::BodyHitFeel {
                    hit_flash: 0.16,
                    // SCALED BY THE MATCH'S RULE, so a game whose moves author
                    // their own multi-hit cadence can say it has no blanket window
                    // — see `CombatRules::hit_repeat_window_scale`. An
                    // undeclared world multiplies by `1.0`.
                    //
                    // ⭐ AND NOT ARMED BY A MOVE'S OWN STRIKE. The window is a
                    // repeat guard for hits with no ledger of their own (a body's
                    // contact, a hazard). A move's volume keeps one per pulse
                    // (`HitboxHits`, handed along contiguous windows), so a
                    // second hit from it is a separate pulse its author wrote: a
                    // drill, a flurry, a confirm into a string. A window armed
                    // here would swallow every pulse closer than 0.2 s, and the
                    // Lunge's flurry landed one hit in four. A window armed by
                    // anything else still holds a move's strike off.
                    // A body that takes blows standing has no repeat window: two
                    // blows in one window both land.
                    damage_invuln_time: if event.attacker_move_instance.is_some()
                        || blows == ambition_combat::components::BlowResponse::Stands
                    {
                        0.0
                    } else {
                        ambition_platformer2d_actor_spawn::body_seed::clusters::ACTOR_DAMAGE_IFRAME_S * feel.hit_repeat_window_scale
                    },
                    block_hit_flash: 0.16,
                    block_invuln_floor: ambition_platformer2d_actor_spawn::body_seed::clusters::ACTOR_DAMAGE_IFRAME_S
                        * feel.hit_repeat_window_scale,
                    armor_hitstop_time: 0.070,
                    block_hitlag_s: ambition_damage::block_hitlag(&feel, event.damage, event.properties.hitlag_scale, heavy_attacker),
                },
                evading,
                the_world_kills,
            )
        };
        let reception = writers.receptions.record(actor_entity, event, resolution);
        if resolution == ambition_damage::BodyHitResolution::Ignored {
            return false;
        }
        // CM1 death policy: an `Unbounded` (smash-percent) body never dies from
        // its meter — the blast-zone/OOB gate owns its death — so a meter-kill
        // is suppressed. `HpDepleted` (the default) kills as before: parity.
        // Computed HERE, before the bark, so a LETHAL hit does not also speak a
        // hit line: a dying body presents its death (the Death SFX + burst +
        // debris below), not an "ow!".
        //
        // The blast zone is the OTHER half of that sentence, and it kills
        // whatever it catches. `Unbounded` says "the meter never kills me, the
        // world does"; filtering the world's own kill through the meter's
        // policy would leave such a body immortal, which is exactly why nothing
        // in production had ever selected `Unbounded`.
        // A `Kill` empties the pool whatever the death policy, so it ends an
        // `Unbounded` body too.
        let killed = the_world_kills
            || (matches!(
                resolution,
                ambition_damage::BodyHitResolution::Damaged { died: true, .. }
            ) && (em.health.policy().kills_at_max() || mortality == ambition_damage::HitMortality::Kill));
        // Which death the body plays, chosen with the hit in hand and written
        // to its death beat before the beat starts this tick.
        let death_style = if killed {
            let style = caps.choose_death(&facts, &mut fates.draw());
            let row_s = caps.death_style(style).and_then(|chosen| chosen.row.as_ref()).map(|row| row.1);
            writers.commands.entity(actor_entity).queue(move |mut body: bevy::prelude::EntityWorldMut| {
                if let Some(mut beat) = body.get_mut::<ambition_combat::components::DeathBeat>() {
                    beat.choose(style, row_s);
                }
            });
            caps.death_style(style).map(|chosen| chosen.style.clone())
        } else {
            None
        };
        if killed {
            // The defeat as a fact, before any owner takes its consequences.
            let object = writers.objects.reference(actor_entity);
            let by = event.attacker.and_then(|attacker| writers.objects.reference(attacker));
            if let (Some(object), Some(room), Some(defeats)) = (object, room, writers.defeats.as_mut()) {
                defeats.write(ambition_platformer2d_shared_tangle::lifecycle::DefeatCommitted {object, by, room});
            }
        }
        if event.mode == ambition_combat::HitMode::Capture && !killed {
            writers.receptions.finalize(reception, ambition_damage::reception::HitReaction::None);
            return true;
        }
        if should_bark && !killed {
            use ambition_characters::actor::character_catalog::BarkSituation;
            // Peaceful warnings belong to the stimulus that can provoke
            // a resident. The current form supplies the combat response.
            let occasion = if resolution.damage_applied() > 0 { "combat.hit" } else { "combat.block" };
            let line = writers.worn.get(actor_entity).ok().and_then(|form| {
                let voice = &cast?.get(form.id())?.voice;
                voice.occasion_line(occasion, rotation)
                    .or_else(|| voice.line(BarkSituation::OnHit, rotation))
            });
            if let Some(line) = line {
                writers.vfx.write_in(room, VfxMessage::SpeechBubble {
                    speaker: Some(actor_entity),
                    pos: crate::body::movement::bark_anchor(em.kin),
                    text: line.to_string(),
                },
                );
            }
        }
        if resolution == ambition_damage::BodyHitResolution::Blocked {
            // The guard costs nothing but consumes the hit: no damage, no
            // knockback, just a clang. A blocked hit still counts as "took the
            // hit" (returns true) so the caller plays the shared hitstop.
            let impact = event.contact_on_box(em.kin.aabb());
            // The guard is the VICTIM's, so the clang is the victim's cue: a
            // shielded Sanic clangs out of Sanic's bank.
            emit_guard_contact(writers, room, victim_source.as_ref(), impact);
            // The attacker's move learns it was blocked, not that it missed.
            writers.receptions.finalize(reception, ambition_damage::reception::HitReaction::None);
            return true;
        }
        if let ambition_damage::BodyHitResolution::WalletShielded { spent } = resolution {
            writers
                .wallet_shield_spent
                .write(ambition_damage::WalletShieldSpent {
                    victim: actor_entity,
                    amount: spent,
                    pos: em.kin.pos,
                });
        }
        if resolution == ambition_damage::BodyHitResolution::Armored {
            // A worn armor row absorbed the hit (no actor wears one today; kept
            // exhaustive so the generic resolver stays honest). Took the hit, no
            // damage, no death, no knockback.
            writers.receptions.finalize(reception, ambition_damage::reception::HitReaction::None);
            return true;
        }
        // ⭐ A HIT TAKES THE HANG. Jon, 2026-08-24: *"A character can just stay
        // on the ledge, and there is no way to knock them off. If you get hit
        // you should fall off the ledge at least."*
        //
        // ⛔⛔ THE RULE EXISTED AND ONLY THE PLAYER ROAD CALLED IT. Both of
        // `damage_apply`'s `HitMode::Knockback` arms knock the hanging PLAYER
        // off through `knock_off_ledge`; this generic actor road never did, so
        // every CPU fighter — and in the arena, every fighter, because a
        // platform fighter's roster is actors — hung through an edge-guard
        // untouched. The typed op arms the re-grab lockout with it, so the body
        // falls with the knockback instead of re-latching on the next frame.
        //
        // Before the knockback below and outside its `Option`: a damaging hit
        // that authored no launch still ends the hang, exactly as it does for
        // the player. A blocked or armored hit returned above and never reaches
        // here.
        // §A2 step 6 (FEEL-BLIND): a struck actor rides the SAME feel-tuned,
        // frame-agnostic knockback resolution the player does — side away from
        // the source, rise against ITS gravity — replacing the old inline
        // `local.y - 90 max -280` pop. The data comes from the event's
        // `HitKnockback` (attached by hitboxes / body-contact / hazards). A hit
        // with none leaves the velocity alone.
        //
        // One producer used the channel (the dive corridor, at 1.4) and its magnitude never reached
        // a victim. Both the field and this arm are deleted: a producer that wants a shove attaches
        // a `HitKnockback`, and there is nowhere left to put a magnitude that silently evaporates.
        //
        // ⛔⛔ AND IT IS NOT CONDITIONAL ON A LAUNCH. This whole block sat inside
        // `if let Some(k) = knockback`, so a damage-only hit — a hazard, a chip,
        // a poison tick — skipped the shared reaction outright and with it every
        // fact of having been hit: no hitlag, no ledge drop, no dodge back. The
        // player road ran it and erased the body's velocity instead. Two roads,
        // wrong in opposite directions, which is D203's whole subject.
        //
        // ⇒ every ACCEPTED damaging hit runs the reaction, and the reaction
        // decides what a missing launch means.
        let knockback = event.knockback.clone();
        if blows == ambition_combat::components::BlowResponse::Stands
            || event.mode == ambition_combat::HitMode::Capture
        {
            // It takes the blow standing: the move that hurt it connected, with
            // the amount applied, and its reaction is none (zero hitlag).
            writers.receptions.finalize(reception, ambition_damage::reception::HitReaction::None);
        } else {
            let k = knockback;
            let boss_hit = heavy_attacker;
            // §A2 step 7 (FEEL-BLIND): the launch also arms the shared stagger
            // (hitstun / recoil-lock / hitstop on `BodyCombat`), consumed by
            // the actor driver's post-hit input gate + hitstop dt beat — an
            // actor staggers exactly like the player.
            let pos = em.kin.pos;
            let facing = em.kin.facing;
            // Read before the reaction runs, from the facts it will read.
            let interrupted_move = playing_move.filter(|_| {
                ambition_combat::hit_reaction::reaction_interrupts(
                    k.as_ref(),
                    event.properties,
                    event.status,
                    combat,
                    event.damage,
                    em.ground.on_ground,
                )
            });
            let reaction = ambition_combat::hit_reaction::apply_body_hit_reaction(
                &mut em.kin.vel,
                &mut em.flight,
                combat,
                pos,
                facing,
                gravity_dir,
                boss_hit,
                k.as_ref(),
                event.damage, event.properties, event.status,
                di_input_local,
                ambition_combat::hit_reaction::VictimStance {
                    grounded: em.ground.on_ground,
                    crouching: em.body_mode.body_mode == ae::BodyMode::Crouching,
                    pose_held,
                    material: em.kin.material,
                },
                // ⭐ THE AIR DODGE A HIT GIVES BACK — one resource, and the
                // reaction's rather than each road's (D203). ⛔ NOT the double
                // jump: a spent second jump stays spent through an ordinary
                // edge-guard hit, which is what makes taking one worth doing.
                Some(&mut *em.dodge),
                // …and the helpless EPISODE the hit ends, WITH the recovery
                // charge it was punishing for. The double jump above still does
                // not come back; the two differ because freefall is a
                // punishment and a spent midair jump is not.
                Some(&mut *em.jump),
                Some((motion_model, em.ledge)),
                feel,
            );
            // ⭐ THE HIT'S RESULT, for the simulation — the actor road's half of
            // the fact the match freeze reads. Beside the reaction because THAT
            // is where the hitlag exists: publishing beside the resolution
            // instead reported zero for every hit.
            writers.receptions.finalize(
                reception,
                ambition_damage::reception::HitReaction::Earned { hitlag_seconds: reaction.hitlag, interrupted_move },
            );
            #[cfg(feature = "causal")]
            if let Some(reactions) = writers.reactions.as_mut() {
                reactions.write(ambition_damage::BodyReactionApplied {
                    body: actor_entity,
                    reaction: reaction.outcome,
                });
            }
            #[cfg(not(feature = "causal"))]
            let _ = reaction;
        }
        // CM8: THE one victim-side reaction — the striking attack's `strike_sfx`
        // (a sword vs a goblin claw) over this body's own `HurtFeedback` spray.
        // An ordinary actor's profile is `ENEMY` (plain tick, no red burst), so
        // this body never borrows the player's "you got hurt" cue. A killed body
        // still gets its death drama below, layered on this landing reaction.
        let impact = event.contact_on_box(em.kin.aabb());
        // A13: the authored strike sound is the ATTACKER's cue; the hurt fallback is
        // the VICTIM's. Both were resolved at the top of this branch, before the
        // emitters borrow the writers.
        if !gust && event.mode != ambition_combat::HitMode::Capture {
            ambition_combat::util::emit_hit_feedback(
                &mut writers.sfx,
                &mut writers.vfx.for_room(room),
                &mut writers.debris,
                hurt,
                event.strike_sfx,
                event.damage,
                strike_weight,
                impact,
                event.knockback.and_then(|knockback| knockback.launch_dir.map(|dir| dir.world())),
                attacker_source.as_ref(),
                victim_source.as_ref(),
            );
        }
        // Cling-break: a struck crawler (puppy-slug) is knocked off its
        // surface — the TYPED detach operation on its movement policy plus a
        // peel impulse on shared velocity. It falls under the live frame until
        // its own contact rule re-attaches it. Archetypes authored with
        // `cling_breaks_on_hit: false` hold on when hit.
        if !killed && em.config.tuning.cling_breaks_on_hit {
            if let ambition_platformer2d_core::movement::MotionModel::AdhesiveCrawler(crawler) =
                motion_model
            {
                let peel = em.surface.surface_normal * CLING_DETACH_POP_SPEED;
                crawler.detach();
                em.ground.on_ground = false;
                em.kin.vel += peel;
            }
        }
        // A body that splits in the world does not die there: its death row
        // is its division, so it is not shown as a death below.
        let mut divides = false;
        // The world economy's share of this defeat, when it runs the world's
        // death consequences. Stated with the role's drops below; the item
        // domain decides what falls.
        let mut economy: Option<EconomySpoils> = None;
        if killed && ruleset_owns_death {
            // THE KO, announced (S4). This branch is exactly where a match
            // rather than the world takes over, so it is where the stocks loop
            // is told. Health is the wrong signal for it: an `Unbounded`
            // fighter's pool is FULL at the moment it is thrown off the stage,
            // so a rule watching `alive()` would watch a healthy fighter fall
            // out of the world forever.
            writers
                .knockouts
                .write(ambition_combat::stocks::BodyKnockedOut {
                    body: actor_entity,
                    cause: event.source.clone(),
                });
            // A RULESET owns this body's death (`RulesetOwnsDeath`). Health is
            // already zero and stays zero, and NONE of the world's death
            // consequences run: no bounty coin, no heart, no death explosion, no
            // split offspring, no held-item drop, no in-place respawn timer.
            //
            // Those are an exploration economy. An arena has no economy, and a
            // round that funds the player's wallet and detonates the loser is
            // not a round.
        } else if killed && kill_disposition(&event.source, em.config.tuning.respawn).is_gone() {
            // GONE — see [`kill_disposition`]. No respawn timer, and no
            // exploration payout either: a bounty coin, a heart, or a death
            // explosion dropped at this corpse would land in the void, somewhere
            // no player can ever walk to.
            //
            // The type's own doc claims it is *"a decision, extracted so it can be stated and
            // tested rather than inferred from the order of an `if`-chain"* — and the chain went on
            // inferring it. Asking the decision makes the extraction load-bearing instead of
            // decorative.
            banner.show_in(room, format!("{} fell out of the world", em.identity.name), 2.2);
        } else if killed {
            // `health.damage` already zeroed HP → `alive()` is false; no flag to
            // flip. ONE death path, matched on the ONE authored policy (ADR 0022).
            if let KillDisposition::RespawnInPlace(respawn_s) =
                kill_disposition(&event.source, em.config.tuning.respawn)
            {
                em.status.respawn_timer = respawn_s;
                banner.show_in(room, format!("{} dropped; respawning", em.identity.name), 2.6);
            } else {
                banner.show_in(room, format!("defeated {}", em.identity.name), 2.6);
                // The earn side: the item domain pays a bounty and sometimes a
                // heart for this defeat. A defeated body that drops what it
                // wields leaves it as a `GroundItem` the player can grab and
                // use (a pirate's gun-sword); a hand that holds a world object
                // leaves that by custody instead.
                economy = Some(EconomySpoils {
                    id: em.identity.id.clone(),
                    weapon: held_at_death
                        .clone()
                        .filter(|_| caps.drops_held_item),
                });
                // A volatile body's blast and a dividing body's two halves
                // come at the end of its death row, which draws the lead-in
                // (the fuse burning down, the lobes pulling apart); see
                // `death_effects::run_death_row_finales`. This death is one
                // that runs the world's death consequences, so it is due.
                divides = caps.divides_into.is_some();
                if caps.has_death_row_finale() {
                    writers.commands.entity(actor_entity).queue(|mut body: bevy::prelude::EntityWorldMut| {
                        if let Some(mut beat) = body.get_mut::<ambition_combat::components::DeathBeat>() {
                            beat.finale_due = true;
                        }
                    });
                }
                // A spirit bursts into shots that run the floor out of it.
                if let Some(burst) = caps.bursts_into.as_ref() {
                    let projectiles = &mut writers.projectiles;
                    let feet = em.kin.pos.y + em.kin.size().y * 0.5;
                    for k in 0..burst.count {
                        let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
                        let spawn = ambition_projectiles::ProjectileSpawn {
                            reply: None,
                            properties: Default::default(),
                            guard: Default::default(),
                            origin: ae::Vec2::new(em.kin.pos.x, feet - burst.half_extent[1] - 2.0),
                            dir: ae::Vec2::new(dir, 0.0),
                            speed: burst.speed * burst.slowing.powi((k / 2) as i32),
                            damage: burst.damage,
                            max_lifetime: burst.life_s,
                            half_extent: ae::Vec2::from(burst.half_extent),
                            gravity: 0.0,
                            visual_id: burst.visual.clone(),
                            bounces: 0,
                            bounce_on_world_contact: false,
                            splash_half_extent: 0.0,
                            boomerang_return_s: None,
                        };
                        projectiles.write(ambition_combat::projectile_spawn::ProjectileSpawnRequest::open(
                            actor_entity,
                            spawn,
                            ambition_combat::projectile_spawn::ProjectileStart::StepThisTick,
                        ));
                    }
                }
                // Persist the death per the authored policy (ADR 0022).
                // `encounter:*` ids keep their own state machine; `InPlace`
                // is unreachable here (the timer arm above returned).
                if !em.identity.id.starts_with("encounter:") {
                    let flag_id = enemy_death_flag(em.config.tuning.respawn, &em.identity.id);
                    if let Some(id) = flag_id {
                        // From the dead body's room, at this tick: a rewind
                        // of the room takes the death back (ISL-2d).
                        let written = room.zip(writers.tick.as_deref()).map(|(room, tick)| {
                            ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
                        });
                        writers.set_flag.write(SetFlagsRequested {
                            changes: vec![(id, true)],
                            reply: None,
                            written
                        });
                    }
                }
            }
        }
        // THE DEATH DRAMA, for every body that died — which arm it took decides
        // the ECONOMY, not whether anybody notices.
        //
        // A round that ends with no sound is a round nobody notices, and the KO is the whole payoff
        // of a platform fighter.
        //
        // The `RulesetOwnsDeath` arm's own comment lists what an arena must not
        // have and it is all economy — bounty coin, heart, death explosion,
        // split offspring, held-item drop, respawn timer. A body dying in its
        // own voice is not on that list and never was.
        if killed {
            // The spoils, as a fact. Only a body with a simulation identity
            // can leave any: each drop states whose death it fell out of.
            let role = writers.defeat_drops.get(actor_entity).ok().cloned();
            if economy.is_some() || role.is_some() {
                if let Some(parent) = super::drop_parent(writers, actor_entity, "body", &em.identity.id) {
                    if let Some(spoils) = writers.spoils.as_mut() {
                        spoils.write(DefeatSpoils {
                            body: actor_entity,
                            parent,
                            scope: session_scope,
                            pos: em.kin.pos,
                            economy: economy.take(),
                            role,
                        });
                    }
                }
            }
            if !divides {
                writers.vfx.write_in(room, VfxMessage::DefeatAccent { pos: em.kin.pos });
            }
            // A body dies in its OWN voice: the cue its character authors, or
            // the death cue of the game that owns the body.
            let death_cue = match death_style
                .as_ref()
                .and_then(|style| style.sound.as_deref())
                .or(caps.death_sound.as_deref())
            {
                Some(sound) => SfxMessage::Play {
                    id: ambition_sfx::SfxId::new(sound),
                    emitter: (em.kin.pos).into(),
                },
                None => SfxMessage::Death { pos: em.kin.pos },
            };
            writers.sfx.in_space(ambition_vfx::sfx_space(room)).write_for_body(victim_source.as_ref(), death_cue);
        }
        true
    }
}
