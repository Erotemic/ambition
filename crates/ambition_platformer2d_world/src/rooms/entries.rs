//! Which rooms the session entered on this tick.
//!
//! A room is entered on the tick its id becomes live. Two instances of one id
//! enter it once, and a room that stays live is not entered again when a second
//! player joins it. With no room live (between sessions or a world swap) the
//! memory is kept, so the room that comes back is not entered twice. During a
//! room replay only the replayed room is live, so the record holds still and
//! names no entry; the rooms are compared again on the first tick after.

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::{
    require_on_session_root, LiveRoomInstance, RoomReplay, SessionWorldMut, SessionWorldRef,
};
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt as _};

use super::LiveRoomSpecs;

/// One room the session entered: its id, and the first live room that
/// instantiates it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomEntry {
    pub id: String,
    pub room: LiveRoomInstance,
}

/// The session's room entries, on its root. Rollback state: a rewind across a
/// room change must enter the room again when it resimulates.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomEntries {
    /// The room ids live at the last look, sorted and without repeats.
    live: Vec<String>,
    /// The rooms entered on this tick, in id order.
    entered: Vec<RoomEntry>,
}

impl RoomEntries {
    /// The rooms entered on this tick, in id order, so a resimulation reads
    /// them in the same order.
    pub fn entered(&self) -> &[RoomEntry] {
        &self.entered
    }

    /// Checksum projection: the live ids, then each entry.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut out = Vec::new();
        put_u64(&mut out, self.live.len() as u64);
        for room in &self.live {
            put_str(&mut out, room);
        }
        put_u64(&mut out, self.entered.len() as u64);
        for entry in &self.entered {
            put_str(&mut out, &entry.id);
            put_u64(&mut out, u64::from(entry.room.ordinal()));
        }
        checksum_bytes(&out)
    }
}

/// The set that writes [`RoomEntries`]; a reader runs after it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct RoomEntriesNoted;

/// Give every session root its [`RoomEntries`] and write them each tick.
/// Each reader's plugin calls this; it installs once.
pub fn require_room_entries(app: &mut App) {
    if !app.is_plugin_added::<RoomEntriesPlugin>() {
        app.add_plugins(RoomEntriesPlugin);
    }
}

struct RoomEntriesPlugin;

impl Plugin for RoomEntriesPlugin {
    fn build(&self, app: &mut App) {
        require_on_session_root::<RoomEntries>(app);
        let sim = app.sim_schedule();
        app.configure_sets(sim, RoomEntriesNoted.in_set(Platformer2dSimulationPhase::Cutscene));
        app.add_systems(sim, note_room_entries.in_set(RoomEntriesNoted));
    }
}

/// Compare the live room ids with the last look and name the ones that became
/// live.
pub fn note_room_entries(
    rooms: LiveRoomSpecs,
    replay: Option<Res<RoomReplay>>,
    mut entries: SessionWorldMut<RoomEntries>,
) {
    // Through the immutable deref first: on most ticks nothing changes, and a
    // `DerefMut` would mark the record changed.
    let clear = |entries: &mut SessionWorldMut<RoomEntries>| {
        if !entries.entered.is_empty() {
            entries.entered.clear();
        }
    };
    if replay.is_some() {
        clear(&mut entries);
        return;
    }
    // Borrowed ids: on a tick with no change nothing is cloned.
    let mut live: Vec<(&str, LiveRoomInstance)> = rooms
        .live_rooms()
        .map(|(room, definition)| (rooms.rooms().spec(definition).id.as_str(), room))
        .collect();
    if live.is_empty() {
        clear(&mut entries);
        return;
    }
    live.sort_unstable();
    live.dedup_by(|a, b| a.0 == b.0);
    if live.len() == entries.live.len() && live.iter().zip(&entries.live).all(|((id, _), last)| id == last) {
        clear(&mut entries);
        return;
    }
    let entered = live
        .iter()
        .filter(|(id, _)| !entries.live.iter().any(|last| last == id))
        .map(|(id, room)| RoomEntry { id: (*id).to_owned(), room: *room })
        .collect();
    entries.entered = entered;
    entries.live = live.into_iter().map(|(id, _)| id.to_owned()).collect();
}

/// The session's room entries, read by a system ordered after [`RoomEntriesNoted`].
pub type RoomEntriesRef<'w, 's> = SessionWorldRef<'w, 's, RoomEntries>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rooms::{seat_sole_live_room_by_id, RoomSet, RoomSpec};
    use ambition_platformer2d_shared_tangle::lifecycle::{
        session_world_component, session_world_component_mut, session_world_entity, CandidateSessionRoot,
        RoomInstanceRoot, SessionRoot, SessionScopeId,
    };

    fn room(id: &str) -> RoomSpec {
        RoomSpec::new(
            id,
            ambition_platformer2d_core::World::new(
                id,
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        )
    }

    fn app_with(rooms: &[&str]) -> App {
        let mut app = App::new();
        app.add_systems(Update, note_room_entries);
        require_on_session_root::<RoomEntries>(&mut app);
        app.world_mut().spawn((
            SessionRoot(SessionScopeId(1)),
            RoomSet::from_parts_or_panic(rooms[0], rooms.iter().map(|id| room(id)).collect(), Vec::new()),
        ));
        seat_sole_live_room_by_id(app.world_mut(), rooms[0]).expect("the fixture set holds its room");
        app
    }

    fn entered(app: &App) -> Vec<String> {
        session_world_component::<RoomEntries>(app.world())
            .map(|entries| entries.entered().iter().map(|entry| entry.id.clone()).collect())
            .unwrap_or_default()
    }

    /// The memory is rollback state on the session root: a rewind that hands
    /// back the memory from before the room became live enters it again.
    #[test]
    fn a_rewound_memory_enters_the_room_again() {
        let mut app = app_with(&["hall"]);
        app.update();
        assert_eq!(entered(&app), ["hall"], "the first tick enters the room");
        app.update();
        assert!(entered(&app).is_empty(), "a room that stays live is not entered again");
        *session_world_component_mut::<RoomEntries>(app.world_mut()).unwrap() = RoomEntries::default();
        app.update();
        assert_eq!(entered(&app), ["hall"], "after the memory rewinds, the room is entered again");
    }

    /// With two live rooms (OW1), the room each player enters is entered, and
    /// a second live room of an id already live is not that id entered again.
    #[test]
    fn a_room_that_becomes_live_beside_another_is_entered() {
        let mut app = app_with(&["hall", "cellar"]);
        let definition = |app: &App, id: &str| {
            session_world_component::<RoomSet>(app.world())
                .and_then(|rooms| rooms.definition_by_id(id))
                .expect("the fixture set holds the room")
        };
        app.update();
        let first = *ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<LiveRoomInstance>(
            app.world(),
        )
        .expect("the hall is live");
        let cellar = definition(&app, "cellar");
        app.world_mut().spawn((RoomInstanceRoot, first.next(), cellar));
        app.update();
        let cellar_entry = session_world_component::<RoomEntries>(app.world()).unwrap().entered().to_vec();
        let hall = definition(&app, "hall");
        app.world_mut().spawn((RoomInstanceRoot, first.next().next(), hall));
        app.update();
        assert_eq!(
            (cellar_entry, entered(&app)),
            (vec![RoomEntry { id: "cellar".into(), room: first.next() }], Vec::<String>::new()),
            "(the tick the cellar became live, the tick a second hall did)"
        );
    }

    /// A new game that starts in the room the last session ended in enters
    /// it: a new session root is born with no memory, and a candidate
    /// prepared beside a live session leaves the live one's alone.
    #[test]
    fn a_new_session_in_the_same_room_enters_it_again() {
        let mut app = app_with(&["hall"]);
        app.update();
        let a = session_world_entity(app.world()).expect("session A is live");
        let b = app
            .world_mut()
            .spawn((
                CandidateSessionRoot(SessionScopeId(2)),
                RoomSet::from_parts_or_panic("hall", vec![room("hall")], Vec::new()),
            ))
            .id();
        assert!(app.world().get::<RoomEntries>(b).is_none());
        app.update();
        assert_eq!(app.world().get::<RoomEntries>(a).unwrap().live, ["hall"]);

        app.world_mut().despawn(a);
        app.world_mut().entity_mut(b).remove::<CandidateSessionRoot>();
        app.world_mut().entity_mut(b).insert(SessionRoot(SessionScopeId(2)));
        seat_sole_live_room_by_id(app.world_mut(), "hall").expect("B holds its room");
        app.update();
        assert_eq!(entered(&app), ["hall"], "the new session skipped its first room's entry");
    }
}
