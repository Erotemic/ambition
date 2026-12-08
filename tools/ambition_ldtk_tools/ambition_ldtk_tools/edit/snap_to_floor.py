"""`entity snap-to-floor`: the older name of `entity move --snap-to-floor`.

`--x X` sets the column to drop from; `--match` is `--field`."""

from __future__ import annotations


def main(argv=None) -> int:
    from ambition_ldtk_tools.edit import entity_edit

    args, out, it = list(argv or []), [], None
    it = iter(args)
    for arg in it:
        if arg == "--x":
            out += ["--px", next(it), "0"]
        else:
            out.append(arg)
    # A bare --x keeps the y it is dropped from irrelevant: the snap sets it.
    return entity_edit.main("move", [*out, "--snap-to-floor"])
