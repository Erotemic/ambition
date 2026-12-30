# Triangle gates and the museum gallery

Both Dinosaur gates now use the triangle ring and dialer (map
`96d82ab`). Keep the round dialers for the museum.

The [museum](art-dimension.md) has two working gates on the
[gate network](gate-network.md). The steel ring uses `STALE`. The bronze
arch uses `GILT`. Both check Scout and the museum pass when a caller
opens a link. People can follow through the open link. The gallery
exit leads to the Recovery Lounge. Visitors cannot enter from the lounge.
Scout gets a pass with the developer items. Geppetto can issue a pass
at the desk if the bag has none.

The game change is at `a96b5c43da`. The map is at `326da4f`. The steel ring is at renderer `c160cc69`.
The Ascent of Sprite includes the long coat and scarf before the
current pair. Use the original drawings for the early poses. Keep the
fighter versions in Smash (renderer `501d29f7`).

Run the app tests that match `museum_pass` and `the_art_dimension`.
The ignored checks include the desk conversation and the trips from
the hub to the gates.
