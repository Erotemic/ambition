# bevy_note_highway

The scrolling track of a rhythm game for Bevy 0.19, as lit 3D geometry in the
host's own scene. The crate does not know the game that uses it, and it does
not own a camera, a light or a sound.

| Crate | Concern |
|---|---|
| `bevy_note_highway_core` | The rules, with no Bevy: `Chart`, `Run` (hits, streak, score, crowd, star meter), `Performer` (who plays the notes) and `Platter` (a song position that stops and starts with a record scratch). |
| `bevy_note_highway` | The Bevy plugin: the track, the notes, the fret targets and the fires. |

## Using it

```rust
app.add_plugins(NoteHighwayPlugin);

// In a 3D scene with a camera and lights:
commands.spawn((
    Highway::new(chart),
    HighwayPerformer(Performer::flawless()),
    Transform::default(),
));

// Each frame, before `HighwaySystems::Play`:
clock.0 = song_seconds;

// What happened, after `HighwaySystems::Play`:
for HighwayEvent { highway, event } in events.read() { /* sounds, effects */ }
```

The notes come from -Z to the fret targets at Z = 0. One lane is one unit
wide. Place, tilt and scale the track with its `Transform`. Give the entity
`RenderLayers`, and every part of the track is on them.

`HighwayLook` sets the lane colours, the speed, the length and the pictures of
the board and the fire. Without pictures the crate uses plain ones.

The drawing knows no rules. It reads a `HighwayTrack`: the chart, the state of
each note, the buttons that are down, the multiplier's colour and the quasar
power. A `Highway` has a `Run`, and the run writes its track. A host whose own
rules own the notes (a move in a fight, a cutscene) spawns the track alone:

```rust
commands.spawn(HighwayTrack::new(chart));

// Each frame, before `HighwaySystems::Draw`:
clock.0 = seconds;
track.notes[index] = NoteState::Hit;
events.write(HighwayEvent { highway, event: RunEvent::Hit { note: index } });
```

The clock can go backward. The track then goes back, but no note is played a
second time.

A performer is a script today. Judged player input is NH2 of
`docs/planning/engine/note-highway.md`.
