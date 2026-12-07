//! The boss body: a character's body, built by the common seed, with the boss
//! role stated over it. The boss domain assembles it; construction and the
//! programmatic spawn road call it with what the row resolved.

use crate::ecs::boss_component_snapshot;
use crate::{BossClusterScratch, BossConfig, BossOverrides, ResolvedBoss};
use ambition_combat::components::{
    ActorAggression, BossPhase, CenteredAabb, DamageableVolumes, DeathBeat, FeatureId, FeatureName, PogoPolicy,
};
use ambition_platformer2d_actor_spawn::character_body::{CharacterBodyBuild, WornCharacterBody};
use ambition_platformer2d_actor_spawn::RecordedFate;
use ambition_platformer2d_core::body_clusters::BodyKinematics;
use ambition_platformer2d_shared_tangle::construction::RootScope;
use ambition_platformer2d_shared_tangle::lifecycle::{FeatureSimEntity, RoomVisual};
use bevy::prelude::Name;

/// The flight ceiling a boss body steers under. A boss's `BossPattern` brain
/// commands its full 2D velocity each tick (a free-mover), so the shared flight
/// limb's terminal clamp (`velocity_target / flight_speed`) must sit well above
/// any authored boss pattern speed or a telegraphed lunge would be throttled.
/// Deliberately generous — bosses author velocities in the low hundreds of px/s.
const BOSS_FLIGHT_SPEED: f32 = 1200.0;

/// The boss ROLE over a body its character's seed built: what a boss is that
/// the character is not. Stated before the body is spawned, so no provisional
/// body is built and repaired (the plan's override order).
///
/// The boss floats (`role_blueprint` gave it free flight at
/// [`BOSS_FLIGHT_SPEED`]); its body and health are its encounter's occurrence
/// (`scale`, `max_hp`, a placement's authored size), placed at its box's
/// centre; and its offence is its authored moveset, never the actor contact
/// path, so it is not `is_hostile`.
fn compose_boss_role(
    seed: &mut ambition_body_seed::ActorClusterSeed,
    config: &BossConfig,
    kin: &BodyKinematics,
    health: &ambition_characters::actor::BodyHealth,
) {
    // The occurrence's body: the scratch sized it through the same resolver at
    // the encounter's scale, and a boss stands where its box's centre is.
    seed.kin = kin.clone();
    seed.health = health.clone();
    seed.spawn = ambition_platformer2d_shared_tangle::body::SpawnBaseline {
        pos: kin.pos,
        size: kin.size(),
    };
    // ⛔ PERMANENT FLIGHT, AND `fly_toggle` MUST STAY FALSE. Nothing ever
    // toggles a boss: it spawns flying and must stay flying, because its
    // `BossPattern` brain steers ONLY by commanding an exact velocity and only
    // the flight limb reads that. A toggle here costs the boss its legs.
    let form = crate::BOSS_BODY_FORM;
    seed.body = ambition_body_seed::ActorBody::from_abilities(form.abilities, form.free_flight, kin.size());
    let tuning = &mut seed.config.tuning;
    // The BossPattern brain commands an exact per-tick velocity, so the flight
    // limb takes it verbatim (AS4c).
    tuning.flight_direct_velocity = true;
    // STRIKE offence is the boss's authored moveset
    // (`crate::attack_moveset::boss_attack_moveset`), so
    // `is_hostile`, which drives contact damage rather than authored strikes,
    // stays off; a profile's `body_damage` is its contact.
    tuning.is_hostile = false;
    let body_damage = config.behavior.body_damage;
    tuning.body_contact_damage = body_damage > 0;
    tuning.damage_amount = body_damage;
    tuning.contact_strength = 2.6;
    tuning.respawn = ambition_combat::actor_tuning::ActorTuning::default().respawn;
    // Its real brain is its `BossPattern` `Brain`; this integrator-facing one
    // only feeds patrol-stall intent, which a free-flying boss never uses.
    seed.config.brain = ambition_entity_catalog::placements::CharacterBrain::Passive;
    // There is only ever one of it, and no fighter brain to give a stream to.
    seed.config.preserves_mirror_symmetry = false;
    seed.motion = ambition_body_seed::ActorMotionPath::default();
    // A boss takes a blow standing: no launch, no freeze, no repeat window.
    seed.blows = ambition_combat::components::BlowResponse::Stands;
}

/// Populate a boss onto a root its caller allocated, outside construction (a
/// programmatic spawn): the same body [`build_boss_body`] builds for a plan row.
#[allow(clippy::too_many_arguments)]
pub fn spawn_boss_with_overrides_into(sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    resolved: &ResolvedBoss,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_entity_catalog::placements::BossBrain,
    >,
    overrides: &BossOverrides,
    fate: RecordedFate,
    practice: bool,
    wakes_after: Option<String>,
) {
    // A boss is an instance of its character. The pack refused a profile that
    // names no character, so a miss here is a composition that did not
    // prepare it (a plan row is refused before this, by its preflight).
    let character = prepared.get(&resolved.behavior.character).unwrap_or_else(|| {
        panic!(
            "boss `{}` is an instance of `{}`, which this composition has not prepared",
            authored.id, resolved.behavior.character,
        )
    });
    build_boss_body(
        CharacterBodyBuild::new(
            sprite_content,
            authored_sheets,
            prepared,
            character,
            fate,
            &authored.id,
            authored.aabb,
            scope.reborrow(),
        ),
        resolved,
        authored,
        overrides,
        practice,
        wakes_after,
    );
}

/// The boss role over its character's body: what a boss is that the
/// character is not, written around the body construction builds from the
/// character ([`CharacterBodyBuild`]).
pub fn build_boss_body<'w, 's, 'a>(
    mut body: CharacterBodyBuild<'w, 's, 'a, '_>,
    // What it is built from, resolved from the boss catalog when its row was
    // planned (`BossCatalog::resolve`): building reads no catalog.
    resolved: &ResolvedBoss,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_entity_catalog::placements::BossBrain,
    >,
    overrides: &BossOverrides,
    // It stands in a practice room (`RoomMetadata::practice`).
    practice: bool,
    // The placement it sleeps until is cleared (`RoomSpec::boss_successions`).
    wakes_after: Option<String>,
) -> WornCharacterBody<'w, 's, 'a> {
    let sprite_content = body.sprite_content;
    let authored_sheets = body.sheets;
    let character = body.definition;
    let fate = body.fate;
    // Not yet sized: its character sizes it below, once.
    let mut boss = BossClusterScratch::before_sizing(
        resolved,
        authored.id.clone(),
        authored.name.clone(),
        authored.aabb,
        authored.payload.clone(),
    );
    boss.config.practice = practice;
    boss.config.wakes_after = wakes_after;
    // A boss is an instance of its character: its body is the character's, at
    // its encounter's scale.
    boss.size_from_character(sprite_content, authored_sheets, character, resolved);
    // A placement's authored size outranks the character's body. `kin.size` is
    // the collision body; the render basis stays in `status.render_size`.
    if let Some(size) = overrides.combat_size {
        boss.kin.canonical_size = size;
    }
    if let Some(max_hp) = overrides.max_hp {
        boss.health = ambition_characters::actor::BodyHealth::new(
            ambition_characters::actor::Health::new(max_hp.max(1)),
        );
    }
    // What its death leaves is its character's.
    let corpse = character.death_traits.as_ref().and_then(|traits| traits.corpse);
    bevy::log::info!(
        target: "ambition_platformer2d::boss_spawn",
        "spawn_boss id={} name={:?} brain={:?} → behavior.id={} combat_size={:?}",
        boss.config.id,
        boss.config.name,
        authored.payload,
        boss.config.behavior.id,
        boss.as_ref().combat_size(),
    );
    // A cleared placement is built as the corpse it was left as. The encounter
    // driver re-seeds HP from the profile on its first tick and zeroes it again
    // for a cleared placement, so what this decides is the presentation start:
    // `BossPhase::Defeated`, which is what stops `update_ecs_bosses` reading
    // "was Active, is now dead" and replaying the death on screen.
    if fate == RecordedFate::Dead {
        boss.health.health.current = 0;
    }
    let initial_phase = BossPhase::from_alive(boss.health.alive());
    let feature_aabb = CenteredAabb::from_center_size(boss.kin.pos, boss.as_ref().render_size());
    // BossPattern brain owns boss intent. The cfg snapshots the
    // authored behavior profile's pattern + movement at spawn
    // time, plus the per-boss spawn anchor and combat collision
    // size the movement / dodge math reads. The brain's
    // `tick_boss_pattern` (ticked by the common brain tick)
    // is the single intent producer; `BossRuntime::integrate_body`
    // only consumes the resulting `desired_vel`.
    // Canonical encounter id from the boss runtime's behavior
    // (which `BossRuntime::new` resolved via the brain's
    // `PhaseScript:` payload). Using the runtime-resolved id
    // instead of `encounter_id_from_name(boss.name)` ensures an
    // LDtk BossSpawn with a flavor display name still wires the
    // apple-rain self-dodge (and any future per-encounter
    // overrides) to the right boss.
    let encounter_id = boss.config.behavior.id.clone();
    // The sheet it wears, by the rule its body was sized from.
    let boss_anim_frame = ambition_sprite_sheet::boss::BossAnimFrame::new(resolved.sheet.clone());
    let boss_death_beat =
        DeathBeat::with_row(boss_anim_frame.spec.row_seconds(ambition_sprite_sheet::boss::BossAnim::Death));
    let combat_tuning =
        ambition_combat::feel::FeelTuning::default().feature_combat_tuning();
    let cycle_attack_active = boss
        .config
        .behavior
        .attack_active
        .max(combat_tuning.boss_attack_active)
        .max(0.01);
    // A self-dodging boss side-steps during its strike window (GNU-ton weaves
    // out of its own apple rain); the amplitude/frequency are authored boss
    // DATA (`self_dodge` in `boss_profiles.ron`), so the engine names no boss.
    let (self_dodge_amp, self_dodge_freq) = boss.config.behavior.self_dodge.unwrap_or((0.0, 0.0));
    let brain_cfg = ambition_characters::brain::BossPatternCfg {
        aggressiveness: 1.0,
        encounter_id: encounter_id.clone(),
        pattern: boss.config.behavior.attack_pattern.clone(),
        movement: boss.config.behavior.movement.clone(),
        movement_phase2: boss.config.behavior.movement_phase2.clone(),
        movement_enrage: boss.config.behavior.movement_enrage.clone(),
        spawn: boss.config.spawn,
        combat_size: boss.as_ref().combat_size(),
        cycle_attack_windup: boss.config.behavior.attack_windup.max(0.01),
        cycle_attack_active,
        cycle_attack_cooldown: boss.config.behavior.attack_cooldown.max(0.05),
        cycle_attacks: boss.config.behavior.attacks.clone(),
        self_dodge_amp,
        self_dodge_freq,
        macro_tuning: boss.config.behavior.macro_tuning,
    };
    let boss_capability = ambition_characters::brain::BossCapability::from_cfg(&brain_cfg);
    // Every authored beat: one move each, so each step plays at its own lengths and
    // each move spans the whole telegraph→strike as one timeline (E53).
    let boss_beats = brain_cfg.beats();
    // Captured before the scratch is consumed (`into_components` below), for the
    // boss attack moveset: each strike profile → a geometry / special move.
    let boss_attack_behavior = boss.config.behavior.clone();
    let boss_attack_combat_size = boss.as_ref().combat_size();
    let brain = ambition_characters::brain::Brain::StateMachine(
        ambition_characters::brain::StateMachineCfg::BossPattern {
            cfg: brain_cfg,
            state: ambition_characters::brain::BossPatternState::default(),
        },
    );
    // Bosses keep the ordinary ranged baseline, but their profile-driven
    // strikes and content techniques live in the per-profile ActorMoveset built
    // below. The boss brain publishes BossAttackIntent directly, so the generic
    // one-slot ActionSet special route stays empty and cannot double-trigger it.
    let boss_action_set = ambition_characters::brain::ActionSet {
        ranged: Some(ambition_characters::brain::RangedActionSpec::bolt(380.0, 1)),
        special: None,
        move_style: ambition_characters::brain::MoveStyleSpec::Walk,
        ..Default::default()
    };
    // §A1: the boss's `BodyHealth` HP authority spawns from the scratch
    // (`into_components` below); the snapshot builds only the read-models.
    let boss_baseline = boss_action_set.clone();
    let boss_combat = ambition_characters::actor::BodyCombat::default();
    let (boss_identity, boss_disposition) = boss_component_snapshot(boss.as_ref());
    // Kin/HP are NOT in this bundle — the boss owns those directly (§A1).  the pool is NOT
    // passed in (AC6.2). It was — as `boss.health.max()`, to fill an
    // `ActorTuning::max_health` that the boss's own `BodyHealth` already held. The boss owns
    // its health directly (§A1); handing it a copy of its own number was the duplicate this
    // slice removes.
    // THE BODY IS ITS CHARACTER'S, BUILT BY THE COMMON SEED, with the boss
    // role stated over it before it is spawned (`role_blueprint`,
    // `compose_boss_role`). It was built by the boss road's own cluster, which
    // never read the character.
    let role_locomotion = ambition_characters::actor::CharacterLocomotion {
        run_speed: BOSS_FLIGHT_SPEED,
        baseline_free_flight: Some(crate::BOSS_BODY_FORM.free_flight),
        ..character.locomotion.clone().unwrap_or_default()
    };
    let built_body = boss.kin.clone();
    let boss_render_envelope = ambition_combat::BodyEnvelope(boss.as_ref().render_size());
    let (role_config, role_kin, role_health) = (boss.config.clone(), boss.kin.clone(), boss.health.clone());
    let (_, boss_config, boss_status, _) = boss.into_components();
    body.scope().insert_session_scoped((
            Name::new(format!("Feature boss: {}", authored.name)),
            FeatureSimEntity,
            RoomVisual,
            FeatureId::new(authored.id.clone()),
            FeatureName::new(authored.name.clone()),
            feature_aabb,
            boss_anim_frame,
            boss_death_beat,
            initial_phase,
            ambition_characters::actor::ActorFaction::Boss,
            ambition_combat::components::ActorTarget::default(),
            (
                DamageableVolumes::default(),
                PogoPolicy::FromDamageable,
                (boss_config, boss_status),
            ),
    ));
    // The body and its health, from the seed. Spawned before the boss's own
    // read models below, so its identity and death beat are the encounter's.
    let mut body = body.seed(character.role_blueprint(role_locomotion), |seed| {
        compose_boss_role(seed, &role_config, &role_kin, &role_health);
        debug_assert_eq!(
            seed.caps.corpse, corpse,
            "the seed reads the corpse from the same death traits"
        );
    });
    let mut scope = body.scope();
    // The role's free flight above is the boss's, not its character's: a
    // change of form keeps it (FORM-REBIND).
    scope.insert(ambition_body_seed::FlightStatedByRole);
    scope.insert(ambition_platformer2d_core::movement::MotionModel::default());
    scope.insert((
        // Shared actor combat read models. Boss-specific encounter
        // phase / music / rewards stay on BossFeature + boss
        // encounter systems, but generic combat/targeting code can
        // now reason about bosses through the same pieces as other
        // actors.
        boss_identity,
        boss_disposition,
        boss_combat,
        ActorAggression::hostile(),
    ));
    // Data-driven attack MOVESET: EVERY boss strike — geometry AND content-technique
    // special — runs through the SHARED moveset runtime (one move per authored beat), so the
    // boss's melee/special path is the actor's, retiring both `sync_boss_strike_hitboxes`
    // and `dispatch_boss_special` (§A1). Built from the authored beats.
    let mut boss_attack_moves = crate::attack_moveset::boss_attack_moveset(
        &boss_beats,
        &boss_attack_behavior,
        boss_attack_combat_size,
    );
    // The verbs whoever drives the boss presses, so its presses, its scheme and
    // its control gate are anyone's (`bind_possessed_verbs`); a press enters
    // the move at its strike.
    if let Some(moves) = boss_attack_moves.as_mut() {
        crate::attack_moveset::bind_possessed_verbs(
            moves,
            &boss_attack_behavior,
            &boss_capability,
        );
    }
    scope.insert(ambition_combat::components::PressesEnterAtStrike);
    scope.insert((
        // The brain bundle stays grouped because each piece is required
        // for the boss tick chain.
        brain,
        boss_action_set,
        ambition_characters::control::ActorControl::default(),
        ambition_characters::brain::BossAttackState::default(),
        // §A1 intent/projection split: the driver-written fire INTENT the moveset
        // trigger reads (BossAttackState is now the projected read-model).
        ambition_characters::brain::BossAttackIntent::default(),
        boss_capability,
    ));
    // A boss's pre-equipment baseline is the pair it resolved: the capability
    // repertoire above and the moveset derived from it. Nothing rewrites it from
    // the live set: a baseline that followed its own overlay could never revoke
    // a granted verb.
    scope.insert(ambition_characters::brain::action_set::IdentityKit::of(
        boss_baseline,
        boss_attack_moves
            .as_ref()
            .map(|moveset| moveset.0.clone())
            .unwrap_or_default(),
    ));
    scope.insert(boss_attack_moves.unwrap_or_default());
    // It wears its character, by the grant every character body takes. Its
    // kit is its encounter's (the moveset above), so the grant writes none.
    let mut body = body.wear(ambition_platformer2d_actor_spawn::KitOwnership::CallerResolved);
    let mut scope = body.scope();
    // The shared body phase publishes this coarse envelope as `CenteredAabb`.
    // The collision box stays in `BodyKinematics`.
    scope.insert(boss_render_envelope);
    // Per-spawn tweaks Z: read at seed time by `update_boss_encounters`
    // (hp / size / phase triggers) + `sync_boss_encounter_entities`
    // (encounter opt-out). Default for room-authored bosses  no-op.
    scope.insert(overrides.clone());
    // ADR 0020: a boss authored as a would-be RIDER (non-empty
    // `pilotable_mount_classes`) becomes a `CanPilot` — the SAME mount-role tag
    // the enemy path attaches in `attach_mount_role_from`, so `spawn_boss` and
    // `spawn_solo_enemy` stay symmetric (a boss can board a `giant_gnu` mount).
    // `boss_attack_behavior` is a pre-`into_components` clone, still live here.
    // The `RidingOn`/`MountSlot` link is installed later by
    // the planned `ambition.mount` relation from the room's authored `mounted_on` refs.
    if !boss_attack_behavior.pilotable_mount_classes.is_empty() {
        scope.insert(ambition_mount::CanPilot {
            classes: boss_attack_behavior
                .pilotable_mount_classes
                .iter()
                .map(|c| ambition_mount::MountClass(c.clone()))
                .collect(),
        });
    }
    // The fight scripted this brain. A kernel policy that derives a brain
    // from a kit (a dismount) leaves it alone.
    scope.insert((ambition_characters::brain::AssignedBrain, ambition_combat::components::HitsHeavy));
    // Its encounter owns what its death means (the phase, the save, the
    // reward chest), so the world's own death economy and respawn are not
    // its. What falls where it is defeated is its own: its bounty and a heal,
    // and in the story, not in a practice copy, the ability it embodies and
    // its signature weapon.
    let story = !practice;
    scope.insert((
        ambition_combat::components::RulesetOwnsDeath,
        ambition_combat::components::DefeatDrops {
            source: boss_attack_behavior.id.clone(),
            coins: crate::BOSS_BOUNTY,
            heal: crate::BOSS_DEFEAT_HEAL,
            ability: boss_attack_behavior.reward_ability.clone().filter(|_| story),
            weapon: boss_attack_behavior.signature_gauntlet.clone().filter(|_| story),
        },
    ));
    // The moves that drive the limbs of a host it rides, in limb vocabulary:
    // the limb router reads this from the rider and names no kind of rider.
    if !boss_attack_behavior.limb_routing.is_empty() {
        scope.insert(ambition_characters::actor::limb::LimbRouting(
            boss_attack_behavior.limb_routing.clone(),
        ));
    }
    // The state the boss's provider keeps on it (a content conductor's
    // memory) goes on in this batch too, so no tick sees the boss without it.
    if let Some(kit) = &resolved.birth_kit {
        kit.apply(&mut scope.entity_scope(), &built_body);
    }
    // Per-boss special-technique state (apple-rain accumulator, overfit-volley
    // samples, pit/cross/cascade gates, eye-beam lock) is now content-owned
    // (`ambition_content::bosses::specials`), attached to every boss via
    // `register_required_components::<BossConfig, _>()` in the content plugin —
    // the engine spawn names no boss special.
    drop(scope);
    body
}

/// Populate a staged boss (`SpawnActorKind::Boss`) onto a root the caller
/// allocated, from what its row resolved. A staged boss stands in no authored
/// room, so it is never a practice copy and wakes after nobody.
pub fn spawn_staged_boss_into(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    scope: &mut RootScope,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    resolved: &ResolvedBoss,
    req: &ambition_platformer2d_actor_spawn::SpawnActorRequest,
    fate: RecordedFate,
) {
    let ambition_platformer2d_actor_spawn::SpawnActorKind::Boss { brain, overrides } = &req.kind else {
        bevy::log::error!("staged actor `{}` is not a boss; the boss road refused it", req.id);
        return;
    };
    let authored = ambition_platformer2d_world::rooms::Authored::new(
        req.id.clone(),
        req.name.clone(),
        ambition_platformer2d_core::Aabb::new(req.pos, req.half_size),
        brain.clone(),
    );
    spawn_boss_with_overrides_into(
        sprite_content,
        scope,
        resolved,
        prepared,
        authored_sheets,
        &authored,
        overrides,
        fate,
        false,
        None,
    );
}

/// Materialize one staged boss, resolved from `bosses`, onto a new root.
/// `None` (and no entity): the request is not a boss.
#[allow(clippy::too_many_arguments)]
pub fn spawn_staged_boss(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut bevy::prelude::Commands,
    authored_sheets: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    prepared: &ambition_characters::prepared::PreparedCharacterRegistry,
    bosses: &crate::BossCatalog,
    session_scope: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    req: &ambition_platformer2d_actor_spawn::SpawnActorRequest,
    fate: RecordedFate,
) -> Option<bevy::prelude::Entity> {
    let ambition_platformer2d_actor_spawn::SpawnActorKind::Boss { brain, .. } = &req.kind else {
        return None;
    };
    let resolved = bosses.resolve(&req.name, brain);
    let root = commands.spawn_empty().id();
    spawn_staged_boss_into(
        sprite_content,
        &mut RootScope::new(commands, session_scope, root),
        authored_sheets,
        prepared,
        &resolved,
        req,
        fate,
    );
    Some(root)
}

/// The boss half of the programmatic spawn road
/// (`ambition_platformer2d_actor_spawn::apply_spawn_actor_requests` builds the
/// enemies): each boss request is resolved from the session's boss catalog
/// and built as the corpse the save left when its placement was cleared.
#[allow(clippy::too_many_arguments)]
pub fn apply_boss_spawn_requests(
    sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: bevy::prelude::Commands,
    mut requests: bevy::prelude::MessageReader<ambition_platformer2d_actor_spawn::SpawnActorRequest>,
    authored_sheets: bevy::prelude::Res<ambition_sprite_sheet::character::sheets::AuthoredSheets>,
    prepared: ambition_characters::prepared::SessionCast,
    bosses: crate::SessionBosses,
    cleared: ambition_persistence::save::ClearedBossPlacements,
    active_session: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
) {
    let empty_cast = ambition_characters::prepared::PreparedCharacterRegistry::default();
    let (Some(session_scope), Some(bosses)) = (
        ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::for_optional_active_session(active_session.as_deref()),
        bosses.get(),
    ) else {
        requests.clear();
        return;
    };
    for req in requests.read() {
        let fate = if cleared.is_cleared(&req.id) { RecordedFate::Dead } else { RecordedFate::AsAuthored };
        spawn_staged_boss(
            &sprite_content,
            &mut commands,
            &authored_sheets,
            prepared.get().unwrap_or(&empty_cast),
            bosses,
            session_scope,
            req,
            fate,
        );
    }
}
