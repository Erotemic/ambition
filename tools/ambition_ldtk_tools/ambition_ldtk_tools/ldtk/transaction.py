"""Shared transaction/writeback helper for LDtk mutating commands."""

from __future__ import annotations

import copy
import hashlib
import json
import os
import shutil
import stat
import tempfile
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING, Any

from ambition_ldtk_tools.ldtk.io import warn_if_uid_leaked, write_project
from ambition_ldtk_tools.ldtk.issues import Issue, has_errors
from ambition_ldtk_tools.ldtk.patch import PatchOp, PatchResult

if TYPE_CHECKING:
    from ambition_ldtk_tools.edit.semantic_diff import Report


@dataclass(frozen=True)
class _FileVersion:
    path: Path
    resolved: Path
    contents: bytes | None

    @classmethod
    def capture(cls, path: Path) -> _FileVersion:
        path = path.absolute()
        resolved = path.resolve(strict=path.is_symlink())
        try:
            contents = resolved.read_bytes()
        except FileNotFoundError:
            contents = None
        return cls(path, resolved, contents)

    def check(self) -> None:
        message = f"{self.path} changed during edit preparation"
        try:
            current = self.capture(self.path)
        except OSError as error:
            raise EditConflict(message) from error
        if self != current:
            raise EditConflict(message)


class EditConflict(RuntimeError):
    """The prepared edit no longer matches its inputs or destination."""


@contextmanager
def edit_lock(path: Path):
    # The resolved path makes mounted and direct edits share a lock.
    name = hashlib.sha256(os.fsencode(path)).hexdigest()
    lock = Path(tempfile.gettempdir()) / f"ambition-ldtk-edit-{name}.lock"
    with lock.open("a+b") as handle:
        if os.name == "nt":
            import msvcrt

            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl

            fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
        yield


class Observed:
    """Files a slow pass read and will write whole. Capture them before the
    pass reads them; write inside `writing`, which refuses when one of them has
    changed since (an LDtk save, another agent's edit)."""

    def __init__(self, paths) -> None:
        self._versions = {Path(path): _FileVersion.capture(Path(path)) for path in paths}

    @contextmanager
    def writing(self):
        versions = list(self._versions.values())
        with ExitStack() as locks:
            for path in sorted({version.resolved for version in versions if version.path.suffix == ".ldtk"}):
                locks.enter_context(edit_lock(path))
            for version in versions:
                version.check()
            yield


@dataclass(frozen=True)
class PreparedLdtkEdit:
    source: _FileVersion
    target: _FileVersion
    data: bytes
    difference: Report
    #: What the candidate's validation found that the source did not: the edit's own findings.
    issues: tuple[Issue, ...]
    backup: bool
    validation_schema: Path | None
    dependencies: tuple[_FileVersion, ...]
    #: Findings the source already had, which the edit neither made nor fixed.
    preexisting: tuple[Issue, ...] = ()

    @property
    def changed(self) -> bool:
        return self.data != self.target.contents

    def commit(self) -> Path | None:
        """Install the prepared bytes if the source and target still match."""
        if has_errors(self.issues):
            raise EditConflict("validation refused the prepared edit")
        if not self.changed:
            return None
        worlds = {self.source.resolved, self.target.resolved}
        worlds.update(version.resolved for version in self.dependencies if version.path.suffix == ".ldtk")
        with ExitStack() as locks:
            for path in sorted(worlds):
                locks.enter_context(edit_lock(path))
            self.source.check()
            if self.target is not self.source:
                self.target.check()
            if self.dependencies:
                paths = _validation_paths(self.source.path, self.validation_schema)
                if paths != tuple(version.path for version in self.dependencies):
                    raise EditConflict(f"validation inputs for {self.source.path} changed during edit preparation")
                for version in self.dependencies:
                    version.check()
            target = self.target.resolved
            target.parent.mkdir(parents=True, exist_ok=True)
            staged = None
            try:
                with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as stage:
                    staged = Path(stage.name)
                    stage.write(self.data)
                    stage.flush()
                    os.fsync(stage.fileno())
                if self.target.contents is not None:
                    staged.chmod(stat.S_IMODE(target.stat().st_mode))
                if self.backup:
                    backup = target.with_suffix(target.suffix + ".bak")
                    shutil.copy2(target, backup)
                    print(f"backup written: {backup}")
                staged.replace(target)
            finally:
                if staged is not None:
                    staged.unlink(missing_ok=True)
        return self.target.path


def _validation_paths(source: Path, schema: Path | None) -> tuple[Path, ...]:
    from ambition_ldtk_tools.validate import game_entity_manifest_candidates, gate_network_catalogs, sibling_worlds
    from ambition_ldtk_tools.validate_rules.official_schema import DEFAULT_SCHEMA_PATH

    paths = [*sibling_worlds(source), *game_entity_manifest_candidates(source), *gate_network_catalogs(source)]
    paths.append(schema if schema is not None and schema.exists() else DEFAULT_SCHEMA_PATH)
    return tuple(sorted({path.absolute() for path in paths}))


def changed_levels(before: dict, after: dict) -> set[str]:
    """Identifiers of the levels added, removed or changed between two projects."""
    old = {level.get("identifier"): level for level in before.get("levels") or []}
    new = {level.get("identifier"): level for level in after.get("levels") or []}
    return {level_id for level_id in old.keys() | new.keys() if old.get(level_id) != new.get(level_id)}


def _issue_key(issue: Issue) -> tuple:
    return (issue.severity, issue.code, issue.message, issue.level, issue.entity_iid, issue.field)


@dataclass
class LdtkTransaction:
    """Load, mutate, and optionally write an LDtk project.

    A command can write a local edit or prepare and validate the complete
    candidate before it writes. The command selects the validation scope.
    """

    source: Path
    dry_run: bool = False
    in_place: bool = False
    output: Path | None = None
    backup: bool = False
    normalize: bool = True
    project: dict[str, Any] = field(init=False)
    _original_project: dict[str, Any] = field(init=False, repr=False)
    _source_version: _FileVersion = field(init=False, repr=False)
    changed: bool = field(default=False, init=False)
    messages: list[str] = field(default_factory=list, init=False)

    def __post_init__(self) -> None:
        self.source = Path(self.source)
        self._source_version = _FileVersion.capture(self.source)
        if self._source_version.contents is None:
            raise FileNotFoundError(self.source)
        self.project = json.loads(self._source_version.contents)
        self._original_project = copy.deepcopy(self.project)

    @property
    def target(self) -> Path | None:
        return self.source if self.in_place else self.output

    def apply(self, op: PatchOp) -> PatchResult:
        result = op.apply(self.project)
        self.changed = self.changed or result.changed
        self.messages.extend(result.messages)
        return result

    def note_changed(self, messages: list[str] | None = None) -> None:
        self.changed = True
        if messages:
            self.messages.extend(messages)

    def require_write_target(self) -> None:
        if self.dry_run:
            return
        if self.target is None:
            raise SystemExit("choose --dry-run, --in-place, or --output <path>")

    def prepare(self, *, validate: bool, schema: Path | None = None) -> PreparedLdtkEdit | None:
        """Normalize and check the candidate with the source path as context."""
        from ambition_ldtk_tools.edit.semantic_diff import compare
        from ambition_ldtk_tools.editor_format import dump_editor_style
        from ambition_ldtk_tools.validate import normalize_project_for_editor, validate_project_issues

        self.require_write_target()
        self.changed = self.project != self._original_project
        if not self.changed:
            return None
        source = self._source_version
        source.check()
        target = _FileVersion.capture(self.output) if self.output is not None else source
        if self.normalize:
            normalize_project_for_editor(self.project)
        preexisting: list[Issue] = []
        if validate:
            dependencies = tuple(_FileVersion.capture(path) for path in _validation_paths(source.path, schema))
            explicit_schema = schema if schema is not None and schema.exists() else None
            touched = changed_levels(self._original_project, self.project)

            def check(project):
                return validate_project_issues(
                    project, source.path, explicit_schema, explicit_schema is not None, schema_levels=touched,
                )

            # Report, and refuse on, what this edit introduces. A finding the
            # source already had (e.g. a copy validated away from its sibling
            # worlds) is counted, not repeated.
            before = {_issue_key(issue) for issue in check(self._original_project)}
            found = check(self.project)
            issues = [issue for issue in found if _issue_key(issue) not in before]
            preexisting = [issue for issue in found if _issue_key(issue) in before]
        else:
            dependencies = ()
            issues = ()
        rendered = dump_editor_style(self.project)
        if self.project.get("nextUid") != self._original_project.get("nextUid"):
            # Only an edit that allocated can have leaked; the file's own
            # history is `check_ldtk_uid_leak.py`'s business.
            warn_if_uid_leaked(target.path, self.project, rendered)
        difference = compare(
            self._original_project, self.project,
            before_label=str(source.path), after_label=str(target.path),
        )
        return PreparedLdtkEdit(
            source, target, rendered.encode(), difference, tuple(issues), self.backup and self.in_place,
            schema, dependencies, tuple(preexisting),
        )

    def write_if_changed(self) -> Path | None:
        self.require_write_target()
        # A mutator may conservatively call `note_changed()` after assigning
        # desired values that were already present. Trust the project diff, not
        # the mutator's bookkeeping, before touching an authored `.ldtk` file.
        self.changed = self.project != self._original_project
        if self.dry_run or not self.changed:
            return None
        target = self.target
        if target is None:  # pragma: no cover - guarded by require_write_target
            return None
        # A save in the LDtk editor since the load must not be lost.
        self._source_version.check()
        if self.backup and self.in_place:
            backup_path = self.source.with_suffix(self.source.suffix + ".bak")
            shutil.copy2(self.source, backup_path)
            print(f"backup written: {backup_path}")
        write_project(target, self.project, normalize=self.normalize)
        return target

    def finish(self, *, noop_message: str | None = None, write_message: str | None = None) -> Path | None:
        target = self.write_if_changed()
        if target is None:
            if noop_message and not self.changed:
                print(noop_message)
            return None
        if write_message:
            print(write_message.format(path=target))
        return target
