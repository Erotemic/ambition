# Music programs and owned playback

**State:** the executor, the selection, prepared entrances and planned transitions are
built. Scenes can select a prepared state.

**Current authority:** [music playback diagnostics](../../systems/music-playback-diagnostics.md)
describes the selection order, the executor and the log. The
[music renderer README](../../../tools/ambition_music_renderer/README.md) describes
`cue playback`. The [cue catalog](../../../game/ambition_content/assets/audio/music_cues.ron)
holds the game policy.

## Rules to keep

- A request, a decoded file, an accepted voice and a sound from the speaker are four
  different facts. An instance flag does not prove sound.
- `ambition_audio` owns one playback executor. Do not add a second one, a resume selector
  for simple tracks, or a watchdog that sends Play in each frame.
- The author names content and policy. The runtime supplies owners and attempts. Do not
  infer an owner from an archetype name.
- The full group starts, or the group is refused. Do not start a missing layer later from
  frame zero. A silent layer that a later mix needs keeps its position.
- Do not sum a mastered full mix with its own stems. Do not normalize each section alone.
- Do not parse a score, synthesize, or hash a source in the game loop.
- A room change selects its destination cue in the same reduction that ends the old claim.
- The accepted description and its media have one identity. A new score cannot change the
  timing of old audio.
- **AssetEnd** plays a complete file. **MusicalEnd** lets a successor start while declared
  audio continues. A loop export folds its tail into its head, so the tail cannot be
  released alone.

| Customer | Policy |
| --- | --- |
| Wolfenstein | Entrance, then awaken, then march. It has no victory ending |
| Inugami | A separate entrance, with an intentional delay before it. Do not remove the delay |
| Shared castle and forest cues | A compatible room change keeps the musical position |
| Restart during an ending | The new attempt replaces the ending. The old completion cannot clear the new playback |

### A continuation use is distinct from its scheduling deadline

The [system page](../../systems/music-playback-diagnostics.md#selection-owners-and-releases)
owns this rule. Do not use a deadline or a state name as an execution identity.

### MUS3 — prepare entrances and plan transitions on the correct clock

Room preparation requests the ambient opening, the known fight entrances and their
immediate continuations. An expected fight does not hold gameplay and has no playback
claim before it starts.

## Authoring interface and rejection

`--inspect-music` prints the prepared clocks, exits, gains, products and voice needs. One
strict preparer serves compilation, registration and reload. It refuses an operation that
is not supported, and does not replace it with an ordinary section entry. These operations
have no support, and each one waits for an authored customer: a pickup before a downbeat,
an independent tail of a loop, a stinger over a bed, a phase-preserving change across
products, and a sample-timed layer start.

## MUS8 — select a prepared music state

In Yarn, supply a track name to `<<music>>`, or use `<<music "cue:id:state">>`.
An empty name releases the claim. In a timeline, `EncounterEffect::SetMusic`
takes a `MusicProgram` or releases the claim with `None`.

The pack supplies `MusicStates` even without audio. If the cue or state is
unknown, the command gives a warning and keeps the previous request.
Each live room owns its requests. The director can keep playback in the
same section when the state changes. Only presentation holds audio handles.
