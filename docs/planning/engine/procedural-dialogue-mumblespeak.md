# Procedural dialogue voices (`ambition_mumblespeak` candidate)

**State:** deferred. This page is a design record. It is not a work order.

**Execution gate (maintainer ruling, 2026-10-16):** Do not implement, prototype,
benchmark, add dependencies, add a crate, or schedule any work from this document
unless one of these conditions is true:

1. The maintainer explicitly asks to implement **this specific proposal**.
2. All other work in the `docs/planning/` engineering queue is finished. A blocked,
   paused or unassigned item is not finished.

A measurement, a near task, dialogue polish, an accessibility need or a low cost
does not open the gate.

## Source and credit

The source of the idea is **UnitOfTime**,
[*I Gave My NPCs Voices Without Recording Anything*](https://www.youtube.com/watch?v=NaW0d7Tghw0),
a video about the game Mythfall. Give this credit when you show the design, in the
implementation notes, and in the credits or release notes of the feature.

Write new DSP, text analysis and assets. Do not copy Mythfall code or audio. The
video gives no license. If third-party code, samples or a dictionary is used, check
its license and its data source, and record a separate credit.

## Design

Each speaker has a stable sound that follows the text on the screen. It does not
speak words. A listener hears a question, a pause, a shout or a whisper.

```text
line, speaker, style -> one timed reveal plan
                          -> text on the screen
                          -> phrase plan -> synthesis -> existing mixer
```

- **One clock.** The text and the sound use one reveal plan. Sound never decides
  when the dialogue continues.
- **Sound at the start of a vowel group**, not at each letter. The text selects a
  repeatable vowel.
- **Synthesis:** a buzz source, a few resonant bands, soft attack and release,
  breath noise, small variation, and a short overlap between units.
- **Identity** is pitch, vocal-tract scale and modulation together. Pitch alone is
  not sufficient. Expression is separate from identity.
- **Phrase shape:** punctuation and emphasis change pitch and pause, and the end of
  a phrase can fade.
- **Skip or full reveal stops the voice** with a short release.
- Extend the `dialogue_voiceprints` content family. Do not make a second voice
  table, and do not hide voice parameters in an effect ID.
- A game selects its own dialogue panel ([ADR 0028](../../adr/0028-dialogue-presentation-is-provider-selected.md)).
  A voice must not force one.
- Mouth shapes and gestures are optional. They read the same plan. They do not need
  speech recognition.

**Not in scope:** real speech, voice cloning, network inference, and any effect on
the simulation, saves or conversation rules.

## Candidate crates

Check versions and licenses again if the gate opens. Add one thing at a time.

| Candidate | Note |
| --- | --- |
| `bevy_kira_audio` (present) | Keep this playback path. No second mixer or device |
| `unicode-segmentation` (in the lock file) | Boundaries of visible characters. A boundary is not a sound |
| `animalese` | The nearest baseline. It brings audio samples and an older Kira. Check who owns the samples. Do not use its playback |
| `biquad` or `fundsp` | The first choice for filters. Use one |
| `pink-trombone` | Only if the simple filters do not sound good enough. Measure CPU. Credit Neil Thapen and the Rust port |
| `cmudict`, `loqui-g2p` | Only if English spelling errors are easy to hear. `cmudict` can download; never do that in the game |
| `hypher` | Hyphens are not syllables |
| `espeak-ng` | GPL. Not a runtime dependency without a license decision by the maintainer |

## Acceptance

- The same line, voice, expression and seed give the same events.
- Emoji, combined marks and mixed scripts do not split or panic. An unsupported
  script is silent or neutral.
- Voices, events, level and overlap have limits that come from profiles on weak
  devices.
- The player can set the reveal speed, show a line at once, and turn the voice off.
  The text is complete without sound.
- Listen to short A/B samples. A waveform is not evidence.

## Open choices when the gate opens

- Does the reveal pause at punctuation now, or after a comparison with the present
  feel?
- Does the game synthesize while it runs, or use a small bank of vowel units?
- Does expression come from Yarn markup or from a presentation cue?
- When the speaker changes in a line, does the voice stop or fade?
- Is a separate crate correct? It needs a pure API and a second user. Start with a
  listening test outside the game, not with a crate.
