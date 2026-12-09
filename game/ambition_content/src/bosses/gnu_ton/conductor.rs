//! GNU-ton's id, his birth, and a view of his conductor's record.

use ambition_platformer2d_core as ae;
use ambition_boss_special_port::BossConductPort;
use ambition_extension_host::ObservationContext;
use bevy::prelude::*;

use crate::bosses::hall::Hall;

pub use ambition_content_modules::gnu_ton::choreography::blows::{Arm, Blow, Exit};
pub use ambition_content_modules::gnu_ton::choreography::Move;
pub use ambition_content_modules::gnu_ton::conductor::{ESCAPE_PAIR_SLOT, GNU_TON_ID};

/// Read the transfer latch for the scholar's pursuit pair.
pub(in crate::bosses) fn escape_transit(world: &World, scholar: Entity) -> Option<bool> {
    use ambition_portal2d::{extension::HeldPortalPairs, PlacedPortal, PortalTransitCooldown};
    let latch = world.get::<PortalTransitCooldown>(scholar)?;
    let pair = world.get::<HeldPortalPairs>(scholar)?.0.iter().find(|pair| pair.slot == ESCAPE_PAIR_SLOT)?;
    Some(pair.ends.iter().any(|end| world.get::<PlacedPortal>(*end).is_some_and(|portal| portal.channel == latch.pair)))
}

/// Read the release points and landing surfaces from the live room's placements.
pub(in crate::bosses) fn apple_trees(world: &World, context: ObservationContext<'_>) -> Option<Vec<ambition_content_modules::gnu_ton::conductor::AppleTree>> {
    use ambition_content_modules::gnu_ton::conductor::AppleTree;
    use ambition_platformer2d_world::rooms::live_room_spec_of;

    let scholar = context.trigger::<BossConductPort>()?;
    if !scholar.active.as_ref().or(scholar.telegraph.as_ref()).is_some_and(|part| part.key == Move::AppleRain.key()) {
        return None;
    }
    let room = live_room_spec_of(world, context.scope)?;
    let mut trees = Vec::new();
    for tree in room.props.iter().filter(|prop| prop.kind.starts_with("shoulders_apple_tree_")) {
        let bounds = ae::Aabb::new(tree.pos, tree.size * 0.5);
        let branch = room.ground_items.iter().filter(|apple| {
            apple.held_item == "apple" && bounds.min.cmple(apple.pos).all() && apple.pos.cmple(bounds.max).all()
        }).min_by(|a, b| (a.pos.x - tree.pos.x).abs().total_cmp(&(b.pos.x - tree.pos.x).abs()));
        let Some(branch) = branch else { continue };
        let platform = room.world.blocks.iter().filter(|block| {
            block.kind == ae::BlockKind::OneWay
                && block.aabb.min.x + 80.0 <= branch.pos.x && branch.pos.x <= block.aabb.max.x - 80.0
                && block.aabb.min.y >= branch.pos.y + 58.0 && block.aabb.min.y <= bounds.max.y
        }).min_by(|a, b| a.aabb.min.y.total_cmp(&b.aabb.min.y));
        if let Some(platform) = platform {
            trees.push(AppleTree { branch: branch.pos.to_array(), platform_y: platform.aabb.min.y });
        }
    }
    Some(trees)
}

/// Read the escort's live shoulder surfaces when it is in the arena.
pub(in crate::bosses) fn escort_back(world: &World, context: ObservationContext<'_>) -> Option<ambition_content_modules::gnu_ton::conductor::EscortBack> {
    use ambition_boss_encounter::BossConfig;
    use ambition_content_modules::{gnu2, gnu_ton::conductor::EscortBack};
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    if !context.trigger::<BossConductPort>()?.enraged {
        return None;
    }
    let config = world.get::<BossConfig>(context.scope)?;
    let room = world.get::<InRoomInstance>(context.scope)?;
    let mut bosses = world.try_query::<(EntityRef, &BossConfig, &InRoomInstance)>()?;
    let (escort, ..) = bosses.iter(world).find(|(_, escort, escort_room)| {
        *escort_room == room && escort.behavior.id == gnu2::GNU2_ID && escort.wakes_after.as_ref() == Some(&config.id)
    })?;
    let records = escort.get::<ambition_extension_host::BodyRecords>()?;
    let conductor = gnu2::Conductor::from_record(records.get(&gnu2::Conductor::KEY)?).ok()?;
    if !conductor.in_formation() {
        return None;
    }
    let kin = escort.get::<ae::BodyKinematics>()?;
    let ledge = escort.get::<ambition_mount::BackLedge>()?;
    let unmirrored = escort.contains::<ae::Unmirrored>();
    let back = ledge.aabb(kin, unmirrored);
    let ledges: Vec<_> = ledge.drawn_lines(kin, unmirrored)
        .map(|([a, b], ..)| [a.x, a.y, b.x, b.y]).collect();
    let right = ledges.iter().max_by(|a, b| a[0].total_cmp(&b[0]))?;
    Some(EscortBack {
        center: [(right[0] + right[2]) * 0.5, (right[1] + right[3]) * 0.5],
        back: [back.min.x, back.min.y, back.max.x, back.max.y],
        ledges,
        speed_x: kin.vel.x,
        punching: conductor.punching(),
    })
}

pub(in crate::bosses) fn scholar_ready(world: &World, escort: Entity) -> Option<bool> {
    use ambition_boss_encounter::BossConfig;
    use ambition_content_modules::gnu_ton::conductor::Conductor;
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let id = world.get::<BossConfig>(escort)?.wakes_after.as_ref()?;
    let room = world.get::<InRoomInstance>(escort)?;
    let mut bosses = world.try_query::<(&BossConfig, &ambition_extension_host::BodyRecords, &InRoomInstance)>()?;
    let (_, records, _) = bosses.iter(world).find(|(boss, _, live)| &boss.id == id && *live == room)?;
    Some(Conductor::from_record(records.get(&Conductor::KEY)?).ok()?.allows_escort_punch())
}

/// The state the scholar is built with: his drawn row. His conductor's memory
/// is the module's record, which the module writes when it first conducts.
/// See [`ambition_boss_encounter::BossBirthKit`].
pub fn birth(_content: &ambition_platformer2d::sprite_sheet::SpriteContent, scope: &mut ambition_platformer2d_shared_tangle::construction::EntityScope, _: &ae::BodyKinematics) {
    scope.insert(ambition_platformer2d::sprite_sheet::character::PinnedRow::default());
}

/// What GNU-ton's conductor is doing, read from its module's record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GnuTonView {
    /// The move being performed and whether it is striking.
    pub performing: Option<(Move, bool)>,
    /// The hall under the gnu, once it has measured it.
    pub hall: Option<Hall>,
    /// The look lines, where each is: the left shoulder's, the right
    /// shoulder's, the left wrist's, the right wrist's.
    pub look_lines: [Option<ae::Vec2>; 4],
    /// The blow whose portal pair is open, and whether it landed on a body.
    pub blow: Option<(Exit, bool)>,
    /// The limb of that blow (which arm, or the leg), and whether its fist
    /// hit the floor.
    pub blow_limb: Option<(Blow, bool)>,
    /// Where the giant walks to between its blows (none: it stands).
    pub walk_to: Option<f32>,
    /// Seconds into the end of the fight, once he is beaten.
    pub finale: Option<f32>,
    /// A blow or a scripted fall moves him: launched, landing, or returning
    /// to the giant.
    pub reels: bool,
}

/// The conductor's record on `scholar`, as a view. `None` before the module
/// stored anything.
pub fn conductor_of(world: &World, scholar: Entity) -> Option<GnuTonView> {
    use ambition_content_modules::gnu_ton::conductor::Conductor;
    let records = world.get::<ambition_extension_host::BodyRecords>(scholar)?;
    let c = Conductor::from_record(records.get(&Conductor::KEY)?).ok()?;
    Some(GnuTonView {
        performing: c.performing(),
        hall: c.hall().map(|hall| Hall { floor: hall.floor, left: hall.left, right: hall.right }),
        look_lines: c.look_lines().map(|line| line.map(|(at, _)| ae::Vec2::new(at.x, at.y))),
        blow: c.blow(),
        blow_limb: c.blow_limb(),
        walk_to: c.walk_to(),
        finale: c.finale(),
        reels: c.reels(),
    })
}

/// Include the giants in the room's views during the clamp and the entrance.
pub(in crate::bosses) fn frame_exhibition(
    mut commands: Commands,
    bosses: Query<(Entity, &ambition_boss_encounter::BossConfig, &ambition_extension_host::BodyRecords,
        &ambition_characters::actor::BodyHealth, &ae::BodyKinematics, Option<&ambition_mount::RidingOn>)>,
    frames: Query<Entity, With<GnuExhibitionFrame>>,
) {
    use ambition_content_modules::{gnu2, gnu_ton::conductor::Conductor};
    use ambition_sim_view::camera_snapshot::FrameAlongside;
    let mut subjects = Vec::new();
    for (boss, config, records, health, kin, riding) in &bosses {
        if !health.alive() {
            continue;
        }
        match config.behavior.id.as_str() {
            GNU_TON_ID if records.get(&Conductor::KEY)
                .and_then(|record| Conductor::from_record(record).ok()).is_some_and(|c| c.exhibition()) =>
            {
                subjects.push(boss);
                subjects.extend(riding.map(|riding| riding.mount));
            }
            gnu2::GNU2_ID if records.get(&gnu2::Conductor::KEY)
                .and_then(|record| gnu2::Conductor::from_record(record).ok()).is_some_and(|c| c.exhibition(kin.pos.y)) =>
            {
                subjects.push(boss);
            }
            _ => {}
        }
    }
    for &entity in &subjects {
        if !frames.contains(entity) {
            commands.entity(entity).try_insert((GnuExhibitionFrame, FrameAlongside { subject: None, max_distance: 1500.0 }));
        }
    }
    for entity in &frames {
        if !subjects.contains(&entity) {
            commands.entity(entity).try_remove::<(GnuExhibitionFrame, FrameAlongside)>();
        }
    }
}

#[derive(Component)]
pub(in crate::bosses) struct GnuExhibitionFrame;
