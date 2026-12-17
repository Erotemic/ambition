//! `FeatureViewIndex` resource and the per-frame rebuild pass.
//!
//! Presentation systems consult this read-model for sprite swaps, debug overlays,
//! and HUD readouts instead of re-scanning every feature family per visual.

use ambition_platformer2d_core as ae;
use bevy::ecs::query::AnyOf;
use bevy::prelude::{Component, Entity, Query, Res, ResMut, Resource, With, Without};

use crate::anim_index::ActorSpriteBody;
use crate::live_room_rows::{LiveRoomRow, LiveRoomRows};
use ambition_combat::components::ActorDisposition;
use ambition_combat::components::ActorIdentity;
use ambition_combat::components::ActorRenderSize;
use ambition_combat::components::DeathBeat;
use ambition_combat::components::BossPhase;
#[cfg(feature = "simulation")]
use ambition_breakables::BreakableFeature;
use ambition_world_items::containers::ChestFeature;
use ambition_platformer2d_items::pickups::Collected;
use ambition_combat::components::FeatureId;
use ambition_world_items::containers::Opened;
use ambition_platformer2d_items::pickups::PickupFeature;
use ambition_platformer2d_interaction::switches::SwitchFeature;
use ambition_combat::hazard_runtime::HazardFeature;
use ambition_platformer2d_core::CenteredAabb;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::{FeatureSimEntity, LiveRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// The stable identity of a body order block and one seat in it.
/// A body uses seat 0 of its own block. An active rider uses seat 1 of its mount.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct OrderBlock {
    pub body: Option<u64>,
    pub seat: u8,
}

impl OrderBlock {
    pub fn from_identity(identity: &str, seat: u8) -> Self {
        Self { body: Some(ae::sim_random::sim_salt_for_name(identity)), seat }
    }
}

/// One feature's per-frame render snapshot — THE read-model row of [`FeatureViewIndex`].
#[derive(Clone, Copy, Debug)]
pub struct FeatureView {
    /// Its order block among the bodies of its plane ([`OrderBlock`]).
    pub order: OrderBlock,
    pub pos: ae::Vec2,
    pub size: ae::Vec2,
    pub kind: FeatureVisualKind,
    pub visible: bool,
    /// This body is UNDER THE STAGE — absent rather than merely undrawn.
    ///
    /// ⛔ NOT THE SAME FACT AS `!visible`, and conflating them is why this field
    /// exists. A dead hostile is invisible too, and a trapdoor must not open over
    /// a corpse; the door is drawn for a body that is COMING BACK.
    pub submerged: bool,
    /// WHERE THE WIRE THIS BODY IS HANGING FROM COMES DOWN FROM, in world
    /// space, or `None` for a body not on one.
    ///
    /// ⭐⭐ ON THE ACTOR ROAD BECAUSE THAT IS THE ROAD A MATCH FIGHTER TAKES.
    /// The same fact is on `BodyPoseView` for the exploration player, and the
    /// pair is the whole lesson of the trapdoor: `PlayerVisual` is inserted in
    /// exactly ONE place in the engine, so a presentation rule stated only there
    /// is a rule that never fires in a versus match. Every one of the Trap's
    /// tests spawned a `PlayerVisual`, so none of them could fail.
    ///
    /// ⛔ THE ANCHOR, NOT A FLAG — see `BodyMotionFacts::wire_anchor`. A renderer
    /// needs the point to draw a rope to, and a bool would make it re-derive one
    /// out of tuning it must not read.
    pub wire_anchor: Option<ae::Vec2>,
    /// WHERE A LIVE GRAB IS REACHING TO, in world space — the twin of
    /// `BodyPoseView::grab_reach`, and present here for the reason the anchor
    /// above it is: a match fighter takes THIS road, and a presentation rule
    /// stated only on the player road never fires in a versus match.
    pub grab_reach: Option<ae::Vec2>,
    /// A POINT THIS BODY IS LINED TO, in world space — a ledge tether's latched
    /// anchor today. The twin of `BodyPoseView::line_anchor`, here for the same
    /// reason `grab_reach` above it is: a match fighter takes THIS road, and a
    /// presentation rule stated only on the player road never fires in a versus
    /// match.
    ///
    /// ⭐ PROJECTED FROM `BodyLineAnchor`, an ENGINE component whose lifetime a
    /// ruleset owns (a module, through `ambition.feedback.body_line`), so this
    /// read model never learns what a tether is. A
    /// third line mechanic publishes the same fact and needs no change here.
    pub line_anchor: Option<ae::Vec2>,
    /// A LIMB's bond to its host, in world space: where the bond starts. That
    /// is the point on the host's body it hangs from (a gnu's fist to the
    /// gnu), or the point a game names on the limb (`LimbBondStart`). Not a
    /// line the limb is pulled along — `line_anchor` is that — but a relation
    /// presentation may draw (the fists' ethereal trail). Projected from
    /// `Limb::of`.
    pub limb_host: Option<ae::Vec2>,
    /// The depth plane the body stands in (`ae::DepthPlane`). A body behind the
    /// playable plane draws behind the bodies in it: the giant gnu under the
    /// scholar standing on its shoulders.
    pub depth_plane: ae::DepthPlane,
    pub flash: bool,
    /// For `FeatureVisualKind::Breakable`: the current authored breakable
    /// state, so presentation can select intact/cracked/broken art without
    /// querying live ECS feature components. `None` for every other kind.
    pub breakable_state: Option<ambition_interaction::BreakableState>,
    /// For `FeatureVisualKind::Chest`: true once the chest has been opened.
    /// Ignored for every other kind.
    pub chest_opened: bool,
    /// For `FeatureVisualKind::Actor`: true when the actor is in the FIGHTING
    /// state (a fact about the actor itself — NOT "hostile to the player";
    /// relativity principle). A STATE flag exactly like `flash`: a provoked NPC
    /// enters it, an at-rest enemy hasn't engaged yet. Stamped at the rebuild
    /// site from the disposition signal until the fighting-state machinery moves
    /// onto a `FightingAble` capability component. Ignored for non-actor kinds.
    pub fighting: bool,
    /// For `FeatureVisualKind::Switch`: true when the switch reads as
    /// "on" (encounter cleared / reset path armed). Renders green when
    /// true, red when false. Ignored for other kinds.
    pub switch_on: bool,
    /// Physical material axes and scale in the current room chart.
    pub material: ae::frame::BodyMaterial,
    /// Presentation (nameplates, debug bars) reads THIS, never the live clusters.
    pub alive: bool,
    /// Seconds remaining on the damage flash (actors + live bosses; `0.0`
    /// for everything else, including a boss corpse — death rows are
    /// authored sprites and must not read as a lit silhouette).
    pub hit_flash_secs: f32,
    /// Seconds left on this body's PARRY CATCH — a parry that actually caught a
    /// strike, not a parry window standing open.
    ///
    /// `0.0` almost always; positive for a short beat starting on the tick a
    /// perfect shield turned a strike away, whether the strike was a swing or a
    /// shot. Armed by `BodyShieldState::catch_parry` at the two seams that
    /// resolve a parry, so one fact covers both routes.
    ///
    /// ⛔ never `BodyShieldState::parrying()`, which answers whether the WINDOW
    /// is open and is therefore true of every raised guard for a few ticks —
    /// a cue driven off that one fires on every shield raise.
    pub parry_flash_secs: f32,
    /// Health facts for the kinds that carry a pool (actors, bosses,
    /// breakables); `0/0` elsewhere. Debug overlays read these by id.
    pub hp_current: i32,
    pub hp_max: i32,
    pub crack_origin: Option<ae::Vec2>,
    /// Actor rows only: the sandbag/training-dummy depiction flag the debug
    /// health overlay colors by.
    pub training_dummy: bool,
    /// Actor rows only: its move's armor window is open
    /// (`MovePlayback::armor_now`), so a hit lands its damage and not its
    /// launch. Drawn as the armor sheen, so a heavy move's armor is seen.
    pub armored: bool,
    /// HOW HARD the hit currently freezing this body was, `0..=1`, and `0.0`
    /// when no hitlag is running.
    ///
    /// Resolved by `ambition_platformer2d_core::hit_response::hit_strength_fraction`
    /// from the hitlag the hit already set — the same quantity camera shake
    /// reads. `0.0` for every feature that is not a body.
    pub hit_strength: f32,
    /// This body CANNOT BE STRUCK right now — the presentation half of
    /// `ambition_combat::util::body_vulnerable`, resolved at this one site so
    /// no renderer ever re-derives hit eligibility from a pose or a move name.
    ///
    /// Covers every body-generic grant at once because the damage rule does:
    /// dodge / spot dodge / air dodge, tech and getup, the ledge grab's earned
    /// intangibility, the timed untouchable a respawn hands out, and the
    /// i-frames a hit leaves behind. `false` for every feature that is not a
    /// body.
    pub unhittable: bool,
    /// WHY the canonical damage gate is closed, preserved as semantic
    /// presentation vocabulary. A route can opt individual causes into shared
    /// effects without the read-model growing `unhittable_beyond_*` fields.
    pub defense_cues: crate::DefenseCueCauses,
    /// `Some`  this body PUBLISHES where its sprite quad goes relative to
    /// `pos` (see `ActorSpriteOffset`), and that placement is authoritative:
    /// the renderer centres the quad and shifts it by this, instead of using
    /// the sheet's one static feet anchor. The two are alternatives, never
    /// summed — a per-pose placement already accounts for the feet.
    ///
    /// `None` (every other feature, and every actor that doesn't opt in)  the
    /// legacy placement, unchanged.
    pub sprite_offset: Option<ae::Vec2>,
    /// The live room of the feature this row is of (`LiveRooms::of`): its
    /// `InRoomInstance` stamp, or, for an unstamped feature, the sole live
    /// room. A reader that has no visual of the feature yet (a stand-in, a
    /// debug box) places it by this room's geometry. `None` when the room
    /// cannot be told.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// Per-frame snapshot of each feature occurrence.
#[derive(Resource, Default, Clone, Debug)]
pub struct FeatureViewIndex {
    rows: LiveRoomRows<PublishedFeature>,
}

#[derive(Clone, Debug)]
struct PublishedFeature {
    source: Option<Entity>,
    view: FeatureView,
}

impl LiveRoomRow for PublishedFeature {
    fn room(&self) -> Option<LiveRoomInstance> {
        self.view.room
    }
}

impl FeatureViewIndex {
    /// Return the sole occurrence of this identity.
    pub fn get(&self, id: &str) -> Option<&FeatureView> {
        self.rows.get(id).map(|row| &row.view)
    }

    /// Read this identity in its exact live room.
    pub fn get_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<&FeatureView> {
        self.rows.get_in(id, room).map(|row| &row.view)
    }

    /// The live entity that supplied the feature's current visual facts.
    pub fn source_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<Entity> {
        self.rows.get_in(id, room)?.source
    }

    /// Read every feature occurrence.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &FeatureView)> {
        self.rows.iter().map(|(id, row)| (id, &row.view))
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Build a new index from explicit rows.
    pub fn from_rows(entries: impl IntoIterator<Item = (String, FeatureView)>) -> Self {
        let mut index = Self::default();
        for (id, view) in entries {
            index.rows.insert(&id, PublishedFeature { source: None, view });
        }
        index
    }

    fn begin_rebuild(&mut self) {
        self.rows.begin_rebuild();
    }

    fn end_rebuild(&mut self) {
        self.rows.end_rebuild();
    }

    /// Keep the first write for each occurrence to preserve family priority.
    fn insert_if_absent(&mut self, id: &str, source: Option<Entity>, view: FeatureView) {
        self.rows.insert_first(id, PublishedFeature { source, view });
    }
}

/// The cuts each severable source (a sign) stands after, by live room and
/// feature id: each cut a point on its line and the unit normal toward the
/// side that stays, in room coordinates. Only a standing source with cuts has
/// a row (`ambition_vfx::sever`).
#[derive(bevy::prelude::Resource, Default, Debug)]
pub struct SeverCutsView(
    pub std::collections::HashMap<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, String), Vec<[ae::Vec2; 2]>>,
);

impl SeverCutsView {
    pub fn get_in(
        &self, id: &str, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<&[[ae::Vec2; 2]]> {
        self.0.get(&(room, id.to_owned())).map(Vec::as_slice)
    }
}

/// Rebuild [`SeverCutsView`] from the standing breakables that carry cuts.
#[cfg(feature = "simulation")]
pub fn rebuild_sever_cuts_view(
    mut view: bevy::prelude::ResMut<SeverCutsView>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    breakables: Query<(Entity, &FeatureId, &BreakableFeature)>,
) {
    view.0.clear();
    for (entity, id, breakable) in &breakables {
        let cuts = breakable.sever_cuts();
        if breakable.broken() || cuts.is_empty() {
            continue;
        }
        view.0.insert((live.of(entity), id.as_str().to_owned()), cuts.lines().map(|line| [line.point, line.keep]).collect());
    }
}

/// Rebuild [`FeatureViewIndex`] from the current ECS feature state.
///
/// One linear pass per feature family per frame, populating the cache
/// presentation systems then read by id. Replaces the
/// per-FeatureVisual × seven-family linear scan the old
/// `ecs_feature_view` performed.
pub fn rebuild_feature_view_index(
    mut index: ResMut<FeatureViewIndex>,
    // The reference the hitlag law scales from, so the published strength is a
    // fraction rather than a raw freeze presentation would have to interpret.
    feel: Option<Res<ambition_combat::feel::FeelTuning>>,
    // The room's hitlag law, for the strength reference (see `pose_view`).
    rules: ambition_combat::rules::CombatTuningOf,
    // Which live room each feature is in, for the row's `room`.
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    pickups: Query<(Entity, &FeatureId, &CenteredAabb, Option<&Collected>), With<PickupFeature>>,
    chests: Query<(Entity, &FeatureId, &CenteredAabb, Option<&Opened>), With<ChestFeature>>,
    #[cfg(feature = "simulation")]
    breakables: Query<(Entity, &FeatureId, &CenteredAabb, &BreakableFeature)>,
    // A switch shows its value as its room reads it: the room's own held
    // write where rooms rewind alone (CW3), or the save's.
    (save, held_save): (
        Res<ambition_persistence::save::AmbitionGameSave>,
        ambition_platformer2d_shared_tangle::lifecycle::HeldSaveView,
    ),
    switches: Query<(Entity, &FeatureId, &CenteredAabb, &SwitchFeature)>,
    actors: Query<
        (
            &FeatureId,
            &CenteredAabb,
            &ActorDisposition,
            Option<&ambition_characters::actor::BodyCombat>,
            Option<&ambition_characters::actor::BodyHealth>,
            // With the playback, it gives the swing (`melee_swing_of`).
            Option<&ambition_combat::moveset::ActorMoveset>,
            // The two clusters the damage rule reads that this pass did not
            // already hold: the evade window and the guard.
            Option<&ae::BodyMotionFacts>,
            Option<&ambition_platformer2d_core::BodyShieldState>,
            &ae::BodyKinematics,
            // Sheet-authored quad placement, for a body whose art does not sit
            // centred in its frame. Absent for every ordinary actor.
            Option<&ambition_combat::components::ActorSpriteOffset>,
            bevy::prelude::Has<ambition_combat::stocks::RespawnGrace>,
            // WHETHER THIS BODY IS ON THE STAGE AT ALL. A submerged fighter is
            // absent, and this row is the ONE authority for whether an actor is
            // drawn — the same field that already hides a dead one.
            Option<&ambition_platformer2d_core::BodyModeState>,
            // THE MOVE THIS BODY IS PLAYING, read for one thing: where a live
            // grab is reaching. It carries its own locked facing, which is why
            // this needs no body facing beside it.
            // ⛔ NESTED, because a bevy `Query` tuple stops at sixteen and this
            // one is at the ceiling. Grouping the two move-adjacent reads keeps
            // the addition honest rather than dropping a fact to make room.
            (
                Option<&ambition_combat::moveset::MovePlayback>,
                Option<&ambition_platformer2d_core::BodyLineAnchor>,
                // A limb's host, for the bond `limb_host` projects, and where a
                // game says the bond starts instead.
                Option<&ambition_characters::actor::Limb>,
                Option<&ambition_characters::actor::LimbBondStart>,
                Option<&ae::DepthPlane>,
                // The body, for the live room it is in.
                Entity,
                // A fighter knocked out past the blast envelope is not drawn
                // while it waits to come back.
                bevy::prelude::Has<ambition_combat::stocks::KnockedOutOfTheWorld>,
                // How long a dead body stays drawn: its death row, and its corpse.
                Option<&DeathBeat>,
                // The mount it sits, while the relation is active (`Mounted`;
                // `RidingOn` outlives the mount's death): its order block.
                Option<&ambition_mount::RidingOn>,
                bevy::prelude::Has<ambition_mount::Mounted>,
                Option<&ambition_sprite_sheet::character::PinnedRow>,
            ),
        ),
        // Bosses carry the shared actor read-models (`ActorDisposition` etc., written at
        // construction) but are their OWN feature family below. Without this
        // exclusion a boss matches here too and — because the actor family is inserted before the
        // boss family (first-wins priority) — it gets classified as an invisible generic `Actor`
        // (its `ActorStatus`/`ActorConfig` are absent), shadowing the boss view → the boss renders
        // as the generic fallback sprite instead of its sheet.
        Without<ambition_boss_encounter::BossConfig>,
    >,
    hazards: Query<(Entity, &FeatureId, &CenteredAabb, &HazardFeature)>,
    bosses: Query<(
        Entity,
        &FeatureId,
        ambition_boss_encounter::BossClusterRef,
        &ambition_characters::brain::BossAttackState,
        // Presentation reads alive / hit-flash from here instead of the BossRuntime fields, the
        // same component enemies/NPCs expose.
        &ambition_characters::actor::BodyCombat,
        Option<&ambition_characters::actor::BodyHealth>,
        Option<&DeathBeat>,
        Option<&BossPhase>,
        Option<&ae::DepthPlane>,
    )>,
    // Any body's kinematics: a limb's host, for where its bond meets it.
    hosts: Query<&ae::BodyKinematics, Without<ambition_characters::actor::Limb>>,
    body_ids: Query<AnyOf<(&SimId, &FeatureId)>>,
) {
    index.begin_rebuild();
    // No feel tuning means no hitlag law to measure against: every body reports
    // no strength rather than a number derived from a reference nobody set.
    let hitlag_reference = feel.as_deref().map_or(0.0, |feel| feel.hitlag_time);
    let default_shield = ae::BodyShieldState::default();
    let default_combat = ambition_characters::actor::BodyCombat::default();
    for (entity, id, aabb, collected) in &pickups {
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: aabb.center,
                size: aabb.size(),
                kind: FeatureVisualKind::Pickup,
                visible: collected.is_none(),
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
                flash: false,
                breakable_state: None,
                chest_opened: false,
                fighting: false,
                switch_on: false,
                material: Default::default(),
                alive: true,
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: 0,
                hp_max: 0,
                crack_origin: None,
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: crate::DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
    for (entity, id, aabb, opened) in &chests {
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: aabb.center,
                size: aabb.size(),
                kind: FeatureVisualKind::Chest,
                visible: true,
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
                flash: opened.is_some(),
                breakable_state: None,
                chest_opened: opened.is_some(),
                fighting: false,
                switch_on: false,
                material: Default::default(),
                alive: true,
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: 0,
                hp_max: 0,
                crack_origin: None,
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: crate::DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
    #[cfg(feature = "simulation")]
    for (entity, id, aabb, breakable) in &breakables {
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: aabb.center,
                size: aabb.size(),
                kind: FeatureVisualKind::Breakable,
                visible: !breakable.broken(),
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
                flash: breakable.state().state == ambition_interaction::BreakableState::Cracking,
                breakable_state: Some(breakable.state().state),
                chest_opened: false,
                fighting: false,
                switch_on: false,
                material: Default::default(),
                alive: !breakable.broken(),
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: breakable.state().health.current,
                hp_max: breakable.state().health.max,
                crack_origin: breakable.crack_origin(),
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: crate::DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
    for (entity, id, aabb, switch) in &switches {
        let action = ambition_platformer2d_interaction::switches::SwitchAction::parse(&switch.activation.action);
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: aabb.center,
                size: aabb.size(),
                kind: FeatureVisualKind::Switch,
                visible: action.draws_a_switch(),
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
                flash: false,
                breakable_state: None,
                chest_opened: false,
                fighting: false,
                // A boss-life switch shows the boss's life (it stores none);
                // every other switch shows its own persisted state.
                switch_on: match action {
                    ambition_platformer2d_interaction::switches::SwitchAction::BossLife => {
                        let target = &switch.activation.target_encounter;
                        !target.is_empty()
                            && !held_save.read_in(
                                live.of(entity),
                                &ambition_platformer2d_shared_tangle::lifecycle::SaveBit::BossCleared {
                                    placement: target.clone(),
                                    defeat_quest: None,
                                },
                                save.data().boss_is_cleared(target),
                            )
                    }
                    _ => held_save.read_in(
                        live.of(entity),
                        &ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Switch(switch.activation.id.clone()),
                        save.data().switch(&switch.activation.id),
                    ),
                },
                material: Default::default(),
                alive: true,
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: 0,
                hp_max: 0,
                crack_origin: None,
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: crate::DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
    for (
        id,
        aabb,
        disposition,
        combat,
        health,
        moveset,
        motion,
        shield,
        kinematics,
        sprite_offset,
        respawn_grace,
        body_mode,
        (playback, line_anchor, limb, bond_start, depth_plane, entity, out_of_the_world, death_beat, riding, mounted, pin),
    ) in &actors
    {
        // ONE actor kind. "enemy vs NPC vs training-dummy" was never a render
        // *type* — it's the actor's STATE (fighting-or-not) plus its depiction
        // (sandbag/name fallback in the sprite-upgrade system). `fighting` is a
        // STATE flag stamped from the disposition signal (interim, until it moves
        // onto a `FightingAble` component): a provoked NPC enters the fighting
        // state and its placeholder shifts to the fighting tint with no type flip.
        let hostile = disposition.is_hostile();
        let alive = health.is_some_and(|h| h.alive());
        // A dead body is drawn while its death row plays, and after that as
        // its corpse rule says (`DeathBeat`); a dead body with no beat is not
        // drawn. A live hostile actor is drawn. A peaceful actor with no health
        // (a prop of a person) is always drawn.
        let dead = health.is_some_and(|h| !h.alive());
        let shown = if dead {
            death_beat.is_some_and(|beat| beat.visible(false))
        } else {
            !hostile || alive
        };
        // ⛔⛔ AND A SUBMERGED BODY IS NOT DRAWN, whoever is driving it. This
        // line is the actor road's ONLY visibility authority, and the submerged
        // rule was missing from it — stated only in the player road's visibility sync,
        // which is `With<PlayerVisual>` and therefore never matches a match
        // fighter. `BodyMode::hides_the_body` is where the sentence lives now so
        // the two roads cannot drift apart again.
        let submerged = body_mode.is_some_and(|m| m.body_mode.hides_the_body());
        let visible = shown && !submerged && !out_of_the_world;
        let flash = combat.is_some_and(|c| c.hit_flash > 0.0)
            || (hostile
                && ambition_combat::moveset::melee_swing_of(playback, moveset)
                    .is_some_and(|a| a.is_winding_up() || a.is_active()));
        let render_size = kinematics.canonical_size;
        let invulnerable = health.map_or_else(
            ambition_characters::actor::Invulnerability::none,
            |health| health.health.invulnerable,
        );
        let shield_state = shield.unwrap_or(&default_shield);
        let combat_state = combat.unwrap_or(&default_combat);
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: aabb.center,
                size: render_size,
                kind: FeatureVisualKind::Actor,
                visible,
                submerged,
                wire_anchor: motion.and_then(|m| m.wire_anchor),
                // ⛔ THE MOVE'S OWN FACING, not a body facing this road does not
                // carry: a move locks its facing at start and places its volumes
                // with it, so the line and the box agree even mid-turn.
                line_anchor: line_anchor.map(|anchor| anchor.0),
                // Toward the limb, inside the host's body: where its trail meets it.
                limb_host: limb.and_then(|limb| hosts.get(limb.of).ok()).and_then(|host| {
                    if let Some(start) = bond_start {
                        return start.0;
                    }
                    let reach = aabb.center - host.pos;
                    Some(
                        host.pos
                            + ae::Vec2::new(
                                reach.x.clamp(-host.size().x * 0.3, host.size().x * 0.3),
                                reach.y.clamp(-host.size().y * 0.25, host.size().y * 0.25),
                            ),
                    )
                }),
                depth_plane: depth_plane.copied().unwrap_or_default(),
                grab_reach: playback.and_then(|pb| {
                    pb.live_capture_reach().map(|reach| {
                        let side = if pb.facing >= 0.0 { 1.0 } else { -1.0 };
                        aabb.center + ae::Vec2::new(reach.x * side, reach.y)
                    })
                }),
                flash,
                breakable_state: None,
                chest_opened: false,
                fighting: hostile,
                switch_on: false,
                material: kinematics.material,
                // Liveness for presentation (nameplates, debug bars), from the AUTHORITY. An actor
                // with no pool reads alive (it has nothing to die from).
                alive: !health.is_some_and(|h| !h.alive()),
                hit_flash_secs: combat.map_or(0.0, |c| c.hit_flash),
                parry_flash_secs: shield.map_or(0.0, |s| s.parry_caught_timer),
                hp_current: health.map_or(0, |h| h.current()),
                hp_max: health.map_or(0, |h| h.max()),
                crack_origin: None,
                training_dummy: combat.is_some_and(|c| c.training_dummy),
                armored: playback.is_some_and(|pb| {
                    !matches!(pb.armor_now(), ambition_characters::actor::ArmorPolicy::None)
                }),
                hit_strength: crate::defense_view::hit_strength(
                    entity,
                    combat.map_or(0.0, |c| c.hitstop_timer),
                    &rules,
                    hitlag_reference,
                ),
                // THE DAMAGE RULE ITSELF, inverted — not a second reading of
                // it. A body missing one of these clusters cannot be protected
                // by it, so the default stands in.
                unhittable: !ambition_combat::util::body_vulnerable(
                    invulnerable,
                    motion.is_some_and(|m| m.evading()),
                    shield_state,
                    combat_state,
                ),
                defense_cues: crate::defense_cue_causes(
                    invulnerable,
                    motion,
                    shield_state,
                    combat_state,
                    respawn_grace,
                ),
                sprite_offset: {
                    let offset = sprite_offset.map_or(ae::Vec2::ZERO, |o| o.0)
                        + pin.map_or(ae::Vec2::ZERO, |pin| pin.world_offset);
                    (offset != ae::Vec2::ZERO).then_some(offset)
                },
                room: live.of(entity),
                order: {
                    let (body, seat) = riding.filter(|_| mounted)
                        .map_or((entity, 0), |riding| (riding.mount, 1));
                    let identity = body_ids.get(body).ok()
                        .and_then(|(sim, feature)| sim.map(SimId::as_str).or_else(|| feature.map(FeatureId::as_str)))
                        .unwrap_or(id.as_str());
                    OrderBlock::from_identity(identity, seat)
                },
            },
        );
    }
    for (entity, id, aabb, hazard) in &hazards {
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: hazard.hazard.pos,
                size: aabb.size(),
                kind: FeatureVisualKind::Hazard,
                visible: hazard.hazard.active(),
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
                flash: false,
                breakable_state: None,
                chest_opened: false,
                fighting: false,
                switch_on: false,
                material: Default::default(),
                alive: hazard.hazard.active(),
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: 0,
                hp_max: 0,
                crack_origin: None,
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: crate::DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
    for (entity, id, feature, attack_state, combat, health, death_anim, phase, plane) in &bosses {
        let boss = feature.as_boss_ref();
        // pos / size still come from `BossRuntime` until the boss body migrates
        // to `CenteredAabb` (ecs-cleanup-plan #9).
        // §A1: a boss's liveness is its `BodyHealth`, never a mirror.
        let boss_alive = health.is_some_and(|h| h.alive());
        let visible = boss_alive
            || death_anim.is_some_and(|d| d.visible(false))
            || phase.is_some_and(|p| p.is_active());
        index.insert_if_absent(
            id.as_str(),
            Some(entity),
            FeatureView {
                pos: boss.kin.pos,
                size: boss.render_size(),
                kind: FeatureVisualKind::Actor,
                visible,
                // A boss has no trapdoor: nothing puts one under the stage.
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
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
                defense_cues: crate::DefenseCueCauses::NONE,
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
    // Sweep entries for features that despawned this frame (those not
    // re-inserted under the current generation); surviving keys are reused.
    index.end_rebuild();
}

/// Identity and size facts for one actor sprite in a live room.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorRenderView {
    pub room: Option<LiveRoomInstance>,
    pub name: String,
    /// Catalog identity used for art lookup. It is independent of the actor's
    /// display name.
    pub sprite_character_id: Option<String>,
    pub is_sandbag: bool,
    pub render_size: Option<ae::Vec2>,
    pub dream_seed: Option<f32>,
    /// Whether the body's box and quad are its worn identity's yet — the rule
    /// `BodyPoseView::geometry` states for a player body, asked of an actor.
    /// A binder must not finalize an actor's art while this is `Pending`.
    pub geometry: crate::PoseGeometry,
}

impl LiveRoomRow for ActorRenderView {
    fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub struct ActorRenderIndex {
    rows: LiveRoomRows<ActorRenderView>,
}

impl ActorRenderIndex {
    /// Build an index from explicit rows — see
    /// [`FeatureViewIndex::from_rows`] for why a read-model owes its consumers
    /// a fixture constructor.
    pub fn from_rows(entries: impl IntoIterator<Item = (String, ActorRenderView)>) -> Self {
        let mut index = Self::default();
        for (id, view) in entries {
            index.rows.insert(&id, view);
        }
        index
    }

    /// Read the sole occurrence of this ID.
    pub fn get(&self, id: &str) -> Option<&ActorRenderView> {
        self.rows.get(id)
    }

    /// Read the occurrence in this live room.
    pub fn get_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<&ActorRenderView> {
        self.rows.get_in(id, room)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn begin_rebuild(&mut self) {
        self.rows.begin_rebuild();
    }

    fn end_rebuild(&mut self) {
        self.rows.end_rebuild();
    }

    /// Allocate names only when the identity facts change.
    #[allow(clippy::too_many_arguments)]
    fn upsert(
        &mut self,
        id: &str,
        room: Option<LiveRoomInstance>,
        name: &str,
        sprite_character_id: Option<&str>,
        is_sandbag: bool,
        render_size: Option<ae::Vec2>,
        dream_seed: Option<f32>,
        geometry: crate::PoseGeometry,
    ) {
        self.rows.refresh(
            id,
            room,
            |view, _| {
                view.name == name
                    && view.sprite_character_id.as_deref() == sprite_character_id
                    && view.is_sandbag == is_sandbag
                    && view.render_size == render_size
                    && view.dream_seed == dream_seed
                    && view.geometry == geometry
            },
            || ActorRenderView {
                room,
                name: name.to_owned(),
                sprite_character_id: sprite_character_id.map(str::to_owned),
                is_sandbag,
                render_size,
                dream_seed,
                geometry,
            },
        );
    }
}

/// Join actor data and [`ActorRenderSize`] on the same entity before drawing.
pub fn rebuild_actor_render_index(
    mut index: ResMut<ActorRenderIndex>,
    actors: Query<
        (
            Entity,
            &FeatureId,
            &ActorIdentity,
            &ambition_characters::actor::BodyCombat,
            &ambition_combat::actor_tuning::ActorConfig,
            Option<&ambition_characters::actor::CharacterForm>,
            Option<&ambition_characters::actor::WornSkin>,
            Option<&ActorRenderSize>,
            Option<&ambition_platformer2d_actor_spawn::ProjectedCharacterKit>,
        ),
        ActorSpriteBody,
    >,
    // The running session's frozen cast, or the published one with no
    // session (`SessionCast`).
    registry: ambition_characters::prepared::SessionCast,
    live: LiveRooms,
) {
    index.begin_rebuild();
    let registry = registry.get();
    for (entity, id, identity, combat, config, worn, skin, render_size, granted) in &actors {
        let fitted_skin = skin.and_then(|skin| registry?.get(skin.id()))
            .is_some_and(|look| look.skin_of.is_some());
        index.upsert(
            id.as_str(),
            live.of(entity),
            &identity.name,
            // The art key: the skin the body wears, else its character.
            skin
                .map(ambition_characters::actor::WornSkin::id)
                .or_else(|| worn.map(ambition_characters::actor::CharacterForm::id)),
            combat.training_dummy,
            render_size.filter(|_| !fitted_skin).map(|s| s.0),
            config.tuning.dream_seed,
            crate::PoseGeometry::of(worn, granted, registry),
        );
    }
    index.end_rebuild();
}

/// Materialized per-boss identity the renderer needs to resolve a boss's
/// spritesheet, keyed by [`FeatureId`]: its display name and behavior id (the
/// two feed the boss-sheet lookup + the GNU-ton split-layer detection). The boss
/// analogue of [`ActorRenderView`] — it lets `upgrade_boss_sprites` bind the
/// sheet WITHOUT borrowing the live boss clusters (`BossClusterRef`); the boss's
/// geometry/visibility already rides its `FeatureView` in [`FeatureViewIndex`].
/// Static per boss, so the rebuild re-clones only on a genuine change.
#[derive(Clone, Debug, PartialEq)]
pub struct BossRenderView {
    /// The live room of this boss occurrence.
    pub room: Option<LiveRoomInstance>,
    pub name: String,
    pub behavior_id: String,
    /// The epithet its name card shows under its name.
    pub title: Option<String>,
    /// What its conductor stages around it (`ambition.boss.stage`). It
    /// changes as the boss lives, unlike the rest of this row.
    pub stage: ambition_boss_encounter::BossStage,
    /// Its encounter has woken (left `Dormant`). A sleeping boss is not yet
    /// the fight: a successor that waits for its predecessor to fall
    /// (`BossConfig::wakes_after`) does not take the health bar from it.
    pub awake: bool,
    /// Its fight has begun: it is past its intro. Its health bar comes up
    /// with its fight, not with its wake (Jon, 2026-10-24: "boss bar comes up
    /// to early"): the Inugami's bar was up through the whole of
    /// Wolfenstein's death and its own rise. An escort, which stands beside
    /// the fight and is not hit, never is.
    pub fighting: bool,
    /// How deep in its slow-motion finish it is, 0 to 1
    /// (`ambition_boss_encounter::finish`): presentation drains the picture
    /// of its colour but the boss, and draws cinema bars, this much.
    pub finish: f32,
}

impl LiveRoomRow for BossRenderView {
    fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub struct BossRenderIndex {
    rows: LiveRoomRows<BossRenderView>,
}

impl crate::RowView for BossRenderIndex {
    fn has_rows(&self) -> bool {
        !self.is_empty()
    }
}

impl BossRenderIndex {
    /// Build a new index from explicit rows.
    pub fn from_rows(entries: impl IntoIterator<Item = (String, BossRenderView)>) -> Self {
        let mut index = Self::default();
        for (id, view) in entries {
            index.rows.insert(&id, view);
        }
        index
    }

    /// Read the sole occurrence of this ID.
    pub fn get(&self, id: &str) -> Option<&BossRenderView> {
        self.rows.get(id)
    }

    /// Read the occurrence in this exact live room.
    pub fn get_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<&BossRenderView> {
        self.rows.get_in(id, room)
    }

    /// Read every boss occurrence.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &BossRenderView)> {
        self.rows.iter()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// What a boss stages, with its name card: its conductor's, or the encounter's
/// own beat ([`ambition_boss_encounter::BossNameCardCue`]), whichever has come
/// in further. A boss with no conductor stages only its card.
fn staged_with_its_card(
    config: &ambition_boss_encounter::BossConfig,
    status: &ambition_boss_encounter::BossEncounter,
) -> ambition_boss_encounter::BossStage {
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
    bosses: Query<(Entity, &FeatureId, ambition_boss_encounter::BossClusterRef)>,
    rooms: LiveRooms,
) {
    index.rows.begin_rebuild();
    for (entity, id, boss) in &bosses {
        let room = rooms.of(entity);
        let phase = boss.status.encounter_phase();
        let awake = phase != ambition_boss_encounter::BossEncounterPhase::Dormant;
        // An escort is never the fight (`BossEncounterSpec::escort`), and a
        // beaten boss is not fought (a yielded one lives, at full health).
        let escort = boss.config.seed.encounter.escort;
        let fighting = awake
            && !matches!(
                phase,
                ambition_boss_encounter::BossEncounterPhase::Intro | ambition_boss_encounter::BossEncounterPhase::Death
            )
            && !escort;
        let finish = ambition_boss_encounter::finish::finish_of(boss.config, boss.status);
        let stage = staged_with_its_card(boss.config, boss.status);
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
                && view.finish == finish
        };
        index.rows.refresh(id.as_str(), room, |view, _| fresh(view), || BossRenderView {
            room,
            name: boss.config.name.clone(),
            behavior_id: boss.config.behavior.id.clone(),
            title: title.map(str::to_owned),
            stage,
            awake,
            fighting,
            finish,
        });
    }
    index.rows.end_rebuild();
}

/// The display label, bounds, and drive state of one actor.
#[derive(Clone, Debug, PartialEq)]
pub struct NameplateFact {
    pub label: String,
    pub center: ae::Vec2,
    pub size: ae::Vec2,
    /// Is a PARTICIPANT driving this body? ⛔ NOT "is the camera on it" — the
    /// two were conflated, and `label_driven_bodies` wants this one.
    pub driven: bool,
    /// The live room of the body (`LiveRooms::of`). A view shows only the
    /// plates of the room it frames.
    pub room: Option<LiveRoomInstance>,
}

impl LiveRoomRow for NameplateFact {
    fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }
}

/// Nameplate rows for visible, living actors in each live room.
#[derive(Resource, Default, Clone, Debug)]
pub struct NameplateIndex {
    rows: LiveRoomRows<NameplateFact>,
}

impl NameplateIndex {
    /// Read the sole occurrence of this ID.
    pub fn get(&self, id: &str) -> Option<&NameplateFact> {
        self.rows.get(id)
    }

    pub fn get_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<&NameplateFact> {
        self.rows.get_in(id, room)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &NameplateFact)> {
        self.rows.iter()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.rows.contains(id)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn begin_rebuild(&mut self) {
        self.rows.begin_rebuild();
    }

    fn end_rebuild(&mut self) {
        self.rows.end_rebuild();
    }

    fn upsert(
        &mut self,
        id: &str,
        label: &str,
        center: ae::Vec2,
        size: ae::Vec2,
        driven: bool,
        room: Option<LiveRoomInstance>,
    ) {
        self.rows.refresh(
            id,
            room,
            |fact, _| {
                if fact.label != label {
                    fact.label.clear();
                    fact.label.push_str(label);
                }
                fact.center = center;
                fact.size = size;
                fact.driven = driven;
                true
            },
            || NameplateFact {
                label: label.to_owned(),
                center,
                size,
                driven,
                room,
            },
        );
    }
}

#[allow(clippy::type_complexity)]
pub fn rebuild_nameplate_index(
    mut index: ResMut<NameplateIndex>,
    views: Res<FeatureViewIndex>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    actors: Query<
        (
            Entity,
            &FeatureId,
            &ActorIdentity,
            &CenteredAabb,
            Option<&ambition_characters::actor::BodyCombat>,
            Option<&ambition_characters::actor::BodyHealth>,
            Option<&BossPhase>,
            // ⭐⭐ IS THIS BODY DRIVEN — asked of the body, not of the camera.
            bevy::prelude::Has<ambition_characters::control::DrivingParticipant>,
            Option<(&ambition_boss_encounter::BossConfig, &ambition_boss_encounter::BossEncounter)>,
            Option<&ambition_characters::actor::CharacterForm>,
            Option<&ae::DepthPlane>,
        ),
        With<FeatureSimEntity>,
    >,
    cast: ambition_characters::session_cast::SessionCast,
) {
    // ⛔⛔ A PLURAL POLICY WAS PROJECTED FROM ONE SINGULAR BODY. The room rule
    // `label_driven_bodies` is documented to apply uniformly to every body
    // SOMEBODY IS DRIVING, and this computed a single `controlled_body` from
    // `ControlledSubject` (the CAMERA's focus, with a `PrimaryPlayer` fallback)
    // and flagged each row by `Some(entity) == controlled_body`. In a couch match
    // that suppresses ONE driven fighter's plate and leaves the other's.
    //
    // ⭐ `DrivingParticipant` IS THE AUTHORITY AND ALREADY EXISTS —
    // `ControlledBodiesView` projects it correctly and says why in its own
    // comment: *"a couch-versus match has two driven bodies and neither is more
    // protected than the other"*.
    //
    // ⇒ THE BUG WAS A CONFLATION of two different facts: the ONE body
    // presentation focuses on, versus ANY body a participant drives. The plate
    // policy wants the second.

    index.begin_rebuild();
    for (entity, feature_id, identity, aabb, _combat, health, boss_phase, driven, boss, worn, plane) in &actors {
        // A body behind the playable plane is scenery: no plate. A prize
        // that waits behind a stage door would show its name through it.
        if plane.is_some_and(|plane| !plane.is_playable()) {
            continue;
        }
        // Label policy belongs to the body's active character generation.
        if let (Some(worn), Some(cast)) = (worn, cast.get()) {
            if cast.get(worn.id()).is_some_and(|character| !character.nameplate) {
                continue;
            }
        }
        // Dead actors carry no plate (defeated boss / drained pool).
        if boss_phase.is_some_and(|phase| phase.is_defeated())
            || health.is_some_and(|health| !health.alive())
        {
            continue;
        }
        // A boss's name is given by its title card: it has no plate before
        // its fight begins, asleep or in its intro (Jon, 2026-10-21: "hide
        // nameplates until after the big title happens"). The sleeping
        // Inugami's plate was over Wolfenstein for his whole fight.
        if boss.is_some_and(|(_, encounter)| {
            matches!(
                encounter.encounter_phase(),
                ambition_boss_encounter::BossEncounterPhase::Dormant | ambition_boss_encounter::BossEncounterPhase::Intro
            )
        }) {
            continue;
        }
        let room = live.of(entity);
        let (center, size, visible) = views
            .get_in(feature_id.as_str(), room)
            .map(|view| (view.pos, view.size, view.visible))
            .unwrap_or_else(|| (aabb.center, aabb.size(), true));
        if !visible {
            continue;
        }
        index.upsert(feature_id.as_str(), identity.name(), center, size, driven, room);
    }
    index.end_rebuild();
}

#[cfg(test)]
mod view_index_tests {
    //! The FeatureViewIndex read-model. The load-bearing invariant is
    //! insert_if_absent's first-wins semantics: it preserves the old
    //! linear-scan family priority (pickup -> ... -> boss) so an id that
    //! collides across families renders as the first family, not whichever
    //! HashMap write happened to land last.
    use super::*;

    fn view(visible: bool) -> FeatureView {
        FeatureView {
            pos: ae::Vec2::ZERO,
            size: ae::Vec2::new(1.0, 1.0),
            kind: FeatureVisualKind::Switch,
            visible,
            submerged: false,
            wire_anchor: None,
            grab_reach: None,
            line_anchor: None,
            limb_host: None,
            depth_plane: Default::default(),
            flash: false,
            breakable_state: None,
            chest_opened: false,
            fighting: false,
            switch_on: false,
            material: Default::default(),
            alive: true,
            hit_flash_secs: 0.0,
            parry_flash_secs: 0.0,
            hp_current: 0,
            hp_max: 0,
            crack_origin: None,
            training_dummy: false,
            armored: false,
            hit_strength: 0.0,
            unhittable: false,
            defense_cues: crate::DefenseCueCauses::NONE,
            sprite_offset: None,
            room: None,
        order: Default::default(),
        }
    }

    #[test]
    fn equal_ids_keep_independent_room_state_and_presentation_history() {
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        let (a, b) = (Some(LiveRoomInstance::ACTIVATION), Some(LiveRoomInstance::from_ordinal(27)));
        let mut left = view(true); left.room = a; left.pos.x = 10.0;
        let mut right = view(false); right.room = b; right.pos.x = 70.0;
        let left_source = Entity::from_raw_u32(1).unwrap();
        let right_source = Entity::from_raw_u32(2).unwrap();
        let mut index = FeatureViewIndex::default();
        index.begin_rebuild();
        index.insert_if_absent("shared", Some(left_source), left);
        index.insert_if_absent("shared", Some(right_source), right.clone());
        index.end_rebuild();
        assert_eq!(index.len(), 2);
        assert!(index.get("shared").is_none());
        assert!(index.get_in("shared", a).unwrap().visible);
        assert!(!index.get_in("shared", b).unwrap().visible);
        assert_eq!(index.source_in("shared", a), Some(left_source));
        assert_eq!(index.source_in("shared", b), Some(right_source));
        let mut app = bevy::prelude::App::new();
        app.insert_resource(index).init_resource::<ambition_time::SimTick>()
            .init_resource::<crate::PresentationPhase>().init_resource::<crate::PresentedFeaturePoses>()
            .add_systems(bevy::prelude::Update, crate::presented_pose::advance_presented_feature_poses);
        app.update();
        let poses = app.world().resource::<crate::PresentedFeaturePoses>();
        assert_eq!(poses.presented("shared", a, ae::Vec2::ZERO).x, 10.0);
        assert_eq!(poses.presented("shared", b, ae::Vec2::ZERO).x, 70.0);
        let mut index = app.world_mut().resource_mut::<FeatureViewIndex>();
        index.begin_rebuild();index.insert_if_absent("shared", Some(right_source), right);index.end_rebuild();
        assert_eq!(index.len(), 1);
        assert!(index.get_in("shared", a).is_none());
        assert!(index.source_in("shared", a).is_none());
        assert_eq!(index.get("shared").unwrap().room, b);
        app.update();
        let poses = app.world().resource::<crate::PresentedFeaturePoses>();
        assert_eq!(poses.presented("shared", a, ae::Vec2::ZERO), ae::Vec2::ZERO);
        assert_eq!(poses.presented("shared", b, ae::Vec2::ZERO).x, 70.0);
    }

    /// A body drawn by its feature row (an enemy, an NPC) is the second
    /// observer of a declared portal crossing: interpolated, its row is drawn
    /// on the entry side before the crossing time, as the body's own pose is.
    /// Its control, an undeclared row, takes the 500 px hop for a jump and
    /// parks at the exit.
    #[test]
    fn a_feature_row_draws_its_bodys_declared_crossing() {
        use crate::{CrossingLeg, DeclaredPoseWarps, PresentedCrossing};
        let mut app = bevy::prelude::App::new();
        app.init_resource::<ambition_time::SimTick>()
            .init_resource::<crate::PresentationPhase>()
            .init_resource::<crate::PresentedFeaturePoses>()
            .init_resource::<DeclaredPoseWarps>()
            .insert_resource(ambition_platformer2d_shared_tangle::markers::CastFramingTuning {
                interpolate_poses: true,
                ..Default::default()
            })
            .add_systems(bevy::prelude::Update, crate::presented_pose::advance_presented_feature_poses);
        let mut kinematics = ae::BodyKinematics::default();
        kinematics.vel = ae::Vec2::new(1200.0, 0.0);
        let body = app.world_mut().spawn((FeatureId("goblin".into()), kinematics)).id();
        let publish = |app: &mut bevy::prelude::App, x: f32| {
            let mut index = FeatureViewIndex::default();
            index.begin_rebuild();
            for id in ["goblin", "control"] {
                let mut row = view(true);
                row.pos = ae::Vec2::new(x, 0.0);
                index.insert_if_absent(id, None, row);
            }
            index.end_rebuild();
            app.insert_resource(index);
        };
        publish(&mut app, 0.0);
        app.update();
        publish(&mut app, 510.0);
        app.world_mut().resource_mut::<ambition_time::SimTick>().0 += 1;
        app.world_mut().resource_mut::<crate::PresentationPhase>().set(0.25);
        let leg = CrossingLeg { from: ae::Vec2::ZERO, to: ae::Vec2::new(10.0, 0.0), start: 0.0, end: 0.5, ..Default::default() };
        let crossing = PresentedCrossing::new(&[leg], ae::Vec2::new(500.0, 0.0), 0.5).unwrap();
        app.world_mut().resource_mut::<DeclaredPoseWarps>().declare_crossing(body, crossing);
        app.update();
        let poses = app.world().resource::<crate::PresentedFeaturePoses>();
        assert_eq!(poses.presented("goblin", None, ae::Vec2::ZERO), ae::Vec2::new(5.0, 0.0), "the entry side");
        assert_eq!(poses.presented("control", None, ae::Vec2::ZERO), ae::Vec2::new(510.0, 0.0), "control parks");
    }

    /// THE PUBLICATION SEAM for a parry, and the bug it is named for.
    ///
    /// A caught parry is a full negation: no hit event, no landed-hit fact, no
    /// cost to the guard. So the published `parry_flash_secs` is the ONLY thing
    /// a spectator's cue can read, and if this row failed to carry it the cue
    /// would be silently dead with every other test still green.
    ///
    /// The negative half is the whole point: a guard merely inside its parry
    /// WINDOW must publish nothing. That window is open on every raised shield
    /// for a few ticks, so a row that reported it would clang and flash on
    /// every shield raise.
    #[test]
    fn the_published_parry_beat_is_the_catch_and_never_the_open_window() {
        use ambition_platformer2d_core::BodyShieldState;

        let published = |shield: BodyShieldState| {
            let mut app = bevy::prelude::App::new();
            app.init_resource::<FeatureViewIndex>();
            app.world_mut().spawn((
                FeatureId("seat_0".to_string()),
                CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(30.0, 48.0)),
                ActorDisposition::Hostile,
                ae::BodyKinematics::default(),
                shield,
            ));
            app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
            app.add_systems(bevy::prelude::Update, rebuild_feature_view_index);
            app.update();
            app.world()
                .resource::<FeatureViewIndex>()
                .get("seat_0")
                .expect("the actor family published a row")
                .parry_flash_secs
        };

        // A guard that CAUGHT a strike.
        let caught = BodyShieldState {
            active: true,
            parry_caught_timer: 0.18,
            ..Default::default()
        };
        assert_eq!(published(caught), 0.18, "the catch reaches the row");

        // A guard whose parry window is merely OPEN — every raised shield, for
        // its first few ticks.
        let window_open = BodyShieldState {
            active: true,
            parry_window_timer: 0.10,
            ..Default::default()
        };
        assert_eq!(
            published(window_open),
            0.0,
            "an open window is not a parry: a cue on this fires on every raise"
        );

        // And an ordinary raised guard, well past its window.
        let holding = BodyShieldState {
            active: true,
            ..Default::default()
        };
        assert_eq!(published(holding), 0.0);
    }

    /// OW1: each row names the live room of its feature: its stamp, or for an
    /// unstamped feature the sole live room. With two live rooms an unstamped
    /// feature's room cannot be told. The control is one live room, where the
    /// unstamped feature is in it.
    #[test]
    fn each_row_names_the_live_room_of_its_feature() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        #[derive(bevy::prelude::Component)]
        struct Probe;
        let actor = |id: &str| {
            (
                FeatureId(id.to_string()),
                CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(30.0, 48.0)),
                ActorDisposition::Hostile,
                ae::BodyKinematics::default(),
            )
        };
        let rooms_of = |two: bool| {
            let mut app = bevy::prelude::App::new();
            app.init_resource::<FeatureViewIndex>();
            app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), Probe);
            let second = LiveRoomInstance::ACTIVATION.next();
            if two {
                ambition_platformer2d_shared_tangle::lifecycle::spawn_live_room(app.world_mut(), second, Probe);
                app.world_mut().spawn((actor("in_second"), InRoomInstance(second)));
            }
            app.world_mut().spawn(actor("unstamped"));
            app.add_systems(bevy::prelude::Update, rebuild_feature_view_index);
            app.update();
            let index = app.world().resource::<FeatureViewIndex>();
            let mut rows: Vec<(String, Option<LiveRoomInstance>)> =
                index.iter().map(|(id, view)| (id.to_string(), view.room)).collect();
            rows.sort();
            (rows, second)
        };
        let (rows, _) = rooms_of(false);
        assert_eq!(
            rows,
            vec![("unstamped".to_string(), Some(LiveRoomInstance::ACTIVATION))],
            "control: one live room holds the unstamped feature"
        );
        let (rows, second) = rooms_of(true);
        assert_eq!(
            rows,
            vec![("in_second".to_string(), Some(second)), ("unstamped".to_string(), None)],
            "two live rooms: the stamp names the room, and an unstamped feature has none"
        );
    }

    #[test]
    fn empty_index_reports_empty_and_none() {
        let idx = FeatureViewIndex::default();
        assert!(idx.is_empty());
        assert_eq!(idx.len(), 0);
        assert!(idx.get("anything").is_none());
    }

    #[test]
    fn insert_if_absent_keeps_the_first_write_for_a_colliding_id() {
        let mut idx = FeatureViewIndex::default();
        idx.insert_if_absent("dup", None, view(true)); // first family wins
        idx.insert_if_absent("dup", None, view(false)); // later family dropped
        idx.insert_if_absent("other", None, view(false));
        assert_eq!(idx.len(), 2);
        assert!(!idx.is_empty());
        assert!(
            idx.get("dup").unwrap().visible,
            "first write for an id wins on cross-family collision"
        );
        assert!(!idx.get("other").unwrap().visible);
        assert!(idx.get("missing").is_none());
    }

    #[test]
    fn rebuild_generations_refresh_survivors_and_sweep_the_despawned() {
        let mut idx = FeatureViewIndex::default();
        // Frame 1: two features present.
        idx.begin_rebuild();
        idx.insert_if_absent("a", None, view(true));
        idx.insert_if_absent("b", None, view(true));
        idx.end_rebuild();
        assert_eq!(idx.len(), 2);

        // Frame 2: "a" survives (re-inserted, refreshed in place), "b" despawned
        // (not re-inserted) — the sweep must drop it, exactly like the old
        // clear()+rebuild did.
        idx.begin_rebuild();
        idx.insert_if_absent("a", None, view(false));
        idx.end_rebuild();
        assert_eq!(idx.len(), 1, "the despawned 'b' is swept");
        assert!(idx.get("b").is_none(), "'b' is gone");
        assert_eq!(
            idx.get("a").map(|v| v.visible),
            Some(false),
            "'a' refreshed to this frame's view"
        );

        // First-wins still holds *within* a generation across rebuilds.
        idx.begin_rebuild();
        idx.insert_if_absent("a", None, view(true)); // first this frame wins
        idx.insert_if_absent("a", None, view(false)); // dropped
        idx.end_rebuild();
        assert_eq!(idx.get("a").map(|v| v.visible), Some(true));
    }

    #[test]
    fn actor_render_index_refreshes_and_retires_same_placement_in_distinct_rooms() {
        let mut idx = ActorRenderIndex::default();
        let a = Some(LiveRoomInstance::ACTIVATION);
        let b = a.map(LiveRoomInstance::next);
        idx.begin_rebuild();
        idx.upsert(
            "actor",
            a,
            "Goblin",
            None,
            false,
            Some(ae::Vec2::new(10.0, 20.0)),
            None,
            crate::PoseGeometry::Settled,
        );
        idx.upsert("actor", b, "Dummy", None, true, None, None, crate::PoseGeometry::Settled);
        idx.end_rebuild();
        assert_eq!(idx.len(), 2);
        assert!(idx.get("actor").is_none());
        let goblin = idx.get_in("actor", a).expect("goblin remains in its room");
        assert_eq!(goblin.name, "Goblin");
        assert_eq!(goblin.render_size, Some(ae::Vec2::new(10.0, 20.0)));
        assert!(!goblin.is_sandbag);
        let name = goblin.name.as_ptr();
        let dummy = idx.get_in("actor", b).expect("dummy remains in its room");
        assert!(dummy.is_sandbag);
        assert!(dummy.render_size.is_none());

        idx.begin_rebuild();
        idx.upsert(
            "actor",
            a,
            "Goblin",
            None,
            false,
            Some(ae::Vec2::new(10.0, 20.0)),
            None,
            crate::PoseGeometry::Settled,
        );
        idx.end_rebuild();
        assert_eq!(idx.len(), 1);
        assert!(idx.get_in("actor", b).is_none());
        assert_eq!(idx.get("actor").map(|v| v.name.as_ptr()), Some(name));

        idx.begin_rebuild();
        idx.upsert(
            "actor",
            a,
            "Goblin",
            None,
            false,
            Some(ae::Vec2::new(30.0, 40.0)),
            None,
            crate::PoseGeometry::Settled,
        );
        idx.end_rebuild();
        assert_eq!(
            idx.get_in("actor", a).and_then(|v| v.render_size),
            Some(ae::Vec2::new(30.0, 40.0)),
        );
    }

    #[test]
    fn two_actors_with_one_placement_id_keep_their_own_nameplates() {
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        use bevy::prelude::{App, Update};

        let mut app = App::new();
        let east = LiveRoomInstance::ACTIVATION;
        let west = east.next();
        let visible = |room, x| FeatureView {
            room: Some(room),
            pos: ae::Vec2::new(x, 100.0),
            size: ae::Vec2::new(24.0, 48.0),
            kind: FeatureVisualKind::Actor,
            ..view(true)
        };
        let rows = |east_visible| FeatureViewIndex::from_rows([
            ("guard".to_owned(), FeatureView { visible: east_visible, ..visible(east, 180.0) }),
            ("guard".to_owned(), visible(west, 260.0)),
        ]);
        app.init_resource::<NameplateIndex>()
            .insert_resource(rows(true))
            .add_systems(Update, rebuild_nameplate_index);
        for (room, name) in [(east, "East guard"), (west, "West guard")] {
            app.world_mut().spawn((
                FeatureSimEntity,
                FeatureId::new("guard"),
                ActorIdentity::new("guard", name),
                CenteredAabb::new(ae::Vec2::ZERO, ae::Vec2::splat(20.0)),
                InRoomInstance(room),
            ));
        }

        app.update();
        let index = app.world().resource::<NameplateIndex>();
        assert_eq!(index.len(), 2);
        for (room, expected_label, x) in [(east, "East guard", 180.0), (west, "West guard", 260.0)] {
            let fact = index.get_in("guard", Some(room)).unwrap();
            assert_eq!(fact.label, expected_label);
            assert_eq!(fact.center.x, x);
            assert_eq!(fact.size.y, 48.0);
        }

        app.insert_resource(rows(false));
        app.update();
        let index = app.world().resource::<NameplateIndex>();
        assert_eq!(index.len(), 1);
        let fact = index.get("guard").unwrap();
        assert_eq!((fact.room, fact.label.as_str()), (Some(west), "West guard"));
    }
}

#[cfg(test)]
mod driven_nameplate_tests {
    use super::*;

    /// EVERY DRIVEN BODY IS DRIVEN — not just the one the camera is on.
    ///
    /// ⛔⛔ THE POLICY IS PLURAL AND THE PRODUCER WAS SINGULAR.
    /// `label_driven_bodies` applies uniformly to every body somebody is
    /// driving, and this flag was computed as `Some(entity) == controlled_body`
    /// against `ControlledSubject` — the CAMERA's focus, with a `PrimaryPlayer`
    /// fallback. In a couch match that suppresses one driven fighter's plate and
    /// leaves the other's, which is the room policy applied to half the room.
    ///
    /// ⛔ NO PRIMARY DISTINCTION APPEARS IN THIS TEST, deliberately: the moment
    /// one does, the old conflation is back.
    #[test]
    fn two_driven_bodies_are_both_driven_and_an_undriven_one_is_not() {
        use ambition_characters::control::DrivingParticipant;
        let mut app = bevy::prelude::App::new();
        app.init_resource::<NameplateIndex>();
        app.init_resource::<FeatureViewIndex>();
        app.add_systems(bevy::prelude::Update, rebuild_nameplate_index);

        let body = |app: &mut bevy::prelude::App, id: &str, driver: Option<u8>| {
            let mut e = app.world_mut().spawn((
                FeatureSimEntity,
                FeatureId(id.to_string()),
                ActorIdentity::new(id.to_string(), id.to_string()),
                CenteredAabb::new(
                    ambition_platformer2d_core::Vec2::ZERO,
                    ambition_platformer2d_core::Vec2::new(16.0, 32.0),
                ),
            ));
            if let Some(slot) = driver {
                e.insert(DrivingParticipant(
                    ambition_characters::control::PlayerSlot(slot),
                ));
            }
        };
        // TWO drivers, and a body nobody drives.
        body(&mut app, "a", Some(0));
        body(&mut app, "b", Some(1));
        body(&mut app, "c", None);
        app.update();

        let index = app.world().resource::<NameplateIndex>();
        let driven_of = |id: &str| index.get(id).map(|fact| fact.driven);
        assert_eq!(
            (driven_of("a"), driven_of("b"), driven_of("c")),
            (Some(true), Some(true), Some(false)),
            "a driven body was not reported as driven — the flag is still asking \
             which ONE body the camera is on rather than which bodies have a \
             participant driving them"
        );
    }
}

#[cfg(test)]
mod nameplate_generation_tests {
    use super::*;
    use ambition_characters::actor::character_catalog::{CharacterCatalog, CharacterCatalogFragment};
    use ambition_characters::actor::CharacterForm;
    use ambition_characters::prepared::{CharacterCatalogAppExt, PreparedCharacterRegistry};
    use ambition_characters::session_cast::ActiveSessionCast;
    use bevy::prelude::*;

    fn prepared_label(shown: bool) -> (CharacterCatalog, PreparedCharacterRegistry) {
        let text = format!(r#"(
            brain_presets: {{ "idle": StandStill }},
            action_set_presets: {{ "peaceful": (move_style: Walk) }},
            characters: {{ "alpha": (
                display_name: "Alpha", manifest: "alpha_spritesheet.ron",
                tier: MainHall, body_kind: Standard, composition: None,
                default_brain: "idle", default_action_set: "peaceful", tags: [],
                nameplate: {shown},
            ) }},
        )"#);
        let mut app = App::new();
        app.register_character_catalog_fragment(
            CharacterCatalogFragment::from_ron("fixture", Some("alpha"), &text).unwrap(),
        );
        app.finish();
        (app.world().resource::<CharacterCatalog>().clone(),
         app.world().resource::<PreparedCharacterRegistry>().clone())
    }

    fn has_label(app: &mut App) -> bool {
        app.update();
        app.world().resource::<NameplateIndex>().contains("body")
    }

    #[test]
    fn nameplates_change_at_cast_activation() {
        let (_, old) = prepared_label(false);
        let (new_catalog, new) = prepared_label(true);
        let mut app = App::new();
        app.init_resource::<NameplateIndex>();
        app.init_resource::<FeatureViewIndex>();
        app.insert_resource(ActiveSessionCast(Some(old)));
        app.add_systems(Update, rebuild_nameplate_index);
        app.world_mut().spawn((
            FeatureSimEntity,
            FeatureId("body".to_owned()),
            ActorIdentity::new("body".to_owned(), "Alpha".to_owned()),
            CenteredAabb::new(ae::Vec2::ZERO, ae::Vec2::new(16.0, 32.0)),
            CharacterForm::new("alpha"),
        ));
        assert!(!has_label(&mut app), "the frozen cast suppresses the label without a catalog");
        app.insert_resource(new_catalog);
        app.insert_resource(new.clone());
        assert!(!has_label(&mut app), "publication must not change live labels");
        app.insert_resource(ActiveSessionCast(Some(new)));
        assert!(has_label(&mut app));

        let (catalog, hidden) = prepared_label(false);
        app.insert_resource(catalog);
        app.insert_resource(hidden);
        app.insert_resource(ActiveSessionCast(None));
        assert!(has_label(&mut app), "no cast leaves the bare body's label policy in place");
        app.world_mut().remove_resource::<ActiveSessionCast>();
        assert!(!has_label(&mut app), "outside a session the published cast applies");
    }
}
