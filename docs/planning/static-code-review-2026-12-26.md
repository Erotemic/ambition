# Weak points from the static review of 2026-12-26

The findings S1 to S103 are settled and are in Git. These weak points were read
and not traced to the end. Each has a confidence. Confirm one before you fix it,
and delete it when it is settled; when all are settled, delete the page.
[Review coverage](review-coverage.md) says what is still unread.

- 50%: `VisualRoots::of` (`posed_hand.rs`) scans every drawn body 3 to 5 times for each held
  or worn item on each frame. One index for each frame would do. Measure it in a full room first.
- 35%: `PortalCameraContinuityHostView` is one resource for all views; with two local views
  the last writer wins.
- 30%: `scripts/package/package_asset_guard.py` protects only the pages that files
  or folders named `sheets` load. A sheet projectile, slash or shrine whose target
  gets a parts table could lose its page on Android.
- 30%: A held room crossing that starts while a door fade still lifts copies the
  picture without the cover, so the black goes away at once.
