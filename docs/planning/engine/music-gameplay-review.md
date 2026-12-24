# Music during play: requests, transitions and authored form

**Review:** 2026-11-29. Engine source:
`fd607443742ce6550e8cdd2370e3260e85831802`.
The supplied music-renderer files accompany superproject gitlink
`f972a9bc46e88a6fcaffb8b3405e395b0a892ccf`; this is not a separately
verified renderer checkout HEAD.

This pass follows music that players encounter: a dialogue challenge, a
boss retry and victory, a boss phase change, and two authored entrances.
It reads production source, test source and score data. It runs no engine,
native audio, synthesis or listening test. Authored span calculations do
not establish encoded-file duration or audible energy. The supplied export
does not establish which generated files the user's running game selected.

**Owner:** [music programs and owned playback](music-programs-and-playback.md).
MUS1–MUS4 and MA1 remain complete at their recorded scope. The four cuts
below extend current owners. [The work queues](../queues/README.md) retain execution order;
this review does not start a general audio replacement.

## Assessment and progress to preserve

The common music executor already supplies the main structure this work
needs. One goal selects tracks and cues. Canonical encounter attempts and
release facts reach presentation. The executor owns exact handles, bounded
groups, cancellation, retirement and completion. Prepared programs retain
accepted media generations. The director can schedule ready continuations
and allowed exits on the native clock.

Keep `2fb366d1e`: a continuation use differs from its optional deadline.
Keep the Castle Godwin and Hobford native software-capture receipts, the
ending result that survives a host stall, and playback independent of scene
pause or time scale. None of those receipts proves the new cases below.
Software capture also does not establish physical-speaker acceptance.

The remaining problem is information lost at a caller or handoff. It does
not require another director or a music graph interpreter.

| Current customer | Source-derived consequence | Cut |
| --- | --- | --- |
| Automaton dialogue requests `glider_gun` | The request has no origin room. Listening focus can erase it or attribute it to another room. | MUS5 |
| Cut-rope replay, then victory | A second focused claim can outlive the canonical boss attempt. | MUS5 |
| Marshal Gallus requests `high_noon` | Two missed admissions can make a valid held transition terminal while `duel` keeps playing. | MUS6 |
| Inugami requests Iron Toccata | The simple track loops the whole file, although the score declares an intro followed by a body loop. | MUS7 |
| GNU-ton enters his fight loop | Zero continuation fade retires the intro at its musical end, despite its authored appended ring. | MUS7 |

MUS8 is a further authoring cut. Its current example is reinforcement
music tied to a Rust wave/time rule. A typed script request for an existing
cue/state is a capability extension, not a newly reproduced shipped defect.

## MUS5 — retain the source and lifetime of a gameplay music request

### A dialogue request belongs to its issuing room

The shipped [Automaton](../../../game/ambition_content/assets/dialogue/sandbox/automaton.yarn)
and [symmetry](../../../game/ambition_content/assets/dialogue/sandbox/symmetry.yarn)
dialogue request `glider_gun` before a challenge.
[`cmd_music`](../../../game/ambition_content/src/yarn_vocabulary.rs) accepts
only a track string and writes
[`NarrativeMusicRequest`](../../../crates/ambition_conversation/src/music.rs).
That resource contains one `Option<String>`. It retains no conversation,
participant, session or live room instance.

[`release_narrative_music_on_room_change`](../../../crates/ambition_platformer2d_audio/src/music/intent.rs)
clears that slot when the *heard room definition* changes. The selector
then creates source `narrative`, attempt zero, in the currently heard room.
It cannot recover the command's origin. The release runs before selection
in the [audio plugin](../../../crates/ambition_platformer2d_audio/src/plugin.rs).

With two local rooms, a fight in the secondary room can change listening
focus and clear a valid request from the primary room. Ending that fight
cannot restore the erased request. Conversely, a secondary conversation
can fill the slot while the primary room remains heard. Departure of the
requester need not clear it, and the selector can attribute it to the
primary room. Moving between instances of the same definition also does
not change the value used by the current cleanup.

One selected soundtrack is still appropriate. Eligibility, preemption and
retirement need separate decisions. A more important request can win
without destroying a valid losing request. An absent room projection
alone also does not prove source retirement. Existing context/session
reset already clears narrative state; retain that behavior.

Use [`RunnerConversation`](../../../crates/ambition_conversation/src/ui_bridge.rs)
and the [conversation instance](../../../crates/ambition_conversation/src/instance.rs)
to retain the issuing context. They already distinguish local runners,
participants and live room ordinals. Resolve the live session through
[`LiveSessionScope`](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/session.rs).
The request needs its source, audience and declared lifetime before it
enters the existing goal reduction.

Preserve the intended room-departure behavior. The challenge's music must
continue after the dialogue closes. Do not withdraw it merely
because a runner closes. Retire it when its initiating participant leaves
the source room, that room retires, an owned replacement/clear wins, or its
context/session ends. An empty authored command clears its own slot under
an explicit replacement rule. It must not erase a newer or foreign request.
Bound storage to current room/audience slots, rather than a stack of every
past conversation.

Keep the implemented priority: radio, focused fight, other encounter,
narrative, room/day phase, provider default. The comment in
`NarrativeMusicRequest` that puts narrative above radio is stale. Correct
it with the implementation; do not change radio policy to fit the comment.

**Landed 2026-12-01.** `NarrativeMusicRequest` holds at most one request
per live room ordinal, with the requester's `SimId`. `cmd_music` keys it by
its conversation's `ConversationInstanceId` room and initiator, and an empty
id clears only that room's request. Selection reads the heard room's own
request. `release_narrative_music_with_its_source` replaces the cleanup on a
heard-definition change: it ends a room's request when that room is no
longer live or the requester left it. The context reset still clears all.
The type's comment now matches the implemented rank (below the radio).

A temporary probe in the audio crate's two-room fixture (a hall and a
chapel, one local driver in each) ran this sequence: a request in the hall;
a boss fight in the chapel; the fight withdrawn; an empty clear from the
chapel; the requester walking to the chapel and back. With the change, the
hall heard `narrative`, then the fight, then `narrative` again. The
chapel's clear left it, and the requester leaving ended it. The same probe
on the previous code lost the request for good when the fight took over.
Not covered: the Yarn command through a live two-seat conversation, two
instances of one definition, and room retirement in a native host.
Checked: `ambition_platformer2d_audio` lib 38 passed;
`ambition_conversation` lib 36 passed; `ambition_content` lib 554 passed /
2 ignored; `app_it` filters `music narrative yarn dialogue
rollback_coverage` 31 passed / 6 ignored.

### A retry entrance belongs to the canonical boss attempt

[`reset_cut_rope_attempt_on_replay`](../../../game/ambition_content/src/bosses/cut_rope/mod.rs)
reacts to an admitted replay of `you_have_to_cut_the_rope`.
`reset_cut_rope_boss_attempt` then claims the intro under `cut_rope_boss`.
The `refight` flag controls saved placement resets, but does not condition
this music claim. The claim is separate from `boss_encounter:<SimId>` and
its canonical attempt.

`release_cut_rope_music_outside_its_room` only asks whether the room still
resolves to that arena definition. It does not inspect defeat, phase or
attempt. The [canonical boss publisher](../../../crates/ambition_boss_encounter/src/music.rs)
withdraws its own source at Dormant/Death, while
[`publish_occurrences`](../../../crates/ambition_encounter/src/music.rs)
preserves other source kinds. The selector admits the custom source as a
focused track without a canonical lifecycle release owner.

Compare victory on the first attempt with victory after replay. In the
second case, the reset claim can remain and select fight music after the
canonical source ends. It can also return when a listener re-enters a
still-resident arena. The
[boss data](../../../game/ambition_content/assets/data/boss_encounters/smirking_behemoth_boss.ron)
uses the same track for its live phases; the
[arena](../../../game/ambition_map_assets/ambition_content/worlds/hall_of_bosses.ldtk)
has no fight override and an empty ambient track. The inspected victory
and reset paths supply no separate retained-victory music policy.

Let replay restore the canonical attempt and let its publisher select the
entrance. If music must start before its normal live phase, retain that
bounded entrance under the same attempt and withdraw it at its transition.
Remove the independent room-lifetime claim and its compensating cleanup
when this path replaces them. Preserve fresh entrance on retry and exact
old-attempt release. A global stop or playback watchdog does not fix this
source lifetime.

**Landed 2026-12-01: the retry claim is gone.** A request witness in the
headless cut-rope sim logged every `EncounterMusicRequest` candidate
across the first attempt, an admitted replay and the retry. The canonical
`boss_encounter:placement:hall.cut_the_rope` claim (attempt 1) is withdrawn
when the replay rebuilds the behemoth. It is claimed again at the rebuilt
Intro with a new `began` tick (1 → 404), so the retry's entrance is fresh
without help. The `cut_rope_boss` claim taken on that replay was keyed to
the replaced room instance, so here it lived two frames before the
outside-its-room cleanup released it. With the claim switched off, the
canonical candidates were identical. The claim, `CUT_ROPE_MUSIC_OWNER`,
`release_cut_rope_music_outside_its_room` with its run condition, the
music half of `reset_cut_rope_boss_attempt`, and the three tests of that
mechanism are deleted. `reset_cut_rope_attempt_on_replay` now runs only for
a "try again" re-fight's placements. Checked: `ambition_content` lib 554 passed / 2 ignored;
`app_it` filters `cut_rope behemoth boss_replay boss_lifecycle music
two_players` 112 passed / 3 ignored. The narrative
request's origin (the dialogue half above) remains open.

### Acceptance at the source boundary

Use the actual Yarn command context with two local seats. Preempt the
origin request with a fight in the other room, then release the fight and
observe the origin request again. Leave/retire the origin and verify that
it cannot return. Include a different instance of the same definition and
an old/foreign empty clear. The existing
[`a_remote_primary_body_cannot_clear_the_local_rooms_narrative_request`](../../../crates/ambition_platformer2d_audio/src/music/tests.rs)
guard covers a remote primary body, not this local runner handoff.

For cut-rope, drive admitted replay, the real rope/hazard completion and
the settled successor. Compare the resulting claims with first-attempt
victory, including another live room. The existing
[two-room cleanup test](../../../game/ambition_app/tests/two_players_two_live_rooms.rs)
proves room cleanup, not attempt completion. Extend the
[visible native music route](../../../game/ambition_app/tests/native_music.rs)
only as needed to establish the audible successor. Selection evidence and
PCM evidence remain distinct.

## MUS6 — reschedule an expired boundary without failing the musical use

Marshal Gallus's [binding](../../../game/ambition_content/assets/audio/music_cues.ron)
requests `duel` through his main phases and `high_noon` in Enrage. It uses
the default one-bar exit. Hobford's wave transitions are another caller
of the same operation.

The [adaptive director](../../../crates/ambition_audio/src/music/director/adaptive.rs)
chooses a legal future boundary from the running occurrence's transport
origin. It correctly keeps the musical use while changing `start_after`.
The [executor](../../../crates/ambition_audio/src/music/playback.rs) submits
paused voices, then checks their admission on a later observation. A host
stall *before admission* can make that boundary too late even with decoded
media and a healthy running loop.

That branch calls `failed(..., MissedStart)`. `MAX_RETRIES` is one. The
second miss sets terminal `Failed(MissedStart)`. `request` resets the
failure only when `same_use` changes; a later deadline deliberately does
not change it. `advance` then returns on the terminal outcome before it
can submit at the next valid boundary. Holding Enrage can leave `duel`
playing after normal host updates resume. This is a source-derived stress
case, not a reported listening result.

Keep three distinct lifetimes: the musical use, one selected boundary,
and a backend fault's retry allowance. An expired boundary must cancel
and account for its own pending voices, then return the still-current
transition to planning. It must not consume the permanent fault budget of
a valid loop-to-loop request. Choose a new allowed boundary with sufficient
lead; do not shift the expired boundary by an arbitrary delay.

Retain one latest target and the existing reservations. Do not submit the
same expired plan on every frame. A changed goal cancels obsolete plans.
Admission absence, source mismatch, partial failure, unexpected stop and
unresolved handles keep bounded failure handling. A finite one-shot with
no later exit still follows its authored exhaustion policy. Never create
a fresh entry or clear completed-use state just to escape this failure.

Extend
[`a_missed_native_admission_uses_the_next_allowed_exit_without_moving_it`](../../../crates/ambition_audio/src/music/director/playback_tests.rs)
from one miss to two, followed by stable updates. It uses Recording output;
its name is not evidence of device playback. Assert a later legal switch
under the same entry/use, bounded commands and cancellation of a changed
goal. Preserve real-fault retry guards and the same-product continuation
control. A native capture must stall before admission; the existing
[native stall test](../../../crates/ambition_audio/src/music/director/playback_tests/device_tests.rs)
already proves a different case, where the transition was scheduled before
the host stopped observing it.
For each new miss, stall after paused submission but before transport-origin
and resume admission. Account for the first canceled group before repeating
at the next selected boundary.

**Landed 2026-12-01 (Recording output, not device playback).** A temporary
two-miss extension of the test above reproduced the defect. The first miss
replanned the exit from 4.0 to 8.0. The second stall landed after the
replanned group's paused submission and before its admission, and the
executor went terminal with `Failed(MissedStart)`. From then on it submitted
nothing (6 voices total) and kept playing `song`, while the director planned
exits at 12.0 and 16.0. A missed boundary now cancels and accounts for its
own group, records `MissedStart` as the last terminal, and spends no retry.
The executor keeps the expired `start_after` and refuses to submit that same
boundary again, so the next submission is the director's later plan. With
the change, the second miss resubmitted at 12.0 (one group, 6 → 8 voices),
switched to `later` at that boundary, and stayed at 8 through 24 stable
updates. Absent admission, source mismatch, timeout and unexpected stop
still go through the bounded retry. The probe was removed. A native capture
that stalls before admission is still owed. Checked: `ambition_audio --features kira` lib
133 passed / 5 ignored; `app_it` filter `music` 7 passed / 3 ignored.

## MUS7 — play the authored form of the selected boss music

### Bind Inugami to the existing intro and body loop

The [Inugami encounter](../../../game/ambition_content/assets/data/boss_encounters/wolfenstein_inugami.ron)
requests simple `iron_toccata` through its live phases. It deliberately
waits 7.26 scene seconds for the head to tear off. The
[score](../../../tools/ambition_music_renderer/scores/active/iron_toccata.music.yaml)
declares an intro from bars 1–8 and a repeating body from bars 9–76.
Its playback sections are nonlooping `intro` and looping `song`, with
`band`, `keys` and `lead` groups.

The game has no corresponding cue or boss binding. The
[registry generator](../../../scripts/regen/regen_music_registry.py)
selects the whole-track file for that simple track. The
[`play_track` command](../../../crates/ambition_audio/src/music/commands.rs)
loops it because it is not declared one-shot. An uninterrupted long fight
can therefore return to the intro. Whole-track radio playback can remain
intentional; it does not supply the boss's authored body loop.

Bind the existing published section products through `GroupedLayers` and
the current `intro -> song` continuation. Keep the 7.26-second entrance.
Specify `CompleteSection` for an admitted intro if its music must continue
across the short remaining Intro scene phase. Define cold late-entry
policy without starting a superseded intro or waiting to start combat.
Keep all later fight phases on the same body occurrence. This needs a
content binding and accepted products, not new scheduling machinery.

**Landed 2026-12-01.** `music_cues.ron` now declares `iron_toccata_fight`,
linked to the published `iron_toccata` GroupedLayers products (layers
`band`, `keys`, `lead`; states `intro` → `song`). A `boss_bindings` row maps
the Inugami's Intro to `intro` and every later phase to `song`. The Intro row
keeps the default `CompleteSection`, and a cold entry after the Intro selects
the body. The encounter data no longer names a simple track per phase;
`music_intro_from: 7.26` still withholds the occurrence. The radio keeps the
whole track `iron_toccata`.

A temporary visible-host probe (Recording output, throne room, Wolfenstein
killed by a real hit) read the accepted generation `1019ae95…`: both
sections resolve to their three grouped files. The room track played until
7.38 s into the Inugami's Intro. The intro was then admitted once (8.54 s)
and kept running through Phase1 (from 10.99 s). The body entered once at
21.34 s, the intro's 12.63 s later, and played without an intro restart for
the rest of a 60 s window. A headless sim probe showed the boss occurrence
holding attempt 1 through Phase1 and Phase2. Not measured: cold
preparation (withheld entrance media), the radio control, and a device
capture. Checked: `ambition_content` lib 554 passed / 2
ignored; `app_it` filters `inugami music boss cue radio` 103 passed / 1
failed / 8 ignored. The failure is inherited and unrelated:
`every_boss_of_the_shipped_rooms_has_a_copy_in_the_hall` names a shipped
`new_car` boss with no Hall of Bosses copy (map data).

### Keep GNU-ton's appended intro ring through the chosen release

The `standing_on_shoulders_v2_adaptive` cue serves GNU-ton and the current
final-boss fallback. Its comment promises that the intro's ring fades
under the fight. The
[producer](../../../tools/ambition_music_renderer/dev/derive_standing_on_shoulders_v2.py)
and [score](../../../tools/ambition_music_renderer/scores/active/standing_on_shoulders_v2_adaptive.music.yaml)
append a two-bar ring with no authored layers after the six-bar intro.
At 88 BPM, the authored spans are about 16.36 seconds of body and 5.45 seconds of ring.
These values describe score spans, not measured encoded media or decay.

The cue still uses Inline media and supplies no playback override.
[`MusicPlaybackPolicy`](../../../crates/ambition_audio/src/music_policy.rs)
defaults continuation fade to zero. `schedule_continuation` correctly
starts the fight at the intro's musical end. But the executor uses that
same zero duration for the old group's retirement. The
[native track](../../../crates/ambition_audio/src/music/playback/native.rs)
is commanded to silence at the body boundary. A no-gap join can pass while
the entire retained ring is discarded.

Link this cue to its published `MasteredFull` products. The
[producer description](../../../tools/ambition_music_renderer/ambition_music_renderer/musicir/playback.py)
separates score-plan facts from checked encoded products. The
[native linker](../../../crates/ambition_audio/src/cue_program/media.rs)
already imports musical/file ends and retained-material facts into
[`PreparedMusicSection`](../../../crates/ambition_audio/src/cue_program.rs).
Remove copied paths and beat counts for these migrated products. Published
linkage alone does not change a zero continuation envelope.

Make the chosen continuation entry and outgoing release explicit. A
positive existing crossfade can retain the ring, but also fades in the
fight for that duration. Use it only when that paired envelope is the
intended result. To preserve a full-level fight downbeat while fading the
old ring, pass separate entrance and retirement envelopes through the
current prepared handoff. Bound the old release by the selected product's
retained/decoded end. Do not copy a derived 5.45-second constant into Rust
or change every cue's default fade.

This customer uses finite material already in the old one-shot file.
It needs no independent tail voice, new product kind or third group.
Independent release tails extracted from folded loops, pickups and bridge
overlays remain separate deferred capabilities. A higher-priority
interruption must cancel or shorten the captured old release under the
existing capacity policy.

**Landed 2026-12-01 (Recording output and preparation, not device
playback).** The cue now links its published `MasteredFull` products. In the
visible host it prepares an intro with musical end 16.36 s, file end
21.82 s and an `Appended` tail, a `Folded` fight loop and an outro; the
copied Inline paths and beat counts are gone. `MusicPlaybackRequest` carries
`release_seconds` beside its entrance `fade_seconds`, and the outgoing group
retires on the release in both the scheduled native call and the
switch-over envelope. `schedule_continuation` sets the release only for an
outgoing section whose retained material is an appended tail, bounded by the
product's file end (`file_duration - musical end`, about 5.45 s here). Every
other request keeps release equal to its entrance, and no default fade
changed.

A group retiring on such a release yields its slot. When both slots are
taken and a new request needs one, the tail is canceled, accounted, and the
new group is admitted.

A temporary director probe gave the fixture's intro a 4 s musical end, a
6 s file and an appended tail. The song entered at full level at the
boundary, the intro retired from the song's origin over 2.0 s, and it was
gone exactly at the end of its file (6.25 s on the host clock). The control
without the tail retired the intro in the same frame. A different cue
published mid-release was admitted 0.5 s later. With the yield disabled it
waited until the tail ended (1.125 s later).

Not measured: a fixture whose old post-body signal can be told apart in
PCM, a host stall at this boundary, and GNU-ton through a device capture.
Checked: `ambition_audio --features kira` lib 133 passed / 5 ignored;
`ambition_content` lib 554 passed / 2 ignored; `app_it` filters `music
gnu_ton final_boss radio` 73 passed / 5 ignored.

### Acceptance for authored form

Inspect the accepted product generation before claiming either cue works.
For Inugami, prove no start before tear-off, one admitted intro, one body
entry, and a body pass that does not restart the intro. Phase changes and
cold preparation must retain the declared policy. Keep the radio control.

For the ring, use a small fixture whose old post-body signal can be
distinguished from the incoming loop. Verify both contributions and their
envelopes after the musical boundary, then exact retirement. Voice counts
and absence of silent windows cannot prove that the old contribution
survived. Include interruption and a host stall at this existing native
boundary, then inspect GNU-ton with its accepted files. Preserve current
mastering/gains and the two-group, six-layer, twelve-voice limits.

## MUS8 — select prepared music states through authored gameplay

*First half landed 2026-12-14:* the reinforced state follows the wave
director's own fact. `EncounterWaves::reinforcements_arrived` answers when
the current wave authors a delayed mob and every mob of the wave has
spawned; `encounter_state` reads it, and the audio adapter's
`LARGE_BRUTE_DELAY_SECONDS` is deleted. A change to the goblin wave's
delays now moves the music with the brute's arrival, with no Rust edit.
The owner's unit test is
`reinforcements_arrive_when_the_delayed_mobs_have_spawned`; no native
music capture was taken. The typed script selection below remains open.
Two owner questions come first (found 2026-12-14). The per-room request
store, `NarrativeMusicRequest`, belongs to `ambition_conversation`, which
the runtime links only under its `dialogue` feature, so a script port's
adapter there would exist only in dialogue builds. And the cue catalog
that admission would validate a state against
(`AdaptiveMusicCatalogRegistry`) is initialized only by presentation
crates: a headless host could not refuse an unknown state as a windowed
one does, and a script that branches on the reply would differ between
them. Move the request store below both, and prepare the cue names
headlessly from the pack, before adding the port.

This is a bounded authoring direction after source ownership, with a
current hidden dependency and a separate script capability.
[`encounter_state`](../../../crates/ambition_platformer2d_audio/src/music/intent.rs)
selects `wave2_reinforced_state` only for wave index 1 after a Rust
`LARGE_BRUTE_DELAY_SECONDS` value of 3.5. The
[goblin encounter](../../../game/ambition_content/assets/data/encounters/goblin_encounter.ron)
authors a 2.60-second reinforcement delay; the
[wave director](../../../crates/ambition_encounter/src/waves.rs) adds its
0.70-second inter-wave delay. Those are separate authorities. Their
nominal 3.30/3.50 thresholds are not a measured audible delay.

Bind the music state to the accepted reinforcement fact, or to a deliberately
authored timing condition when advance warning is intended. Changing the
reinforcement's wave or arrival delay should not require an audio-adapter
Rust edit. Do not replace the special field with a hidden character-name
test or infer an arrival from whichever bodies are visible this frame.

The existing script entry points also stop short of prepared music states.
Yarn `music` takes a track string;
[`EncounterEffect::SetMusic`](../../../crates/ambition_encounter/src/timeline.rs)
does the same. A body `sound` effect is an SFX request. It does not grant
music-program control. Meanwhile, prepared states already express layers
and gains, and same-section changes already preserve the playing position.

Expose a typed track or cue/state selection through the same scoped
request owner. Carry provider, source lifetime and any admitted entry
policy. Resolve constant authored names during preparation; validate dynamic
values at admission. An unknown cue/state needs a clear refusal, not a
silent track-name fallback. Scripts must not receive native audio handles
or write director state directly. Retain current radio/fight/narrative
priority and the presentation-only nature of music completion.

Use the reinforcement as the first fact-to-state binding. For direct script
control, use a small calm/threat/release behavior with two instances in
different rooms. Edit a named state/binding on a prebuilt host and observe
the change without recompiling Rust. Releasing one source must preserve the
other. A held same-section state must change gains without restarting or
submitting unchanged commands. Rhai and portable requests should share the
same native contract. This does not require a universal intensity scalar,
an expression language for music or a migration of working game code.

## Structure, cost and removal

Keep the current layers of ownership:

| Fact | Native owner |
| --- | --- |
| Gameplay source, accepted phase, attempt and lifetime | Conversation, encounter and room domains |
| Eligible candidates, precedence and one selected goal | Platformer music intent |
| Score clock, section cuts and encoded product identity | Music renderer and published media description |
| Valid states, sources, gains and supported entry/release policy | Prepared music program |
| Scheduled admission, exact voices, envelopes and terminal results | Common music executor and native output |

The consolidation is to remove exceptional interpretations at these
boundaries: the global narrative slot, the independent retry claim, the
permanent failure for an expired plan, copied score facts and the hardcoded
reinforcement interpretation. Add small records or typed fields where a
fact must survive. Do not move all policies into one service.

Retain prepared indexes, shared decoded-source handles, opening plus
immediate-successor demand, bounded neighboring-room preparation and
unchanged-gain suppression. Simple tracks remain one voice. Source-scoped
requests need no scan of all game entities on each audio frame. Retained
tails count against existing groups until their native handles are released.
No CPU, memory or regeneration speedup is measured by this review.

## Recommended next audit

The later [reconciliation](remaining-gameplay-and-authoring-work.md#resolve-environmental-sound-from-the-listening-subject)
records the listener-environment mismatch, transition timing and passage
contact-delivery gaps. Those concrete contracts still need native acceptance.
They leave MUS5–MUS8 and all completed playback receipts intact.

**Accepted impact/landing and sustained-ability sound feedback.** Follow one
accepted impact or landing, and one held
ability, into authored SFX, spatial mixing and retirement. Check interruption,
body removal, two local rooms, pause and replay at the existing sound owners.
Keep accepted-hit and landing feedback already emitted by their native owners.
Distinguish a `.loop` cue name from an owned held-sound operation; inspect the
selected customer's intended lifetime before adding a port. Music cue/state
selection remains under MUS8.

The product question is whether an author can express a coherent gameplay
cue and its lifetime through data/scripts, with the correct listener and
without repeated or stale sound. Preserve accepted combat-result, effect
delivery and SFX timing receipts. Select corrections only from a concrete
native path; this recommendation does not start a general feedback framework.
