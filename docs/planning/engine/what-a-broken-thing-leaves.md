# What a broken thing leaves

**Built in `935efb70f1`.** A fracture could only draw a piece. An author
can now specify loose, breakable props in `data/break_remains.ron`. The
eight packing cases use this data. The sky rocks and the cases use the
same system to create pieces after a break. See the
[authoring recipe](../../recipes/adding-an-asset.md) and the
[Hotel placements](../game/hylberts-hotel.md#packed-suitcases-in-the-spectral-wing).

Keep the packing out of the shell's fracture art. Each square must appear
once. Use drawn fragments for ordinary pots and crates. Do not give the
cubes coins. Keep all pieces in the room of the broken prop.

## Checks

- `the_packing_flies_apart_once_even_under_rewinds` compares the paths of
  the 17 cubes with and without rollback.
- `a_chain_can_end_in_chips_but_cannot_make_a_parent_again` covers a cycle
  in the authored data.
- `a_rock_comes_apart_until_nothing_is_left` checks the sky rock pieces.
- On 2027-01-01 the assembled game released 17 squares on the Hotel
  landing. All 17 came to rest. A tilted square kept its angle. The
  player walked through the pieces and broke eight. Nine remained and
  the wallet stayed at zero. The gallery had no pieces. On return, the
  landing had the whole case and no loose pieces. See the four Medium
  perspective views in the [Hotel check](../game/hylberts-hotel.md#packed-suitcases-in-the-spectral-wing).

The baggage hall has four more breakable cases. Use this feature for
other rooms when the player can use the contents.
