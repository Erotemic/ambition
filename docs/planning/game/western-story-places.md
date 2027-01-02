# The West: the next places and people of the story

**State:** PLANNED. The story now needs these places in the Frontier, and a change to two scenes that are in the game.
The [Western capital](world-composition.md#western-capital), [Dry Dock and Halfway Siding](leadensaddle.md) and the
[railway](seamless-railway.md) own what exists.

**Story source** (private; events stay there): `arcs/western-independence-and-aftermath.md`, `arcs/western-power.md`, <!-- cite-ok: ambition_story path -->
`characters/chug-norris.md`, `characters/galwah.md`, `adventures/western-recreation.md`. <!-- cite-ok: ambition_story path -->

Build each place so that it is good with no story in it. Then put the scenes in.

## The embassy district of the capital

No room or person of it exists. It is a street where a visitor meets other countries without a gate.

- **Missions with a front and one room each:** Math, Business, and the United States of Automata. The last one is the
  first meeting with the people and the signs of Automata, so give it two or three residents.
- **One more plot** has a mission that the town argues about. Build the front, a flagpole and a yard, and set the tenant with
  `present_when`. Use only the invented mark of the Evil dimension.
- **An empty plot with a sign** for Pirates and Ninjas. Their real mission is a secret place in another part of the
  city. A player can find it, and nothing depends on it.
- **A town hall** with a floor for a public debate: a stand for each of two speakers, seats, and a gallery. Hugh Izzy is a new
  resident and speaks here.
- Science, Dinosaur and Administration have no mission. Magic, Noodle, Art and Fantasy have no part in this.
- The region state `region.western_gates.sovereign` exists (`west_the_towns_are_told`). The missions open after it. The
  street can be there before, with plots to let.

## A hospital in the capital

Dr. Barker stands in the market and has no place of work. Give the city a small hospital: a ward with beds, a store for
medical cases, a waiting room and a door for a stretcher. One nurse and two patients live their day there.

## A freight locomotive of Halfway Siding

Chug Norris is a new locomotive of the same family as the others (`npc_frontier_*`, liveries in
`_locomotive_liveries.py`): an engine, and a walker when it stands up. Keep the large scale.

- They wait at the siding by day, haul freight on the line, and have a place at an outdoor counter that is high enough for them.
- A state of the region makes Chug wait, and another one sends them back to work. The freight on the line shows the
  difference. A player can ride with them after that.
- The freight yard of the siding gets one climb for a visit with Galwah, who has the dash by then.

Wee Willie Clinker is the purple engine with the nightcap that the story names only for now. He is in the game.

## A coal town

The story has a fight for the coal of the West, and the game has no mine or town where the coal comes from.

- One street at the head of a mine, a tipple, a company shop, and houses. It joins the railway by a spur or the desert
  road by a side exit.
- A small stage for a travelling show. Patsy is a new resident who leads it.
- Loose coal in heaps that a body can take in. [Papa Bear's fight](bosses.md#papa-bear-and-the-coal) uses them.
- Floyd works in the West for a time. Give him a workshop here, with a `present_when` that is not true at the same time as his
  place in Castle Godwin.

## Cans with Galwah

Scout knocks a can into the air and keeps it there. Galwah draws and shoots it before it lands. Start with one can, then
more. It is a thing to do in the evening and not a quest, and Scout needs no gun. The place is the parkour
ground outside the town. The same draw shows in one fight on the road to the research site in the high
country, where he goes with Scout and Fia now and nothing attacks.

## Two scenes in the game that the story changed

`data/cutscenes/west.ron` plays both. Read the private page before you start.

| In the game | In the story now |
|---|---|
| **The two gates.** The night starts at the capital (`frontier_gate_night`), goes to Halfway Siding, and ends with the telegrams. | The ride by train to Halfway Siding is first. That gate calls the capital, and the second part is fitted there. The large fight in the streets follows, with allies, and then a festival. |
| **The doctor's errand.** The case is behind the desk of the Civic Concourse (`west_at_the_desk`). | The case comes from the medical store in Goodhart, so Scout goes through the gate and back. It still has no clock that the player can lose to. |

- The stealth room of four lamps is good. Keep it, and use it for the first gate or for the guards of the second.
- The street fight needs Oiler in his large form (`npc_oiler_buff`, which one scene of the West already uses), Fia in hers
  (`npc_fia_partial_void`, which no scene uses), people of the city, and one or two engines that carry and push and do
  not all fight.
- The festival has fireworks over the heights, whistles of the engines, and people in the street. It can be the end of a
  demo that stands alone, so give it an end that a player can stop at.
- The officer of `west_at_the_gate` stays in custody. In the story this officer is a young man. The game uses
  `npc_authority_soldier_female`, and `acting_sheriff` says "she".

## Open

- Each section above.
