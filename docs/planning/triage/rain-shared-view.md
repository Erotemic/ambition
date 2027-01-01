# Shared surface rain can use the wrong view for cover

**P2 · Static review at `f2b3c809fe`** (2027-01-01)

Two views can disagree on cover near a roof edge. A change in camera entity order can change which sample wets a shared body. A dry body can also start to get wet from the second view even when the first view has cover.

## Cause

The plan specifies the first seat that sees the body. `view_bounds` returns a map in observer entity order. Each view has its own lane width and gust clock. `Wet::see` keeps the first recorded exposure and updates only distance for later views. For a dry body under cover it returns before recording the first sample.

## Correction and check

Select cover in seat order even when the first sample is dry. Keep the nearest distance for the drawing budget. Advance water once. Check two views with different cover and reverse camera creation order while keeping the seats fixed. Repeat with a wet body.

**Owner** — [rain on sprites](../engine/rain-on-sprites.md)

**Trigger to promote** — At the split-screen check in the surface rain plan.

## Evidence from the repository root

```bash
rg -n 'fn view_bounds|views.entry' crates/ambition_render/src/rendering/camera/coverage.rs
rg -n 'for \(view,|view.height|gust\(rain|wet.see|fn see|visible.get_mut|fall <=|visible.insert' crates/ambition_render/src/rendering/rain/{mod,on_bodies}.rs
```
