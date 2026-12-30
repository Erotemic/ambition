//! Player → static-chest open path on the ECS feature side.

use ambition_world_items::containers::ChestFeature;
use ambition_world_items::containers::FallingChest;
use ambition_world_items::containers::Opened;
// ⭐ NAMED, NOT GLOBBED. This was `use super::*` over the whole
// `features/ecs` module — a channel no `crate::` grep sees. Measured by
// deleting it: bevy's prelude, `ambition_vfx`'s two message types and
// `RoomVisual`, which is `shared_tangle`'s. No monolith vocabulary.
use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_combat::events::{GameplayBanner, SetFlagsRequested};
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_sfx::{SfxMessage, SfxWriter};
use ambition_vfx::vfx::VfxWriter;
use ambition_vfx::vfx::VfxMessage;
use bevy::prelude::*;

/// Open ECS-owned static chests from the same interaction buffer used by doors
/// and legacy NPCs/switches.
pub fn open_ecs_chests(
    mut commands: Commands,
    mut banner: ResMut<GameplayBanner>,
    // ⭐ EVERY DRIVEN BODY. The gesture half was already per-body —
    // `ActingParticipant` keys the buffered interact off the body's OWN driving
    // slot — and only the subject was singular, so a couch's second seat could
    // stand on a chest and press interact forever.
    driven: ambition_platformer2d_interaction::DrivenBodies,
    // the buffered interact belongs to the SEAT DRIVING THE ACTING BODY.
    // Slot 0 was the wrong source the moment a body other than the home avatar
    // can be driven: a possessed actor's chest open spent the home seat's press.
    mut acting: ambition_characters::control::ActingParticipant,
    // The startup-frame fallback subject, and nothing else.
    primary: Query<
        Entity,
        (
            With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            With<ambition_platformer2d_shared_tangle::markers::PrimaryPlayer>,
        ),
    >,
    // Presentation anim for whichever body opened the chest.
    mut anims: Query<&mut ambition_characters::actor::BodyAnimFacts>,
    bodies: Query<(
        &ambition_platformer2d_core::BodyKinematics,
        Option<&ambition_platformer2d_core::SweepSample>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    )>,
    // `&ChestFeature`, not `With<ChestFeature>` — that one word is the whole of "authored
    // chest rewards are never granted". The payload was filled by all three chest authors and
    // read by nobody: this system knew a chest was there and never asked what was IN it.
    chests: Query<
        (
            Entity,
            &FeatureId,
            &FeatureName,
            &CenteredAabb,
            &ChestFeature,
            Option<&Opened>,
            Option<&FallingChest>,
            Option<&ambition_combat::components::BossRewardChest>,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ),
        With<FeatureSimEntity>,
    >,
    mut set_flag: MessageWriter<SetFlagsRequested>,
    mut sfx: SfxWriter,
    mut vfx: VfxWriter,
    // A body opens only a chest in its own live room: two live rooms can
    // hold a chest at one position. The open burst is drawn in that room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // The grant, routed to the body that opened it — the same three writers the
    // walk-over pickup hands to `grant_pickup`.
    mut heals: MessageWriter<ambition_damage::healing::BodyHealRequested>,
    mut wallets: Query<&mut ambition_characters::actor::BodyWallet>,
    // And what each body's press is selected for (interaction I2).
    // And the openings that cut a body: a chest is touched by its admitted
    // material, as the selection had it.
    (mut owned, items, selection, geometry): (
        Option<ResMut<ambition_items::OwnedItems>>,
        ambition_items::ItemCatalogRead,
        Option<Res<ambition_platformer2d_interaction::InteractSelection>>,
        Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    ),
    // What a chest gave: a retracted defeat takes back a boss reward
    // chest's, and a restore keeps an ordinary chest's while one of the
    // participants in its room is spared (Q151).
    //
    // And where an authored chest is remembered opened, and whose horizons
    // own that (Q63, Q151).
    (sim_ids, (mut reward_grants, tick), participants, mut occurrences, mut spent_since, room_specs): (
        Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        (Option<ResMut<crate::pickup::RewardGrantsSinceCheckpoint>>, Option<Res<ambition_time::SimTick>>),
        Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
        Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
        Option<ResMut<crate::pickups::ConsumedSinceCheckpoint>>,
        Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    ),
) {
    // Iterate every driven body so each body's own buffered interact can
    // open a chest it overlaps. The chest is shared: the first body in this
    // pass opens it, and `opened_this_pass` keeps a later body in the same
    // pass from opening it again.
    // Same hold time as the NPC / switch interact gesture. Kept in
    // sync with `interact_ecs_actors_and_switches::INTERACT_ANIM_HOLD_SECS`
    // so the player's reach-and-open animation feels uniform across
    // every interactable kind.
    const INTERACT_ANIM_HOLD_SECS: f32 = 0.28;
    // ⚠ THE FALLBACK IS THE STARTUP FRAME and nothing else: before a seat is
    // attached there is no driven body at all, and the primary avatar is the
    // subject every single-player fixture expects.
    let mut subjects = driven.entities();
    if subjects.is_empty() {
        subjects.extend(primary.iter().next());
    }
    // The chests this pass opened. `Opened` goes in through deferred commands,
    // so the query below still shows them closed: without this, two bodies
    // that press on one chest on one tick were both paid its reward.
    let mut opened_this_pass: Vec<Entity> = Vec::new();
    for subject in subjects {
        if !acting.buffered_interact(subject) {
            continue;
        }
        let Ok((subject_kin, subject_step, subject_frame)) = bodies.get(subject) else {
            continue;
        };
        let reach = ambition_platformer2d_interaction::InteractReach::of(
            subject_kin,
            subject_step,
            subject_frame,
            rooms.of(subject),
            geometry.as_deref().and_then(|geometry| geometry.motion_for(subject, rooms.of(subject))),
        );
        // The press opens the chest it is selected for
        // (`select_interactions`, which ranked it against bodies, switches,
        // doors and mounts at the input cut), revalidated here: still closed,
        // not falling, not opened by another body this pass, and touched. A
        // chest refused here leaves the press unspent for the next cut.
        let selected = selection
            .as_deref()
            .and_then(|selection| selection.of(subject))
            .filter(|selected| selected.operation == ambition_platformer2d_interaction::InteractOperation::Open)
            .and_then(|selected| selected.target)
            .filter(|chest| {
                chests.get(*chest).is_ok_and(|(entity, _, _, aabb, _, opened, falling, ..)| {
                    // A chest has no facing gate: its spec has no `requires_facing`.
                    falling.is_none()
                        && opened.is_none()
                        && !opened_this_pass.contains(&entity)
                        && reach.touches(rooms.of(entity), aabb, false)
                })
            });
        if let Some((entity, id, name, aabb, chest, _, _, boss_reward, chest_sim_id, origin)) =
            selected.and_then(|chest| chests.get(chest).ok())
        {
            commands.entity(entity).insert(Opened);
            opened_this_pass.push(entity);
            crate::taken::record(&mut commands, crate::taken::Source::Chest, entity, subject, aabb.center);
            remember_opened(
                (entity, id, chest_sim_id, origin),
                &rooms, room_specs.as_ref(), tick.as_deref(), &participants,
                occurrences.as_deref_mut(), spent_since.as_deref_mut(), &mut set_flag,
            );
            acting.consume_interact(subject);
            ambition_platformer2d_interaction::pose_interact(
                &mut anims,
                subject,
                INTERACT_ANIM_HOLD_SECS,
            );
            let mut key_name = None;
            // THE CHEST DOES NOT KNOW HOW TO GRANT ANYTHING, and that is
            // the point: its reward is a `PickupKind`, and there is exactly one
            // authority that turns one of those into health, money, an ability
            // or a story flag. Teaching the chest a second copy would be four
            // payload kinds to keep in agreement forever.
            // The room and tick of the opening: what it writes to a world
            // store goes back when the room rewinds before it (ISL-2d).
            let written = rooms
                .of(entity)
                .zip(tick.as_deref())
                .map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 });
            if let Some(reward) = chest.reward() {
                let granted = crate::pickups::grant_pickup(
                    reward,
                    subject,
                    &mut heals,
                    &mut wallets,
                    &mut set_flag,
                    owned.as_deref_mut(),
                    items.get(),
                    written,
                );
                if let Some((item, _)) = granted.item {
                    let catalog = items.get();
                    if let Some(prop) = catalog.meta(item).and_then(|meta| meta.display_prop.as_ref()) {
                        let pos = subject_kin.pos - ambition_platformer2d_core::Vec2::Y * (subject_kin.size().y * 0.5 + 26.0);
                        if catalog.category(item) == Some(ambition_items::ItemCategory::KeyItem) {
                            sfx.in_space(ambition_vfx::sfx_space(rooms.of(subject))).write(SfxMessage::Play {
                                id: ambition_sfx::ids::WORLD_KEY_PICKUP,
                                emitter: pos.into(),
                            });
                        }
                        vfx.for_room(rooms.of(subject)).write(VfxMessage::ShowFind {
                            owner: subject, pos, prop: prop.clone(),
                        });
                    }
                    if catalog.category(item) == Some(ambition_items::ItemCategory::KeyItem) {
                        key_name = catalog.display_name(item).map(str::to_owned);
                    }
                }
                if let (Ok(collector), Some(reward_grants)) =
                    (sim_ids.get(subject), reward_grants.as_deref_mut())
                {
                    let source = match boss_reward {
                        Some(boss_reward) => crate::pickup::GrantSource::BossChest {
                            placement: boss_reward.encounter_id.clone(),
                        },
                        None => crate::pickup::GrantSource::Authored {
                            owners: ambition_world_returns::owners_beside(
                                entity,
                                &rooms,
                                &participants,
                            ),
                        },
                    };
                    reward_grants.record(crate::pickup::RewardGrant {
                        source,
                        collector: collector.clone(),
                        granted,
                        written,
                    });
                }
            }
            let notice = match key_name {
                Some(key) => format!("You got the {key}"),
                None => format!("opened {}", name.0.as_str()),
            };
            banner.show_in(rooms.of(entity), notice, 2.6);
            let pos = aabb.center;
            vfx.for_room(rooms.of(entity)).write(VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::ChestOpen, pos)));
            sfx.in_space(ambition_vfx::sfx_space(rooms.of(entity))).write(SfxMessage::Play {
                id: ambition_sfx::ids::WORLD_TREASURE_CHEST_OPEN,
                emitter: (pos).into(),
            });
            if let Some(encounter_id) =
                ambition_encounter::encounter_id_from_chest_feature_id(id.as_str())
            {
                set_flag.write(SetFlagsRequested {
                    changes: vec![(ambition_encounter::encounter_reward_looted_flag(encounter_id), true)],
                    reply: None,
                    // The flag NAME has one authority; this used to spell the
                    // same `format!` by hand, which is a second one that agrees
                    // only until somebody edits the helper.
                    written,
                });
            }
        }
    }
}

/// ⭐ AN AUTHORED CHEST IS REMEMBERED OPENED (Q63). Its row is `Spent`, so each
/// later build of its room builds it opened and its reward is not granted
/// again; the participants in its room own the row (Q151), as they own the
/// reward. A reward chest that an encounter or a boss makes has its own record
/// instead.
#[allow(clippy::too_many_arguments)]
fn remember_opened(
    (entity, id, sim_id, origin): (
        Entity,
        &FeatureId,
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
    ),
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    room_specs: Option<&ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    tick: Option<&ambition_time::SimTick>,
    participants: &Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    occurrences: Option<&mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    spent_since: Option<&mut crate::pickups::ConsumedSinceCheckpoint>,
    set_flag: &mut MessageWriter<SetFlagsRequested>,
) {
    use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
    let (Some(sim_id), Some(SpawnOrigin::Authored { .. }), Some(occurrences)) = (sim_id, origin, occurrences) else {
        return;
    };
    if occurrences.spend([sim_id.clone()]) == 0 {
        return;
    }
    let spec = room_specs.and_then(|specs| specs.definition_of(entity).map(|definition| specs.rooms().spec(definition)));
    // A chest that renews on a rest says so in the save: the rest takes its
    // spent row back (`take_chests_renewed_by_rest`). Written from its room at
    // this tick, so a rewind of the room takes it back with the opening.
    let renews = spec.is_some_and(|spec| {
        spec.placements.iter().any(|record| {
            record.id.as_str() == id.as_str()
                && matches!(&record.schema,
                    ambition_entity_catalog::placements::PlacementSchema::Chest(spec) if spec.renews)
        })
    });
    if let (true, Some(key)) = (renews, sim_id.placement_key()) {
        let written = rooms.of(entity).zip(tick).map(|(room, tick)| {
            ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
        });
        set_flag.write(SetFlagsRequested {
            changes: vec![(ambition_persistence::save_data::chest_renews_on_rest_flag(&key), true)],
            reply: None,
            written,
        });
    }
    if let (Some(spec), Some(spent_since)) = (spec, spent_since) {
        spent_since.record_spent(
            sim_id.clone(),
            spec.id.clone(),
            ambition_world_returns::owners_beside(entity, rooms, participants),
            // `spend` wrote, so the chest had no row.
            crate::pickups::ConsumedWrite::from_room(rooms.of(entity), tick, None),
        );
    }
}

/// How far (px) a resident reaches for a chest it was sent to.
const RESIDENT_REACH: f32 = 24.0;

/// `body`, a resident, opens the closed chest it stands at. The chest is
/// remembered opened as for a player, and the find is held up over the body.
/// The reward does not enter the players' bag: what the body does with it is
/// for the content that sent it. `false` when no closed chest is in reach.
pub fn open_chest_for_resident(
    In(body): In<Entity>,
    mut commands: Commands,
    bodies: Query<&ambition_platformer2d_core::BodyKinematics>,
    mut anims: Query<&mut ambition_characters::actor::BodyAnimFacts>,
    chests: Query<
        (
            Entity,
            &FeatureId,
            &CenteredAabb,
            &ChestFeature,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ),
        (With<FeatureSimEntity>, Without<Opened>, Without<FallingChest>),
    >,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    room_specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    tick: Option<Res<ambition_time::SimTick>>,
    participants: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    mut occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    mut spent_since: Option<ResMut<crate::pickups::ConsumedSinceCheckpoint>>,
    items: ambition_items::ItemCatalogRead,
    mut set_flag: MessageWriter<SetFlagsRequested>,
    (mut sfx, mut vfx): (SfxWriter, VfxWriter),
) -> bool {
    let Ok(kin) = bodies.get(body) else { return false };
    let room = rooms.of(body);
    let reach = kin.size() * 0.5 + ambition_platformer2d_core::Vec2::splat(RESIDENT_REACH);
    let near = chests
        .iter()
        .filter(|(chest, _, aabb, ..)| {
            let gap = (aabb.center - kin.pos).abs() - aabb.half_size;
            rooms.of(*chest) == room && gap.x <= reach.x && gap.y <= reach.y
        })
        .min_by(|a, b| {
            let far = |aabb: &CenteredAabb| aabb.center.distance_squared(kin.pos);
            far(a.2).total_cmp(&far(b.2)).then_with(|| a.1.as_str().cmp(b.1.as_str()))
        });
    let Some((entity, id, aabb, chest, sim_id, origin)) = near else { return false };
    commands.entity(entity).insert(Opened);
    crate::taken::record(&mut commands, crate::taken::Source::Chest, entity, body, aabb.center);
    remember_opened(
        (entity, id, sim_id, origin),
        &rooms, room_specs.as_ref(), tick.as_deref(), &participants,
        occurrences.as_deref_mut(), spent_since.as_deref_mut(), &mut set_flag,
    );
    ambition_platformer2d_interaction::pose_interact(&mut anims, body, 0.6);
    if let Some(ambition_interaction::PickupKind::Item { item_id }) = chest.reward() {
        let items = items.get();
        if let Some(prop) = items.item_by_dialog_id(item_id).and_then(|item| items.meta(item)).and_then(|meta| meta.display_prop.clone()) {
            let pos = kin.pos - ambition_platformer2d_core::Vec2::Y * (kin.size().y * 0.5 + 26.0);
            vfx.for_room(room).write(VfxMessage::ShowFind { owner: body, pos, prop });
        }
    }
    vfx.for_room(room).write(VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::ChestOpen, aabb.center)));
    sfx.in_space(ambition_vfx::sfx_space(room)).write(SfxMessage::Play {
        id: ambition_sfx::ids::WORLD_TREASURE_CHEST_OPEN,
        emitter: aabb.center.into(),
    });
    true
}

#[cfg(test)]
mod chest_tests;

/// ECS chest-opened lookup for sprite swapping.
pub fn ecs_chest_opened(
    id: &str,
    chests: &Query<(&FeatureId, Option<&Opened>), With<ChestFeature>>,
) -> Option<bool> {
    chests
        .iter()
        .find(|(feature_id, _)| feature_id.as_str() == id)
        .map(|(_, opened)| opened.is_some())
}
