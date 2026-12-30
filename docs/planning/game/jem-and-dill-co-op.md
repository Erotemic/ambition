# Jem and Dill: the second and the third player

A second player used to get a copy of Scout. Each seat now keeps its home
robot across a replay. The first seat has Scout. The next two start with
Jem and Dill. A guest can select a free robot in the pause menu. The
change takes effect at a safe position (`1a948b79cc`, `6022c73192`).

## Decisions

1. **The seat states the character:** the first player is Scout, the second Jem, the third Dill. The character belongs to the seat, not to the order of joining. A player who leaves and comes back is the same robot.
2. **The same kit as Scout, for now.** The same abilities, moves, health and speed, so each room that Scout can pass, they can pass. Only the looks and the name differ. A kit of their own is a later step.
3. **The same body box as Scout, 48 px.** Jem is drawn a little lower than that and Dill a little higher. The rooms are built for 48.
4. **The name is that of the robot whose player opened the talk.** It is the character of the seat, not of the body that the player possesses or wears as a costume.
5. **The resident is not there while a player is that robot.** There is never a second Jem beside Jem.
6. Seat one stays Scout. The opening is Scout's own story.

## What to use

- Use `player()` in Yarn and `{player}` in scenes. Use `player_is` for a
  rule. A costume or a borrowed body does not change the speaker's name.
  The two-player test checks that Garrett greets Jem and that Scout does
  not receive the line (`83c66579c2`, `d759ce2849`).
- Use `party.has` to check a home robot. A note takes the place of the
  resident. Build the room again to restore the resident after the guest
  leaves (`600cb45f53`).
- Both robots use the same moves as Scout and the same body size.
  The robot rig supplies their poses (`bec12944b7`).
- The three-player test takes one guest through a door. It checks the
  view and HUD for each seat (`7fad6feb26`).

## Later, for Jon

Jem can break rock and see what is in it. Dill can throw a jar. Decide
how Garrett feels when all three come home.
