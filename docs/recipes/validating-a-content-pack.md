# Adding and validating content without rebuilding Rust

Operational recipe. You should not need to open an engine source file to follow
it.

## TL;DR

```bash
# build the validator once; it links no game and no Bevy renderer
cargo build -p ambition_content_check --bin ambition_content_check

# then run it again after each content edit
./target/debug/ambition_content_check game/ambition_content/assets \
    --asset-root game/ambition_content_library/generated/runtime
```

`ambition_content_check` is the content CLI with Ambition's own schemas
(`ambition_rules`) beside the engine's. A pack that names only engine
schemas can use the generic binary, `cargo run -p ambition_content_cli --bin
ambition_content -- <pack-dir>`.

**The game binary carries the same validator.** With a built game and no
Rust toolchain, `ambition_game_bin content <pack-dir> [options]` runs this CLI
with the schemas the game compiles its pack against (the options are the
ones above). `ambition_game_bin --schema-identity` prints the identity of the
schema set the running game installs; `ambition_content_check
--schema-identity` prints the same value when the two agree, so a separately
built validator can be checked against the runtime it claims to match.
`--list-schemas` ends with that identity too.

⚠ **pass that `--asset-root`.** Ambition's binary payloads live in the engine's
asset tree, not beside `pack.ron`, so the pack-root-only default can report
shared sprites and music tracks as missing. That is the asset check working
— it is looking where you told it to — but it is not the invocation you want.

The manifest changes as content grows. Do not use old source counts, content
identity totals, or historical timings as a validator acceptance criterion.
The command reports the current results. Runtime depends on the content and
asset tree. Exit status is 1 on refusal and 0 on pass, so the validator can
also serve as a CI gate.

## Add a character

1. Open `game/ambition_content/assets/data/character_catalog.ron`.
2. Pick a `brain_presets` key and an `action_set_presets` key that already
   exist — presets are shared on purpose (`peaceful`, `striker_swipe`), and one
   preset per character is the thing to avoid.
3. Add a row under `characters` with the sprite paths and tier.
4. Run the validator.

That is the whole loop. **No Rust changes, no rebuild.**

## Re-author an item

Edit its row in `game/ambition_content/assets/data/items.ron` and run the
validator. Same loop, no rebuild.

⛔ **but do not delete a row.** The file is POSITIONAL — the slot index is what
binds a row to its item, and there is no key. Removing one shifts every later
row up a slot and re-authors the wrong items, with the short tail falling back
to built-in defaults so the grid still looks full. To blank a slot, keep the row
and empty its fields. The validator refuses a grid that is not exactly 24 rows
and says this; before the `item_catalog` schema existed, nothing did.

## What it checks, and what each refusal means

The table documents the current CLI/compiler behavior, not a permanent rule that
all these conditions must block ordinary play. Under [ADR 0040](../adr/0040-correctness-by-construction-and-permissive-composition.md),
strict authoring checks can refuse findings that a future playable admission
path can diagnose and safely tolerate. For example, an unconsumed optional field
might be reported loudly without preventing observation of the rest of the
object; an unknown required mechanic or ambiguous authoritative identity cannot
be treated as successfully installed. Do not change the current schema policy
without deciding the actual prepared semantics. No separate runtime compiler or
blanket severity conversion is proposed.

| code | meaning | typical fix |
|---|---|---|
| `unknown-schema` | a source declares a schema no installed capability owns | typo, or the capability is not installed — the refusal lists the installed ones |
| `schema-version-mismatch` | the source declares a version the handler does not read | migrate the source; a handler reading another version reads different fields |
| `missing-capability` | the pack (or a row) needs a capability this composition lacks | install it, or drop the content that needs it |
| `unknown-preset` | a `default_brain` / `default_action_set` names nothing | the refusal suggests the nearest existing preset |
| `unresolved-reference` | a character/role/world/action reference finds no target | define it, or point the field elsewhere |
| `missing-asset` | an authored path resolves to no file | see **assets** below |
| `duplicate-identity` | two sources define the same canonical id | both sides are named; rename or delete one |
| `unknown-field` | an authored field nothing consumes | **not a warning.** A typo'd field means a mechanic that silently never fires |
| `conflicting-module-contribution` | e.g. two characters share one display name | give one its own |
| `conflicting-source-alias` | two manifest lines are the same file under different schemas | one file, one meaning |
| `ungenerated-source` | **a warning, not a refusal.** A library source that a producer makes is absent; the pack compiles without it | `scripts/setup/generated_content.sh`; `python3 scripts/content_status.py` tells what is absent |

Every refusal also prints **the checks that did not run**. The stages depend on
each other — reference resolution needs every definition to exist — so a list
that stops early says so instead of looking complete.

## Assets

Binary payloads are git-ignored but present on disk (`docs/recipes/adding-an-asset.md`).
On a checkout whose art was never generated they are legitimately absent, so:

* **`--advisory-assets`** — a missing asset is a warning; the pack still
  compiles. Use this while authoring.
* **default (strict)** — a missing asset refuses. Use this for packaging and
  release.
* **`--no-asset-check`** — do not look. The prepared pack records `<unchecked>`
  provenance, so it is visibly not claiming anything about its assets.

## Add a content family (a new schema)

A capability owns its schemas; there is no central content enum to edit.

```rust
// in the capability's own crate
use ambition_content_pack::{
    ContentSchemaHandler, FacetOutcome, FacetSource, SchemaRegistration, /* … */
};

struct MySchema;

impl ContentSchemaHandler for MySchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let file: MyFile = match ron::from_str(facet.text) { /* … */ };
        for row in file.rows {
            let id = facet.content_id(&row.name);
            out.define(id.clone(), canonical(&row));            // an identity
            out.refer(PendingRef::new(/* … */));                // a reference
            out.need_asset(AssetRequirement::new(/* … */));     // an asset
            out.require(CapabilityId::new("combat"));           // a dependency
            out.report(facet.diagnostic(/* … */));              // a problem
        }
    }
}

pub fn my_schema() -> SchemaRegistration { /* id, version, capability, doc, handler */ }
```

Then register it in ONE list, which the game and the CLI both read:

* An engine capability's schema: `ambition_engine_schemas::engine_schemas()`,
  with a dependency on the owning capability crate and its `content_pack`
  feature.
* A schema only Ambition reads: `ambition_content_schemas::ambition_schemas()`
  (most such schemas are a struct and a range check: `content::rules_schema`).
* A demo's own schema: its `content_pack! { schemas: [..] }`. The CLI does not
  link it, so the demo's own test checks that pack.

`content_pack_registry` in `game/ambition_content/tests/` fails when
`pack.ron` names a schema that the game or `ambition_content_check` does not
install, and it reads `pack.ron` off disk so it sees what you edited.

Two more rules:

* **Use `#[serde(deny_unknown_fields)]`** on the authored types, and map ron's
  `NoSuchStructField` to `DiagnosticCode::UnknownField`. Match the variant, not
  the message text.
* **Make `canonical` semantic**, not the raw bytes. Reflowing a comment must not
  move the fingerprint; changing a value must. Round-tripping through
  `ron::ser::to_string` is usually right.

## Add a source to a pack

`pack.ron` holds an explicit source list, not a glob — a glob would make the
pack's contents depend on filesystem enumeration order.

```ron
sources: [
    (path: "data/character_catalog.ron", schema: "character_catalog", version: 1),
]
```

## What you get back

`PreparedContentPack` is a value, not a loader: pack identity and version,
namespace, source manifest with per-source fingerprints, required capabilities,
schema versions, **canonically ordered** content, asset provenance, resolved
references, diagnostics, and a stable 64-bit content fingerprint (FNV-1a over
canonical bytes — identical on every platform, unlike `DefaultHasher`).

`--fingerprint` prints just the fingerprint, for a cache key or a build script.

## Where this is enforced

`ambition_content_pack::compile` is the **only** validator. The CLI, the
standard tests, CI and packaging all call it. There is deliberately no "quick
check the CLI does" — two implementations disagree, and the disagreement is
worse than either being wrong.
