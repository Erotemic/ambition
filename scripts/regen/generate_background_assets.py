#!/usr/bin/env python3
"""Generate and publish Ambition placeholder parallax background assets.

Run from any directory:

    python scripts/regen/generate_background_assets.py

The script writes PNG layers into the `backgrounds` folder of the selected
library (`AMBITION_CONTENT_LIBRARY`; the shared library is the default).
"""

from __future__ import annotations

import sys
from pathlib import Path


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def main() -> int:
    root = repo_root()
    tool_root = root / "tools" / "ambition_background_renderer"
    sys.path.insert(0, str(tool_root))
    sys.path.insert(0, str(root / "scripts"))

    from lib.content_libraries import generated_root
    from ambition_background_renderer.cli import main as renderer_main

    return renderer_main(
        [
            "--out",
            str(generated_root(root) / "backgrounds"),
            "--profile",
            "all",
        ]
    )


if __name__ == "__main__":
    raise SystemExit(main())
