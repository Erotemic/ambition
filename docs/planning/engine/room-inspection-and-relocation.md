# Inspect and move rooms by ID

Proposed work, 2026-12-19. Start with the room IDs. Make the first step
usable today, before any new command exists.

The six-room move into `legacy_rooms.ldtk` (2026-12-19) preserved the layout
and doors. The old world still claimed the rooms, and three generators
still wrote to that world. The repair moved the records and corrected
those writers. A valid world file alone cannot show where the next edit
will go. An intermittent report about the salt mine door is not confirmed: both
directions worked in a headless check.

**Maintainer decision.** Never make a plan depend on a model benchmark
on authoring tasks. Do not download, substitute or run a model to verify
this work. Use the reported failure to choose the behavior to check.
Check the tools, the resulting files and the game directly.

## 1. List the dependencies before choosing a destination

For a proposed move, include a short table in the plan or change description.
Use one row per room ID. Start with `room show`, `room owners` and
`room relationships`. Search the main checkout and map submodule for the
IDs. Follow each generator to its write paths. A script can select a world
through a constant, a helper or a second pass that paints water or adds a gate.

| Record for each ID | Question to answer |
| --- | --- |
| Pack, world file, map group and area aliases | Where does the game load and display this room? |
| Layout owner, generator, fingerprint and overrides | What can recreate or overwrite it? |
| Scenery recipe and external card count | Which source owns the look? |
| Incoming and outgoing zones, gates and entity references | Which links can cross files? Which objects must move together? |
| Registration, roster baseline and relevant gameplay checks | What else must change or run? |

Mark each dependency **move**, **keep** or **resolve**, with a reason for
exceptions. A gate facility can retain its network label when the map
changes. A room ID in a quest can remain valid without any edit.
Keep this table with the proposed change. Reviewers check it against the
affected rooms. Do not add a lint for the table or maintain a second catalog.

## 2. Give the same answer in one compact inspection

Add a compact view to the existing room tools. Proposed spelling is
`room inspect ROOM_ID`. Reuse the room model, owner lookup and relationship
report. Produce text and JSON from the same result. Show the table above,
the actual file paths and a short list of disagreements first. Make an
unknown owner or an unresolved dynamic route explicit.

For each entrance and exit, show activation, arrival zone, reverse link
when applicable, and the two openings in world coordinates. Compare their
shared span. Drain Alley and the gate stack have different opening heights
and the same floor. A center comparison alone suggests a false gap.
Distinguish a deliberate one-way door or a dialed gate from a broken pair.
Use the existing room view for pictures and the simulation for body clearance.

**Check.** In a scratch copy, leave a generator record in the old world.
Inspection must name the room and both paths. Restore the record and confirm
that the discrepancy disappears. Reuse this lookup in move preparation.
Keep it available on demand. Do not add a separate repository lint.

## 3. Prepare the complete move

Start this work when a real room move needs capabilities that the current
command lacks. Implement only the parts that move needs. Inspection can
ship independently.

Extend `world move-levels` through the existing
[prepared edit contract](ldtk-authoring-and-world-tools.md#l41--prepare-the-complete-edit-before-writing-source).
The command already moves ownership records, overrides and external scenery.
The next work is to prepare the rest of the change together.

1. Resolve all room IDs and compare the destination definitions. Show
   incompatible fields and references before writing. For a new world,
   propose a free UID range, pack link and manifest entry.
2. Preview the semantic room changes, map group changes, touched files,
   exact roster delta and any writer that still targets the old world.
   Resolve existing rooms in the active pack or scratch directory.
   Report ambiguous script edits for review. Never rewrite arbitrary source
   text or bless the entire roster during a move.
3. Validate the prepared pack. Apply the reviewed candidate only while
   its inputs still match. Preserve symlinks and unrelated edits. Restore
   the affected files if publication fails partway through. Report the
   changes by repository so the map commit can precede the parent pin.

**Check.** A refused move or stale preview leaves both repositories
unchanged. A successful move resolves each room once, preserves entity
identities and keeps scenery outside LDtk. Compare the semantic diff,
validate both worlds from the pack, check the UID counters, roster and
world graph, and dry-run regeneration for affected generated rooms.

## 4. Exercise the affected routes

Run the relevant gameplay checks, including ignored development checks.
For example, this command exercises both directions of the gate stack route.

```sh
cargo test -p ambition_app --test app_it -- --ignored the_gate_stack_service_ladder_reaches_pirate_sky_and_back
```

Confirm the filter ran the intended test. For a cross-file link, enter
through one side and return from the actual landing. If a check cannot
run, report the blocker and the unverified behavior. Reading the harness
does not establish that the crossing works.

The salt mine remained in Fantasy. If the symptom returns, capture the
selected interaction, door state and arrival position. For a map symptom,
compare the displayed endpoint with the room's region, visibility and
door marker. Keep those investigations separate from move acceptance.

## Storage direction

Keep the [existing room operations](ldtk-authoring-and-world-tools.md#current-authority) as the interface
for people, agents and editors. Let the LDtk adapter handle placement IDs
and definitions. Keep generator overrides and Scene Composer recipes with
their owners. Keep depth cards outside LDtk. A future editor can use the
same room identities, operations and semantic diff. Complete inspection
and relocation independently of any storage migration.
