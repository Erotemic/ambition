# V17: grounded natural pasta cavern

Canonical preview: `noodle_natural_pasta_cavern_grounded.json`.

The V15 and V16 recipes are retained for comparison. V17 preserves the five
reference play-plane cards (left/right walk, two stepping ledges, Scout), and
all nine animated liquid placements. The existing lasagna source art is
unchanged. Decorative foundations and geological beds close apparent gaps.
Flowers, willows, mineral/filled-pasta deposits and ceiling curtains share
physical Z with their supporting card, with a small overlap at the opaque
root region. Three distracting foreground hanging pieces were removed.

`noodle_natural_pasta_cavern_contacts.json` records the explicit support pairs.
`asset_index.scenery_contact` measures opaque silhouette contact profiles in
world coordinates, independent of camera, including untrimmed frame margins,
flip, logical raster density and placement scale. The tests recompute the
report and require at least 98% of the sampled root region to have a contact,
without vertical gaps among matched columns. This is a preview authoring
check, not collision geometry, full mask intersection or a physics guarantee.

The V17 pasta art keeps prior target names and sizes. Macaroni is made from
short discrete die-ridged elbows with flat cut ends; the folds are planar
pasta sheets, not rounded organic tubes. Fusilli and dangling fringes are
redrawn. No vegetation animation or baked perspective is introduced.
