# The Voyage of the Beagle, and a polish pass on Pirates and Ninjas

**State:** first version built 2026-12-26: the three rooms, the cast, the talk,
both fights and the film. Not playtested yet.
**Direction:** Jon, 2026-12-26: polish the Pirates and Ninjas dimension, and
start on what the Voyage of the Beagle quest needs. The design is in the story
repo, in the Beagle arc and in the Pirate-Ninja world page.

Charlie Beagle, a naturalist, and Cam Canary, who holds the camera, charter
Captain Roo Badely's ship to film stochastic parrots for QED TV. Another crew
attacks. The film that comes out is not the film that they came to make.

**Changing (Jon, 2026-12-29):** [Badely's ship flies](badelys-ship-flies.md). Both fights move to one room with both ships, and the trip starts at sea.

## The quest

It is optional, and nothing else depends on it. Quest id: `beagle_voyage`.

| Beat | Room | What the player does | Flag or encounter |
|---|---|---|---|
| The charter | `pirate_port_docks` | Talks to Charlie, and signs on as the scout for locations | `beagle_signed_on` |
| Aboard | `pvn_voyage_ship` | Talks to Roo on his flying, burning wooden ship. He tells a tale to the camera | `beagle_tale_told` |
| The shoot | `pvn_voyage_isle` | Climbs to three places where the parrots are, and films each one | `beagle_filmed_roost`, `beagle_filmed_pool`, `beagle_filmed_wreck` |
| The attack | `pvn_voyage_raid` | Defends the deck | encounter `beagle.boarders` |
| Counterboard | `pvn_voyage_raid` | Crosses the plank and beats the rival captain | encounter `beagle.rival_captain` |
| Booty | `pvn_voyage_raid` | Can open the hold's chest. The quest does not ask for it | `beagle_took_booty` |
| The wrap | `pvn_voyage_ship` | Talks to Charlie | `beagle_wrapped` |
| The film | `pirate_port_tavern` | Can watch it on the television in the Drowned Compass | `beagle_film_seen` |

**The joke that carries it:** Roo tells a tale. The parrots repeat pieces of it
in the wrong order. Roo hears a parrot's version, likes it better, and tells
that one. The player hears the tale change at each beat.

**Rules from the design:** Zorlack is not in it. No new way to swim. Taking the
booty is not judged. A parrot here is a bird; Cam is a person.

## Who writes what

| Part | Files |
|---|---|
| Polish, and the hooks in the port | `pirates_and_ninjas.ldtk`, the generators `pirate_port` and `ninja_village`, and their dialogue |
| Rooms of the voyage | `voyage.ldtk`, the generator `voyage`, its rows in `worlds.ron` and `area_cards.ron`, and the ship and isle props |
| Cast | the sprites and character files of `npc_carmen_canary`, `npc_rival_captain` and `npc_rival_deckhand` |
| Story | `dialogue/sandbox/voyage.yarn`, the quest row, the two encounters, the film's scene, and the test |

The gangway connects `docks_voyage_gangway` to `voyage_ship_gangway`.
The ladder connects `voyage_ship_ladder` to `voyage_isle_landing`.
The [raid](badelys-ship-flies.md) puts both decks in one room.
The shields at the west end of the plank lift after `beagle.boarders`.

## Names that Jon has not chosen

These are first versions, to change freely: the rival captain and crew, Cam's
clothes and manner, and the tale itself.

## Names and looks that Jon chose (2026-12-26)

- Cam is an anthropomorphic yellow canary.
- Roo's ship is the Thrasher. The name is temporary. If the Mockingbird cannot
  be used as a boss, the ship becomes the Mockingbird. Jon wants to keep the
  Mockingbird as a boss, so do not use that name for the ship before he decides.
  Keep the ship name out of ids, flags and file names.

## The rivals who come after (2026-12-29)

Jon asked for more pirates against ninjas, and for a mechanism in the game that brings a
rival. Six captains come aboard the Thrasher, one at a time: Musgrave, Caddick, Bight,
Neap, Cornett and Holdfast. Iron Mary has a slate with the bookings, before the parrots
are filmed and after the film is made. She sends up the next one, or one by name, as
often as the player asks.

- The words are the story repo's (`arcs/voyage-of-the-beagle.md`). Bight, Neap and
  Holdfast are placeholder names. The exchange of Cornett is not reviewed. The slate and
  the hail are new lines.
- Roo fights at the player's side. Holdfast gives in and goes home with his cutlass.
- The system is `callers` ([conversations](../../systems/conversations.md)). The check
  is `dev_checks::the_rivals_of_roo`.

## Open faults in the pirate and ninja rooms

Seen in pictures of each room of `pirates_and_ninjas.ldtk` on 2026-12-26, and
not repaired. The enemies were not fought: nobody has judged them in play.

- **Labels:** white labels are hard to read on a pale sky or wall (the sky
  lookout, the tea house, the names over doors).
- **Room edges:** an outdoor room ends at a high column of brick or earth.
- **Wreckers' Reef:** the ladder on the bow is beside the mast stump, not on
  it. The east rock has a green blur.
- **Brig at the docks:** her name board shows only an anchor.
- **Backdrops:** the large dark buildings and roofs at the front of the port's
  and the village's backdrops are heavy.

## Open work on the voyage

- **The Hall:** Cam, Thermidor and the three prawns have lines and a place in
  the order, but the Hall is not made again with them.
- **Not tested:** the player dies or leaves in the middle of a fight.
- **One early probe** in `pvn_voyage_raid` reset the room at about tick 107.
  Nobody saw it again, and the cause is not known.
- **Thermidor's difficulty:** a scripted player beat him in 26 s and lost 3 of
  60 health. He can be too easy.
- **Brains:** a `Fighter` brain hops at the joint of two deck solids and does
  not attack. The `footsies` tactic does not attack when the body is cornered.
  The crew uses neither. The engine faults are open.
