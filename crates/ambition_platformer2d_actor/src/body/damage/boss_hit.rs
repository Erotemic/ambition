//! Applying a hit to a boss: mutating the boss ENTITY's HP + phase directly.
//!
//! Boss HP/phase authority is entity-local (`BossEncounter.health` +
//! `BossEncounter.encounter: ActorPhaseState`). Player damage mutates the entity in
//! place via [`apply_entity_boss_damage`]; the death CONSEQUENCES that aren't
//! immediate VFX (save Cleared + quest + music restore) are resolved by
//! `update_boss_encounters` when the death settles (`death_settled`), in the
//! tick of the kill or the next tick with a running clock.

use super::super::ae;
use ambition_combat::events::{GameplayBanner, HitEvent};
use ambition_platformer2d_items::loot::{drop_ability_pickup, drop_currency_coin, drop_health_pickup,
};
// Only the exploding-mite blast test pins this drop tuning constant; the drop
// tests query `PickupFeature` directly. Both are test-only now that the drop
// spawners live in `damage_drops`.
use ambition_boss_encounter::BossEncounter;
use ambition_sfx::SfxMessage;
use ambition_vfx::vfx::{DebrisBurstMessage, ParticleKind, PhysicsDebrisCue, VfxMessage};

use super::*;

/// Apply damage to entity-local boss health and phase authority.
///
/// Boss phase policy rejects hits while invulnerable. Bosses currently use no
/// post-hit i-frame and no body shield. A lethal result sets the death phase.
pub(crate) fn apply_entity_boss_damage(
    status: &mut BossEncounter,
    health: &mut ambition_characters::actor::BodyHealth,
    combat: &mut ambition_characters::actor::BodyCombat,
    wallet_shield: Option<ambition_damage::WalletArmor<'_>>,
    floor: ambition_combat::components::HealthFloor,
    amount: i32,
) -> ambition_damage::BodyHitResolution {
    // Its floor: no hit takes it below. A hit at the floor lands as an
    // invulnerable beat's does. The beat itself is the body's
    // `Invulnerability::ENCOUNTER` reason, which the shared mechanics read.
    let amount = if floor.0 > 0 { amount.min(health.current() - floor.0) } else { amount };
    if amount <= 0 {
        return ambition_damage::BodyHitResolution::Ignored;
    }
    // THE shared victim-side mechanics. The guard is `None` — a boss carries no
    // `BodyShieldState`, so there is nothing to block with and nothing to spend.
    let resolution = ambition_damage::resolve_body_hit(
        combat,
        Some(health),
        // Bosses wear no equipment; armor is inert here.
        None,
        wallet_shield,
        None,
        0.0,
        ae::Vec2::ZERO,
        ae::Vec2::ZERO,
        ae::Vec2::new(0.0, 1.0),
        amount,
        1.0,
        false,
        ambition_damage::BodyHitFeel {
            hit_flash: 0.18,
            damage_invuln_time: 0.0,
            block_hit_flash: 0.0,
            block_invuln_floor: 0.0,
            armor_hitstop_time: 0.070,
        },
        // A boss carries no `BodyMotionFacts` and has no dodge to be inside, so
        // there is no evade for the eligibility gate to honour.
        false,
        // NOT unstoppable, because this path cannot tell. It takes an `amount`
        // and never sees the `HitEvent`, so it has no source to match on — and
        // the blast zone's own hit is stamped `HitTarget::Body`, which routes
        // through the actor consumer rather than here. If a boss ever needs to
        // be blasted out of a stage, the source has to reach this function
        // first; guessing `true` here would make every boss hit unblockable.
        false,
    );
    if matches!(resolution, ambition_damage::BodyHitResolution::Damaged { died: true, .. }) {
        if let Some(phase) = status.encounter.as_mut() {
            let _ = phase.kill();
        }
    }
    resolution
}

/// Mutates the boss ENTITY's HP + phase directly via [`apply_entity_boss_damage`] (the entity is
/// the source of truth). Cut-rope puzzle bosses give honest local impact feedback but take no HP
/// damage from ordinary player hits.
///
/// Early-returns `false` for a dead boss, a miss against the live damageable volumes, or an
/// invulnerable-phase swallow.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_boss_hit(
    event: &HitEvent,
    // The playtest aid (`ambition_boss_encounter::playtest`): this hit deals at
    // least what takes the boss to its next phase boundary.
    reaches_next_phase: bool,
    boss_entity: bevy::prelude::Entity,
    boss: ambition_boss_encounter::BossMut<'_>,
    // The boss's shared body components (§A1): `BodyHealth` is the HP
    // authority, `BodyCombat.hit_flash` the one damage-blink.
    health: &mut ambition_characters::actor::BodyHealth,
    combat: &mut ambition_characters::actor::BodyCombat,
    wallet_shield: Option<ambition_damage::WalletArmor<'_>>,
    // ⛔⛔ **A2a: THE PUBLISHED GEOMETRY, NOT THREE INPUTS TO RE-DERIVE IT.**
    // This took `boss_catalog`, `attack_state` and `animation_frame` for one
    // purpose — building a `BossVolumeContext` and deriving the hurt parts,
    // twice in this function — and the projectile preflight derived the same
    // fact a third time. None of the three read what
    // the hurt-volume publication publishes, so a boss's authored
    // hurtboxes governed nothing on the damage road and an authored EMPTY
    // override still offered a target. One publication, read here.
    damageable: &ambition_combat::components::DamageableVolumes,
    banner: &mut GameplayBanner,
    // The character catalog: a boss speaks the barks of the row its
    // encounter names as `voice`.
    characters: &ambition_characters::actor::character_catalog::CharacterCatalog,
    // CM8: how this boss reacts to being hurt (its `CombatTuning.hurt_feedback`,
    // ENEMY by default). The attack contributes only its strike sound.
    hurt: ambition_vfx::HurtFeedback,
    // The room's line between light and heavy hits (its game's rule). Only
    // the strike SOUND reads it.
    strike_weight: Option<ambition_combat::strike_weight::StrikeWeightRules>,
    // The item catalog: which item the ability a defeated boss drops is.
    items: &ambition_items::ItemCatalog,
    writers: &mut FeatureHitWriters<'_, '_>,
) -> bool {
    let session_scope = writers.spawn_scope_from(boss_entity);
    // The effects of a hit on the boss are drawn in the boss's own live room.
    let room = session_scope.room();
    if !health.alive() {
        writers.receptions.record(boss_entity, event, ambition_damage::BodyHitResolution::Ignored);
        return false;
    }
    let impact = if matches!(event.target, ambition_combat::events::HitTarget::Feature(recipient) if recipient == boss_entity) {
        event.contact_for(boss_entity).map_or_else(|| event.volume.center(), |contact| contact.point)
    } else {
        let Ok(hurt_parts) = damageable.pieces(boss_entity, Some(&*boss.kin), writers.geometry.as_deref(), room) else { return false; };
        let Some(part) = hurt_parts.iter().find(|part| event.meets_piece(part)) else { return false; };
        event.impact_on_piece(part)
    };
    // A guarded hull (`ambition.boss.guard`, the Mockingbird out of reach)
    // turns blows the way a puzzle boss does: an honest clang, no HP.
    let (floor, turns) = writers.reception_facts(boss_entity);
    if turns.turns(&event.source) {
        writers.receptions.record(boss_entity, event, ambition_damage::BodyHitResolution::Protected);
        // Environmental puzzle bosses (e.g. the Smirking Behemoth) take
        // no HP from ordinary player hits; those should give honest local
        // feedback only when they overlap the body hurtbox. The authored
        // environmental rule (the rope/anvil trap in
        // `ambition_content::bosses::cut_rope`) owns the only kill
        // condition. This is data-driven via `environmental_kill_only`
        // so core never names a specific boss. Keep this before the
        // generic damage branch so harmless feedback cannot accidentally
        // route through `record_boss_damage`.
        {
            // A guarded boss does not flash: a flash reads as a blow that
            // landed (Jon, 2026-10-21, of Wolfenstein's serum: "He should also
            // be invulnerable"). The clang and the spark say it was turned.
            if turns == ambition_combat::components::TurnsBlows::Visibly {
                combat.hit_flash = 0.18;
            }
            combat.note_struck();
            // CM8: an honest strike clang + spark even though this puzzle boss
            // takes no HP from the hit.
            // A13: the authored strike sound is the ATTACKER's cue; the hurt fallback is
            // the VICTIM's, so both are resolved before the emitter borrows the writers.
            let attacker_source = writers.source_of(event.attacker);
            let victim_source = writers.source_of(Some(boss_entity));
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
            return true;
        }
    }
    // The published parts already read `BossAttackState` and the live animation
    // sample — `state_boss_reception_facts` does that once, after
    // `Playback`, so GNU-ton's head-descent window and the standard whole-body
    // hurtbox agree because they are the SAME value rather than because two
    // derivations were written to match.
    // Read before the hit can mark it struck: the bark below is debounced by
    // the recent-strike window (not by the flash, whose length is
    // presentation).
    let should_bark = !combat.recently_struck();
    // The strike reached it, whether or not it is hurt: the recent-strike
    // window opens (a swing that meets a boss is a strike that met it).
    combat.note_struck();
    // The strikes it had taken before this one: the bark's line is chosen by it.
    let strikes = health.max() - health.current();
    let mut amount = event.damage.max(1);
    if reaches_next_phase {
        if let Some(phase) = boss.status.encounter.as_ref() {
            amount = amount.max(ambition_boss_encounter::playtest::damage_to_next_phase(
                phase,
                health.current(),
                health.max(),
            ));
        }
    }
    // The boss ENTITY is the source of truth: mutate its HP + phase in place.
    // `applied` is false during invulnerable phases (Intro / Transition / the
    // transition_lock tell) so we suppress the hit VFX; `killed` flags the lethal
    // hit. The death CONSEQUENCES that aren't immediate feedback (save Cleared +
    // quest + music restore) are resolved by `update_boss_encounters` when the
    // death settles.
    let resolution = apply_entity_boss_damage(boss.status, health, combat, wallet_shield, floor, amount);
    writers.receptions.record(boss_entity, event, resolution);
    // ⭐ CR1: A BOSS THAT LOSES HP WAS HIT. The move that hurt it connected,
    // with the amount applied; a boss takes the blow without a launch or a
    // freeze, so its reaction is none (zero hitlag, an explicit result). An
    // invulnerable phase, a guard and a wallet keep their own decisions.
    if matches!(resolution, ambition_damage::BodyHitResolution::Damaged { .. }) {
        writers.receptions.connect(boss_entity, event, resolution, 0.0, None);
    }
    let killed = matches!(resolution, ambition_damage::BodyHitResolution::Damaged { died: true, .. });
    let wallet_spent = match resolution {
        ambition_damage::BodyHitResolution::WalletShielded { spent } => Some(spent),
        _ => None,
    };
    if matches!(resolution, ambition_damage::BodyHitResolution::Ignored | ambition_damage::BodyHitResolution::Blocked) {
        // Invulnerable phase swallowed the damage. Skip the
        // hit VFX / GameplayEffect signal so the player sees
        // the boss as a hard wall during the beat instead of
        // a fake impact.
        //
        // ⛔ AND ITS BARK, AND ITS FLASH. A boss that was not hurt does not
        // say it was: the sleeping Inugami said "no body" at each blow aimed
        // at Wolfenstein, whose body it lies in (Jon, 2026-10-21).
        return false;
    }
    combat.hit_flash = 0.18;
    // Speech bubble bark when the player lands a hit.
    if should_bark {
        if let Some(line) = boss.config.bark(
            characters,
            ambition_characters::actor::character_catalog::BarkSituation::OnHit,
            strikes.max(0) as u32,
        ) {
            writers.vfx.write_in(room, VfxMessage::SpeechBubble {
                pos: boss.bark_anchor(),
                text: line.to_string(),
            },
            );
        }
    }
    if let Some(spent) = wallet_spent {
        writers
            .wallet_shield_spent
            .write(ambition_damage::WalletShieldSpent {
                victim: boss_entity,
                amount: spent,
                pos: boss.kin.pos,
            });
    }
    // CM8: THE one victim-side reaction (strike sound over the boss's own hurt
    // spray); the killed branch layers its death drama on top.
    // A13: attacker's cue vs victim's fallback, resolved before the borrows.
    let attacker_source = writers.source_of(event.attacker);
    let victim_source = writers.source_of(Some(boss_entity));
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
    if killed {
        banner.show_in(room, format!("defeated boss {}", boss.config.name), 2.6);
        writers.vfx.for_room(room).write(VfxMessage::Burst {
            pos: boss.kin.pos,
            count: 16,
            speed: 230.0,
            color: [0.84, 0.95, 1.0, 0.82],
            kind: ParticleKind::Spark,
        });
        writers.debris.write(DebrisBurstMessage {
            room,
            pos: boss.kin.pos,
            cue: PhysicsDebrisCue::BossRagdoll,
            tick: writers.vfx.tick(),
        });
        // The boss dies in its own voice (G1), like every other body.
        writers.sfx.in_space(ambition_vfx::sfx_space(room)).write_for_body(
            victim_source.as_ref(),
            SfxMessage::Death { pos: boss.kin.pos },
        );
        // Whose death this loot fell out of — the provenance every drop below
        // states, and without which no render family claims the pickup.
        let parent = super::drop_parent(writers, boss_entity, "boss", &boss.config.behavior.id);
        // A jackpot of coins + a heal for the hardest fight, on top of the ability.
        if let Some(parent) = &parent {
            drop_currency_coin(
                &mut writers.commands,
                session_scope,
                parent,
                &boss.config.behavior.id,
                boss.kin.pos,
                BOSS_BOUNTY,
            );
            drop_health_pickup(
                &mut writers.commands,
                session_scope,
                parent,
                &boss.config.behavior.id,
                boss.kin.pos + ae::Vec2::new(24.0, 0.0),
                3,
            );
        }
        // A PRACTICE copy (the Hall of Bosses' own arenas) drops the bounty
        // above and nothing the story gives: the boss that teaches the ability
        // and hands over the gauntlet is the main game's placement.
        let story = !boss.config.practice;
        // North star: "every boss a failed objective function, every upgrade a
        // theorem" — a defeated boss drops the ability it embodies, so combat
        // (not just the merchant) teaches the player new verbs.
        if let (true, Some(ability_id), Some(parent)) =
            (story, boss.config.behavior.reward_ability.as_deref(), &parent,
        )
        {
            if let Some(name) = items.item_by_dialog_id(ability_id).and_then(|item| items.display_name(item)) {
                drop_ability_pickup(
                    &mut writers.commands,
                    session_scope,
                    parent,
                    &boss.config.behavior.id,
                    boss.kin.pos,
                    ability_id,
                    name,
                );
            }
        }
        // …and its signature wielded attack drops as a ground-item gauntlet the
        // player picks up + uses (the player literally wields the boss's move).
        if let (true, Some(gauntlet_id), Some(parent)) =
            (story, boss.config.behavior.signature_gauntlet.as_deref(), &parent,
        )
        {
            if let Some(spec) = ambition_characters::brain::held_item_by_id(gauntlet_id) {
                ambition_platformer2d_items::loot::drop_held_weapon(
                    &mut writers.commands,
                    session_scope,
                    parent,
                    // Offset from the ability pickup so the two drops don't stack.
                    boss.kin.pos + ae::Vec2::new(36.0, 0.0),
                    spec,
                    ae::Vec2::splat(18.0),
                    "Boss signature gauntlet",
                );
            }
        }
    }
    true
}

#[cfg(test)]
mod entity_damage_tests {
    //! The entity-local boss damage contract for `apply_entity_boss_damage`:
    //! vulnerable phases take damage, lethal damage forces `Death`, invulnerable
    //! phases swallow the hit.
    use super::*;
    use ambition_boss_encounter::BossEncounterPhase;
    use ambition_boss_encounter::test_support::test_boss_status;

    fn boss(
        hp: i32,
        phase: BossEncounterPhase,
    ) -> (BossEncounter, ambition_characters::actor::BodyHealth) {
        test_boss_status(hp, phase)
    }

    #[test]
    fn damage_decreases_hp_in_a_vulnerable_phase() {
        let (mut s, mut health) = boss(10, BossEncounterPhase::Phase1);
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let resolution =
            apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 3);
        assert_eq!(resolution, ambition_damage::BodyHitResolution::Damaged { damage: 3, died: false });
        assert_eq!(health.current(), 7);
    }

    #[test]
    fn lethal_damage_kills_and_sets_death_phase() {
        let (mut s, mut health) = boss(4, BossEncounterPhase::Phase1);
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let resolution =
            apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 10);
        assert_eq!(resolution, ambition_damage::BodyHitResolution::Damaged { damage: 10, died: true });
        assert_eq!(health.current(), 0);
        assert!(!health.alive());
        assert_eq!(
            s.encounter.as_ref().unwrap().phase,
            BossEncounterPhase::Death
        );
    }

    #[test]
    fn invulnerable_phase_swallows_damage() {
        // Transition is invulnerable in the phase vocabulary, which the
        // encounter states as the body's `ENCOUNTER` reason.
        let (mut s, mut health) = boss(10, BossEncounterPhase::Transition);
        health.health.invulnerable.set(ambition_characters::actor::Invulnerability::ENCOUNTER, true);
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let resolution =
            apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 5);
        assert_eq!(resolution, ambition_damage::BodyHitResolution::Ignored);
        assert_eq!(health.current(), 10);
    }

    #[test]
    fn already_dead_boss_does_not_refire_killed() {
        let (mut s, mut health) = boss(4, BossEncounterPhase::Phase1);
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let _ = apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 10);
        // The first hit kills and forces the Death phase.
        let resolution =
            apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 5);
        // Death is invulnerable → the follow-up hit is swallowed, killed stays false.
        assert_eq!(resolution, ambition_damage::BodyHitResolution::Ignored);
        assert_eq!(health.current(), 0);
    }

    #[test]
    fn boss_has_no_post_hit_i_frame_so_back_to_back_hits_both_land() {
        // §A1 slice 2 FEEL invariant: unlike an actor (0.2s i-frame) or the
        // player (0.75s), a boss's `BodyHitFeel.damage_invuln_time` is 0.0, so
        // `vulnerable()` never gates — two hits in the same window both deal
        // damage (player DPS against bosses is unchanged by the resolver).
        let (mut s, mut health) = boss(10, BossEncounterPhase::Phase1);
        let mut combat = ambition_characters::actor::BodyCombat::default();
        let a1 = apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 3);
        let a2 = apply_entity_boss_damage(&mut s, &mut health, &mut combat, None, Default::default(), 3);
        assert_eq!(a1.damage_applied(), 3);
        assert_eq!(a2.damage_applied(), 3);
        assert_eq!(health.current(), 4, "both hits dealt full damage");
        assert!(
            combat.vulnerable(),
            "the boss never enters an i-frame window (damage_invuln_time 0.0)"
        );
    }
}
