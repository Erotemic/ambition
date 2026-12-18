//! The abilities' rows in the core's read models: the recall marks' beacons
//! and the lit fuse on a thrown bomb. The read models are the core's
//! (`ambition_sim_view`); this domain states its own rows in the core's set
//! for them, `DomainFeatureRows`.

use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::{DomainFeatureRows, GroundItemsView, MarkBeaconsView};
use bevy::prelude::*;

use crate::ranged::bomb::BombFuse;
use crate::traversal::mark_recall::PlayerMark;

pub(crate) fn install(app: &mut App) {
    // Each read model is installed by the core's view plugin; a composition
    // without it has no reader of these rows.
    app.add_systems(
        Update,
        (
            rebuild_mark_beacons_view.run_if(marks_or_beacons),
            state_bomb_fuses
                .run_if(resource_exists::<GroundItemsView>)
                .run_if(any_with_component::<BombFuse>),
        )
            .in_set(DomainFeatureRows),
    );
}

/// The beacons are rebuilt while a mark exists or the view still holds rows,
/// so a room with no mark runs nothing for them.
fn marks_or_beacons(marks: Query<(), With<PlayerMark>>, view: Option<Res<MarkBeaconsView>>) -> bool {
    view.is_some_and(|view| !marks.is_empty() || !view.0.is_empty())
}

/// Rebuild [`MarkBeaconsView`]: each dropped mark, in the live room it was
/// dropped in (for a mark with no room, its player's room).
fn rebuild_mark_beacons_view(mut view: ResMut<MarkBeaconsView>, live: LiveRooms, marks: Query<(Entity, &PlayerMark)>) {
    view.0.clear();
    view.0.extend(marks.iter().filter_map(|(entity, mark)| Some((mark.pos?, mark.room.or_else(|| live.of(entity))))));
}

/// State the fuse left on each thrown bomb's ground-item row. The core
/// rebuilt the rows earlier in this frame with no fuse.
fn state_bomb_fuses(mut view: ResMut<GroundItemsView>, fuses: Query<&BombFuse>) {
    for row in &mut view.0 {
        if let Ok(fuse) = fuses.get(row.item) {
            row.fuse_left_s = Some(fuse.timer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};

    /// A mark is drawn in the live room it was dropped in, not in the room its
    /// player stands in now. The player crossed from #1 into #2 after
    /// dropping the mark. The control: a mark with no room is drawn in its
    /// player's room.
    #[test]
    fn a_mark_is_drawn_in_the_live_room_it_was_dropped_in() {
        let first = LiveRoomInstance::ACTIVATION.next();
        let second = first.next();
        let mut app = App::new();
        app.init_resource::<MarkBeaconsView>();
        install(&mut app);
        let pos = ae::Vec2::new(10.0, 20.0);
        app.world_mut().spawn((PlayerMark { pos: Some(pos), room: Some(first) }, InRoomInstance(second)));
        app.world_mut().spawn((PlayerMark { pos: Some(pos), room: None }, InRoomInstance(second)));
        app.update();
        let mut rows: Vec<_> = app.world().resource::<MarkBeaconsView>().0.iter().map(|(_, room)| *room).collect();
        rows.sort();
        assert_eq!(rows, vec![Some(first), Some(second)], "(the dropped room, the unroomed mark's player's room)");
    }
}
