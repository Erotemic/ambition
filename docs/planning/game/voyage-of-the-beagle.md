# The Voyage of the Beagle, and a polish pass on Pirates and Ninjas

**State:** first version built 2026-12-26: the three rooms, the cast, the talk,
both fights and the film. Not playtested yet.
**Direction:** Jon, 2026-12-26: polish the Pirates and Ninjas dimension, and
start on what the Voyage of the Beagle quest needs. The design is in the story
repo, in the Beagle arc and in the Pirate-Ninja world page.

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
| The attack | `pvn_voyage_ship` | Defends the deck | encounter `beagle.boarders` |
| Counterboard | `pvn_voyage_rival` | Crosses the plank and beats the rival captain | encounter `beagle.rival_captain` |
| Booty | `pvn_voyage_rival` | Can open the hold's chest. The quest does not ask for it | `beagle_took_booty` |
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

The zones that join them: `docks_voyage_gangway` ↔ `voyage_ship_gangway`,
`voyage_ship_ladder` ↔ `voyage_isle_landing`, `voyage_ship_plank` ↔
`voyage_rival_plank`. The plank is open after `beagle.boarders` is cleared.

## Names that Jon has not chosen

These are first versions, to change freely: the rival captain and crew, Cam's
clothes and manner, and the tale itself.

## Names and looks that Jon chose (2026-12-26)

- Cam is an anthropomorphic yellow canary.
- Roo's ship is the Thrasher. The name is temporary. If the Mockingbird cannot
  be used as a boss, the ship becomes the Mockingbird. Jon wants to keep the
  Mockingbird as a boss, so do not use that name for the ship before he decides.
  Keep the ship name out of ids, flags and file names.

## Open faults in the pirate and ninja rooms

Seen in pictures of each room of `pirates_and_ninjas.ldtk` on 2026-12-26, and
not repaired. The enemies were not fought: nobody has judged them in play.

- **Labels:** white labels are hard to read on a pale sky or wall (the sky
  lookout, the tea house, the names over doors).
- **Built posts:** the thick posts and beams of the Structure layer are still
  in the waterfront's stair, the net loft, the docks' gantry and the gate
  shrine.
- **Room edges:** an outdoor room ends at a high column of brick or earth.
- **Sky lookout:** a stone ceiling with grass goes across the open sky, and
  there is grass on the ship's deck.
- **Wreckers' Reef:** the ladder on the bow is beside the mast stump, not on
  it. The east rock has a green blur.
- **Lighthouse Point:** the ground is one flat length with two enemies.
- **Bamboo Pass:** it ends at a waterfall, and there is no way on.
- **Brig at the docks:** her name board shows only an anchor.
- **Chests:** they are too large beside the people.
- **Backdrops:** the large dark buildings and roofs at the front of the port's
  and the village's backdrops are heavy.

## Open work on the voyage

- **The Hall:** Cam, Thermidor and the three prawns have lines and a place in
  the order, but the Hall is not made again with them.
- **Not tested:** the player dies or leaves in the middle of a fight.
- **One early probe** in `pvn_voyage_rival` reset the room at about tick 107.
  Nobody saw it again, and the cause is not known.
- **Thermidor's difficulty:** a scripted player beat him in 26 s and lost 3 of
  60 health. He can be too easy.
- **Brains:** a `Fighter` brain hops at the joint of two deck solids and does
  not attack. The `footsies` tactic does not attack when the body is cornered.
  The crew uses neither. The engine faults are open.
