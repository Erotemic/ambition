# Android Smash startup asset demand

**State:** OPEN. The match starts on Android, and the first seconds are slow. A
capture on 2026-11-08 found hundreds of decoded images that a four-seat match
does not use. No one has found who asks for them first.

**Authority:** [asset preparation and residency](asset-preparation-and-residency.md)
owns the asset stages, quality and lifetime. [Profiling](../../recipes/profiling.md)
owns capture commands.

## What is known

- A mixed character now loads only the baked pages that its baked rows use. That
  change did not explain the burst.
- `demand_rostered_character_sheets` asks only for the seats and their skins. It
  is not the cause.
- Two systems are still candidates: `demand_worn_character_sheets` and
  `prefetch_neighbor_room_preparation_system`. The second one can prepare
  neighbor rooms. Check if it runs in the Smash composition.
- The capture showed `bakery_room_spritesheet.png`. Smash has no bakery room.
  Start with that image.
- Android texture requests have a size limit since 2026-12-20. Measure again
  before you change demand.
- The counts are decode events. They do not prove that all the images were in
  memory at one time.

## Work, in order

1. **Name the first requester.** `image_stages.rs` records a road for each
   demand, but no requester and no scope. Add a small requester and room or
   roster scope at the first registration, before the load. Record it once for
   each product, not in each frame. Make one table: product, road, first
   requester, scope, quality, request, decode and first-draw times, bytes, and
   owner.
2. **Correct the producer.** Ask only for the seats, the stage and the effects of
   this match. Keep the catalog and the declarations. If the neighbor preparation
   is the cause, make it depend on a live world that a player can walk through;
   do not turn it off for all games.
3. **Part pages.** Measure if a part character asks for part pages that no row
   uses. Add a page subset only if they exist.
4. **Sample the launch.** `autoprofile_android.sh` attaches the CPU sampler after
   the match is live. Add a separate mode that starts with the process and keeps
   the early log. Do not change the steady mode. If the sampler cannot attach
   early, record the earliest point.
5. **Symbols.** Use the unstripped library with the same Build ID as the APK. A
   newer host build gives wrong names.
6. **Pace the decode and upload** only if the images that are left are necessary
   and the frames are still slow.

## Acceptance

- Each large group of images has a named owner, or a named missing field.
- With many registered characters and four seats, no other character causes an
  image request. The seats, the stage and the shared effects are ready.
- A change of room, session or quality asks again for what it needs.
- A before and after pair on one device uses the same revision, quality, seats
  and thermal state. It reports launch delay, decoded images and bytes, resident
  bytes and frame times.

## Rules to keep

- Do not add a general LRU, a scan of the catalog in each frame, or a wait of the
  simulation for an image.
- Do not compare the packaged size with memory in use.
- An autoplay launch is for one start only. The installed game must start in the
  usual way from its icon. Do not put autoplay in a general APK.
- Do not use desktop frame rates as evidence for Android power or startup.
