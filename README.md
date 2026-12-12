# initiative

A tiny CLI turn-order tracker for tabletop RPG combat encounters.

`initiative` keeps track of who acts when, which round you are in, and which
conditions are about to wear off, so the person running the game can focus on
the fight instead of the bookkeeping.

## Features

- Add combatants with a manual initiative value or a dice expression such as
  `d20+3`. Turn order is sorted automatically.
- Step forward and backward through turns with a round counter. The current
  actor is highlighted in the listing.
- Apply timed conditions like "stunned for 2 rounds". They expire on their own
  when their duration runs out.
- Track hit points with damage and healing commands.
- Save encounters to plain TOML files and load them again in a later session.

## Installation

You need a recent stable Rust toolchain.

```sh
cargo install --path .
```

Or run it straight from the repository:

```sh
cargo run -- <command> [args]
```

## Quick start

```sh
# Start a new encounter and add some combatants
initiative add Aria 17
initiative add Goblin d20+2 --hp 7
initiative add Borin d20+1 --hp 24

# Show the turn order
initiative list

# Advance to the next combatant
initiative next

# Make the goblin stunned for 2 rounds
initiative condition Goblin stunned 2

# Borin takes 6 damage, then gets healed for 3
initiative damage Borin 6
initiative heal Borin 3

# Save the fight so you can pick it up next week
initiative save goblin-ambush.toml
```

## Command reference

| Command | Description |
| --- | --- |
| `add <name> <init> [--hp N]` | Add a combatant. `<init>` is a number (`15`) or a dice expression (`d20`, `d20+3`, `2d6-1`). |
| `remove <name>` | Remove a combatant from the encounter. |
| `list` | Print the turn order, the round number and active conditions. The current actor is marked with `>`. |
| `next` | Advance to the next turn. Wrapping past the last combatant starts a new round and ticks condition durations. |
| `prev` | Step back one turn. Useful for fixing mistakes. |
| `condition <name> <condition> <rounds>` | Apply a condition that lasts for the given number of rounds. |
| `clear <name> <condition>` | Remove a condition early. |
| `damage <name> <amount>` | Subtract hit points. HP never drops below zero. |
| `heal <name> <amount>` | Restore hit points, capped at the combatant's maximum. |
| `save <file>` | Write the current encounter to a TOML file. |
| `load <file>` | Replace the current encounter with one loaded from a TOML file. |
| `reset` | Clear the current encounter. |

### Dice expressions

Dice expressions follow the familiar `NdS+M` notation:

- `N` is the number of dice (defaults to 1 if omitted)
- `S` is the number of sides
- `M` is an optional positive or negative modifier

Examples: `d20`, `d20+5`, `1d20-1`, `2d6+3`.

### Ties

When two combatants have the same initiative, the one who was added first
acts first. Adjust the order manually by re-adding with a different value if
your table uses a different tie-breaking rule.

### Conditions

A condition's duration counts down at the start of each new round. When it
reaches zero the condition is removed and a short notice is printed, e.g.

```text
Round 3
Goblin is no longer stunned.
```

## Encounter files

Encounters are stored as human-readable TOML, so you can prepare fights ahead
of time in any text editor. See
[`docs/encounter-format.md`](docs/encounter-format.md) for the full format
specification and an annotated example.

## Development

```sh
cargo fmt
cargo clippy -- -D warnings
cargo test
```

The code is split into small modules:

- `src/dice.rs` parses and rolls dice expressions
- `src/encounter.rs` holds combatants, turn order and the round counter
- `src/condition.rs` models timed conditions and their expiry
- `src/hp.rs` handles damage and healing
- `src/storage.rs` saves and loads encounters as TOML
- `src/main.rs` wires everything into the command-line interface

## License

MIT
