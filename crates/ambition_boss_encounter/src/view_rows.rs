//! The bosses' rows in the core's read models: each boss's feature view, its
//! render identity and its frame. The read models are the core's
//! (`ambition_sim_view`); this domain states its own rows in the core's set
//! for them, `DomainFeatureRows`.

use ambition_combat::components::{BossPhase, DeathBeat, FeatureId};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt as _;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::camera_snapshot::FrameAlongside;
use ambition_sim_view::{
    BossFrameIndex, BossFrameView, BossRenderIndex, BossRenderView, BossStageView, DefenseCueCauses, DomainFeatureRows, FeatureView,
    HazardLaneFact, RowView, StatedFeatureViews,
};
use bevy::prelude::*;

use crate::anim::boss_anim_state_for;
use crate::{BossCatalog, BossClusterRef, BossConfig, BossEncounter, BossEncounterPhase, BossStage};

pub(crate) fn install(app: &mut App) {
    // Each read model is installed by the core's view plugin; a composition
    // without it has no reader of these rows.
    app.add_systems(
        Update,
        (
            state_boss_views.run_if(resource_exists::<StatedFeatureViews>),
            rebuild_boss_render_index.run_if(bosses_or_rows::<BossRenderIndex>),
            rebuild_boss_frame_index.run_if(bosses_or_rows::<BossFrameIndex>),
        )
            .in_set(DomainFeatureRows),
    );
    app.add_systems(
        Update,
        keep_the_boss_in_view
            .run_if(any_with_component::<BossConfig>)
            .before(ambition_sim_view::camera_snapshot::CameraObservationSet),
    );
}

/// Seconds the view stays on a boss that falls.
const VIEW_HOLDS_THE_FALL_S: f32 = 2.0;

/// Room the view keeps around a boss, past its body.
const VIEW_PAD: ae::Vec2 = ae::Vec2::new(40.0, 36.0);

/// Keep each boss in the views of the players near it, from when it wakes
/// until it has fallen, so that a blow is seen where it starts. A boss with
/// no `view_reach` is framed by its room or its conductor, and is not touched.
///
/// A boss that rides is seen with the middle of its mount, at its own height:
/// half the blows of the bossofthegame are his giant robot's, and a view of
/// the small rider alone left the robot's head past the edge of the picture.
/// Not the whole mount: the robot stands far under the stage, and a view of
/// all of it made the player a speck.
fn keep_the_boss_in_view(
    mut commands: Commands,
    bosses: Query<(
        Entity,
        &BossConfig,
        &BossEncounter,
        &ae::BodyKinematics,
        Option<&ambition_mount::RidingOn>,
        Option<&FrameAlongside>,
    )>,
    mounts: Query<&ae::BodyKinematics>,
) {
    for (entity, config, status, kin, riding, framed) in &bosses {
        let reach = config.behavior.view_reach;
        if reach <= 0.0 {
            continue;
        }
        let shown = !config.seed.encounter.escort
            && match status.encounter_phase() {
                BossEncounterPhase::Dormant => false,
                // A corpse the room was built with has no fall to watch.
                BossEncounterPhase::Death => status
                    .encounter
                    .as_ref()
                    .is_some_and(|state| state.phase_elapsed > 0.0 && state.phase_elapsed < VIEW_HOLDS_THE_FALL_S),
                _ => true,
            };
        let mount = riding.and_then(|riding| mounts.get(riding.mount).ok());
        let want = shown.then(|| FrameAlongside {
            pad: VIEW_PAD,
            region: mount.map(|mount| {
                let rider = kin.aabb();
                let middle = mount.size().x * 0.25;
                ae::Aabb {
                    min: ae::Vec2::new(rider.min.x.min(mount.pos.x - middle), rider.min.y) - VIEW_PAD,
                    max: ae::Vec2::new(rider.max.x.max(mount.pos.x + middle), rider.max.y) + VIEW_PAD,
                }
            }),
            ..FrameAlongside::body(None, reach)
        });
        match (want, framed) {
            (Some(want), have) if have != Some(&want) => {
                commands.entity(entity).try_insert(want);
            }
            (None, Some(_)) => {
                commands.entity(entity).try_remove::<FrameAlongside>();
            }
            _ => {}
        }
    }
}

/// A boss view is rebuilt while a boss exists or the view still holds rows,
/// so a room with no boss runs nothing for it and the view is empty.
fn bosses_or_rows<V: RowView>(bosses: Query<(), With<BossConfig>>, view: Option<Res<V>>) -> bool {
    view.is_some_and(|view| !bosses.is_empty() || view.has_rows())
}

/// State each boss's row for this frame's feature view index. A boss is an
/// actor; the actor family would also match it, and the stated row wins.
#[allow(clippy::type_complexity)]
fn state_boss_views(
    mut stated: ResMut<StatedFeatureViews>,
    live: LiveRooms,
    bosses: Query<
        (
            Entity,
            BossClusterRef,
            &ambition_characters::brain::BossAttackState,
            // Presentation reads alive and hit-flash from the body's combat,
            // the component every body exposes.
            &ambition_characters::actor::BodyCombat,
            Option<&ambition_characters::actor::BodyHealth>,
            Option<&DeathBeat>,
            Option<&BossPhase>,
            Option<&ae::DepthPlane>,
        ),
        With<FeatureId>,
    >,
) {
    for (entity, feature, attack_state, combat, health, death_anim, phase, plane) in &bosses {
        let boss = feature.as_boss_ref();
        // pos / size still come from `BossRuntime` until the boss body migrates
        // to `CenteredAabb`.
        // §A1: a boss's liveness is its `BodyHealth`, never a mirror.
        let boss_alive = health.is_some_and(|h| h.alive());
        let visible = boss_alive
            || death_anim.is_some_and(|d| d.visible(false))
            || phase.is_some_and(|p| p.is_active());
        stated.state(
            entity,
            FeatureView {
                pos: boss.kin.pos,
                size: boss.render_size(),
                kind: FeatureVisualKind::Actor,
                visible,
                // A boss has no trapdoor: nothing puts one under the stage.
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
                capture_roll: 0.0,
            line_anchor: None,
            limb_host: None,
            // A boss that waits behind a stage door is in the backdrop plane.
            depth_plane: plane.copied().unwrap_or_default(),
                // Hit-flash reads the shared combat mirror; telegraph /
                // active windows read `BossAttackState` (the move-derived
                // source of truth, already a component).
                flash: combat.hit_flash > 0.0
                    || attack_state.telegraph_profile.is_some()
                    || attack_state.active_profile.is_some(),
                breakable_state: None,
                chest_opened: false,
                // A boss in its encounter is definitionally a combatant.
                fighting: true,
                switch_on: false,
                material: boss.kin.material,
                alive: boss_alive && !phase.is_some_and(|p| p.is_defeated()),
                // A boss corpse must not read as a lit silhouette — death
                // rows are authored sprites (the old render-side rule).
                hit_flash_secs: if boss_alive { combat.hit_flash } else { 0.0 },
                // A boss carries no guard, so it never catches a parry.
                parry_flash_secs: 0.0,
                hp_current: health.map_or(0, |h| h.current()),
                hp_max: health.map_or(0, |h| h.max()),
                crack_origin: None,
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: DefenseCueCauses::NONE,
                // Its frame is drawn where its body puts it: off the body's
                // centre when the sheet's body is off the frame's.
                sprite_offset: {
                    let offset = boss.frame_center() - boss.kin.pos;
                    (offset != ae::Vec2::ZERO).then_some(offset)
                },
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
}

/// What a boss stages, with its name card: its conductor's, or the encounter's
/// own beat ([`crate::BossNameCardCue`]), whichever has come in further. A boss with no conductor stages only its card.
fn staged_with_its_card(config: &BossConfig, status: &BossEncounter) -> BossStage {
    let encounter = &config.seed.encounter;
    let own = status
        .encounter
        .as_ref()
        .map_or(0.0, |phases| encounter.name_card.card(encounter.intro_seconds, phases));
    let mut stage = status.stage;
    stage.card = stage.card.max(own);
    stage
}

/// Rebuild [`BossRenderIndex`] from the live boss clusters before drawing.
pub fn rebuild_boss_render_index(
    mut index: ResMut<BossRenderIndex>,
    bosses: Query<(Entity, &FeatureId, BossClusterRef)>,
    rooms: LiveRooms,
) {
    index.begin_rebuild();
    for (entity, id, boss) in &bosses {
        let room = rooms.of(entity);
        let phase = boss.status.encounter_phase();
        let awake = phase != BossEncounterPhase::Dormant;
        // An escort is never the fight (`BossEncounterSpec::escort`), and a
        // beaten boss is not fought (a yielded one lives, at full health).
        let escort = boss.config.seed.encounter.escort;
        let fighting = awake
            && !matches!(phase, BossEncounterPhase::Intro | BossEncounterPhase::Death)
            && !escort;
        // Its title card has been given: it is awake and past its intro.
        let introduced = awake && phase != BossEncounterPhase::Intro;
        let finish = crate::finish::finish_of(boss.config, boss.status);
        let stage = staged_with_its_card(boss.config, boss.status);
        let stage = BossStageView { lit: stage.lit, flash: stage.flash, card: stage.card };
        let behavior = &boss.config.behavior;
        let elapsed = boss.status.encounter.as_ref().and_then(|phases| {
            phases.seconds_since_wake(boss.config.seed.encounter.intro_seconds)
        });
        let title = behavior.title_reveal.as_ref()
            .filter(|reveal| elapsed.is_none_or(|time| time < reveal.seconds_after_wake))
            .map(|reveal| reveal.lead.as_str())
            .or(behavior.title.as_deref());
        let fresh = |view: &BossRenderView| {
            view.name == boss.config.name
                && view.behavior_id == boss.config.behavior.id
                && view.title.as_deref() == title
                && view.stage == stage
                && view.awake == awake
                && view.fighting == fighting
                && view.introduced == introduced
                && view.finish == finish
        };
        index.refresh(id.as_str(), room, fresh, || BossRenderView {
            room,
            name: boss.config.name.clone(),
            behavior_id: boss.config.behavior.id.clone(),
            title: title.map(str::to_owned),
            stage,
            awake,
            fighting,
            introduced,
            finish,
        });
    }
    index.end_rebuild();
}

/// Rebuild [`BossFrameIndex`]: each boss's animation, bounds and hazard lane.
pub fn rebuild_boss_frame_index(
    mut index: ResMut<BossFrameIndex>,
    // The row each attack plays is authored data in the boss catalog.
    // REQUIRED, not optional: `engine.character-authority-is-app-local`
    // forbids an optional boss authority and a substituted empty catalog.
    catalog: Res<BossCatalog>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bosses: Query<(
        bevy::prelude::Entity,
        &FeatureId,
        BossClusterRef,
        &ambition_characters::actor::BodyHealth,
        &ambition_characters::actor::BodyCombat,
        &ambition_characters::brain::BossAttackState,
        &ambition_characters::brain::Brain,
        // The SIM-owned draw cursor. `Option` so a boss fixture spawned without the anim cursor
        // still lands in the index (it just draws Rest frame 0).
        Option<&ambition_sprite_sheet::boss::BossAnimFrame>,
        Option<&ambition_sprite_sheet::character::PinnedRow>,
        Option<&ambition_combat::components::DeathBeat>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        bevy::prelude::Has<ambition_combat::body_rig::BodyRig>,
    )>,
) {
    use ambition_sprite_sheet::boss::BossAnim;
    use ambition_characters::brain::BossAttackProfile;
    index.begin_rebuild();
    for (entity, id, feature, health, combat, attack_state, brain, anim_frame, pinned, death_beat, frame, posed_by_rig) in &bosses {
        let boss = feature.as_boss_ref();
        let anim = boss_anim_state_for(&catalog, boss, health.alive(), attack_state, brain);
        let (cursor_anim, cursor_frame) = anim_frame
            .map(|f| (f.current, f.frame))
            .unwrap_or((BossAnim::Rest, 0));
        // Hazard-column lane: live only while an ALIVE boss telegraphs or
        // strikes `hazard_column`; the rect reuses the damage volume math.
        let in_telegraph = matches!(
            &attack_state.telegraph_profile,
            Some(p) if p.move_id() == "hazard_column"
        );
        let in_strike = matches!(
            &attack_state.active_profile,
            Some(p) if p.move_id() == "hazard_column"
        );
        let hazard_lane = if health.alive() && (in_telegraph || in_strike) {
            let boss = feature.as_boss_ref();
            crate::attack_geometry::volumes_for_profile(
                &BossAttackProfile::Strike("hazard_column".to_string()),
                boss.kin.pos,
                boss.combat_size(),
                &boss.config.behavior,
            )
            .pop()
            .map(|volume| HazardLaneFact {
                striking: in_strike,
                progress: (attack_state.telegraph_elapsed
                    / (attack_state.telegraph_elapsed + attack_state.telegraph_remaining).max(0.001))
                    .clamp(0.0, 1.0),
                center: volume.center(),
                size: volume.half_size() * 2.0,
            })
        } else {
            None
        };
        let boss = feature.as_boss_ref();
        index.insert(
            id.as_str(),
            BossFrameView {
                room: rooms.of(entity),
                anim,
                opacity: death_beat.map_or(1.0, |beat| beat.opacity()),
                pinned: pinned.filter(|pin| pin.is_pinned() || pin.has_layer()).cloned(),
                cursor_anim,
                cursor_frame,
                cursor_frame_phase: anim_frame.map_or(0.0, |f| f.frame_phase()),
                hit_flash_secs: if health.alive() {
                    combat.hit_flash
                } else {
                    0.0
                },
                posed_by_rig,
                aabb: boss.aabb(),
                hazard_lane,
                gravity_dir: frame.map_or(ae::DEFAULT_GRAVITY_DIR, |f| f.down()),
            },
        );
    }
    index.end_rebuild();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat::components::FeatureName;
    use ambition_platformer2d_core::CenteredAabb;
    use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
    use ambition_sim_view::{rebuild_feature_view_index, FeatureViewIndex};

    /// A boss also matches the actor family, which would give it an
    /// invisible generic-actor row (its `ActorConfig` is absent) and draw the
    /// fallback sprite instead of its sheet. The boss's stated row wins.
    #[test]
    fn a_boss_keeps_its_own_visible_row_over_the_actor_family() {
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let boss_body = ae::Aabb::new(ae::Vec2::new(500.0, 500.0), ae::Vec2::new(80.0, 120.0));
        let boss = crate::BossClusterScratch::new(
            &sprite_content,
            crate::test_boss_catalog(),
            "gnu_ton_rider",
            "GNU-ton",
            boss_body,
            ambition_entity_catalog::placements::BossBrain::Dormant,
        );
        let (identity, disposition) = crate::ecs::boss_component_snapshot(boss.as_ref());
        let mut app = App::new();
        app.init_resource::<FeatureViewIndex>()
            .init_resource::<StatedFeatureViews>()
            .init_resource::<ambition_persistence::save::AmbitionGameSave>()
            .add_systems(Update, (state_boss_views, rebuild_feature_view_index).chain());
        app.world_mut().spawn((
            FeatureSimEntity,
            FeatureId::new("gnu_ton_rider"),
            FeatureName::new("GNU-ton"),
            CenteredAabb::from_aabb(boss_body),
            boss.into_components(),
            ambition_characters::brain::BossAttackState::default(),
            (identity, disposition, ambition_characters::actor::BodyCombat::default()),
        ));
        app.update();
        let view = *app.world().resource::<FeatureViewIndex>().get("gnu_ton_rider").expect("the boss has a row");
        assert_eq!(view.kind, FeatureVisualKind::Actor, "a boss is an actor like every other");
        assert!(view.visible, "a live boss's own row is visible");
    }
}
