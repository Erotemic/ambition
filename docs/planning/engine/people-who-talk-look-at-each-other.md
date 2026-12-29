# People who talk look at each other

**Status:** The shared rule is active. Renderer commit `87a38e64` adds the four rows to generated townsfolk who have chair poses.
The glance uses the front view and the eyes. The rig has no separate yaw for the head.
The placement override waits for the first placement that needs it. Every kind of talk uses the shared rule. The parts that are done are in [conversations](../../systems/conversations.md#who-looks-at-whom).
**Queue:** [story spine](../queues/story-spine.md).

Jon (2026-12-27): "We should really have characters that are interacting with each other look like they are interacting with each other", and
"correctness by default is what we really want", with a warning when the animation is missing, and an override.

## Rules

- **Attention is a fact about a body, with one owner.** Each kind of talk says who attends to whom. One system turns bodies.
- **Correct by default.** An author names who talks and writes the lines. The engine finds each body's posture and picks how it turns and how it talks.
- **Posture decides how a body turns, not whether it takes part.** A seated person turns to the partner too.
- **Being named in a scene is the opt-in** to turn. Jon ruled (2026-11-24) that a standing body turns only when it opts in. That stays for a body that no talk names.
- **Nothing is silently wrong.** The body does the best that it can and the author gets a warning. It is never an error, and it never stops a scene.

## 1. Rows that make it better

The art is optional, and the code uses each row as soon as a sheet has it (`chargen/motion.py` in the sprite renderer; each is one `_seq` from poses that exist).

| Row | Pose |
|---|---|
| `chair_talk` | `k.sitting` with the hand and mouth keys of `talk_keys` |
| `chair_look_back` | `k.sitting`, the shoulders turned 35 degrees and the head 70 to the back (tune) |
| `lie_awake`, `lie_talk` | `k.lying(face_up=True, blink=0.0)`, the head turned to the viewer's side; the second with the mouth keys |

- Give them first to the people who have the chair rows.
- Nobody lies in bed awake now: a bed shows only `sleep`. When a resident can lie awake, its seat states the posture `Lying`.
- A walker's head is drawn from another side than the `talk` row's, so a body that walks and speaks keeps its mouth shut.

## 2. An opt-out for one body

`attends: false` on an `NpcSpawn`: no talk turns this body, ever. Add it when the first placement needs it. For a character there is `in_talk: KeepsSide`, and
for one scene `stage` with `look`.

## Do not

- Do not give the residents `turn_to_visitors` to solve this. It turns them to the **player**, away from each other.
- Do not write a fixed `Left` or `Right` where the default is right. It is wrong as soon as a body moves.
- Do not test for a posture by a character's name or a room's name.
- Do not add a check script, and do not turn a warning into an error.

## Done when

In Mara Town, the tavern, a coach of the railway, Hobford's inn (at the tables too) and Garrett's workshop, a film with the text hidden shows who talks to whom and who speaks.
Film each with the player who walks in, stands, and leaves in the middle of a line. In a hosted game with two players in the tavern, both see the same.

The medium preset clips cover Mara Town, the tavern, a railway coach, the Plough and the workshop.
The coach and the Plough show a seated speaker with `chair_talk`. At the desk the clip shows the turns.
They do not show a speaking pose at each seat or a departure during a line at every location.
The hosted tavern check compares the facing of each body on the host and guest after the speaker changes
(`a_guest_sees_the_same_turns_at_the_tavern_table`).

The pet, the card tables and the bands place two bodies by their own rules. When one of them needs a change, make it a source of `Attention` too.
