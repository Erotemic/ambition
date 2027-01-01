# Enemy patterns: notice, space, telegraph, attack

**State:** built for the cast. This page owns the rules, the fields and the patterns that
other pages copy.

Jon, 2026-10-30:

> "I want to really focus on building characters that notice, space, telegraph, attack similar to hollow knight enemies. This likely requires custom posing and custom art / expression animations for some of them. And we could introduce more variants, for instance, maybe the risen conscript had a variant where they are missing legs and crawl on the ground with their arms. Maybe we have a few facists with swords or clubs. We could improve the shielded shock trooper quite a bit with improved art and posing."

## The cycle

Each enemy reads in this order:

1. **Idle or patrol.**
2. **Notice:** a held beat with a startle pose.
3. **Space:** it keeps its own range.
4. **Telegraph:** a held windup pose, distinct from idle and walk.
5. **Attack.**
6. **Recover:** a window in which it can be punished.

Two enemies differ in their pattern, not only in their numbers.

## What the engine gives a character

| Want | Where | Field |
|---|---|---|
| notice beat | `MeleeTactics::notice_s` (brute, flyer, skirmisher) | stands, facing its foe, for that long on first sight; again after losing it |
| spacing | `MeleeTactics::footsies` | holds `hold_px` out, sways, commits after `wait_s` |
| pack spacing | `MeleeTactics::waits_its_turn`, `lurk_px` | hangs back behind an ally; waits beside a foe above it |
| hit and run | `BrainProfile::retreat_after_swing_s`, `MeleeTactics::flinch_back_s` | backs off after a swing / when hit |
| pacing | `BrainProfile::attack_cooldown_s` | the gap between swings |
| telegraph length | a move's `Startup` window or an action set's `windup_s` | the time the windup row plays |
| charge | a `Set` impulse with a `HoldVelocity` event, or `Lunge(rush_px)` | warning, then forward movement while the strike is live. The controller counts that movement in the reach. |
| pounce | `Lunge(rush_px, leap_speed)` | the charge leaves the ground: an arc under its gravity |
| attack by distance | a running attack (`attack_dash` in the character's moveset file) | a body in a run reads its running attack's reach and presses it (`BrainSnapshot::running`); standing, its standing attack |
| ranged tell | `BrainProfile::ranged_volley` (skirmisher) | `windup_s` of warning before it fires |
| eyes | `BrainProfile::watches` (`watching_guard`) | notices only what is ahead and in plain sight, not all that is near |
| dive tell | `MeleeTactics::dive_tell_s` (flyer) | lined up over its foe, it hangs that long before it dives |
| drop from a ceiling | `ReleaseGrip` move event (adhesive crawler) | ends the grip at the authored time. Gravity moves the body. |
| counter, fade | `MeleeTactics::counter`, `fades` | the shock warden's answer, the spectral wolf |

## What the sound gives a character

The catalog row's `cues` (`CharacterCues`, `sfx_registry` ids), so a telegraph is heard as well as seen:

- **`notice`:** plays as its notice beat begins.
- **`tell`:** plays as each strike's windup begins, and as a windup its brain times begins (a volley's, the hang before a dive).
- **`swing`:** plays as each strike comes out, in place of the engine's whoosh (`player.slash`).
- **`hit`:** plays when a strike lands, in place of the victim's hurt sound.

The strike sounds are folded onto its moves when its kit is prepared (`moveset_prefabs::voice_moveset`), its moveset file's moves too. A move keeps a sound it authored. The beats are played by `body::play_beat_cues`, off the brain's beat edges (`Brain::beat`).

The recipes are `enemy.<creature>.notice|tell|swing|hit`. `scripts/measure/enemy_cue_reels.py` plays each row's cues in their timing. A profile with no notice time fights on first sight.

## What the art gives a character

Row names are the contract. A sheet without a row draws as before (`PinnedRow`).

- **`notice`:** pinned while the brain is noticing. A startle: head up and turned to the player, crest or frill raised.
- **`windup`:** pinned over a melee swing's startup, a skirmisher's volley windup, and a flyer's tell before its dive. A held pose is suitable for a variable-length tell. A row that matches the authored startup time can show the weapon rise and start to fall, as the Barrow Wight does.
- **`attack_side`:** the strike. It is played by the move's progress over the whole move, so the frames after the windup land on the strike and the recovery. A row alias (`ROW_ALIASES`) can name another clip, e.g. the raptor's `attack_side` is its `pounce`.

The pin system is `ambition_combat::telegraph_rows::pin_telegraph_rows` (`crates/ambition_combat/src/telegraph_rows.rs`). It runs after the fade rows, and leaves another writer's pin alone.

## The primeval trail

| creature | pattern |
|---|---|
| compsognathus | a darting pack: notices, takes turns, bites, skips back out |
| raptor | notices; backs well off after each strike; comes in at a run and pounces from ~200 px (its running attack); caught up close, it bites |
| emu | kick and run |
| ostrich, ostrich hen | strut just out of reach, then the kick, then away |
| cassowary | waits, waits, kicks hard |
| shoebill | the long stare (holds far off), then the lunge |
| pachycephalosaurus | scrapes a foot, charges about 210 px with its dome down, then stops to recover |
| triceratops | lowers its horns and paws the ground, charges about 250 px, then stops for about a second |
| dilophosaurus | coils before it spits, bites at close range, and steps back when Scout is inside its jaw reach |
| parrot, owl, swallows, vulture | hang over the player (0.25-0.6 s) before each dive, pitched nose-down, wings flared (their windup rows) |
| kiwi, chickens, penguins | skittish, or taking turns |

## Traps

- **The body must not hit before the strike.** Contact damage during the tell makes the
  player safe from the strike that follows. The jaw, the claw or the hoof does the damage.
- **A low foe and a high attack.** Scout is short. Put the live region where the picture
  comes down to him, and check both facings.
- **The reach of a run is not the reach of a stand.** A body that backs off reads its
  standing reach until it runs at its foe again.
- **A hold out of reach needs room behind it.** With a wall at its back, a body with
  `footsies` cannot get to its distance, and it never comes in.
- **A hold slows the body.** A running attack needs a real approach.

## Commodore Thermidor and his prawns

Thermidor (`npc_rival_captain`) is the lobster who boards Roo's ship in
[the Voyage of the Beagle](voyage-of-the-beagle.md). He is a `MeleeBrute`
with two attacks. `movesets/rival_crew.ron` has both.

- **Three Courses** (his running attack, so he serves it when he arrives):
  the claw goes back beside his ear and snaps; the anchor drags behind him
  and goes round low; the anchor waits over his hat and comes down into the
  deck. The warnings are 0.52, 0.64 and 0.76 s. After the first two he is
  open for 0.46 s, and after the last for 0.96 s, while he pulls at the
  anchor. Step back from the claw and the cleave, and jump the sweep.
- **Full Astern** (his standing attack, for a foe who is still within about
  107 px): he sits and coils for 0.88 s, then goes about 205 px along the
  deck tail first. After it he is dizzy for 1.18 s. Jump over him.

Until the last strike of each attack is over he has armor: a hit hurts him,
but it does not stop him, and he is drawn pale. When his colour comes back,
he is open.

Do not give him the `Fighter` brain. It was tried. `WorldView::floor_ahead`
reads one solid as the whole floor, so each joint in his deck was a ledge to
him, and he hopped beside it and did not attack.

The prawns (`npc_rival_deckhand`, `_blue`, `_tiger`) thrust a carving fork:
0.40 s of warning out of a run, or 0.52 s when they stand, then 0.6 s open.
They wait for their turn, and they step back for 0.6 s after each thrust. A
hold out of reach (`footsies`) was removed: a prawn with a wall behind it
could not get to its distance, so it never came in.

## Zorlack's star

Zorlack 65536 throws a star as wide as an arm (`oni_windmill`, `zorlack_windmill`). He spins
it for 0.66 s and throws it low. It goes out 230 px and comes back to his hand 1.40 s later.
It can hit one time each way, for 2. He is rooted until he has it. The player jumps over it
each way, or jumps it one time and goes at him. Closer than the star, he uses the cleaver.

## Open

- **Void stars have a swipe that they do not show (P2).** `npc_void_star` has
  `striker_swipe`, and its sheet has no row for it. Remove the swipe, or draw a flare.
- The rest of the missing attack poses are in
  [character combat quality](character-combat-quality.md#open).
