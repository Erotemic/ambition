This directory is the Outlander fixture's own asset tree.

The consumer declares it as its `game://` source with
`ambition_platformer2d::app::AssetSource::at` (see `src/lib.rs`). The source
reads this tree and the content libraries that the consumer imports. Outlander
imports no library, so it reads only its own files. There is no fallback to the
engine's art.

`outlander_marker.txt` is deliberately a TEXT file, not a PNG. The test
`a_consumer_owns_its_own_asset_tree` reads it to prove that the asset SOURCE
resolves out of the consumer tree. The same test proves that library art the
consumer did not select does not resolve.
