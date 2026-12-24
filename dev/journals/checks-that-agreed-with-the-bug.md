# Lessons: checks that agreed with the bug

Each entry starts with the symptom. The numbered case records are in
[`blind-checks-2026-09-03.md`](blind-checks-2026-09-03.md). The working procedure
is [`checks-that-did-not-run.md`](../../docs/recipes/checks-that-did-not-run.md).

## The test passes, and the reward never drops in the game

**Root cause:** the function and its test contain the same wrong literal id.

**Takeaway:** get the expected value the way the runtime gets it. Construct the
entity and read its id.

## You removed the fix and the test stayed green

**Root cause:** the test examined the layer that produces the value, not the
layer that uses it. Other cases: the fixture declares the DEFAULT value, so it
cannot show a rule about that value; or two bodies are too far apart for both to
be candidates.

**Takeaway:** poison the CONSUMER of what you changed. Use a value that is not
the default. Show that each side of the rule can occur in the fixture.

## A test is green for an unrelated reason

**Root cause:** the harness has no damage source, the test writes a derived value
that the simulation writes again, or the test presets the state that it must prove.

**Takeaway:** assert the premise first, and drive the state through the real path.

## The mechanic is correct at every layer and never occurs in a match

**Symptom:** acquisition, hold and throw all have green tests, and a match shows
zero grabs.

**Root cause:** only one character authored the verb. Then the policy had no term
for what a hold buys, because a grab deals no damage.

**Fix:** drive the real demo and count each step: pressed, started, attempted,
established. Correct the first step that is zero.

**Takeaway:** a scorer term needs explicit zeros where a simple rule scores
highest. A sample after `app.update()` reads the tick that starts a move as
"already in the move", so do not conclude that presses are wasted.

## A populated room is quiet, and a behaviour test says "nothing bad happened"

**Root cause:** the room was composed correctly, but the actors did almost nothing.

**Takeaway:** measure the activity before you use a room as evidence.

## A repository sweep lists dozens of suspects

**Symptom:** "systems that only a test registers", or "types that production
never references".

**Root cause:** text cannot show the border of `add_systems` or of a test. All 60
candidates of one sweep were false.

**Takeaway:** do not build it again. Write one registration assertion for each
system whose test makes its own schedule, and assert that the enumeration is not
empty first. A plausible list of false positives is worse than no list. The real
defects came from a document that disagreed with the code.

## A lint is green for months and misses the common spelling

**Root cause:** the determinism lint matched only the full path
`std::collections::HashMap`, but Rust files import it and write the short name.

**Takeaway:** poison a lint with the spelling that real code uses.

## A checker disagrees with itself, or a count is too high

**Root cause:** set order, a prefix that is not an identity, or a path that
leaves the worktree.

**Takeaway:** read a few of the hits before you believe the count. State the
population, the unit and what zero means. Run the census against a known case.

## A plausible mechanism explains the failure, and it is wrong

**Takeaway:** ask what the mechanism PREDICTS that the alternative does not, and
look for it. For a display defect that you cannot see, compare with the
known-good version, and reproduce the defect headless before you change code.

## "Improved" behaviour is in a helper that nothing calls

**Takeaway:** search for a caller first. The doc comment that names a caller is
not evidence. When a defect is in a file with a twin, look for the other copy.

## You filed a defect against correct code

**Root cause:** a capability mask was read as a statement of intent.

**Takeaway:** ask the running world, but ask it about the correct noun.
