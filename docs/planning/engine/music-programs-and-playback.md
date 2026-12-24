# Music programs and owned playback

**State:** the executor, the one-goal selection, prepared entrances, planned
transitions and strict recipes are built (MUS1–MUS7). MUS8 has one open half.
Native captures and listening checks are open.

**Current authority:** [music playback diagnostics](../../systems/music-playback-diagnostics.md)
describes the selection order, the executor and the log. The
[music renderer README](../../../tools/ambition_music_renderer/README.md)
describes `cue playback` and the exported playback facts. The
[cue catalog](../../../game/ambition_content/assets/audio/music_cues.ron) holds
the game policy. This page keeps the open work and the rules that new work must
not break.

## Rules to keep

- A request, a decoded file, an accepted voice and a sound from the speaker are
  four different facts. An instance flag does not prove sound.
- `ambition_audio` owns one playback executor. Do not add a second one, a
  simple-track resume selector, a watchdog that sends Play each frame, or a
  music event archive. A simple track is the one-voice case of the same path.
- The author names content and policy. The runtime supplies owners and
  attempts. Do not infer an owner from an archetype name.
- Do not start one missing layer later from frame zero. The full group starts,
  or the group is refused.
- Do not sum a mastered full mix with its own stems. They have different gain
  bases. Do not normalize each section alone.
- A silent layer that a later mix needs must keep its position.
- Do not parse a score, synthesize, or hash a source in the game loop.

### Unified selection removes the intermediate track

A room change selects its destination cue in the same reduction that ends the
old claim. There is no temporary simple track between them.

### Content intent

| Customer | Policy |
| --- | --- |
| Wolfenstein | Entrance, then awaken, then march. It has no victory ending |
| Inugami | A separate entrance, with an intentional delay before it. Do not remove the delay |
| Shared castle and forest cues | A compatible room change keeps the musical position |
| Restart during an ending | The new attempt replaces the ending. The old completion cannot clear the new playback |

## Contract 2 — a prepared program describes possible playback

A program is a small immutable description of sections, mix states and
supported transitions. It is not a graph interpreter. The compiler exports the
musical facts. The game owns the phase bindings, priority and late-entry policy.

- **AssetEnd** plays a complete file. It needs no tempo.
- **MusicalEnd** lets a successor start while declared audio continues.
- A loop export folds its tail into its head. That tail cannot be released
  alone. Request a separate product when an operation needs it.
- A local marker frame is the rounded global marker frame minus the rounded
  global section frame. A rounded local duration can differ by one frame.
- The accepted description and its media have one identity. A new score cannot
  change the timing of old audio.

### A continuation use is distinct from its scheduling deadline

The [system page](../../systems/music-playback-diagnostics.md#selection-owners-and-releases)
owns this rule. Do not use a deadline or a state name as an execution identity.

## Authoring interface and rejection

`--inspect-music` prints the prepared clocks, exits, gains, products and voice
needs. One strict preparer serves content compilation, direct registration and
reload. It must refuse duplicate IDs, empty sections, missing sources and
impossible continuations. It must also refuse an operation that is not
supported; it must not replace that operation with an ordinary section entry.

These operations have no support. Each one waits for an authored customer:

| Operation | What it needs |
| --- | --- |
| Pickup before a downbeat | The pickup product, sufficient lead time and native scheduling |
| Independent tail of a loop | A separate tail product or a release operation |
| Stinger or bridge over a bed | A named role, a ducking policy and a voice budget |
| Phase-preserving change across products | A declared phase relation and a synchronized start. An equal tempo is not sufficient |
| Sample-timed layer start | A common transport origin and evidence from the backend |

## Implementation cuts and deletion conditions

### MUS2 — select one occurrence-owned goal for all music

Built. Do not restore a separate adaptive or simple winner, or an ownerless
stop.

### MUS3 — prepare entrances and plan transitions on the correct clock

Built. Room preparation requests the ambient opening, the known fight entrances
and their immediate continuations. An expected fight does not hold gameplay and
has no playback claim before it starts.

### MUS8 — select prepared music states through authored gameplay

The wave music state follows the wave director's own reinforcement fact. The
script half is open.

`Yarn` `music` and `EncounterEffect::SetMusic` accept only a track name. Add one
typed track or cue-and-state request through the same room-scoped owner.

Two owner questions come first:

1. `NarrativeMusicRequest` is in `ambition_conversation`, and the runtime links
   that crate only with its `dialogue` feature. The request store must move
   below both users.
2. Only presentation crates initialize `AdaptiveMusicCatalogRegistry`. A
   headless host cannot refuse an unknown state as a windowed host does, and a
   script that reads the reply would differ between them. Prepare the cue names
   from the pack without a window.

Acceptance:

- A constant name resolves in preparation. An unknown cue or state gives a
  clear refusal, not a silent track name.
- Two sources in different rooms release independently.
- A state change in the same section changes gains and does not restart.
- An edit of a named state on a prebuilt host needs no Rust build.
- A script does not get audio handles and does not write director state.

## Native acceptance still owed

- A native capture of a stall before a loop exit is admitted: a later allowed
  exit must play.
- A native capture of the GNU-ton intro ring under the fight entrance, and of
  the Inugami entrance and body loop.
- A listening check on physical speakers. Software capture does not replace it.
- A source audit of impact, landing and held sounds: does each one stop with
  its owner?
