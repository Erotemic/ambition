# Badely's ship flies, and the raids are on it

**In progress.** Jon requested the flight and the two decks on 2026-12-29.

> Badely's ship needs to be able to fly in the sky, and the raid attack / defense encounters happen there, and we have a plank between the two ships that are raiding. We likely have backgrounds for "at sea" and "in air", especially as we have the ships climb higher into the atmosphere.

**Goes with:** [the Voyage of the Beagle](voyage-of-the-beagle.md), which stays the story. This page changes where it happens.

## Joined decks

`269aabd7b0` replaced the exit between the ships with a 160 px plank in
`pvn_voyage_raid`. Both fights and the chest use this room. A shield wall
closes the west end during the defence. Keep the two ships in one room.
The ship alone still serves the voyage to the island.

The input check `the_rivals_ship_is_boarded_by_the_plank_and_left_again`
crossed both ways and reached the hold. The fall check recovered Scout
below the plank and beyond the bow in both rooms. The full story check
`scout_makes_a_film_and_takes_the_booty` crossed the plank, beat the
captain, took the chest, returned and watched the film. Keep the direction
key down across ticks when you walk over the plank (`033720e95d`).

## The design

**The trip has a shape you can see: water, clouds, stars.**

1. **Cast off.** You board at the docks. The deck is at sea: waves, spray, coast islands going by. The hull rocks by 3 px.
2. **"Take her up!"** Roo turns the wheel. The burning sharks in harness pull, the sea goes down out of the picture, a bank of cloud goes over the deck for about a second, and she comes out above it.
3. **The rival comes up out of the clouds** behind the stern. First a mast, then the whole ship, drawn small and far, then alongside with a bump. The plank falls. **Now both ships are in one room.**
4. **Defend.** The boarders come over the plank and out of the rigging of **their** ship. The camera shows both decks when you stand near the plank.
5. **Attack.** The plank is free. You run over it with Bess, Mary and Annet, and fight along the rival's deck to the captain. Both ships climb all the time: at the second wave the sky is a darker blue, and at the captain's fight it is nearly black, with stars, and the air is thin and quiet.
6. **Home.** The plank goes, the rival sinks back into the clouds, and she comes down to the sea.

**Raids after the story.** Speak with Roo at the wheel: *Go home*, *To the island*, or *Go raiding*. A raid is a defence or an attack, by turns, with the same two ships and other crews. It pays, and it is new each day.

**It is not a ship that the player steers.** Roo has the wheel, and the player says where to go.

## Steps, one commit each

### 1. Check the view

`0f440c63df` widened the camera at the plank. Both deck edges fit.
See the [Medium view measurement](../../../dev/ambition_dev_measurements/summaries/voyage-plank-2027-01-01.md).

### 2. A backdrop that can change while you stand in the room

`81cb96a7a7` stores the choice and fade with the live room. Use
`room.backdrop <theme> <seconds>` and `room.sky_scroll <signed speed>`.
Low and Potato cut in the cloud. The upper sky diverged on a rewind because the restored scene lost its
start conditions. `167adc042a` keeps those conditions in the library.
`the_upper_sky_fades_on_the_same_ticks_under_rewinds` and the guest check
passed with the same sky on both runs.

### 3. The scenes

`033720e95d` moves the dock away, takes the ship through cloud and brings
the rival alongside in two stages. `e07a7b8759` brings the ship back and
saves a berth when the ships part. The skip check held Cancel through the
climb and the approach. It reached the defence with no false ship in view.

### 4. The third sky

`3ab570f85f` added the curved horizon, stars, ice and breath.
`033720e95d` takes the room up on wave two. Keep all four sky paths in
the runtime catalog. A file on disk alone can leave the view black.

### 5. Raids that come again

`e07a7b8759` and map `46eee99` give Roo the choice at the wheel. After
Charlie ends the shoot, select **Go raiding**. A defence of three waves and an attack
on the captain take turns. The first share each day is 30 coins and a
gold nugget. The [developer menu](../engine/ways-to-start-a-system.md)
can also start a raid.

`roo_alternates_raids_and_splits_the_takings_once_a_day` calls each raid
through the dialogue and sends the encounter result. The full story check
fights both crews. `daa8d33332` supplies `world.checkpoint`.
`the_crew_can_try_each_deck_again` checks that death starts the right
fight and that the first crew stays beaten on the second deck.

### 6. She is seen from elsewhere

In the port and at the cove she sails over the far sea, and sometimes goes up into the clouds. The prop `port_sky_ship` is there already.

## Tests

- With the player's inputs: board, defend, cross the plank, beat the captain, open the hold, go home.
- Die in the defence, and die on the rival's deck: the fight starts again and nobody is shut out.
- Fall off each side of both ships and off the plank.
- A rewind across a change of the sky, and a second player who joins high up.
- Frames for Jon: at sea, in the cloud, the plank with both ships, and the stars.
