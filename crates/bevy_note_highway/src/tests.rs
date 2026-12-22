use super::*;
use crate::core::{Beat, Note, NoteKind};

fn chart() -> Arc<Chart> {
    let note = |time, lanes, sustain| Note { time, lanes, sustain, kind: NoteKind::Strum, star: false };
    Arc::new(Chart {
        title: "Test".into(),
        lanes: 5,
        duration: 20.0,
        notes: vec![note(1.0, 0b1, 0.0), note(2.0, 0b110, 1.0), note(3.5, 0b10000, 0.0)],
        beats: (0..40).map(|i| Beat { time: f64::from(i) * 0.5, bar: i % 4 == 0 }).collect(),
        sections: vec![],
    })
}

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, NoteHighwayPlugin))
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(HighwayStep(Some(1.0 / 30.0)));
    let mut performer = Performer::flawless();
    performer.fumble(3.4, 0.2);
    let highway = app.world_mut().spawn((Highway::new(chart()), HighwayPerformer(performer))).id();
    (app, highway)
}

fn show(app: &mut App, highway: Entity, seconds: f64) -> Vec<RunEvent> {
    app.world_mut().get_mut::<HighwayClock>(highway).unwrap().0 = seconds;
    app.update();
    app.world_mut().resource_mut::<Messages<HighwayEvent>>().drain().map(|event| event.event).collect()
}

/// The song plays to its end, and nothing of the notes stays on the track.
#[test]
fn a_track_plays_its_song_and_clears() {
    let (mut app, highway) = app();
    let mut events = Vec::new();
    app.update();
    let empty = {
        show(&mut app, highway, 0.0);
        app.world().entity(highway).get::<Children>().unwrap().len()
    };
    for frame in 1..=(16 * 30) {
        events.extend(show(&mut app, highway, f64::from(frame) / 30.0));
    }
    assert_eq!(
        events,
        [
            RunEvent::Hit { note: 0 },
            RunEvent::Hit { note: 1 },
            RunEvent::HoldEnded { note: 1 },
            RunEvent::Missed { note: 2, streak: 2 },
        ]
    );
    let left = app.world().entity(highway).get::<Children>().unwrap().len();
    assert!(left <= empty + 2, "{left} parts are on the track, {empty} at the start");
}

/// A host that draws nothing still plays the run.
#[test]
fn a_host_without_a_renderer_plays_the_run() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, NoteHighwayPlugin));
    let highway = app.world_mut().spawn(Highway::new(chart())).id();
    assert_eq!(show(&mut app, highway, 1.5), [RunEvent::Hit { note: 0 }]);
}
