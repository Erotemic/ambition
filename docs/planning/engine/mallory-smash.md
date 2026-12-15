# Mallory: first platform-fighting kit

## Current overlay

Mallory is one pick in the Smash demo and ascends during the match
(`game/ambition_demo_smash/src/ascent.rs`, `ascents` in `smash_rules.ron`):
she starts as the analyst, turns to Malice on her first swing, and a full
Limit turns her to Heart of Gold for 12 s, after which she returns to Malice
with an empty meter. A lost stock starts her over. Earlier the three forms were
separate picks. They keep their story IDs and form relationships. The base row
points to the new sculpted `mallory_analyst` target; the old `mallory` art
producer remains for historical use. Their stage damage starts on the same
scale. Powered specials trade a somewhat larger reach and charge option for
commitment; these are tuning hypotheses, not measured balance. Home-game
normal damage rises from base to Malice to Heart of Gold.

The shared `_mallory_combat.py` provides 60 Hz contact clocks and body-relative
poses. The moveset owns damage, hit volumes and movement; the renderer owns
presentation. Local red/gold energy is attached to the striking hand or foot.
Each strike's contact-volume-aligned sheet has a hot core and fading chaos
trail. Detached special releases are finite animations and use existing
`MoveEventKind::Vfx` placement and follow semantics. They do not deal damage
independently, and the persistent aura is never a hurtbox.

- N-B Sensitive Dependence: double-palm short/midrange strike; powered forms
  can hold the special button for 0.8 s for 1.38x damage/launch at full charge.
- Side-B Divergence: committed advancing heel kick, horizontal impulse only.
- Up-B Strange Ascent: rising palm, uses the standard one-recovery-per-airtime
  and freefall policy; not flight.
- Down-B Bifurcation: two opposing hit volumes and an expanding visual wave;
  not a reflector, counter or persistent field.

## Next playable pass

First run native sprite regeneration and seat all three fighters in Smash.
Play the 24 moves, charge/release, aerial specials, recovery, mirrored strikes,
throws, hitstop and ledge behavior. Tune reach and timing against the drawn
limbs; check two-sided attacks hit a victim only once. Check the effect row
loading and volume-aligned strike sheets under all renderer modes and lighting.
The local review generated representative frames and sampled clip channels; it
was not a native game launch. Avoid broad speculative test suites.

Build actual chaos abilities through the existing action/technique system
when the behavior is chosen: e.g. an entropy projectile or bifurcating
projectile, a brief displacement/manipulation field, and an interception
move. Their hit volumes, lifetime, costs and prediction must be simulation
owned, not inferred from particles. Use the actor-power-presentation plan
for independent aura clock, additive fields, particles, distortion, light,
and the synchronized impact/heart pulse. Smash form changes are the ascent rule above.

## Reactive field and pose pass (after `ef7f198f6ccc`)

The authoring layer now has directional gather/release/wake variants of the Lorenz field for forward, backward, rising, falling, low and two-sided attacks. The ordinary phase bank fades while power is concentrated into a strike and comes back during recovery. The hand/boot core remains separately bound to the actual articulated limb; field paths are not hitboxes. Heavy and ordinary attacks use different envelopes. The side-facing art mirrors through the existing alternate-rig convention.

Mallory uses the shared `strike_keys` choreography seam for earlier anticipation, active extension, individual follow-through and recovery. Down smash uses a low two-palm release with planted boots, matching the existing two low attack volumes, rather than a grounded split kick. No damage, hit volume, impulse, gate or move-clock changes.

Review all three forms in `python scripts/dev/combat_lab/lab.py --fighter mallory`, with the native pose, aura toggle, authored volume overlay and actual detached-effect art. The lab supports the direct Mallory borrow contract and displays home-game damage, not Smash-scale damage. Use this to tune effects and poses without sprite publication. Existing Fia review remains available by default.

The next runtime step remains the independent field clock, charge-strength-aware release, world-locked trails and screen-color refraction. Do not mistake authored phase banks for a continuous simulation; the current field travels with the actor and uses move-relative time.

## Probability-special preparation (after `77525f8245a5`)

New visual candidates and the executable authoring review tool are available.
See [Mallory probability techniques](mallory-probability-techniques.md) for
exact art IDs, a content-first projectile implementation path, bounded native
branching and the interception/field alternatives. Current combat rules are
unchanged until the next playable pass; do not treat the candidate art as
already implementing those mechanics.

### Visual choreography V2

The powered forms now publish four unbound probability-special pose rows and
the seed sheet has matching no-wake held loops for all five charge tiers.
Use `scripts/dev/combat_lab/probability_choreography.py` to review palm
charge, launch, branch, ward and field staging using the actual rig grips.
The new rows do not replace the existing bound melee specials until the
corresponding content/runtime integration in the probability plan.
