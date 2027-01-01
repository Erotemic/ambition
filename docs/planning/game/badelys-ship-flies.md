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
below the plank and beyond the bow in both rooms. Check the captain's
introduction in the full story separately from the route.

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

Measure the cost of the view across the plank. Check that both decks fit.

### 2. A backdrop that can change while you stand in the room

- A room has one backdrop now, set when it is built (`parallax.rs`). Add a command `room.backdrop <theme> <seconds>`: the new theme's layers fade in over the old ones. It is for the picture only, but the **choice** is room state, so a rewind and a guest who joins see the right sky.
- With the fade, a bank of cloud crosses the screen. The flight to space has such a cloud (`presentation/climb.rs`): use that part, and make it general if it reads the ship.
- `sky_scroll` can change with it: 60 at sea, 90 in the clouds, 140 high up.
- On a Low setting: cloud, cut, and no fade.

### 3. The scenes

- `voyage_cast_off`: ropes off, the docks slide away to the west. `voyage_take_her_up`: Roo's line, the change to `pirate_high_sea`. `voyage_rival_comes`: the rival as a picture in the far layer, then the near one, a bump (shake 5 px), then the change of room.
- Each can be skipped, and the end state is the same when it is.
- After the film has been shot, a new trip starts with the short form of each: 3 s at most.

### 4. The third sky

- A theme `pirate_upper_air`: a sky from dark blue to black with the first stars, the edge of the world bent and bright, the cloud floor far below. Put the painter in `backgrounds/voyage_cards.py` beside the others. `pirate_high_sea` is used for the first wave, and this one from the second.
- Frost on the ropes, and the crew's breath shows.

### 5. Raids that come again

- A command for Roo's talk that starts a raid by its name. Two to begin with: a defence with three waves, and an attack with a captain. Take the crews from people who exist: prawns, the ninja of the village, sky lookouts.
- One raid pays each day; others are for fun. Pay 30 coins and one thing from the hold. **Tune.**
- Add it to [ways to start a system](../engine/ways-to-start-a-system.md), so a developer can start it from the menu.

### 6. She is seen from elsewhere

In the port and at the cove she sails over the far sea, and sometimes goes up into the clouds. The prop `port_sky_ship` is there already.

## Tests

- With the player's inputs: board, defend, cross the plank, beat the captain, open the hold, go home.
- Die in the defence, and die on the rival's deck: the fight starts again and nobody is shut out.
- Fall off each side of both ships and off the plank.
- A rewind across a change of the sky, and a second player who joins high up.
- Frames for Jon: at sea, in the cloud, the plank with both ships, and the stars.
