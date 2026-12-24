# Startup and prepared content

**State:** HELD. The startup work (P1 to P4 and P6) is done. Jon authorized it on
2026-12-07. The prepared artifact (P5) was not needed and is not started.
[ADR 0040](../../adr/0040-correctness-by-construction-and-permissive-composition.md)
owns the policy: an ordinary launch does not repeat the checks of the author.

**Ruling (Jon, 2026-10-16):** do not implement, test or measure a prepared
artifact unless Jon asks for it, or no other planning work is left. A
measurement or a nearby task does not give permission.

## Rules that the work established

- An ordinary launch does not run the whole-world content audit. The authoring
  tools and the reload run it.
- An experience prepares its world when its route is selected. The launcher and
  other games do not pay for it.
- Independent files are parsed on all cores. The texts of the published sheets
  come from one pack that is named by content (`published_cache`), because
  thousands of file opens cost more than the parse.
- Dialogue compiles, and the character digest encodes, on their own threads
  while the game starts.
- An effect sheet loads at boot only if the game always needs it.
- Tests wait for `ambition_app::app::readiness`, not for a number of frames.
- Compare two builds in one session. The same binary differs between sessions.
- Profile time off the CPU too. A CPU profile showed the file opens as parsing.
- A vendored crate in a `path` compiles incrementally and can run slower. Measure
  the simulation before you vendor a crate that it uses.

## Remaining cost

- The first query for a route builds the navigation graph of the hub in one
  simulation tick. That is the longest frame after a direct entry. To move it,
  keep the tick on which the answer appears the same.
- Bevy builds the schedule with a list of all unconnected system pairs. The
  correction belongs in Bevy.

## P5 — prepared artifact, if it is ever selected

Select one family of pure data whose preparation a player can measure.

- Use the one compiler and `ContentArtifact`. Do not write a second validator.
- Do not serialize the lowered `Any` map, a handle, an entity or a callback.
- The runtime checks format, size limits, compatibility and required sections. It
  refuses an unknown required section.
- A "valid" mark inside an untrusted pack proves nothing. The expected digest must
  come from a trusted build. `ContentFingerprint` is a content identity, not a
  security digest.
- An artifact that did not check the art (`AssetsUnchecked`) cannot claim that the
  art exists.
- A cache key has the source bytes, the dependencies, the schema and the compiler.
- Publish through the existing candidate road. A refused artifact leaves the
  current content active.
- Stop if the launch does not become clearly faster.
