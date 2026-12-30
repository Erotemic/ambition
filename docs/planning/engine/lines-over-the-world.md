# How an overheard line and a bark look

A conversation takes input. Its panel stays at the top of the view.
An overheard line used the same panel. A bark used world text that went
soft when the camera scaled it.

- `ab321d14a0` gives an overheard line a separate caption. It can show
  who speaks and how to join. It takes no input. A conversation hides
  the caption. See `a_caption_has_no_dialogue_panel_and_yields_to_a_conversation`.
- `1fd92f3bdc` draws each bark at the resolution of each local HUD.
  A room owns the line. Each view places up to four bubbles inside its
  safe area. The speaker and the catalog supply the mood. The number of
  letters sets the time to read it. See `the_reading_time_depends_on_the_line`
  and `the_same_call_fits_both_halves_of_a_small_display`.

The Medium check used the 2.5D perspective view at 1920 × 1080 and
3840 × 2160. Keep the text on the HUD when the camera moves.
