# Frame the camera in the game

**Status:** built (the **Camera** switch of Shift+F11: [recipe](../../recipes/editing-a-room-in-the-game.md#frame-the-camera)). One step is left, and a person
must use it once.

**Owners:** [camera zones](../../systems/camera-and-visual-profiles.md) for what a zone means, [the room editor](in-game-room-editing.md) for the tool.

## Left: give each map the same zone fields

Only `mary_o.ldtk` defines `lock_x`, `lock_y`, `target_x`, `target_y` and `tracking`. A save of an undefined field is refused, so in the other maps
**Hold this view** is off, with the reason. In most of them **Keep the view inside this** is off too.

Copy the `CameraZone` field definitions of `mary_o.ldtk` to each other map, and add `zoom_hz`, which the game reads. Keep the existing definitions and
their uids: add only what is absent, with `def update-entity CameraZone <map> --add-field <name>:<type>: --in-place`, and no default. Do it in one commit of the map
submodule, when no other agent writes a map (see the [queue rules](../queues/README.md)).

## Done when

An author opens a room, pans to a view that looks right, presses one button and Save, closes the editor, walks there and sees that view.
