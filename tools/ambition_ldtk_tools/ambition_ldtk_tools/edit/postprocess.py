"""Shared repair and validation for LDtk edit commands."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

from ambition_ldtk_tools.ldtk.issues import format_issue_lines, has_errors
from ambition_ldtk_tools.ldtk.transaction import EditConflict, LdtkTransaction


def finish_prepared_edit(transaction: LdtkTransaction, *, validate: bool, schema: Path | None) -> int:
    from ambition_ldtk_tools.edit.semantic_diff import format_text

    try:
        edit = transaction.prepare(validate=validate, schema=schema)
        if edit is None or not edit.changed:
            print("No changes to write.")
            return 0
        print(format_text(edit.difference).rstrip(), flush=True)
        if edit.issues:
            diagnostics = format_issue_lines(edit.issues, title="LDtk edit diagnostics", empty="")
            print(diagnostics.rstrip(), file=sys.stderr, flush=True)
        if edit.preexisting:
            errors = sum(issue.severity == "error" for issue in edit.preexisting)
            print(
                f"({len(edit.preexisting)} finding(s) the file already had are not repeated"
                + (f", {errors} of them errors" if errors else "")
                + "; `validate` lists them)"
            )
        if has_errors(edit.issues):
            print(f"not written: the edit introduces the error(s) above ({edit.target.path})", file=sys.stderr)
            return 1
        if transaction.dry_run:
            print(f"Would write {edit.target.path}")
        else:
            path = edit.commit()
            print(f"Wrote {path}")
        return 0
    except (EditConflict, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


def run_repair_and_validate(target: Path, schema: Path | None = None) -> int:
    """Run the standard LDtk repair pass followed by validation."""

    cmd = [
        sys.executable,
        "-m",
        "ambition_ldtk_tools.repair",
        str(target),
        "--in-place",
    ]
    print("$ " + " ".join(cmd))
    if subprocess.run(cmd).returncode != 0:
        return 1
    cmd = [sys.executable, "-m", "ambition_ldtk_tools.validate", str(target)]
    if schema and schema.exists():
        cmd.extend(["--schema", str(schema), "--require-schema"])
    print("$ " + " ".join(cmd))
    return subprocess.run(cmd).returncode
