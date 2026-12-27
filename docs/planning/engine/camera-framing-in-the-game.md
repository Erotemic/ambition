# Frame the camera in the game

**Status:** open. Not started. (Jon, 2026-12-26: he cannot pan in the game, so it is hard to frame a room, and he
wants to edit how the camera zones work in a level.)

**Method:** read from the source on 2026-12-26. Nothing was built.

**Owners:** [camera zones](../../systems/camera-and-visual-profiles.md) for what a zone means,
[the room editor](in-game-room-editing.md) for the tool that this extends. Do not make a second tool.

## What works today

Press **Shift+F11** (the default desktop build has it). Right-drag pans, the wheel zooms out, Home goes back to the
player. The pan needs no editor server. F1 draws the box of each zone in blue. F5 zooms out round the player.

## Why it does not help to frame a room

| Gap | Where |
|---|---|
| The pan ignores each zone and each limit (`overview_camera`), so it does not show what a player sees | `resolve_follow_camera_snapshot`, `crates/ambition_sim_view/src/camera_snapshot.rs` |
| The editor lists cards, props, doors and placements. It does not list `camera_zones` | `survey`, `game/ambition_app/src/dev/room_editor.rs` |
| No save operation changes the size of an entity. The overrides of a generated room cannot hold a size | `_layout` in `dressing.py`; `room_overrides.py` (its capture says "resized" and leaves it) |
| Most maps do not define the newer zone fields. Only `mary_o.ldtk` defines `lock_x`, `target_x`, `tracking` and `fit`. A save of an undefined field is refused | the `CameraZone` definition of each `.ldtk` |
| Nothing draws the edge of the player's view | F1's `draw_authored_marks` draws the activation box only |

A `zoom` below 1 does nothing: `effective_zoom` has a floor of 1. Two zones in `sandbox.ldtk` say 0.84. The panel must
show the value that is used.

## The design

A **Camera** switch in the panel of Shift+F11. When it is on, the pointer finds only zones. (A zone usually covers the
room. If zones were ordinary objects, each click on empty ground would take one, and a drag would move it.)

It draws three things:

1. **Each zone's activation box,** with its name and priority. The selected one has handles on its corners and sides.
2. **The selected zone's view box** (`composition.bounds`), in a second colour, when it has one.
3. **The player's view:** the rectangle that a player at the *stand-in* would see. The stand-in is a cross with a box of
   30 x 48. It starts at the player. Drag it through the room and the rectangle moves as the camera would. This is the part that
   lets an author judge a zone without a walk.

The rectangle is `center_world` and `visible_view` of the same function that the game uses, in `Instant` mode. So it cannot
differ from the game's rule. It does not show easing. `capture_scene` already calls it this way for a fixed focus.

## Steps

Each step is one commit and is useful alone.

### 1. Draw the zones and the player's view

1. In `camera_snapshot.rs` add `still_view(room: &RoomSpec, zones: &[CameraZoneSpec], at: Vec2, base_view, viewport_px, video
   settings, ease_tuning) -> CameraSnapshot2d`. Move the call in `capture_scene.rs` (the branch for a fixed focus) into it and
   use it there. `reference_frame` is `spec.metadata.view_frame`, or `WorldFixed`. Set `grounded: true`.
2. In `RoomEditor` add `camera: Option<CameraEdit>` with `stand_in: Vec2`, `selected: Option<String>`,
   `draft: Vec<CameraZoneSpec>` and `through: bool`. Copy `draft` from `spec.camera_zones` when the switch goes on, on a room
   change and after a reload.
3. In `draw`, draw the three things from `draft`. The colours: blue, orange, white.
4. In `point`, when `camera` is on, take the smallest zone whose **edge** is within 6 screen pixels, else the stand-in. A click
   inside a zone selects nothing. The list in the panel selects by name.
5. A room with `metadata.camera_policy` runs a script. Show "This room's camera is `<policy>`; the rectangle is the default
   rule". Do not run the script here.

**Test:** `still_view` at the middle of a zone of zoom 2 gives twice the base view, or the largest view that the room holds.
**Test:** at a point against the room's edge, the rectangle stops at the edge.

### 2. Look through it

**V** puts the camera on the rectangle: `camera_look_at = center_world` and `camera_look_scale = zoom_multiplier`. Set both each
frame while `through` is on, so a drag of the stand-in is a ride through the room. V or Home stops it. No new camera code.

### 3. Change a zone in the draft

- Drag a handle, or the box by its edge. Snap to 16 px (Alt: 1 px).
- In the panel: zoom, priority, offset, clamp, selection and blend width, with the allowed words as a list. Take the words from
  the enums in `crates/ambition_platformer2d_world/src/rooms/camera.rs`.
- Buttons that make a zone from what is on the screen after a pan. This is the short way to do what Jon asked:

| Button | What it writes |
|---|---|
| **Use this zoom** | `zoom` = `camera_look_scale` |
| **Hold this view** | the zoom; `lock_x`, `lock_y` on; `target_x`, `target_y` = the pan's centre |
| **Follow, framed like this** | the zoom; `target_offset` = the pan's centre minus the `target_world` that `still_view` gives at the stand-in with this zone's offset at 0. Tell the author when the room's edge stops the view, because then the offset has no effect |
| **Keep the view inside this** | `view_bounds` and its four numbers = the rectangle on the screen; `clamp_mode: zone_bounds` |

- **New zone:** a box of half the view round the screen's centre, priority one above the highest zone at that point, id
  `<room>_camera_<n>`.

The rectangle uses the draft at once, so nothing must be saved to judge it.

### 4. Save

One request holds all changes of one press of Save, so one Undo takes them back.

1. `move_prop` takes an optional `"size": [w, h]`. `move_entity` already accepts `size`; pass it. In `room_overrides.py`: the
   `move` record gets an optional `size`; `note` keeps it when a later move has none; `apply_level` passes it in place of `None` and
   compares it before it says that nothing changed; the capture writes it and no longer leaves "resized".
2. Fields use `set_prop`. A new zone uses `add_prop` on the layer `AmbitionCameras`.
3. Use the `iid` from `/api/room-entity`. In the game a zone has only its `id` field, and in some maps that text is cut at 24
   characters, so two rooms can have the same one.
4. After the reply the editor reloads the map as it does now. The draft is then read again.

**Test** in `tests/test_dressing.py`: a zone moved and resized in a generated room keeps both after `level regenerate`, and one
undo puts back the old bytes.

### 5. Give each map the same zone fields

Copy the `CameraZone` field definitions of `mary_o.ldtk` to each other map. Add `zoom_hz`, which the game reads. Keep the
existing definitions and their uids: add only what is absent, each with a new uid from `nextUid`, and no default.
Do this in one commit of the map submodule. One agent at a time writes a map (see the [queue rules](../queues/README.md)), so say so
first. Until a map has a field, its button is off, with the reason.

## What not to do

- Do not make the camera follow a second set of rules in the editor. Use `still_view`.
- Do not write map files from Rust. The editor sends operations.
- Do not put a free camera in the player's controls. The held look (up or down for 0.8 s) is the player's.

## Done when

An author opens a room, pans to a view that looks right, presses one button and Save, closes the editor, walks there and sees
that view. Then update the [recipe](../../recipes/editing-a-room-in-the-game.md) and delete this page.
