# The Voyage of the Beagle, and Badely's ship

**State:** in the game: the quest, the flight, both fights, the film, the raids after it and the six rivals. The
design of the story is in the private story repository.

Charlie Beagle, a naturalist, and Cam Canary, who holds the camera, charter
Captain Roo Badely's ship to film stochastic parrots for QED TV. Another crew
attacks. The film that comes out is not the film that they came to make.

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

## The ship flies (Jon, 2026-12-29)

> Badely's ship needs to be able to fly in the sky, and the raid attack / defense encounters happen there, and we
> have a plank between the two ships that are raiding. We likely have backgrounds for "at sea" and "in air",
> especially as we have the ships climb higher into the atmosphere.

Both ships are in one room, `pvn_voyage_raid`, with the plank between them. Keep them there. A shield wall closes
the west end during the defence. `pvn_voyage_ship` is the ship alone, on the way to the island.

**The trip has a shape you can see: water, clouds, stars.**

1. **Cast off.** You board at the docks. The deck is at sea: waves, spray, coast islands going by. The hull rocks by 3 px.
2. **"Take her up!"** Roo turns the wheel. The burning sharks in harness pull, the sea goes down out of the picture, a bank of cloud goes over the deck for about a second, and she comes out above it.
3. **The rival comes up out of the clouds** behind the stern. First a mast, then the whole ship, drawn small and far, then alongside with a bump. The plank falls. **Now both ships are in one room.**
4. **Defend.** The boarders come over the plank and out of the rigging of **their** ship. The camera shows both decks when you stand near the plank.
5. **Attack.** The plank is free. You run over it with Bess, Mary and Annet, and fight along the rival's deck to the captain. Both ships climb all the time: at the second wave the sky is a darker blue, and at the captain's fight it is nearly black, with stars, and the air is thin and quiet.
6. **Home.** The plank goes, the rival sinks back into the clouds, and she comes down to the sea.

**Raids after the story.** Speak with Roo at the wheel: *Go home*, *To the island*, or *Go raiding*. A raid is a defence or an attack, by turns, with the same two ships and other crews. It pays, and it is new each day.

**It is not a ship that the player steers.** Roo has the wheel, and the player says where to go.

The first share of each day is 30 coins and a gold nugget. A death starts the fight of the right deck, and the
first crew stays beaten on the second one. `room.backdrop <theme> <seconds>` and `room.sky_scroll <speed>` change
the sky while the player stands in the room. The collision floor does not move.

## Files

| Part | Files |
|---|---|
| Rooms | `voyage.ldtk`, the generator `voyage` |
| Story | `dialogue/sandbox/voyage.yarn`, `data/cutscenes/voyage.ron`, the quest row and the two encounters |
| Check | `dev_checks::the_voyage_of_the_beagle` |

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

- The words are the story repo's (`arcs/voyage-of-the-beagle.md`). Bight, Neap and <!-- cite-ok: ambition_story path -->
  Holdfast are placeholder names. The exchange of Cornett is not reviewed. The slate and
  the hail are new lines.
- Roo fights at the player's side. Holdfast gives in and goes home with his cutlass.
- The system is `callers` ([conversations](../../systems/conversations.md)). The check
  is `dev_checks::the_rivals_of_roo`.

## Open

- **Pictures of the pirate and ninja rooms** (seen 2026-12-26; look again first). White labels are hard to read on a
  pale sky or wall. An outdoor room ends at a high column of brick or earth. The ladder on the bow of Wreckers'
  Reef is beside the mast stump. The name board of the brig shows only an anchor. The dark roofs at the front of the
  port's and the village's backdrops are heavy.
- **Thermidor can be too easy:** a scripted player beat him in 26 s and lost 3 of 60 health.
