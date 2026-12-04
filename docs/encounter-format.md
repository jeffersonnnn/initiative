# Encounter file format

`initiative` saves and loads encounters as TOML. The format is intentionally
small so encounters can be written or tweaked by hand.

## Top-level fields

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `round` | integer | no (default `1`) | The current round number. |
| `current` | integer | no (default `0`) | Zero-based index of the active combatant in the sorted turn order. |
| `combatants` | array of tables | yes | The combatants in the encounter. |

## Combatant fields

Each entry is written as a `[[combatants]]` table.

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `name` | string | yes | Display name. Must be unique within the encounter. |
| `initiative` | integer | yes | The resolved initiative value. Dice are rolled before saving, so this is always a number. |
| `hp` | integer | no | Current hit points. |
| `max_hp` | integer | no | Maximum hit points. If omitted, defaults to `hp`. |
| `conditions` | array of tables | no | Active timed conditions. |

## Condition fields

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `name` | string | yes | Condition label, e.g. `stunned`, `prone`, `blessed`. |
| `rounds` | integer | yes | Remaining rounds. Conditions with `0` rounds are dropped on load. |

## Example

```toml
round = 2
current = 1

[[combatants]]
name = "Aria"
initiative = 19
hp = 18
max_hp = 24

[[combatants]]
name = "Borin"
initiative = 15
hp = 31
max_hp = 31

[[combatants]]
name = "Goblin 1"
initiative = 12
hp = 0
max_hp = 7

[[combatants]]
name = "Goblin 2"
initiative = 8
hp = 7
max_hp = 7
conditions = [
    { name = "stunned", rounds = 1 },
]
```

## Prepping encounters by hand

When writing an encounter before a session you usually don't know the
initiative rolls yet. A common workflow is:

1. Write the monsters with a placeholder `initiative = 0`.
2. `initiative load` the file at the table.
3. `initiative remove` and re-`add` each monster with its dice expression,
   or add the player characters with their rolled values.

Combatants are re-sorted by initiative on load, so the order of
`[[combatants]]` tables in the file does not matter.
