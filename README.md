# initiative

A tiny CLI turn-order tracker for tabletop RPG combat encounters.

`initiative` keeps track of who goes next, which round you're in, who is
stunned (and for how long), and how many hit points everyone has left, so
you can focus on running the fight instead of juggling index cards.

## Features

- Add combatants with a fixed initiative value or a dice expression such as
  `d20+3`; the turn order is sorted automatically.
- Step forward and backward through turns with a round counter and a
  highlighted current actor.
- Timed conditions (`stunned for 2 rounds`) that expire on their own.
- Simple hit point tracking with damage and healing.
- Save and load encounters as plain TOML files so you can prep fights ahead
  of time and reuse them across sessions.

## Installation

```sh
cargo install --path .
```

Or run it directly from a checkout:

```sh
cargo run -- <command> [args]
```

## Quick start

```sh
# Start a fresh encounter and add some combatants
initiative add Aria d20+3 --hp 24
initiative add Borin 15 --hp 31
initiative add "Goblin 1" d20+2 --hp 7
initiative add "Goblin 2" d20+2 --hp 7

# Show the current turn order
initiative list

# Advance to the next combatant
initiative next
```

Example output of `initiative list`:

```text
Round 1
> 19  Aria       24/24
  15  Borin      31/31
  12  Goblin 1    7/7
   8  Goblin 2    7/7   [stunned: 2]
```

The `>` marker shows whose turn it is.

## Command reference

| Command | Description |
| ------- | ----------- |
| `add <name> <init> [--hp N]` | Add a combatant. `<init>` is a number (`14`) or a dice expression (`d20+3`, `2d6-1`). |
| `remove <name>` | Remove a combatant from the encounter. |
| `list` | Print the turn order, current round and active combatant. |
| `next` | Advance to the next turn. Wraps to a new round after the last combatant. |
| `prev` | Step back one turn (useful when you skipped someone by mistake). |
| `condition <name> <condition> <rounds>` | Apply a timed condition, e.g. `condition "Goblin 2" stunned 2`. |
| `clear <name> <condition>` | Remove a condition early. |
| `damage <name> <amount>` | Subtract hit points. HP never drops below zero. |
| `heal <name> <amount>` | Restore hit points, capped at the combatant's maximum. |
| `save <file>` | Write the current encounter to a TOML file. |
| `load <file>` | Replace the current encounter with one loaded from a TOML file. |
| `reset` | Clear all combatants and reset the round counter. |

### Dice expressions

Initiative accepts any expression of the form `[count]d<sides>[+|-modifier]`:

- `d20` - roll one twenty-sided die
- `d20+3` - roll a d20 and add 3
- `2d6-1` - roll two six-sided dice and subtract 1

Plain integers are used as-is. Ties are broken by insertion order, so the
combatant added first goes first.

### Conditions

Conditions count down at the **start** of the affected combatant's turn.
A condition applied with `2` rounds will be active for that combatant's next
two turns and then expire automatically; `next` prints a short notice when a
condition wears off. Stepping back with `prev` does not restore expired
conditions.

## Saving encounters

Encounters are stored as human-readable TOML. You can write them by hand to
prepare a fight before the session. See
[`docs/encounter-format.md`](docs/encounter-format.md) for the full format.

```sh
initiative save goblin-ambush.toml
initiative load goblin-ambush.toml
```

## Development

```sh
cargo fmt
cargo clippy
cargo test
```

## License

MIT
