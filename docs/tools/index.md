---
status: current
last_verified: 2026-08-13
---

# Author-time tools

Tools create, validate, inspect, or publish provider/engine inputs. They are not
runtime architecture and must not become an alternate source of live authority.

| Group | Guide | Main contract |
|---|---|---|
| LDtk/world | [`ldtk-tools.md`](ldtk-tools.md) | Typed, reviewable world edits; never hand-edit `.ldtk` JSON. |
| Generated audio | [`generated-audio-tools.md`](generated-audio-tools.md) | Source spec -> render/audit -> explicit publish/runtime artifact. |
| Generated visuals | [`generated-visual-tools.md`](generated-visual-tools.md) | Generator target -> review -> explicit install/publish. |
| Character parts viewer | [`generated-visual-tools.md`](generated-visual-tools.md#inspect-the-parts-of-a-character-exploded-view) | Exploded view of a published character: clothing layers, covered shapes, pivots, and clips. |
| ECS inventory | [`ecs-inventory-tool.md`](ecs-inventory-tool.md) | Commit-matched static Bevy localization evidence. |
| Asset Inspector | [`asset-inspector.md`](asset-inspector.md) | Browse current game content, review assets, compose scenery, and open specialist tools. |
| ECS architecture browser | [`../../tools/ecs_architecture_browser/README.md`](../../tools/ecs_architecture_browser/README.md) | Offline HTML view of indexed systems, components, spawn sites, crates, and source evidence. |
| Optimization/reporting | [`optimization-and-reporting.md`](optimization-and-reporting.md) | Reproducible diagnostic artifacts, not gameplay authority. |
| Packaged assets | [`packaged-asset-guard.md`](packaged-asset-guard.md) | One composed tree plus byte contract for Android and installed desktop builds. |
| Combat inspection | [`../../tools/ambition_moveset_inspector/docs/inspector.md`](../../tools/ambition_moveset_inspector/docs/inspector.md) — design and remaining work: [`../planning/moveset-inspector.md`](../planning/moveset-inspector.md) | Runtime-published combat geometry; the tool never resolves a volume itself. |
| Tool policy | [`tool-authoring-policy.md`](tool-authoring-policy.md) | Requirements for adding/promoting tools. |
| Goal guard | [`goal-guard.md`](goal-guard.md) | Stop-hook guard for long agent runs: an armed goal blocks Stop until a release condition. |
| Agent worktrees | [`agent-worktrees.md`](agent-worktrees.md) | Fixed worktree slots for coordinated agents. |

## First-class authoring submodules

These repositories are part of the supported project topology. They may be absent
from source exports or appear as empty directories in an uninitialized clone; in
that case follow the canonical link rather than concluding that the capability is
missing.

| Capability | Local checkout | Canonical repository |
|---|---|---|
| Sprite/portrait generation | `tools/ambition_sprite2d_renderer/` | [GitHub](https://github.com/Erotemic/ambition_sprite2d_renderer) |
| MusicIR rendering/auditing | `tools/ambition_music_renderer/` | [GitHub](https://github.com/Erotemic/ambition_music_renderer) |
| SFXIR rendering/auditing | `tools/ambition_sfx_renderer/` | [GitHub](https://github.com/Erotemic/ambition_sfx_renderer) |
| Development measurements | `dev/ambition_dev_measurements/` | [GitHub](https://github.com/Erotemic/ambition_dev_measurements) |
| LDtk world assets | `game/ambition_map_assets/` | [GitHub](https://github.com/Erotemic/ambition_map_assets) |

The semantic LDtk tool package is in-tree at `tools/ambition_ldtk_tools/`. See
[`../concepts/agent-native-authoring.md`](../concepts/agent-native-authoring.md)
for the cross-tool contract.

## Discovery

Prefer supported modal CLIs and root orchestration scripts:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools --help
(cd tools/ambition_sprite2d_renderer && uv run ambition-sprite2d-renderer --help)
uv run --project tools/ambition_music_renderer python -m ambition_music_renderer --help
(cd tools/ambition_sfx_renderer && uv run python -m ambition_sfx_renderer --help)
uv run --script scripts/ecs_inventory.py --help
```

CLI help and tool-local README files are command authority. Documentation should
explain purpose, mutation/publish policy, and validation—not duplicate every
flag.

## Tool contract

An agent-facing tool should have:

- one obvious launcher and `--help`;
- explicit input/output/mutation behavior;
- deterministic output where practical;
- dry-run/output/backup modes for destructive authoring;
- actionable diagnostics and nonzero failure exits;
- focused verification for nontrivial parsing, mutation, or publication behavior;
- an explicit publish/install step before generated output becomes runtime input;
- provider-qualified stable IDs rather than hard-coded engine content names.

`tools/experimental/` and nested tool checkouts are not automatically supported
runtime dependencies. Promote a workflow deliberately before documenting it as
the canonical front door.

## Command discovery

Use [command discovery](command-discovery.md) to find supported operations by intent.
