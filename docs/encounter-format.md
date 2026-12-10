# Encounter file format

`initiative` saves encounters as TOML files. The format is intentionally simple
so you can write encounters by hand before a session.

## Top-level fields

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `round` | integer | no (default `1`) | The current round number, starting at 1. |
| `turn` | integer | no (default `0`) | Zero-based index into the sorted turn order. |
| `combatants` | array of tables | no | The combatants in the encounter. |

## Combatant fields

Each `[[combatants]]` entry supports:

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `name` | string | yes | Unique display name. |
| `initiative` | integer | yes | Initiative value used for sorting. |
| `hp` | integer | no | Current hit points. |
| `max_hp` | integer | no | Maximum hit points. Defaults to `hp` if omitted. |
| `conditions` | array of tables | no | Active timed conditions. |

If neither `hp` nor `max_hp` is present, the combatant is shown without a hit
point column and `damage` / `heal` have no effect on it.

## Condition fields

Each `[[combatants.conditions]]` entry supports:

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `name` | string | yes | Condition name, e.g. `stunned`. |
| `rounds` | integer | yes | Remaining duration in rounds. Must be at least 1. |

## Example

```toml
round = 2
turn = 0

[[combatants]]
name = "Aria"
initiative = 17
hp = 24
max_hp = 30

[[combatants.conditions]]
name = "blessed"
rounds = 8

[[combatants]]
name = "Goblin"
initiative = 14
hp = 7

[[combatants.conditions]]
name = "stunned"
rounds = 1

[[combatants]]
name = "Bandit"
initiative = 9
hp = 11
max_hp = 11
```

## Notes

- Combatants are re-sorted by initiative on load, so the order in the file does
  not matter.
- If `turn` is out of range after loading, it is reset to `0`.
- Initiative is always stored as a resolved number. Dice expressions are rolled
  when a combatant is added and are not saved.
- Unknown fields are ignored, which lets you keep your own notes in the file.
