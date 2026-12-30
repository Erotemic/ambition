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

1. **Review findings through S143.** The last open items were door lookup
   (`2ec3f73cd2`), item motion (`3410e694d8`), replay counts (`3bc5302199`),
   portal cameras and painted pages (`f3b8608bac`), and the yardmaster
   (`61b5b53540`). The owner tests and the overnight route through Clinker
   Flats passed. See [review coverage](../review-coverage.md) for leads.
   Confirm each one with its test first.
2. **Built.** Four scaled dinosaurs shed feathers on a hit. The renderer now omits the feathers
   and keeps dust and hit effects (`a93a3276`). All four sheets and their quality tiers were
   published after `2e3840be`. See `test_scaled_dinosaurs_have_no_feathers.py`.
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
9. **[Walls inside Castle Godwin, and the way out after Wolfenstein](../game/castle-godwin-walls-and-way-out.md).** (Jon, 2026-12-26.) The posters get
   walls to hang on. The lever at the end goes: the door has bars, and Morinu opens it when he is dead.
10. **[Show Wolfenstein's head in the chase](../game/wolfenstein-fight-and-aura.md#f8-his-face-is-off-the-picture-in-the-chase-open).** (Jon, 2026-12-26.)
   His face stays outside the picture, and only the blue spirits are in it. Do it before item 9: both write the throne room.
11. **Built.** A peaceful body can take damage after repeated hits without a new combat policy
    (`539a153771`). `a_harmless_body_can_be_killed` checks the animal and its rider. Passive bodies stay safe.
12. **Built.** Wolfenstein played his death on each return. His conductor now starts a body that was
    already dead on the headless row with the lights on (`a090d30377`). The guard is
    `only_a_death_in_this_room_plays_the_scene`.
13. **Robot dogs.** The walk had no travel and the legs changed sides at once.
   Renderer `681e5fd9` gives all six sheets a measured stride and a front view.
   `87ce6fde08` gives Fetch its own pace. Keep the shared dog preset.
   `test_robot_dog_gait.py` checks joint travel, foot contact and the published
   stride in both directions. The Medium capture shows each turn under control.
   `7548bf358d` keeps the paws off the ground in flight. Check the turns on patrol.
14. **[The great hall before Wolfenstein, and the look of the castle](../game/castle-godwin-walls-and-way-out.md#part-3-the-look-of-the-castle).** (Jon,
   2026-12-27.) Do it with item 9: both write the same rooms.
15. **[The front of Sybil & Associates, and the desk bell of Surprise Supplies](../game/business-dimension.md#next).** (Jon, 2026-12-27.) Art only.
16. **[Feet that fit the ground](../engine/feet-that-fit-the-ground.md).** The six subjects passed the ground contact check. Finish the other story rigs.
17. **[Guards and jail](../game/guards-and-jail.md).** (Jon, 2026-12-29: "Stop You Violated the law".)
19. **[Things are not characters](../engine/things-are-not-characters.md).** (Jon, 2026-12-29.) A leek and a news board are in the character list. Step 1 sorts the inspector and needs no Rust.
20. **[Eve uses her invisibility](../demos/eve-uses-her-invisibility.md).** (Jon, 2026-12-29.) Steps 1 to 6 are built. Next is the art (step 7).
21. **[Blinks that go where you aim](../demos/blinks-that-go-where-you-aim.md).** (Jon, 2026-12-29.) The Director and Scout. Built; Jon must feel them.
22. **[The move audit](../demos/move-audit-2026-12-29.md).** (Jon, 2026-12-29.) Eight fighters share their attacks, and 17 up specials are one push. Jon has answered: build the up specials, one fighter at a time. **All of the up specials are built** (2026-12-30), and so are [Mallory's three specials](../engine/mallory-probability-techniques.md#the-three-specials-jon-2026-12-29). The rules of the attacks are built, and a drawn swing hits where the drawing is. Seven forward smashes have a good spot. A heavy hit shows the fighter's own effect (`strong_hits` in `smash_rules.ron`). Next: to feel all of it in play. Do not design the other plain specials yet.
23. **[Sybil joins Smash](../demos/sybil-fighter.md).** (Jon, 2026-12-29.) Approved. She can be played, and three of her specials use real copies. The associates strike (step 3) and throw her up (step 6). Each associate has her own job, the grab and the throws too. The CPU's choices (step 8) are built. Next: to feel her in play.
24. **The Director at ease.** The intro card uses `casual_idle` (`99cd5f9a32`). The green room uses the same clip for the standing body (`6af6ae36` in the sprite renderer). The fight keeps `rest`. Check the three poses with the boss sheet. The lobby has no standing Director.
25. **[The two bandits](../engine/art-with-a-right-side.md).** Each cabinet keeps its lettering and fittings on both sides. The boots and attacks turn (`6928c78bf` in the sprite renderer).

Items 12 and 13 were seen again on 2026-12-29.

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
