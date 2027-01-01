# Two equal charges in one tick can become one after a save

**P3** — no scene reports two offences in one tick today.

Issue two identical `law.report` commands for one body and law in the same tick. For two reports of worth 8, the live balance is 16. A save and load can reduce it to 8. Settlement can make the same change without a load.

## Cause

`report` uses `report/{kind}` for both rows. `Bills::write` appends both to a vector. `mirror` collects them into `Record.rows`, a set. `Bills::settle` also inserts them into a set. All five fields of `BillRow` match. A payment for both can then leave an excess credit against the next fine.

## Correction and check

Decide whether the two reports represent one offence or two at entry. Keep that decision through settlement and save. Compare the amount before and after each transition and after the next charge. Preserve the separate rule for repeated blows.

**Owner** — [guards and jail](../game/guards-and-jail.md)

**Queue** — 5, [simulation and scripts](../queues/engine-simulation-and-scripts.md).

## Evidence from the repository root

```bash
rg -n 'report/|fn (report|charge|mirror)|BTreeSet<BillRow>|rows: ledger' crates/ambition_npc_lives/src/law.rs
rg -n 'struct BillRow|fn (write|settle|owed)|settled.extend' crates/ambition_platformer2d_actor/src/body/witnesses.rs
```
