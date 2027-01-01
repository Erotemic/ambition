# A movement kernel of your own

G9 of the [architecture review](architecture-review-2026-12-27.md).
Jon asked for a game to be able to supply its own movement rule.
See [the SDK guide](../../sdk/own-movement.md) for the five choices.

## Built

- The engine had a closed list of controllers. After the model and
  snapshot changes, `cfdd1b7622` runs a registered controller on the
  candidate body. Use a sweep for every displacement. Keep all state
  on the body. The kernel tests cover refusal, wall contact, the
  snapshot codec and 600 ticks beside a walker.
- `449f0e089f` gives navigation, recovery and containment the same
  table. The route test compares the jump across a gap. A seat can
  change the walker tuning and keep the controller.
- `22a49c866d` admits the character row at assembly. The catalog test
  checks a missing name, an unknown field and a value outside the
  limits. `4216e0d6f2` publishes movement facts and a clip below the
  fighter reactions.
- `86d38debe4` adds WallRunner and TopDown to the external game. The
  focused tests for both controllers cover a portal, a lift, a hit
  and a restore. The wall run also repeats a 300-tick checksum.
- The [40-body comparison](../../../dev/ambition_dev_measurements/summaries/axis-kernel-20270101.md)
  found a median increase of 0.2% in isolated motion CPU time.

## Remaining measurement

The profile tour has no 40-walker case. Check the 2% limit in a
complete stage with 40 walkers. The isolated check excludes the
schedule and rendering. Keep the default models on their direct path.
