# GNU-ton portal texture allocation

Use the [practice arena replay](gnu-ton-portal-entrance.md#inspect-the-window)
at Medium quality in perspective mode. Set the output to 2048×1152 and
capture tick 1272. Keep portal carry and windows enabled.

At this tick, the scholar's window previously had two active cameras with a
2048×1024 image each. It now has one active spatial camera and one 8 MiB
image. The plane rig supplies the chart and the same image handle. Its
camera is inactive. Comparison mode has two cameras and two images. A
split-screen check gave each observer a different image for the same
portal.

From startup to the shot, the log recorded 17 allocations of 2048×2048
textures before the change and 3 after it. The sum for runtime images of at
least 1 MP fell from 597.4 MiB to 349.4 MiB at four bytes per pixel. This sum
measures allocation volume. At the shot, carry images used 16.25 MiB in each
run. The carry allocator reserves matching images first and can keep the next
larger image if it fits the byte limit.

The replay used software Vulkan. Check the reported desktop GPU for the
original out-of-memory failure. The [portal capture plan](../../docs/planning/engine/portals-one-transit-for-every-mover.md)
owns the window's capture and freshness rules. The portal census now reports
active capture passes and their image bytes. The image census total marked
`resident` counts insertions from startup. Camera attachments and driver
memory are outside both image counts.
