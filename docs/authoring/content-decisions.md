# Content decisions and review status

Use the [registry](content-decisions.json) before changing a level, character,
encounter, reward, or dialogue. It records public, implementation-relevant
maintainer decisions. Do not export private story notes or future plot details.

## Scope of approval

| Status | Authoring rule |
|---|---|
| `protected` | Preserve the specified property. Get a new maintainer decision before changing it. |
| `delegated` | Deliver the stated requirement. Select and revise its implementation. |
| `placeholder` | Replace, move, or remove this provisional content as useful. Maintain other gameplay contracts. |
| `rejected` | Replace or remove the specified behavior or content. Do not preserve it for compatibility with an old layout. |
| `unaudited` | No specific approval exists. Revise with normal design and consistency review. |

Approval applies to a property, not a whole asset or a room. A badger mayor does
not imply approval of his current hat or dialogue. A good cryptographer joke does
not imply approval of its cage. An existing chest is not a canon decision. A
passing route test does not confer approval. Authorship and human review status
are independent of implementation status.

The default for an unlisted implementation property is `unaudited`, not
`protected`. Do not use that default to override an established story or engine
contract, an existing explicit maintainer ruling, or another matching protected
property. Specific decisions override broad placeholder freedom only within their
specified property. If decisions conflict, report the conflict and resolve it
against the maintainer's instructions; do not select one by array order.

## Workflow

1. Query the registry for the content area and the global defaults that apply.
2. Read the linked source and current authoring owners. The `locations` field is
   a localization hint, not a line-number or asset-existence proof.
3. Revise provisional implementation details. Preserve all applicable protected
   properties. Use the focused implementation plan for unresolved defects.
4. On human review, add or refine a narrow entry with its source and exact
   requirement. Do not promote an agent's own output or test pass to maintainer
   approval. Record rejected items even after the bad text or asset is removed.
5. Run the structural registry check. The tool checks metadata and finds related
   scopes. It does not prove a sprite, dialogue, or route satisfies a decision.

```sh
python3 scripts/content_decisions.py check
python3 scripts/content_decisions.py show fantasy.barrows
python3 scripts/content_decisions.py show fantasy.hobford.mayor
```

The `show` command returns ancestors and descendants of the supplied dotted
scope, plus global `game.*` rules. Read all applicable entries. It does not
infer semantic equivalences between arbitrary identifiers. Add precise scope
keys as the project grows. The tool is offline, standard-library Python and has
no runtime dependency.

Source for the first entries: the maintainer's December 13, 2026 human playtest
and opening-direction decisions. See the [revision plan](../planning/game/act-zero-playtest.md)
for defects and completion checks. The private story repository remains the
authority for deeper narrative decisions.
