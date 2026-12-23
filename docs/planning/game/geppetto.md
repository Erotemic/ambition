# Geppetto plays the stage

Geppetto plays rhythm guitar in the [final fight](final-boss.md). When he
puts it down, he conducts the other fighter. Listen for the three notes
of E minor. Watch his left hand for the thread and his right for the baton.

| Input | Move | How to use it |
| --- | --- | --- |
| Special | Three Part Invention | Send E, G and B in one beat. Each note starts higher and travels faster. Fire from a distance to bring the three notes together. |
| Forward special | Pull Strings | Pull the target toward the baton. On a hit, start an attack or a smash during the pull. If the thread misses, the opponent can punish the recovery. |
| Down special on the ground | Music Box | Hit low and set a pedal in front of you. It can launch twice. Either fighter can step on it after it arms. |
| Down special in the air | Broken String | Drive the baton down. The thread pulls you back a short distance. Allow room below you for the catch. |
| Up special | Fly by Wire | Strike above your head and swing on the wire. Steer toward the stage. Only the start of the lift can hit. |
| Grab | Casting Call | Catch a shield with the thread. Run first to extend the cast. In the air, the thread hits and pulls. |
| Taunt | Thank You, Goodnight | Bow to the audience. The three notes play in reverse. |

## Try these sequences

- Hit with a jab. Tap again for Answer, or direct the next hit up,
  forward or down. After a low hit, use Music Box to put a pedal under
  the opponent. Jump with them and hit up, or wait for their landing.
- At the edge, pull a fighter in with the thread. Use Downbeat for a
  strong hit in front of you. If they pass overhead, use Raise the Roof.
- When the other fighter sets a pedal, take the first launch. Watch for
  the second pulse when you land.

## Authoring

Both fights use `data/movesets/geppetto.ron`. The Smash facet in
`data/fighters/npc_geppetto.ron` sets percent damage, weight and movement.
The move times stay the same. At 60 ticks per second, one beat at 150 BPM
takes 24 ticks. The three notes start eight ticks apart.

The sprite renderer uses `targets/characters/_geppetto_motion.py` for the
poses and `targets/props/geppetto_combat_fx.py` for the effects. The sound
renderer uses the `fighter.geppetto.*` cues.
