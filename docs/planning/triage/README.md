# Triage — diagnosed, not yet scheduled

Each page here is one diagnosed finding that nobody has scheduled. A page is not
a proposal and not a queue. Each page states:

- **Finding:** what is true and why it matters.
- **Evidence command:** how to re-measure it.
- **Owner:** the queue row, track or document that would take it, or "none".
- **Trigger to promote:** the condition that moves it to a page in `queues/` or
  `tracks.md`.

A page can go stale. Before you act on it, re-run its evidence command; see
[`../../recipes/re-measuring-a-planning-claim.md`](../../recipes/re-measuring-a-planning-claim.md).
When a finding is fixed or superseded, delete its page and check for inbound
references first (source comments and workspace policies cite some of these
pages).

## Open findings

- **P1** [Fighter moves can change bodies in another live room](fighter-effects-live-room.md)
- **P1** [Two seats can buy the last item when rooms rewind independently](panel-stock-settlement.md)
- **P1** [Two panel exits can leave two last results in the save](activity-result-order.md)
- **P1** [Save all rooms can overwrite a newer field value](shelved-room-revision.md)
- **P1** [Save all rooms can discard an unnamed field value](incomplete-room-field.md)
- **P1** [Room rewind can restore a fine without its expiry time](law-room-rewind.md)
- **P2** [A second Retry can restore references to a dead entity](retry-resource-references.md)
- **P2** [Web selection can omit the picture of a starting item](slice-held-item-art.md)
- **P2** [A script can overflow the item count in a panel trade](panel-trade-quantities.md)
- **P2** [A refresh from the panel file can send a false exit](panel-refresh-close.md)
- **P2** [Two equal charges in one tick can become one after a save](law-identical-charges.md)
- **P2** [Flight exit speed replaces the last step of the route](flight-final-step.md)
- **P2** [Shared surface rain can use the wrong view for cover](rain-shared-view.md)

- [`a-composition-acceptance-that-only-fails-in-company.md`](a-composition-acceptance-that-only-fails-in-company.md)
  — an `app_it` arm that failed once in a full run and passes alone. Owner:
  the requests of [agent 5](../queues/engine-and-release.md#requests).
- [`gameplay-presentation-profiles.md`](gameplay-presentation-profiles.md) —
  `DisplaySafeAreaInsets` has a producer on Android only; other targets use
  zero insets.
- [`character-dialogue-from-suggestions.md`](character-dialogue-from-suggestions.md)
  — *interact* reaches a placeholder node while barks use the character's own
  lines. Design settled (2026-07-26); nothing built.
- [`unused-dependency-census.md`](unused-dependency-census.md) — the
  compiler-based method for finding unused dependency declarations, and its
  blind spots. Re-run after a carve.

## Dated audit snapshots

- [`2026-11-26-reusable-kernel-abstraction-audit.md`](2026-11-26-reusable-kernel-abstraction-audit.md) — reusable kernels: what landed, and the candidates that remain.
- [`2026-10-11-integration-source-audit.md`](2026-10-11-integration-source-audit.md) — earlier integration source audit; revalidate any residual against the queue or owner document before selecting it.

## Design and scope pages

- [`ambition-registry-core.md`](ambition-registry-core.md) — registry
  protocol, identity and duplicate policy. Workspace policies cite it.
- [`ambition-test-support.md`](ambition-test-support.md) — a shared layer for
  test harness boilerplate. The dependency layering is not decided.
- [`stable-identifier-centralization.md`](stable-identifier-centralization.md)
  — semantic scope before shared id syntax. `tracks.md` gates it on concrete
  identity families that share actual operations.

## Deferred on an external condition

- [`leafwing-clash-scan-patch-2026-07-23.md`](leafwing-clash-scan-patch-2026-07-23.md)
  — a deferred upstream patch. `tracks.md` gates it on a dependency version
  change or a measured CPU cost that matters to a declared profile.
