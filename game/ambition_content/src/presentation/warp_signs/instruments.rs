//! Keep north fixed on the chart. Turn the course arrow with the view.
use super::*;
use crate::sky::{GROUND_Y, round_factor};
use ambition_platformer2d::world::rooms::RoomSpec;
use ambition_render::rendering::{
    BodySpritesPlaced, CharacterAnimation, FeatureVisual, SpriteVisualSync,
};
use ambition_sprite_sheet::character::CharacterAnimator;

pub(super) fn install(app: &mut App) {
    let point = point_ship
        .after(BodySpritesPlaced)
        .after(CharacterAnimation)
        .in_set(SpriteVisualSync)
        .run_if(bevy_system_sleep::any::<With<EnclosesRider>>());
    #[cfg(feature = "card_view")]
    let point = point.before(ambition_render::rendering::card_view::CardOutputs);
    app.add_systems(Update, point);
}

/// The nose follows travel. A turn changes only the picture of the ship.
fn point_ship(
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    ships: Query<
        (
            &ambition_combat::components::FeatureId,
            &InRoomInstance,
            &BodyKinematics,
            &ambition_mount::MountSlot,
        ),
        With<EnclosesRider>,
    >,
    mut visuals: Query<(
        &FeatureVisual,
        &InRoomInstance,
        &CharacterAnimator,
        &mut Transform,
        Option<&PreparedSpriteFrame>,
        Option<&Sprite>,
    )>,
) {
    for (id, stamp, body, slot) in &ships {
        if slot.rider.is_none() {
            continue;
        }
        let Some(def) = rooms.definition_in(stamp.0) else {
            continue;
        };
        let mut vel = Vec2::new(body.vel.x, -body.vel.y);
        if let Some(p) = Planet::with_sky(def.id()) {
            vel.x *= round_factor(p, GROUND_Y - body.pos.y);
        }
        // Keep the nose visible when the camera shows the whole planet.
        let size = views
            .iter()
            .filter_map(|view| view.frame())
            .find(|frame| frame.room == stamp.0)
            .map_or(1.0, |frame| {
                (frame.snapshot.visible_view.y / 2600.0).max(1.0)
            });
        for (visual, room, anim, mut transform, prepared, plane) in &mut visuals {
            if visual.id != id.0
                || room.0 != stamp.0
                || anim.spec.target() != crate::imagination_ship::SHIP
            {
                continue;
            }
            transform.scale *= Vec3::new(size, size, 1.0);
            if vel.length() < 45.0 {
                continue;
            }
            if let Some((sprite, _)) = PreparedSpriteFrame::select(prepared, plane, None, false) {
                let nose = if sprite.flip_x { Vec2::NEG_X } else { Vec2::X };
                transform.rotation = Quat::from_rotation_z(nose.angle_to(vel));
            }
        }
    }
}

fn position(spec: &RoomSpec, at: Vec2) -> Vec2 {
    if let Some(home) = Planet::over(spec) {
        return home.at();
    }
    Planet::with_sky(&spec.id).map_or(at, |p| p.to_space(at))
}

pub(super) fn readout(spec: &RoomSpec, at: Vec2, target: &Planet) -> String {
    let way = course::direction(spec, at, target);
    if way == Vec2::ZERO {
        return format!("{}   /   Select the next destination", target.title);
    }
    let phase = if Planet::over(spec).is_some() {
        if way.y > 0.0 {
            "Descend through cloud"
        } else {
            "Climb to the sky"
        }
    } else if Planet::with_sky(&spec.id).is_some() {
        if way.x.abs() > 0.3 {
            if way.x < 0.0 {
                "Fly left around the planet"
            } else {
                "Fly right around the planet"
            }
        } else if way.y > 0.0 {
            "Descend to the surface"
        } else {
            "Climb to space"
        }
    } else {
        "Follow the gold arrow"
    };
    let distance = (position(spec, at).distance(target.at()) - target.radius()).max(0.0);
    if distance < 1.0 {
        return phase.into();
    }
    format!("{phase}   /   {distance:.0} units to surface")
}

#[derive(Component, Clone, Copy)]
pub(super) enum Mark {
    Panel,
    Header,
    Path,
    Here,
    World(usize),
    Arrow(f32),
}

pub(super) fn hang(commands: &mut Commands, scope: SessionSpawnScope, space: &str) {
    for mark in [
        Mark::Panel,
        Mark::Header,
        Mark::Path,
        Mark::Here,
        Mark::Arrow(-1.0),
        Mark::Arrow(1.0),
    ]
    .into_iter()
    .chain(planets_in(space).map(|p| Mark::World(p.index())))
    {
        commands.spawn_session_scoped(
            scope,
            (
                WorldSprite,
                PreparedSpriteFrame::centered(Sprite::from_color(Color::NONE, Vec2::ONE))
                    .with_plane(),
                Transform::default(),
                RoomVisual,
                mark,
            ),
        );
    }
}

fn inset(width: f32) -> Vec2 {
    Vec2::new(127.0 - width * 0.5, 193.0)
}

pub(super) fn chart_point(space: &str, width: f32, point: Vec2) -> Vec2 {
    let size = Vec2::from(space_at(space).unwrap().size);
    inset(width) + (point - size * 0.5) * Vec2::new(1.0, -1.0) * (185.0 / size.max_element())
}

pub(super) fn pose(
    rooms: LiveRoomSpecs,
    pilots: Pilots,
    mut marks: Query<(&Mark, &InRoomInstance, &mut Transform, WorldSpriteRaster)>,
) {
    for (mark, stamp, mut transform, mut raster) in &mut marks {
        let flight = pilots.view_of(*stamp).and_then(|(frame, s)| {
            let ship = s.filter(|s| s.guided)?;
            let spec = rooms.definition_in(stamp.0)?.spec();
            let target = course::destination(spec, pilots.status.get(ship.entity).ok())?;
            Some((frame, spec, target))
        });
        let Some((frame, spec, target)) = flight else {
            raster.set_size_and_color(Vec2::ONE, Color::NONE);
            continue;
        };
        let snap = &frame.snapshot;
        let scale = snap.visible_view.y / TEXT_VIEW;
        let turn = Quat::from_rotation_z(snap.rotation_radians);
        let center = world_to_bevy(&spec.world, snap.center_world, SIGN_Z);
        let width = snap.visible_view.x / scale;
        let inset = inset(width);
        let chart = |point| chart_point(target.space, width, point);
        let here = chart(position(spec, frame.follow_world));
        let there = chart(target.at());
        let gold = Color::srgb(1.0, 0.78, 0.22);
        let dark = Color::srgba(0.02, 0.045, 0.09, 0.86);
        let (offset, extent, angle, color, layer) = match *mark {
            Mark::Panel => (inset, Vec2::new(228.0, 167.0), 0.0, dark, 0.0),
            Mark::Header => (
                Vec2::new(0.0, 316.0),
                Vec2::new(756.0_f32.min(width), 78.0),
                0.0,
                dark,
                0.0,
            ),
            Mark::Path => (
                (here + there) * 0.5,
                Vec2::new(here.distance(there), 2.0),
                (there - here).to_angle(),
                gold,
                0.1,
            ),
            Mark::Here => (
                here,
                Vec2::splat(10.0),
                std::f32::consts::FRAC_PI_4,
                Color::srgb(0.1, 1.0, 1.0),
                0.3,
            ),
            Mark::World(index) => {
                let p = &PLANETS[index];
                let selected = p.sky == target.sky;
                (
                    chart(p.at()),
                    Vec2::splat(if selected { 15.0 } else { 10.0 }),
                    0.0,
                    if selected { gold } else { Color::WHITE },
                    0.2,
                )
            }
            Mark::Arrow(side) => {
                let way = course::direction(spec, frame.follow_world, target);
                let dir = (turn.inverse() * Vec3::new(way.x, -way.y, 0.0))
                    .truncate()
                    .normalize_or_zero();
                let ship = (turn.inverse()
                    * (world_to_bevy(&spec.world, frame.follow_world, SIGN_Z) - center))
                    .truncate()
                    / scale;
                let distance = (135.0 / scale + 30.0).max(62.0);
                let offset = ship + dir * distance + dir.perp() * side * 6.0;
                (
                    offset,
                    Vec2::new(19.0, 5.0),
                    dir.to_angle() - side * 0.75,
                    if way == Vec2::ZERO { Color::NONE } else { gold },
                    0.4,
                )
            }
        };
        transform.set_if_neq(
            Transform::from_translation(center + turn * (offset * scale).extend(layer - 0.6))
                .with_rotation(turn * Quat::from_rotation_z(angle)),
        );
        raster.set_size_and_color(extent * scale, color);
    }
}
