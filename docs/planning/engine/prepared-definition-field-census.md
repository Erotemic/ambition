# Prepared character definitions: field readers

**State:** method and rules current; one open item. **Scope:** who reads each
field of `PreparedCharacterDefinition`, before a field moves. It proposes no
type move. [Generation and reload](content-generation-and-reload.md) owns the
reload of these values.

## Instrument

```bash
python3 scripts/measure/measure_field_readers_by_seal.py PreparedCharacterDefinition \
    --diff dev/prepared_definition_members.json
```

Run it for current numbers. Do not copy them here. The script marks each field
`#[deprecated]`, so the compiler reports each use, also through a macro, a codec
or a helper. A text scan undercounts, because many types have fields with these
names. A private field stops the build at the first dependent.

Limits: it does not see a consumer that allows deprecation or that is behind a
feature that is off. It does not tell a read from a write (use
`scripts/measure/measure_state_writers.py`). It counts only `pub` fields. Compare
the member lists, not the totals; a stable total can hide a moved member.

`dev/prepared_definition_members.json` is the last member list and its commit.

## Rules

- `kit` has the most readers and consumer crates. `ambition_platformer2d_actor_spawn` and
  `ambition_combat` each read one coherent group, so they are the clean slices.
- `ambition_app_tools` writes several fields into the moveset bundle. That JSON
  has a schema id. A field move changes a versioned schema.
- A value that spawn and simulation both read can be one immutable definition.
  Two readers do not mean two authorities.
- For each moved field, state its preparation input, runtime reader, invalidation
  and reload policy, and test a value that is not the default through its
  consumer.
- Pure authored values can be portable. Live health, materialized bodies and a
  serialized "checked" bit cannot. Metadata that collision reads is mechanical,
  even when an art tool made it.

## Second homes

The real question for a field is whether the character catalog holds the same
fact, and whether a disagreement is reported.

| Field | Second home | State |
| --- | --- | --- |
| `kit`, `death_traits`, `mount`, `id` | None | One authority |
| `provider` | The catalog's owner map | One authority; `ProviderDisagreement` checks the map |
| `sheet` | The catalog row's sheet and manifest | Two authorities; `SheetDisagreement` watches them |
| `autonomous_profile` | The catalog's named profiles | One resolution, in preparation |
| `movement_tuning`, `motion_model` | The catalog row | One authority; preparation folds the row in |

Each catalog row is prepared. The wear road reads the prepared cast only, with no
fallback: a body that is told to wear an unknown id keeps its previous character
(Q103).

## Open: the autonomous profile reference is not retained

`finalize_character` resolves two policies from an inline value or a name. It
keeps the name of only the provoked one (`provoked_profile_id`). After
preparation, an autonomous policy that was named looks the same as an inline one.
Nothing needs the difference today. A re-stage, a hot revision or a save codec
would need it.

## Forbidden regressions

- A generic resolver, a request bus or a trait that unifies the registry and the
  catalog.
- A read-time fold of a catalog row.
