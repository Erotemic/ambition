use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::{PropSpec, RoomSpec};
use ambition_sprite_sheet::{
    SpriteContent,
    prop_sheets::{PropContactFrame, PropSheets},
};
use bevy::{
    ecs::system::SystemParam,
    prelude::{Commands, Entity, Res, World},
};

pub(crate) fn in_reach(feet: ae::Vec2, floor: ae::Vec2) -> bool {
    feet.distance(floor) <= 12.0
}

pub(crate) fn face_point(commands: &mut Commands, body: Entity, from: ae::Vec2, point: ae::Vec2) {
    let side = point.x - from.x;
    if side.abs() > f32::EPSILON {
        commands.queue(move |world: &mut World| {
            if let Some(mut kin) = world.get_mut::<ae::BodyKinematics>(body) {
                kin.facing = side.signum();
            }
        });
    }
}

#[derive(SystemParam)]
pub(crate) struct PropContacts<'w> {
    sheets: Option<Res<'w, PropSheets>>,
    sprites: Option<Res<'w, SpriteContent>>,
}

pub(crate) struct PlacedContacts<'a> {
    frame: PropContactFrame<'a>,
    prop: &'a PropSpec,
}

impl PropContacts<'_> {
    pub(crate) fn named<'a>(
        &'a self,
        room: &'a RoomSpec,
        name: &str,
    ) -> Option<PlacedContacts<'a>> {
        let prop = room
            .props
            .iter()
            .find(|prop| prop.name == name || prop.id == name)?;
        self.placed(prop)
    }

    pub(crate) fn placed<'a>(&'a self, prop: &'a PropSpec) -> Option<PlacedContacts<'a>> {
        let frame = self.sheets.as_ref()?.contact_frame(
            self.sprites.as_deref()?,
            &prop.kind,
            prop.draw,
            prop.size,
        )?;
        Some(PlacedContacts { frame, prop })
    }
}

impl PlacedContacts<'_> {
    pub(crate) fn point(&self, name: &str) -> Option<ae::Vec2> {
        let local = self.frame.point(name, [self.prop.flip_x, self.prop.flip_y])?;
        Some(self.prop.pos + ae::Vec2::from_angle(self.prop.rotation_radians).rotate(local))
    }
}
