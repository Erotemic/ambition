# How an overheard line and a bark look

**Status:** Plan. Read from the source on 2026-12-29. Nothing was built or run. The numbers are first guesses ("tune").
**Queue:** [tables and bands](../queues/tables-and-bands.md), item 14.

Jon, 2026-12-29:

> Highlighted non-blocking dialog (the non-bark non-blocking dialog) needs to have a distinct border / presentation. The bark non-blocking dialog also needs to be polished as it feels kinda low res.

There are three kinds of speech. Each must be known at a glance:

| Kind | Who is it for? | Now | Goal |
|---|---|---|---|
| **Conversation** | you; it holds you | the panel at the top | no change |
| **Overheard line** | others talk; you can go on | **the same panel**, with no choices (`BoxRole::Overheard`) | a caption of its own |
| **Bark** | one person calls out | white letters with a thin outline, in the world (`spawn_speech_bubble`, `fx.rs`) | a real, sharp bubble |

## The overheard line

It uses `spawn_ambition_box` with the look of the conversation: the same dark panel, the same 4 px edge, the same portrait frame (97%). Only the hint is gone. So the player stops and waits for a press that is not needed.

- **Shape:** a low strip and not a box. Width 62% of the view, at most 760 px. Height by its text, at most two lines. It sits at the **bottom**, over the safe area, because a conversation is at the top. When the touch controls are up, it goes under the HUD at the top.
- **Edge:** no closed frame. Two short brackets, 3 px, left and right, in the accent colour of the speaker, and a fill of 72%. It says "you can hear this". A conversation keeps its closed frame.
- **Portrait:** a small round one, 56 px, in place of the square one. The name is on the same line as the words, in the accent colour.
- **The words** are in the regular face at 90% of the size of the conversation.
- **Two people:** the bracket on the side where the speaker stands is bright and the other is dim, so the eye goes to the right person. Over that body goes a small mark of the same colour for the first 0.6 s of each line.
- **Join:** when `can_join` is true, the strip shows the control's picture and "Join in", at the right end.
- **In and out:** it slides 12 px and fades, 0.15 s. Between two lines only the words change. Reduced motion: only the fade.
- **It never takes a press** and never covers a conversation, a shop or a card table.

Code: give it a function of its own, `spawn_overheard_strip`, and leave `spawn_ambition_box` to conversations. The colours go in the look data beside `dialog_look`, as `overheard_look`, so that a game can replace them.

## The bark

Why it looks cheap:

1. **It is probably drawn at 18 px and then made larger (80%).** `Text2d` makes its letters for the window's scale, and the world's camera then magnifies them. **Check first:** photograph one bark at 1080p and at 4K and compare its edges with the HUD's.
2. **The outline is copies of the text,** moved by 1.25 px, so the corners are open.
3. **Nothing is behind it.** On grass or a bright sky the letters are lost.
4. **It is narrow and short.** The width is 120 px, so a sentence becomes a column of four lines. Each line stays 2.2 s, however long it is, and fades from 1.65 s.

What to draw:

- **In the screen, not in the world.** Keep the placement pass (`WorldLabel`): it gives the point over the head and keeps two lines apart. Draw the bubble as a node on that view's HUD layer, at that point. The letters are then made at their true size on each display.
  This also needs the point for each view in a split screen, and nothing in a portal's window, as now.
- **A bubble:** the light fill of a page (`#fbf6ea`), dark letters (`#241f2b`), an edge of 2 px, corners of 10 px, and a small tail to the mouth. It is a comic bubble; the conversation is a dark panel. So the two are never mixed up.
- **Size:** 17 px letters, width 90 to 260 px, at most three lines. The quotation marks go: the bubble says it already.
- **Time:** 1.2 s and 0.055 s for each letter, from 1.8 to 5 s. It fades in the last 0.25 s only.
- **In:** it grows from the tail, 0.85 to 1, in 0.12 s. Reduced motion: only a fade. It no longer drifts up.
- **Moods, by data:** `shout` (a jagged edge, 20 px, bold), `whisper` (a dashed edge, 85%), `machine` (square corners), `thought` (dots for the tail). The bark's catalog row can name one. Default: plain; a text that ends in "!" and is from a hostile body is a shout.
- **Off the screen:** it stays inside the view's safe edge, with the tail to the speaker's side. More than 1.2 views away it is not drawn.
- **Many at once:** at most four in one view. The nearest to the player win.

Code: a new `rendering/speech_bubbles.rs` takes the part of `fx.rs`. `VfxMessage::SpeechBubble` does not change but for `mood`. `TalkingBodies` reads the same message, so the mouth keeps in time. The look goes in the look data as `bark_look`, with these values as its default.

## Order

1. The overheard strip. It is the clearest gain.
2. The check of the bark's sharpness, then the bubble with its time and width.
3. Moods.

**Tests:** a conversation and an overheard line do not share a root or a look. An overheard strip takes no input. A bark of 60 letters is up for 4.5 s. In a split screen each view has its own bubble. No bubble is outside the safe area at 640x360.

**Done when** a still picture of each kind, with the text blurred, shows which kind it is, and a bark's letters are as sharp as the HUD's at 4K.
