# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

S1 to S71 are settled, and so are their leads. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. Agent 3 has it in hand.

## Findings

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S72 | low | 90% | traced | The count and the sounds of 52 Pickup come from every live room |

**S72 was read against** `f25f034085`: the code that changed after `962bc6e357`, about 2,440
added lines in 92 files, with one reader. Most of it is 52 Pickup, the card tables, Mara Town,
the sleep of far wanderers, and the fixes for S42 to S69. No fault was found in those fixes.
Data tables, generated art and the submodules were not read. The fix for S71 (`98f5e933d2`) was read
too, with no fault.

### S72. The count and the sounds of 52 Pickup come from every live room

Static only. Confidence 90%. Traced. Severity: low.

`game/ambition_cards/src/floor_cards.rs` (`count_the_floor_cards`, `draw_the_floor_cards`)

**Scenario:** two rooms are live on a host, and a guest throws a deck in the room that the host is
not in. The line "52 Pickup: N to go" is on the host's screen, because the count is that of the first
live room with a deck. With a deck in each room, one of the two players reads the wrong count. The
sounds of the shuffle, of each card and of the win use `SfxEmitter::Global`, so the host hears them
too. The win and the shuffle are decided from the cards of all rooms together: when the last card
of one room is picked up while another room has cards, no win sound plays.

**Direction:** count the deck of the room that the local view frames. Decide the sounds for each
room, and give each one the room it is from, as was done for S53 and S54.

**Confirm:** a headless app with two live rooms and a `ScatteredDeck` in the second one. The view is in the
first. No `CardsLeft` line must exist.

## Leads

Not followed to the end. Confirm one before you fix it.

- 40%, low: a card of 52 Pickup that has come to rest is not looked at again
  (`game/ambition_tables/src/fifty_two.rs`). One that lies on a moving platform or on a breakable stays in the
  air when that goes, and one on a ledge or in a pit that no body can reach keeps the game open.
