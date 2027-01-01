# What a broken thing leaves

**Built in `935efb70f1`.** A fracture could only draw a piece. An author
can now specify loose, breakable props in `data/break_remains.ron`. The
eight packing cases use this data. The sky rocks and the cases use the
same system to create pieces after a break. See the
[authoring recipe](../../recipes/adding-an-asset.md) and the
[Hotel placements](../game/hylberts-hotel.md#packed-suitcases-in-the-spectral-wing-open-jon-2026-12-30).

Keep the packing out of the shell's fracture art. Each square must appear
once. Use drawn fragments for ordinary pots and crates. Do not give the
cubes coins. Keep all pieces in the room of the broken prop.

## Checks

- `the_packing_flies_apart_once_even_under_rewinds` compares the paths of
  the 17 cubes with and without rollback.
- `a_chain_can_end_in_chips_but_cannot_make_a_parent_again` covers a cycle
  in the authored data.
- `a_rock_comes_apart_until_nothing_is_left` checks the sky rock pieces.

## Open

Check that a loose cube settles, lets a body pass and breaks without
another prop or a reward. Leave the room and return. Check that the case
is whole and the loose pieces are gone. Check the four Hotel views at
Medium. The baggage hall also uses the four breakable packing cases.

When a room needs these interactions, consider the sock in an open case,
apples in a crate or other baggage on the belt. Check the orientation
of a tilted piece at release and at rest.
