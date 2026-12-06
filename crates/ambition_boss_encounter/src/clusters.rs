//! Authoritative boss ECS components and `BossMut` / `BossRef` views.
//!
//! [`BossConfig`] owns identity and authored policy and is also the boss marker.
//! [`BossEncounter`] owns encounter-only state. Health, combat state, and
//! kinematics use the same shared body components as other actors. Mutable boss
//! queries stay disjoint from other actor archetypes through the marker.

use super::behavior::{authored_boss_behavior, BossBehaviorProfile};
use super::BossEncounterPhase;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::snapshot::{put_bool, put_f32, put_i32, SnapshotCursor, SnapshotState};
use ambition_platformer2d_core::AabbExt;
use ambition_sprite_sheet::ActorSpriteMetrics;
use bevy::ecs::query::QueryData;
use bevy::prelude::Component;

use ambition_platformer2d_core::BodyKinematics;

/// Authored configuration + identity for a boss actor. Also serves as
/// the boss marker component (see module docs).
#[derive(Component, Clone, Debug)]
pub struct BossConfig {
    pub id: String,
    pub name: String,
    /// Authored spawn anchor; `reset` restores `kin.pos` to it.
    pub spawn: ae::Vec2,
    pub brain: ambition_entity_catalog::placements::BossBrain,
    pub behavior: BossBehaviorProfile,
    /// What the encounter is seeded from and read against: resolved at
    /// construction from the catalog the construction carries, which is the
    /// session's frozen generation. Required, so no road resolves a boss from
    /// a second catalog (I2/I3).
    pub seed: BossSeed,
    /// A PRACTICE copy (it stands in a practice room, the Hall of Bosses'
    /// own arenas): it keeps its own life and death by its own placement id,
    /// and its death fires none of its archetype's story consequences. See
    /// `RoomMetadata::practice`.
    pub practice: bool,
    /// The placement this boss wakes after (`RoomSpec::boss_successions`):
    /// it sleeps until the save records that placement `Cleared`, and its
    /// conductor sees where that boss's body lies. `None` for a boss that
    /// follows none.
    pub wakes_after: Option<String>,
}

impl BossConfig {
    /// The line this boss says in `situation`: its character's, rotated by
    /// `rotation`. A boss speaks as the character it is an instance of
    /// (`BossBehaviorProfile::character`). `None` for a character with no
    /// line for `situation`.
    pub fn bark<'c>(
        &self,
        catalog: &'c ambition_characters::actor::character_catalog::CharacterCatalog,
        situation: ambition_characters::actor::character_catalog::BarkSituation,
        rotation: u32,
    ) -> Option<&'c str> {
        catalog.bark_line(&self.behavior.character, situation, rotation)
    }
}

/// The rest of a boss's profile, beside its behaviour: the encounter (HP,
/// phase triggers, music) and the reward.
///
/// ⛔ RESOLVED WITH THE BEHAVIOUR, from the same catalog. Seeded on the first
/// tick from the App's catalog instead, a session that froze one generation
/// ran its bosses on another's numbers whenever the two differed.
#[derive(Clone, Debug)]
pub struct BossSeed {
    pub encounter: crate::BossEncounterSpec,
    pub reward: crate::BossRewardProfile,
}

impl BossSeed {
    /// The seed of a boss whose behaviour is `archetype`, from `catalog`: its
    /// encounter by that id, else a generic encounter named `name` at
    /// `max_hp`.
    pub fn resolved(catalog: &super::BossCatalog, archetype: &str, name: &str, max_hp: i32) -> Self {
        let profile = crate::BossProfile::for_encounter_id_or_name(catalog, archetype).unwrap_or_else(|| {
            crate::BossProfile::generic(catalog, archetype.to_string(), name.to_string(), max_hp)
        });
        Self {
            encounter: profile.encounter,
            reward: profile.reward,
        }
    }
}

/// Mutable encounter-only boss state. Health, liveness, and hit flash live on
/// the shared body components.
///
/// It requires the body's [`ContactThreatWithdrawn`](ambition_combat::actor_tuning::ContactThreatWithdrawn),
/// which [`withdraw_contact_outside_the_fight`] derives from the phase every
/// tick, and the reception facts `ecs::state_boss_reception_facts` states
/// before every hit: its hurt silhouette, its health floor and how it takes a
/// blow. Its pattern's situation (`ecs::state_boss_pattern_situations`) is
/// stated before brains decide, and a boss knows its fight
/// (`KnowsTheFight`): it reads the global target and never loses its foe to
/// distance.
#[derive(Component, Clone, Debug)]
#[require(
    ambition_combat::actor_tuning::ContactThreatWithdrawn,
    ambition_combat::components::HurtSilhouette,
    ambition_combat::components::HealthFloor,
    ambition_combat::components::TurnsBlows,
    ambition_combat::components::PlaytestShotFloor,
    ambition_combat::components::KnowsTheFight,
    ambition_characters::brain::boss_pattern::PatternSituation
)]
pub struct BossEncounter {
    /// Sprite-driven body metrics, resolved at construction from the baked
    /// sheet. `None` for a boss whose sheet publishes no `body_metrics` (then
    /// the authored `combat_size` is its body).
    pub sprite_metrics: Option<ActorSpriteMetrics>,
    /// The sprite render-basis size: the box the sheet's
    /// `render_size(basis)` scales the drawn quad from (the LDtk spawn seed).
    /// `kin.size` is the collision envelope (`combat_size`), which the shared
    /// movement seam sweeps, so the render basis is stored here. The render
    /// (`upgrade_boss_sprites` / `animate_bosses`) reads it via
    /// [`BossRef::render_size`]. Distinct from
    /// `sprite_metrics.sprite_render_size`, the derived world quad; this is
    /// the input the sheet spec scales.
    pub render_size: ae::Vec2,
    /// Entity-local phase state and intrinsic phase triggers. Together with
    /// `health`, this is fight authority; music, walls, HUD, and other encounter
    /// presentation remain encounter-owned.
    pub encounter: Option<super::ActorPhaseState>,
    /// Its conductor guards its hull (`ambition.boss.guard`): melee and
    /// projectile hits clang off it and take no HP. Holds until the conductor
    /// changes it.
    pub guarded: bool,
    /// The least health a hit can leave it (`ambition.boss.health_floor`): a
    /// conductor staging a finish holds it at `1`. `0`: none. Holds until
    /// its conductor changes it.
    pub health_floor: i32,
    /// The boss is drawn and built at this many times the size it was built
    /// at (`ambition.boss.scale`): its quad, body box and hurt volumes. `1.0`
    /// as built. Holds until its conductor changes it.
    pub scale: f32,
    /// What its conductor stages around it (`ambition.boss.stage`): how lit
    /// its room is, a flash, its name card. Presentation, so not in the
    /// cursor. Holds until its conductor changes it.
    pub stage: ambition_boss_special_port::BossStage,
}

/// A sleeping boss and its intro are not contact hazards: the boss's touch is
/// withdrawn while its phase is `Dormant` or `Intro`. (sim, after integration,
/// before the contact pass)
///
/// The encounter owns the boss's phase, so it is the one writer of this body's
/// [`ContactThreatWithdrawn`](ambition_combat::actor_tuning::ContactThreatWithdrawn),
/// as a fading body's tactics are of its own; the contact pass names no kind
/// of body.
pub fn withdraw_contact_outside_the_fight(
    mut bosses: bevy::prelude::Query<(&BossEncounter, &mut ambition_combat::actor_tuning::ContactThreatWithdrawn)>,
) {
    for (boss, mut withdrawn) in &mut bosses {
        let outside = matches!(boss.encounter_phase(), BossEncounterPhase::Dormant | BossEncounterPhase::Intro);
        if withdrawn.0 != outside {
            withdrawn.0 = outside;
        }
    }
}

impl BossEncounter {
    /// The active encounter phase: the entity-local phase state's, `Dormant`
    /// until it is seeded. Read from the state itself; a stored copy lagged it
    /// by whatever ran between the phase machine and its readers.
    pub fn encounter_phase(&self) -> BossEncounterPhase {
        self.encounter
            .as_ref()
            .map_or(BossEncounterPhase::Dormant, |state| state.phase)
    }

    /// The encounter holds its beat between two phases: a transition lock
    /// (the boss's "tell/scream" before the phase it queued) or the
    /// `Transition` phase. The boss is invulnerable and runs no move.
    pub fn between_phases(&self) -> bool {
        self.encounter.as_ref().is_some_and(|state| {
            state.transition_lock > 0.0 || state.phase == BossEncounterPhase::Transition
        })
    }
}

/// Per-spawn boss tweaks: the data behind "spawn boss X with tweaks Z at
/// position Y".
///
/// Carried on the spawned boss entity and read at seed time by
/// `update_boss_encounters` (hp / size / phase triggers) and by
/// `sync_boss_encounter_entities` (the encounter opt-out). `Default` is no
/// tweaks (use the archetype profile).
#[derive(bevy::prelude::Component, Clone, Debug, Default, serde::Serialize)]
pub struct BossOverrides {
    /// Override max HP (also the starting HP). `None`  the profile's `max_hp`.
    pub max_hp: Option<i32>,
    /// Override the combat/contact box size. `None` uses the profile's
    /// `combat_size`.
    pub combat_size: Option<ae::Vec2>,
    /// Override the intrinsic phase triggers as data. `Some(vec![])` means the
    /// boss never phases up (it fights to death, for example a boss reused as
    /// a plain tough enemy); `None` uses the profile-derived triggers.
    pub phase_triggers: Option<Vec<super::PhaseTrigger>>,
    /// Spawn the boss without an encounter wrapper, as a plain tough enemy:
    /// no HUD, no lock-walls, no win/lose (`sync_boss_encounter_entities`
    /// skips it). The creature still fights and dies normally.
    pub no_encounter: bool,
}

/// Immutable borrow view over the boss clusters. Hosts the read-only
/// geometry/identity helpers.
pub struct BossRef<'a> {
    pub kin: &'a BodyKinematics,
    pub config: &'a BossConfig,
    pub status: &'a BossEncounter,
    /// The boss declared [`ae::Unmirrored`]; see [`BossRef::drawn_side`].
    pub unmirrored: bool,
}

/// Mutable borrow view over the boss clusters. Hosts the integration /
/// profile-mutation helpers.
pub struct BossMut<'a> {
    pub kin: &'a mut BodyKinematics,
    pub config: &'a mut BossConfig,
    pub status: &'a mut BossEncounter,
    pub unmirrored: bool,
}

impl<'a> BossRef<'a> {
    /// The sprite render-basis size (the drawn quad's scale input). This is
    /// not `kin.size`, which is the collision envelope (`combat_size`); it is
    /// the stored spawn-seed basis, times the boss's scale. See
    /// [`BossEncounter::render_size`].
    pub fn render_size(&self) -> ae::Vec2 {
        self.status.render_size * self.status.scale
    }

    /// The collision body: `kin.size`, which construction resolved once.
    /// `behavior.combat_size` is authoring input to that resolution, not a
    /// second answer.
    pub fn combat_size(&self) -> ae::Vec2 {
        self.kin.size()
    }

    /// The side the boss is drawn and shaped toward: its sprite, off-centre
    /// envelope and attack/hurt volumes all mirror by this, never by
    /// `kin.facing` directly. `+1` always for an [`ae::Unmirrored`] boss.
    pub fn drawn_side(&self) -> f32 {
        ae::mirror_side(self.kin.facing, self.unmirrored)
    }

    /// World offset from the drawn frame's centre to the body's: non-zero for
    /// a sheet whose body is off its frame's centre (the giant's frame, which
    /// GNU2 wears, has its body a fifth of the frame under its middle).
    ///
    /// Mirrored by [`Self::drawn_side`]: the sprite flips to face the player,
    /// so an off-centre body's offset flips with it.
    pub fn combat_offset(&self) -> ae::Vec2 {
        let raw = self
            .status
            .sprite_metrics
            .as_ref()
            .map(|m| m.combat_offset)
            .unwrap_or(ae::Vec2::ZERO);
        ae::Vec2::new(raw.x * self.drawn_side(), raw.y)
    }

    /// The centre of the drawn frame: the body's centre less
    /// [`Self::combat_offset`]. What reads the sheet's pixels (its drawing, a
    /// per-frame hurt or hit box) places the frame here.
    ///
    /// ⛔ THE BODY IS `kin`, AND THE FRAME IS PLACED FROM IT. It was the other
    /// way: `kin.pos` was the frame's centre and the body sat at
    /// `kin.pos + combat_offset`. The kernel and every conductor sweep and
    /// place `kin`, so a body off its frame's centre was a box the kernel
    /// never moved: GNU2's kin box stood on the floor while its body, its hurt
    /// volume and its drawing were 184 under it.
    pub fn frame_center(&self) -> ae::Vec2 {
        self.kin.pos - self.combat_offset()
    }

    pub fn aabb(&self) -> ae::Aabb {
        ae::Aabb::new(self.kin.pos, self.combat_size() * 0.5)
    }

    /// World-space anchor for a combat-banter speech bubble, from the
    /// profile's authored [`BarkAnchorSpec`] (multi-part bosses hang
    /// the bubble off-center; the default sits just above the body).
    pub fn bark_anchor(&self) -> ae::Vec2 {
        let spec = self.config.behavior.bark_anchor;
        let half_h = self.combat_size().y * 0.5;
        ae::Vec2::new(
            self.kin.pos.x + spec.dx_px,
            self.kin.pos.y + spec.dy_half_h * half_h + spec.dy_px,
        )
    }
}

impl<'a> BossMut<'a> {
    /// Reborrow as an immutable view to reach the read-only helpers.
    pub fn as_ref(&self) -> BossRef<'_> {
        BossRef {
            kin: self.kin,
            config: self.config,
            status: self.status,
            unmirrored: self.unmirrored,
        }
    }

    pub fn combat_size(&self) -> ae::Vec2 {
        self.as_ref().combat_size()
    }

    pub fn aabb(&self) -> ae::Aabb {
        self.as_ref().aabb()
    }

    pub fn bark_anchor(&self) -> ae::Vec2 {
        self.as_ref().bark_anchor()
    }

    pub fn render_size(&self) -> ae::Vec2 {
        self.as_ref().render_size()
    }

    /// Build the boss at `scale` times the size it was built at
    /// (`ambition.boss.scale`): the sprite metrics and the body box are
    /// resolved again from its sheet at the new render basis, as
    /// construction resolved them, and the bottom of its body stays where it
    /// was. A boss whose sheet publishes no metrics scales its body box.
    pub fn rescale(&mut self, sprite_content: &ambition_sprite_sheet::SpriteContent, scale: f32, boss_catalog: &super::BossCatalog) {
        if !scale.is_finite() || scale <= 0.0 || (scale - self.status.scale).abs() < 1e-4 {
            return;
        }
        let ratio = scale / self.status.scale;
        let before = self.as_ref().aabb();
        self.status.scale = scale;
        let resolved = crate::ecs::boss_sprite_metrics_from_registry(
            boss_catalog,
            self.as_ref(),
            ambition_sprite_sheet::shared_baked_sheet_registry(&sprite_content),
        );
        let body = match resolved {
            Some((metrics, body)) => {
                self.status.sprite_metrics = Some(metrics);
                body
            }
            None => None,
        };
        self.kin.canonical_size = body.unwrap_or(self.kin.canonical_size * ratio);
        // Feet where they were: the bottom of the new box on the old one's.
        let after = self.as_ref().aabb();
        self.kin.pos.y += before.max.y - after.max.y;
    }

    // `reset_to_spawn` is in the room-reset system (its only caller): a boss
    // respawn is a discrete transit (ADR 0024) and needs the unified
    // actor-cluster view and MotionModel, which this view does not carry.

    // The common body phase integrates this body's authored motion model.
}

#[derive(QueryData)]
#[query_data(mutable)]
pub struct BossClusterQueryData {
    pub kin: &'static mut BodyKinematics,
    pub config: &'static mut BossConfig,
    pub status: &'static mut BossEncounter,
    pub unmirrored: bevy::prelude::Has<ae::Unmirrored>,
}

impl<'w, 's> BossClusterQueryDataItem<'w, 's> {
    pub fn as_boss_mut<'a>(&'a mut self) -> BossMut<'a>
    where
        'w: 'a,
        's: 'a,
    {
        BossMut {
            kin: &mut self.kin,
            config: &mut self.config,
            status: &mut self.status,
            unmirrored: self.unmirrored,
        }
    }

    /// Immutable view of the same components — for read-only helpers
    /// (`aabb`, `combat_size`, `from_ref`, …) on a mutable boss query.
    pub fn as_boss_ref<'a>(&'a self) -> BossRef<'a>
    where
        'w: 'a,
        's: 'a,
    {
        BossRef {
            kin: &self.kin,
            config: &self.config,
            status: &self.status,
            unmirrored: self.unmirrored,
        }
    }
}

#[derive(QueryData)]
pub struct BossClusterRef {
    pub kin: &'static BodyKinematics,
    pub config: &'static BossConfig,
    pub status: &'static BossEncounter,
    pub unmirrored: bevy::prelude::Has<ae::Unmirrored>,
}

impl<'w, 's> BossClusterRefItem<'w, 's> {
    pub fn as_boss_ref(&self) -> BossRef<'_> {
        BossRef {
            kin: self.kin,
            config: self.config,
            status: self.status,
            unmirrored: self.unmirrored,
        }
    }
}

/// The health of a boss whose behaviour has no encounter: the generic profile's.
const GENERIC_BOSS_MAX_HP: i32 = 18;

/// Owned aggregate for spawn construction / non-ECS callers (tests,
/// the gnu_ton_rider encounter setup). Mirrors the enemy/NPC scratch.
#[derive(Clone, Debug)]
pub struct BossClusterScratch {
    pub kin: BodyKinematics,
    pub config: BossConfig,
    pub status: BossEncounter,
    /// The boss's HP authority: the same `BodyHealth` component every body
    /// carries. Spawned from here; never mirrored from boss state.
    pub health: ambition_characters::actor::BodyHealth,
}

impl BossClusterScratch {
    /// Build the boss clusters directly from spawn inputs, with the body its
    /// sheet draws (tests and non-ECS callers that hold no prepared cast; see
    /// the struct docs). Construction builds with [`Self::before_sizing`] and
    /// sizes through the character instead.
    pub fn new(sprite_content: &ambition_sprite_sheet::SpriteContent,
        boss_catalog: &super::BossCatalog,
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        brain: ambition_entity_catalog::placements::BossBrain,
    ) -> Self {
        let mut boss = Self::before_sizing(boss_catalog, id, name, aabb, brain);
        boss.resolve_sheet_body(sprite_content, boss_catalog);
        boss
    }

    /// The boss clusters at the placement box, not yet sized: the encounter,
    /// its health and its config. [`Self::size_from_character`] then sizes
    /// the body once, so construction builds no provisional body to repair.
    pub fn before_sizing(
        boss_catalog: &super::BossCatalog,
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        brain: ambition_entity_catalog::placements::BossBrain,
    ) -> Self {
        let name = name.into();
        // Behavior lookup prefers the brain's `PhaseScript:` id over the LDtk
        // display name, so a "System Boss" room whose brain is
        // `PhaseScript:clockwork_warden` resolves to the clockwork_warden
        // profile.
        let center = aabb.center();
        let behavior = authored_boss_behavior(boss_catalog, &name, &brain);
        // The LDtk spawn box is the sprite render basis (`render_size`).
        // `kin.size` holds the collision body, so the shared movement seam
        // sweeps the right box. See `resolve_sheet_body` for its source.
        let render_basis = aabb.half_size() * 2.0;
        // From this catalog: by the behaviour's id, else a generic profile.
        let seed = BossSeed::resolved(boss_catalog, &behavior.id, &name, GENERIC_BOSS_MAX_HP);
        // The occurrence's health from the start: the encounter's. A placement
        // override replaces it before the body is spawned.
        let health = ambition_characters::actor::Health::new(seed.encounter.max_hp.max(1));
        Self {
            kin: BodyKinematics { material: Default::default(),
                pos: center,
                // Bosses float: the brain emits a new `desired_vel` each tick,
                // so `vel` is never integrated and stays `ZERO`.
                vel: ae::Vec2::ZERO,
                canonical_size: render_basis,
                facing: 1.0,
            },
            config: BossConfig {
                id: id.into(),
                name,
                spawn: center,
                practice: false,
                wakes_after: None,
                brain,
                behavior,
                seed,
            },
            status: BossEncounter {
                sprite_metrics: None,
                encounter: None,
                render_size: render_basis,
                guarded: false,
                health_floor: 0,
                scale: 1.0,
                stage: Default::default(),
            },
            health: ambition_characters::actor::BodyHealth::new(health),
        }
    }

    /// Size the body from its character, at its encounter's scale: the body is
    /// the common geometry resolution every character body uses
    /// (`CharacterBodyGeometry`), and the boss sheet draws at that body's quad
    /// and measures its hurt parts there. Construction calls this, so a boss
    /// and its character in the Hall are one size at one scale.
    pub fn size_from_character(
        &mut self,
        sprite_content: &ambition_sprite_sheet::SpriteContent,
        authored: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
        character: &ambition_characters::prepared::PreparedCharacterDefinition,
        boss_catalog: &super::BossCatalog,
    ) {
        let geometry = ambition_sprite_sheet::character::catalog_join::CharacterBodyGeometry::resolve(
            sprite_content,
            authored,
            character.body.as_ref(),
            character.sheet.as_deref(),
            character.sheet_sizing.as_ref(),
            self.status.render_size,
        );
        let scale = self.config.seed.encounter.scale;
        match geometry.render {
            Some(render) => {
                // The sheet draws `max(basis) x collision_scale` tall with the
                // frame's aspect, so this basis draws exactly the character's quad.
                let render = render * scale;
                let collision_scale = boss_catalog
                    .sheet_for_behavior(&self.config.behavior)
                    .collision_scale
                    .max(f32::EPSILON);
                self.status.render_size = ae::Vec2::new(render.x.min(render.y), render.y) / collision_scale;
                self.kin.canonical_size = geometry.collision * scale;
            }
            // A character whose sheet states no body answers with the placement
            // box; the boss sheet's own body is the better fact then.
            None => {
                self.resolve_sheet_body(sprite_content, boss_catalog);
                self.status.render_size *= scale;
                self.kin.canonical_size *= scale;
            }
        }
        if let Some((metrics, _)) = crate::ecs::boss_sprite_metrics_from_registry(
            boss_catalog,
            self.as_ref(),
            ambition_sprite_sheet::shared_baked_sheet_registry(sprite_content),
        ) {
            self.status.sprite_metrics = Some(metrics);
        }
    }

    /// Size the body from the sheet it draws, when that sheet publishes
    /// `body_metrics`: the sprite metrics, and a collision body that bounds
    /// the drawn body parts. A sheet with no metrics leaves the authored
    /// `combat_size`. The sheet table is baked, so every build answers the
    /// same. Call it again after a change to `config.behavior`.
    ///
    /// Construction sizes a boss from its character
    /// ([`Self::size_from_character`]), which reads this only when the
    /// character's sheet states no body. Callers that hold no prepared cast
    /// (unit fixtures, the geometry-debug hurtboxes) size by it through
    /// [`Self::new`].
    pub fn resolve_sheet_body(&mut self, sprite_content: &ambition_sprite_sheet::SpriteContent, boss_catalog: &super::BossCatalog) {
        let Some((metrics, body)) = crate::ecs::boss_sprite_metrics_from_registry(
            boss_catalog,
            self.as_ref(),
            ambition_sprite_sheet::shared_baked_sheet_registry(&sprite_content),
        ) else {
            return;
        };
        self.status.sprite_metrics = Some(metrics);
        if let Some(body) = body {
            self.kin.canonical_size = body;
        }
    }

    pub fn as_mut(&mut self) -> BossMut<'_> {
        BossMut {
            kin: &mut self.kin,
            config: &mut self.config,
            status: &mut self.status,
            unmirrored: false,
        }
    }

    pub fn as_ref(&self) -> BossRef<'_> {
        BossRef {
            kin: &self.kin,
            config: &self.config,
            status: &self.status,
            // A scratch aggregate spawns no `Unmirrored`: only a live boss
            // that was given one declares it.
            unmirrored: false,
        }
    }

    /// The authoritative components as a spawnable Bundle (incl. the body's
    /// `BodyHealth` HP authority).
    pub fn into_components(
        self,
    ) -> (
        BodyKinematics,
        BossConfig,
        BossEncounter,
        ambition_characters::actor::BodyHealth,
    ) {
        (self.kin, self.config, self.status, self.health)
    }
}

/// Whether this boss placement is recorded `Cleared` in the save.
///
/// "Cleared" is keyed by the boss's unique placement id (`config.id`), not
/// the archetype, so the same archetype at another placement is not marked
/// defeated. This is the predicate for the ECS road (everything holding a
/// `BossConfig`: `update_boss_encounters` and the cut-rope victory NPC in
/// `victory.rs`). It delegates to [`placement_is_cleared`], which
/// construction asks before a `BossConfig` exists, so they agree.
///
/// It is not the only reading of the fact. The authored-condition road
/// (`conditions::cleared`, Yarn's `boss.cleared(...)`) reads the state
/// directly because it must explain why a false answer is false (`Untouched`
/// and `Failed` give different `WhyNot` text). Both read one authority:
/// `save.data().boss(id)`.
pub fn boss_is_cleared(
    save: &ambition_persistence::save::AmbitionGameSave,
    config: &BossConfig,
) -> bool {
    placement_is_cleared(save.data(), &config.id)
}

/// The same predicate before a `BossConfig` exists, for code that decides how
/// to build a placement (a construction commit, a programmatic spawn) and has
/// only its id.
pub fn placement_is_cleared(
    save: &ambition_persistence::save_data::AmbitionGameSaveData,
    placement_id: &str,
) -> bool {
    save.boss_is_cleared(placement_id)
}

/// Which boss placements the save records Cleared, as a system parameter, so
/// a spawner that must not name the save can still build a cleared placement
/// defeated.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ClearedBossPlacements<'w> {
    save: bevy::prelude::Res<'w, ambition_persistence::save::AmbitionGameSave>,
}

impl ClearedBossPlacements<'_> {
    pub fn is_cleared(&self, placement_id: &str) -> bool {
        placement_is_cleared(self.save.data(), placement_id)
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_support {
    //! Shared boss test fixtures: one definition of a test `BossEncounter` /
    //! `BossConfig`, so a new field updates every test module.
    use super::super::{ActorPhaseState, PhaseTrigger};
    use super::*;

    /// Install the empty durable save that [`ClearedBossPlacements`] reads, so
    /// a fixture with a spawner builds under the same authority as
    /// production, without naming the persistence crate.
    pub fn install_empty_save(app: &mut bevy::prelude::App) {
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    }

    /// A `(BossEncounter, BodyHealth)` pair at `hp` HP in `phase`, with
    /// entity-local `ActorPhaseState` carrying `triggers` (empty means never
    /// phases up) already set to `phase`. HP is on the shared `BodyHealth`.
    pub fn test_boss_status_with(
        hp: i32,
        phase: BossEncounterPhase,
        triggers: Vec<PhaseTrigger>,
    ) -> (BossEncounter, ambition_characters::actor::BodyHealth) {
        let mut encounter = ActorPhaseState::new(triggers);
        encounter.phase = phase;
        let mut health = ambition_characters::actor::Health::new(hp);
        health.current = hp;
        (
            BossEncounter {
                sprite_metrics: None,
                encounter: Some(encounter),
                // Test fixtures don't render; a placeholder render basis is fine.
                render_size: ae::Vec2::splat(64.0),
                guarded: false,
                health_floor: 0,
                scale: 1.0,
                stage: Default::default(),
            },
            ambition_characters::actor::BodyHealth::new(health),
        )
    }

    /// A `(BossEncounter, BodyHealth)` at `hp` HP in `phase` with no phase
    /// triggers (fights to death; the common single-phase fixture).
    pub fn test_boss_status(
        hp: i32,
        phase: BossEncounterPhase,
    ) -> (BossEncounter, ambition_characters::actor::BodyHealth) {
        test_boss_status_with(hp, phase, Vec::new())
    }

    /// A `BossConfig` whose brain `PhaseScript` and behavior profile both resolve
    /// to `script_id`'s authored profile (their real coupling), with the given
    /// placement `id` + display `name`.
    pub fn test_boss_config(
        id: impl Into<String>,
        name: impl Into<String>,
        script_id: &str,
    ) -> BossConfig {
        let catalog = super::super::test_boss_catalog();
        let name = name.into();
        let behavior = <BossBehaviorProfile as crate::behavior::BossBehaviorProfileExt>::for_authored_boss(catalog, script_id);
        BossConfig {
            id: id.into(),
            seed: BossSeed::resolved(catalog, &behavior.id, &name, 18),
            name,
            spawn: ae::Vec2::ZERO,
            practice: false,
            wakes_after: None,
            brain: ambition_entity_catalog::placements::BossBrain::PhaseScript {
                script_id: script_id.to_string(),
            },
            behavior,
        }
    }
}

/// The boss's entity-local phase state.
///
/// A cursor, because the rest of `BossEncounter` is sprite metrics derived
/// from the sheet registry, and `ActorPhaseState.triggers` is authored data.
/// The conductor's guard is in it.
impl SnapshotCursor for BossEncounter {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        match &self.encounter {
            None => put_bool(out, false),
            Some(e) => {
                put_bool(out, true);
                e.phase.encode(out);
                put_f32(out, e.phase_elapsed);
                put_f32(out, e.transition_lock);
                e.start_phase.encode(out);
            }
        }
        // The guard is fight authority too: it decides whether a hit lands.
        put_bool(out, self.guarded);
        // So is the scale: it decides the body box and every hurt volume.
        put_f32(out, self.scale);
        // And the floor: it decides whether a hit kills.
        put_i32(out, self.health_floor);
    }
}

#[cfg(test)]
mod voice_tests;
