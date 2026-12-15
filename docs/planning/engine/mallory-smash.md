# Mallory: first platform-fighting kit

## Current overlay

The base analyst, Malice, and Heart of Gold are explicitly selectable in the
Smash demo. They keep their story IDs and form relationships. The base row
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
and the synchronized impact/heart pulse. Smash form changes require an
explicit match rule/cost; selecting the forms independently is intentional
for now. No automatic promotion is added.
