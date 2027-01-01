# The salt mine trip and the first dungeon

**State:** in the game. The trip is the model for travel with company, and the
mine is the first dungeon. The general rules for travelers are in
[character journeys](../../systems/character-journeys.md).

Jon, 2026-12-28: "this is going to be like the basis for a lot of gameplay if we
do this right".

## The rules of the trip (Jon, 2026-12-28)

1. **Company costs no time.** A trip with others takes no longer than the same
   road alone. "We don't want escort quests."
2. **They go ahead of the player.** They speed up to match a fast player, up to a
   limit. They slow down for a player who is far behind.
3. **A straggler catches up.** The others do not stand and wait for one.
4. **They come through a door with the player,** also when the player goes first.
5. **To talk to a member never ends the trip by default.** The first answer keeps
   the player in the party. The last one leaves it.
6. **The double jump is a big unlock.** It can be shown early, but only a few
   people have it. Alice and Bob do. Do not give it to others without asking Jon.
   The player keeps each verb of the sandbox while the game is in development. Do
   not give a person the jump to repair a road: change the road.

## The dungeon (Jon, 2026-12-29 and 2026-12-30)

> This just introduces players to the concept of enter a dungeon, get a key,
> unlock the boss door, fight, get a prize. The food the puppy slug eats are
> carrots, and even though you are underground, the carrot roots go very far down
> and you can cut them off as stalactites ... They respawn every day or every time
> you request to raid regardless.

> The party should not be able to go through the door unless either one of them
> picks up the boss key or if you pick up the boss key. If you're part of the
> party, you should probably be the one to pick up the boss key, and they should
> wait for you to do it. ... they should actually fight the puppy slug rather than
> just try and get to the door behind the gate constantly and not fight.

> I kind of like the puppy slug calming down so you can pet it, and that's how it
> responds. ... you can battle this puppy slug many times, and that's how the
> adventurers sort of earn their living.

| Room | What is in it, in the order of the road |
|---|---|
| `intro_salt_adit` | The way down from the gallery under the workshop, and the meeting place |
| `intro_salt_run` | A rat, a salt elemental, the spider, the chimney, two elementals, the plague rat, the big chest with the key, and the chained door |
| `intro_salt_cavern` | A drop, the Great Puppy Slug, three carrot roots, the bars, and the strongbox |
| `intro_salt_roots` | The seam, the survey marks and the way out to the forest |

- **The key is a lesson that is given one time.** The door stays open after it.
- **The party waits for its guest.** With a guest it stands clear of the chest and
  the door until the guest takes the key. With no guest, the member in front takes
  the key and opens the door. In a live room the lock holds for all.
- **The party goes to the pit and fights.** Its destination is the slug until the
  slug is calm. Then it goes on to the seam.
- **Blows alone cannot end a phase.** Each meal ends one. The party alone cannot
  calm the slug, and the guest cuts the first carrot. A companion's blows make openings.
- **The slug does not die.** After three roots it lies down, yields and can be
  petted. Keep the death row out of this sequence.
- **Nobody is shut in.** The pogo crystals of the pit lead back to the gallery.
- **The mine is new** each day, after a rest, and at each trip that a player asks
  for (`room.renew`). It waits until nobody is in the room. It does not touch the
  key chest or the door.
- **The pay** is five coins for a guest, one share for each rest. Duckworth pays
  at the seam.
- **In combat** two members are in front and two behind. They share targets and
  leave out a foe that they cannot reach. A party with a guest does not go home
  for an injury. Its members mend between fights. A member can still be lost for
  good outside the fights that keep one health.

**Do not add** a second health bar, smaller slugs or a longer howl. The three
moves are clear. Keep the cavern clear of elementals. The aim of 40 to 70 seconds
is for a player who must first find the solution.

`boss_door_frame` is the look for the door of each later boss. For the next
dungeon take the chest, the door frame, the bars and `room.renew` from here. A
trip adds only data: a place, who comes, what they do there, and what they say.

The lines of the party on the road, at the slug and at the seam are provisional.
A line for a walk has `walks_on`, so that it stops nobody.

## Checks

`hobford_expedition`, `the_salt_mines_slug_is_its_boss` and
`company_costs_no_time_on_the_road_to_the_seam`. The last one plays the same
inputs alone and with the party, with the vermin removed and the slug calm.

## Open

- **One full run.** No check plays the whole trip with live enemies and the
  player's inputs: the inn, the key, the drop, three carrots, the bars, the pay and
  the forest, with the party. Look at a late arrival at the pit, and at Caper and
  Jean-Claude, who can stand close together between attacks.
- **Music.** The slug shares `fast_paced_violin_boss` with other bosses. If it gets
  a track, the idea is a dog's tune in the style of the violin.
