# Moveset design constraints

**State:** live. §1 and the rules of the kits are the design contract. §2 and §4 keep what Jon said. Nearly all moves
outside §1 are open to replacement. Keep attribution, character identity and the game-wide rules, not
provisional output.

## 1. Current design constraints

Keep the concepts below. Rework mechanics, timing, geometry, animation,
rigs, effects and sound as necessary to make them good. Only an explicitly
named button is fixed. No old numeric tuning is protected. Other moves,
including ones listed in historical feedback, may be replaced. The list
is not a claim that all these moves currently work or even exist.

| Fighter | Required concept | Quality target / freedom |
| --- | --- | --- |
| Performer | Trapdoor (down-B in current kit) | Descend through a trapdoor, move below the stage and emerge in a damaging firework display. Preserve the theatrical concept; improve the execution and tune the limits. |
| Pirate Admiral | Burning flying shark (up-B in current kit) | Summon, mount and ride a burning flying shark as a mobility/recovery move. Keep the mobility identity; tune or rebuild the implementation. |
| GNU-ton | Portal recovery (up-B in current kit) | Recover through a portal pair. `gnu_ton.ron` already authors `smash.portal_pair`; verify actual travel and return to support. |
| Alice | Portal recovery (up-B in current kit) | She can share the portal concept with GNU-ton. `alice.ron` already authors `smash.portal_pair`; improve it and make it usable. |
| Mary-O | Close reference to Mario | Study Mario's movement, normal/aerial attacks, specials and motion in Melee and modern Smash. Retain Mary-O's identity; repair or replace her kit and art to make the reference work. Do not copy assets or source. |
| PCA | Glider attack | Must launch a glider, on neutral B (Jon, 2026-12-29). His up special is a spaceship. |
| Projectile Polygon | Mewtwo-like charge ball | A variable-charge ball with useful storage and release behavior. The present execution is not a constraint; rework it freely. |
| Officer | Pistol and patrol car | Draw the pistol on neutral-B. Ride the car on side-B. Both forms use the same controls. |
| Oiler | Down-B transformation | Transform between caster and heavy close-range brawler. Buff is a different style, not a stronger form. Other attacks in either kit are open. |

If a new decision explicitly protects another concept, add it here. A
mention or suggestion in a source comment does not do that automatically.

### The look of Eve's moves

Eve is light, evasive and observant. Her blows are quick and exact, not large energy
attacks. Keep her purple clothes, brown curls, blue eyes and gold trim. The accents are
ivory, soft gold, rose, lavender and pale cyan. They look iridescent, not like fire. She
has no large permanent aura.

- The concealed look is the row `eve_camouflage` of `looks.ron`, with the shader
  `engine:glass`. It draws facets in her own picture. It does not bend the background: see
  [scene color refraction](../engine/scene-color-refraction.md).
- The move clock drives the accents. They show motion, not a hit. She must be readable
  with the accents off.
- A spark shows an accepted contact, at the contact of the victim. A miss has no spark.
- A dash copy of a concealed Eve must not be opaque.
- Do not change reach, hit volumes or timing to agree with the art.
- Her combat poses use a three-quarter view. They do not turn the stage.

### Mallory: the butterfly effect

Jon, 2026-12-29: "Side B is interesting. I like the Mallory direction."

A small difference grows into a large one. Her sign is the Lorenz butterfly, drawn in thin
bright lines. It is never a living insect. Nothing is random: the same input gives the same
result. Malice and Heart of Gold have these specials. The Analyst keeps her push.

- **Neutral B:** two seeds start almost together and diverge. Their turn rate has a limit.
- **Side B, Divergence:** there are two of her, and the stick picks the real one. A CPU foe
  must not know which one is real.
- **Down B:** a butterfly multiplies, up to eight. A grab closes one.

The rows are in `mallory.ron` (`twin`, `smash.diverging_seeds`, `smash.butterflies`).

### Rules for an up special

Jon, 2026-12-29: "Up Bs in general in the game are all pretty boring and very samey."

- No two fighters go up in the same way.
- The plain version reaches the ledge with no skill, speed or timing. A clever use gets more. ("The basic unpowered
  version needs to be able to get you to the ledge.")
- It catches an edge beside it while it rises.
- The CPU can read its height and its drift from the move.

| Fighter | Idea | What Jon said |
|---|---|---|
| PCA | The Lightweight Spaceship of the Game of Life | "a spaceship is better for an up B, because he uses the glider as his regular B" |
| Mallory | Two loops of the chaos butterfly | "yes, please" |
| Emmy | Conservation: the speed that she has at the press becomes height | the plain version must reach the ledge |
| Carl Stargan | A slingshot round a small planet | "great" |
| Ramen Nujan | Hops of 1, 1/2, 1/3 ... | |
| Wren | Wing beats with feathers and living butterflies | "should have like 3 or 4 jumps" |
| Zorlack (Shadow Oni) | He burns and flies | "surrounded by flames in like a Dragon Ball Z sort of way. And it should be red fire, not necessarily black fire. Maybe a little bit of black fire." He must have control over it and get round the edge |
| Oiler | The geyser | "needs new art, or at least better rendered art" |
| Goblin | A bent rocket | "great" |
| Galwah | Three vaults on nested roots. The player picks each sign | Approved. "The mathematics determines what the player can do." |
| Clause | He leaves by the triangle | "can also be buffed" |
| Projectile Polygon | The recoil of a real shot | "looks good" |
| Pugnacious Polygon | The long uppercut takes the foe with it | "looks good" |
| Pointed Polygon | A spin that rises as it turns | "I like the Link sort of one" |
| GNU-ton | His portals, and a pull toward the exit | "That's actually kind of cool" |
| Alice | Her portal, unchanged | "Already fine." |

Butterflies: those of Mallory are the Lorenz curve, never an insect. Those of Wren are living ones.

### Rules for a fighter's attacks

Jon, 2026-12-29: "a lot of them have pretty weak, boring hitboxes and probably weak special effects."

Give a fighter one rule for the whole set, not 13 inventions.

| Fighter | Rule |
|---|---|
| Admiral | A cutlass: long and slow. The tip does more, the hilt less |
| Oiler | Tools, and oil. A low hit leaves a slick on which feet slide |
| Goblin | Short, quick and low. The third hit in a row is a bite that holds |
| Emmy | Symmetry. Each blow hits on both sides |
| Carl | Small planets circle him. The hit is where the planet is |
| Patent Clerk | Late. A weak hit now, and an echo in the same place |
| GNU-ton | Weight. His hits send foes down |
| Ramen Nujan | He writes symbols. Each stays in the air and still hits |

- A swing moves: its boxes follow the drawing (`move_timing_over`).
- A blade tip or a heel has a second, smaller box with more damage and its own sound.
- A strong hit has a longer pause, a small shake and its own effect.
- Each fighter has one colour and one shape of effect.

### A blink goes where the player aims

Jon, 2026-12-29, on the Director and Scout: "we need to make those blinks much better in terms of the feel and
controllability of where they go and sort of how far they go, and if they will snap to the ledge if you're a little
bit off."

- A tap goes the full distance. A hold shows a mark, and the stick moves the mark. The mark and the arrival use one
  forecast (`forecast_directional_teleport`).
- The ledge assist compares the feet with the lip, not the middle of the body. A held aim gets no turn.
- The whole body is swept. It does not come back to its start when there is a free place on the way.

### Eve hides inside her moves

Jon, 2026-12-29: "A down b that turns invisible does nothing in a smash game."

- Each concealment is a part of a move, is short, and ends with her in view (`smash.conceal`).
- There is always a sign of her: the glass, and dust at her feet.
- She has no protection while she is hidden. A blow that finds her does more damage.
- A CPU that is not near her loses her place.
- Her neutral special, Prism, must be a sight. Jon: "it should also have some sort of visual interesting effect".

### Open

- Pointed Polygon: a low spin on the ground that the player can charge.
- Eve: a pose for the break of her image.
- The neutral, side and down specials of the plain fighters. Jon decides these with an agent. Do not design them
  before.

## 2. Historical feedback (not current constraints)

This feedback gives ideas and attribution. It does not stop the replacement of a move outside §1.

| fighter | move | what he asked for | note |
|---|---|---|---|
| Pirate Admiral | up-B | *"their up-b should summon a burning flying shark that they can mount and ride"*; *"There is no hurtbox on this up-b, it's purely a mobility special"*; *"maybe 5 seconds is too long, but that's where I want it right now"* | the duration is his provisional number |
| Pirate Admiral | side-B | *"should briefly equip the lasergun sword and fire a lasersword projectile in the left/right direction the side b was directed towards"* | |
| Performer | down-B | the trapdoor: *"a trapdoor opens and the character descends underground"*, *"they can move for up to the timelimit of the move (3 seconds)"*, *"she should be able to pop up at any time from it in a big firework display that damages whoever is on top or above"*, *"a puff of smoke (like a real play would use to disguise going through a trap door)"* | the most heavily reviewed move in the game |
| Performer | up-B | *"She doesn't teleport up, she gets lifted up by the wire"*; *"It is not a teleport and should not get the teleport sound"*; *"her up-b uses the trap door, and I don't think it should"* | |
| Performer | neutral-B | *"performer gets sing."* | |
| Performer | tilts, smashes, aerials | *"attacks rarely ever feel like they connect"*; larger, longer-lived hitboxes; posing and sequencing closer to Smash Ultimate | first pass shipped; keep evaluating feel in the Smash demo (`normal_contact_windows_match_the_authored_light_and_pose_clock`) |
| Director | up-B | *"Mewtwo / Palutena / Zelda style teleports"* | his idea; execution *"isn't great right now"*; polish invited, low priority |
| Director | side-B | *"I want the director to have side-b be the pk-thunder style 'mind' attack."* | |
| Director | down-B | *"he pulls out a guitar, and a guitar-hero track … running an opponent over like a train"*; a press on each note does a little extra damage | shipped 2026-12-24 (*Guitar Solo*) in place of his counter |
| Officer | side-B | *"we should also polish the officer and give him a side b that pulls out and shoots a gun."* | The pistol moved to neutral-B when the car took side-B. |
| Officer | shield | *"this is a push, not a hit"* | |
| Projectile Polygon | neutral-B | *"This should have parity with samus / mewtwo 'b', so that means it needs to be able to store a charge and fire at different sizes."* | |
| Projectile Polygon | side-B | *"I think the projectile polygon should be able to use her ponytail as a boomarang for her side-b."* | |
| Projectile Polygon | down-B / down-smash | *"The projectile polygon should poop a bomb onto the stage… The bomb should detonate in 4 seconds"*; *"probably the remote mine as their down smash."* | |
| Pointed Polygon | up-B (`polygon_rising_edge`) | *"Pointed extends her swords approximately horizontally. The attack volume should form a broad disk / horizontal spinning envelope around her"*, plus his four-case list of what the multihit must catch | his cases are quoted in `the_rising_spin_gathers_from_either_side_and_stops_somewhere`; he allowed *"it is acceptable to fake the spin by repeatedly flipping the sprite horizontally"* |
| Pointed Polygon | down-B counter (`polygon_riposte`) | *"Swordies will get a counter."* | a counter that strikes back (`smash.riposte_strike`) |
| Polygons | up-air, basic attacks | he helped with these; *"they aren't the most polished things in the world"* | polish invited |
| Robot | up-B | *"The robot has a blink up-b, similar to how it works in ambition in terms of the animation."* | |
| Alice | up-B | *"up b opens a portal under him, and a portal at the very top of the stage"*; *"we can even exercise angled portals with directional input on the up b"* | |
| Goblin | Limit | *"Give the limit ability to the goblin maybe? […] And give whoever gets the limit meter some move they can use when it fills."* | he called the numbers *"just an example, you can tweak things"* |
| PCA | ranged | *"PCA needs to shoot a glider, but beyond that i don't really care."* | |
| PCA | charge blast | the PCA's Mewtwo Shadow Ball (Jon, 2026-10-18; quoted in `cellular_automaton_moveset.rs`) | `imperfect_cellular_automaton` wears the same table |
| Patent Clerk | Witch-Time | *"no take-backs"* | |
| Oiler | geyser | *"so the column reads as continuous rather than as one puff"* | |
| Oiler, both forms | down-B, whole kits | *"Oiler's down-b should do a transform move that puts him into his buff form ... like a zelda sheik transform, but he turns from a caster range fighter to a close up brawler"*; *"Buff oiler shouldn't be more powerful, just a different style fighter"* (Jon, 2026-12-07) | the down-B is his rule; each move of either kit is an agent's (`docs/planning/demos/oiler-two-sided-fighter.md`) |
| GNU-ton | up-B | *"gnuton has the portal up-b ... Its ok for two characters to share a similar move"* (Jon, 2026-11-12) | the portal pair Alice also has |
| Pugnacious Polygon | up-B uppercut | *"this fighter is a Captain Falcon"* (Jon, 2026-10-29) | the rise then falls helpless at full gravity, as Falcon Dive does |
| Attack Hound, Failed Prototype, Raptor Stalker | every attack | enemies that *"notice, space, telegraph, attack"* as Hollow Knight's do (Jon, 2026-10-30; quoted in each `data/movesets/*.ron`) | the rule is his; each attack's shape is an agent's |
| Clause | whole kit | *"We have a comic with a reference for clause fighting. Ultimately the 3 agents should be full smash fighters with sweet smash moves."* (Jon, 2026-12-23) | the comic gives the palm, the one finger, the step behind with a chop, the triangle and the report; the numbers are an agent's |

## 4. Standing feedback that is not about one move

| what he said | scope | rule |
|---|---|---|
| *"we have a lot of characters with boring specials"* | roster-wide | Measure with `cargo test -p ambition_content --lib the_census_of_specials -- --nocapture` (shared rule: `expressive_reasons`). Zero plain specials is not a target; a plain strike is a legitimate design. |
| *"I'm biasing towards making moves too powerful to start"* | tuning bias | Prefer over-strong over timid on a first pass. |
| *"We will balance later"* | roster-wide | Balance is not the current job. |
| *"we can tune who the moves belong to later"* | roster assignment | Every roster slot is provisional. |
| *"almost every move isn't great or polished, they all need a lot of work. But I think we need the elegant way to express them, and probably a good way to iterate on them before we put too too much effort into it"* | the whole programme | Expression and iteration come before polish. |

## The manifest

This block records which moveset files quote the maintainer. The guard
compares the slugs with the code as sets. `reviewed-fighters` and
`free-fighters` are legacy manifest names; neither grants or limits
redesign authority. Classify a new file by whether it quotes the maintainer.
The current design contract is §1, not this manifest.

<!-- reviewed-fighters: alice, cellular_automaton, clause, director, evil_attack_hound, evil_failed_prototype, evil_spectral_wolf, gnu_ton, goblin, officer, oiler, oiler_buff, pachycephalosaurus, patent_clerk, performer, pirate_admiral, player_robot, pointed_polygon, projectile_polygon, pugnacious_polygon, raptor_stalker, vulture -->
<!-- free-fighters: art_amphitheatre, art_combatants, authority_guards, barrow_blender, barrow_crawler, barrow_crt_tv, barrow_hair_dryer, barrow_microwave, barrow_rats, barrow_refrigerator, barrow_sewing_machine, barrow_table_lamps, barrow_toaster, barrow_undead, barrow_vacuum, barrow_washing_machine, barrow_wight, bob, brute_defenders, bugbear, business_monsters, carl_stargan, castle_conscripts, castle_weapons, club_defenders, cockatrice, compsognathus, cryptids, cyclops, dangling_pointer, dennis, desert_skirmisher, dilophosaurus, dragon_family, driver_ants, dwarf_guard, elemental_attacks, emmy_noether, eve, fantasy_beasts, fantasy_defenders, fantasy_imps, fantasy_wildlife, fascist_enforcer, fia, flying_shark, freight_bandits, fretjaw, fsm_noodling, galwah, geppetto, ghoul_skulker, gnome_defense, gnu_ton_apples, goblin_bruiser_club, goblin_brute_maul, goblin_cave_dagger, goblin_forest_spear, goblin_frost_sword, goblin_pipe_lookout, goblin_raid_swordsman, goblin_shaman, ground_birds, heavy_creature_slams, history_wildlife, hobford_adventurers, horse_archer, hotel_ghosts, imperfect_cellular_automaton, kobold_spearman, long_weapons, mallory, medic, mites, neural_cathedral, ninja_duelists, ninja_shadow_oni_leader, noodle_monsters, oni_defenders, papa_bear, pirate_cutlasses, pirate_heavies, power_creep, primeval_flyers, primeval_ground_birds, ramen_nujan, resonant_reach, rival_crew, searchlight_crawler, shock_warden, spectral_dice, starless_wisp, steam_automaton, stereotyping, story_stacks, sybil, tengu_defenders, treant, triceratops, void_pointed_polygon, void_projectile_polygon, void_pugnacious_polygon, wanda, western_monsters, workshop_deeps, wren -->

## The guard

`scripts/tests/test_moveset_reviews_are_the_single_source_of_truth.py` checks
both directions:

1. every moveset file that quotes the maintainer is in the reviewed list;
2. every fighter in the free list has no maintainer input in its files.

The guard checks attribution only. It cannot infer that a historical
comment protects a move. New or revised moves need not preserve old
content-specific tests just because they appear in this manifest.
