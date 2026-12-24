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
    // Read only when a rain can begin: the pattern's apple rain, or the beat
    // between phases (the turn to phase 2 opens with one).
    let raining = scholar.active.as_ref().or(scholar.telegraph.as_ref()).is_some_and(|part| part.key == Move::AppleRain.key());
    if !raining && !scholar.between_phases {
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

pub(in crate::bosses) fn entrance_art(world: &World, context: ObservationContext<'_>) -> Option<[f32; 4]> {
    use ambition_content_modules::gnu2::{Conductor, ENTRY_WALK_ROW};
    use ambition_platformer2d::sprite_sheet::{
        boss::BossAnimFrame,
        character::{rigged::RiggedSpriteAsset, sheets::{record_for_sheet_key, try_load_spec_for_character_id}},
        SpriteContent,
    };

    let body = context.trigger::<BossConductPort>()?;
    if !body.awake {
        return None;
    }
    let conductor = world.get::<ambition_extension_host::BodyRecords>(context.scope)
        .and_then(|records| Conductor::from_record(records.get(&Conductor::KEY)?).ok());
    if conductor.is_some_and(|conductor| !conductor.needs_entrance_art()) {
        return None;
    }
    let sheet = &world.get::<BossAnimFrame>(context.scope)?.spec;
    let content = world.get_resource::<SpriteContent>()?;
    let parts = try_load_spec_for_character_id(content, sheet.parts.as_deref()?)?;
    let record = record_for_sheet_key(content, parts.base_sheet_key())?;
    let rig = RiggedSpriteAsset::baked(content, parts.base_sheet_key())?;
    let row = rig.clip(ENTRY_WALK_ROW)?;
    let bounds = (0..row.frame_count())
        .filter_map(|frame| rig.frame_extent(ENTRY_WALK_ROW, frame))
        .reduce(|bounds, frame| bounds.union(frame))?;
    let boss = ambition_boss_encounter::BossRef {
        kin: world.get(context.scope)?,
        config: world.get(context.scope)?,
        status: world.get(context.scope)?,
        unmirrored: world.get::<ae::Unmirrored>(context.scope).is_some(),
    };
    let basis = boss.render_size().into();
    let render = sheet.render_size(basis);
    let anchor = sheet.drawn_anchor(record, basis).0 * Vec2::new(1.0, -1.0);
    let scale = render / rig.frame_size.as_vec2();
    let origin = (Vec2::splat(0.5) + anchor) * render;
    // Place the art at the frame center that the renderer uses.
    let frame_from_body: Vec2 = (boss.frame_center() - boss.kin.pos).into();
    let min = bounds.min * scale - origin + frame_from_body;
    let max = bounds.max * scale - origin + frame_from_body;
    bevy::log::debug!(target: "ambition_portal::entry_art", body = ?body.size, ?min, ?max, "GNU2 entrance art");
    Some([min.x, min.y, max.x, max.y])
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

/// Frame the encounter's bodies in the room's views (Jon, 2026-12-09): the
/// scholar and the giant through the clamp and the call; from the turn to
/// phase 2 until he is beaten, the giant and the room its fists work in, so
/// a hand that comes is seen before it arrives; GNU2's entrance in the west
/// wall before the pair opens, then GNU2; and each of the two as it falls.
pub(in crate::bosses) fn frame_exhibition(
    mut commands: Commands,
    bosses: Query<(Entity, &ambition_boss_encounter::BossConfig, &ambition_boss_encounter::BossEncounter,
        &ambition_extension_host::BodyRecords, &ambition_characters::actor::BodyHealth, &ae::BodyKinematics)>,
    hosts: ambition_boss_encounter::conduct::ConductedHosts,
    mounts: Query<(&ae::BodyKinematics, Has<ae::Unmirrored>)>,
    frames: Query<(Entity, &ambition_sim_view::camera_snapshot::FrameAlongside), With<GnuExhibitionFrame>>,
) {
    use ambition_content_modules::{gnu2, gnu_ton::{choreography::arms, conductor::Conductor}};
    use ambition_sim_view::camera_snapshot::FrameAlongside;
    let mut framed: Vec<(Entity, FrameAlongside)> = Vec::new();
    for (boss, config, status, records, health, kin) in &bosses {
        if !health.alive() {
            // The hall is wide: a last blow from its far end left the fall
            // it earned past the edge of the picture. A corpse the hall was
            // built with has no fall to watch.
            let falls = matches!(config.behavior.id.as_str(), GNU_TON_ID | gnu2::GNU2_ID)
                && status.encounter.as_ref().is_some_and(|state| state.phase_elapsed > 0.0 && state.phase_elapsed < VIEW_HOLDS_THE_FALL_S);
            if falls {
                framed.push((boss, FrameAlongside { pad: FALL_PAD, ..FrameAlongside::body(None, 1800.0) }));
            }
            continue;
        }
        match config.behavior.id.as_str() {
            GNU_TON_ID => {
                let Some(c) = records.get(&Conductor::KEY).and_then(|record| Conductor::from_record(record).ok()) else { continue };
                let giant = hosts.of(boss).and_then(|giant| mounts.get(giant).ok().map(|m| (giant, m)));
                if c.frames_the_giant() {
                    framed.push((boss, FrameAlongside::body(None, 1500.0)));
                    if let Some((mount, (giant_kin, unmirrored))) = giant {
                        // The giant, and where its fists rest on each side.
                        let turn = if unmirrored || giant_kin.facing >= 0.0 { 1.0 } else { -1.0 };
                        let mut work = ae::Aabb::new(giant_kin.pos, giant_kin.size() * 0.5);
                        for shoulder in [0, 1] {
                            let rest = arms::rest(shoulder);
                            let at = giant_kin.pos + ae::Vec2::new(rest.x * turn, rest.y);
                            work.min = work.min.min(at - GIANT_WORK_PAD);
                            work.max = work.max.max(at + GIANT_WORK_PAD);
                        }
                        framed.push((mount, FrameAlongside { region: Some(work), ..FrameAlongside::body(None, 1800.0) }));
                    }
                } else if c.exhibition() {
                    framed.push((boss, FrameAlongside::body(None, 1500.0)));
                    framed.extend(giant.map(|(mount, _)| (mount, FrameAlongside::body(None, 1500.0))));
                }
            }
            gnu2::GNU2_ID => {
                let Some(c) = records.get(&gnu2::Conductor::KEY).and_then(|record| gnu2::Conductor::from_record(record).ok()) else { continue };
                if let Some((min, max)) = c.entrance(kin.size().into()) {
                    let entrance = ae::Aabb { min: min.into(), max: max.into() };
                    framed.push((boss, FrameAlongside { region: Some(entrance), ..FrameAlongside::body(None, 2400.0) }));
                } else if c.exhibition(kin.pos.y) || c.in_formation() {
                    framed.push((boss, FrameAlongside::body(None, 1800.0)));
                }
            }
            _ => {}
        }
    }
    for &(entity, frame) in &framed {
        if frames.get(entity).map_or(true, |(_, held)| *held != frame) {
            commands.entity(entity).try_insert((GnuExhibitionFrame, frame));
        }
    }
    for (entity, _) in &frames {
        if !framed.iter().any(|(framed, _)| *framed == entity) {
            commands.entity(entity).try_remove::<(GnuExhibitionFrame, FrameAlongside)>();
        }
    }
}

/// Seconds the view stays on a boss of the hall that falls: he drops from the
/// giant's shoulders, lands and says his last line.
const VIEW_HOLDS_THE_FALL_S: f32 = 4.0;

/// Room kept around the one that falls: the giant he drops from, and enough
/// past him that the easing view has him before he lands.
const FALL_PAD: ae::Vec2 = ae::Vec2::new(420.0, 160.0);

/// Room kept around each rest of the giant's fists, past it, in the view of
/// phase 2: a fist that rests there and one that leaves it are both seen.
const GIANT_WORK_PAD: ae::Vec2 = ae::Vec2::new(150.0, 140.0);

#[derive(Component)]
pub(in crate::bosses) struct GnuExhibitionFrame;
