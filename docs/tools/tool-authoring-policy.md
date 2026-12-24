
# Tool authoring policy

A tool should have a clear status before agents rely on it.

## Status labels

- **active**: safe to use for current workflows.
- **experimental**: useful reference, not a runtime asset source.
- **archived**: kept for history only.
- **unknown**: inspect before use.

## New or promoted tools must document

- purpose,
- primary command,
- inputs,
- outputs,
- whether outputs may become runtime assets,
- validation command,
- generated-file policy.

## Generated outputs

Generated outputs are local by default. A tool must provide an explicit install/publish step before outputs should enter `game/ambition_content_library/generated/runtime/` or another runtime path.

## Where a tool lives

- `tools/`: a program with its own tests, dependencies and domain model. Keep each
  Git submodule in `tools/` at its present path.
- `scripts/<category>/`: a small repository operation. The
  [script guide](../../scripts/README.md) lists the categories. Usage frequency
  does not decide the directory.
- `game/ambition_app_tools`: Cargo binaries. A move for symmetry can undo the
  isolation of the development build.
- When you move a command, change its callers in the same commit. Do not leave a
  forwarding script.

The Ambition Editor (`tools/ambition_editor`) is the one primary editor. It calls
the owners of the LDtk, moveset, renderer and capture operations. It does not
copy their formats or rules. Each workflow also has a command line. Ordinary
inspection must not need a full regeneration, a release build or a check of the
whole library; report stale products and keep them usable.

## Agent rule

If a tool workflow becomes relevant to future agents, update both the tool README and `docs/tools/index.md` or the appropriate focused tool doc.
