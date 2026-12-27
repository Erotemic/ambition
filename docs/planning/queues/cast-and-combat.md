# Agent 3: cast and combat

**In hand:** nothing.

**Result:** the fights and companions of the first act are readable, fair and
different from each other.
**Works in:** `ambition_combat`, character brains, move tables, boss scripts
and modules.
**Owners:** [combat quality](../game/character-combat-quality.md),
[fighters in Ambition](../game/smash-fighters-in-ambition.md) and
[bosses](../game/bosses.md).

## Items

**Taken, 2026-12-26 evening, by the toothbrush session and its sub-agents:** items 1 to 11. Items 2, 3 and 5 to 10 go to one
sub-agent (the only writer of `evil.ldtk`), items 4 and 11 to the combat sub-agent, item 1 to a third. Ask before you start one.

1. **Settle the [open review findings](../static-code-review.md),** S112 to S121. Start with S112 (the grid menu's ◀ and ▶).
   Confirm each one with its test first.
2. **Only a feathered animal sheds feathers.** (Jon, 2026-12-26.) The feathers are not a game effect. The art tool paints them into
   the `hurt` and `death` rows. `BirdFx` (`targets/characters/_bird_fx.py` in the sprite renderer) was made for birds, and four dinosaurs with
   no feathers use it: `triceratops`, `pachycephalosaurus`, `dilophosaurus` and `compsognathus`. Read from source; 99%.
   - Pass `feathers=()` in the `BirdFx(...)` call (triceratops) and the `ratite_fx(...)` calls (the other three). In `BirdFx._front`, draw `fx.feathers` and `fx.drift` only when
     `feather_names` is not empty. Without that check an empty list divides by zero.
   - Keep `fx.hit` and `fx.dust`: the blow still shows. Do not change the birds. The raptor has feathers but no burst; leave it.
   - Test: `hurt` and `death` of the four draw no feather glyph, and the chicken still does. Publish the four sheets.
3. **A dead person lies still.** (Jon, 2026-12-26: "their head bobbing up and down".) The game plays `death_idle` in a loop after the death row
   (`crates/ambition_sprite_sheet/src/character/animator.rs`). For each generated person that row turns the head by 2 degrees and back every
   0.8 s: `chargen/motion.py`, `_seq("death_idle", 4, 200, True, ...)` in the sprite renderer. Read from source; 95%.
   - Make it one pose: `_seq("death_idle", 1, 200, True, _cycle([k.lying(face_up=True, blink=1.0)]), cat="reaction")`. It is the last pose of
     `death`, so nothing jumps. Leave `prone_*`, `sleep` and `trip_idle`: those people are alive.
   - The Risen Conscript and the Crawling Conscript twitch a hand on purpose (`death_idle` in `evil_zombie.py` and
     `evil_zombie_crawler.py`). Jon saw it on 2026-12-26 and it looks wrong. Remove both.
   - Do not change the game's loop. A wreck that smokes needs it.
   - About 35 hand-made characters also have a `death_idle` of 4 to 8 frames. Compare their frames: a head, a chest or an eye must not move. Smoke,
     sparks and slime can. Those of the Barrow machines return one dead pose already.
   - Publish each generated person again. This is many sheets, so do it with the next large publish.
4. **[The Risen Conscript digs himself out again](../game/conscripts-dig-out.md).** (Jon, 2026-12-26.) Do item 3's two conscripts with its art.
5. **Booties for the spectral wolf.** (Jon, 2026-12-26: "All dogs need booties in the Nazi dimension.") It is the only dog placed in
   `evil.ldtk` without them: the attack hounds and the four pets have them. Read from source; 99%.
   - `dog_looks.py` (sprite renderer) fits boots to the hound's paws, and the wolf has the hound's bones and the same paw names. Add
     `evil_spectral_wolf` to its `TARGETS`. The wolf's module has only `render`: give it a `publish(target, doc, metadata, out_dir)` as the hound's has,
     and use that path in `entry`. The boots must fade with the wolf, so draw them before `opacity` is applied.
   - Point the `manifest` in `npc_evil_spectral_wolf.ron` at the new sheet. Keep the barefoot one as `npc_evil_spectral_wolf_barefoot`, as the hound does.
   - Look at `springtime_pic_leader_hound` too: Blondie wears booties by the law of the place.
   - The game has no rule that puts booties on a dog that comes along with Scout. If one can come, it must change to its `_booties` character there.
   - Test: each placed character of `evil.ldtk` with the tag `dog` or `wolf` uses a sheet with `booties` in its name. Wolfenstein is a man in part and
     a boss: leave him.
6. **Make the crypt gate on the Searchlight Moor a door.** (Jon, 2026-12-26: a crypt with a door that you cannot go into, and a ladder
   that rises above it.) Read from source; 90%. The gate (`moor_crypt_gate`) is drawn as an open doorway with steps, but the way in is a hole in the
   floor below it. Its ladder starts 64 px **above** the floor, in front of the doorway. Up at the door climbs that ladder to nowhere; only Down goes in.
   - In `generators/evil_moor/make_specs.py` make `moor_crypt_stair` a `door(...)` at x 2290 on `FLOOR`, and one solid floor from the bog to the east edge.
   - In the crypt make `crypt_up` a `door(...)` at x 1488 on `CRYPT_FLOOR`, and one ceiling. Remove the two `Climbable` paints of the pair (`main`), and see that
     the old cells go. Keep both ids: `dev_checks/the_searchlight_moor.rs` uses them.
   - In `crypt_room` (`evil_inn_props.py`) the dark shaft at x 1488 to 1536 becomes a doorway 96 high with steps that go up. The gate's picture is right.
   - Correct the two comments that say "no door". Look at the ladder of plot 13 in the allotments: it has the same 64 px, but over an open
     hole, so it can be right.
   - Walk it both ways with the player's inputs, and look at both rooms.
7. **The armband for the people of the Evil dimension.** (Jon, 2026-12-26: they all need it, "for the most part".) The guards, the conscripts, Floyd
   and Dr. Strangecharm have it. The 18 generated residents do not. Read from source; 99%.
   - Twelve are `family: crew`: `castle_dunmore`, `castle_hargreave`, `castle_osgood`, `castle_quill`, `castle_sprocket`, `evil_bellows`, `evil_crabbe`,
     `evil_crumb`, `evil_gudrun`, `evil_mudge`, `evil_prentice` and `evil_tobias`. Give eleven of them the three lines that `dr_strangecharm.chargen.yaml` has under
     `outfit`: `sleeve_band_side: right`, `sleeve_band_color: '#b82428'`, `sleeve_band_mark: castle_godwin`.
   - Quill gets none: he is a prisoner. That is the default until Jon names other exceptions. Do not choose more.
   - Six are `family: toon`: `springtime_cartouche`, `springtime_frith`, `springtime_laurel`, `springtime_smudge`, `springtime_thorne` and `springtime_kerchief`. That
     family (`chargen/toon/figure.py`) ignores the three fields. Draw the band there first, on the upper sleeve and with the toon pen, then add the lines.
   - Use only the invented mark (`evil_faction_mark.py`), never a real symbol. Dogs and machines wear none.
   - Look at the rolled sleeves, and at Bellows and Hargreave, whose clothes are also red. The band must stay on the same arm when the person turns.
   - Publish these sheets with those of item 3.
8. **Hobford's music out of Castle Godwin.** (Jon, 2026-12-26: "much too happy music".) Five rooms play `doves_of_the_commons`, the bouncy G major
   tune of Hobford: the kitchens, the complaints office, the workshop, the cells and the guild room. Read from the map; 99%.
   - Change `music=` in `generators/castle_kitchens/make_specs.py` (map repo) and generate the rooms again. The tracks exist. First choice, for Jon to
     hear: `oppressive_crush` in the workshop and the complaints office, `vault_in_the_dark` in the cells, `crooked_lantern` (a hushed waltz in E minor)
     in the kitchens and the guild room.
   - The tune's own description says that it is also for "Castle Godwin's back rooms". Correct that in `dev/compose_doves_of_the_commons.py` (music renderer).
   - Springtime's rooms have `artists_guild_chiaroscuro`, the Art dimension's waltz, as `music_track` (`STREET_MUSIC`). It plays only when the city's own song
     is not published. Use `oppressive_crush` there, so that a missing song is not a happy one.
   - Do not change the city's own waltz: it is pleasant on purpose ([the music of Springtime](../game/springtime.md#the-music)).
   - Test: no room of `evil.ldtk` has a `music_track` that a room of `fantasy.ldtk` plays, except `vault_in_the_dark`.
9. **[Walls inside Castle Godwin, and the way out after Wolfenstein](../game/castle-godwin-walls-and-way-out.md).** (Jon, 2026-12-26.) The posters get
   walls to hang on. The lever at the end goes: the door has bars, and Morinu opens it when he is dead.
10. **[Show Wolfenstein's head in the chase](../game/wolfenstein-fight-and-aura.md#f8-his-face-is-off-the-picture-in-the-chase-open).** (Jon, 2026-12-26.)
   His face stays outside the picture, and only the blue spirits are in it. Do it before item 9: both write the throne room.
11. **A harmless body can be killed again. Small: do it first.** (Jon, 2026-12-26: "I can't seem to kill" a Dune Strandbeest.) Since `0bc079e270`
   (2026-12-25) nothing the player does can hurt it. Read from source; 97%.
   - A peaceful body is a `CombatStanding::Bystander`: a hit gives a flash and a bark, and no damage. Three hits made it hostile, and then it took damage. That
     commit rightly stopped a body with no attack from getting a fighter's policy, so it never turns hostile, and so it never takes damage.
   - It is so for each character with no attack, no harmful touch and no `provoked_profile`: the three strandbeests, the hens, sheep, cows, rabbits, camels, the house dogs and more
     (about 160 rows, about 60 of them placed outside the Halls).
   - Do not undo the commit. Give `CombatStanding::of` (`ambition_combat/src/components/actors.rs`) the body's `ActorAggression::provoked()`, and add a standing
     `Harmed` for a peaceful body that is past its strike threshold: `takes_damage` is true, `is_combatant` is false. The strikes are counted already, before
     the exit for a body with no policy (`body/aggression.rs`). It stays peaceful, keeps its brain and does not chase. A `Passive` body stays unhurt.
   - Callers: `body/damage/actor_hit.rs` (the damage gate) and `body/actors/update.rs`. Correct the comment on `Bystander`.
   - Test: three hits, then `max_health` more, kill a `strandbeest_dune`; it never turns hostile; it stays dead by its respawn policy; two hits do no damage. Do the
     same with a player on its back: he gets off and is not hurt.

Then take a new fight from the owners' pages, or ask.

Write a new fight in Rhai first. Use a native module only for a cost or a
capability that a script cannot meet, and say which.

Roster-wide polish can start now. It is not an item here yet: its open work is
in [combat quality](../game/character-combat-quality.md).

## Acceptance

- Each fight has a headless trace with the starting kit of that story part.
- Each strike shows where it will land before it lands.
- A character without a player at the controls uses the same body and moves.

## Requests

None.
