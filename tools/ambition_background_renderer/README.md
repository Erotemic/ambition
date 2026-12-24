# ambition_background_renderer

Procedural placeholder renderer for Ambition parallax background layers.

The goal is not final art. It gives the game a simple layered background pipeline
now, with deterministic assets that can be replaced by hand-painted transparent
PNG layers later.

## Generate all shipped placeholder layers

From the repository root:

```bash
./scripts/regen/backgrounds.sh
```

The script also paints the parallax scenes and the room dressing. It needs the
tool environments of this renderer and of `ambition_sprite2d_renderer`, which
`./run_developer_setup.sh` prepares.

It publishes to `game/ambition_content_library/generated/art_publication/`,
which Git ignores. It changes no checked-in file. The game reads the published
files by logical path, for example `backgrounds/default/sky.png`. See
[sprite publication](../../docs/tools/sprite-publication.md).

## Direct CLI

Use this to look at one profile. It writes loose files, and the game does not
read them. Run it with this tool's interpreter:

```bash
PYTHONPATH=tools/ambition_background_renderer \
~/.cache/ambition-tool-venvs/ambition_background_renderer/bin/python \
  -m ambition_background_renderer --out /tmp/backgrounds --profile default
```

Later LDtk room metadata can select a profile per area/room.
