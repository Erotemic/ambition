//! Hit event application for ECS-owned bodies.
//!
//! Drains [`HitEvent`] messages and applies them to actors (peaceful +
//! hostile) and bosses, including the side effects (banners, VFX, SFX,
//! debris, gameplay effects, hit-stop) those hits produce. A hit on a world
//! object (a breakable, a pogo on one) is its domain's to apply
//! (`ambition_breakables::hits`), after this drain. Read-only
//! `ecs_hit_event_hits_*` predicates live here too so the attack /
//! projectile systems can pre-check whether a queued hit will actually land
//! before kicking off cues.

use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{
    Commands, Entity, MessageWriter, Query, Res, ResMut, With, Without,
};

use super::BodyCombat;
use ambition_combat::components::{ActorDisposition, FeatureId};
use ambition_combat::events::{GameplayBanner, HitEvent, HitSource, SetFlagsRequested};
use ambition_combat::events::ActorStimulus;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_sfx::SfxWriter;
use ambition_vfx::vfx::DebrisBurstMessage;
#[cfg(test)]
use ambition_vfx::vfx::VfxMessage;
use ambition_vfx::vfx::VfxWriter;

#[derive(SystemParam)]
pub struct FeatureHitWriters<'w, 's> {
    pub geometry:
        Option<Res<'w, ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    pub set_flag: MessageWriter<'w, SetFlagsRequested>,
    /// The tick a flag a death sets is written on (ISL-2d).
    pub tick: Option<Res<'w, ambition_time::SimTick>>,
    pub actor_stimuli: MessageWriter<'w, ActorStimulus>,
    pub sfx: SfxWriter<'w>,
    pub vfx: VfxWriter<'w>,
    pub debris: MessageWriter<'w, DebrisBurstMessage>,
    /// The shake of a death blast. `Option`: a composition with no camera
    /// shakes nothing.
    pub shake: Option<MessageWriter<'w, ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>>,
    /// The shots a body bursts into when it dies (`CombatCapabilities::bursts_into`).
    /// A host without the projectile channel emits no shots.
    pub projectiles: ambition_combat::projectile_spawn::ProjectileWriter<'w, 's>,
    pub wallet_shield_spent: MessageWriter<'w, ambition_damage::WalletShieldSpent>,
    /// S4: KOs of bodies a RULESET owns, for the stocks loop. Written from the
    /// `RulesetOwnsDeath` arm, which is where the engine already stops and hands
    /// the consequence over.
    pub knockouts: MessageWriter<'w, ambition_combat::stocks::BodyKnockedOut>,
    /// Every defeat, with its occurrence provenance, for scripts subscribed to
    /// it. `Option`: a composition without the behavior runtime publishes none.
    pub defeats: Option<MessageWriter<'w, ambition_platformer2d_shared_tangle::lifecycle::DefeatCommitted>>,
    /// The addressed identity of the defeated body and its attacker.
    pub objects: ambition_platformer2d_shared_tangle::lifecycle::LiveObjects<'w, 's>,
    pub receptions: ambition_damage::reception::BodyHitReporter<'w, 's>,
    /// The LAUNCH the reaction produced. `Option`: a beat a headless fixture
    /// need not register (see `BodyHitReporter`'s connect writer).
    #[cfg(feature = "causal")]
    pub reactions: Option<MessageWriter<'w, ambition_damage::BodyReactionApplied>>,
    /// Refactor 3: spawning loot/respawns on a hit is a one-liner
    /// (`writers.commands.spawn(...)`) instead of hand-threading a separate
    /// `&mut Commands` through every helper that already takes `writers`.
    pub commands: Commands<'w, 's>,
    pub damage_boxes: ambition_combat::damage_box::DamageBoxSpawner<'w, 's>,
    /// Captured gameplay-session owner for loot, minions, and death effects.
    pub active_session:
        Option<Res<'w, ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    /// Whose cues each body emits (A13). Read-only, looked up by entity.
    ///
    /// Bundled here rather than added to five helper signatures: every hit-feedback
    /// caller already takes `writers`, and hit feedback is exactly where attribution
    /// matters most — an authored strike sound belongs to the ATTACKER's bank and
    /// the hurt fallback to the VICTIM's, so the emitter needs both.
    pub body_sources: Query<'w, 's, &'static ambition_sfx::BodyPresentationSource>,
    /// Whose death a drop fell out of. Read-only, looked up by entity, and
    /// bundled here for the same reason `body_sources` is: all three drop sites
    /// (actor, boss, breakable) already take `writers`, and a coin, a heart and
    /// an ability pickup each have to state their parent's identity or no render
    /// family will claim them — see the item domain's `loot::dynamic_drop_origin`.
    pub identities: Query<'w, 's, &'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
    /// The live room each body is in, by its stamp: what falls out of a death
    /// lands in the dead body's room (see [`Self::spawn_scope_from`]). Read
    /// apart from `identities`, because a body's room does not depend on
    /// whether it has an identity.
    pub live_rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    /// Which character a struck body IS right now, by entity — the gameplay
    /// identity a bark speaks in, which a runtime re-wear changes.
    pub worn: Query<'w, 's, &'static ambition_characters::actor::CharacterForm>,
    /// Each body's worn rows: an aura form's strength and defense (SM12).
    pub gear: Query<'w, 's, &'static ambition_characters::equipment::WornEquipment>,
    encounter_bodies: Query<'w, 's, (
        Entity,
        &'static ambition_combat::components::EncounterMob,
        &'static ambition_characters::actor::CharacterForm,
    )>,
    /// What a body's owner holds about how it takes a hit: the least health a
    /// hit can leave it and whether it turns blows. Read by entity, for every
    /// victim.
    pub reception: Query<
        'w,
        's,
        (
            Option<&'static ambition_combat::components::HealthFloor>,
            Option<&'static ambition_combat::components::TurnsBlows>,
            Option<&'static super::direction::Fighting>,
            Option<&'static ambition_combat::components::PlaytestShotFloor>,
        ),
    >,
    /// What falls where each body is defeated, as its role states it.
    pub defeat_drops: Query<'w, 's, &'static ambition_combat::components::DefeatDrops>,
    /// The spoils of each defeat, stated for the item domain, which decides
    /// what falls. `Option` like `defeats`: a fixture need not register it.
    pub spoils: Option<MessageWriter<'w, ambition_combat::loot::DefeatSpoils>>,
}

impl FeatureHitWriters<'_, '_> {
    /// The floor a hit meets on `body` and how `body` takes a blow, as its
    /// owner holds them; a body whose owner holds neither has no floor and
    /// lets blows land.
    pub(crate) fn reception_facts(
        &self,
        body: Entity,
    ) -> (ambition_combat::components::HealthFloor, ambition_combat::components::TurnsBlows) {
        self.reception.get(body).map_or_else(
            |_| Default::default(),
            |(floor, turns, fight, _)| {
                let mut floor = floor.copied().unwrap_or_default();
                use super::direction::FightRole;
                if fight.is_some_and(|fight| matches!(fight.role, FightRole::Survivor | FightRole::RetreatingBoss)) {
                    floor.0 = floor.0.max(1);
                }
                (floor, turns.copied().unwrap_or_default())
            },
        )
    }

    /// The presentation source for one body, if it has one.
    ///
    /// Returns an OWNED id rather than a reference: callers need it alongside `&mut writers.sfx`,
    /// and a borrow of `self` cannot coexist with that.
    pub fn source_of(
        &self,
        entity: Option<bevy::prelude::Entity>,
    ) -> Option<ambition_sfx::PresentationSourceId> {
        self.body_sources
            .get(entity?)
            .ok()
            .map(|source| source.id().clone())
    }

    /// The simulation identity of one body or prop, if it has one.
    ///
    /// Owned for the same reason [`Self::source_of`] is owned: the drop sites
    /// need it alongside `&mut writers.commands`.
    ///
    /// read, never spelled. `SimId::placement(feature_id)` would reproduce
    /// today's value for every drop parent in the shipped game, and that is
    /// exactly the shortcut `SimId::as_str`'s doc forbids — provenance is a
    /// component the entity carries so that changing the id grammar cannot
    /// silently change what reconstruction believes. A summoned body's identity
    /// is not in the `placement:` namespace at all.
    pub fn identity_of(
        &self,
        entity: bevy::prelude::Entity,
    ) -> Option<ambition_platformer2d_shared_tangle::sim_id::SimId> {
        self.identities.get(entity).ok().cloned()
    }

    /// The spawn scope for work that falls out of `source` (loot, a blast, a
    /// split offspring): the session's, in the live room `source` is in. The
    /// room comes from the source and not from the session, because with two
    /// live instances "the session's room" names neither.
    pub fn spawn_scope_from(
        &self,
        source: bevy::prelude::Entity,
    ) -> ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope {
        self.session_spawn_scope().in_room(self.live_rooms.of(source))
    }
}

impl FeatureHitWriters<'_, '_> {
    pub fn session_spawn_scope(
        &self,
    ) -> ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope {
        self.active_session.as_deref().map_or(
            ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::UNSCOPED,
            ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope::spawn_scope,
        )
    }
}

/// Resolve the identity a drop will descend from, or refuse the drop loudly.
///
/// a drop that cannot name its parent must not spawn — the same rule `apply_summon_effects`
/// applies to a summon, and here it is not even a trade. `rebuild_dynamic_feature_views` selects
/// loot by provenance, so an unprovenanced coin is a coin NO render family claims: the player walks
/// over `draw_unclaimed_feature_views`' magenta diagnostic box, and the room-transition cover —
/// which holds the screen until no stand-in remains — sits out its whole 8-second deadline over it.
///
/// Empirically this never fires in the shipped game: every drop parent is
/// built by the construction executor, which stamps `SimId` before the recipe
/// runs (probed across `proving_grounds`' whole cast).
/// WHEN a hit landed, and WHICH RUN OF THE WORLD it landed in — the two facts a
/// rollback-safe bark draw needs.
///
/// ⛔ A `SystemParam` RATHER THAN TWO `Res`, and not for tidiness:
/// `apply_feature_hit_events` sits at Bevy's parameter ceiling, and adding two
/// bare resources put it over — the error names `chain` and a tuple's trait
/// bounds, several files away from the cause.
///
/// Both halves are optional because a bare fixture has neither. A world with no
/// clock cannot draw, and answers `true`: every hit speaks, which is what every
/// body did before the rate existed.
#[derive(SystemParam)]
pub struct BarkDraw<'w, 's> {
    tick: Option<Res<'w, ambition_time::SimTick>>,
    context: Option<Res<'w, ambition_platformer2d_core::sim_random::MatchRandomContext>>,
    feel_tuning: Option<Res<'w, ambition_combat::feel::FeelTuning>>,
    combat_rules: ambition_combat::rules::CombatTuningOf<'w, 's>,
}

impl BarkDraw<'_, '_> {
    /// What the struck body's mortality and death trees draw against.
    pub fn fates(
        &self,
        last_survivor: bool,
        by_player: bool,
        victim: Option<ambition_platformer2d_shared_tangle::sim_id::SimId>,
    ) -> HitFates {
        HitFates {
            last_survivor,
            by_player,
            tick: self.tick.as_deref().copied(),
            context: self.context.as_deref().copied(),
            victim,
        }
    }

    /// The world's feel tuning, or the default for a composition without it.
    pub fn feel(&self) -> ambition_combat::feel::FeelTuning {
        self.feel_tuning.as_deref().copied().unwrap_or_default()
    }

    /// The resolved rules of live room `room`, or the baseline.
    pub fn rules_in(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> ambition_combat::rules::ResolvedCombatTuning {
        self.combat_rules.in_room(room).unwrap_or_default()
    }

    /// May the hit on `victim` speak, under `rules`?
    /// ⛔ THE VICTIM ARRIVES AS ITS SIMULATION NAME, not as an entity. Resolving
    /// it here would mean another query on this already-broad gateway; the
    /// caller that resolves hits holds `identities` for its own reasons.
    pub fn allows(
        &self,
        rules: &ambition_combat::rules::ResolvedCombatTuning,
        victim: Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    ) -> bool {
        bark_is_allowed(
            Some(rules),
            self.tick.as_deref(),
            // The running match's context, which the match publishes just
            // before this pass; none in a composition with no match.
            self.context.as_deref().copied().unwrap_or_default().0,
            // ⛔⛔ THE VICTIM'S SIMULATION NAME, NOT ITS ENTITY BITS. See
            // `bark_is_allowed`. `None` for a body with no canonical identity —
            // a bare fixture — which the salt below answers explicitly.
            victim,
        )
    }
}

/// What a struck body's mortality and death trees need beyond the hit: its
/// place in its encounter, and the tick, run and name a draw is salted by.
#[derive(Clone, Debug, Default)]
pub struct HitFates {
    pub last_survivor: bool,
    /// A player's body struck the blow (`mortality::tags::BY_PLAYER`).
    pub by_player: bool,
    tick: Option<ambition_time::SimTick>,
    context: Option<ambition_platformer2d_core::sim_random::MatchRandomContext>,
    victim: Option<ambition_platformer2d_shared_tangle::sim_id::SimId>,
}

impl HitFates {
    /// The weighted draw for this body's trees (`death_beat::death_draw`).
    pub fn draw(&self) -> impl FnMut(&[u32], u64) -> Option<usize> + '_ {
        ambition_combat::death_beat::death_draw(self.tick.as_ref(), self.context.as_ref(), self.victim.as_ref())
    }
}

/// May this hit make the victim SAY something?
///
/// ⭐⭐ A RATE, NOT A COOLDOWN. Jon, 2026-08-24: *"not have barks happen every
/// time a character is hit. Make it a more rare event. Not never, but I'd like
/// it to happen less often."* A cooldown makes the FIRST hit of every exchange
/// bark and the rest silent, which is a rhythm a player learns; a rate keeps
/// them unpredictable, which is what "rare" sounds like.
///
/// ⛔ `sim_random`, NEVER A STREAM. This is read inside the rollback window, so
/// a resimulated hit has to reach the same answer or the bubble flickers on
/// every rewind — and a stream would need rewinding itself.
///
/// ⛔ AND EVERY AXIS IS LOAD-BEARING: the victim is the SALT so two fighters
/// struck on one tick decide independently rather than chorusing; the match is
/// the CONTEXT so match two does not replay match one's barks; the tick is when.
///
/// A world that declares no rate, or has no clock to draw against, barks on
/// every hit — which is what every body did before this existed.
pub(crate) fn bark_is_allowed(
    rules: Option<&ambition_combat::rules::ResolvedCombatTuning>,
    tick: Option<&ambition_time::SimTick>,
    context: ambition_platformer2d_core::sim_random::RandomContext,
    victim: Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
) -> bool {
    let chance = rules.map_or(1.0, |rules| rules.bark_chance);
    if chance >= 1.0 {
        return true;
    }
    if chance <= 0.0 {
        return false;
    }
    let Some(tick) = tick else {
        return true;
    };
    let draw = ambition_platformer2d_core::sim_random::sim_random(
        ambition_platformer2d_core::sim_random::DOMAIN_BARK,
        context,
        tick.get(),
        // ⛔⛔ THE SIMULATION NAME, NEVER `Entity::to_bits()`. An entity index is
        // ALLOCATOR HISTORY: two peers that spawned the same cast in a different
        // order hold different bits for one fighter, so a draw salted with them
        // agrees locally and disagrees across the wire. Rollback hides it — a
        // rewind reuses the same ids — which is why it survives every test that
        // is not a netplay test.
        //
        // ⭐ A BODY WITH NO CANONICAL NAME DRAWS FROM ZERO, deliberately: a bare
        // fixture is not in a networked match, and inventing an allocator-derived
        // fallback here would put the same non-determinism back under a longer
        // name.
        victim.map_or(0, |id| {
            ambition_platformer2d_core::sim_random::sim_salt_for_name(id.as_str())
        }),
    );
    // The draw is uniform over the whole `u64`, so a fraction of it is the
    // fraction of hits that speak.
    (draw >> 11) as f64 * (1.0 / (1u64 << 53) as f64) < f64::from(chance)
}

fn drop_parent(
    writers: &FeatureHitWriters<'_, '_>,
    entity: Entity,
    what: &str,
    id: &str,
) -> Option<ambition_platformer2d_shared_tangle::sim_id::SimId> {
    let parent = writers.identity_of(entity);
    if parent.is_none() {
        bevy::log::warn!(
            target: "ambition_platformer2d::damage",
            "{what} `{id}` died with no simulation identity, so its drop is skipped: \
             a pickup that cannot state the body it fell out of is drawn by no \
             render family and reaches the player as a magenta stand-in",
        );
    }
    parent
}

#[derive(SystemParam)]
pub struct FeatureHitCatalogs<'w> {
    /// AD8: the prepared cast, so a struck or provoked character speaks in its
    /// OWN voice rather than the engine's. `Option` because a bare engine App
    /// legitimately has no prepared cast — the same shape the ambient ticker
    /// already uses.
    pub prepared: ambition_characters::prepared::SessionCast<'w>,
    /// The running session's generation. A split offspring sizes its body from
    /// its sheet like anything else (U1 stage B), and that sheet is the
    /// generation's, as for every construction road (`GenerationMechanics`).
    /// `None`: no session runs, see `SessionMechanics`.
    pub generation: Option<Res<'w, ambition_platformer2d_construction::mechanics::SessionMechanics>>,
}

/// Apply typed slash / projectile / pogo hit messages to ECS feature targets.
pub fn apply_feature_hit_events(
    mut hit_events: ReplayMessageReader<HitEvent>,
    // Every victim's PUBLISHED silhouette, looked up by entity.
    //
    // A separate read-only query rather than another member of the actor tuple:
    // that tuple is already nesting `Option<(..)>` groups to stay inside Bevy's
    // arity ceiling, and this is read, never written, so it may overlap freely.
    //
    // Why it exists: this is the path the PLAYER's own attacks take to reach an
    // enemy, and it tested the enemy's coarse `CenteredAabb`. So the authored
    // hurtbox work reached neither direction of combat — an enemy could not be hit
    // on its authored silhouette by the player, and the player could not be hit on
    // its own. `strike_reaches_victim` is the single shared rule, so the two paths
    // cannot drift again.
    // BUNDLED, and the bundle is the point: this system is AT Bevy's system-param
    // ceiling, so a second by-entity victim read rides with the first rather
    // than becoming a seventeenth parameter that does not compile.
    //
    // `victim_motion` answers whether the body it reached is inside an evade —
    // one term of the shared eligibility gate, which the actor cluster query
    // has no column left to carry.
    // `victim_held` answers whether another authority owns where it is.
    (victim_motion, victim_held): (
        Query<&ambition_platformer2d_core::BodyMotionFacts>,
        Query<(), bevy::prelude::With<ambition_platformer2d_core::PoseOwnedExternally>>,
    ),
    mut banner: ResMut<GameplayBanner>,
    // Knockback feel for struck actors (§A2 step 6). `Option` so minimal
    // headless test worlds that don't stand up the tuning resource still run
    // (they get the default feel).

    // AE6: the resolved match rules. `di_max_angle` is a rule of the match
    // being played, not world tuning, so it is folded into the local `feel`
    // below rather than written into the world's resource by a route.

    // ⭐ WHEN, AND WHICH RUN OF THE WORLD — bundled, because this system is at
    // Bevy's parameter ceiling and two more bare `Res` put it over. See
    // [`BarkDraw`].
    bark_draw: BarkDraw<'_, '_>,
    // The session's prepared cast (a struck NPC's own voice), its generation
    // and the item catalog.
    catalogs: FeatureHitCatalogs,
    mut actors: Query<
        (
            Entity,
            &FeatureId,
            &ActorDisposition,
            &mut BodyCombat,
            // The actor's held locomotion, for directional influence (CM2). The
            // brain writes it every tick; DI reads the SAME field, so a level-9
            // CPU or RL policy DIs its own knockback like a human. `Option` for
            // bare test bodies; inert unless `feel.di_max_angle` is authored.
            Option<&ambition_characters::control::ActorControl>,
            // The body's explicit movement policy — required (absence is never
            // a policy). The crawler's typed cling-break detach goes through it.
            &'static mut ambition_platformer2d_core::movement::MotionModel,
            Option<(
                &'static mut ambition_characters::actor::BodyWallet,
                &'static ambition_characters::actor::BodyWalletShield,
            )>,
            ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryData,
            // CM8: this body's own hurt reaction (its `CombatTuning.hurt_feedback`).
            // `Option` for bare test fixtures spawned without the combat carrier
            // (they fall back to the ENEMY default). The victim owns its spray;
            // the attack owns only the strike sound.
            // Bundled: this query is AT Bevy's 16-column ceiling, so the
            // combat-tuning read rides with the death-ownership flag.
            //
            // `RulesetOwnsDeath`: does a RULESET own this body's death? A match
            // fighter's KO is the match's business; the world's death economy is
            // not invited.
            //
            // They correlate for a fighter mid-round and diverge the moment it is eliminated — the
            // body stays standing, its death still belongs to the match, and it is not fighting any
            // more.
            (
                Option<&'static ambition_combat::CombatTuning>,
                bevy::prelude::Has<ambition_combat::components::RulesetOwnsDeath>,
                bevy::prelude::Has<ambition_combat::components::ActiveCombatant>,
                // ⛔ AND WHETHER THE WORLD HAS ITS HANDS OFF IT. Dropping
                // `ActiveCombatant` does NOT make a body undamageable here:
                // `CombatStanding::of` calls a `Hostile` disposition damageable
                // either way, and prepared match construction makes every
                // fighter Hostile. So a fighter waiting out its death beat took
                // ordinary damage and carried the percent into its next stock.
                (
                    bevy::prelude::Has<ambition_combat::death_rules::OutOfPlay>,
                    Option<&'static ambition_platformer2d_core::DepthPlane>,
                    // The strikes a peaceful body has taken.
                    Option<&'static ambition_combat::components::ActorAggression>,
                    Option<&'static ambition_combat::components::DeathBeat>,
                ),
            ),
        ),
        // `Without<PlayerEntity>` keeps this `&mut BodyCombat` query disjoint
        // from the player `&mut BodyCombat` query below.
        (
            With<FeatureSimEntity>,
            Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
        ),
    >,
    // Damage credit follows the event's explicit attacker.
    mut player_combat_q: Query<
        (
            bevy::prelude::Entity,
            &mut ambition_characters::actor::BodyCombat,
        ),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    mut writers: FeatureHitWriters,
    mut attacker_moves: Query<&mut ambition_combat::moveset::MovePlayback>,
    // The player's OUTGOING damage scale (the power slider). `Option` so minimal
    // headless test worlds that never stand up settings still run at the neutral
    // 1.0 — the same shape as `feel_tuning`. Read in a sim system exactly as the
    // projectile spawn does; it is a menu-side (non-rollback) setting, constant
    // across a rollback window, so reading it here is deterministic.
    // The projected policy, not `Res<UserSettings>` — see `PlayerDamagePolicy`.
    //
    // ⛔⛤ **THIS COMMENT SAID `Option` AND THE PARAMETER DID NOT, FOR THREE
    // DAYS.** Required since `ef8ab19ff` (2026-09-13), it panicked
    // `ambition_demo_mary_o`'s `her_spark_damages_a_snake_through_the_shared_hit_pipeline`
    // with *"Resource does not exist"* on every run — an arm that builds its App
    // by hand and adds this system directly. ⇒ The fixture could not be repaired
    // instead: that demo's manifest states the E9 oracle outright, *"a downstream
    // game names `ambition_platformer2d` + `bevy`, and NOTHING ELSE"*, and the
    // facade does not export `PlayerDamagePolicy`. So a composition that cannot
    // NAME the policy has to be able to run without it, which is what
    // `PlayerDamagePolicy`'s own `Default` doc already promises: *"the same
    // answer every one of the three readers gave when `UserSettings` was
    // absent — so a composition that installs no projection behaves exactly as
    // it did before."* Three other hand-built fixtures pay the `init_resource`
    // tax; they are in crates that can name it.
    damage_policy: Option<Res<ambition_damage::PlayerDamagePolicy>>,
    // Which bodies hit HEAVY. A filter-only query: it reads no components, so
    // it conflicts with nothing here, including the mutable boss query above.
    // Two questions about the ATTACKER, both filter-only so they read no
    // components and conflict with nothing here, including the mutable boss
    // query above. Bundled into one param because this system is at Bevy's
    // 16-param ceiling.
    // The live room each recipient is in: a broadcast strikes only the
    // attacker's room (OW1 cut 4). In this tuple for the same ceiling.
    (heavy_attackers, controlled_attackers, driven_attackers, rooms, powers): (
        Query<(), With<ambition_combat::components::HitsHeavy>>,
        Query<(), With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>,
        // Which attackers a seat drives, for the playtest shot floor.
        Query<(), With<ambition_characters::control::DrivingParticipant>>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        // God mode's powers: a controlled body's hit may be overwhelming.
        Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    ),
) {
    if catalogs.generation.is_none() {
        return;
    }
    let base_feel = bark_draw.feel();
    let damage_policy = damage_policy.as_deref().copied().unwrap_or_default();
    let powers = powers.as_deref().copied().unwrap_or_default();
    for mut event in hit_events.read().cloned() {
        // A pogo strikes only world objects, and their domain applies it
        // (`ambition_breakables::hits`).
        if matches!(event.source, HitSource::Pogo) {
            continue;
        }
        // The human's outgoing scales, once, before any victim reads
        // `event.damage` (`PlayerDamagePolicy::dealt_by`).
        let attacker_is_controlled = event
            .attacker
            .is_some_and(|attacker| controlled_attackers.contains(attacker));
        event.damage = damage_policy.dealt_by(&event, attacker_is_controlled, powers);
        // The attacker's worn damage factor (an aura form's strength, SM12);
        // the victim's is read in `resolve_body_hit` from its worn rows.
        event.damage = ambition_characters::equipment::scaled_damage(
            event.damage,
            ambition_characters::equipment::damage_scale(
                event.attacker.and_then(|attacker| writers.gear.get(attacker).ok()),
                ambition_characters::equipment::body_param::DAMAGE_DEALT,
            ),
        );
        // The live room the hit is in (`HitEvent::live_room`). A hit that
        // names no victim reaches only that room's bodies, and two instances
        // of one room have the same bodies at the same places.
        let event_room = event.live_room(&rooms);
        // The rules of the hit's live room: two live rooms can play under two
        // games' rules (OW1). A 3-damage robot hit in an Ambition room is heavy
        // there whatever room another player holds.
        let resolved_rules = bark_draw.rules_in(event_room);
        let mut feel = base_feel;
        resolved_rules.fold_into_feel(&mut feel);
        // Relational actor-vs-actor (S3e): an event pre-resolved to a single
        // non-player actor victim (`HitTarget::Body`) is applied to exactly that
        // body, whatever its source direction — this is how an Enemy/Boss swing
        // damages another actor without flowing through the player path.
        let actor_target = match event.target {
            ambition_combat::events::HitTarget::Body(entity) => Some(entity),
            _ => None,
        };
        // Is the attacker a HEAVY body? — asked of the attacker entity, which
        // the event already names, rather than pattern-matched out of the cause
        // vocabulary. A boss launches harder and stuns longer; that is a fact
        // about the striker, not about the word its hit happens to be filed
        // under, and reading it here is what lets the vocabulary lose its
        // `BossAttack` / `BossBody` spellings without losing the feel.
        let heavy_attacker = event
            .attacker
            .is_some_and(|attacker| heavy_attackers.contains(attacker));
        // Ignore-keys (`prefix:id`) of every target struck by THIS event, folded
        // back into the attacker's per-swing `hit_targets` below so a slash that
        // emits on every active frame only damages each target once.
        let mut landed_keys: Vec<String> = Vec::new();
        let mut actor_hit_this_event = false;
        // Resolve each hit against the health left by the previous hit. A
        // single blast can strike the last two members in the same tick.
        // Asked only of a body whose mortality reads it.
        let last_survivor = actor_target.is_some_and(|victim| {
            let Ok((.., cluster, _)) = actors.get(victim) else { return false };
            if !cluster.caps.reads_last_survivor() {
                return false;
            }
            let Ok((_, encounter, form)) = writers.encounter_bodies.get(victim) else { return false };
            let room = rooms.of(victim);
            !writers.encounter_bodies.iter().any(|(other, group, worn)| {
                other != victim && group == encounter && worn.id() == form.id()
                    && rooms.of(other) == room
                    && actors.get(other).is_ok_and(|(.., peer, _)| peer.health.alive())
            })
        });
        let by_player = event.attacker.is_some_and(|attacker| driven_attackers.contains(attacker));
        let mut body_targets = actors.iter_many_mut(actor_target);
        while let Some((
            actor_entity,
            id,
            disposition,
            mut combat,
            control,
            mut motion_model,
            wallet_shield,
            mut cq,
            (combat_tuning, ruleset_owns_death, active_combatant, (out_of_play, plane, aggression, death_beat)),
        )) = body_targets.fetch_next() {
            // The producer resolved identity, geometry and damage permission.
            let prefix = if disposition.is_hostile() {
                "enemy"
            } else {
                "npc"
            };
            // The victim's held locomotion (local frame) drives DI (CM2).
            let di_input_local = control.map(|c| c.0.locomotion.vec()).unwrap_or_default();
            let mut em = cq.as_actor_mut();
            // Structural tangibility gate: a dead body is an
            // intangible corpse — a strike neither lands on it nor barks back.
            // This is the ONE place the player-slash actor path consults
            // tangibility, so the peaceful branch (which has no alive check of its
            // own) is covered too; `resolve_body_hit`'s alive check remains as
            // last-line defense.
            if ambition_combat::util::body_is_untouchable(Some(&*em.health), out_of_play, plane) {
                continue;
            }
            let hurt = combat_tuning.map(|ct| ct.hurt_feedback).unwrap_or_default();
            // The playtest aid: a seat-driven shot deals at least what the
            // body's owner states (a boss's next phase boundary).
            let shot_floor = writers.reception.get(actor_entity).ok().and_then(|(.., floor)| floor.copied()).unwrap_or_default();
            let floored;
            let event_for_body = if shot_floor.0 > 0
                && matches!(event.source, HitSource::Projectile)
                && event.attacker.is_some_and(|attacker| driven_attackers.contains(attacker))
            {
                floored = HitEvent { damage: event.damage.max(shot_floor.0), ..event.clone() };
                &floored
            } else {
                &event
            };
            if apply_actor_hit(
                event_for_body,
                bark_draw.fates(last_survivor, by_player, writers.identities.get(actor_entity).ok().cloned()),
                catalogs.prepared.get(),
                actor_entity,
                *disposition,
                ruleset_owns_death,
                active_combatant,
                aggression,
                death_beat.is_some_and(|beat| beat.risen),
                &mut em,
                &mut motion_model,
                &mut combat,
                combat_tuning.map(|ct| ct.blows).unwrap_or_default(),
                wallet_shield.map(|(wallet, shield)| {
                    ambition_damage::WalletArmor::new(wallet.into_inner(), shield)
                }),
                &mut banner,
                feel,
                di_input_local,
                hurt,
                resolved_rules.strike_weight,
                heavy_attacker,
                // The victim's published evade, read by entity: the actor
                // cluster query is at Bevy's column ceiling, and this is the
                // same by-entity shape `heavy_attacker` above uses.
                victim_motion
                    .get(actor_entity)
                    .is_ok_and(ambition_platformer2d_core::BodyMotionFacts::evading),
                // Is its pose held (a saddle, a hold)? Read by entity for
                // the same reason.
                victim_held.contains(actor_entity),
                // ⭐⭐ MAY THIS HIT SPEAK? Jon, 2026-08-24: *"not have barks
                // happen every time a character is hit. Make it a more rare
                // event. Not never."*
                //
                // ⛔ THE VICTIM IS THE SALT, so two fighters struck on the SAME
                // tick decide independently — one salt would make them chorus,
                // which is louder than the thing being fixed.
                //
                // ⛔ AND IT IS `sim_random`, never a stream: this is read inside
                // the rollback window, so a resimulated hit has to reach the
                // same answer or the bubble flickers on a rewind.
                bark_draw.allows(
                    &resolved_rules,
                    writers.identities.get(actor_entity).ok()),
                attacker_moves.get(actor_entity).ok().map(|playback| playback.instance),
                &mut writers,
            ) {
                actor_hit_this_event = true;
                landed_keys.push(format!("{prefix}:{}", id.as_str()));
            }
        }

        let target_attacker = event.attacker;
        if actor_hit_this_event {
            // Only an explicit attacker receives hit credit.
            if let Some(attacker) = target_attacker {
                let record_dedup = matches!(event.source, HitSource::Melee);
                // CM4: the strike connected — the attacker's playing move
                // learns it (combo-confirm for OnHit/OnWhiff cancels).
                //
                // ⛔⛤ **AN OUTCOME THAT NAMES ANOTHER OCCURRENCE CREDITS NO
                // MOVE HERE.** The ruling behind `Q101` (2026-09-10) is that
                // `Connected` is owned by a specific move occurrence and an
                // outcome may modify it only with provenance naming that
                // occurrence. `mark_move_playback_resolved_hits` has enforced
                // that for `connected`/`blocked` since; this write of
                // `landed_hit` held `event.attacker_move_instance` and never
                // read it, so the third contact fact — and `overlapped`, which
                // is derived from it — was credited by coincidence of timing.
                // A bolt from a move that has ENDED denied the live move its
                // whiff cancel, and `blink`'s shockwave wrote its victims into
                // the live move's dedup ledger.
                //
                // ⭐⭐ **AND `None` CREDITS NOBODY, RULED 2026-09-19.** An
                // ability contact is INDEPENDENT BY DEFAULT: it satisfies a
                // move's `Connected`/contact condition only when it explicitly
                // carries provenance naming the launching occurrence. `None`
                // must not mean *"credit whatever move happens to be playing
                // now"* — which is what `is_none_or` meant here, and what let
                // `blink`, `dive`, `mark_recall` and `empowerment` confirm a
                // move they had nothing to do with.
                //
                // ⇒ An ability DESIGNED to count toward its launcher threads
                // the occurrence explicitly; there is no implicit road back.
                // Recorded in `docs/planning/maintainer-decisions.md`.
                if let Ok(mut pb) = attacker_moves.get_mut(attacker) {
                    let claims_this_use = event
                        .attacker_move_instance
                        .is_some_and(|instance| instance == pb.instance);
                    if claims_this_use {
                        pb.landed_hit = true;
                        // Keep one-hit-per-target dedup on the MOVE. `MovePlayback`
                        // is the only record of the targets that a strike hit.
                        if record_dedup {
                            pb.hit_targets.extend(landed_keys.iter().cloned());
                        }
                    }
                }
                // A shot, or a body it set running (a kicked shell), carried
                // the hit for it: the attacker is not in the contact.
                let carried = matches!(event.source, HitSource::Projectile)
                    || event.origin.as_ref().is_some_and(|origin| origin.projectile.is_some());
                // THE ATTACKER FREEZES FOR AS LONG AS ITS VICTIM, from the one
                // hitlag law, scaled by the hit it just landed: its damage and
                // its own `hitlag_scale`, as the victim's reaction scales it
                // (`hit_reaction`). A gust freezes neither.
                let gust = event.knockback.as_ref().is_some_and(|knockback| knockback.is_windbox());
                let freeze = if gust { 0.0 } else {
                    ambition_platformer2d_core::hit_response::hitlag_duration(
                        event.damage,
                        &ambition_combat::hit_reaction::hit_response_tuning(&feel, heavy_attacker),
                    ) * event.properties.hitlag_scale
                };
                // The attacker freezes and flashes for its OWN contact only.
                if carried {
                } else if let Ok((_, mut combat)) = player_combat_q.get_mut(attacker) {
                    combat.hitstop_timer = combat.hitstop_timer.max(freeze);
                    combat.hit_flash = combat.hit_flash.max(0.10);
                } else {
                    // Any other body: a match seat, or an actor that struck
                    // another actor.
                    if let Ok((_, _, _, mut combat, ..)) = actors.get_mut(attacker) {
                        combat.hitstop_timer = combat.hitstop_timer.max(freeze);
                    }
                }
            }
            // CM8: the hit SOUND is no longer emitted here (this shared confirm
            // once played `SfxMessage::Hit`, doubling the victim's own sound). It
            // now belongs to the ONE victim-side reaction, keyed on the attack's
            // `strike_sfx` over the victim's `HurtFeedback`. This block keeps only
            // the ATTACKER's feel (hitstop / flash / combo-confirm dedup).
        }

    }
}

mod actor_hit;
pub use actor_hit::enemy_death_flag;
mod unstruck;
pub use unstruck::UnstruckDefeats;
use actor_hit::*;

#[cfg(test)]
mod tests;
