---
id: brainstorms-design-incubation
aliases:
  - brainstorms
  - storylines
  - design incubation
  - idea backbone
related_docs:
  - docs/planning/vision.md
  - docs/adr/0001-source-of-truth-docs.md
last_verified: 2026-12-16
---

# Brainstorms and design incubation

## Definition

Design incubation happens in the maintainer's separate private story repository, not in this repository. This repo once carried an incubation tree (`docs/brainstorms/`); it was removed when design brainstorming moved to the story repo. The story repo is private and may not be cloned or accessible on this machine. Nothing in this repo may depend on reading it.

## Core invariants

- Incubation material is alive, not historical. It lives in the story repo and is not copied into this repo's current-behavior docs.
- Current implementation docs and ADRs here govern code behavior; the story repo supplies direction, concepts, themes, and possibility space.
- Story and world ideas do not force bespoke engine behavior here until promoted into reusable primitives or explicit implementation docs.
- References to the story repo are descriptive only. No doc, script, or build step in this repo may assume the story repo exists at any path.

## Edit protocol

1. Keep speculative language in the story repo when an idea is not implemented here.
2. When an idea becomes current behavior in this repo, promote it into `docs/planning/` (a slice in tracks.md), `docs/concepts/`, a focused system doc, or an ADR. When design lineage matters, cite the story-repo origin by file name in prose, not as a path link.

## Validation

Documentation-only. Check that no doc in this repo treats the story repo as present, cloned, or readable, and that current-behavior claims live outside incubation material.