---
id: cryptography-crew
status: current
aliases:
  - crypto crew
  - Alice and Bob
  - cryptography NPCs
  - crypto roster
implemented_by:
  - tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/crypto_crew.py
  - tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/alice_v2.py
  - tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/bob.py
  - tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/eve_sculpted.py
  - tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/mallory_analyst.py
  - game/ambition_content/assets/data/character_catalog.ron
related_docs:
  - docs/concepts/llm-spatial-authoring-discipline.md
last_verified: 2026-12-23
---

# Cryptography crew

A 13-character canonical roster of cryptography-themed NPCs. The names
are the standard pedagogical cast (Alice, Bob, Eve, Mallory, Trudy,
Craig, Sybil, Trent, Victor, Peggy, Walter, Olivia, Judy); the *roles*
in the game world are deliberately fluid — the cryptographic vocabulary
is the through-line, not a 1:1 mapping. Bob is not necessarily "the
architect", Alice is not strictly "the cryptographer." Each character
gets a unique silhouette and a personality; the cryptographic
inspiration shows up in name, palette, prop, and dialog rather than in
literal job titles.

All thirteen are entries in
`game/ambition_content/assets/data/character_catalog.ron` and have spritesheet
art. Alice, Bob, Eve and Mallory also have authored movesets.

## Anti-stereotype rule

These characters are a *fun crew*, not a 1990s textbook diagram. Avoid:

- "Eve in a black mask" → cliché evil-hacker. Eve is a hooded
  eavesdropper with a brass listening horn; she reads as a Victorian
  detective overhearing things, not a stock-image cyber-villain.
- "Mallory with a pirate beard and an evil grin" → cartoon villain.
  Mallory is competent and professional in tactical streetwear; the
  threat is precision, not theatre.
- "Alice the cryptographer = lab coat + clipboard" → trope. Alice
  wears a tabard patterned like a one-time pad, hair in a chignon
  with a stick — looks like she could be a chess prodigy.
- "Trent the wise wizard." Trent's robe is *secular council*, not
  spellcaster. Forest green + chain of office + handheld balance
  scales. Civic, not magical.

Lean into the names as character ideas, not as job descriptions.

## Batch 1

The tables in this page record the design intent for each character. The
renderer source owns the current art. See [Templates](#templates).

| Name | Silhouette read | Prop | Palette signal |
|---|---|---|---|
| **Bob** | Workshop engineer with visible legs + workboots, vest open over a tee, tool belt with three hanging tools (key ring + wrench + hammer); ships in 3/4 (idle), side (walk), and front (talk/interact) views | Carabiner ring with 3 keys held in hand + the three belt tools | Warm tan vest + slate-blue tee + safety yellow |
| **Alice** | Lean academic with a knee-length cinched traveling coat over the OTP-checker tabard, ankle-cuffed leggings + ankle boots, layered long hair (back mass + cheek curtains + bangs + forward braid) | Ribbon-tied cipher scroll held in hand | Deep teal coat + cream OTP tabard + amber sash |
| **Eve** | Cloak-first asymmetric eavesdropper; deep hood, broad drape, two visible gripping arms, and a large functional ear trumpet | Listening horn | Aubergine + slate + brass |
| **Mallory** | Rigid tactical field jacket with chrome zip + diagonal strap, red mohawk-style hair | Tablet | Black + oxblood red |
| **Trent** | Robe-first silhouette (no stick-figure peeking through), elongated head with jaw extension, full white flowing beard, gold chain of office with medallion | Handheld balance scales | Forest green + brushed gold |
| **Judy** | Broad black judicial robe + crimson placket, full-bottom barrister wig, white jabot collar | Wooden gavel | Black + crimson + white |

The pair (Bob ↔ Alice), the eavesdropper (Eve), the attacker
(Mallory), the arbitrator (Trent), and the judge (Judy) cover the
core protocol vocabulary on their own; they are a self-sufficient
storytelling unit.

### Why these six first

Story-side: Alice and Bob are the foundational protocol pair, so they
need to land together. Eve and Mallory cover the two main attacker
archetypes (passive listener vs active interferer). Trent and Judy
cover the two flavors of authority the game's plot will lean on
(council-style arbitration vs adversarial-court judgment). The
remaining seven add nuance but the protocol scaffolding works without
them.

## Phenotype variation across the cast

Skin tones, hair textures, and facial features are deliberately
spread across the human phenotype range so the cast actually
looks like a crew rather than seven shades of the same person.
The batch-2 sketches are where the spread became explicit; the
guideline for any future addition is to look at the existing
palette set and pick a tone that's not already represented.

Current spread (skin → hair):

- Olivia: very pale `#F2DDC6` → platinum `#F4EEDC`
- Alice: light peach `#E5C5A6` → blue-black `#15131C`
- Craig: pale freckled `#ECCBB0` → faded auburn `#7A4630`
- Eve / Judy: muted tan range
- Trudy: warm tan `#D9B190` → jet black `#0E0B12`
- Walter: medium cool `#C2A48B` → silver `#B4B0B0`
- Trent: mid-tan `#C9A78B` → white beard
- Mallory: warm tan `#D6A38B` → oxblood-red hair
- Victor: olive `#B58B6E` → dark `#1A1820`
- Bob: warm-olive `#B58968` → dark brown `#3D2B22`
- Peggy: rich brown `#97694A` → black ponytail
- Sybil: deep brown `#6B4530` → black braids

## Batch 2

These seven complete the cast. Keep the name, phenotype and role when you change
the art.

| Name | Silhouette read | Prop | Palette signal |
|---|---|---|---|
| **Trudy** | Lean intruder; visible ponytail flowing back, dark green field jacket, lockpick + tension wrench in hand | Lockpick set | Slate green + warm tan skin (East Asian phenotype) |
| **Craig** | Tall + gangly safe-cracker; wide-brim hat over faded auburn hair, denim apron, stethoscope at the safe (NOT a script-kiddie hacker) | Stethoscope | Pale freckled European + denim blue |
| **Sybil** | Layered patchwork poncho over many small braids, holding a fan of small masks (three colors) | Stack of masks | Plum + marigold + deep brown skin |
| **Victor** | Sharp slate blazer, square-fringe haircut, holding a magnifier — precise and analytical | Magnifier | Slate blue + chrome accent + olive skin |
| **Peggy** | Athletic prover stance with a long pointer/wand; high ponytail, warm orange jacket | Long pointer/wand | Warm orange + cream + rich brown skin |
| **Walter** | Stern warden; tricorn hat over silver hair, deep navy long coat, brass-trimmed handheld lantern | Lantern | Deep navy + brass + silver hair |
| **Olivia** | Veiled oracle in a lavender layered robe; hands hidden in long sleeves, no held prop | none (hands in sleeves) | Lavender veil + silver-pale skin + platinum hair |

## Templates

The renderer modules are in
`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/`.
The `manifest` of each `npc_*` row in the character catalog selects the sheet
that the game uses.

- **`crypto_crew.py`** has one target for each member except Alice and Bob. All
  its people use the shared `_person_rig`. Each person has a different height,
  head, clothes, stance and role gesture.
- **`alice_v2.py`** and **`bob.py`** are the targets for Alice and Bob.
- **`eve_sculpted.py`** and **`mallory_analyst.py`** are the targets that the
  catalog selects for Eve and Mallory.

Give a character its own target when the shared rig cannot show the silhouette
or the action that it needs.

## Pipeline notes

- Preview the publication plan, then publish a target:

  ```bash
  ./scripts/regen/sprites.sh --plan --target trent
  ./scripts/regen/sprites.sh --target trent
  ```

- Do not commit the published sheets. They are generated output. See
  [sprite publication](../tools/sprite-publication.md).
