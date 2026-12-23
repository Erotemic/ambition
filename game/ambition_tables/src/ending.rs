//! How an activity ended, as a fact of the world that a story asks for
//! (`activity.ended <activity> <result>`).

use ambition_platformer2d::combat::events::SetFlagsRequested;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::story::activity_ended;
use ambition_platformer2d::platformer::lifecycle::{LiveRooms, RoomWrite};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

#[derive(SystemParam)]
pub struct Endings<'w, 's> {
    save: Option<Res<'w, AmbitionGameSave>>,
    tick: Option<Res<'w, ambition_platformer2d::time::SimTick>>,
    rooms: LiveRooms<'w, 's>,
    writes: MessageWriter<'w, SetFlagsRequested>,
}

impl Endings<'_, '_> {
    /// Record that `activity` ended with `result`, in place of its last
    /// result. The write is of the room `body` is in, and a rewind of that
    /// room takes it back.
    pub fn record(&mut self, body: Option<Entity>, activity: &str, result: &str) {
        let Some(save) = &self.save else { return };
        let changes = activity_ended(save.data(), activity, result);
        if changes.iter().all(|(fact, on)| save.data().flag(fact) == *on) {
            return;
        }
        let room = body.map_or_else(|| self.rooms.sole(), |body| self.rooms.of(body));
        let written = room.zip(self.tick.as_ref()).map(|(room, tick)| RoomWrite { room, tick: tick.0 });
        self.writes.write(SetFlagsRequested { changes, reply: None, written });
    }
}
