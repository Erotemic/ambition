# The final boss: the bossofthegame on the shoulders of a giant

**State:** built. The fight, the band, the music and the ending are in the game. This
page owns the design.

**Model:** GNU-ton's fight ([bosses](bosses.md#gnu-ton--standing-on-shoulders)): a rider
who is the boss, on a giant that is a mount and a stage.

Jon, 2026-11-12: *"the bossofthegame fight should mirror gnuton somewhat in
that he stands on the shoulders of giants. ... The shoulders of the giant he
stands on is a giant square robot with an electric guitar. This is the final
boss of the game, so it needs to be grand. ... There is a gate address that
goes directly to the boss dimension."*

## Who is in the fight

- **The bossofthegame** (`npc_bossofthegame`, boss id `bossofthegame`). The
  creator of the game inside the fiction: he is the Director (`director`,
  the person writing the game; Jon, 2026-11-13: "the director already
  existed (i.e. that is me)"), in the Director's own drawing, with a
  mechanical keyboard on a strap like a keytar. He is the rider and the boss: his body takes the hits. He seeks a
  worthy challenge, not a victory. He is not the Creator of the intro (the
  robot's maker, `npc_creator`).
- **Full Stack** (`npc_full_stack`, the mount). His agent at its largest
  setting: a giant square robot built like a guitar amplifier stack (a
  speaker grille for a chest, the amp head's panel of knobs for its
  shoulders, the knobs go to eleven) with an electric guitar, and a robot's
  head of the 1960s on top (Jon, 2026-11-13: "a real 60s/70s robot head"): a
  riveted chrome box, round bulb eyes, a grille for a mouth, ear bolts and an
  antenna with a lamp. It is the giant whose shoulders he
  stands on. The pun: he stands on the full stack. It is polite, eager and
  verbose ("Great question!"), and it does what it is told, not what is
  meant. It is a mount of class `giant`, like the giant GNU: it is scenery
  that a body can stand on, and the player cannot hurt it.
- **His three named agents** (Jon, 2026-11-13: "Add Gepetto, Clause and Wren
  to the fight") use the designs in `assets/concept_art/characters-main/Agents/`.
  Full Stack stays a separate giant.
  - **Geppetto** (`npc_geppetto`, the GPT parody) uses the Court Emissary
    design. He wears an ivory mask, a plum tailcoat and a top hat. A cyan
    thread loops around the hat. His eyes change shape with his expression.
    He puts his baton away when he plays rhythm guitar.
  - **Clause** (`npc_clause`, the Claude parody), the Analyst: a cream
    mask with two almond orange eyes, a crown of broad orange petals, a high
    collar with a section-sign clasp, a cream half-cape with his starburst on
    the shoulder and a crack mended in gold, a long coat, and plates over a
    violet chassis (`_clause_gear.py`). The coat is hidden while he drums.
  - **Wren** (`npc_wren`, the Qwen parody; they/them), the Generalist: a dark
    visor with golden eyes in a cream mask, swept cream hair with a crest of
    violet and gold feathers, a violet scarf, an open cream cape with their
    knot on it, and a big wrench (`_wren_gear.py`). The recipe's
    `outfit.hood` (none, down, up) and `outfit.hat` change what is on their
    head; the sheet `wren_hooded` has the hood up. Jon, 2026-12-22: the
    hood is for when they are out in an occupied dimension. In the Boss
    dimension (the band and the fight) and in the unfinished dimension they
    have the hair and the feathers. Two evenings a week they
    sit in with the inn's band in Hobford (their life in
    `npc_lives.ron`, which wears the look `npc_wren_hooded`). They are not `npc_port_wren`, the Drowned Compass's innkeeper
    (renamed Lark, 2026-11-01; its id kept).

## The band (direction, Jon 2026-11-13)

Jon: in the final battle the agents play in a band with the Boss and Full
Stack. Who plays what (a default; change it in the agents' clips and this
table):

| Who | Plays |
| --- | --- |
| The bossofthegame | Vocals and the keytar (his keyboard on its strap). The microphone is his alone: the agents are instrumentalists (Jon, 2026-11-13). |
| Full Stack | Bass (its knobs go to eleven). |
| Geppetto | Rhythm guitar (Jon, 2026-11-17). |
| Clause | Drums: the methodical one keeps time. |
| Wren | Triangle: the smallest instrument, for the model Jon gives the smallest jobs (Jon, 2026-11-17: a joke on Qwen). |

The bass is Full Stack's (2026-11-27). The path up the neck to his shoulders stays.
Each agent can play each instrument. The Boss alone has the microphone.

**How the band folds into the fight.** The agents play while he fights. A call takes the
called agent off its instrument, and the same body fights from where it played (Jon,
2026-12-22: "the same character that can just do different things"). The band goes back
to its instruments for the last solo and for his exit.

## The place: the Boss dimension

One world file, `boss.ldtk` (dimension `boss`), three rooms. The rooms are
written by `game/ambition_map_assets/ambition_content/generators/boss_stage/make_specs.py`.

| Room | What it is |
| --- | --- |
| `boss_lobby` | The arrival. The gate ring (address **LEGACY**), a ticket booth, the tour posters ("THE BOSSOFTHEGAME — FINAL TOUR"), tiered steps up to the stage door. |
| `boss_main_stage` | The arena. A wide concert stage with tiered risers, two speaker towers and a lighting truss. Full Stack stands at the centre; the Boss stands on its right shoulder, beside its head. A sign over the show reads *THE BOSSOFTHEGAME - FINAL TOUR*. |
| `boss_green_room` | Behind the stage, past the grille that opens on `boss.cleared boss_stage.bossofthegame`. The Early Early Access scene plays here. He stands a few steps from the way in. The way home is back over the stage. |

**The gate address is `LEGACY`** (Λ Ε Γ Α Χ Υ, all on the ring). It dials
straight to the lobby ring, one door from the stage. The address is
`hidden`: it is in no directory, as the brainstorm asks that the reveal can
be missed for a whole game. With `start_known: All` (development) it is
listed; with `Discovered` a traveller must learn it. Its terminal posts
`LEGAL` (home). The ring is the triangle ring.

Why LEGACY: what a retiring boss leaves. It spells on the inscription with
each letter used once.

### Open: who meets the player at the gate

The lobby has no person. Story source (private): `worlds/boss.md`, `characters/jeff-hinter.md`. <!-- cite-ok: ambition_story path -->

- A little mountain for Alice and a cave for Bob, near the lobby, and the two of them with a map of the place.
- A player who comes early by the short route meets Jeff Hinter in their place. His greeting changes, and it never
  stops, holds or slows the player. To press Interact is free, and his talk does not hold either.
- **Talk to Jeff%.** A run from a new game to the first Interact with Jeff. The game shows the time and keeps the best one.
  Only the walk past him does not count. No online list.

## How the player reaches the Boss

As in GNU-ton's hall, the way to hurt the rider is to climb the giant. Full
Stack's body is a box; its surfaces are ground:

- **Its top** (its back, `back`): a flat span from shoulder to shoulder.
  The Boss stands on its right shoulder (the saddle, 140 right of its
  middle), beside the robot's head, which is drawn over the middle of the
  top behind the playable plane.
- **Its guitar neck** (a `slope`): the neck rises from the guitar body at
  its hip to the headstock over its shoulder. A body walks up the neck to the
  shoulders. This is the hump of the giant GNU.
- **The amp's top handle and the cabinet's step** (`ledges`): one-way
  ledges on each side.

The stage is a stadium at night. Nothing on the backdrop is writing, because the game
draws some backdrops mirrored. The tour's name is a sign in the room. The tiered risers
give a second way up (Jon prefers tiered rooms to shafts).

## The fight (rewritten 2026-12-23)

Jon: *"it would be fun if I was playing guitar hero, in the fight, and your
job was to make me mess up."*

**The rule.** He plays a song at the player. Enough notes cut out of the air
(4, then 5, then 6) break his streak: he falls down for eight beats and is
open. Then he gets up, clears his stage with a blast, and plays on with all of
his nerve. A cut note also gives the player 1 health back. A blow that lands
while he plays hurts him and spoils a note on the track, but it does not break
his streak: a player who only swings at him is thrown off.

**How long it is.** `dev_checks::the_final_boss_is_played_through` plays the
fight with a plain player that cuts and jumps, and never steps out from under
the falling keys. Run it after a change to the fight: it prints the length and
the cost of each part.

**The lane.** The fight is at the height of Full Stack's top, which is also
the height of the two trusses: one level of ground about 1840 units wide with
two gaps. The floor under it is where a player lands who falls. The stage's
camera has a view of its own there, which opens to 1.7 and looks up.

**He moves.** He stands on one shoulder of Full Stack, and the knee slide
takes him to the other.

**The song's time.** Every time in the pattern is a whole beat of *Make No
Mistakes* (0.4 s). A half beat is 12 ticks, and each note leaves on a line of
that grid, which starts when he wakes, as the song does. Ticks and music both
go on through a hit stop. A pause of the game holds the record: the music runs
down, and goes on from the same place (`MusicHold`). A hand is heard on it: `show.record_stop`
and `show.record_start`. Each mistake is heard too, in both views: `show.missed_note`,
and a hole of 0.8 s where his layers were.

| Move | What it does | The answer |
| --- | --- | --- |
| The solo (`boss_solo`) | Triangle notes down the lane on the beat, at the knees or over the head. | Cut them. Or jump the low ones and stay down for the high ones. |
| The knee slide (`boss_knee_slide`) | He crosses the top on his knees. The lane he takes is marked. | Jump him. He rests at the end of it. |
| The power chord (`stack_power_chord`) | A ring of sound runs the lane both ways. It can not be cut. Two rings from the second part. | Jump it. |
| The keystroke rain (`boss_keystroke_rain`) | What he types falls beside the player, one key a beat, each place marked. | Move, or cut the keys. |
| The stage jets (`boss_stage_pyro`) | The encore. Jets stand on both trusses. | Be on Full Stack's top. |
| The last solo (`boss_last_solo`) | At 8 health: see below. | Cut it. |
| The blast | Four blows in a row while he plays, and at the end of a fall. A warning of 0.6 s round him. | Step back. |

`rhai/bossofthegame.rhai` is the whole fight, and it can be edited while the
game runs ([the recipe](../../recipes/scripted-stage-attacks.md)). The order
and the times of the moves are his row of `boss_profiles.ron`. A shot that a
swing can cut is the projectile property `clash: "cuttable"`
([hit properties](../../systems/hit-properties.md)).

## The phases

The health bar measures the Boss's resolve (90). When it runs out, he leaves
the stage.

### Intro — "Vibe Kill" (cinematic)

The stage's `entry_cutscene` (`boss_vibe_kill`), as the player comes in from
the lobby door. The lights come up from black. A banner: *THE BOSSOFTHEGAME —
FINAL TOUR*. He speaks to his agent and not to the player:

> **bossofthegame:** Okay. Full Stack. Listen carefully.
> **bossofthegame:** Kill the player. Make it right. Make no mistakes.
> **Full Stack:** Great question! Here is a five-step plan to kill the player:
> **bossofthegame:** No plan. Just do it. I'm gonna play a game for a few minutes.
> **bossofthegame:** When I look up, the player should be dead. Do not ask me for input.

While he talks the player walks along the truss to `boss_stage_opening_mark`,
520 from him, so the fight opens within reach (`actor.walk_players_to`). A
player who ends the briefing sooner has the stick where the walk is.

The fight waits for him: the stage's `BossSpawn` wakes when the briefing's flag
is set, which its end and a skip both do.

Full Stack strikes its first chord in the encounter intro (`intro_seconds`).
The name card adds *or retires* after *Until the day he dies…*.

### Phase 1 — "Make No Mistakes" (100% to 66%)

The solo, the knee slide and the power chord, one at a time, with a long rest
after the slide and the chord. A blow sends a bark (*"Hey. HEY. That's my
shoulder."*).

### Transition — "Fine. I'll Do It Myself."

Under 66% he loses patience: *"What is the hard part of killing this
player? Do I need to get Geppetto to do it?"* and then *"Fine. I'll do it
myself."* He swings the keyboard round from his back.

### Phase 2 — "Manual Override" (66% to 42%)

As the phase opens he calls Geppetto out of the band (`boss_call_geppetto`),
who fights the player with his own moves (18 health). Then he types too: the
keystroke rain spells what he says to his agent (`TYPED`). The solo mixes low
and high notes.

### Enrage — "The Encore" (under 42%)

He calls Clause (16 health) and Wren (14 health), and the stage jets fire. The solo is
sixteen beats long. It has notes on the half beat, and pairs that must be cut
or passed between.

### The last solo

Jon, 2026-12-23: required, and forgiving. At 8 health everything else stops:
the agents go back to their instruments, and no blow hurts him. He plays one
long phrase, one note at a time. Cut 11 of its notes and the last goes back at
him: he is down for thirteen beats, and the player ends it. If not, he plays it
again and needs 9, then 7, then 5. Its notes deal 2.

### The agents as fighters

Jon, 2026-12-23: *"Ultimately the 3 agents should be full smash fighters with
sweet smash moves."* Each has its own table and is on the Smash roster. What a
table does not state comes from the Smash archetype it borrows. They think with
the Smash fighter brain (level 6) and take turns at the player.

| Agent | Borrows | Its own moves |
| --- | --- | --- |
| Clause (`movesets/clause.ron`) | the brawler | Jon's comic of Clause and Fia is the reference. An open palm that sends shots back, a palm pulse that holds a body, one finger that stops a blow, a step behind and a chop that puts you to sleep for 0.8 s, and an exit through a triangle. |
| Geppetto (`movesets/geppetto.ron`) | None | Three notes in one beat, a thread to pull you in, a pedal that can launch either fighter and a wire to swing on. |
| Wren (`movesets/wren.ron`) | the sword | A dash that finds you, a full turn of the wrench, a slam that cracks the floor, and an updraft of feathers. |

Clause turns through the drawn views in each of his own moves
(`_clause_motion.py`). When he steps behind you he comes apart into lines and
together from them: the `Dissolve` move event, which any move can use. His
effects are `clause_combat_fx` and `clause_seal_fx`.

Each character has one size, its catalog row's `standing_height`, here and in
the rest of the game (Jon, 2026-12-23). The Boss is 190 cm, which is 73.5 units;
Scout is 48. The Director of Smash is the same person with his pen: his row is
a `form_of` the Boss, and keeps its own name.

#### Geppetto's moves

Watch his left hand for the thread and his right for the baton. His moves and
their timing are the same in this fight and in Smash (`movesets/geppetto.ron`);
`fighters/npc_geppetto.ron` sets percent damage, weight and movement for Smash.
One beat at 150 BPM is 24 ticks, and the three notes start eight ticks apart.

| Input | Move | How to use it |
| --- | --- | --- |
| Special | Three Part Invention | Send E, G and B in one beat. Each note starts higher and travels faster. Fire from a distance to bring the three notes together. |
| Forward special | Pull Strings | Pull the target toward the baton. On a hit, start an attack or a smash during the pull. If the thread misses, the opponent can punish the recovery. |
| Down special on the ground | Music Box | Hit low and set a pedal in front of you. It can launch twice. Either fighter can step on it after it arms. |
| Down special in the air | Broken String | Drive the baton down. The thread pulls you back a short distance. Allow room below you for the catch. |
| Up special | Fly by Wire | Strike above your head and swing on the wire. Steer toward the stage. Only the start of the lift can hit. |
| Grab | Casting Call | Catch a shield with the thread. Run first to extend the cast. In the air, the thread hits and pulls. |
| Taunt | Thank You, Goodnight | Bow to the audience. The three notes play in reverse. |

### The Early Early Access endpoint

The name card shows “Until the day he dies…” and adds “or retires” after a
pause.

On the main stage, the fight uses his resolve. When it runs out, the
encounter records the defeat and removes the boss controller from his body.
He staggers, sits down hard, talks from the floor, gets up, and walks through
the green room door. A released boss is a character like any other: he keeps
the size of the fight, and the character road draws him. The door opens on
`boss.cleared boss_stage.bossofthegame`. The Hall practice fight has its own
result and does not start this scene.

When he is beaten, the show ends for his band too (`mount_talks`, and the flag
`boss_band_rests`). Full Stack rests (`idle`; in the song he plays `groove`)
and talks from behind the play. The agents get up off their knees
(`kneel_rise`) and walk back to their instruments while the Boss makes his
exit. Then the residents take their places (`actor.retire`): Geppetto, Wren and
Clause stand at their instruments and talk, on this visit and on later ones (`dialogue/sandbox/final_boss.yarn`).

The green room scene marks the end of Early Early Access. The boss still
holds his title, and the game returns control to the player. The stage and
lobby doors remain usable.

## Music

His anthem is **Make No Mistakes** (cue `make_no_mistakes`, 2026-12-03;
`tools/ambition_music_renderer/dev/compose_make_no_mistakes.py`): arena rock
in E minor at 150 BPM, played by the band in the table above, one playback
layer per player so the fight can take one away.

| Boss phase | Cue state | What plays |
| --- | --- | --- |
| Intro | `intro` (once) | His keytar call, Full Stack's guitar answering an octave lower, stop-time hits on C, D, E, Wren's triangle. |
| Phase 1, Transition | `fight` (loops) | The riff, a verse, a climb, the chorus (the call's own cell over C, D and E minor; the keytar sings, the guitar answers), a guitar-and-keytar duel, a feedback break, and the chorus again on twin guitars. |
| Phase 2, Stagger | `called` | The same loop without Geppetto's rhythm guitar: he has put it down to fight. |
| Enrage | `encore` (loops) | The keytar solo and the chorus a whole step up in F# minor, everyone on it. The rhythm guitar stays quiet. Clause and Wren play on when they join the fight. |
| Death | `outro` | The chorus's head in F# minor, a resolution to A major, and the triangle. |

Jon's bar for it (2026-12-03): "really really good, gnutons is already
fantastic, so we would have to outdo ourselves." Edit the composer and
republish with `scripts/regen/music.sh --cue make_no_mistakes`.

## The note highway (2026-12-23)

[The note highway](../engine/note-highway.md) owns the crate.
`ambition_rhythm::final_boss` puts it in the fight.

- It is a lit 3D ramp over the LED wall, behind Full Stack's head, in the
  2.5D perspective view. That view's own camera sees it. There is no other
  camera.
- The Boss's band plays the chart of *Make No Mistakes* at the music's place.
- A mistake in the fight makes him miss the next notes on it. The guitar and
  the keytar stop in the music for that time (`MusicLayerDuck`). While he is
  down he misses all of them.
- The track takes quasar power while his solo comes at the player.
- The front rows (`boss_crowd`, a prop under each truss) wave pink for him.
  They go quiet when he misses and then roar for the player. After two broken
  streaks they are the player's.
- It reads the fight and never changes it. The 2D view has no highway, and
  every warning of an attack is on the stage in both views.

Full Stack's row follows the move of the Boss. His speaker cones follow the beat, and a
hold stops them. His box keeps its size.

## Rulings

- **Q175** (2026-11-26): Full Stack is its own agent, the giant; the three
  named agents join the fight beside it (Geppetto in phase 2, Clause and
  Wren at the encore). The spelling is **Geppetto**.
- **Q176** (2026-11-26): the bar is his resolve, and emptying it leads to a
  noncombat scene. The Early Early Access scene leaves the boss in office.
  See queue FINAL-BOSS for the full ending.

## An agent met in the world (Jon, 2026-12-23)

An agent that the player meets early, such as Wren in Hobford, fights back when
attacked and has far more health than an early player can remove (500 for Wren).
The player must be able to try, and not succeed. The boss fight states its own,
small health for the same agents; it will be tuned later.
