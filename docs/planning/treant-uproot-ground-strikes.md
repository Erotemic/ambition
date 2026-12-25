# Treant: Uproot

Uproot complements the standing branch sweep. This initial move uses the existing authored moveset runtime. The running attack and special resolve to `treant_uproot`; standing attack remains the ordinary sweep. The body stops and plants two roots, then a distant patch shakes, splits, and erupts. The move uses body-local coordinates and the same proper-time clock for the art and damage. The clip's remote soil and roots are independently recorded parts, not gameplay entities. The damage volume is inactive throughout the tell and the withdrawal.

| Time (s) | Action |
|---|---|
| 0–0.36 | Lift and aim two roots; three supports remain planted. |
| 0.36–0.48 | Drive roots down. |
| 0.48–0.88 | Disturbed soil and jumping dirt clods at the distant lane. |
| 0.88–1.00 | Roots emerge, still harmless. |
| 1.00–1.24 | Strike active, full spikes. |
| 1.24–1.60 | Spikes retract. |
| 1.60–2.00 | Roots withdraw, body settles. |

The fixed center is 108 simulation pixels forward of the caster, the damage width 38, height 50. Three damage, predominantly upward knockback. All tree styles reuse the pose driver. Grounded start, no steering, no intended velocity, ledge stop. No new action-specific Rust simulation.

The Treant uses Uproot on the flat approach at the Old Watch. The movement
step records the run on the attack press before slash recoil. The move
selector uses that fact so recoil cannot replace the running attack with the
standing sweep.

## Limitations and next engine step

This is a flat continuous-floor prototype, not terrain-aware ground targeting. The remote visuals and hitbox follow the owner; they are not world-locked, and can be wrong if it is displaced, moves through a portal, or if a wall, gap, or different floor elevation interrupts the lane. Do not author encounters on such terrain until the following general capability exists. The existing `boss.gnu_ton.stomp` cue (low thud, dirt spray, ground resonance) sounds at the plunge; it is a reused cue, not a new dedicated Treant sound or positional rumble at the emergence point.

A general `ground_strike` technique should resolve a world-space location via the simulation's own surface-query interface at commitment, validate continuous reachable ground / surface island and room, and store the result as rollback-safe simulation state. Choose a bounded target side position, freeze it before the tell, do not retarget moving players. The hazard should publish a location/phase fact for independently rendered dirt and roots; the authoritative hit volume should share the stored ground location and local gravity frame. Either cancel it on interruption or explicitly commit its independent lifetime, with all presentation and hitbox cancellation synchronized. Never raycast from the renderer. Reuse this for earth elementals, eruption spells, and traps. Tests: solid / one-way floor policy, gap, wall, slope, ledge, changed gravity, room/portal transitions, moving platform policy, dodge, interruption and rewind. No global camera shake required.
