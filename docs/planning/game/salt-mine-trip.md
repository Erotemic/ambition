# The salt mine trip: company that costs no time

**Status:** The trip is in the game. The route and combat checks passed. Open: [the slug comes first](#open-the-slug-comes-first-jon-2026-12-29), [salt elementals](#open-salt-elementals-before-the-slug-jon-2026-12-29) [the slug calms down](#open-the-slug-calms-down-jon-2026-12-29) and [the slug's fight](#open-polish-the-slugs-fight-jon-2026-12-29).
See [character journeys](../../systems/character-journeys.md) for the current rules.

Jon played the trip on 2026-12-28 and wants it polished, "because this is going to be like the basis for a lot of gameplay if we do this right".

## The rules (Jon, 2026-12-28)

1. **Company costs no time.** A trip with others takes no longer than the same road alone. "We don't want escort quests."
2. **They go ahead of the player.** They speed up to match a fast player, up to a limit. They slow down for a player who is far behind.
3. **A straggler catches up.** The others do not stand and wait for one.
4. **They come through a door with the player,** also when the player goes first.
5. **To talk to a member never ends the trip by default.**
6. **The double jump is a big unlock.** It can be shown early, but only a few people have it. Alice and Bob do. The player keeps every
   verb of the sandbox while the game is in development.

The good part stays: the fight with the slug, and that the party helps in it.

## Changes since the playtest

| Finding | Change | Evidence |
|---|---|---|
| The first answer left the party. | The first answer keeps the player in the party. The last one leaves it. | `6b87ccc608`, `hobford_expedition` |
| A slow member stopped the group. | Each member has a place ahead of the companion. Without a companion, the rear catches up with the middle. | `f370d70b3b`, `2e3c14def3`, `body::lead` |
| Travelers waited when a room closed. | Count the pause only after entry. Shorten the legs behind the companion. Keep the gate check. | `9cc51b886f`, `2e3c14def3` |
| The party waited far from the drop. | Move the five marks to the sign. Follow the companion into the mine. Cricket can start the survey alone. | `d919ffd3d0`, `hobford_expedition` |
| The slug turned each tick and could float. | Limit the turn rate and let the slug fall to the floor. | `2858b395f4`, `the_salt_mines_slug_is_its_boss` |
| Most actors had a second jump. | Remove the default. Alice and Bob have explicit grants. Scout keeps the jump in the sandbox. | `11eddbe4a7`, `scout_keeps_the_air_jump_in_the_sandbox` |
| The party stood together in combat. | Use front and rear profiles. Share targets and skip high crawlers. | `97b7e132bb`, `the_mine_party_fights_the_vermin_and_the_boss` |
| It was hard to find the party. | Show companions on the map. Use Journeys for the current leg, phase and room view. | `8c11920d98`, `2e3c14def3` |
| A conversation stopped the walkers. | Use `walks_on` for the calls along the road. | `53127ced74`, `f6e7986a92` |
| A trip with company could cost time. | Replay the same controls from the inn to the seam. Allow at most 180 more ticks at 60 Hz. | `b0cf92848e`, `company_costs_no_time_on_the_road_to_the_seam` |

### Route checks

The starting kit reached the seam in 5,280 ticks (88 s) alone and with company.
The test used the same controls with the vermin and slug cleared. At least
three members were within 480 px horizontally and 270 px vertically of
Scout for 3,246 ticks (61%).

The film before the spacing change used the player camera with enemies present.
It samples the camera every 30 ticks. At least three members were in view
in 98 of 182 samples through arrival at the seam (54%). All five were at
the shaft with Scout. In the salt run the count fell to 5 of 51 samples.
Scout ran past the fights. The party stopped to fight and came after Scout.

After the spacing change, the medium preset comparison covered the first
46 samples. In the lower meadow, 27 samples had all five members in each
run. The number with two or more close pairs fell from 27 to 12. A close
pair has adjacent positions along the road with less than 30 px between
them horizontally and less than 48 px vertically. The capture stopped
before the full trip ended.

| Finding | Change | Evidence |
|---|---|---|
| The party ran in a group after a jump. | Give each member 56 px of space on open ground. Let members behind the companion take longer strides. | `f0f6cefaff`, `679fc78ba4`, `a_party_that_lands_together_spreads_out_while_it_catches_up` |
| A member could aim into the shaft wall. Short approaches lost the longer stride. | Aim through the opening. Use body width and stopping distance to end the stride. | `78ecc462d2`, Duckworth went down both steps. |
| The party could arrive late. | The last member entered town on tick 43. The separate follower arrived on tick 12. A member held at the inn followed the others after the meeting. | `3dfb460e3e`, `hobford_expedition` |
| A first strike could take too long. | The first hit came 59 ticks after the rat came within melee range. No member stopped below the spider. | `3dfb460e3e`, `the_mine_party_fights_the_vermin_and_the_boss` |
| A member could be out of sight in a different room. | Show the name at the exit. Show progress and the reason for a delay. | `0e3ca30b62`, Journeys |

### The second jump

The [route comparison](../../../dev/ambition_dev_measurements/summaries/air-jump-20261229.md)
lists the rooms and bodies with double jumps in their old graphs. It covers
435 rooms and all 116 resident identities. Victor can now take the stair
to the café in rain (`dcde6f7014`). Bram can get onto the brig from the east
pier (`55048100f1`). Keep optional high places for the unlock.

The Kitchen Arena throws its food. The Gram Reaper places crystals.
The band member left the stage position to fight. Gnu-Ton returned after a
fall and through a portal. The duel and arena checks passed. The Smash
checks for the roster, stage jumps and air jumps on return passed.

## Open: the slug comes first (Jon, 2026-12-29)

> The adventure party leaves before they defeat the party slug. Their journey destination should be that they defeat the boss. We also need to generally prevent exit of the salt mine until you defeat the boss.

**Cause** (read from source, 95%). The trip's objective is a place: the five marks at x 5496 to 5816 in `intro_salt_run`. The slug sleeps at x 4328 to 4572 and wakes when somebody comes within 330 px. Nothing in `expedition.rs` asks about it. Cricket works for 6 s
at the seam (`needs_at_site`), and the party goes home. A player who jumps over the slug takes the party past it.

### A. The objective is the defeat

- `Expedition` gets `clears: Option<ClearFirst>` with `boss: String` and `marks: {member: place}`. Content of `salt_mine_check`: `clears: Some((boss: "intro_salt_run_great_slug", marks: {...}))`. Both live in `npc_lives.ron` and its schema.
- New phase `Clearing` between `Outbound` and `AtSite`. While the boss is not cleared, the target of each member is its mark in `marks`, not its site. When the boss is cleared, the target is the site and the phase is `Outbound` again. Read the defeat as the room reads it (`cleared_in`), so a rewind agrees.
- Five new marks `salt_mine_slug_0` to `_4` on the cavern floor (feet y 400), at x 4020, 4080, 4140, 4200 and 4260: inside the wake radius, west of the slug. Put Duckworth in front (4260), then Jean-Claude, Sir Cumference, Cricket, Gordon. Check the two salt crystals at 4164 and 4264: they are above the floor.
- At their marks the party fights: `clears_the_road` is on already, and the slug counts as in reach. If nobody woke it, the front member's arrival does.
- **A player who goes past** does not pull them on. In `Clearing` the formation rule uses the marks, and not the place in front of the companion. Duckworth calls one time: "Scout! Back here! It's awake!"
- **With a companion there is no deadline.** Without one, and with the room live, the party has 20 minutes of the day, then `Setback::Route`.
- **With no live room** nobody can fight. A dormant party takes the time of the leg, as now, and does not clear the boss. Do not write a defeat that nobody made.
- **A member beaten in the fight** ends the trip by the injury rule, as now. That rule must wait until the fight ends: the others do not walk away from a slug that is awake.
- If the slug is cleared already (it comes back after a rest), the phase is skipped.
- Journeys (the developer view) shows "the slug" as the reason to wait.

### B. The way out is shut until it is beaten

- A boss that comes back after a rest needs a second fact. Set the permanent flag `mine_slug_beaten` with a small scene that starts when the boss is cleared (`starts_when: "boss.cleared intro_salt_run_great_slug"`, one `SetFlag`, no hold). The Barrow King's doors read a flag and `boss.cleared` for the same reason.
- In `door_locks.ron`:

  ```
  // The far way out of the salt mine opens when its slug is beaten the first time.
  "salt_run_to_ridge": Bars(until: "world.flag_set mine_slug_beaten or boss.cleared intro_salt_run_great_slug"),
  "ridge_to_salt_run": Bars(until: "world.flag_set mine_slug_beaten or boss.cleared intro_salt_run_great_slug"),
  // The way back shuts while they fight.
  "salt_run_from_adit": Bars(until: "not boss.engaged intro_salt_run_great_slug or boss.cleared intro_salt_run_great_slug"),
  ```

- The forest side is barred too. Someone who came in by that door would stand behind the slug with both doors shut.
- **Nobody is trapped.** Before the slug wakes the player can go back west. After a death the room is built again, the slug sleeps and the west side is open.
- The bars look like the ones of the lab. On a refused press at the far door, one line: "It's barred from this side. Something big is asleep back there." (a placeholder).
- **A lock stops residents too.** Look for each journey, life and scene whose road goes through `intro_salt_run`. If one does before the first defeat, give it the forest road. `the_cartographers_go_home_by_halfway_siding` names the room: look at it first.
- The trip's own way home is through the far door, so the lock reads `boss.cleared` also: it is true in the tick of the defeat, and the flag comes a little later.
- Tests that set the boss as cleared in the save must also set the flag.

**Tests** (`hobford_expedition.rs`): the player runs past the slug to the seam: the party stays at the marks and fights, and no member goes home. The slug falls: all go to the seam, Cricket works, and they go home by the far door. The far door refuses
a press before the defeat and lets the player through after it, also after a rest. The player dies in the fight and can leave to the west. The trip with company still costs at most 180 more ticks, when both runs clear the slug.

## Playtest brief and checks

The following sections give the requested behavior and the checks for it.
The values in the descriptions of the old behavior are from the December 28 playtest.

### 1. The talk on the road (text only)

Files: `intro.yarn` (`mine_guard_walk`, `salt_walk_*`) and `fantasy.yarn` (`salt_walk_cumference`).

For a player who walks with them, the rows are, in this order:

1. `-> Still with you. Lead on.` It closes the talk. No command.
2. `-> What's up ahead?` One line for the phase of the trip and the member (below). Then back to these rows.
3. `-> You go on ahead. I'm stopping here.` It runs `expedition.leave`. The answer says that they go on: "Right. We'll see it done. Catch us up if you change your mind."

For a player who does not walk with them, "Can I come with you?" stays first and `‹go›` last. Use the same three rows in all six nodes. Put
the rows in one node and jump to it, with the member's own lines before the jump.

"What's up ahead?":

| Phase | Member | Line |
|---|---|---|
| approaching | Duckworth | West through the woods, then left at the foot of the cliff. There's a sign. |
| approaching | Jean-Claude | A cliff! Then a hole! Then a bigger hole! |
| gathering | Cricket | A drop, then the adit. It's dark past the first bend, so stay in my light. |
| outbound | Sir Cumference | Rats, then a plank over the brine. Then something that snores. |
| outbound | Gordon | There's one on the ceiling. I'm not going to say one what. |
| at the seam | Cricket | Nothing worse than a sharp rock. Give me a moment with this stripe. |
| returning | Duckworth | Up the steps, out by the oak, and home to supper. |

Tests: `hobford_expedition.rs` picks rows by their text ("Go on without me."). Change the text there. Add: the first row of a member's talk
for a player who walks with them runs no command.

### 2. The party leads

**What it does.** While a player is a companion of a trip, each member keeps a place on the road by the player's pace.

- New component in `body/lead.rs`: `Company { player: SimId, slot: u8 }`, rollback state like `Leading`. `advance_expeditions` puts it on
  each live member when a companion joins, and takes it off when they leave, when the trip ends, and while a member fights.
- `keep_the_lead` accepts a journey with a `commitment` when the body has a `Company`. It then goes as a guide does: it leads at once, and it
  never gives up.
- **The place.** The lead of slot `n` is `80 + 56 * n` px in front of the player: Gordon 0, Cricket 1 (her light is near the player), Sir
  Cumference 2, Jean-Claude 3, Duckworth 4 (304 px, the shield is first). So they do not walk in one heap.
- **The pace.** A member can go up to 1.15 times the companion's top speed. Behind the companion the limit is 1.35.
  On open ground, a member can slow to half its walk to give the members ahead room. It can pass a straggler.
- **Far ahead.** At 300 px past its place a member goes at half its walk. At 480 px past its place it stops and looks back.
- **Stride.** The five members use `hall_walk` (210 px/s). A stride limit of 1.5 gives 315 px/s.
  Behind the companion the limit is 1.75. This lets a member reach 1.35 times Scout's 270 px/s.
- **No member waits for a member.** Delete `Commitment::pace`, `waits`, `CatchUp`, `ExpeditionLog::waiting` and `pause_waiting_members`. A trip
  with no player has one rule: a member more than 160 px behind the middle one goes at `1.35` of its walk until it is within 80 px.
  Raise the version of `ExpeditionsSection`. Do not write a migration ([ruling](../maintainer-decisions.md)).
- **Several players.** Each member follows the pace of the companion who is farthest along the road.

A test on a level road, 60 Hz: the player runs at 270 for 10 s. After 2 s each member is in front of the player and within 60 px of its place,
and no two are within 30 px of each other. Then the player stands still: they stop within 480 px more than their places and look back. Then a
member starts 600 px behind: it has its place in less than 8 s, and the others do not stop.

### 3. Through the door together

**For every traveler** (`journey_dormancy.rs`): the 2 s pause is for a body that comes INTO a room by a door. A body that was live in this room
when the room closed has no pause. Give `DormantLeg` a `first: bool`, true for the leg that starts where the body stood, and leave out the pause.

**For a companion's party, and for a body that `actor.follow` sends after a leader:** nobody sees the road behind the player, so it can be short.

- When the hop of the leg ends in the player's live room, the leg takes `distance / (1.35 * the player's top speed)`, and at most 0.5 s from
  400 px or nearer, and 2 s from farther away. The implementation uses the tighter limit of eight ticks for the first body.
- When they are more than one room behind, each room on the road takes at most 2 s.
- Slots leave the door 8 ticks apart, the last slot first, so that they do not all stand on one arrival point.
- **When they go first** into a room that is not live, they stop at their place past the door until the player's room opens. They must not walk
  away unseen. A member at a door does not wait for the player longer than its place asks.

Tests: the player goes through with five members 200 px behind: all are in the next room in 1.5 s. The same with a follower. A resident on its
own day keeps its time. A shut gate still stops all of them.

### 4. Go in when the player goes in

**Move the meeting place to the hole.** `salt_mine_rally_*` in `make_specs.py` (`1360 + n * 76`): use `-440 + n * 76`. That is x 1480 to 1784, on
the same floor (y 1728), under the sign DROP TO WORKINGS. Leave the SALT MINE board where it is. Look at the generated room before you
publish it: the marks must be on the floor and not under the steps.

**With a companion the meeting is a moment and not a gate.** In `step`:

- The trip does not go by the freight yard (`open_road`), and it has no 3 s pause.
- `Approach` and `Gathering` end when the player comes within 480 px of the meeting place, or stands in a room nearer to the seam than the
  meeting place is (count the rooms with `rooms.route`). Members who are not there yet get their road to the seam at once.
- No deadline ends the trip while a companion walks with it. `Setback::Route` stays for a road that is shut.
- At the seam only Cricket must be in her place (new field `needs_at_site: ["npc_hobford_cricket"]`). The work starts when she is there. The
  others work when they arrive. The 6 s stay.

**Without a companion** the meeting stays. Change one thing: a late member does not end the trip. After 30 s the others go in, and the late one
follows them. Turn back only for a member who is hurt, lost or dead.

**Say it.** When the player is near the hole: Duckworth, "That's all of us. In we go." and he goes first. If the player stands for 6 s there:
Jean-Claude, "Last one down carries the salt!"

Tests: the player runs past the meeting place and into the adit, and in 5 s a member stands in the adit. One member is held in the inn: the
trip goes on and he comes later. Change `the_mine_party_keeps_its_activity_across_a_reload` for the new marks.

### 5. The slug

- **Turning.** In the crawl of `great_puppy_slug.rhai`, replace the turn rule. Add the field `turn_s` (f32) to `great_puppy_slug.self`:

  ```
  slug.turn_s = max(0.0, slug.turn_s - this.dt);
  let to_target = if boss.target_body == () { 0.0 } else { (boss.target_body.position[0] - x) * slug.side };
  let blocked = (x - slug.home) * slug.side >= global::CRAWL_REACH || room_ahead(boss, slug.side) <= global::WALL_GAP;
  let holds = blocked && (to_target > 0.0 || slug.turn_s > 0.0);
  if !holds && slug.turn_s <= 0.0 && (blocked || to_target < -global::BEHIND) {
      slug.side = -slug.side;
      slug.turn_s = 1.2;
  }
  ```

  While it `holds`, `vx = 0.0` and the row is `idle`: it stands at the end of its ground and looks at you. The rule was run alone in Python for targets
  from 600 px left to 600 px right. The most was 8 turns in 20 s, and none with a target out of its reach.
- **On the ground.** Do not keep `boss.position[1]`. Take `boss.hall.floor` (the script of the Gram Reaper reads it) and set the height to
  `floor - size[1] / 2`. If it is higher than that, let it fall at up to 900 px/s and not jump there.
- **The picture.** `boss_sheets.ron` has `feet_anchor_y: 0.0`, and `drawn_anchor` uses it only for a sheet with no published body box. With the box, the
  frame's middle is on the body, which is correct for this art. Without it, the slug is drawn 32 px into the floor. Check that the published
  sheet has `body_metrics`. Film `idle`, `walk`, `dazed` and the moment it wakes, with the floor in the picture.

Tests (`the_salt_mines_slug_is_its_boss.rs`): with the player at `home + 600`, it turns at most once in 5 s. Lifted 40 px as it wakes, its feet are on the floor
in 0.5 s.

### 6. Who can double jump

- The default of Ambition's actors loses the double jump: in `character_catalog.rs`, use `classic_actor()` with `double_jump: false`.
- Alice and Bob get `AirJump` in their `actor_default_grants`. The seven files that list `AirJump` keep it. Do not add others without asking Jon.
- The player's body is not a default actor. A test asserts that Scout still has the double jump in the sandbox.
- **Look for the people who need it.** Routes use it (`NavLegKind::DoubleHop`). Make a list of each resident's road and each creature's room that has such a
  leg now. For each one, lower the step, add a ladder, or move the place. Do not give the jump back to a person to repair a road.
- A fighter that comes back to a stage by a second jump needs a look too: the bosses' helpers and the arena casts of Ambition.
- To show it early: Jean-Claude tries for the crystal shelf at the brine and misses. ("I bet I could bounce right up to the shelf.")

### 7. They fight as five people

- **Two profiles in the place of one.** `hobford_front_defender` for Duckworth and Jean-Claude: no `waits_its_turn`, `chase_effort: 0.9`.
  `hobford_back_defender` for Cricket and Gordon: `waits_its_turn`, and they hold behind the front. The knight keeps his own.
- **Only foes they can reach.** `keep_clearing_the_road` leaves out a foe that holds to a ceiling or wall more than a body's reach above
  (`out_of_reach_above` has the measure), until it drops or bites.
- **The player's fight first.** With a companion, take the foe the player struck last or that strikes at the player. Then the nearest.
- **Spread.** No more than two members on one small foe while another foe is in reach. On a boss, all of them.
- **A hurt member** stays with the player and does not start a fight. It says so once. (Gordon: "Hold still. No, stiller.")
- After a fight each goes to its place on the road at the pace of step 2. A fight does not hold the player: the ones who still fight come after.

Test: `the_mine_party_fights_the_vermin_and_the_boss`, and: with the first rat in reach, one member strikes it in 2 s. With the spider on its
ceiling, no member stands under it for more than 1 s.

### 8. See where they are

**For development, first.** A "Journeys" switch beside "Navigation Graph" in the developer menu (`developer_tools.rs`,
`game/ambition_app/src/dev/navigation_overlay.rs` is the model):

- In the room: a line from each traveler to its leg's end, with its name, its pace, and one word: leads, waits, catches up, fights.
- On the edge of the view: an arrow and a name for each member of the player's trip who is out of view.
- A list: each journey, live or not, with its room, the place it goes to, how much of the leg is done, and what it waits for. For a trip: its phase, and
  **what the phase waits for** ("Gordon is 212 px from his mark").

**A small map of the room, next.** `MinimapRoot` (key `N`) draws rooms and not what is in them. Add a second view that draws the live room: its solid
ground, its doors, the players, and the travelers of the list above. Developer switch only.

**For the player, last.** On the map page, a pin for each member of a trip the player is on (`MapPinKind::Companion`). No arrow on the screen in play until
Jon has seen the pins: if steps 2 to 4 work, the party is in view.

### 9. They talk about where they are

Lines beside the road, from `overheard.ron`, not a menu. **An overheard talk makes a walker stand still** (`overheard/talks.rs`), which breaks rule 1. Add
`walks_on: true` to a scene, which leaves the walkers free. Say each one once a trip, only with a player in hearing, and never during a fight.

| Place | Lines |
|---|---|
| The woods | Jean-Claude: Race you to the cliff! / Gordon: You said that at the bridge. |
| The hole | Cricket: Lamp's lit. / Sir Cumference: It's four and a half fathoms, by my reckoning. / Duckworth: It's a hop. |
| The sign "112 sacks, 0 tolls" | Sir Cumference: A hundred and twelve, and nothing paid. / Duckworth: Don't get ideas. |
| Before the ceiling spider | Gordon: Don't look up. / Cricket: What's up? / Gordon: I said don't. |
| The chimney | Jean-Claude: I could get up there. / Gordon: You could get up there once. |
| The slug asleep | Cricket: It's snoring. / Jean-Claude: First kick's mine! |
| The slug down | Jean-Claude: Did you see that? / Duckworth: Good boy. Stay down. |
| The seam | Cricket: There. Pink all the way through. |
| The oak | Gordon: Five. And one. Everyone's here. |

These lines are placeholders for Jon to change. If a member is missing, its lines and the lines that answer it are left out. After the slug is
already beaten, the two slug rows are left out.

### 10. The proof of rule 1

One test drives the player along the road from the inn's door to the seam two times, with the same input: alone, and with the party. Both must
arrive, and the trip must take **at most 3 s longer**, with the vermin beaten before in both. Then one film at the player's camera. Look at: who is in view
(three or more members for most of the road), the doors, the hole, the slug, and the seam.

## After this

- **The guard** (`mine_escort`) gets steps 1 to 4 with no other work: it is the same code with one member. His talk also needs the new rows.
- **Other journeys** get step 3's first part. Leaders who are not a party keep `lead.rs` as it is.
- The next trips use the same data: a place, who comes, what they do there, and what they say on the road.

## Not in this plan

Scout is not forced to wait or to go at their pace. The trip gives no new reward. A member can still be lost for good outside of the
fights that keep one health.

## Open: salt elementals before the slug (Jon, 2026-12-29)

> I think salt elementals need to go in the salt mine. I don't think we have those before the puppy slug.

He is right: `salt_elemental` has its art, its attack and its row, and stands only in the Hall of Characters. The run has a rat, a ceiling spider and a plague rat before the slug.
The elemental walks at 104, sees at 380 px, has 5 health, and strikes 48 px for 2 after 0.48 s (`salt_elemental_strike`).

- In `ambition_content/generators/intro/make_specs.py` (map repository), beside `salt_run_plague_rat`, with feet on the floor:
  `enemy("salt_run_elemental_first", "salt_elemental", 2200, 352, 40, 64)`,
  `enemy("salt_run_elemental_pair_a", "salt_elemental", 3520, 400, 40, 64)`,
  `enemy("salt_run_elemental_pair_b", "salt_elemental", 3680, 400, 40, 64)`.
- The first stands alone, so that a player learns its slow blow. The pair comes after the chimney pit (x 3200 to 3400) and before the plague rat at 3920. The cavern of the slug has none.
- **Company costs no time:** the route test clears the vermin; add the three names to its list. Then play the run with the party: a player who runs past must not lose the party to this fight.
- The party's members use the same rules as for the rat. Check that two of them do not stand in the 48 px blow of the pair.
- If one blow of 2 is too much for the starting kit, lower `damage` for this strike to 1. Do not remove one of the pair.
- Later, and only if the frames are good: one of them stands as a salt crystal until a body is within 120 px. It needs a `crystal` and a `rise` row. Then the pogo crystals of the cavern must look different from it.

Test: in the headless trip, the party with the player beats each of the three, and a player alone with the starting kit can beat the first.

## Open: polish the slug's fight (Jon, 2026-12-29)

Jon likes the fight, and it "is kind of open-ended". Read from source; no frame was looked at. Do them in this order, each as one commit. Stop after any of them.

1. **Measure it.** Record the time from its howl to its death, and in each phase, for: the player alone; the player with five; the five with the player standing still. It has 22 health, and that number does not know that six people strike it.
   The aim is 40 to 70 s with company (**tune**). If the party alone wins faster than the player alone, lower the damage of a companion to this boss, not the health: health also sets the fight without them.
2. **It answers a hit (90%).** Its sheet has a `hurt` row, but the script draws a row on each tick while it is awake, so `hurt` never shows. While `boss.struck_recently` is true (publish it to the conductor if it is not there) and no
   warning or strike is on, draw `hurt` for its four frames, at most one time in 0.6 s. During a move keep the move.
3. **The end of its rush has a reason (95%).** It is dazed for 1.2 s after each rush, also when it only came to the limit of 330 px in open floor. That is the time to hit it, so it must be read. In the last 0.25 s ease the
   speed down in place of the stop, throw a splash of slime ahead, and put the chin on the floor with one shake of the camera (3 px). Then `dazed`.
4. **It shakes itself like a wet dog.** Now nothing answers a crowd at its back: slam and rush go forward, and the globs go to one target. New move `slug_shake`: if two bodies are behind its middle and within 130 px, or one stands on it, it takes
   the place of the next slam, from the second phase on. Warning 0.8 s: it plants its feet and its skin ripples. Strike 0.6 s: drops fly to both sides, reach 110 px, damage 1, a short push away. One crouch under it is not safe; a jump or a step
   back is. Rows `shake_tell` and `shake`. The party's brains must step out of a marked box, as for the slam.
5. **The globs are for everyone.** With company, send one glob to the player and the others to the two nearest companions, each with its mark. Alone, all three stay as now.
6. **The party speaks in it,** without a stop: one line when it wakes, one at each new phase, one when it is dazed ("Now! While it's dizzy!"), one at the end. At most one line in 6 s. These are placeholders for Jon.
7. **The place.** The two pogo crystals and the high ledge are not used by the fight. When the slam lands within 90 px of a crystal, the crystal breaks and the next one grows after 8 s, so the slug takes away a way up. Do this only if step 4 is good.

It uses one track for all its phases, and three other bosses use the same track. If music is made for it, a dog's tune in the violin's style is the idea.

**Do not add** a second health bar, smaller slugs, or a longer howl. Its three moves are clear.

## Open: the slug calms down (Jon, 2026-12-29)

> I kind of like the puppy slug calming down so you can pet it, and that's how it responds. ... you can battle this puppy slug many times, and that's how the adventurers sort of earn their living.

Do this before the polish above: it changes the end of the fight. The engine has it. `boss_yield` (`crates/ambition_boss_encounter/src/yielding.rs`) makes a beaten boss a peaceful body that talks and takes no blow. Its
encounter stays in `Death` and its placement stays cleared, so the trip's objective, the barred doors and the rest that brings it back do not change (90%, read from source). GNU-ton does this at the end of his fight (`game/ambition_content_modules/src/gnu_ton/conductor.rs`): copy how he is built when the player comes back. No Rhai script asks for it yet.

1. **The script.** Declare the request `boss_yield` in `great_puppy_slug.rhai`. When `boss.alive` is false: `vx` 0; draw `dazed` once; then `lie_down`; then `rest` as a loop, and request
   `boss_yield #{ character: "great_puppy_slug", dialogue: "great_puppy_slug_calm" }` on each tick. The port does nothing until the defeat is recorded, and nothing after the yield. Never draw `death`.
   The looping row that the script leaves keeps moving (`play_rest_of_yielded_bosses`).
2. **No wreck.** Look at what the defeat does by itself: the burst, the sound, the corpse and the reward. The slow finish can stay. Remove the burst and the death cry for this boss. A yielded boss can be built again when the player comes back
   before a rest: it must be built calm. Test that first, because a room that builds a cleared boss as dead gives the script no first fight (compare item 12 of agent 3's queue).
3. **It can be petted.** Give the character `petting: Some((sound: Some("npc.dog.woof"), contact_offset: ...))` and a head landmark in its sheet. `<<pet>>` in a dialogue starts it. Its head must be low in `rest`, so that a hand reaches it.
4. **It lets people past.** Calm, it does no contact damage and nobody aims at it. It lies 244 px long in the cavern: check that a body walks by it.
5. **It is up again after a rest,** as now (`respawn: OnRest`), and wants to play. The first line of the fight stays its howl.
6. **Art.** New rows `lie_down` (8 frames) and `rest` (8, the tail moves), and `petted` (6). Until they are published, use `dazed` and then `idle`.
7. **Words.** A boss that is beaten is not killed. Correct each line that says so, and the comment "The slug falls" in the tests' text. The adventurers go back for it: it is their work.

```
title: great_puppy_slug_calm
---
<<present_speaker "great_puppy_slug">>
Great Puppy Slug: *blorb*
-> Pet it.
    <<pet>>
    Great Puppy Slug: SCHLORP. *the whole floor wags*
-> Good fight.
    Great Puppy Slug: Blorrrb. *it would like another, after a nap*
-> ‹go›
===
```

Lines for the party, one of them after each fight (placeholders for Jon):

| Who | Line |
|---|---|
| Duckworth | Good boy. That's this week's rent. |
| Gordon | Same time tomorrow, you great lump? |
| Jean-Claude | He nearly had me! He always nearly has me! |
| Cricket | Pet him, then. He's earned it as much as we have. |
| Sir Cumference | We are paid to make the mine safe. It is safe until he wakes up. |

**The pay** is a small part of the story, not a new system: the town pays them for each clearing, and the innkeeper says so when asked about them. If the player was with them, the player's part is 5 coins the
first time after each rest (**tune**), given by Duckworth in the talk at the seam.

Tests: beaten, it lives, is at peace and takes no blow; the bars of the far door open; the party goes on to the seam; the pet plays; the player leaves the room and comes back, and it is calm; after a rest it fights again; a rewind over the
defeat gives one yield.

## Tests for the slug's fight

Beside `the_salt_mines_slug_is_its_boss`: `hurt` is drawn after a hit between moves; the shake comes with two bodies behind it and never in the first phase; the fight gives the same result after a rewind; the time of step 1 is in the aim.
