---
id: hall-of-characters-is-not-special
aliases: []
status: current
authority: durable-concept
last_verified: 2026-12-02
related_docs:
  - docs/concepts/invariants.md
---

# The Hall of Characters is not a special case

The Hall of Characters is an exhibition and a stress test (Jon):

> *"I feel like you are treating the hall as special. It is not. It is a dual
> purpose stress test and exhibition. Eventually we are going to give all those
> characters normal brains, or at least have the option for it. The only thing
> special about it is that its generated."*

## Use the shared engine

Apply the player's texture quality to the gallery. Use the same loading,
readiness, and residency rules as other rooms. Fix performance problems in the
engine that owns the work.

## Generate the gallery

The Characters door in the Hub opens into a foyer. Its doors lead to
Developed Characters, Ordinary Animals, Prehistoric Animals, Fantasy and
Supernatural, People and Communities, Machines and Constructed Beings,
Adversaries, and Bosses. Each door leads through a passage to one room.
Steps connect the floors in each room.

Run
`PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools.generate_hall_of_characters`
to update the gallery. The generator uses the catalog's cast importance and tags and the
boss profiles and sheets. A `developed` tag identifies a character with
substantial story development. Bosses have priority over this tag. Each
character has one seat. The published sprite dimensions set the width of each
seat and the height of each floor.

## A character with a transform stands once (2026-10-13)

A transform state (Jeff Hinter's armor, Mary-O's grown forms, Super Sanic) is a
look of one character, not a second character. Its catalog row names its
character in `form_of`, and the generator gives that row no place. The
character's own Hall conversation offers each look as a choice:
`<<transform "character_id">>` makes the body that is talked to wear that
row, and one choice goes back. So the Hall shows the canonical frame of each
state on one body. Two characters that are different people (PCA and ICA) are
not forms of each other.

The new look plays the `transform` row on its own sheet. To use an
existing row, set `transform_clip` on the catalog entry. Wolfenstein
uses `rise` for the spirit and `awaken` for the wolf. The beat lasts
as long as the selected row. If the sheet has no such row, the body
changes at once.

## What the Hall is for (Q85, 2026-10-04)

The Hall is a visual showcase, a population and stress test, an asset and
residency test, an animation and rig test, and an AI/body/profile composition
test. Its actors may be non-interactive and may lack dialogue for now; adding
dialogue where it fits is future content work, not a blocker for the Hall.

Its population policy is one rule for every showcase actor: the generator
writes `brain_override: "stand_still"` on each `NpcSpawn`, and every actor
stays where it was placed. A body that moves in spite of that is an engine
defect in how that body's motion model obeys its driver, not a reason to
special-case the Hall or that character.

**How the crawler obeys (2026-10-08).** `npc_puppy_slug` has <!-- cite-ok: a character id in the catalog data, not a Rust item -->
`surface_walker: true` in its catalog row, so it gets the `AdhesiveCrawler` motion model.
The crawler used to advance at its policy's pace whatever its driver
commanded, so the one slug in the Hall crawled. Now `step_crawler`
(`movement/adhesive_crawler.rs`) advances only on the commanded lateral axis,
as every other motion model does; with no command it stays seated on its
surface, and it falls if that surface goes. Witnesses:
`a_crawler_given_no_command_stays_where_it_clings` (core) and
`game/ambition_app/tests/a_still_brain_keeps_its_body_still.rs`, which steps
the generated Hall and finds every actor where it settled, with a patrolling
slug as the control.
