# The flat menus hold still

**Status:** built, 2026-12-26. Not playtested yet. The numbers under "Rows" are first guesses:
change them by feel.

**Scope:** each menu that `crates/ambition_menu/src/render/bevy_ui/` draws: the grid
(`grid_backend.rs`), the shell pause menu (`pause_menu.rs`), the launcher
(`basic_presentation.rs`) and Sanic's runner select (`select.rs`). The cube has its own renderer
and shares only the page models and `MenuFocusKey::of`.

## What was wrong

- Each cursor move and each value step made the whole tree again, and a new text drew its first
  frame at a wrong size. A pause title went from 5 px to 24 px on each move.
- Row heights followed the row count of each page, and each label and value had half of its row.
- The pause cursor had the colour of a chosen value, and a long pause page scrolled only down.

## The rules now

- **A host changes its live tree.** It calls `BevyUiMenuPageBodies::update` first, and spawns a
  tree only when that returns `false` (no tree, another font, other tab labels).
- **A text starts at the size that the fit settles at.** `fit_menu_text` runs after Bevy's text
  system, so a size that it sets draws one frame later. `BevyUiMenuView::surface` gives the first
  size. Only a text that is too wide changes after its first frame.
- **`focused` is the cursor and `selected` is a chosen value.** Do not pass a cursor as `selected`.
- **Rows have one height on each page.** A longer list scrolls. Do not size a row from the row
  count, and do not size a list from its longest text: the size then changes as a row scrolls in.
- **A list scrolls with `scroll_into_view`,** by one row and only at its edge. The wheel and the
  scroll bar move the rows and not the cursor.

## Rows

| Value | Now | Where |
|---|---|---|
| Pause row, gap (percent of the page) | 6.0, 1.4; nine slots | `PauseSlots` |
| The same on a window lower than 480 px | 11.0, 1.4; five slots | `PauseSlots` |
| The most of a row that its value takes | 65% | `VALUE_WIDTH` |
| The least size of a row's text | 75%, then cut | `LEAST_ROW_TEXT` |
| Item description | 2.0% of the page, 18 columns | `add_detail_panel` |

The item description keeps 18 columns: at 14, 28 of the 51 descriptions lose their last lines,
not 13.

## Guards

- `a_new_menu_opens_at_the_size_it_keeps`, `a_cursor_move_changes_no_text_size` and
  `a_list_that_scrolls_keeps_its_rows_and_their_sizes` run Bevy's real text layout with no GPU.
- `a_long_page_scrolls_by_one_row_and_only_at_its_edge` holds Down and then Up through a page.
