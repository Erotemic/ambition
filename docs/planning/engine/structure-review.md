# Structure review, 2026-12-26

**Status:** open. Each item is one piece of work for one agent. Items do not depend on
each other unless they say so. Delete an item when it lands, and delete the page when
all are settled.

**Method: static only.** Nothing was built or measured. The confidence is that the
change is right to make. Line numbers are of `936d2ee117`. The defects from the same pass
are settled.

**The common faults:** loose booleans that are copied by hand from one struct to the
next, one rule written two times, and one fact kept in several lists with one key.
Most shipping code is in good order: the pass found only about 900 copied lines.

| ID | Gain | Work | Confidence | Item |
|---|---|---|---|---|
| T21 | medium | small | see text | Remove the checks of finished campaigns |

## T21. Remove the checks of finished campaigns

⛔ **Wait for Jon's answer before you delete.**

The consolidation campaign has no open row: 20 are resolved and 4 stay separate on
purpose. Its checks still run.

| File in `scripts/checks` | Lines, with its test | Why it can go |
|---|---:|---|
| `check_consolidation_ledger_states_are_live.py` | 717 | no open row to watch |
| `check_consolidation_ledger_still_resolves.py` | 574 | the same ledger; about 75 s |
| `check_collapsed_authorities_stay_collapsed.py` | 225 | the collapse is done |
| `check_blocking_set_names_every_gate.py` | 465 | `queue.md` has no row to read |
| `check_discharged_holds_are_rewritten.py` | 386 | `queue.md` has no hold line |
| `check_severed_sentences.py` | 200 | no lane runs it |

With the ledger file (251 KB), `architecture-census.md` and `architecture_census.py`,
that is about 3,600 lines of code and prose. **Keep**
`check_separated_authorities_stay_separated.py` until its four small rules are looked at,
and keep the consolidation plan: C03, C08 and C09 are open.

AGENTS.md already says that a guard for a migration goes when the migration is complete.

