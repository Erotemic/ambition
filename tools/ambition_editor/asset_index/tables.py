"""The content tables a pack states in several files (`scripts/lib/content_tables.py`)."""
from __future__ import annotations

import sys
from pathlib import Path

_SCRIPTS = str(Path(__file__).resolve().parents[3] / "scripts")
if _SCRIPTS not in sys.path:
    sys.path.insert(0, _SCRIPTS)

from lib.content_tables import catalog_text, files, prop_sheets_text  # noqa: E402

__all__ = ["catalog_text", "files", "prop_sheets_text"]
