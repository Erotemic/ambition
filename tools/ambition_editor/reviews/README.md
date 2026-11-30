# Asset reviews

This directory holds reviews of fonts, reference art, and worlds that the main
repository owns. Sprite, sound effect, music, and map reviews use the `reviews/`
directories in their submodules.

Save reviews from the page with `./scripts/asset_inspector.py`, or with
`python3 scripts/asset_inspector.py reviews add ID --score N`. Read the work
queue with `python3 scripts/asset_inspector.py reviews backlog --json`. Commit
the review files in the repository that owns them.

See the [tool guide](../README.md#asset-reviews) for the format and the workflow.
