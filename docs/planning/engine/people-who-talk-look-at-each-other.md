# People who talk look at each other

**Status:** partly done (2026-12-27). The overheard scenes, the tables and a resident's `say` use the shared rule. The conversation with a player and the
cutscene do not. The parts that are done are in [conversations](../../systems/conversations.md#who-looks-at-whom).
**Queue:** [story spine](../queues/story-spine.md).

Jon (2026-12-27): "We should really have characters that are interacting with each other look like they are interacting with each other", and
"correctness by default is what we really want", with a warning when the animation is missing, and an override.

## Rules

- **Attention is a fact about a body, with one owner.** Each kind of talk says who attends to whom. One system turns bodies.
- **Correct by default.** An author names who talks and writes the lines. The engine finds each body's posture and picks how it turns and how it talks.
- **Posture decides how a body turns, not whether it takes part.** A seated person turns to the partner too.
- **Being named in a scene is the opt-in** to turn. Jon ruled (2026-11-24) that a standing body turns only when it opts in. That stays for a body that no talk names.
- **Nothing is silently wrong.** The body does the best that it can and the author gets a warning. It is never an error, and it never stops a scene.

## 1. The conversation with a player

Jon sees this change everywhere. **Show him stills of ten characters first,** of which three sit and one lies.

- Claim in `AttentionSource::Conversation`: the initiator and the talker attend to each other, and each joined body to the one who speaks.
- Remove the four `facing =` lines of `talk_spacing.rs` and `turns_to_talk`: the posture answers it. A seated person then turns on the stool to you.
- A standing body with no `turnaround` row turns too; it flips at once.

## 2. The cutscene

- While a line of `Say` shows, the other roles of the scene that stand within 300 px (tune) attend to the speaker (`AttentionSource::Scene`).
- An `actor.face` in the script must win until the script lets go. It writes `facing` and leaves no record now, so it needs one: a component that the
  scene's end removes, and that `turn_to_attention` obeys. `actor.pose` wins already.
- Compare the scenes of Act Zero before and after: their authors worked with bodies that do not turn by themselves.

## 3. Rows that make it better

The art is optional, and the code uses each row as soon as a sheet has it (`chargen/motion.py` in the sprite renderer; each is one `_seq` from poses that exist).

| Row | Pose |
|---|---|
| `chair_talk` | `k.sitting` with the hand and mouth keys of `talk_keys` |
| `chair_look_back` | `k.sitting`, the shoulders turned 35 degrees and the head 70 to the back (tune) |
| `lie_awake`, `lie_talk` | `k.lying(face_up=True, blink=0.0)`, the head turned to the viewer's side; the second with the mouth keys |

- Give them first to the people who have the chair rows.
- Nobody lies in bed awake now: a bed shows only `sleep`. When a resident can lie awake, its seat states the posture `Lying`.
- A walker's head is drawn from another side than the `talk` row's, so a body that walks and speaks keeps its mouth shut.

## 4. An opt-out for one body

`attends: false` on an `NpcSpawn`: no talk turns this body, ever. Add it when the first placement needs it. For one scene there is `stage` with `look`.

## Do not

- Do not give the residents `turn_to_visitors` to solve this. It turns them to the **player**, away from each other.
- Do not write a fixed `Left` or `Right` where the default is right. It is wrong as soon as a body moves.
- Do not test for a posture by a character's name or a room's name.
- Do not add a check script, and do not turn a warning into an error.

## Done when

In Mara Town, the tavern, a coach of the railway, Hobford's inn (at the tables too) and Garrett's workshop, a film with the text hidden shows who talks to whom and who speaks.
Film each with the player who walks in, stands, and leaves in the middle of a line. In a hosted game with two players in the tavern, both see the same.
No film was made yet with the code of 2026-12-27; only stills of the placements.

The pet, the card tables, the hand-over of an office (`office.rs`) and the bands place two bodies by their own rules. When one of them needs a change, make it a source of `Attention` too.
