# Guards and jail

**Status, 2026-12-30.** The Authority is in the game (`61b5b53540`).
The guard addresses the body that caused the offence. The checks are in
`the_authority_keeps_the_law`. See the [handoff](../non-smash-handoff.md)
for the regional laws and open checks. The design below describes the
original map and the intended behavior. For the current rooms, read
`game/ambition_content/assets/data/npc_lives.ron`.

After `03ee443024`, a headless check sent the same payment twice
and rewound across it. The balance went from 120 to 70. In a separate
run the fine was still 50 after 23 hours and zero after 24 hours.

A possessed clerk could stay in baggage after release. `ffd54fb906`
and map `9a156fc` give Ottilie a desk, a return route and a new plan
after control ends. In the Concourse simulation she returned after both
release and arrest. The fine of 50 stayed with her on release. Arrest
closed it. Scout owed zero in both runs. A separate two-seat check used
`law.jail` and `law.serve`. The held item stayed in hand through both
trips. The other seat stayed in the Concourse. The clock advanced 2.05 s.

## The result in the game

You open "a bag that is not yours" in front of Bertram. He calls out. The trooper upstairs hears of it, walks to you, and
says: "Stop! You have violated the law!" You can pay, go to the cell, talk, or resist. If you resist and lose, you
wake up in the cell. The cell never makes you wait: you sit it out in one cut of 3 seconds, you pay at the desk, or you
kick out a loose grate and leave through the lost baggage.

## Rules

1. **Respect the player's time** (Jon's ruling). From the word "jail" to a free player is at most 10 seconds of real time
   if the player wants it. No timer runs in the cell.
2. **No witness, no crime.** The law knows only what somebody saw.
3. The engine owns the mechanism. The game owns each law, as data. A place with no law is the same as today.
4. The property bill comes first. If an owner keeps a bill for a thing, the law does not count that thing too.
5. The law never takes an item, and never blocks a story. It never starts in a scene, or in a story window that the law excuses.
6. Nobody dies of an arrest: not the player, not a guard.

## What exists now

| Part | Where | Use |
|---|---|---|
| A broken thing is seen by its owner, and is a bill | `crates/ambition_npc_lives/src/property.rs`: `see_what_broke`, `clear_bill`, `BillsSection` | the pattern for an offence: write, retract, settle, save |
| Rows that a rewind takes back | `crates/ambition_platformer2d_actor/src/body/witnesses.rs`: `Bills`, `BillRow`, `RoomWrite` | reuse `Bills` as it is |
| A broken thing, as a fact with its place and its breaker | `BrokenCommitted {object, room, thing, at, by}` | the crime "damage" |
| A pickup taken, as a fact | `CollectedCommitted {object, by, room}`, written in `ambition_platformer2d_items/src/pickups.rs` | it has no place and no thing. **`chests.rs` writes no such fact (95%)**: step 1 |
| A blow that a body received | `BodyHitResolved`, read by `social.rs::observe_harm` | the crime "assault". Only friends of the victim remember it today, so a guard does not (95%) |
| Sight with facing and walls | `body/watch.rs::sees(solids, eye, facing, target)`, 520 px | who sees a crime |
| A line in a bubble for an occasion | `CharacterCatalog::occasion_line(form, occasion, n)`, `VfxMessage::SpeechBubble` | what a witness and a guard say |
| A walk to a body or to a place | `actor.approach`, `Visit` | the guard's walk |
| A talk that an actor starts | `body/interact.rs::talk_to` | **it picks the nearest player, not the offender (95%)**: step 4 |
| Travel of one body to a room | `TravelOutcomes::request(LiveBodyId, room, zone)` in `ambition_platformer2d_session/src/rooms/travel.rs` | the arrest of one player only |
| A fight that ends at one health | `Fighting {role: FightRole::Survivor, ..}`; `actor.fight_to_yield`; `actor.stand_down` | guards who yield |
| Health floor for a player | `SceneDamageFloor` only, read in `ambition_damage/src/lib.rs::apply_player_hit_events` | **`HealthFloor` and `Fighting` are not read for a player victim (95%)**: step 6 |
| Provocation that stays | `apply_actor_stimuli`, `provoke_actor_in_place`, `NpcProvocationChanged {id, provoked, room}` (in the save) | an arrest must send `provoked: false`, or the guard is hostile for ever |
| A phase machine for residents, saved and rolled back | `crates/ambition_npc_lives/src/office.rs` | the form of `law.rs` |
| A door that a condition opens | `LockWall` with `gated_by` | the cell bars |
| The day clock | `world.wait <hours>`, `jump_clock` | time served |

There is no crime, arrest, fine, bounty or jail in the code (95%).

### Places with guards and cells

| Place | Guards now | Cell now | Verdict |
|---|---|---|---|
| **The Authority**: `authority_concourse`, `authority_plaza`, `authority_manifest_office` | Trooper `concourse_trooper` (`npc_authority_soldier_female`, x 600), Sentry `plaza_bastion_sentry` (`npc_authority_patrol`, x 2830) | none | **First slice.** Every terminal reaches it. It has a theft already: the chest "a bag that is not yours", next to Bertram. Bureaucracy is its joke |
| Western Capital, and the Wet Whistle | Sheriff Crook (`npc_frontier_sheriff`), placed by story flags | none; the civic hall is a front with no room | Second |
| Dry Dock | Marshal Gallus and his ordinances; he is a boss | none | Third: the ordinances only, as signs and small fines |
| Brackenford and Hobford | `fantasy_watch_warden`, `fantasy_old_watch`, `dwarf_guard`; Duckworth on the road | none | Fourth |
| Castle Godwin | Osgood and Dunmore | `castle_godwin_cells`, with a lever and a trapdoor out | Fifth: the cell and its escape are already built |
| The King's Gaol (`intro_barrow_gaol`) | the king | Bob's cell | Do not use. It is story |

## Decisions

**What is a crime.** Four kinds. A law gives each a fine.

| Kind | Fact | Counted when |
|---|---|---|
| `theft` | `TakenCommitted` (step 1) | the thing is in the law's `goods` table |
| `damage` | `BrokenCommitted` | the thing is in `goods`, and no `RoomProperty` row gives it a worth |
| `assault` | `BodyHitResolved` with a player as the source | the victim is a peaceful resident of a law room, and does not have the offender as its `Fighting` foe. One count for each victim in 5 s |
| `escape`, `resisting` | the law itself | see below |

Trespass is not a kind: a locked door does that work.

**Who sees it.** A witness is a living, peaceful body with a character form in the same live room, not driven by a player, for whom
`sees(..)` is true. The victim of an assault is always a witness. The guards are witnesses too. The nearest witness speaks. If nobody
sees it, nothing is written.

**How word reaches a guard.** If the witness is a guard, the law knows at once. If not, the witness says its line, and the law
knows after `word_seconds` (6, **tune**). No body walks with the news: a messenger can get stuck, and nobody watches it. After that each guard of
the law, in every room of the law, knows the offender by sight. The delay is the player's chance to leave.

**The first blow is a warning.** Below `arrest_at` coins, a guard who sees the offender says a warning, once, and does not come. An
accidental swing in a town is common, so one blow (8) is under the limit (15) and a second one is over it.

**Whose crime is it.** The crime belongs to the body that did it, by its `SimId`, as a bill does. Consequences:
- Player 2 is not wanted for what player 1 did.
- A player who does a crime in a possessed body leaves the crime with that body. A guard comes only for a body that a player
  drives now. If the guard arrests a possessed body, the possession ends by its usual road, the row is closed, and the resident goes back
  to its day with the line "He has never done anything like this." The player lost the body, and that is the price.
- The player's own body is not wanted for it. This is a legal trick, and we keep it.

**Held items.** The player keeps everything. The cell has a sign: "PROPERTY: PLEASE KEEP IT. WE HAVE NO FORM FOR IT." So no item is lost, and
no story item can be locked away. A stolen reward is not taken back either: the fine is larger than the reward.

**The end.** Paid, served and let off all close the rows. Small rows are also forgotten after `forget_hours` with no new crime. When the
rows close, all guards of the law stand down. After an escape the rows stay, with `escape` added.

**Several players.** Each offender has their own pursuit. A guard has one pursuit at a time; the lowest `SimId` goes first. The arrest
moves one body. The clock moves only if there is one player: the shared clock is not one player's to move. With more players the
cut is the same and the clock stays.

## Data

A new map `laws` in `game/ambition_content/assets/data/npc_lives.ron`, next to `property`. Its schema goes in
`game/ambition_content_schemas/src/npc_lives/`, and lowers to `LawBook(BTreeMap<String, Law>)` in `ambition_npc_lives`.

```ron
laws: {
    "gate_authority": (
        rooms: ["authority_concourse", "authority_plaza", "authority_manifest_office", "authority_holding"],
        guards: ["npc_authority_soldier_female", "npc_authority_patrol"],
        // The thing (its id prefix, as `worth` of `property`) and its fine.
        goods: {"a_bag_that_is_not_yours": 50, "a_corrected_record": 60},
        assault: 8, resisting: 20, escape: 10,
        arrest_at: 15,
        word_seconds: 6,
        forget_hours: 24,
        talk: "law_authority_stop",
        cell: (room: "authority_holding", out: ("authority_plaza", "plaza_holding_door")),
        // Story windows: from this flag until that flag.
        excused: [("west_errand_waits", "west_errand_case")],
    ),
}
```

`goods` ids are the feature ids that the map gives the chests. Read them in `authority.ldtk` and write the real ones. Content validation refuses an unknown
room, character, node or zone, as it does for `property`.

State, in `crates/ambition_npc_lives/src/law.rs`:

```rust
pub struct LawLedger {                       // rollback resource
    rows: Bills,                             // owner = law id, source = SimId, thing = kind, worth = fine
    let_off: BTreeSet<(String, String)>,     // (law, SimId): one time each; saved with the rows
    pursuits: BTreeMap<(String, SimId), Pursuit>,   // not saved: a loaded offender is Wanted again
}
pub struct Pursuit { phase: Phase, since: u64, guard: Option<SimId>, warned: bool }
pub enum Phase { Told, Wanted, Approach, Challenge, Resisting, InCell }
```

Register it in `rollback_registration.rs`. Register a retractor with `register_room_write_retractor`, as `ResidentWitnesses` does. Save
`rows` and `let_off` with a `DurableSection`, KEY `actor.law_offences`. `Pursuit` holds `SimId`s and ticks only, never an `Entity`.

**The phases.** One system, each 6 ticks, after the damage and item facts of the tick:

| From | When | To |
|---|---|---|
| - | a crime is seen | `Told`, or `Wanted` if a guard saw it |
| `Told` | `word_seconds` passed | `Wanted` |
| `Wanted` | a guard sees the offender, and the sum is at least `arrest_at` | `Approach`: the guard says `law.halt` and walks |
| `Wanted` | the sum is lower | stay; the guard says `law.warning` one time |
| `Approach` | within `EARSHOT` (128 px) and in sight | `Challenge`: the talk opens |
| `Approach` | 12 s passed, or the offender left the room | `Wanted`, and that guard rests 10 s |
| `Challenge` | a choice ran a command | that command's phase |
| `Challenge` | the talk ended with no choice, and 4 s passed | `Resisting` |
| `Resisting` | the offender is at 1 health | `InCell`, by the arrest |
| `Resisting` | the guards all yielded, or the offender left | `Wanted`; no guard comes for 60 s |
| `InCell` | paid or served | closed |
| `InCell` | the offender is in another room of the world | `Wanted`, with `escape` added |
| any | the rows sum to 0 | removed; the guards stand down |

Do not start `Approach` when the offender is in a talk, a scene, a passage, or is out of play.

**Commands and conditions**, published as in `property.rs::publish`. `<who>` is `@initiator` in a talk.

| Line | What it does |
|---|---|
| `law.pay <law> <who>` | takes the fine from `BodyWallet` and closes the rows; refused if the purse is short |
| `law.jail <law> <who>` | the arrest: travel to the cell |
| `law.serve <law> <who>` | in the cell: the cut, the clock, the way out |
| `law.resist <law> <who>` | the fight |
| `law.let_off <law> <who>` | closes the rows, once for each offender and law |
| `law.report <law> <who> <kind>` | writes an offence that a script or a scene decides |
| `law.wanted <law> <who>` | condition: the sum is at least `arrest_at` |
| `law.can_pay`, `law.can_let_off`, `law.in_cell` `<law> <who>` | conditions |

`{fine_of("gate_authority")}` prints the sum in a line. Make it where `owed_to` is made.

## Steps

Each step is one commit.

### 1. A thing taken is a fact

- `lifecycle/object_occurrence.rs`: add `TakenCommitted {object, room, thing: String, at: Vec2, by: Option<Entity>}`, beside
  `BrokenCommitted`. Export it, add the message, and clear it on rollback where `BrokenCommitted` has the same two lines.
- `ambition_platformer2d_items/src/chests.rs`: write it where the chest gets `Opened`. `pickups.rs`: write it beside `CollectedCommitted`.
- Do not write `CollectedCommitted` for a chest. Scripts subscribe to it as `object_collected`, and they would run for chests too.

Tests: open a chest in a room: one fact, with the chest's id, place and opener. Two players press on one tick: one fact.

### 2. Offences that somebody saw

- `law.rs`: `LawBook`, `LawLedger`, `see_the_crime`, the rollback, the retractor, the save section. The `laws` schema and the
  `gate_authority` row. Only the phases `Told` and `Wanted`.
- Occasions in the character files: `law.saw` for a witness, `law.warning` and `law.halt` for a guard. A character with no line says nothing.

| Who | Occasion | Lines |
|---|---|---|
| Bertram | `law.saw` | "That's not yours. It says so on the chest." |
| Ottilie | `law.saw` | "Excuse me! Trooper! Excuse me!" |
| Registrar | `law.saw` | "I am writing that down. In ink." |
| Trooper, Sentry | `law.warning` | "Careful. That's a form, that is." / "Once is an accident. I've a box for accidents." |
| Trooper, Sentry | `law.halt` | "Stop! You have violated the law!" |

Tests, in a new `game/ambition_app/tests/the_authority_keeps_the_law.rs`, with the helpers of `mae_keeps_a_bill.rs`:
the bag opened in front of Bertram is an offence of 50; with Bertram's back turned it is none; one blow on Ottilie is 8 and is a warning; a rewind of the
room takes the row back; a save and a load keep it; the same chest in a room with no law writes nothing.

### 3. The holding room

`generators/authority/make_specs.py` in `game/ambition_map_assets`: `HOLDING = "authority_holding"`, at `(5000, -800)`, size `(1200, 768)`,
`FLOOR` 640. If `make_rooms` refuses the place, move it up. Add its lines to `blurbs.py`.

| Thing | x | Detail |
|---|---|---|
| Door out, `holding_door` | 64 | to `authority_plaza`, `plaza_holding_door` |
| Desk clerk | 330 | `npc_authority_soldier`, node `law_authority_desk` |
| Sign | 330 | "FINES · CONFESSIONS · LOST PROPERTY (SEE BAGGAGE)" |
| Cell bars, `LockWall` `holding_bars` | 640, 16 wide, 144 high | `look: "temple_gate_iron"`, `gated_by: "world.flag_set authority_cell_open"`; a solid lintel above, as in `gaol()` |
| Sign in the cell | 760 | "PROPERTY: PLEASE KEEP IT. WE HAVE NO FORM FOR IT." |
| `start(HOLDING, 800, FLOOR)` | 800 | **the arrest arrives here**, in the cell |
| Cot, `ranger_station_cot` | 900 | an interactable that opens the node `law_authority_cot` |
| Loose grate, `breakable_prop`, `OnRoomReload` | 1090 | stands before the vent |
| Vent, an edge zone `holding_vent` | 1184, 64 high | to `authority_concourse`, zone `baggage_vent`, in the baggage hall at x 1720, `HALL_FLOOR` |

On the Plaza: `door("plaza_holding_door", ..)` at x 2440 and the sign "HOLDING" above it. In the hall, `baggage_vent` is one way: out only.
`authority_cell_open` is never set: the bars are for the look, and the ways out are the cot, the desk talk through the bars, and the vent. The clerk
is 310 px from the bars, so give the clerk a second mark at x 600 and an `actor.approach` when a player is in the cell. A talk needs 128 px.

Tests: the room loads; a body that starts at `start` cannot pass the bars; it can break the grate and arrive in the baggage hall with
no other ability than a strike and a walk.

### 4. "Stop!"

- `interact.rs::talk_to`: add an argument `initiator: Option<Entity>`. `None` keeps the nearest player. Add a public function for `law.rs`. The world waits
  (`WorldInTalk::Waits`) with one player and goes on with more, as the function decides now.
- `law.rs`: `Approach` and `Challenge`. The walk is the visit that `actor.approach` makes. The guard must have no journey and no scene.
- `authority.yarn`:

```
title: law_authority_stop
---
Guard: Stop! You have violated the law!
Guard: Pay the court {fine_of("gate_authority")} coins, or serve your sentence. There's also a form for resisting, but nobody's ever finished it.
-> Pay the fine. <<if condition_pair("law.can_pay", "gate_authority", "@initiator")>>
    <<command "law.pay" "gate_authority" "@initiator">>
    Guard: Thank you. Your crime has been stamped. Please don't take the stamp.
-> Go to jail.
    Guard: Sensible. It's quieter than the Concourse.
    <<command "law.jail" "gate_authority" "@initiator">>
-> I didn't know. <<if condition_pair("law.can_let_off", "gate_authority", "@initiator")>>
    Guard: Everybody says that. Usually I have to look it up.
    Guard: It's your first. I'll file it under weather. Don't make me file it twice.
    <<command "law.let_off" "gate_authority" "@initiator">>
-> Resist arrest.
    Guard: Oh, I was hoping you wouldn't. I've only just sat down.
    <<command "law.resist" "gate_authority" "@initiator">>
===
```

`present_speaker` takes the talker, so one node serves both guards. If `present_speaker` cannot take `@talker`, make one node for each guard.

Tests: with two players in the room, the talk opens with the offender and not with the nearer player; the let-off row is there one time only; paying takes
50 coins and the guard goes back to its place; a player who leaves the room before the guard arrives is met by the Sentry on the Plaza.

### 5. Jail, and out again

- `law.jail`: `TravelOutcomes::request(body, "authority_holding", None)`. A refused travel tries again on the next step of the machine. Set `InCell` when it is committed.
- `law.serve`: a black cut of 3 s for that player's view, with the line "One hour for each ten coins. It was mostly paperwork." The clock advances 1 game hour for each
  10 coins, at most 6, only with one player. Close the rows. Travel to `cell.out`. With one player this uses `jump_clock`, as `world.wait` does.
- Nodes: `law_authority_cot` ("Sit it out." runs `law.serve`; "Not yet."). `law_authority_desk` has "Pay" and "Sit it out" in the cell, and
  outside the cell "What do I owe?" with "Pay". The clerk also has a joke row: "How do I appeal?" "You take a number." "Which number?" "Sixty-five thousand, five hundred and thirty-eight."
- The escape: a player in `InCell` who arrives in another room gets `escape` and is `Wanted` again. Bertram, one time: "You're the first thing to come out of there with legs."

Tests: from `law.jail` to the Plaza by the cot is at most 600 ticks; the held item is still in the hand; player 2 stays in their room and their clock does not jump; the escape
leaves the offence at 60; a save made in the cell loads in the cell, and the cot still works.

### 6. Resisting

- `ambition_damage/src/lib.rs`, the player victim query: read `Option<&HealthFloor>` beside `SceneDamageFloor`, and use the higher of the two.
  `reception_facts` is on the road of actors only, so `Fighting` alone does not protect a player.
- While the phase is `Resisting`, `law.rs` states `HealthFloor(1)` on the offender each tick, and removes it when the phase ends. It is a derived component, so
  it needs no new rollback row. `state_boss_reception_facts` writes to bosses only, so the two writers do not meet.
- `law.resist` adds `resisting` one time. Each guard of the law in the room gets `Fighting {role: Survivor, foe: offender}` by the road of
  `actor.fight_to_yield`. A guard who yields says "Right. That's going in the report." and walks home.
- At 1 health: `actor.stand_down` for the guards, `NpcProvocationChanged {provoked: false}` for each, health to half, then the arrest of step 5. No death fee, no `OutOfPlay`.
- A blow on a guard before a challenge is an `assault`. The guard's own provocation then becomes `Resisting`: do not run two fights.

Tests: a player at 3 health who takes a hit of 5 while resisting has 1 health, wakes in the cell, and paid no death fee; both guards beaten: they stand, and are peaceful after 60 s and
after a save and a load; a pit still kills the player as usual.

### 7. Possession and forgetting

- The rule for a possessed body, and `forget_hours`.

Tests: a possessed Ottilie opens the bag: the row is on Ottilie; after release no guard comes for the player and none for Ottilie; an arrest of the possessed body ends the
possession and Ottilie is at her desk; 24 game hours close a row of 50.

### 8. The other places, one commit for each

| Place | Law | Cell | Its own joke |
|---|---|---|---|
| Western Capital | `capital`; the guard is Sheriff Crook, in the windows that place Crook now. The seven shops keep their bills. An owner whose `patience` is over and unpaid makes one `law.report` | a room `frontier_capital_lockup` behind the civic hall front, copied from the holding room | Crook is exact about paper: "Stop. You have violated ordinance eleven. I'll read it to you." The door of the cell is not locked: "It's rude to leave." |
| The Wet Whistle | none of its own. Mae's bill and her scene stay | - | - |
| Dry Dock | `dry_dock`; the guard is a deputy, not Gallus. Signs of ordinances; `damage` and `assault` only. Excused from the start of the Marshal's encounter, and off after he is beaten | the lockup of the Capital, or no cell: fines only (default) | "Whistling is a fine. He owns whistling." |
| Brackenford | `brackenford_watch`; Watch Warden and Old Watch | the inn's cellar, one barred corner | Old Watch falls asleep: the escape is the open door |
| Castle Godwin | `castle_godwin`; Osgood and Dunmore. All is forbidden, so `assault` and `damage` only | `castle_godwin_cells`, as it is: the lever and the trapdoor are the escape | arrested for a complaint, and sent to the Complaints Department |

Hobford has no law: Duckworth is on the road, and the neighbours already remember harm (`social.rs`). Read the plot pages of ../ambition_story for each place before you
write a window: name the page, and do not copy from it.

Tests, for each place: one crime, one challenge, one way out; and the story's own fights in that place make no offence.

## Traps

- The provocation of a guard is in the save. If the arrest does not send `provoked: false`, the guard attacks on the next visit.
- `authority_gate_guards` is a friend group: a blow on one provokes all. `law.rs` must own that fight, or the guards fight to the death beside the law.
- The Trooper and the Sentry also act in scenes of `cutscenes/west.ron`, and some guards are erased there. Skip a guard that a scene holds, and expect that one is not there. With no guard in any room, `Wanted` simply lasts until it is forgotten.
- The Trooper is on the upper floor and Bertram on the lower. If the visit finds no route in 12 s, the guard goes back. Never move a guard by teleport.
- `administration-dimension.md` says that nothing in the capital fights. This stays true until the player chooses "Resist arrest" or strikes a guard. Change that sentence in step 6.
- A tick of a settled row can be from an earlier session. Use game hours, not ticks, for `forget_hours`.
- `RoomProperty` and `goods` must not both price one thing. The property row wins.
- Gallery and practice rooms (`gallery`, `practice: true`) have no law, also if a list names them.

## Out of scope

Bounty hunters, disguises, bribes, lockpicks, a skill for sneaking, taking stolen goods back, trials, a law for residents against residents, and a wanted level on the HUD.

## When it is done

Steps 1 to 7 are done when the slice in the Authority plays from the bag to each of the five ends (paid, let off, served, escaped, beaten) and the tests above pass in 2D. Each row of step 8 is then its own task.
