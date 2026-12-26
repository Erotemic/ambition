# Make the flat menus hold still

**Status:** open, not started. **Method: static only.** Nothing here was built or run. Each
fault has a confidence, and step 0 shows the main one without a window or a GPU.

**What Jon sees (2026-12-26):** the grid menu (the alternative to the cube) and the menus of
Mary-O, Sanic and other games "change their size as you scroll through them", and are not
polished.

**The menus.** All draw a `MenuPageModel` with `crates/ambition_menu/src/render/bevy_ui/`:

| Menu | Code | On a cursor move |
|---|---|---|
| Grid | `game/ambition_app/src/menu/grid_backend.rs`, `grid_menu_republish_view` | new tree (the map page keeps its own) |
| Pause menu of Mary-O, Sanic, Smash, the pocket games | `crates/ambition_game_shell/src/pause_menu.rs`, `render_shell_pause_menu` | new tree |
| Sanic's runner select | `game/ambition_demo_sanic/src/select.rs`, `draw` | new tree |
| Launcher | `crates/ambition_game_shell/src/basic_presentation.rs` | **keeps its tree**, and is the example to copy |

## Why the size changes

Three faults add up.

**A. Text starts at a wrong size and is put right one frame later (97%).** `fit_menu_text`
(`text.rs`) runs after Bevy's `text_system`, so the size that it sets is drawn in the *next*
frame. The first frame shows the size from the spawn:

- **Titles, footers and detail lines start as a dot.** `spawn_text_line` (`spawn.rs`) writes
  `FontSize::Px(size)`, but `size` is a percent of the page height.
- **Row text starts too large.** `spawn_caption` starts at `CONTROL_TEXT_VH`, and the fit then
  shrinks what does not go in its box.

| Text, on a 1280x720 window | First frame | Then |
|---|---:|---:|
| "Paused" (5.0) | 5 px | 24 px |
| Pause footer (2.6) | 2.6 px | 12.7 px |
| Grid page title (5.2) | 5.2 px | 25 px |
| The word under an item's icon | 20 px | about 10 px |

**B. Each cursor move makes the whole tree again (97%).** The cursor is in `ViewKey::focus`
(grid) and `PausePresentation::focused` (pause), and `BevyUiMenuPageBodies::update` returns
`false` when the focus differs. So fault A shows on **every** move, not only when the menu opens.
A volume step does the same, also in the launcher.

**C. Sizes differ by design (95%).** These differences stay after the first frame:

- Each text shrinks alone, so two rows of one list have two sizes.
- A row's label and value each get half of the row (`flex_basis: 0`, `flex_grow: 1`), however
  short the label is. "Return to the title screen." shrinks while its label has room to spare.
- The row height follows the row count. In Mary-O the root has 9 rows of 23 px, Video has 4 rows
  of 49 px, and Rebind has 7 rows of 26 px. The grid's System page does the same
  (`step = SYSTEM_LIST_RECT.h / count`), and spreads two rows over the whole list.

The map page of the grid keeps its tree, but a label that enters while the map moves is a new
text, so fault A applies. That can be the map flicker of T429 and T431 (60%).

## Other faults

| ID | Fault | Confidence |
|---|---|---:|
| P1 | The pause menu's and Sanic's cursor is the dull teal of "selected", not the gold of the cursor: both pass the cursor as `selected` and `focused: None`. The grid and the launcher use gold. | 97% |
| P2 | On a long pause page (Rebind), the cursor sticks to the last visible row in both directions, because `start = cursor - 6`. Going up scrolls the list at once. | 95% |
| P3 | The first tap on "More options" goes from row 0 to row 6, which was already visible, so the list does not move. | 93% |
| P4 | A pause page has no scroll bar and no mouse wheel. The grid has both. | 95% |
| P5 | In the grid's System page the ◀ zone has the same `MenuFocusKey` as its row (same x and y), so ◀ turns gold with the row and ▶ stays blue. Two entities get `BevyUiMenuFocused`. | 92% |
| P6 | Those rows also print `< >` in the label, next to the ◀ and ▶ zones. | 95% |
| P7 | Sanic's runner rows show a picture and no name: `spawn_control` draws the label only when there is no icon. | 90% |
| P8 | That picture is the whole portrait sheet, not one portrait. Smash's select takes a rectangle (`portrait_art`). It is wrong only for a sheet with more than one frame. | 70% |
| P9 | The pause menu's one tab always says "Paused", also on the title screen, where the heading says "Settings". | 97% |
| P10 | The pause menu and Sanic's select do not redraw when `MenuFont` arrives, so a menu that opens first keeps the default font until something changes. The grid has `rendered_font` for this. | 70% |
| P11 | The grid's item description is 1.55% of the page: under 8 px on a 720p window. | 95% that it is this size |
| P12 | The ring of a focused tab adds a 3 px border, so the tab's text box shrinks when the cursor arrives. | 88% |
| P13 | With 9 rows on a 360 px high phone, a pause row is 10 px high. That is too small to read or to touch. | 90% |
| P14 | Back always puts the cursor on the first row, not on the row that opened the page. The grid does it right for a page inside a page (`close_system_entry`), but not for the top list, and `ShellPauseMenu::open_page` always writes 0. | 95% |

## The steps

Each step is one commit. Steps 1 and 2 stop the jumping. Do them first, in this order.

### 0. Show the fault

In `render/bevy_ui/text.rs`, the test
`text_fits_its_menu_region_and_recovers_without_changing_another_menu` already runs Bevy's real
text pipeline with no GPU. Move its app setup to a function and add one test:

1. Spawn a page with a title, a row with a label and a long value, and an `Item` cell with a
   detail. Update until it is still.
2. Move the cursor the way a host does, and call `app.update()` **one** time.
3. Each text has the same `TextLayoutInfo::size` as before the move.

It must fail now, with the title about five times too small. For a picture,
`capture_scene` has `--open-menu system@60 --flat-menu --press down --frames N` (needs a GPU).

### 1. Start at the right size

- Give `BevyUiMenuView` a field `surface: Vec2`, the size of the menu's area in logical pixels.
  The grid has it in `MenuRegion` (in split screen it is the player's part of the window, so the
  window's own size is wrong there). The shell pause menu, the launcher and Sanic's select use the
  window. `menu_page_size(surface)` then gives the page, with the 44 px tab bar taken off.
- `spawn_text_line`: start at `FontSize::Px(page.y * size / 100)`. That is the exact size that the
  fit asks for, so nothing changes in the next frame. Do the same in `patch_node` when `size`
  changes.
- `spawn_caption`: start at the smaller of `CONTROL_TEXT_VH` and what the box height allows,
  `page.y * rect.h / 100 * share / 1.2` px. `share` is the caption's part of the control's height:
  1 in a row, 2/3 and 1/3 for the label and detail of a stacked cell, 0.22 under an icon.
- `place_menu_nodes` already gives a new grid tree its area in the same frame. Leave it.
- Only text that is too **wide** can still change after its first frame.

### 2. Keep the tree when the cursor moves

Let `BevyUiMenuPageBodies::update` do what `follow_the_launcher_cursor` does.

1. Remove the early `return false` for a changed focus. Instead, for each kept `Control`, set
   `MenuVisualState::focused` if it differs, and add or remove `BevyUiMenuFocused`.
   `restyle_bevy_ui_menu_controls` then does the colours.
2. The restyle does not do the **icon tint**, which `spawn_control` picks from the focus. Move
   that choice to a function next to `control_text_color` and call it from both.
3. `patch_node`: add a `Control` arm for two controls with the same kind, the same icon and the
   same `is_some()` for detail and action. Update the node, the texts, the action and focus key,
   the visual state, and the scroll bar's thumb. Anything else returns `false` and spawns again.
   Add a `DynamicText` arm for position, size and colour, so the host's text stays.
4. Tabs: change `BevyUiMenuTab` in place too. Give each tab the 3 px border always, with
   `Color::NONE` when it has no focus (P12).
5. `update` returns `false` only when there is no tree, the font changed, or the tabs differ.
6. Callers: the grid calls `update` for every page, not only the map (drop `retain_map_body`).
   `render_shell_pause_menu` and Sanic's `draw` call `update` first and spawn only on `false`.
   Give `update` the job of comparing the font, which settles P10.

**Take care:**

- A press is matched by focus key **and** action (`same_target`), and a row can change its action
  under a finger. The test `changing_a_controls_action_cancels_its_old_press` must still pass.
- `MenuVisualState` is change detected. Write it only when a value differs.
- `match_page_nodes` pairs controls by index. When a list scrolls by one row, each row keeps its
  entity and changes its text. That is the wanted result.
- The cube has its own renderer (`game/ambition_menu_kaleidoscope`) and does not use this code.

### 3. One cursor for all menus

`BevyUiMenuView::focused` is the cursor and `selected` is a chosen value. Make `focus_key_for`
public and delete the copy in `grid_backend.rs`. The pause menu and Sanic's select pass the key of
the row under the cursor and `selected: false` (P1). Give `MenuFocusKey::order` a part for the
control kind, or skip `OptionChoice` in `spawn_control`, so ◀ does not share the key of its row (P5).

### 4. Rows of one size

- **Pause menu:** a fixed row of 6.0 and a gap of 1.4 (percent of the page), from y 22. Nine rows
  end at 87, above the footer at 90. More rows scroll (step 5). Delete `row_height_that_fits`
  when the launcher uses the same rule, or keep it there only.
- **Phone:** on a window lower than 480 px, a row of 11 and 5 visible rows (P13). The grid has the
  same rule in `InventoryLayout::for_region` (`SHORT_MENU_HEIGHT`).
- **System page:** `step = SYSTEM_LIST_RECT.h / visible`, not `/ count`. A short list then sits at
  the top. This page model is shared, so the cube changes in the same way.
- **Label and value:** the row is 12 to 88 wide, not 28 to 72. The label sits left and the value
  right. The value takes the width that it needs and the label gets the rest. In `spawn_caption`,
  a row's detail gets `flex_grow: 0`, `flex_basis: Auto`, `flex_shrink: 1` and `max_width: 65%`.
- **A text that still does not fit** shrinks to 75% at the least, and is then cut at the box edge
  (`Overflow::clip`). Do not give a list the size of its longest text: the size would then change
  when a long row scrolls in, which is the fault that this page is about.
- **Item description:** 2.0, with `DETAIL_WRAP_COLS` at 14 (P11). Tune.

### 5. One way to scroll

- `PauseLocation` gets `start: usize`. After each cursor move, set it with
  `ambition_ui_nav::scroll_into_view(start, cursor, rows, visible)`. The Back row stays on top and
  is not counted (P2).
- "Previous options" and "More options" move `start` by a page, and the cursor to the first
  visible row (P3).
- Draw `page.scrollbar(..)`, and read `MenuScrollDragged` and the mouse wheel as the grid does.
  With a scroll bar, keep the two buttons for touch only (P4).

### 6. The small things

- P6: leave `< >` out of the label when the row has step zones.
- P7: an `Action` row with an icon draws the icon at the left and the label beside it. An `Item`
  cell stays as it is.
- P8: add `image_rect: Option<(..)>` to the control's icon, and use Smash's `portrait_art`.
- P9: the tab says what the heading says.
- P14: `close_system_entry` finds the closed entry's row for the top list too (drop the
  `.filter(..)`), and `open_page(None)` puts the cursor on the row of the page that it leaves. The
  cube shares `close_system_entry` and gets this too.

## Done when

- The test of step 0 passes for the grid, the pause menu and Sanic's select.
- Hold Down through Rebind in Mary-O and through System in the grid: no text changes its size,
  and no row moves but by one row at a time.
- Each menu's cursor is gold.
- Jon has looked at it. The numbers in step 4 are first guesses.
