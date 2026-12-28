# Pictures and sounds from plain files

Put the files in the folder that `GameDescription::assets(..)` names. No tool of
the engine is needed.

## A character from a picture

The picture has cells of one size, and one animation on each line.

```ron
// content/sheets.ron (schema `sprite_grids`)
{
    "sprites/hero.png": (
        cell: (32, 32),
        rows: {
            "idle":  (line: 0, frames: 4),             // 8 frames a second
            "run":   (line: 1, frames: 6, fps: 12.0),
            "jump":  (line: 2, frames: 1),
            "slash": (line: 3, frames: 5, fps: 18.0, loops: false),
        },
    ),
}
```

The character's row in the catalog names the same picture:
`manifest: "sprites/hero.png"`. In Rust, `module.sheet("sprites/hero.png",
GridSheet::new((32, 32)).row("idle", 0, 4, 8.0))` states it.

- The feet stand on the bottom edge of the cell.
- The figure looks to the right. `faces_left: true` says that it looks to the left.
- The pixels stay sharp when the picture is drawn larger. `smooth: true` blends them.
- An animation that the sheet does not have takes the nearest one it has; `idle` is
  the last. So start with `idle`, `run` and `jump`.
- An edit of the file is shown at the next start.

A character that takes hits by its drawn shape, or that is made of parts, needs a
sheet from the [sprite renderer](../../tools/ambition_sprite2d_renderer/README.md).

## A sound from a file

```ron
// content/sounds.ron (schema `sfx_registry`)
(
    sample_rate: 44100,
    sfx: [
        (cue: Some(Jump), sample: "sfx/jump.wav"),
        (id: Some("coin.take"), sample: "sfx/coin.ogg", volume: 0.8),
        // A sound that the engine makes from a wave:
        (cue: Some(Land), waveform: Sine, frequency: 220.0, frequency_end: 90.0, duration: 0.08, volume: 0.2),
    ],
)
```

WAV and OGG files work. The files load when the game starts, so the first jump is
heard. A path with its source, `content://library/sfx/hit.ogg`, reads another
folder. In Rust, `SfxSpec::file(SoundCueKey::Jump, "sfx/jump.wav")` is a row.

Music can be a file too, or [a text file of notes](../systems/audio-and-vfx.md#the-sound-of-a-new-game).
