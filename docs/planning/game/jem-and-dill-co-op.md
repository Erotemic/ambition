# Jem and Dill: the second and the third player

**Status:** plan, 2026-12-29. Nothing is built.
**Jon asked:** "Jem and Dill should be made as the 2nd and 3rd co-op characters that you play with. For now we can dynamically have characters recognize who is playing by
using a player-name tag, so they talk to Jem or Dill when they normally would have addressed Scout."
**Method:** read from source at `b95bcb779f`. Nothing was built or run. A percentage is the confidence in a statement.

## What exists

| Fact | Where |
|---|---|
| A player who presses Start joins as **a copy of the first player's character** (97%) | `seat_a_joining_participant`, `crates/ambition_platformer2d_session/src/join.rs`: `StartingCharacter::new(worn.id())` |
| Joining is a setting, off by default | `accept_local_joins` |
| Jem and Dill are residents: Jem in the elemental mine, Dill in the Noodle village. Both know Scout and Garrett | `npc_jem.ron`, `npc_dill.ron`, `elemental_mine.yarn`, `noodle.yarn` |
| Their sheets have `idle`, `walk`, `turnaround`, talk, feelings, `hit`, `front`, `idle_back` and a work row. **No jump, fall, attack, dash, climb, swim, sit or death** | `jem.py`, `dill.py` in the sprite renderer |
| Text can already have a value in it: `{owed_to("npc_frontier_barkeep")}` in Yarn. Scene text cannot | `game/ambition_content/src/yarn_vocabulary.rs` |
| About 50 lines of dialogue say "Scout" to the player, and about 15 lines of scenes | `git grep -w Scout -- '*.yarn' 'game/ambition_content/assets/data/cutscenes/*.ron'` |

## Decisions

1. **The seat states the character:** the first player is Scout, the second Jem, the third Dill. The character belongs to the seat, not to the order of joining. A player who leaves and comes back is the same robot.
2. **The same kit as Scout, for now.** The same abilities, moves, health and speed, so each room that Scout can pass, they can pass. Only the looks and the name differ. A kit of their own is a later step.
3. **The same body box as Scout, 48 px.** Jem is drawn a little lower than that and Dill a little higher. The rooms are built for 48.
4. **The name is that of the robot whose player opened the talk.** It is the character of the seat, not of the body that the player possesses or wears as a costume.
5. **The resident is not there while a player is that robot.** There is never a second Jem beside Jem.
6. Seat one stays Scout. The opening is Scout's own story.

## Steps

Each step is one commit. Steps 1 to 3 need no new art.

### 1. Two playable rows and the seat's character

- New rows `player_jem` and `player_dill`. Copy `player_robot_v3.ron` for the kit: `default_action_set`, `abilities`, `max_health`, `locomotion`, `mount`, `contact_damage`, `named_autonomous_profile`. Use the
  `manifest` of `npc_jem` and `npc_dill`, the names "Jem" and "Dill", and `tags: ["player"]`. Do not set `attack_vfx: robot_slash`: that blade is cut to Scout's sheet.
  A character with none draws its hit volume. Leave the `npc_` rows as they are.
- `posed_body` and the hurt box: state Scout's box, 48 high. Do not take the box of their own sheets.
- `ambition_rules.ron`: beside `starting_character`, add `joining_characters: ["player_jem", "player_dill"]`. An empty list keeps the rule of today, a copy of the first player, for the other games. Content validation refuses an
  id that is not in the catalog.
- `SessionParticipants` keeps the home character of each seat (rollback state, with its members). In `join.rs`: `character = joining_characters[seat - 1]`, or the worn character of the primary when the list is short.
  `default_character_id` is the same id.
- What the profile grants the home body (`HomeBodyAbilities`) is given to each seat, as now. So a story start locks the same abilities for all three.
- A hosted guest gets the first free character of the same list from the host (`ambition_hosted_world`: the home body recipe).
- Load the sheet of the next free seat when `accept_local_joins` is on, so that a new player is not invisible for the first frames.
- What reads the id `player_robot_v3` to mean "the player": the fall damage row in `platformer_defaults.ron`, and the fits in `worn_gear.ron`. Add the two rows. Search for more.

Tests: seat 2 joins as Jem and seat 3 as Dill, also when seat 2 is empty; a rewind over the join gives the same robot; after a death it is the same robot; Mary-O still gives a copy.

### 2. The name in the text

- In Yarn, a function with no argument: `{player()}`. Register it beside `owed_to`. It returns the display name of the home character of the seat that owns the conversation. With no owner it returns that of seat one.
- A second function for a line that fits only one of them: `player_is("player_dill")`, true or false.
- In scenes and in `overheard.ron`, the token `{player}` in `Say`, `Dialogue` and an overheard line. Replace it where the text is shown (the `Said` event and `CutsceneBeat::presentation`), not in the content. A scene's player
  is the one who started it. If nobody did, it is seat one.
- Text is presentation. No rule may compare it.
- Two views: a line beside the road names one player for all. Take the nearest one to the speaker when the line starts.

**Which lines change:**

| The line | Do |
|---|---|
| speaks to the player: "Thank you, Scout." | `{player()}` |
| the player says it: "-> Scout. I came from the workshop on the hill." | `{player()}`, and the answer too |
| tells what Scout did in the story: "Scout stood on it until it gave up." | leave it. It was Scout |
| defends the player in a fight: "Leave Scout alone!" | `{player}` |
| a meeting: "You must be Scout.", "You're Scout. Alice said you'd be small." | `{player()}`, with a variant for Dill, who is not small |
| the hub of Scout's own nodes in `hall.yarn`, comments, `milestones.ron` | leave it |

Do the files in the order `intro`, `frontier`, `west.ron`, `intro.ron`, `tad`, then the rest. A name can start a line, so it is always a proper noun: do not lower it.
The pronoun for each of the three is "they" until Jon says another.

**Lines that they need of their own** (placeholders for Jon): Garrett is their maker too, and must not meet Dill as a stranger. In the workshop, one line each: "Jem! Did you bring the brown ones?" and "Dill. I got the jars. All of them."

Tests: the same node, opened by seat 2, shows Jem in the line and in the row; opened by seat 1, Scout; Jem who possesses a goblin is still Jem; no shipped line shows a raw `{player`.

### 3. The resident steps out

- New condition `party.has <character>`: a seat of this session has that home character. Give the resident `npc_jem` `present_when: not party.has player_jem`, and the same for Dill. `present_when` is what the visitors of Mara Town use.
- Someone who looks for the resident finds a note. At the mine: "Gone out. Please do not sort anything. J." At the pickle cart: "BACK SOON. HELP YOURSELF. LEAVE A COIN." (placeholders).
- If the player leaves, the resident is back when the room is built again, not in view.
- Search for scenes and quests that need one of the two. The text search found none in `data/*.ron`.

Test: with Jem in the party the mine has no `npc_jem`; without, it has.

### 4. Their art (a machine that publishes)

Until then a move with no row shows the nearest row that the sheet has. Look at that first: if a jump shows `idle`, add the rows of the first group before anyone plays.

| Group | Rows |
|---|---|
| 1. To move | `run`, `jump`, `fall`, `land`, `crouch`, `dash`, `skid` |
| 2. To fight | the side, up and down strikes on the ground and in the air, `shield`, `dodge`, `death` |
| 3. The world | `ledge_grab`, the mantle, `climb`, `wall_grab`, `swim`, `glide`, `sit`, `petting`, `interact`, `ride` |

Take the row names from Scout's sheet, so that the move data needs no change. Both use the shared body of `_garrett_robots.py`: write each group one time for that body, with a table of numbers for each robot.
The strike must keep Scout's reach and time, because the kit is the same. Jem swings the hammer. Dill swings the paddle. Both props are drawn already, for `hammer` and `stir`.

### 5. Choose, and more than two on a screen

- In the pause menu of a joined player: "Robot", with Jem and Dill, each one time. It changes the seat's home character at the next safe place. Seat one has no row.
- **Three local players:** the docs and tests cover two. Check the split for three before you promise it: `AdaptiveSplit`, `LocalViewLayout` and the HUD places. If the screen can hold only two, the third seat stays for online play, and say so in the setting's text.

### 6. Later, for Jon

Kits of their own, from what they are. Jem: breaks rock, and sees what is in it. Dill: tall, strong and slow, throws a jar. What Garrett feels when all three are home.

## Traps

- Do not decide by the display name in a rule. A rule uses the seat's character id.
- `player()` runs when the line is shown. In a rewind the line is not shown again, so it needs no rollback.
- The home character is not `CharacterForm`: possession and costumes change that one.
- Scout's costumes are looks of Scout only. The costume box gives nothing to the others until they have their own.
- A save does not matter now, so the seat's character needs no migration.

## Done when

A second player presses Start and is Jem, walks into town, and Alice says "Hello, Jem." Jem is not at the mine. The first player still hears "Scout".
