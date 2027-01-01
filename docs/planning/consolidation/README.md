# Architecture consolidation

**State:** the duplicate-authority families are closed. The open work is C03, C08 and C09 of the plan, and
no queue selects it.

These pages answer one question: which independent truths exist now, and which of them can become one
owner plus projections?

- [`architecture-census.md`](architecture-census.md) — the current authority and lifetime map.
- [`consolidation-plan.md`](consolidation-plan.md) — the open campaigns, and the regression rules of the closed
  ones.
- [`session-authority-none-arms.md`](session-authority-none-arms.md) — one row for each optional read of a session
  authority. A check reads it.

## What is checked mechanically

These scripts read this directory. Keep the parts they parse (row IDs, the State
column, the derived split sentence, the HTML-comment markers, the backtick name
lists).

| script | what it holds |
| --- | --- |
| `scripts/checks/check_engine_profiles.py` | A9: the profile registry and its `profile-contract:` markers agree, the witness still iterates the registry with its control arm, and the headless/windowed dependency closures say what the contract says |
| `scripts/checks/check_session_authority_none_arms.py` | every function that reads a canonical session authority optionally has a `none-arm:` row in `session-authority-none-arms.md` with a class from the closed vocabulary and a reason; no row is stale |
| `scripts/checks/check_separated_authorities_stay_separated.py` | the `LEGITIMATE_SEPARATION` families keep their separating shape |
| `scripts/checks/check_planning_docs_survive.py` | required document presence, structural headings and nonempty content (no line-count floors) |

A green run does not say that a sentence on these pages is still true. Read the source behind a row before
you plan work from it.

## Measure

```bash
python3 scripts/measure/architecture_census.py              # packages, optional resources, editor domains
python3 scripts/measure/architecture_census.py --crate-table
python3 scripts/measure/multi_writer_resource_census.py     # resources written from several files: a shortlist
```

## Standing rules

- No count is a limit. A valid new capability can raise a count, and a good change can keep it flat.
- Do not replace a source conclusion with a text-pattern count.
- Keep one owner for each number. Another page links to the owner or quotes the command.
- Keep current state here. Git keeps the history.
